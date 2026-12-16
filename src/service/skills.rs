//! 技能系统（对齐 core/skill）：目录加载（skill.md 小写 + frontmatter description +
//! references 全文预读 + script 元数据）+ 渐进披露三层工具（selector/loader/reference-reader/script-runner）。

use anyhow::{anyhow, Result};
use async_trait::async_trait;
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;
use std::path::PathBuf;

use crate::tools::{arg_str, FunctionTool, Parameter};
use crate::config;

#[derive(Debug, Clone, Default)]
pub struct SkillScript {
    pub name: String,
    pub description: String,
    pub path: PathBuf,
}

#[derive(Debug, Clone, Default)]
pub struct Skill {
    pub name: String,
    /// 真实文件夹名（global_skills_dir 下的目录名）：API 的 dir 字段与 detail 路径的数据源。
    /// name 是 SKILL.md 首个 H1 显示名，与文件夹名不同——把显示名当目录拼路径必然 404
    pub dir: String,
    pub description: String,
    pub content: String,
    pub references: BTreeMap<String, String>,
    pub scripts: Vec<SkillScript>,
}

/// 目录加载器（对齐 DirectorySkillLoader：必须 skill.md 小写；无变体兼容）
pub fn load_all() -> Vec<Skill> {
    let mut out = Vec::new();
    let root = config::global_skills_dir();
    let Ok(rd) = std::fs::read_dir(&root) else { return out };
    for entry in rd.flatten() {
        let dir = entry.path();
        let skill_md = dir.join("skill.md");
        if !skill_md.is_file() {
            continue; // SKILL.md 大写会被跳过（对齐 Java 无变体兼容）
        }
        let content = std::fs::read_to_string(&skill_md).unwrap_or_default();
        let name = content
            .lines()
            .find_map(|l| l.strip_prefix("# ").map(|s| s.trim().to_string()))
            .unwrap_or_else(|| entry.file_name().to_string_lossy().to_string());
        let description = parse_description(&content);
        let mut references = BTreeMap::new();
        let refs_dir = dir.join("references");
        if refs_dir.is_dir() {
            if let Ok(r_rd) = std::fs::read_dir(&refs_dir) {
                for r in r_rd.flatten() {
                    if r.path().is_file() {
                        if let (Some(fname), Ok(text)) = (
                            r.file_name().to_str().map(|s| s.to_string()),
                            std::fs::read_to_string(r.path()),
                        ) {
                            references.insert(fname, text);
                        }
                    }
                }
            }
        }
        let mut scripts = Vec::new();
        let script_dir = dir.join("script");
        if script_dir.is_dir() {
            if let Ok(s_rd) = std::fs::read_dir(&script_dir) {
                for s in s_rd.flatten() {
                    let p = s.path();
                    let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
                    if matches!(ext.as_str(), "py" | "js") {
                        let base = p.file_stem().unwrap_or_default().to_string_lossy().to_string();
                        let script_name = format!("script_{}_{}", sanitize_skill(&name), base);
                        let description = first_comment(&std::fs::read_to_string(&p).unwrap_or_default());
                        scripts.push(SkillScript { name: script_name, description, path: p });
                    }
                }
            }
        }
        out.push(Skill {
            dir: entry.file_name().to_string_lossy().to_string(),
            name,
            description,
            content,
            references,
            scripts,
        });
    }
    out
}

/// 元数据解析：YAML front matter 的 description；无则取首个非标题非空行截 100 字符
fn parse_description(content: &str) -> String {
    let trimmed = content.trim_start();
    if let Some(rest) = trimmed.strip_prefix("---") {
        if let Some(end) = rest.find("\n---") {
            for line in rest[..end].lines() {
                if let Some(v) = line.trim().strip_prefix("description:") {
                    return v.trim().to_string();
                }
            }
        }
    }
    content
        .lines()
        .map(|l| l.trim())
        .find(|l| !l.is_empty() && !l.starts_with('#'))
        .map(|l| crate::util::truncate_plain(l, 100))
        .unwrap_or_default()
}

/// 脚本首个注释行作描述（跳过 shebang/use strict/编码声明）
fn first_comment(source: &str) -> String {
    for line in source.lines() {
        let t = line.trim();
        if t.starts_with("#!") || t.starts_with("\"use strict\"") || t.starts_with("'use strict'") {
            continue;
        }
        if let Some(rest) = t.strip_prefix("# ") {
            return rest.trim().to_string();
        }
        if let Some(rest) = t.strip_prefix("// ") {
            return rest.trim().to_string();
        }
        if t.is_empty() {
            continue;
        }
        break;
    }
    String::new()
}

fn sanitize_skill(name: &str) -> String {
    name.chars()
        .map(|c| if c.is_alphanumeric() { c } else { '_' })
        .collect::<String>()
        .to_lowercase()
}

fn find_skill<'a>(skills: &'a [Skill], name: &str) -> Option<&'a Skill> {
    skills.iter().find(|s| s.name == name)
}

// ───────────────────────── 四个技能工具 ─────────────────────────

fn skill_list(skills: &[Skill]) -> Value {
    Value::Array(
        skills
            .iter()
            .map(|s| json!({"name": s.name, "description": s.description}))
            .collect(),
    )
}

pub struct SkillSelectorTool {
    pub skills: Vec<Skill>,
}

#[async_trait]
impl FunctionTool for SkillSelectorTool {
    fn name(&self) -> &str {
        "skill_selector"
    }
    fn description(&self) -> &str {
        "列出可用技能（name + description）。当你判断某项任务可能存在匹配技能时，先用本工具发现技能，再用 skill_loader 加载全文。"
    }
    fn parameters(&self) -> Vec<Parameter> {
        vec![]
    }
    fn is_read_only(&self) -> bool {
        true
    }
    async fn execute(&self, _args: &Map<String, Value>) -> String {
        serde_json::to_string(&skill_list(&self.skills)).unwrap_or_else(|_| "[]".into())
    }
}

pub struct SkillLoaderTool {
    pub skills: Vec<Skill>,
}

#[async_trait]
impl FunctionTool for SkillLoaderTool {
    fn name(&self) -> &str {
        "skill_loader"
    }
    fn description(&self) -> &str {
        "加载指定技能的完整内容（skill.md 全文 + 可用脚本与附属文档清单）。name 从 skill_selector 输出中获取。"
    }
    fn parameters(&self) -> Vec<Parameter> {
        vec![Parameter::new("name", "技能名称（来自 skill_selector）", "string", true)]
    }
    fn is_read_only(&self) -> bool {
        true
    }
    async fn execute(&self, args: &Map<String, Value>) -> String {
        let Some(name) = arg_str(args, "name") else {
            return "错误：name 参数不能为空".into();
        };
        match find_skill(&self.skills, &name) {
            Some(s) => {
                let scripts: Vec<Value> = s
                    .scripts
                    .iter()
                    .map(|sc| json!({"name": sc.name, "description": sc.description}))
                    .collect();
                let refs: Vec<String> = s.references.keys().cloned().collect();
                json!({
                    "name": s.name,
                    "content": s.content,
                    "scripts": scripts,
                    "references": refs,
                })
                .to_string()
            }
            None => format!("错误：技能 '{}' 不存在。可用技能：{}", name, list_names(&self.skills)),
        }
    }
}

pub struct SkillReferenceReaderTool {
    pub skills: Vec<Skill>,
}

#[async_trait]
impl FunctionTool for SkillReferenceReaderTool {
    fn name(&self) -> &str {
        "skill_reference_reader"
    }
    fn description(&self) -> &str {
        "读取技能附属文档的全文。skill 与 file 均来自 skill_loader 输出的 references 清单。"
    }
    fn parameters(&self) -> Vec<Parameter> {
        vec![
            Parameter::new("skill", "技能名称", "string", true),
            Parameter::new("file", "附属文档文件名", "string", true),
        ]
    }
    fn is_read_only(&self) -> bool {
        true
    }
    async fn execute(&self, args: &Map<String, Value>) -> String {
        let (Some(skill), Some(file)) = (arg_str(args, "skill"), arg_str(args, "file")) else {
            return "错误：skill 与 file 参数不能为空".into();
        };
        match find_skill(&self.skills, &skill).and_then(|s| s.references.get(&file)) {
            Some(content) => content.clone(),
            None => format!("错误：附属文档不存在。可用：{}", find_skill(&self.skills, &skill).map(|s| s.references.keys().cloned().collect::<Vec<_>>().join(", ")).unwrap_or_default()),
        }
    }
}

pub struct SkillScriptRunnerTool {
    pub skills: Vec<Skill>,
}

#[async_trait]
impl FunctionTool for SkillScriptRunnerTool {
    fn name(&self) -> &str {
        "skill_script_runner"
    }
    fn description(&self) -> &str {
        "执行技能脚本（.py 用 Python、.js 用 Node.js），参数以 JSON 经 stdin 传入，stdout 为结果。脚本名来自 skill_loader 的 scripts 清单。"
    }
    fn parameters(&self) -> Vec<Parameter> {
        vec![
            Parameter::new("skill", "技能名称", "string", true),
            Parameter::new("script", "脚本名（来自 skill_loader 的 scripts）", "string", true),
            Parameter::new("arguments", "脚本参数（JSON 对象，可选）", "object", false),
        ]
    }
    async fn execute(&self, args: &Map<String, Value>) -> String {
        let (Some(skill), Some(script)) = (arg_str(args, "skill"), arg_str(args, "script")) else {
            return "错误：skill 与 script 参数不能为空".into();
        };
        let Some(s) = find_skill(&self.skills, &skill) else {
            return format!("错误：技能 '{}' 不存在", skill);
        };
        let Some(sc) = s.scripts.iter().find(|x| x.name == script) else {
            return format!(
                "错误：脚本 '{}' 不存在。可用：{}",
                script,
                s.scripts.iter().map(|x| x.name.clone()).collect::<Vec<_>>().join(", ")
            );
        };
        let arguments = args.get("arguments").cloned().unwrap_or(Value::Object(Map::new()));
        let interpreter = if sc.path.extension().and_then(|e| e.to_str()) == Some("js") {
            if which("node").unwrap_or(false) {
                "node"
            } else {
                return "错误：未找到 node 解释器，无法执行该脚本".into();
            }
        } else if which("python").unwrap_or(false) {
            "python"
        } else if which("python3").unwrap_or(false) {
            "python3"
        } else {
            return "错误：未找到 python 解释器，无法执行该脚本".into();
        };
        let mut cmd = tokio::process::Command::new(interpreter);
        crate::util::hide_window_tokio(&mut cmd); // GUI 桌面进程 spawn node/python 会闪控制台窗
        cmd.arg(&sc.path).stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped());
        let mut child = match cmd.spawn() {
            Ok(c) => c,
            Err(e) => return format!("错误：脚本启动失败 - {}", e),
        };
        use tokio::io::AsyncWriteExt;
        if let Some(mut stdin) = child.stdin.take() {
            let _ = stdin.write_all(serde_json::to_string(&arguments).unwrap_or_default().as_bytes()).await;
            drop(stdin);
        }
        match tokio::time::timeout(std::time::Duration::from_secs(30), child.wait_with_output()).await {
            Ok(Ok(out)) => {
                let stdout = String::from_utf8_lossy(&out.stdout);
                let stderr = String::from_utf8_lossy(&out.stderr);
                if out.status.success() {
                    if stderr.trim().is_empty() {
                        stdout.to_string()
                    } else {
                        format!("{}\n[stderr]\n{}", stdout, stderr)
                    }
                } else {
                    format!("脚本执行失败（退出码 {:?}）:\n{}", out.status.code(), stderr)
                }
            }
            Ok(Err(e)) => format!("错误：脚本执行失败 - {}", e),
            Err(_) => "错误：脚本执行超时（30秒）".into(),
        }
    }
}

fn which(cmd: &str) -> Result<bool, ()> {
    let mut c = std::process::Command::new(cmd);
    c.arg("--version");
    crate::util::hide_window(&mut c); // 探测解释器同样不能闪窗
    let out = c.output();
    Ok(out.is_ok())
}

fn list_names(skills: &[Skill]) -> String {
    skills.iter().map(|s| s.name.clone()).collect::<Vec<_>>().join(", ")
}

/// 注册辅助：技能列表空时只注册 selector（对齐「无技能时摘除加载类」+ selector 常驻）
pub fn build_skill_tools(skills: &[Skill]) -> Vec<std::sync::Arc<dyn FunctionTool>> {
    let mut out: Vec<std::sync::Arc<dyn FunctionTool>> = vec![
        std::sync::Arc::new(SkillSelectorTool { skills: skills.to_vec() }),
    ];
    if !skills.is_empty() {
        out.push(std::sync::Arc::new(SkillLoaderTool { skills: skills.to_vec() }));
        out.push(std::sync::Arc::new(SkillReferenceReaderTool { skills: skills.to_vec() }));
        out.push(std::sync::Arc::new(SkillScriptRunnerTool { skills: skills.to_vec() }));
    }
    out
}

/// 热重载（删除/安装技能后调用）
pub fn reload_skills() -> Result<Vec<Skill>> {
    let skills = load_all();
    if skills.is_empty() && !config::global_skills_dir().exists() {
        std::fs::create_dir_all(config::global_skills_dir()).map_err(|e| anyhow!("创建技能目录失败: {}", e))?;
    }
    Ok(skills)
}
