//! 文件写互斥队列（对齐 pi coding-agent 的 file-mutation-queue 语义）：
//! 跨会话并发的 write/edit/delete 命中同一路径时强制串行，不同路径各锁各键、天然并行。
//! 边界：bash 工具内部的 shell 写不经此（无法拦截），由 fsdiff 快照差集兜底发现变更（与 pi 同口径）。

use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex, OnceLock};

type LockMap = HashMap<String, Arc<tokio::sync::Mutex<()>>>;

fn locks() -> &'static Mutex<LockMap> {
    static LOCKS: OnceLock<Mutex<LockMap>> = OnceLock::new();
    LOCKS.get_or_init(|| Mutex::new(HashMap::new()))
}

/// 互斥键：路径字符串；Windows 下 ASCII 小写归一——新建文件没有真实大小写可言，
/// a.txt 与 A.txt 必须进同一队列（pi getPathComparisonKey 同语义）
fn mutation_key(path: &Path) -> String {
    let s = path.to_string_lossy().to_string();
    #[cfg(windows)]
    {
        s.to_ascii_lowercase()
    }
    #[cfg(not(windows))]
    {
        s
    }
}

/// 持有期间该路径的写操作串行；Drop 时队尾清理，防锁表无界增长
pub struct FileMutationGuard {
    _guard: tokio::sync::OwnedMutexGuard<()>,
    key: String,
}

impl Drop for FileMutationGuard {
    fn drop(&mut self) {
        let mut m = locks().lock().unwrap();
        if let Some(entry) = m.get(&self.key) {
            // 只剩锁表本身持一份引用 = 无后来者排队，移除该键
            if Arc::strong_count(entry) == 1 {
                m.remove(&self.key);
            }
        }
    }
}

/// 取该路径的写锁守卫：await 返回即持锁，guard 存活期间同路径互斥。
/// 临界区内必须完成该文件的「读→改→写」全流程（edit 的语义单元不许跨锁拆分）。
pub async fn lock_file(path: &Path) -> FileMutationGuard {
    let key = mutation_key(path);
    let lock = locks().lock().unwrap().entry(key.clone()).or_default().clone();
    let guard = lock.clone().lock_owned().await;
    FileMutationGuard { _guard: guard, key }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    /// 同键互斥探针：临界区内活跃数恒为 1（8 任务并发抢同一把文件锁）
    #[tokio::test]
    async fn same_path_serializes() {
        let dir = std::env::temp_dir().join("nanuk-fm-test-serial");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("t1.txt");
        let path_c = path.clone();
        let active = Arc::new(AtomicUsize::new(0));
        let max_active = Arc::new(AtomicUsize::new(0));
        let mut handles = Vec::new();
        for _ in 0..8 {
            let (p, a, m) = (path_c.clone(), active.clone(), max_active.clone());
            handles.push(tokio::spawn(async move {
                let _g = lock_file(&p).await;
                let cur = a.fetch_add(1, Ordering::SeqCst) + 1;
                m.fetch_max(cur, Ordering::SeqCst);
                tokio::time::sleep(std::time::Duration::from_millis(10)).await;
                a.fetch_sub(1, Ordering::SeqCst);
            }));
        }
        for h in handles {
            h.await.unwrap();
        }
        assert_eq!(max_active.load(Ordering::SeqCst), 1, "同路径临界区出现并发！");
        let _ = std::fs::remove_file(&path);
    }

    /// 异键并行（确定性判据）：4 个不同路径的锁须同时被持有——若退化成全局大锁，
    /// in_flight 永远到不了 4，主线程观察超时即失败
    #[tokio::test]
    async fn different_paths_run_in_parallel() {
        let dir = std::env::temp_dir().join("nanuk-fm-test-par");
        std::fs::create_dir_all(&dir).unwrap();
        let in_flight = Arc::new(AtomicUsize::new(0));
        let release = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let mut handles = Vec::new();
        for i in 0..4 {
            let p = dir.join(format!("p{i}.txt"));
            let f = in_flight.clone();
            let r = release.clone();
            handles.push(tokio::spawn(async move {
                let _g = lock_file(&p).await;
                f.fetch_add(1, Ordering::SeqCst);
                // 持锁待命：等主线程观察到 4 锁同持后统一放行
                let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
                while !r.load(Ordering::SeqCst) && std::time::Instant::now() < deadline {
                    tokio::time::sleep(std::time::Duration::from_millis(5)).await;
                }
                f.fetch_sub(1, Ordering::SeqCst);
            }));
        }
        // 主线程观察窗口：4 把文件锁是否同持
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
        let mut reached = false;
        while std::time::Instant::now() < deadline {
            if in_flight.load(Ordering::SeqCst) == 4 {
                reached = true;
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(5)).await;
        }
        release.store(true, Ordering::SeqCst);
        for h in handles {
            h.await.unwrap();
        }
        assert!(reached, "异路径写被串行化：4 把文件锁从未同时被持有！");
    }

    /// Windows 大小写归一：a.txt 与 A.TXT 是同一个键
    #[cfg(windows)]
    #[tokio::test]
    async fn case_insensitive_key() {
        let dir = std::env::temp_dir().join("nanuk-fm-test-case");
        std::fs::create_dir_all(&dir).unwrap();
        let p1 = dir.join("case.txt");
        let p2 = dir.join("CASE.TXT");
        let active = Arc::new(AtomicUsize::new(0));
        let max_active = Arc::new(AtomicUsize::new(0));
        let mut handles = Vec::new();
        for p in [p1.clone(), p2.clone(), p1.clone(), p2.clone()] {
            let (a, m) = (active.clone(), max_active.clone());
            handles.push(tokio::spawn(async move {
                let _g = lock_file(&p).await;
                let cur = a.fetch_add(1, Ordering::SeqCst) + 1;
                m.fetch_max(cur, Ordering::SeqCst);
                tokio::time::sleep(std::time::Duration::from_millis(10)).await;
                a.fetch_sub(1, Ordering::SeqCst);
            }));
        }
        for h in handles {
            h.await.unwrap();
        }
        assert_eq!(max_active.load(Ordering::SeqCst), 1, "大小写归一失效，同文件双队列！");
        let _ = std::fs::remove_file(&p1);
    }

    // ─────────── 工具级竞态回归（真实 WriteTool/EditTool 上场） ───────────

    use crate::tools::file::EditTool;
    use crate::tools::FunctionTool;
    use serde_json::{json, Map};

    /// 照妖镜：8 任务并发 edit 各自替换唯一标记。无队列时双读同底稿后整文件覆盖，
    /// 恰好只留一个改动；有队列时 8 个全部在位（修复前此测试必挂）
    #[tokio::test]
    async fn concurrent_edits_no_lost_update() {
        let dir = std::env::temp_dir().join("nanuk-fm-test-race-edit");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("race.txt");
        let mut base = String::from("BASE\n");
        for i in 0..8 {
            base.push_str(&format!("TOKEN_{i}\n"));
        }
        std::fs::write(&path, &base).unwrap();
        let mut handles = Vec::new();
        for i in 0..8 {
            let root = dir.clone();
            let fname = "race.txt".to_string();
            handles.push(tokio::spawn(async move {
                let tool = EditTool { root };
                let mut args = Map::new();
                args.insert("path".into(), json!(fname));
                args.insert("old_text".into(), json!(format!("TOKEN_{i}")));
                args.insert("new_text".into(), json!(format!("DONE_{i}")));
                tool.execute(&args).await
            }));
        }
        for h in handles {
            let out = h.await.unwrap();
            assert!(out.contains("替换成功"), "并发 edit 失败: {out}");
        }
        let final_text = std::fs::read_to_string(&path).unwrap();
        for i in 0..8 {
            assert!(
                final_text.contains(&format!("DONE_{i}")),
                "丢失第 {i} 个修改——写互斥失效，竞态复现！当前文件：\n{final_text}"
            );
        }
        assert!(!final_text.contains("TOKEN_"), "应无残留标记");
        let _ = std::fs::remove_file(&path);
    }

    /// 并发 append：8 任务同文件追加互不丢失、无一次打开失败（Windows 共享冲突随串行消失）
    #[tokio::test]
    async fn concurrent_appends_all_present() {
        let dir = std::env::temp_dir().join("nanuk-fm-test-race-append");
        std::fs::create_dir_all(&dir).unwrap();
        let fname = "app.txt".to_string();
        let mut handles = Vec::new();
        for i in 0..8 {
            let root = dir.clone();
            let f = fname.clone();
            handles.push(tokio::spawn(async move {
                let tool = crate::tools::file::WriteTool { root };
                let mut args = Map::new();
                args.insert("path".into(), json!(f));
                args.insert("content".into(), json!(format!("LINE_{i}\n")));
                args.insert("mode".into(), json!("append"));
                tool.execute(&args).await
            }));
        }
        for h in handles {
            let out = h.await.unwrap();
            assert!(out.contains("内容已追加"), "并发 append 失败: {out}");
        }
        let final_text = std::fs::read_to_string(dir.join(&fname)).unwrap();
        for i in 0..8 {
            assert!(final_text.contains(&format!("LINE_{i}")), "丢失 LINE_{i}！");
        }
        let _ = std::fs::remove_file(dir.join(&fname));
    }
}
