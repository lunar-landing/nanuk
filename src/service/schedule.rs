//! 定时任务服务（对齐 ScheduleService.java）：单文件 schedules.json；
//! 20s daemon tick；到点每轮**新建独立会话**只读模式跑一轮，30 分钟超时；
//! 与用户对话流互斥（忙则周期触发顺延不补跑，手动触发 409）；每任务保留 20 条执行记录；
//! 启动时过期 nextRunAt 重算（错过不补跑）。cron = Spring 6 段方言（秒 分 时 日 月 周）。

use anyhow::{anyhow, Result};
use chrono::TimeZone;
use chrono::Utc;
use cron::Schedule;
use serde::{Deserialize, Serialize};
use std::str::FromStr;
use std::sync::Arc;

use crate::config;
use crate::util::now_millis;

pub fn store_file() -> std::path::PathBuf {
    config::global_config_dir().join("schedules.json")
}

const MAX_RUNS: usize = 20;
const RUN_TIMEOUT_MINUTES: i64 = 30;
const TICK_SECONDS: u64 = 20;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ScheduleRun {
    #[serde(rename = "runAt", default)]
    pub run_at: i64,
    #[serde(default)]
    pub status: String, // ok | error | running
    #[serde(rename = "durationMs", default)]
    pub duration_ms: i64,
    #[serde(default)]
    pub summary: String,
    #[serde(rename = "sessionId", default)]
    pub session_id: String,
    #[serde(rename = "userMsgId", default)]
    pub user_msg_id: String,
    #[serde(rename = "assistantMsgId", default)]
    pub assistant_msg_id: String,
    #[serde(default)]
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ScheduleDef {
    pub id: String,
    #[serde(default)]
    pub title: String,
    pub prompt: String,
    pub cron: String,
    #[serde(rename = "cronText", default)]
    pub cron_text: String,
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(rename = "createdAt", default)]
    pub created_at: i64,
    #[serde(rename = "lastRunAt", default, skip_serializing_if = "Option::is_none")]
    pub last_run_at: Option<i64>,
    #[serde(rename = "lastStatus", default, skip_serializing_if = "Option::is_none")]
    pub last_status: Option<String>,
    #[serde(rename = "nextRunAt", default, skip_serializing_if = "Option::is_none")]
    pub next_run_at: Option<i64>,
    #[serde(default)]
    pub runs: Vec<ScheduleRun>,
}

fn default_true() -> bool {
    true
}

fn load() -> Vec<ScheduleDef> {
    let Ok(text) = std::fs::read_to_string(store_file()) else { return Vec::new() };
    serde_json::from_str(&text).unwrap_or_default()
}

fn save(list: &[ScheduleDef]) -> Result<()> {
    crate::util::atomic_write(&store_file(), &crate::util::to_json_tab(&serde_json::json!(list)))
}

pub fn list() -> Vec<ScheduleDef> {
    let mut l = load();
    l.sort_by(|a, b| b.created_at.cmp(&a.created_at));
    l
}

/// Spring 6 段 cron 校验（秒 分 时 日 月 周）
pub fn validate_cron(expr: &str) -> Result<Schedule> {
    Schedule::from_str(expr).map_err(|e| anyhow!("cron 表达式无效: {}（{}）", expr, e))
}

fn sched_after_ms(sched: &Schedule, after_ms: i64) -> i64 {
    let after = chrono::Local
        .timestamp_millis_opt(after_ms)
        .single()
        .unwrap_or_else(chrono::Local::now);
    let mut it = sched.after(&after);
    if let Some(t) = it.next() {
        let ms = t.timestamp_millis();
        if ms <= after_ms {
            if let Some(t2) = it.next() {
                return t2.timestamp_millis();
            }
        }
        return ms;
    }
    after_ms + 60_000
}

pub fn create(title: Option<String>, prompt: String, cron_expr: String, cron_text: Option<String>) -> Result<ScheduleDef> {
    if prompt.trim().is_empty() {
        return Err(anyhow!("prompt 不能为空"));
    }
    let sched = validate_cron(&cron_expr)?;
    let now = now_millis();
    let def = ScheduleDef {
        id: format!("sched_{}", &uuid::Uuid::new_v4().simple().to_string()[..8]),
        title: title.unwrap_or_default(),
        prompt,
        cron: cron_expr,
        cron_text: cron_text.unwrap_or_default(),
        enabled: true,
        created_at: now,
        last_run_at: None,
        last_status: None,
        next_run_at: Some(sched_after_ms(&sched, now)),
        runs: Vec::new(),
    };
    let mut list = load();
    list.push(def.clone());
    save(&list)?;
    Ok(def)
}

pub fn update(id: &str, enabled: Option<bool>, cron_expr: Option<String>, cron_text: Option<String>, title: Option<String>) -> Result<ScheduleDef> {
    let mut list = load();
    let def = list.iter_mut().find(|d| d.id == id).ok_or_else(|| anyhow!("任务不存在"))?;
    let mut recalc = false;
    if let Some(e) = enabled {
        if e && !def.enabled {
            recalc = true; // 重新启用以 now 重算
        }
        def.enabled = e;
    }
    if let Some(c) = cron_expr {
        let sched = validate_cron(&c)?;
        def.cron = c;
        recalc = true;
        let now = now_millis();
        def.next_run_at = Some(sched_after_ms(&sched, now));
    }
    if let Some(ct) = cron_text {
        def.cron_text = ct;
    }
    if let Some(t) = title {
        def.title = t;
    }
    if recalc {
        let sched = validate_cron(&def.cron)?;
        def.next_run_at = Some(sched_after_ms(&sched, now_millis()));
    }
    let out = def.clone();
    save(&list)?;
    Ok(out)
}

pub fn delete(id: &str) -> Result<()> {
    let mut list = load();
    let before = list.len();
    list.retain(|d| d.id != id);
    if list.len() == before {
        return Err(anyhow!("任务不存在"));
    }
    save(&list)?;
    Ok(())
}

/// 手动立即执行（对话中 409 → 调用方映射）
pub fn trigger_now(id: &str) -> Result<()> {
    let list = load();
    let def = list.iter().find(|d| d.id == id).ok_or_else(|| anyhow!("任务不存在"))?;
    if crate::service::is_streaming() {
        return Err(anyhow!("BUSY"));
    }
    let def = def.clone();
    tokio::spawn(async move {
        run_def(&def).await;
    });
    Ok(())
}

/// 启动扫描器：过期 nextRunAt 重算（错过不补跑）+ 20s tick
pub fn start_scheduler() {
    // startup recalibrate
    {
        let mut list = load();
        let now = now_millis();
        for def in list.iter_mut() {
            if def.enabled {
                let expired = def.next_run_at.map(|t| t < now).unwrap_or(true);
                if expired {
                    if let Ok(sched) = validate_cron(&def.cron) {
                        def.next_run_at = Some(sched_after_ms(&sched, now));
                    }
                }
            }
        }
        let _ = save(&list);
    }
    tokio::spawn(async move {
        let mut ticker = tokio::time::interval(std::time::Duration::from_secs(TICK_SECONDS));
        ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            ticker.tick().await;
            tick_once().await;
        }
    });
}

async fn tick_once() {
    let now = now_millis();
    let due: Vec<ScheduleDef> = load()
        .into_iter()
        .filter(|d| d.enabled && d.next_run_at.map(|t| t <= now).unwrap_or(false))
        .collect();
    for def in due {
        if crate::service::is_streaming() {
            // 忙：顺延下一周期，不补跑
            if let Ok(sched) = validate_cron(&def.cron) {
                let next = sched_after_ms(&sched, now_millis());
                let _ = patch_next(&def.id, Some(next));
            }
            continue;
        }
        let d = def.clone();
        tokio::spawn(async move {
            // 标记 running 并顺延 nextRunAt
            let next = validate_cron(&d.cron).ok().map(|s| sched_after_ms(&s, now_millis()));
            let _ = patch_next(&d.id, next);
            run_def(&d).await;
        });
    }
}

fn patch_next(id: &str, next: Option<i64>) -> Result<()> {
    let mut list = load();
    if let Some(def) = list.iter_mut().find(|d| d.id == id) {
        def.next_run_at = next;
    }
    save(&list)
}

/// 单次执行：新建独立会话 + 只读模式跑一轮 + 30 分钟超时；回填消息 id（对齐 ScheduleService.startRun）
pub async fn run_def(def: &ScheduleDef) {
    let started = now_millis();
    let sid = uuid::Uuid::new_v4().to_string();
    // 标记 running
    mark_run(def.id.clone(), ScheduleRun {
        run_at: started,
        status: "running".into(),
        session_id: sid.clone(),
        ..Default::default()
    });
    crate::service::begin_stream(&sid);
    let result = tokio::time::timeout(
        std::time::Duration::from_secs((RUN_TIMEOUT_MINUTES * 60) as u64),
        crate::service::chat::run_schedule_turn(&sid, &def.prompt),
    )
    .await;
    crate::service::end_stream(&sid);

    let (status, summary, user_id, assistant_id, error) = match result {
        Ok(Ok((answer, uid, aid))) => ("ok".to_string(), first_line_80(&answer), uid, aid, None),
        Ok(Err(e)) => ("error".to_string(), String::new(), String::new(), String::new(), Some(format!("{}", e))),
        Err(_) => (
            "error".to_string(),
            String::new(),
            String::new(),
            String::new(),
            Some(format!("执行超时（{} 分钟）", RUN_TIMEOUT_MINUTES)),
        ),
    };
    finish_run(
        &def.id,
        started,
        ScheduleRun {
            run_at: started,
            status: status.clone(),
            duration_ms: now_millis() - started,
            summary,
            session_id: sid,
            user_msg_id: user_id,
            assistant_msg_id: assistant_id,
            error,
        },
        status,
    );
}

fn first_line_80(s: &str) -> String {
    let line = s.lines().find(|l| !l.trim().is_empty()).unwrap_or("");
    crate::util::truncate_plain(line.trim(), 80)
}

fn mark_run(id: String, run: ScheduleRun) {
    let mut list = load();
    if let Some(def) = list.iter_mut().find(|d| d.id == id) {
        def.last_run_at = Some(run.run_at);
        def.last_status = Some("running".into());
        def.runs.insert(0, run);
        def.runs.truncate(MAX_RUNS);
    }
    let _ = save(&list);
}

fn finish_run(id: &str, started: i64, run: ScheduleRun, status: String) {
    let mut list = load();
    if let Some(def) = list.iter_mut().find(|d| d.id == id) {
        def.last_run_at = Some(started);
        def.last_status = Some(status);
        if let Some(first) = def.runs.iter_mut().find(|r| r.run_at == started) {
            *first = run;
        } else {
            def.runs.insert(0, run);
            def.runs.truncate(MAX_RUNS);
        }
    }
    let _ = save(&list);
}

/// 供前端消息级标注：按 (sessionId, userMsgId) 定位（前端消费 ScheduleRun 字段）
pub fn runs_index() -> Vec<(String, String, String)> {
    list()
        .into_iter()
        .flat_map(|d| d.runs.into_iter().map(move |r| (r.session_id.clone(), r.user_msg_id.clone(), d.id.clone())))
        .collect()
}

#[allow(dead_code)]
fn _now_utc() -> chrono::DateTime<Utc> {
    Utc::now()
}
