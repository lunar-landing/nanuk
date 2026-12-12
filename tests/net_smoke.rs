//! 真实搜索冒烟（#[ignore]：联网；验证 scraping 工具端到端返回）。

use nanook::tools::FunctionTool;

#[tokio::test]
#[ignore]
async fn 真实搜索_百度() {
    // 五合一 web_search：engine=baidu 指定百度引擎（api_key 仅 tavily 需要，链式引擎留空即可）
    let t = nanook::tools::net::WebSearchTool { api_key: String::new() };
    let mut args = serde_json::Map::new();
    args.insert("query".into(), serde_json::json!("Rust 编程语言"));
    args.insert("engine".into(), serde_json::json!("baidu"));
    let out = t.execute(&args).await;
    println!("web_search(baidu) 输出前300字：{}", out.chars().take(300).collect::<String>());
    assert!(out.contains("搜索结果") || out.contains("未搜索到"), "应返回结构化输出");
}

#[tokio::test]
#[ignore]
async fn 真实抓取_web_fetch() {
    let t = nanook::tools::net::WebFetchTool;
    let mut args = serde_json::Map::new();
    args.insert("url".into(), serde_json::json!("https://www.rust-lang.org"));
    let out = t.execute(&args).await;
    println!("web_fetch 输出前300字：{}", out.chars().take(300).collect::<String>());
    assert!(out.len() > 50, "应抓到正文");
}
