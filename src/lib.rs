//! Nanuk — 本地 AI 编码助手（Rust 实现，对齐 Java qualia-code 0.2.0 行为面）。
//!
//! 单 crate 分层（方案 C）：框架层模块在 agent/model/memory/tools/...，
//! 产品层在 service/server，终端形态在 tui/cli，入口在 main.rs。

pub mod agent;
pub mod cli;
pub mod compact;
pub mod config;
pub mod context;
pub mod file_mutation;
pub mod memory;
pub mod mcp;
pub mod model;
pub mod parser;
pub mod secrets;
pub mod serve_client;
pub mod server;
pub mod service;
pub mod tui;
pub mod tools;
pub mod truncate;
pub mod usage;
pub mod util;

pub const VERSION: &str = "0.3.0";
