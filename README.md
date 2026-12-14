<div align="center">

# Nanuk

**本地优先的 AI 编码助手（Rust 单二进制）**

*ReAct 智能体 × MCP 工具链，一套后端四种形态：桌面 · Web · TUI · CLI*

[![Version](https://img.shields.io/badge/version-0.1.0-blue.svg)](https://github.com/lunar-landing/nanuk/releases/latest)
[![License](https://img.shields.io/badge/License-Apache%202.0-blue.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/Rust-stable-orange.svg)](https://www.rust-lang.org/)
[![Tauri](https://img.shields.io/badge/Tauri-2-green.svg)](https://tauri.app/)
[![Vue](https://img.shields.io/badge/Vue-3-brightgreen.svg)](https://vuejs.org/)
[![MCP](https://img.shields.io/badge/MCP-Protocol-purple.svg)](https://modelcontextprotocol.io/)

[快速开始](#-快速开始) · [运行形态](#-运行形态) · [界面一览](#-界面一览) · [构建](#-构建)

</div>

---

## 概览

Nanuk 是一个本地优先的 AI 编码助手：单个 Rust 二进制默认以 serve 模式常驻，提供 REST/SSE 服务与 Web 界面，同一后端承载 TUI / CLI 两种终端形态，桌面形态由 Tauri 2 壳（`nanuk-desktop`）承载。

- **ReAct 智能体循环**：内置 read / write / edit / glob / grep / bash / web_fetch 工具，支持 MCP 工具接入，迭代上限可配（默认 100，范围 1~1000）
- **多模型接入**：内置智谱 / DashScope / OpenAI / DeepSeek / Claude / Moonshot（Kimi）/ 火山方舟（豆包）/ SiliconFlow / Gemini / OpenRouter / Ollama 本地 十一家预设，另有自定义 OpenAI 兼容端点
- **上下文自动压缩**：预算按当前模型推导，流式输出（SSE）全程可观测；输入框常驻占用条（含 70% 压缩触发线刻度与构成占比明细）
- **完整产品面**：多会话管理、工作区绑定与切换、附件（图片/PDF/Word/文本）、资料中心、长期记忆、定时任务（6 段 cron）、技能市场（联网搜索一键安装）、AGENT.md 基准提示词、编辑重发 / 继续 / 导出 Markdown
- **桌面宠物**：悬浮桌面的任务伙伴（默认「牛哞」，可切经典白熊），按任务状态自动切换待机 / 思考 / 干活动画，头顶多气泡实时滚动每个并行任务的输入与回答，支持拖拽记忆位置、单卡停止、右键菜单
- **桌面通知与在线更新**：会话回复 / 定时任务完成弹系统通知；内置更新检查（Gitee Release + 签名安装包），设置→关于一键升级
- **本地优先**：数据全部落在 `~/.nanuk/`，无云端依赖；前端资源全部 npm 本地化，桌面版离线可用

## 界面一览

**桌面全景**——会话任务交付与工作区面板并排：改稿说明、文件多签、PPT 页预览一屏完成：

<picture>
  <img src="docs/images/desktop-dark.png" alt="桌面全景：左侧会话流（任务完成与文件变更说明），右侧工作区面板打开《Nanuk-项目年报.pptx》逐页预览" width="960">
</picture>

**欢迎页与多会话管理**——按时间分组的会话列表、全局搜索（Ctrl+K）、用量热力条：

<picture>
  <img src="docs/images/welcome-dark.png" alt="欢迎页：Nanuk 北极熊标识、居中输入台、近 30 日用量热力条与按时间分组的会话列表" width="960">
</picture>

**工作区面板**——文件树 / 审查 / 浏览器三页签，随会话绑定工作区：

<picture>
  <img src="docs/images/workspace-dark.png" alt="工作区面板：文件树、审查变更与内置浏览器三个页签，随会话绑定显示项目目录" width="960">
</picture>

**聊天位文件预览**——点击工作区文件在聊天区位置以多标签页打开，行号高亮阅读：

<picture>
  <img src="docs/images/preview-dark.png" alt="聊天位文件预览：Cargo.toml 以多标签页形式在聊天区位置打开，行号高亮显示源码" width="960">
</picture>

**设置中心**——模型 / MCP / 系统 / 工具 / 技能 / 记忆 / 通知 / 归档 / 个性 / 宠物 / 关于 十一页整栏视图：

<picture>
  <img src="docs/images/settings-dark.png" alt="设置中心：左侧分组菜单（服务/扩展/其他），模型页展示厂商卡与脱敏令牌" width="960">
</picture>

**桌面宠物**——悬浮桌面的任务伙伴，头顶气泡实时滚动并行任务的输入、思考与回答，完成蹦跳庆祝、点击隐去：

桌面形态启动后自动出现，可按住拖到桌面任意位置（位置自动记忆）；气泡内每张任务卡对应一个并行会话，右上角红色方块可单独停止该任务。宠物设置（开关 / 气泡 / 形象切换）在 设置→宠物。

## 🚀 快速开始

环境要求：Rust 稳定工具链（edition 2021）；前端开发或构建桌面安装包时需要 Node.js `^20.19.0 || >=22.12.0`。

```bash
git clone https://gitee.com/lunarlanding/nanuk.git
cd nanuk
cargo build --release
./target/release/nanuk init    # 初始化向导：选厂商 + 填 API Key + 定模型
./target/release/nanuk         # 默认 serve 模式，浏览器打开 http://localhost:9090
```

公共参数：`-w, --workspace <路径>` 指定工作区（serve 模式缺省复用最近打开的工作区），`-p, --port <端口>` 默认 9090。

## 运行形态

四种形态共用一个后端；终端形态经 `ServeManager` 自动拉起常驻服务后走 HTTP/SSE。

| 形态 | 启动方式 | 说明 |
| --- | --- | --- |
| serve（默认） | `nanuk` 或 `nanuk serve` | REST/SSE API + Web 页面 + 定时任务调度常驻服务 |
| TUI | `nanuk --tui` | 终端交互界面，输出排版对齐 Java 版 TUI |
| CLI | `nanuk --cli` | 交互式 REPL |
| 桌面 | `nanuk-desktop` 安装包 | Tauri 2 壳，窗口 + WebView 内嵌 serve 与页面 |

## 构建

### 前端（ui/）

```bash
cd ui
npm install
npm run dev       # dev server 端口 5273，/api 代理到 http://localhost:9090（QUALIA_BACKEND 可覆盖）
npm run build     # 产物输出 ui/dist
```

Vue 3 + Vite + TypeScript + Pinia + vue-i18n，构建前自动跑 vue-tsc 类型检查；FontAwesome / highlight.js / 字体均为 npm 本地资源，无 CDN 依赖。Web 界面支持明暗双主题与中英双语。

### 桌面壳（desktop/nanuk-desktop）

Tauri 2 工程，`src-tauri` 以路径依赖引用本仓库 `nanuk` crate，在进程内嵌 serve 服务；窗口加载内嵌端口，页面由磁盘伺服 `ui/dist`——改前端只需 `npm run build` 后刷新窗口，改 Rust 才需要重建桌面壳。用 Tauri CLI 执行 `cargo tauri build` 可产出 msi / nsis 安装包（Windows）。

## 数据与配置

全局数据根在 `~/.nanuk/`：

```
~/.nanuk/
  config.json     # 全局配置（模型厂商 / Key / 参数，init 向导写入；含桌面宠物偏好）
  AGENT.md        # 基准提示词，新会话生效
  skills/         # 已安装技能
  sessions/       # 会话数据（含附件）
  workspaces/     # 工作区记录
  materials/      # 资料中心
  memories.json   # 长期记忆
  schedules.json  # 定时任务
  pet-pos.json    # 桌面宠物位置记忆
```

旧版 `~/.qualia/code` 数据在首次运行时一次性合并迁移（仅当目标项缺失时复制）。

## 代码结构

```
src/        # 单 crate 分层：框架层 agent/model/context/memory/mcp/parser/tools/util
            #   产品层 service/server，终端形态 tui/cli，入口 main.rs
ui/         # Vue 3 前端工程（Web 界面）
desktop/    # Tauri 2 桌面壳
docs/       # 使用手册、架构文档与设计稿
tests/      # golden 解析回归、bash/网络冒烟、MCP 与技能探针
```

## 文档

- [使用手册](docs/usage-guide.html)
- [核心架构与逻辑](docs/architecture.html)
- [对照 Java 版的优势与体量](docs/pharos-advantages.html)

## 测试

```bash
cargo test
```

## License

This project is licensed under the [Apache License 2.0](LICENSE).
