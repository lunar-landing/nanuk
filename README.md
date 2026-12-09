# Pharos

本地优先的 AI 编码助手（Rust 实现，v0.3.0）。单二进制 `pharos` 默认以 serve 模式提供 REST/SSE 服务与 Web 界面，同一后端承载 TUI / CLI 两种终端形态，桌面形态由独立 Tauri 安装包（`pharos-desktop`）承载。行为面对齐 Java qualia-code 0.2.0。

## 功能特性

- 四种形态共用一个后端：serve（默认，Web + API + 定时任务调度）、`--tui` 终端界面、`--cli` 交互 REPL、Tauri 桌面壳，终端形态经 `ServeManager` 自动拉起常驻服务后走 HTTP/SSE
- ReAct 智能体循环：内置工具 read / write / edit / glob / grep / bash / web_fetch，支持 MCP 工具接入，迭代上限 `maxIterations` 可配（默认 100，范围 1~1000）
- 上下文超限自动压缩，预算按当前模型推导，流式输出（SSE）全程可观测
- 产品面能力：会话管理、多工作区切换、附件、资料中心（知识库树/文章/原件）、长期记忆（增删改查 + 启停）、定时任务（cron）、技能与技能市场（搜索/安装）、AGENT.md 基准提示词
- 模型厂商：内置 dashscope / openai / deepseek / zhipu / claude 预设，支持自定义 OpenAI 兼容端点

## 快速开始

环境要求：Rust 稳定工具链（edition 2021）；前端开发或构建桌面安装包时需要 Node.js `^20.19.0 || >=22.12.0`。

```bash
cargo build --release
./target/release/pharos init    # 初始化向导：选厂商 + 填 API Key + 定模型
./target/release/pharos         # 默认 serve 模式，浏览器打开 http://localhost:9090
```

公共参数：`-w, --workspace <路径>` 指定工作区（serve 模式缺省复用最近打开的工作区），`-p, --port <端口>` 默认 9090。

## 运行形态

| 形态 | 启动方式 | 说明 |
| --- | --- | --- |
| serve（默认） | `pharos` 或 `pharos serve` | REST/SSE API + Web 页面 + 定时任务调度常驻服务 |
| TUI | `pharos --tui` | 终端交互界面，输出排版对齐 Java 版 TUI |
| CLI | `pharos --cli` | 交互式 REPL |
| 桌面 | `pharos-desktop` 安装包 | Tauri 2 壳，窗口 + WebView 内嵌 serve 与页面 |

## 前端开发（ui/）

```bash
cd ui
npm install
npm run dev       # dev server 端口 5273，/api 代理到 http://localhost:9090（QUALIA_BACKEND 可覆盖）
npm run build     # 产物输出 ui/dist，桌面壳以此目录为 frontendDist
```

Vue 3 + Vite + TypeScript + Pinia + vue-i18n，构建前自动跑 vue-tsc 类型检查；FontAwesome / highlight.js / 字体均为 npm 本地资源，无 CDN 依赖，桌面版离线可用。

## 桌面壳（desktop/pharos-desktop）

Tauri 2 工程，`src-tauri` 直接依赖本仓库 `pharos` crate，在进程内嵌 serve 服务，页面取 `ui/dist`（编译期嵌入，前端改动后需先 `npm run build` 再重建桌面壳）。用 Tauri CLI 执行 `cargo tauri build` 可产出 msi / nsis 安装包（Windows）。

## 数据与配置

全局数据根在 `~/.pharos/`：

```
~/.pharos/
  config.json     # 全局配置（模型厂商 / Key / 参数，init 向导写入）
  AGENT.md        # 基准提示词，新会话生效
  skills/         # 已安装技能
  sessions/       # 会话数据
  workspaces/     # 工作区记录
```

旧版 `~/.qualia/code` 数据在首次运行时一次性合并迁移（仅当目标项缺失时复制）。

## 代码结构

```
src/        # 单 crate 分层：框架层 agent/model/context/memory/mcp/parser/tools/util
            #   产品层 service/server，终端形态 tui/cli，入口 main.rs
ui/         # Vue 3 前端工程（Pharos 的 Web 界面）
desktop/    # Tauri 2 桌面壳
docs/       # 使用手册、架构文档与原型稿
tests/      # golden 解析回归、bash/网络冒烟、MCP 与技能探针
```

## 文档

- [使用手册（v0.3.0）](docs/usage-guide.html)
- [核心架构与逻辑](docs/architecture.html)

## 测试

```bash
cargo test
```

## License

Apache-2.0
