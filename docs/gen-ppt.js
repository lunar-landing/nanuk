const PptxGenJS = require("pptxgenjs");
const pptx = new PptxGenJS();
pptx.defineLayout({ name: "W", width: 13.333, height: 7.5 });
pptx.layout = "W";

const DARK = "0B1220", CARD = "16233B", ACCENT = "38BDF8", ACCENT2 = "A78BFA",
      GRAY = "94A3B8", LIGHT = "E2E8F0";
const bg = s => s.background = { color: DARK };

function header(s, t, sub) {
  bg(s);
  s.addText(t, { x: 0.6, y: 0.35, w: 10.5, h: 0.8, fontSize: 28, bold: true, color: ACCENT });
  if (sub) s.addText(sub, { x: 0.6, y: 1.02, w: 12.1, h: 0.4, fontSize: 14, color: GRAY });
  s.addShape("rect", { x: 0.62, y: 1.28, w: 1.6, h: 0.045, fill: { color: ACCENT2 } });
  s.addText("Nanook", { x: 11.8, y: 0.35, w: 1.0, h: 0.4, fontSize: 12, color: GRAY, align: "right" });
}

function bullets(s, items, opts = {}) {
  s.addText(items.map(i => (typeof i === "string"
    ? { text: i, options: { bullet: { code: "2022" }, breakLine: true, paraSpaceAfter: 10 } }
    : i)),
    { x: 0.8, y: 1.65, w: 11.7, h: 5.2, fontSize: opts.size || 18, color: LIGHT, valign: "top" });
}

function card(s, x, y, w, h, title, body, color) {
  s.addShape("roundRect", { x, y, w, h, fill: { color: CARD }, rectRadius: 0.08 });
  s.addText(title, { x: x + 0.3, y: y + 0.15, w: w - 0.6, h: 0.5, fontSize: 17, bold: true, color: color || ACCENT });
  s.addText(body, { x: x + 0.3, y: y + 0.68, w: w - 0.6, h: h - 0.85, fontSize: 12.5, color: LIGHT, valign: "top" });
}

// 1 封面
let s = pptx.addSlide();
bg(s);
s.addShape("ellipse", { x: 5.77, y: 1.15, w: 1.8, h: 1.8, fill: { color: CARD } });
s.addText("★", { x: 5.77, y: 1.5, w: 1.8, h: 1.1, align: "center", fontSize: 48, color: ACCENT });
s.addText("Nanook", { x: 0, y: 3.15, w: 13.33, h: 1.4, align: "center", fontSize: 64, bold: true, color: ACCENT });
s.addText("本地优先的 AI 编码助手 · Rust 单二进制", { x: 0, y: 4.5, w: 13.33, h: 0.6, align: "center", fontSize: 24, color: LIGHT });
s.addText("ReAct 智能体 × MCP 工具链 ｜ 一套后端 · 四种形态：桌面 / Web / TUI / CLI",
  { x: 0, y: 5.25, w: 13.33, h: 0.5, align: "center", fontSize: 15, color: GRAY });
s.addText("v0.3.0 · Apache 2.0", { x: 0, y: 6.55, w: 13.33, h: 0.4, align: "center", fontSize: 13, color: GRAY });

// 2 项目概览
s = pptx.addSlide(); header(s, "项目概览", "一个二进制，一个工作台，数据不出本机");
bullets(s, [
  "定位：本地优先的 AI 编码助手，单个 Rust 二进制即可运行，无云端账号依赖",
  "默认 serve 模式常驻：REST/SSE 服务 + Web 界面（localhost:9090）",
  "同一后端承载 TUI / CLI 终端形态，桌面形态由 Tauri 2 壳承载",
  "本地优先：数据全部落在 ~/.nanook/，前端资源 npm 本地化，桌面版离线可用",
  "源自 Java 版 0.2.0 的 1:1 Rust 重写——更小体量、更快启动、零 JVM 依赖",
]);

// 3 核心能力（三卡片）
s = pptx.addSlide(); header(s, "核心能力");
card(s, 0.8, 1.7, 3.7, 2.4, "ReAct 智能体", "内置 read / write / edit / glob / grep / bash / web_fetch 工具，MCP 工具可插拔接入，迭代上限可配（默认 100，1~1000）。");
card(s, 4.82, 1.7, 3.7, 2.4, "多模型接入", "智谱 / DashScope / OpenAI / DeepSeek / Claude / Kimi / 豆包 / SiliconFlow / Gemini / OpenRouter / Ollama 十一家预设 + 自定义 OpenAI 兼容端点。", ACCENT2);
card(s, 8.84, 1.7, 3.7, 2.4, "上下文管理", "预算按当前模型自动推导，超限自动压缩；流式输出（SSE）全程可观测。", ACCENT);
card(s, 2.8, 4.45, 7.7, 1.9, "完整产品面", "多会话管理 · 工作区绑定切换 · 附件 · 资料中心 · 长期记忆 · 定时任务（cron）· 技能市场 · AGENT.md 基准提示词", ACCENT2);

// 4 技术架构
s = pptx.addSlide(); header(s, "技术架构", "单 crate 分层，一条 cargo build 全产出");
const layers = [
  ["产品层", "serve / server · tui · cli · main.rs", "38BDF8"],
  ["框架层", "agent · model · context · memory · mcp · parser · tools", "A78BFA"],
  ["前端 / 桌面", "Vue 3 + Vite + TS + Pinia + vue-i18n ｜ Tauri 2 壳内嵌 serve，磁盘伺服 ui/dist", "38BDF8"],
];
layers.forEach((l, i) => {
  const y = 1.7 + i * 1.5;
  s.addShape("roundRect", { x: 1.2, y, w: 10.9, h: 1.25, fill: { color: CARD }, rectRadius: 0.08 });
  s.addText(l[0], { x: 1.55, y: y + 0.15, w: 2.3, h: 0.5, fontSize: 18, bold: true, color: l[2] });
  s.addText(l[1], { x: 4.0, y: y + 0.2, w: 7.9, h: 0.85, fontSize: 14, color: LIGHT, valign: "top" });
});
s.addText("运行时底座：Tokio 异步运行时 + Axum 0.8 HTTP 服务 + reqwest 客户端",
  { x: 1.2, y: 6.35, w: 10.9, h: 0.4, fontSize: 13, color: GRAY, italic: true });

// 5 四种形态
s = pptx.addSlide(); header(s, "一套后端 · 四种形态", "终端形态经 ServeManager 自动拉起常驻服务，走 HTTP/SSE");
const forms = [
  ["serve（默认）", "nanook", "REST/SSE API + Web 页面 + 定时任务调度常驻服务"],
  ["TUI", "nanook --tui", "终端交互界面，输出排版对齐 Java 版 TUI"],
  ["CLI", "nanook --cli", "交互式 REPL，进程内直驱智能体"],
  ["桌面", "nanook-desktop", "Tauri 2 壳：窗口 + WebView 内嵌 serve 与页面"],
];
forms.forEach((f, i) => {
  const x = 0.8 + i * 3.0;
  s.addShape("roundRect", { x, y: 2.0, w: 2.75, h: 3.6, fill: { color: CARD }, rectRadius: 0.1 });
  s.addText(f[0], { x: x + 0.2, y: 2.3, w: 2.35, h: 0.6, fontSize: 17, bold: true, color: ACCENT, align: "center" });
  s.addText(f[1], { x: x + 0.2, y: 3.0, w: 2.35, h: 0.4, fontSize: 12, color: GRAY, fontFace: "Consolas", align: "center" });
  s.addText(f[2], { x: x + 0.25, y: 3.6, w: 2.25, h: 1.8, fontSize: 12.5, color: LIGHT, valign: "top", align: "center" });
});

// 6 产品功能面
s = pptx.addSlide(); header(s, "完整产品功能面");
bullets(s, [
  "欢迎页与多会话：按时间分组、全局搜索（Ctrl+K）、近 30 日用量热力条",
  "工作区面板：文件树 / 审查变更 / 内置浏览器三页签，随会话绑定工作区",
  "文件预览：聊天位多标签页打开，行号高亮阅读",
  "设置中心：模型 / MCP / 系统 / 工具 / 技能 / 记忆 / 个性 / 关于 八页整栏视图",
  "Web 界面明暗双主题、中英双语（vue-i18n）",
], { size: 17 });

// 7 数据与配置
s = pptx.addSlide(); header(s, "数据与配置（本地优先）", "全局数据根 ~/.nanook/");
bullets(s, [
  "config.json —— 全局配置（厂商 / Key / 参数，init 向导写入）",
  "AGENT.md —— 基准提示词，新会话生效",
  "skills/ —— 已安装技能；sessions/ —— 会话数据；workspaces/ —— 工作区记录",
  "旧版 ~/.qualia/code 数据首次运行时一次性合并迁移",
], { size: 17 });

// 8 快速开始
s = pptx.addSlide(); header(s, "快速开始", "三步跑起来");
s.addText([
  { text: "# 1. 构建与初始化", options: { color: ACCENT2, breakLine: true } },
  { text: "git clone https://gitee.com/lunarlanding/nanook.git", options: { breakLine: true } },
  { text: "cd nanook && cargo build --release", options: { breakLine: true } },
  { text: "./target/release/nanook init    # 选厂商 + 填 API Key + 定模型", options: { breakLine: true } },
  { text: "", options: { breakLine: true } },
  { text: "# 2. 启动（默认 serve 模式）", options: { color: ACCENT2, breakLine: true } },
  { text: "./target/release/nanook         # 打开 http://localhost:9090", options: { breakLine: true } },
  { text: "", options: { breakLine: true } },
  { text: "# 3. 终端形态", options: { color: ACCENT2, breakLine: true } },
  { text: "./target/release/nanook --tui   # 或 --cli", options: {} },
], { x: 0.9, y: 1.7, w: 11.5, h: 4.3, fontSize: 15, fontFace: "Consolas", color: LIGHT, valign: "top" });
s.addText("环境要求：Rust stable（edition 2021）；构建前端 / 桌面包需 Node.js ^20.19.0 || >=22.12.0",
  { x: 0.9, y: 6.3, w: 11.5, h: 0.5, fontSize: 13, color: GRAY });

// 9 质量保障
s = pptx.addSlide(); header(s, "测试与质量");
bullets(s, [
  "cargo test：golden 解析回归、bash / 网络冒烟、MCP 与技能探针（tests/）",
  "前端构建前自动执行 vue-tsc 类型检查",
  "代码质量：eslint + 统一 TypeScript 配置（tsconfig 体系）",
  "文档齐备：使用手册、架构文档、对照 Java 版的优势与体量分析（docs/）",
]);

// 10 结尾
s = pptx.addSlide(); bg(s);
s.addText("Nanook · 为本地而生的 AI 编码助手", { x: 0, y: 2.9, w: 13.33, h: 0.9, align: "center", fontSize: 36, bold: true, color: ACCENT });
s.addText("谢谢观看", { x: 0, y: 4.0, w: 13.33, h: 0.6, align: "center", fontSize: 20, color: LIGHT });
s.addText("gitee.com/lunarlanding/nanook", { x: 0, y: 6.5, w: 13.33, h: 0.4, align: "center", fontSize: 13, color: GRAY });

pptx.writeFile({ fileName: "docs/Nanook-项目介绍.pptx" }).then(f => console.log("OK " + f));
