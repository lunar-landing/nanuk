const PptxGenJS = require("pptxgenjs");
const pptx = new PptxGenJS();
pptx.defineLayout({ name: "W", width: 13.333, height: 7.5 });
pptx.layout = "W";

// ── 色板：黑白思考笔记 ──────────────────────────────
const PAPER = "FAF8F3";      // 纸面
const INK   = "1C1C1C";      // 墨黑
const GRAY  = "6E6A63";      // 铅笔灰
const FADE  = "B9B4AA";      // 浅灰
const HL    = "E8E4DA";      // 荧光笔底（灰）
const FONT  = "楷体";         // 手写感中文
const MONO  = "Consolas";

// 页面基础：纸面 + 左侧笔记本装订线 + 页脚
function bg(s) {
  s.background = { color: PAPER };
  // 装订双线（笔记纸左边距）
  s.addShape("rect", { x: 0.62, y: 0, w: 0.02, h: 7.5, fill: { color: FADE } });
  s.addShape("rect", { x: 0.70, y: 0, w: 0.008, h: 7.5, fill: { color: FADE } });
}

// 手绘感卡片：虚线边框 + 纸片微影
function sketch(s, x, y, w, h) {
  s.addShape("rect", { x: x + 0.04, y: y + 0.05, w, h, fill: { color: HL, transparency: 55 } });
  s.addShape("rect", { x, y, w, h, fill: { color: PAPER }, line: { color: INK, width: 1.2, dashType: "dash" } });
}

// 荧光笔标题：灰色块衬底 + 黑字
function marker(s, x, y, w, text, size = 16) {
  s.addShape("rect", { x: x - 0.06, y: y - 0.02, w, h: size / 50, fill: { color: HL } });
  s.addText(text, { x, y, w, h: size / 42, fontSize: size, bold: true, color: INK, fontFace: FONT, valign: "middle" });
}

// 波浪感分隔线（用两段错位细线模拟手绘）
function squiggle(s, x, y, w) {
  s.addShape("rect", { x, y, w: w * 0.62, h: 0.03, fill: { color: INK } });
  s.addShape("rect", { x: x + w * 0.62, y: y + 0.025, w: w * 0.38, h: 0.03, fill: { color: FADE } });
}

// 手绘箭头（线 + 三角形笔尖）
function arrow(s, x, y, w) {
  s.addShape("rect", { x, y, w: w - 0.14, h: 0.02, fill: { color: INK } });
  s.addShape("triangle", { x: x + w - 0.16, y: y - 0.07, w: 0.16, h: 0.16, fill: { color: INK }, rotate: 90 });
}

// 页眉：编号 + 标题 + 手绘下划线
function header(s, num, title, sub) {
  bg(s);
  // 巨大铅笔编号水印
  s.addText(num, { x: 10.4, y: 0.0, w: 2.6, h: 2.1, fontSize: 110, bold: true, color: FADE, transparency: 45, align: "right", fontFace: "Segoe UI" });
  marker(s, 0.85, 0.42, 0.62, num, 20);
  s.addText(title, { x: 1.55, y: 0.40, w: 8.6, h: 0.72, fontSize: 32, bold: true, color: INK, fontFace: FONT });
  if (sub) s.addText("— " + sub, { x: 0.88, y: 1.16, w: 10.5, h: 0.38, fontSize: 14, color: GRAY, fontFace: FONT });
  squiggle(s, 0.88, 1.66, 3.2);
  // 页脚
  s.addShape("rect", { x: 0.85, y: 7.08, w: 11.6, h: 0.015, fill: { color: FADE } });
  s.addText("Nanook 产品白皮书 · 思考笔记", { x: 0.85, y: 7.14, w: 4.5, h: 0.3, fontSize: 10, color: GRAY, fontFace: FONT });
  s.addText(num, { x: 11.3, y: 7.14, w: 1.15, h: 0.3, fontSize: 10, color: GRAY, align: "right", fontFace: "Segoe UI" });
}

// 笔记卡片：编号圈 + 手写标题 + 正文
function card(s, x, y, w, h, title, body, mark = "•") {
  sketch(s, x, y, w, h);
  s.addShape("ellipse", { x: x + 0.22, y: y + 0.24, w: 0.44, h: 0.44, fill: { color: PAPER }, line: { color: INK, width: 1.2 } });
  s.addText(mark, { x: x + 0.22, y: y + 0.25, w: 0.44, h: 0.42, align: "center", valign: "middle", fontSize: 15, bold: true, color: INK, fontFace: "Segoe UI" });
  s.addText(title, { x: x + 0.82, y: y + 0.26, w: w - 1.05, h: 0.45, fontSize: 16, bold: true, color: INK, fontFace: FONT, valign: "middle" });
  s.addText(body, { x: x + 0.3, y: y + 0.9, w: w - 0.6, h: h - 1.1, fontSize: 12, color: INK, fontFace: FONT, valign: "top", lineSpacingMultiple: 1.3 });
}

// ── 1 封面 ───────────────────────────────────────────
let s = pptx.addSlide();
bg(s);
// 手绘灯塔涂鸦：三角塔身 + 光束
s.addShape("triangle", { x: 6.17, y: 2.5, w: 1.0, h: 1.3, fill: { color: PAPER }, line: { color: INK, width: 1.5 } });
s.addShape("rect", { x: 6.55, y: 2.05, w: 0.24, h: 0.5, fill: { color: PAPER }, line: { color: INK, width: 1.5 } });
s.addShape("triangle", { x: 6.5, y: 1.75, w: 0.34, h: 0.32, fill: { color: INK } });
// 光束（虚线三角）
s.addShape("triangle", { x: 3.4, y: 1.7, w: 3.2, h: 0.85, fill: { color: HL }, rotate: 12 });
s.addShape("triangle", { x: 6.75, y: 1.7, w: 3.2, h: 0.85, fill: { color: HL }, rotate: 348 });
// 涂鸦轨道圈
s.addShape("ellipse", { x: 5.17, y: 2.0, w: 3.0, h: 3.0, fill: { color: PAPER, transparency: 100 }, line: { color: GRAY, width: 1, dashType: "sysDot" } });
s.addShape("ellipse", { x: 9.6, y: 4.6, w: 0.18, h: 0.18, fill: { color: INK } });
// 手写批注箭头
s.addText("数据不出本机 →", { x: 2.2, y: 2.1, w: 1.8, h: 0.6, fontSize: 13, color: GRAY, fontFace: FONT, rotate: 345 });
arrow(s, 2.6, 2.75, 1.4);
s.addText("← 四种形态", { x: 9.7, y: 5.0, w: 1.8, h: 0.5, fontSize: 13, color: GRAY, fontFace: FONT });

s.addText("Nanook 产品白皮书", { x: 0, y: 4.35, w: 13.333, h: 1.0, align: "center", fontSize: 50, bold: true, color: INK, fontFace: FONT });
s.addShape("rect", { x: 4.15, y: 5.42, w: 5.0, h: 0.16, fill: { color: HL } }); // 荧光笔划线
s.addText("本地优先的 AI 编码助手 · Rust 单二进制", { x: 0, y: 5.55, w: 13.333, h: 0.5, align: "center", fontSize: 19, color: INK, fontFace: FONT });
s.addText("ReAct 智能体 × MCP 工具链 ｜ 一套后端 · 四种形态：桌面 / Web / TUI / CLI", { x: 0, y: 6.1, w: 13.333, h: 0.42, align: "center", fontSize: 13, color: GRAY, fontFace: FONT });
s.addText("v0.3.0 · Apache 2.0 · 2026-12", { x: 0, y: 6.75, w: 13.333, h: 0.35, align: "center", fontSize: 11, color: FADE, fontFace: "Segoe UI" });

// ── 2 目录 ───────────────────────────────────────────
s = pptx.addSlide(); header(s, "目", "目录", "CONTENTS / 今天想聊清楚的六件事");
const toc = [
  ["01", "产品定位", "为什么需要一个本地优先的 AI 编码助手"],
  ["02", "核心能力", "ReAct 智能体 · 多模型 · 上下文管理"],
  ["03", "产品功能", "会话 · 工作区 · 记忆 · 技能 · 定时任务"],
  ["04", "技术架构", "单 crate 分层 · 四种运行形态"],
  ["05", "数据与安全", "本地优先的数据策略与隐私边界"],
  ["06", "质量与路线", "测试体系 · 交付形态 · 演进方向"],
];
toc.forEach((t, i) => {
  const y = 1.9 + i * 0.85;
  sketch(s, 1.35, y, 10.6, 0.72);
  s.addText(t[0], { x: 1.62, y: y + 0.08, w: 0.6, h: 0.56, fontSize: 20, bold: true, color: GRAY, align: "center", fontFace: "Segoe UI" });
  s.addText(t[1], { x: 2.5, y: y + 0.1, w: 2.9, h: 0.52, fontSize: 16, bold: true, color: INK, fontFace: FONT, valign: "middle" });
  s.addText(t[2], { x: 5.55, y: y + 0.1, w: 6.2, h: 0.52, fontSize: 12.5, color: GRAY, fontFace: FONT, valign: "middle" });
  if (i < 5) arrow(s, 1.62, y + 0.76, 0.4);
});

// ── 3 产品定位 ───────────────────────────────────────
s = pptx.addSlide(); header(s, "01", "产品定位", "数据不出本机的编码智能体");
card(s, 0.85, 1.95, 5.5, 4.35, "本地优先的 AI 编码助手", [
  { text: "单个 Rust 二进制即可运行，无云端账号依赖。", options: { breakLine: true, paraSpaceAfter: 10 } },
  { text: "默认 serve 模式常驻：", options: {} },
  { text: "REST/SSE 服务 + Web 界面（localhost:9090）", options: { bold: true, breakLine: true, paraSpaceAfter: 10 } },
  { text: "同一后端承载 TUI / CLI 终端形态，桌面形态由 Tauri 2 壳承载。", options: { breakLine: true, paraSpaceAfter: 10 } },
  { text: "目标用户：重视代码与数据隐私的个人开发者与小团队，需要离线可用的工作台。", options: { color: GRAY } },
], "◎");
sketch(s, 6.6, 1.95, 5.9, 2.05);
marker(s, 6.9, 2.2, 3.2, "源自 Java 版的 1:1 Rust 重写", 15);
s.addText("更小体量 · 更快启动 · 零 JVM 依赖，从 0.2.0 平滑迁移。", { x: 6.92, y: 2.9, w: 5.3, h: 0.9, fontSize: 12.5, color: INK, fontFace: FONT, lineSpacingMultiple: 1.3 });
sketch(s, 6.6, 4.25, 5.9, 2.05);
marker(s, 6.9, 4.5, 2.8, "一套后端 · 四种形态", 15);
s.addText("桌面 / Web / TUI / CLI 共用同一智能体核心与同一份数据。", { x: 6.92, y: 5.2, w: 5.3, h: 0.9, fontSize: 12.5, color: INK, fontFace: FONT, lineSpacingMultiple: 1.3 });
s.addText("※ 关键取舍", { x: 10.9, y: 2.2, w: 1.5, h: 0.4, fontSize: 12, color: GRAY, fontFace: FONT, rotate: 8 });

// ── 4 设计原则 ───────────────────────────────────────
s = pptx.addSlide(); header(s, "01", "三条设计原则", "贯穿全部形态的取舍标准");
const principles = [
  ["本地优先", "数据全部落在 ~/.nanook/，无云端依赖；前端资源 npm 本地化，无 CDN 请求；桌面版完全离线可用。", "①"],
  ["一套后端", "桌面 / Web / TUI / CLI 四种形态共用同一个 Rust 后端；终端形态经 ServeManager 自动拉起常驻服务，走 HTTP/SSE。", "②"],
  ["可观测", "ReAct 循环每一步、上下文压缩、流式输出全部经 SSE 实时呈现，智能体的每次思考与工具调用都可被看见。", "③"],
];
principles.forEach((p, i) => {
  const x = 0.85 + i * 4.0;
  sketch(s, x, 2.3, 3.75, 3.9);
  s.addText(p[2], { x: x + 1.4, y: 2.65, w: 0.95, h: 0.95, align: "center", valign: "middle", fontSize: 40, bold: true, color: INK, fontFace: FONT });
  s.addShape("ellipse", { x: x + 1.32, y: 2.57, w: 1.11, h: 1.11, fill: { color: PAPER, transparency: 100 }, line: { color: INK, width: 1.2, dashType: "dash" } });
  s.addText(p[0], { x, y: 3.85, w: 3.75, h: 0.5, align: "center", fontSize: 20, bold: true, color: INK, fontFace: FONT });
  squiggle(s, x + 1.5, 4.42, 0.75);
  s.addText(p[1], { x: x + 0.35, y: 4.6, w: 3.05, h: 1.45, fontSize: 11.5, color: INK, align: "center", fontFace: FONT, lineSpacingMultiple: 1.3, valign: "top" });
});
arrow(s, 2.6, 6.55, 1.2);
s.addText("三条原则互为前提，缺一不可", { x: 3.95, y: 6.35, w: 4, h: 0.4, fontSize: 13, color: GRAY, fontFace: FONT });

// ── 5 核心能力 ───────────────────────────────────────
s = pptx.addSlide(); header(s, "02", "核心能力", "ReAct 智能体引擎 · 六大板块");
const caps = [
  ["ReAct 智能体", "内置 read / write / edit / glob / grep / bash / web_fetch 工具，MCP 工具可插拔接入，迭代上限可配（默认 100，1~1000）。", "1"],
  ["多模型接入", "智谱 / DashScope / OpenAI / DeepSeek / Claude / Kimi / 豆包 / SiliconFlow / Gemini / OpenRouter / Ollama 十一家预设 + 自定义端点。", "2"],
  ["上下文管理", "预算按当前模型自动推导，超限自动压缩；流式输出（SSE）全程可观测。", "3"],
  ["长期记忆", "跨会话沉淀用户偏好与项目约定，查重、更新、关联、遗忘全链路可控。", "4"],
  ["技能体系", "技能市场安装 / 加载，AGENT.md 基准提示词，个性化智能体的行为边界。", "5"],
  ["定时任务", "cron 调度常驻服务，让智能体按计划自主执行周期性工作。", "6"],
];
caps.forEach((c, i) => {
  const col = i % 3, row = Math.floor(i / 3);
  card(s, 0.85 + col * 4.0, 1.95 + row * 2.5, 3.75, 2.3, c[0], c[1], c[2]);
});

// ── 6 产品功能面 ─────────────────────────────────────
s = pptx.addSlide(); header(s, "03", "完整产品功能面", "不止是聊天窗口");
const feats = [
  ["欢迎页与多会话", "按时间分组、全局搜索（Ctrl+K）、近 30 日用量热力条"],
  ["工作区面板", "文件树 / 审查变更 / 内置浏览器三页签，随会话绑定工作区"],
  ["文件预览", "聊天位多标签页打开，行号高亮阅读"],
  ["设置中心", "模型 / MCP / 系统 / 工具 / 技能 / 记忆 / 个性 / 关于 八页整栏视图"],
  ["资料中心", "本机资料库全文检索与引用；附件随会话上传"],
  ["国际化", "Web 界面明暗双主题、中英双语（vue-i18n）"],
];
const marks = ["a", "b", "c", "d", "e", "f"];
feats.forEach((f, i) => {
  const col = i % 3, row = Math.floor(i / 3);
  card(s, 0.85 + col * 4.0, 2.0 + row * 2.5, 3.75, 2.3, f[0], f[1], marks[i]);
});

// ── 7 技术架构 ───────────────────────────────────────
s = pptx.addSlide(); header(s, "04", "技术架构", "单 crate 分层，一条 cargo build 全产出");
const layers = [
  ["产品层", "serve / server · tui · cli · main.rs"],
  ["框架层", "agent · model · context · memory · mcp · parser · tools · util"],
  ["前端 / 桌面", "Vue 3 + Vite + TS + Pinia + vue-i18n ｜ Tauri 2 壳内嵌 serve，磁盘伺服 ui/dist"],
];
layers.forEach((l, i) => {
  const y = 1.95 + i * 1.42;
  sketch(s, 1.2, y, 10.9, 1.2);
  s.addShape("rect", { x: 1.45, y: y + 0.22, w: 1.9, h: 0.76, fill: { color: HL } });
  s.addText(l[0], { x: 1.45, y: y + 0.24, w: 1.9, h: 0.72, fontSize: 16, bold: true, color: INK, align: "center", valign: "middle", fontFace: FONT });
  s.addText(l[1], { x: 3.6, y: y + 0.2, w: 8.3, h: 0.8, fontSize: 13.5, color: INK, fontFace: MONO, valign: "middle" });
  if (i < 2) arrow(s, 6.4, y + 1.24, 0.5);
});
sketch(s, 1.2, 6.28, 10.9, 0.6);
s.addText("运行时底座：Tokio 异步运行时 + Axum 0.8 HTTP 服务 + reqwest 客户端", { x: 1.2, y: 6.3, w: 10.9, h: 0.56, fontSize: 12.5, color: GRAY, italic: true, align: "center", valign: "middle", fontFace: FONT });

// ── 8 四种形态 ───────────────────────────────────────
s = pptx.addSlide(); header(s, "04", "一套后端 · 四种形态", "同一智能体，四种入口");
const forms = [
  ["serve", "默认", "nanook", "REST/SSE API + Web 页面 + 定时任务调度常驻服务"],
  ["TUI", "终端", "nanook --tui", "终端交互界面，输出排版对齐 Java 版 TUI"],
  ["CLI", "命令", "nanook --cli", "交互式 REPL，进程内直驱智能体"],
  ["桌面", "Desktop", "nanook-desktop", "Tauri 2 壳：窗口 + WebView 内嵌 serve 与页面"],
];
// 后端汇聚示意：中央圆 + 虚线
s.addShape("ellipse", { x: 5.97, y: 3.55, w: 1.4, h: 1.4, fill: { color: PAPER, transparency: 100 }, line: { color: INK, width: 1.2, dashType: "dash" } });
s.addText("同一\n核心", { x: 5.97, y: 3.55, w: 1.4, h: 1.4, align: "center", valign: "middle", fontSize: 15, bold: true, color: INK, fontFace: FONT });
forms.forEach((f, i) => {
  const x = 0.85 + i * 3.0;
  sketch(s, x, 2.15, 2.75, 4.0);
  s.addText(f[0], { x, y: 2.3, w: 2.75, h: 0.5, fontSize: 21, bold: true, color: INK, align: "center", fontFace: "Segoe UI" });
  s.addText("〔" + f[1] + "〕", { x, y: 2.82, w: 2.75, h: 0.3, fontSize: 11, color: GRAY, align: "center", fontFace: FONT });
  squiggle(s, x + 0.9, 3.2, 0.95);
  s.addText(f[2], { x: x + 0.15, y: 3.35, w: 2.45, h: 0.4, fontSize: 12, color: GRAY, fontFace: MONO, align: "center" });
  s.addText(f[3], { x: x + 0.25, y: 3.9, w: 2.25, h: 2.0, fontSize: 12, color: INK, valign: "top", align: "center", fontFace: FONT, lineSpacingMultiple: 1.3 });
});

// ── 9 数据与安全 ─────────────────────────────────────
s = pptx.addSlide(); header(s, "05", "数据与安全", "你的代码和密钥只留在本机");
const sec = [
  ["本地数据根 ~/.nanook/", "config.json（厂商/Key/参数）、AGENT.md、skills/、sessions/、workspaces/，结构清晰、可备份可迁移。", "🗂"],
  ["密钥不出本机", "API Key 仅写入本地 config.json，界面展示一律脱敏。", "🔑"],
  ["零遥测 · 零中转", "对话与产物全部本地存储，无遥测、无云端中转；模型调用直连所选厂商端点。", "🛡"],
  ["平滑迁移", "旧版 ~/.qualia/code 数据首次运行时一次性合并迁移（仅当目标项缺失时复制）。", "↻"],
];
sec.forEach((it, i) => {
  const col = i % 2, row = Math.floor(i / 2);
  card(s, 0.85 + col * 6.0, 2.0 + row * 2.5, 5.75, 2.3, it[0], it[1], it[2]);
});
s.addText("隐私边界在这里画死 ✂", { x: 9.6, y: 1.35, w: 2.6, h: 0.4, fontSize: 13, color: GRAY, fontFace: FONT, rotate: 355 });

// ── 10 快速开始 ──────────────────────────────────────
s = pptx.addSlide(); header(s, "06", "快速开始", "三步跑起来");
// 终端手绘框
sketch(s, 0.9, 1.95, 11.5, 4.3);
s.addText("$ 终端", { x: 1.2, y: 2.1, w: 3, h: 0.35, fontSize: 12, color: GRAY, fontFace: MONO });
s.addShape("rect", { x: 1.2, y: 2.5, w: 10.9, h: 0.015, fill: { color: FADE } });
s.addText([
  { text: "# 1. 构建与初始化", options: { color: GRAY, breakLine: true } },
  { text: "git clone https://gitee.com/lunarlanding/nanook.git", options: { breakLine: true } },
  { text: "cd nanook && cargo build --release", options: { breakLine: true } },
  { text: "./target/release/nanook init    # 选厂商 + 填 API Key + 定模型", options: { breakLine: true, paraSpaceAfter: 12 } },
  { text: "# 2. 启动（默认 serve 模式）", options: { color: GRAY, breakLine: true } },
  { text: "./target/release/nanook         # 打开 http://localhost:9090", options: { breakLine: true, paraSpaceAfter: 12 } },
  { text: "# 3. 终端形态", options: { color: GRAY, breakLine: true } },
  { text: "./target/release/nanook --tui   # 或 --cli", options: {} },
], { x: 1.25, y: 2.65, w: 10.9, h: 3.5, fontSize: 14.5, fontFace: MONO, color: INK, valign: "top" });
s.addText("环境要求：Rust stable（edition 2021）；前端 / 桌面包构建需 Node.js ^20.19.0 || >=22.12.0；桌面安装包经 cargo tauri build 产出 msi / nsis", { x: 0.9, y: 6.45, w: 11.5, h: 0.45, fontSize: 11.5, color: GRAY, fontFace: FONT });

// ── 11 测试与质量 ────────────────────────────────────
s = pptx.addSlide(); header(s, "06", "测试与质量", "可验证的工程");
const qa = [
  ["cargo test", "golden 解析回归、bash / 网络冒烟、MCP 与技能探针（tests/）"],
  ["前端质量门禁", "构建前自动执行 vue-tsc 类型检查，eslint 统一规范"],
  ["文档齐备", "使用手册、核心架构文档、对照 Java 版的优势与体量分析（docs/）"],
];
qa.forEach((q, i) => {
  const x = 0.85 + i * 4.0;
  sketch(s, x, 2.35, 3.75, 3.7);
  s.addText("✓", { x: x + 1.35, y: 2.65, w: 1.05, h: 1.05, fontSize: 44, bold: true, color: INK, align: "center", valign: "middle" });
  s.addShape("ellipse", { x: x + 1.27, y: 2.57, w: 1.21, h: 1.21, fill: { color: PAPER, transparency: 100 }, line: { color: INK, width: 1.2, dashType: "dash" } });
  s.addText(q[0], { x: x + 0.2, y: 3.85, w: 3.35, h: 0.5, fontSize: 17, bold: true, color: INK, align: "center", fontFace: MONO });
  squiggle(s, x + 1.5, 4.4, 0.75);
  s.addText(q[1], { x: x + 0.35, y: 4.6, w: 3.05, h: 1.3, fontSize: 11.5, color: INK, align: "center", fontFace: FONT, lineSpacingMultiple: 1.3, valign: "top" });
});

// ── 12 演进方向 ──────────────────────────────────────
s = pptx.addSlide(); header(s, "06", "演进方向", "从可用到好用");
// 手绘时间轴（虚线主线 + 圆点）
s.addShape("rect", { x: 1.0, y: 4.15, w: 11.3, h: 0.02, fill: { color: INK } });
s.addShape("ellipse", { x: 6.55, y: 4.06, w: 0.2, h: 0.2, fill: { color: PAPER }, line: { color: INK, width: 1.2 } });
s.addText("现在", { x: 6.35, y: 4.3, w: 0.7, h: 0.3, fontSize: 11, color: GRAY, align: "center", fontFace: FONT });
// 近期卡片（左上）
sketch(s, 0.85, 2.3, 5.55, 1.6);
marker(s, 1.15, 2.48, 1.7, "近期 · NOW", 15);
s.addText("打磨 Web 界面与桌面体验；扩展技能市场生态；深化记忆与资料中心的检索质量；完善 MCP 工具链的调试与观测。", { x: 1.15, y: 2.95, w: 5.0, h: 0.9, fontSize: 11.5, color: INK, fontFace: FONT, lineSpacingMultiple: 1.25, valign: "top" });
// 远期卡片（右下）
sketch(s, 6.95, 4.55, 5.55, 1.6);
marker(s, 7.25, 4.73, 1.8, "远期 · NEXT", 15);
s.addText("更多运行形态与分发渠道（安装包 / 一键脚本）；多智能体协作探索；围绕本地优先原则扩展隐私友好的云同步选项。", { x: 7.25, y: 5.2, w: 5.0, h: 0.9, fontSize: 11.5, color: INK, fontFace: FONT, lineSpacingMultiple: 1.25, valign: "top" });
arrow(s, 5.6, 3.1, 1.2);
s.addText("一点点来", { x: 5.55, y: 2.7, w: 1.5, h: 0.35, fontSize: 12, color: GRAY, fontFace: FONT, rotate: 353 });
s.addText("路线图为方向性描述，具体以版本发布说明为准。", { x: 0.85, y: 6.5, w: 11.5, h: 0.35, fontSize: 11, color: GRAY, italic: true, fontFace: FONT });

// ── 13 结尾 ──────────────────────────────────────────
s = pptx.addSlide();
bg(s);
// 灯塔涂鸦收尾
s.addShape("triangle", { x: 6.42, y: 1.5, w: 0.9, h: 1.1, fill: { color: PAPER }, line: { color: INK, width: 1.5 } });
s.addShape("triangle", { x: 6.75, y: 1.25, w: 0.26, h: 0.28, fill: { color: INK } });
s.addShape("triangle", { x: 4.1, y: 1.2, w: 2.4, h: 0.7, fill: { color: HL }, rotate: 12 });
s.addShape("triangle", { x: 7.0, y: 1.2, w: 2.4, h: 0.7, fill: { color: HL }, rotate: 348 });
s.addText("Nanook", { x: 0, y: 3.0, w: 13.333, h: 1.0, align: "center", fontSize: 48, bold: true, color: INK, fontFace: "Segoe UI", charSpacing: 6 });
s.addShape("rect", { x: 5.35, y: 4.08, w: 2.65, h: 0.16, fill: { color: HL } });
s.addText("为本地而生的 AI 编码助手", { x: 0, y: 4.2, w: 13.333, h: 0.6, align: "center", fontSize: 21, color: INK, fontFace: FONT });
s.addText("— 谢谢观看 · 完 —", { x: 0, y: 5.0, w: 13.333, h: 0.5, align: "center", fontSize: 15, color: GRAY, fontFace: FONT });
s.addText("gitee.com/lunarlanding/nanook · Apache 2.0", { x: 0, y: 6.6, w: 13.333, h: 0.4, align: "center", fontSize: 12, color: FADE, fontFace: "Segoe UI" });

pptx.writeFile({ fileName: "docs/Nanook-产品白皮书.pptx" }).then(f => console.log("OK " + f));
