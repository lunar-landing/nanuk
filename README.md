<p align="center">
  <a href="https://lunar-landing.github.io/nanuk/"><img src="ui/public/brand-512.png" height="96" alt="Nanuk, the polar bear"/></a>
</p>

<p align="center">
  <strong><a href="https://lunar-landing.github.io/nanuk/">lunar-landing.github.io/nanuk</a></strong><br/>
  English · <a href="README.zh-CN.md">简体中文</a>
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
  <a href="https://lunar-landing.github.io/nanuk/">Website</a> · <a href="https://github.com/lunar-landing/nanuk/releases/latest">Download</a> · <a href="https://lunar-landing.github.io/nanuk/docs/quickstart/">Quick start</a> · <a href="https://lunar-landing.github.io/nanuk/plugins/">Resource market</a> · <a href="https://lunar-landing.github.io/nanuk/docs/">Documentation</a> · <a href="https://lunar-landing.github.io/nanuk/docs/changelog/">Changelog</a> · <a href="https://gitee.com/lunarlanding/nanuk">Gitee mirror</a>
</p>

Nanuk is an open-source AI coding assistant that runs on your own machine: one Rust backend powers every form — a resident serve process exposing a REST/SSE API and a Web UI, TUI and CLI connecting to that same service, and a desktop form carried by a Tauri 2 shell (`nanuk-desktop`). Configure your model once; all four forms share the same data and settings — the only difference is where you open it.

**Your data is yours.** Sessions, memories, skills, and API keys live in `~/.nanuk/` on your hardware. No account, no hosted service, no telemetry. Models are swappable: 11 built-in presets — Zhipu, DeepSeek, OpenAI, Claude, Kimi, Gemini, and more — plus any custom OpenAI-compatible endpoint, and switching providers touches nothing else.

**Updates and exposure are explicit.** On startup Nanuk fetches a version manifest from GitHub to check for updates (Gitee as the fallback endpoint); upgrade packages are verified with an ed25519 signature, one click away under Settings → About. serve binds to the loopback interface only — pass `--lan` to explicitly open LAN access.

---

Browse [plugins and desktop pets](https://lunar-landing.github.io/nanuk/plugins/). Install plugin ZIPs in the Plugin Center and import pet ZIPs under Settings → Desktop Pet. To contribute, submit a pull request to [nanuk-resources](https://github.com/lunar-landing/nanuk-resources).

## Install

### Download an installer (recommended)

Grab it from [Releases](https://github.com/lunar-landing/nanuk/releases/latest):

- **Windows desktop installer** (NSIS, ed25519-signed): embeds the serve service and the Web UI — install and go, with the desktop pet, system notifications, and in-app updates. The desktop form is currently shipped as a Windows installer only.
- **CLI archives** (Windows / macOS / Linux): a single `nanuk` binary that also embeds the Web UI — unzip and run. `nanuk` starts serve for the browser; `--tui` / `--cli` drop you into the terminal.

### Build from source

You need a stable Rust toolchain (edition 2021) and Node.js `^20.19.0 || >=22.12.0` (for building the frontend and the desktop installer).

```bash
git clone https://github.com/lunar-landing/nanuk.git   # or https://gitee.com/lunarlanding/nanuk.git
cd nanuk

# Build the frontend first: release builds embed ui/dist into the binary (a self-contained single file)
cd ui && npm install && npm run build && cd ..

cargo build --release
./target/release/nanuk init
```

---

## Quick start

```bash
# Onboarding wizard: pick a provider + API key + model (runs a real connectivity test)
nanuk init

# serve is the default mode: REST/SSE service + Web UI
nanuk                       # open http://127.0.0.1:9090 in your browser

# Terminal forms (the resident service is started automatically)
nanuk --tui                 # terminal UI
nanuk --cli                 # interactive REPL
```

The wizard actually requests the provider's `/models` endpoint to verify connectivity — pick a provider, paste your key, choose a model, done. Send a first message to confirm the whole chain; see the [quick start](https://lunar-landing.github.io/nanuk/docs/quickstart/) page for details.

All four forms share one backend:

| Form | How to start | What it is |
| :--- | :--- | :--- |
| serve (default) | `nanuk` or `nanuk serve` | resident REST/SSE API + Web UI + scheduled-task scheduler |
| TUI | `nanuk --tui` | terminal UI |
| CLI | `nanuk --cli` | interactive REPL |
| Desktop | `nanuk-desktop` installer | Tauri 2 shell with in-process serve, native window + desktop pet |

Common flags:

- `-w, --workspace <path>` — workspace for this run (serve reuses the most recent workspace by default)
- `-p, --port <port>` — listen port, default 9090
- `--lan` — open LAN access (loopback-only by default)

---

## How it fits together

- **The resident serve process** is the local control plane: a REST/SSE API carrying sessions, tool execution, and scheduled-task scheduling, while serving the Web UI.
- **Web / TUI / CLI** all connect to the same backend; terminal forms spin up the resident service via `ServeManager` and speak HTTP/SSE.
- **The desktop shell** (`nanuk-desktop`, Tauri 2) embeds serve in-process and adds native windows, system notifications, the desktop pet, and in-app updates.
- **The model layer** ships 11 provider presets plus custom OpenAI-compatible endpoints; the context budget is derived from the active model and compacted automatically as it fills, with the whole compaction observable over SSE.
- **The extension surface**: MCP tools, skills (one-click marketplace installs + AI-generated), the AGENT.md base prompt, long-term memory, and 6-field cron scheduled tasks.

---

## Features

- **ReAct agent loop** — built-in read / write / edit / glob / grep / bash / web_fetch tools, pluggable MCP tools, configurable iteration cap (default 100, range 1–1000).
- **Multi-provider access** — eleven presets (Zhipu / DashScope / OpenAI / DeepSeek / Claude / Kimi / Doubao / SiliconFlow / Gemini / OpenRouter / Ollama) plus custom endpoints; keys stay local and are masked in the UI.
- **Automatic context compaction** — budget derived from the active model, fully observable over SSE; a live usage bar with the 70% trigger mark and a composition breakdown.
- **Complete product surface** — multi-session management, workspace binding and switching, attachments (images / PDF / Word / text), a materials center, long-term memory, scheduled tasks, a skill marketplace, AGENT.md, edit-and-resend / continue / export to Markdown.
- **Desktop pet** — a floating task companion that switches animations with task state, its speech bubble streaming every parallel task's input and output in real time.
- **Desktop notifications & in-app updates** — system notifications on replies and scheduled-task completion; ed25519-signature-verified one-click upgrades.
- **Local-first** — all data lives under `~/.nanuk/`; frontend assets are npm-localized and the desktop build works offline.

---

## Screenshots

<p align="center">
  <strong>Desktop, full view</strong> — session task delivery side by side with the workspace panel: revision notes, multi-file sign-off, and PPT page previews on one screen<br/>
  <img src="docs/images/desktop-dark.png" width="960" alt="Desktop full view: session flow with a completed task and file-change notes on the left, workspace panel previewing a Nanuk annual-report .pptx page by page on the right"/>
</p>

<p align="center">
  <strong>Welcome page &amp; session management</strong> — time-grouped session list, global search (Ctrl+K), usage heat bar<br/>
  <img src="docs/images/welcome-dark.png" width="960" alt="Welcome page: Nanuk polar-bear identity, centered composer, 30-day usage heat bar, and a time-grouped session list"/>
</p>

<p align="center">
  <strong>Workspace panel</strong> — files / review / browser tabs, bound to the session's workspace<br/>
  <img src="docs/images/workspace-dark.png" width="960" alt="Workspace panel: file tree, review changes, and built-in browser tabs, showing the directory bound to the session"/>
</p>

<p align="center">
  <strong>In-chat file preview</strong> — click a workspace file to open it in the chat area as a tab with line-numbered highlighting<br/>
  <img src="docs/images/preview-dark.png" width="960" alt="In-chat file preview: Cargo.toml opened as a tab in the chat area with line numbers and highlighted source"/>
</p>

<p align="center">
  <strong>Settings</strong> — an eleven-page full-width view: models / MCP / system / tools / skills / memory / notifications / archive / personalization / pet / about<br/>
  <img src="docs/images/settings-dark.png" width="960" alt="Settings: grouped menu on the left (service / extensions / other), models page showing provider cards with masked tokens"/>
</p>

---

## Data and configuration

The global data root is `~/.nanuk/`:

```
~/.nanuk/
├── config.json     # Global config (providers / keys / params, written by the init wizard; includes pet preferences)
├── AGENT.md        # Base prompt, applied to new sessions
├── skills/         # Installed skills
├── sessions/       # Session data (incl. attachments)
├── workspaces/     # Workspace records
├── materials/      # Materials center
├── memories.json   # Long-term memory
├── schedules.json  # Scheduled tasks
└── pet-pos.json    # Desktop pet position memory
```

Legacy `~/.qualia/code` data is merged in one pass on first run (only items missing at the destination are copied).

---

## Security

- Tools (read / write / edit / bash, etc.) operate on your host filesystem with your user privileges. Treat model output as untrusted input, and review file changes diff by diff on the review tab of the workspace panel.
- serve binds to `127.0.0.1` (loopback) only by default; evaluate your exposure before opening LAN access with `--lan`.
- API keys are stored in the local `config.json` and shown masked in the UI and the config API.
- More notes in the docs site's [security page](https://lunar-landing.github.io/nanuk/docs/usage-security/).

---

## Documentation

| Goal | Start here |
| :--- | :--- |
| Get running in five minutes | [Quick start](https://lunar-landing.github.io/nanuk/docs/quickstart/) · [User guide](docs/usage-guide.html) |
| Configure models and providers | [Models](https://lunar-landing.github.io/nanuk/docs/models/) · [Config](https://lunar-landing.github.io/nanuk/docs/config/) |
| Get more out of sessions & context | [Sessions](https://lunar-landing.github.io/nanuk/docs/sessions/) · [Context compaction](https://lunar-landing.github.io/nanuk/docs/compact/) |
| Extend the assistant | [MCP & skills](https://lunar-landing.github.io/nanuk/docs/mcp-skills/) · [AGENT.md](https://lunar-landing.github.io/nanuk/docs/agent-md/) |
| Memory and scheduled tasks | [Memory & cron](https://lunar-landing.github.io/nanuk/docs/memory-cron/) |
| Command-line reference | [CLI reference](https://lunar-landing.github.io/nanuk/docs/cli-reference/) |
| Architecture and design | [Architecture](docs/architecture.html) · [vs. the Java original](docs/pharos-advantages.html) |
| Version history | [Changelog](https://lunar-landing.github.io/nanuk/docs/changelog/) · [FAQ](https://lunar-landing.github.io/nanuk/docs/faq/) |

---

## Development

```
nanuk/
├── src/       # Single Rust crate: framework layers agent / model / context / memory / mcp / parser / tools / util
│             #   product layers service / server, terminal forms tui / cli, entry point main.rs
├── ui/        # Vue 3 frontend (Web UI)
├── desktop/   # Tauri 2 desktop shell
├── website/   # Docs site (website/src/views/docs/)
├── docs/      # User guide, architecture docs, and design drafts
└── tests/     # Golden parsing regressions, bash / network smoke tests, MCP & skill probes
```

**Frontend (ui/)** — Vue 3 + Vite + TypeScript + Pinia + vue-i18n, with a vue-tsc type check before every build; FontAwesome / highlight.js / fonts are all npm-localized, no CDN dependencies. The Web UI ships light & dark themes with English and Chinese.

```bash
cd ui
npm install

# Dev server on port 5273, /api proxied to http://localhost:9090 (override with QUALIA_BACKEND)
npm run dev

# Production build, output to ui/dist
npm run build
```

**Desktop shell (desktop/pharos-desktop)** — a Tauri 2 project; `src-tauri` references this repo's `nanuk` crate as a path dependency and embeds the serve service in-process. The window loads the embedded port and the page is served from `ui/dist` on disk — after a frontend change, `npm run build` and refresh the window; only Rust changes require rebuilding the shell.

```bash
# Produces msi / nsis installers (Windows)
cargo tauri build
```

**Tests** —

```bash
cargo test
```

---

## Community

- Bug reports and feature requests: [GitHub Issues](https://github.com/lunar-landing/nanuk/issues) · [Gitee Issues](https://gitee.com/lunarlanding/nanuk/issues)
- When filing, please include the form you use (desktop / Web / TUI / CLI) and the version number.

---

## License

This project is open source under the [Apache License 2.0](LICENSE).
