//! 技能系统验证（自建临时技能目录，测完全清）：loader 元数据解析 + 脚本引擎（node）真执行。

use serde_json::json;

#[tokio::test]
async fn 技能_加载与脚本执行_全链路() {
    let root = std::env::temp_dir().join(format!("qualia-skill-probe-{}", std::process::id()));
    let dir = root.join("probe-skill");
    std::fs::create_dir_all(dir.join("script")).unwrap();
    std::fs::create_dir_all(dir.join("references")).unwrap();
    std::fs::write(
        dir.join("skill.md"),
        "---\ndescription: 探针技能，验证后即删\n---\n\n# 探针技能\n\n这是探针正文。\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("script").join("hello.js"),
        "// 回显 stdin JSON 的 text 字段\nconst chunks=[];process.stdin.on('data',c=>chunks.push(c));process.stdin.on('end',()=>{const a=JSON.parse(Buffer.concat(chunks).toString());console.log('hello: '+a.text)});\n",
    )
    .unwrap();
    std::fs::write(dir.join("references").join("guide.md"), "探针附属文档内容").unwrap();

    // loader：临时技能目录需在全局 skills 根之下（loader 只扫全局目录），改用全局目录注入探针子目录
    let skills_root = qualia_code::config::global_skills_dir();
    std::fs::create_dir_all(&skills_root).unwrap();
    let probe = skills_root.join("__probe_skill__");
    let _ = std::fs::remove_dir_all(&probe);
    std::fs::create_dir_all(probe.join("script")).unwrap();
    std::fs::create_dir_all(probe.join("references")).unwrap();
    std::fs::write(
        probe.join("skill.md"),
        "---\ndescription: 探针技能，验证后即删\n---\n\n# 探针技能\n\n探针正文。\n",
    )
    .unwrap();
    std::fs::write(
        probe.join("script").join("hello.js"),
        "// 回显 stdin JSON 的 text 字段\nconst chunks=[];process.stdin.on('data',c=>chunks.push(c));process.stdin.on('end',()=>{const a=JSON.parse(Buffer.concat(chunks).toString());console.log('hello: '+a.text)});\n",
    )
    .unwrap();
    std::fs::write(probe.join("references").join("guide.md"), "探针附属文档内容").unwrap();

    let skills = qualia_code::service::skills::load_all();
    let s = skills.iter().find(|s| s.name == "探针技能").expect("探针技能应被加载");
    assert_eq!(s.description, "探针技能，验证后即删", "frontmatter description 解析");
    assert!(s.content.contains("探针正文"));
    assert_eq!(s.references.get("guide.md").map(|x| x.as_str()), Some("探针附属文档内容"));
    assert_eq!(s.scripts.len(), 1);
    assert!(s.scripts[0].name.starts_with("script_探针技能_hello") || s.scripts[0].name.contains("hello"));

    // script-runner 真执行（node 引擎 + stdin JSON）
    let runner = qualia_code::service::skills::SkillScriptRunnerTool { skills: skills.clone() };
    let mut args = serde_json::Map::new();
    args.insert("skill".into(), json!("探针技能"));
    args.insert("script".into(), json!(s.scripts[0].name.clone()));
    args.insert("arguments".into(), json!({"text": "世界"}));
    let out = runner.execute(&args).await;
    assert!(out.contains("hello: 世界"), "脚本真执行输出：{}", out);

    // 清理
    let _ = std::fs::remove_dir_all(&probe);
    let _ = std::fs::remove_dir_all(&root);
    println!("技能全链路验证通过");
}

use qualia_code::tools::FunctionTool;
