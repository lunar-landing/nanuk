<div align="center">

<br />

<img src="ui/public/brand-512.png" height="80" alt="Nanuk"/>

<br />

# Nanuk

<h4>本 地 优 先 的 AI 编 码 助 手</h4>

*ReAct 智能体 × MCP 工具链，一套后端四种形态：桌面 · Web · TUI · CLI*

[Gitee](https://gitee.com/lunarlanding/nanuk) | [GitHub](https://github.com/lunar-landing/nanuk) | [发行版](https://github.com/lunar-landing/nanuk/releases/latest) | [使用手册](docs/usage-guide.html)

[![Version](https://img.shields.io/badge/version-0.1.0-blue.svg?style=flat-square)](https://github.com/lunar-landing/nanuk/releases/latest)
[![License](https://img.shields.io/badge/License-Apache%202.0-blue.svg?style=flat-square)](LICENSE)
[![Rust](https://img.shields.io/badge/Rust-stable-orange.svg?style=flat-square)](https://www.rust-lang.org/)
[![Tauri](https://img.shields.io/badge/Tauri-2-green.svg?style=flat-square)](https://tauri.app/)
[![Vue](https://img.shields.io/badge/Vue-3-brightgreen.svg?style=flat-square)](https://vuejs.org/)
[![MCP](https://img.shields.io/badge/MCP-Protocol-purple.svg?style=flat-square)](https://modelcontextprotocol.io/)

**[📖 使用手册 »](docs/usage-guide.html)**

</div>

---

## 项目介绍

Nanuk 是一个本地优先的 AI 编码助手：单个 Rust 二进制默认以 serve 模式常驻，提供 REST/SSE 服务与 Web 界面；同一后端承载 TUI / CLI 两种终端形态；桌面形态由 Tauri 2 壳（`nanuk-desktop`）承载。数据全部落在本地 `~/.nanuk/`，无云端依赖。

## 🌟 特性

- **ReAct 智能体循环** — 内置 read / write / edit / glob / grep / bash / web_fetch 工具，支持 MCP 工具接入，迭代上限可配（默认 100，范围 1~1000）。
- **多模型接入** — 内置智谱 / DashScope / OpenAI / DeepSeek / Claude / Moonshot（Kimi）/ 火山方舟（豆包）/ SiliconFlow / Gemini / OpenRouter / Ollama 十一家预设，另有自定义 OpenAI 兼容端点。
- **上下文自动压缩** — 预算按当前模型推导，流式输出（SSE）全程可观测；输入框常驻占用条，含 70% 压缩触发线刻度与构成占比明细。
- **完整产品面** — 多会话管理、工作区绑定与切换、附件（图片 / PDF / Word / 文本）、资料中心、长期记忆、定时任务（6 段 cron）、技能市场（联网搜索一键安装）、AGENT.md 基准提示词、编辑重发 / 继续 / 导出 Markdown。
- **桌面宠物** — 悬浮桌面的任务伙伴（默认「牛哞」，可切经典白熊），按任务状态自动切换动画（待机 / 思考 / 干活 / 完成蹦跳庆祝），头顶气泡实时滚动每个并行任务的输入与回答；支持拖拽记忆位置、单卡停止、右键菜单与点击隐去，设置项在 设置→宠物。
- **桌面通知与在线更新** — 会话回复 / 定时任务完成弹系统通知；内置更新检查（Gitee Release + 签名安装包），设置→关于 一键升级。
- **本地优先** — 数据全部落在 `~/.nanuk/`，无云端依赖；前端资源全部 npm 本地化，桌面版离线可用。

## 界面一览

**桌面全景** — 会话任务交付与工作区面板并排：改稿说明、文件多签、PPT 页预览一屏完成

<img src="docs/images/desktop-dark.png" width="960" alt="桌面全景：左侧会话流（任务完成与文件变更说明），右侧工作区面板打开《Nanuk-项目年报.pptx》逐页预览"/>

**欢迎页与多会话管理** — 按时间分组的会话列表、全局搜索（Ctrl+K）、用量热力条

<img src="docs/images/welcome-dark.png" width="960" alt="欢迎页：Nanuk 北极熊标识、居中输入台、近 30 日用量热力条与按时间分组的会话列表"/>

**工作区面板** — 文件树 / 审查 / 浏览器三页签，随会话绑定工作区

<img src="docs/images/workspace-dark.png" width="960" alt="工作区面板：文件树、审查变更与内置浏览器三个页签，随会话绑定显示项目目录"/>

**聊天位文件预览** — 点击工作区文件在聊天区位置以多标签页打开，行号高亮阅读

<img src="docs/images/preview-dark.png" width="960" alt="聊天位文件预览：Cargo.toml 以多标签页形式在聊天区位置打开，行号高亮显示源码"/>

**设置中心** — 模型 / MCP / 系统 / 工具 / 技能 / 记忆 / 通知 / 归档 / 个性 / 宠物 / 关于 十一页整栏视图

<img src="docs/images/settings-dark.png" width="960" alt="设置中心：左侧分组菜单（服务/扩展/其他），模型页展示厂商卡与脱敏令牌"/>

## 🚀 快速入门

### 环境要求

- Rust 稳定工具链（edition 2021）
- Node.js `^20.19.0 || >=22.12.0`（仅前端开发或构建桌面安装包时需要）

### 源码启动

```bash
git clone https://gitee.com/lunarlanding/nanuk.git
cd nanuk
cargo build --release

# 初始化向导：选厂商 + 填 API Key + 定模型
./target/release/nanuk init

# 默认 serve 模式，浏览器打开 http://localhost:9090
./target/release/nanuk
```

### 常用参数

- `-w, --workspace <路径>` — 指定工作区（serve 模式缺省复用最近打开的工作区）
- `-p, --port <端口>` — 服务监听端口，默认 9090

### 运行形态

四种形态共用一个后端；终端形态经 `ServeManager` 自动拉起常驻服务后走 HTTP/SSE。

| 形态 | 启动方式 | 说明 |
| :--- | :--- | :--- |
| serve（默认） | `nanuk` 或 `nanuk serve` | REST/SSE API + Web 页面 + 定时任务调度常驻服务 |
| TUI | `nanuk --tui` | 终端交互界面，输出排版对齐 Java 版 TUI |
| CLI | `nanuk --cli` | 交互式 REPL |
| 桌面 | `nanuk-desktop` 安装包 | Tauri 2 壳，窗口 + WebView 内嵌 serve 与页面 |

## 数据与配置

全局数据根在 `~/.nanuk/`：

```
~/.nanuk/
├── config.json     # 全局配置（模型厂商 / Key / 参数，init 向导写入；含桌面宠物偏好）
├── AGENT.md        # 基准提示词，新会话生效
├── skills/         # 已安装技能
├── sessions/       # 会话数据（含附件）
├── workspaces/     # 工作区记录
├── materials/      # 资料中心
├── memories.json   # 长期记忆
├── schedules.json  # 定时任务
└── pet-pos.json    # 桌面宠物位置记忆
```

旧版 `~/.qualia/code` 数据在首次运行时一次性合并迁移（仅当目标项缺失时复制）。

## 构建源码

### 前端（ui/）

```bash
cd ui
npm install

# 开发调试：dev server 端口 5273，/api 代理到 http://localhost:9090（QUALIA_BACKEND 可覆盖）
npm run dev

# 生产构建：产物输出 ui/dist
npm run build
```

Vue 3 + Vite + TypeScript + Pinia + vue-i18n，构建前自动跑 vue-tsc 类型检查；FontAwesome / highlight.js / 字体均为 npm 本地资源，无 CDN 依赖。Web 界面支持明暗双主题与中英双语。

### 桌面壳（desktop/nanuk-desktop）

Tauri 2 工程，`src-tauri` 以路径依赖引用本仓库 `nanuk` crate，在进程内嵌 serve 服务；窗口加载内嵌端口，页面由磁盘伺服 `ui/dist`——改前端只需 `npm run build` 后刷新窗口，改 Rust 才需要重建桌面壳。

```bash
# 产出 msi / nsis 安装包（Windows）
cargo tauri build
```

## 项目结构

```
nanuk/
├── src/       # Rust 后端单 crate：框架层 agent / model / context / memory / mcp / parser / tools / util
│             #   产品层 service / server，终端形态 tui / cli，入口 main.rs
├── ui/        # Vue 3 前端工程（Web 界面）
├── desktop/   # Tauri 2 桌面壳
├── docs/      # 使用手册、架构文档与设计稿
└── tests/     # golden 解析回归、bash / 网络冒烟、MCP 与技能探针
```

## 文档

- [使用手册](docs/usage-guide.html)
- [核心架构与逻辑](docs/architecture.html)
- [对照 Java 版的优势与体量](docs/pharos-advantages.html)

## 测试

```bash
cargo test
```

## 开源协议

本项目基于 [Apache License 2.0](LICENSE) 开源。
