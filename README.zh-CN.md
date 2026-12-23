<p align="center">
  <a href="https://lunar-landing.github.io/nanuk/"><img src="ui/public/brand-512.png" height="96" alt="Nanuk 北极熊标识"/></a>
</p>

<p align="center">
  <strong><a href="https://lunar-landing.github.io/nanuk/">lunar-landing.github.io/nanuk</a></strong><br/>
  <a href="README.md">English</a> · 简体中文
</p>

<p align="center">
  <a href="https://github.com/lunar-landing/nanuk/releases/latest"><img src="https://img.shields.io/github/v/release/lunar-landing/nanuk?style=flat-square" alt="Latest release"/></a>
  <a href="https://github.com/lunar-landing/nanuk/releases/latest"><img src="https://img.shields.io/badge/platform-Windows%20%7C%20macOS%20%7C%20Linux-lightgrey.svg?style=flat-square" alt="Platform"/></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-Apache%202.0-blue.svg?style=flat-square" alt="License: Apache 2.0"/></a>
  <a href="https://www.rust-lang.org/"><img src="https://img.shields.io/badge/Rust-stable-orange.svg?style=flat-square" alt="Rust stable"/></a>
  <a href="https://tauri.app/"><img src="https://img.shields.io/badge/Tauri-2-green.svg?style=flat-square" alt="Tauri 2"/></a>
  <a href="https://vuejs.org/"><img src="https://img.shields.io/badge/Vue-3-brightgreen.svg?style=flat-square" alt="Vue 3"/></a>
  <a href="https://modelcontextprotocol.io/"><img src="https://img.shields.io/badge/MCP-Protocol-purple.svg?style=flat-square" alt="MCP Protocol"/></a>
</p>

<p align="center">
  <a href="https://lunar-landing.github.io/nanuk/">官网</a> · <a href="https://github.com/lunar-landing/nanuk/releases/latest">下载</a> · <a href="https://lunar-landing.github.io/nanuk/docs/quickstart/">快速开始</a> · <a href="https://lunar-landing.github.io/nanuk/plugins/">资源市场</a> · <a href="https://lunar-landing.github.io/nanuk/docs/">使用文档</a> · <a href="https://lunar-landing.github.io/nanuk/docs/changelog/">更新日志</a> · <a href="https://gitee.com/lunarlanding/nanuk">Gitee 镜像</a>
</p>

Nanuk 是一个开源的本地 AI 编码助手：一个 Rust 后端承载全部形态——serve 常驻服务提供 REST/SSE API 与 Web 界面，TUI 与 CLI 连接同一服务，桌面形态由 Tauri 2 壳（`nanuk-desktop`）内嵌承载。模型配好一次，四种形态共用同一份数据与配置，区别只是你从哪里打开它。

**数据完全是你的。**会话、记忆、技能与 API 密钥都存放在你机器上的 `~/.nanuk/`，没有账号、没有托管服务、没有遥测。模型随时可换：内置智谱、DeepSeek、OpenAI、Claude、Kimi、Gemini 等 11 家预设，外加自定义 OpenAI 兼容端点，切换厂商不动其余任何配置。

**更新与暴露面都是显式的。**启动时向 GitHub 拉取版本清单检查新版本（Gitee 为备用端点），升级包经 ed25519 签名校验，在 设置→关于 一键完成。serve 默认只绑定本机回环地址，需要局域网访问时用 `--lan` 显式开放。

从[资源市场](https://lunar-landing.github.io/nanuk/plugins/)下载插件和桌面宠物。插件 ZIP 可在「插件中心」安装，宠物 ZIP 可在「设置 → 桌面宠物」导入。作者可向 [nanuk-resources](https://github.com/lunar-landing/nanuk-resources) 提交作品。

## 安装

### 下载安装包（推荐）

从 [Releases](https://github.com/lunar-landing/nanuk/releases/latest) 下载：

- **Windows 桌面安装包**（NSIS，ed25519 签名）：内嵌 serve 服务与 Web 界面，装完即用，含桌面宠物、系统通知与在线更新。桌面形态目前仅提供 Windows 安装包。
- **CLI 压缩包**（Windows / macOS / Linux）：单二进制 `nanuk`，同样内嵌 Web 界面，解压即用——`nanuk` 起 serve 后浏览器访问，`--tui` / `--cli` 进终端形态。

### 从源码构建

环境要求：Rust 稳定工具链（edition 2021）；Node.js `^20.19.0 || >=22.12.0`（构建前端与桌面安装包时需要）。

```bash
git clone https://gitee.com/lunarlanding/nanuk.git   # 或 https://github.com/lunar-landing/nanuk.git
cd nanuk

# 先构建前端：release 构建会把 ui/dist 内嵌进二进制，得到自包含单文件
cd ui && npm install && npm run build && cd ..

cargo build --release
./target/release/nanuk init
```

## 快速开始

```bash
# 初始化向导：选厂商 + 填 API Key + 定模型（真实请求厂商接口测连）
nanuk init

# 默认 serve 模式：REST/SSE 服务 + Web 界面
nanuk                       # 浏览器访问 http://127.0.0.1:9090

# 终端形态（自动拉起常驻服务后连接）
nanuk --tui                 # 终端交互界面
nanuk --cli                 # 交互式 REPL
```

向导会真实请求厂商 `/models` 接口验证连通性，选厂商、填 Key、定模型一步完成。进入界面发送第一条消息，即可确认整条链路；更多接入细节见文档站[快速开始](https://lunar-landing.github.io/nanuk/docs/quickstart/)。

四种形态共用一个后端：

| 形态 | 启动方式 | 说明 |
| :--- | :--- | :--- |
| serve（默认） | `nanuk` 或 `nanuk serve` | REST/SSE API + Web 页面 + 定时任务调度常驻服务 |
| TUI | `nanuk --tui` | 终端交互界面 |
| CLI | `nanuk --cli` | 交互式 REPL |
| 桌面 | `nanuk-desktop` 安装包 | Tauri 2 壳，进程内嵌 serve，原生窗口 + 桌面宠物 |

常用参数：

- `-w, --workspace <路径>` — 指定工作区（serve 缺省复用最近打开的工作区）
- `-p, --port <端口>` — 服务监听端口，默认 9090
- `--lan` — 开放局域网访问（默认仅绑定 127.0.0.1）

## 整体架构

- **serve 常驻服务**是本地控制面：REST/SSE API 承载会话、工具执行与定时任务调度，并伺服 Web 界面。
- **Web / TUI / CLI** 连接到同一后端；终端形态经 `ServeManager` 自动拉起常驻服务后走 HTTP/SSE。
- **桌面壳**（`nanuk-desktop`，Tauri 2）在进程内嵌 serve，提供原生窗口、系统通知、桌面宠物与在线更新。
- **模型层**内置 11 家厂商预设与自定义 OpenAI 兼容端点；上下文预算按当前模型推导，逼近预算时自动压缩，压缩过程流式可观测。
- **扩展面**：MCP 工具接入、技能（市场一键安装 + AI 生成）、AGENT.md 基准提示词、长期记忆、6 段 cron 定时任务。

## 功能特性

- **ReAct 智能体循环** — 内置 read / write / edit / glob / grep / bash / web_fetch 工具，MCP 工具可插拔，迭代上限可配（默认 100，范围 1~1000）。
- **多模型接入** — 智谱 / DashScope / OpenAI / DeepSeek / Claude / Kimi / 豆包 / SiliconFlow / Gemini / OpenRouter / Ollama 十一家预设 + 自定义端点；密钥本地存储，界面脱敏显示。
- **上下文自动压缩** — 预算按模型推导，SSE 全程可观测；输入框常驻占用条与 70% 压缩触发线，构成占比明细一屏可查。
- **完整产品面** — 多会话管理、工作区绑定与切换、附件（图片 / PDF / Word / 文本）、资料中心、长期记忆、定时任务、技能市场、AGENT.md、编辑重发 / 继续 / 导出 Markdown。
- **桌面宠物** — 悬浮桌面的任务伙伴，按任务状态自动切换动画，头顶气泡实时滚动每个并行任务的输入与回答。
- **桌面通知与在线更新** — 回复与定时任务完成弹系统通知；内置 ed25519 签名校验的一键升级。
- **本地优先** — 全部数据落在 `~/.nanuk/`；前端资源 npm 本地化，桌面版离线可用。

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

## 安全

- 工具（read / write / edit / bash 等）以你的用户权限直接操作主机文件系统。模型输出按不可信输入对待，文件改动可在工作区面板的审查页逐条核对 diff。
- serve 默认仅绑定 `127.0.0.1` 本机回环；用 `--lan` 开放局域网前，请自行评估暴露面。
- API 密钥保存在本地 `config.json`，界面与配置接口中脱敏显示。
- 更多注意事项见文档站[安全须知](https://lunar-landing.github.io/nanuk/docs/usage-security/)。

## 文档

| 目标 | 从这里开始 |
| :--- | :--- |
| 五分钟上手 | [快速开始](https://lunar-landing.github.io/nanuk/docs/quickstart/) · [使用手册](docs/usage-guide.html) |
| 配置模型与厂商 | [模型](https://lunar-landing.github.io/nanuk/docs/models/) · [配置](https://lunar-landing.github.io/nanuk/docs/config/) |
| 用好会话与上下文 | [会话](https://lunar-landing.github.io/nanuk/docs/sessions/) · [上下文压缩](https://lunar-landing.github.io/nanuk/docs/compact/) |
| 扩展能力 | [MCP 与技能](https://lunar-landing.github.io/nanuk/docs/mcp-skills/) · [AGENT.md](https://lunar-landing.github.io/nanuk/docs/agent-md/) |
| 记忆与定时任务 | [记忆与定时](https://lunar-landing.github.io/nanuk/docs/memory-cron/) |
| 命令行参考 | [CLI 参考](https://lunar-landing.github.io/nanuk/docs/cli-reference/) |
| 架构与设计 | [核心架构](docs/architecture.html) · [对照 Java 版](docs/pharos-advantages.html) |
| 版本变化 | [更新日志](https://lunar-landing.github.io/nanuk/docs/changelog/) · [常见问题](https://lunar-landing.github.io/nanuk/docs/faq/) |

## 开发

```
nanuk/
├── src/       # Rust 后端单 crate：框架层 agent / model / context / memory / mcp / parser / tools / util
│             #   产品层 service / server，终端形态 tui / cli，入口 main.rs
├── ui/        # Vue 3 前端工程（Web 界面）
├── desktop/   # Tauri 2 桌面壳
├── website/   # 文档站（website/src/views/docs/）
├── docs/      # 使用手册、架构文档与设计稿
└── tests/     # golden 解析回归、bash / 网络冒烟、MCP 与技能探针
```

**前端（ui/）** — Vue 3 + Vite + TypeScript + Pinia + vue-i18n，构建前自动跑 vue-tsc 类型检查；FontAwesome / highlight.js / 字体均为 npm 本地资源，无 CDN 依赖。Web 界面支持明暗双主题与中英双语。

```bash
cd ui
npm install

# 开发调试：dev server 端口 5273，/api 代理到 http://localhost:9090（QUALIA_BACKEND 可覆盖）
npm run dev

# 生产构建：产物输出 ui/dist
npm run build
```

**桌面壳（desktop/pharos-desktop）** — Tauri 2 工程，`src-tauri` 以路径依赖引用本仓库 `nanuk` crate，在进程内嵌 serve 服务；窗口加载内嵌端口，页面由磁盘伺服 `ui/dist`——改前端只需 `npm run build` 后刷新窗口，改 Rust 才需要重建桌面壳。

```bash
# 产出 msi / nsis 安装包（Windows）
cargo tauri build
```

**测试** —

```bash
cargo test
```

## 社区

- 问题反馈与功能建议：[GitHub Issues](https://github.com/lunar-landing/nanuk/issues) · [Gitee Issues](https://gitee.com/lunarlanding/nanuk/issues)
- 提交反馈时请附使用形态（桌面 / Web / TUI / CLI）与版本号，便于定位。

## 开源协议

本项目基于 [Apache License 2.0](LICENSE) 开源。
