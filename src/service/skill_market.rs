//! 技能市场（对齐 SkillMarketService.java）：skills.sh 搜索代理 + GitHub zipball 安装（zip 防穿越）。

use anyhow::{anyhow, Result};
use serde_json::Value;

const MARKET_BASE: &str = "https://skills.sh";
const CODELOAD: &str = "https://codeload.github.com";

/// 市场搜索（代理 skills.sh，标注本地 installed）
pub async fn search(query: &str) -> Result<Vec<Value>> {
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(15))
        .build()
        .unwrap_or_default();
    let url = format!("{}/api/search?q={}", MARKET_BASE, urlencode(query));
    let resp = client.get(&url).send().await.map_err(|e| anyhow!("市场搜索失败: {}", e))?;
    if !resp.status().is_success() {
        return Err(anyhow!("市场搜索失败: HTTP {}", resp.status().as_u16()));
    }
    let v: Value = resp.json().await.map_err(|e| anyhow!("市场响应解析失败: {}", e))?;
    // skills.sh 实测响应 = {"query","searchType","skills":[...]}：优先 skills 字段，
    // 顶层数组 / results 字段保留兼容（上游改版兜底）
    let items = v["skills"]
        .as_array()
        .cloned()
        .or_else(|| v.as_array().cloned())
        .or_else(|| v["results"].as_array().cloned())
        .unwrap_or_default();
    let installed_names: Vec<String> = list_installed();
    Ok(items
        .into_iter()
        .map(|mut item| {
            let skill_id = item["skillId"].as_str().or(item["id"].as_str()).unwrap_or_default().to_string();
            let installed = installed_names.iter().any(|n| *n == skill_id);
            item["installed"] = Value::Bool(installed);
            item["installable"] = Value::Bool(true);
            item
        })
        .collect())
}

fn list_installed() -> Vec<String> {
    let mut out = Vec::new();
    if let Ok(rd) = std::fs::read_dir(crate::config::global_skills_dir()) {
        for e in rd.flatten() {
            if e.path().join("skill.md").is_file() || e.path().join("SKILL.md").is_file() {
                out.push(e.file_name().to_string_lossy().to_string());
            }
        }
    }
    out
}

fn urlencode(s: &str) -> String {
    let mut out = String::new();
    for b in s.as_bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(*b as char),
            _ => out.push_str(&format!("%{:02X}", b)),
        }
    }
    out
}

/// 安装：id 三段式 owner/repo/skillId；zipball 中定位 {skillId}/(skill|SKILL).md 所在目录解压
pub async fn install(id: &str) -> Result<String> {
    let parts: Vec<&str> = id.split('/').collect();
    if parts.len() != 3 || parts.iter().any(|p| p.is_empty() || *p == "." || *p == ".." || p.contains('\\')) {
        return Err(anyhow!("技能 id 格式应为 owner/repo/skillId"));
    }
    let (owner, repo, skill_id) = (parts[0], parts[1], parts[2]);
    let target = crate::config::global_skills_dir().join(skill_id);
    if target.exists() {
        return Err(anyhow!("技能 '{}' 已安装", skill_id));
    }

    let zipball_url = format!("{}/{}/{}/zip/HEAD", CODELOAD, owner, repo);
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(120))
        .build()
        .unwrap_or_default();
    let bytes = client
        .get(&zipball_url)
        .send()
        .await
        .map_err(|e| anyhow!("下载 zipball 失败: {}", e))?
        .error_for_status()
        .map_err(|e| anyhow!("下载 zipball 失败: {}", e))?
        .bytes()
        .await
        .map_err(|e| anyhow!("读取 zipball 失败: {}", e))?;

    let cursor = std::io::Cursor::new(bytes.to_vec());
    let mut archive = zip::ZipArchive::new(cursor).map_err(|e| anyhow!("zip 解包失败: {}", e))?;

    // 在 zip 中定位技能目录（兼容 skill.md / SKILL.md）。
    // 优先：某 skill.md 的父目录名 == skillId（monorepo 精确匹配）；
    // 回退：整个 zip 只有唯一 skill.md = 单技能仓库（仓库根即技能根，目录名 = {repo}-{branch} 与
    // skillId 无关，如 skills.sh 常见的 ip-as-logo-skill 仓库），直接采用该目录，避免装错多技能包。
    let mut skill_prefix: Option<String> = None;
    let mut md_prefixes: Vec<String> = Vec::new();
    for i in 0..archive.len() {
        let entry = archive.by_index(i).map_err(|e| anyhow!("zip 读取失败: {}", e))?;
        let name = entry.name().to_string();
        let lower = name.to_lowercase();
        if lower.ends_with("/skill.md") || lower == "skill.md" {
            match name.rsplit_once('/') {
                Some((p, _)) => {
                    let dir_name = p.rsplit('/').next().unwrap_or("").to_string();
                    if dir_name.eq_ignore_ascii_case(skill_id) {
                        skill_prefix = Some(p.to_string());
                        break;
                    }
                    md_prefixes.push(p.to_string());
                }
                None => md_prefixes.push(String::new()), // skill.md 在 zip 根
            }
        }
    }
    if skill_prefix.is_none() && md_prefixes.len() == 1 {
        skill_prefix = md_prefixes.pop();
    }
    let Some(prefix) = skill_prefix else {
        return Err(anyhow!("zip 中未找到技能目录 {}", skill_id));
    };

    // 解压该目录到 skills/{skillId}（防 zip-slip：目标路径必须落在 target 内）
    std::fs::create_dir_all(&target)?;
    // canonicalize 返回 \\?\ verbatim 路径，与普通 join 路径 starts_with 永不匹配（误杀全部条目）→ 剥前缀
    let target_abs = crate::service::data_store::strip_verbatim(std::fs::canonicalize(&target)?);
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).map_err(|e| anyhow!("zip 读取失败: {}", e))?;
        let name = entry.name().to_string();
        // prefix 为空 = 技能根在 zip 根（单技能仓库无外壳目录）：取全部条目
        let rel = if prefix.is_empty() {
            if name.ends_with('/') { continue; }
            name.clone()
        } else {
            if !name.starts_with(&format!("{}/", prefix)) || name == format!("{}/", prefix) {
                continue;
            }
            name[prefix.len() + 1..].to_string()
        };
        if rel.is_empty() { continue; }
        let out_path = target.join(rel.replace('\\', "/"));
        if !out_path.starts_with(&target_abs) {
            return Err(anyhow!("zip 路径穿越拦截: {}", name));
        }
        if entry.is_dir() {
            std::fs::create_dir_all(&out_path)?;
        } else {
            if let Some(p) = out_path.parent() {
                std::fs::create_dir_all(p)?;
            }
            let mut out = std::fs::File::create(&out_path)?;
            std::io::copy(&mut entry, &mut out)?;
        }
    }
    // 归一化为小写 skill.md（loader 只认小写）
    let sk = target.join("skill.md");
    let sk_upper = target.join("SKILL.md");
    if sk_upper.exists() && !sk.exists() {
        let _ = std::fs::rename(&sk_upper, &sk);
    }
    Ok(skill_id.to_string())
}

/// 本地删除（对齐 DELETE /api/config/skills/{name}）
pub fn uninstall(name: &str) -> Result<String> {
    let target = crate::config::global_skills_dir().join(name);
    if !target.is_dir() {
        return Err(anyhow!("技能 '{}' 不存在", name));
    }
    std::fs::remove_dir_all(&target)?;
    // 清 disabledSkills
    let mut cfg = crate::config::Config::load()?;
    cfg.disabled_skills.retain(|s| s != name);
    cfg.save()?;
    Ok(name.to_string())
}
