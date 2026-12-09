//! MCP 客户端集成测试（#[ignore]：需先启动 tests/mcp_probe_server.js）。
//! 验证 streamable-http 全链路：initialize → tools/list → tools/call。
#![allow(non_snake_case)]

use qualia_code::mcp::{McpClient, McpTransport};

#[tokio::test]
#[ignore]
async fn mcp_探针_三步全链路() {
    let transport = McpTransport::StreamableHttp {
        url: "http://127.0.0.1:18099/mcp".into(),
        headers: std::collections::HashMap::new(),
    };
    let client = McpClient::connect(transport)
        .await
        .expect("MCP 连接失败");
    let tools = client.tools().await;
    assert_eq!(tools.len(), 1, "tools/list 应返回 1 个探针工具");
    assert_eq!(tools[0].name, "probe_echo");
    let out = client
        .call_tool("probe_echo", serde_json::json!({"text": "你好"}))
        .await
        .expect("tools/call 失败");
    assert_eq!(out.trim(), "echo: 你好");
}
