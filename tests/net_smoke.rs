//! 真实搜索冒烟（#[ignore]：联网；验证 scraping 工具端到端返回）。

use qualia_code::tools::FunctionTool;

#[tokio::test]
#[ignore]
async fn 真实搜索_百度() {
    let t = qualia_code::tools::net::BaiduSearchTool;
    let mut args = serde_json::Map::new();
    args.insert("query".into(), serde_json::json!("Rust 编程语言"));
    let out = t.execute(&args).await;
    println!("baidu 输出前300字：{}", out.chars().take(300).collect::<String>());
    assert!(out.contains("搜索结果") || out.contains("未搜索到"), "应返回结构化输出");
}

#[tokio::test]
#[ignore]
async fn 真实抓取_web_fetch() {
    let t = qualia_code::tools::net::WebFetchTool;
    let mut args = serde_json::Map::new();
    args.insert("url".into(), serde_json::json!("https://www.rust-lang.org"));
    let out = t.execute(&args).await;
    println!("web_fetch 输出前300字：{}", out.chars().take(300).collect::<String>());
    assert!(out.len() > 50, "应抓到正文");
}
