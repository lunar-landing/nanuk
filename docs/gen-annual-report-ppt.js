// Nanuk 项目年报（金融行业年报风格）生成脚本
// 版式参考：券商/基金年报 —— 藏青 + 金色 + 米白，衬线大标题，章节编号，关键指标大数字卡片
const PptxGenJS = require("pptxgenjs");
const pptx = new PptxGenJS();
pptx.defineLayout({ name: "W", width: 13.333, height: 7.5 });
pptx.layout = "W";

// 年报配色
const NAVY = "0E2A47";      // 藏青主色
const NAVY2 = "16395F";     // 深蓝辅助
const GOLD = "B8912F";      // 金色点缀
const GOLDL = "D4B96A";     // 亮金
const CREAM = "F7F4EC";     // 米白底
const INK = "1F2937";       // 正文墨色
const GRAY = "6B7280";      // 次要灰

const bg = s => s.background = { color: CREAM };

// 章节页眉：金色章节号 + 衬线大标题 + 细金线 + 页眉页脚
function header(s, num, t, sub) {
  bg(s);
  s.addText(num, { x: 0.7, y: 0.32, w: 1.0, h: 0.8, fontSize: 40, bold: true, color: GOLDL, fontFace: "Georgia" });
  s.addText(t, { x: 1.6, y: 0.38, w: 9.5, h: 0.75, fontSize: 30, bold: true, color: NAVY, fontFace: "Georgia" });
  if (sub) s.addText(sub, { x: 1.62, y: 1.1, w: 11.0, h: 0.4, fontSize: 13, color: GRAY });
  s.addShape("line", { x: 0.7, y: 1.55, w: 11.93, h: 0, line: { color: GOLD, width: 1.5 } });
  s.addText("Nanuk 年度报告", { x: 0.7, y: 7.02, w: 4, h: 0.3, fontSize: 10, color: GRAY });
  s.addText("本地优先的 AI 编码助手 · v0.3.0", { x: 8.6, y: 7.02, w: 4.03, h: 0.3, fontSize: 10, color: GRAY, align: "right" });
}

function bullets(s, items, opts = {}) {
  s.addText(items.map(i => ({ text: i, options: { bullet: { code: "25AA", color: GOLD }, color: INK, breakLine: true, paraSpaceAfter: 12 } })),
    { x: 0.9, y: 1.85, w: 11.5, h: 4.9, fontSize: opts.size || 16, valign: "top", lineSpacingMultiple: 1.15 });
}

// 关键指标大数字卡（年报经典版式）
function metric(s, x, y, w, h, num, label, note) {
  s.addShape("rect", { x, y, w, h, fill: { color: "FFFFFF" }, line: { color: GOLD, width: 1 } });
  s.addShape("rect", { x, y, w, h: 0.07, fill: { color: GOLD } });
  s.addText(num, { x, y: y + 0.25, w, h: 0.85, fontSize: 38, bold: true, color: NAVY, align: "center", fontFace: "Georgia" });
  s.addText(label, { x, y: y + 1.15, w, h: 0.4, fontSize: 14, bold: true, color: INK, align: "center" });
  s.addText(note, { x: x + 0.15, y: y + 1.55, w: w - 0.3, h: h - 1.65, fontSize: 10.5, color: GRAY, align: "center", valign: "top" });
}

// 内容区块卡
function block(s, x, y, w, h, title, body, tcolor) {
  s.addShape("rect", { x, y, w, h, fill: { color: "FFFFFF" }, line: { color: "D9D2C0", width: 0.75 } });
  s.addShape("rect", { x, y, w: 0.06, h, fill: { color: tcolor || GOLD } });
  s.addText(title, { x: x + 0.25, y: y + 0.15, w: w - 0.45, h: 0.45, fontSize: 15, bold: true, color: tcolor || NAVY });
  s.addText(body, { x: x + 0.25, y: y + 0.6, w: w - 0.45, h: h - 0.75, fontSize: 11.5, color: INK, valign: "top", lineSpacingMultiple: 1.1 });
}

// ============ 1 封面 ============
let s = pptx.addSlide();
s.background = { color: NAVY };
s.addShape("rect", { x: 0, y: 0, w: 13.333, h: 0.25, fill: { color: GOLD } });
s.addShape("rect", { x: 0, y: 7.25, w: 13.333, h: 0.25, fill: { color: GOLD } });
s.addText("NANUK", { x: 0.7, y: 0.6, w: 5, h: 0.5, fontSize: 18, bold: true, color: GOLDL, charSpacing: 8 });
s.addText("年 度 报 告", { x: 0.7, y: 1.15, w: 5, h: 0.5, fontSize: 14, color: "C9D4E3", charSpacing: 6 });
s.addText("Nanuk", { x: 0.7, y: 2.55, w: 12, h: 1.3, fontSize: 66, bold: true, color: "FFFFFF", fontFace: "Georgia" });
s.addText("本地优先的 AI 编码助手 · Rust 单二进制", { x: 0.72, y: 3.95, w: 12, h: 0.7, fontSize: 26, color: GOLDL });
s.addText("ReAct 智能体 × MCP 工具链 ｜ 一套后端 · 四种形态：桌面 / Web / TUI / CLI",
  { x: 0.72, y: 4.75, w: 12, h: 0.5, fontSize: 15, color: "C9D4E3" });
s.addShape("line", { x: 0.72, y: 5.6, w: 6.5, h: 0, line: { color: GOLD, width: 1.5 } });
s.addText("报告期：2026 财年　　版本：v0.3.0　　开源许可：Apache License 2.0",
  { x: 0.72, y: 5.8, w: 12, h: 0.4, fontSize: 13, color: "9FB0C6" });
s.addText("gitee.com/lunarlanding/nanuk", { x: 0.72, y: 6.6, w: 12, h: 0.4, fontSize: 12, color: "9FB0C6" });

// ============ 2 卷首语 ============
s = pptx.addSlide(); header(s, "01", "卷首语", "致使用者与社区");
s.addShape("rect", { x: 0.9, y: 1.9, w: 7.6, h: 4.8, fill: { color: "FFFFFF" }, line: { color: "D9D2C0", width: 0.75 } });
s.addText(
  "过去一年，Nanuk 完成了从 Java 原型（Pharos 0.2.0）到 Rust 原生实现的整体跃迁：以单个二进制交付桌面、Web、TUI、CLI 四种产品形态，启动更快、体量更小、零 JVM 依赖。\n\n我们坚持「本地优先」的产品哲学——数据全部落在 ~/.nanuk/，无云端账号依赖，前端资源全部本地化，桌面版离线可用。智能体内核持续精进：ReAct 循环、MCP 工具生态、上下文自动压缩与长期记忆协同工作，让每一次对话都高效可控。\n\n展望新的一年，我们将围绕技能市场、多智能体协作与更深的编辑器集成持续投入，把 Nanuk 打造为开发者桌面旁最可靠的 AI 工作伙伴。",
  { x: 1.2, y: 2.15, w: 7.0, h: 4.3, fontSize: 14, color: INK, valign: "top", lineSpacingMultiple: 1.35 });
s.addShape("rect", { x: 8.85, y: 1.9, w: 3.75, h: 4.8, fill: { color: NAVY } });
s.addShape("rect", { x: 8.85, y: 1.9, w: 3.75, h: 0.1, fill: { color: GOLD } });
s.addText("报告要点", { x: 9.15, y: 2.2, w: 3.2, h: 0.5, fontSize: 17, bold: true, color: GOLDL });
s.addText([
  { text: "◆ 完成全量 Rust 重写，单二进制交付", options: { breakLine: true, paraSpaceAfter: 10 } },
  { text: "◆ 接入 11 家模型厂商预设", options: { breakLine: true, paraSpaceAfter: 10 } },
  { text: "◆ 桌面宠物、定时任务、技能市场相继落地", options: { breakLine: true, paraSpaceAfter: 10 } },
  { text: "◆ 数据本地化，隐私零上云", options: {} },
], { x: 9.15, y: 2.8, w: 3.2, h: 3.6, fontSize: 12.5, color: "DDE6F0", valign: "top" });

// ============ 3 关键经营指标 ============
s = pptx.addSlide(); header(s, "02", "年度关键指标", "工程与产品核心数据一览");
metric(s, 0.9, 1.95, 2.7, 2.5, "35", "Rust 源文件", "框架层 + 产品层单 crate 分层");
metric(s, 3.85, 1.95, 2.7, 2.5, "14,334", "Rust 代码行", "cargo build 一次产出全部形态");
metric(s, 6.8, 1.95, 2.7, 2.5, "27,615", "前端代码行", "Vue 3 + TypeScript 工程");
metric(s, 9.75, 1.95, 2.7, 2.5, "11", "模型厂商预设", "另支持自定义 OpenAI 兼容端点");
metric(s, 0.9, 4.75, 2.7, 2.0, "4", "产品形态", "桌面 / Web / TUI / CLI");
metric(s, 3.85, 4.75, 2.7, 2.0, "7+", "内置工具", "read/write/edit/glob/grep/bash/web_fetch");
metric(s, 6.8, 4.75, 2.7, 2.0, "MCP", "工具协议", "外部工具可插拔接入");
metric(s, 9.75, 4.75, 2.7, 2.0, "100%", "本地化", "数据与资源不出本机");

// ============ 04 业务概览 ============
s = pptx.addSlide(); header(s, "03", "业务概览", "一个二进制，一个工作台，数据不出本机");
bullets(s, [
  "定位：本地优先的 AI 编码助手，单个 Rust 二进制即可运行，无云端账号依赖，隐私数据零上云",
  "默认 serve 模式常驻：REST/SSE 服务 + Web 界面（localhost:9090），流式输出全程可观测",
  "同一后端承载 TUI / CLI 终端形态（经 ServeManager 自动拉起常驻服务），桌面形态由 Tauri 2 壳承载",
  "源自 Java 版 Pharos 0.2.0 的 1:1 Rust 重写——更小体量、更快启动、零 JVM 依赖",
  "完整产品面：多会话、工作区绑定、附件、资料中心、长期记忆、定时任务、技能市场、AGENT.md",
]);

// ============ 05 核心业务回顾：智能体内核 ============
s = pptx.addSlide(); header(s, "04", "核心业务回顾 · 智能体内核", "ReAct 循环 × 工具链 × 上下文治理");
block(s, 0.9, 1.9, 3.75, 2.35, "ReAct 智能体循环",
  "内置 read / write / edit / glob / grep / bash / web_fetch 七类工具，MCP 工具可插拔接入；迭代上限可配置（默认 1024，范围 1~2048），推理-行动-观察闭环稳定运行。");
block(s, 4.85, 1.9, 3.75, 2.35, "多模型接入",
  "智谱 / DashScope / OpenAI / DeepSeek / Claude / Kimi / 豆包 / SiliconFlow / Gemini / OpenRouter / Ollama 十一家厂商预设，外加自定义 OpenAI 兼容端点，密钥脱敏管理。");
block(s, 8.8, 1.9, 3.6, 2.35, "上下文治理",
  "预算按当前模型自动推导，超限自动压缩；输入框常驻占用条，含 70% 压缩触发线刻度与构成占比明细，上下文状态一目了然。");
block(s, 0.9, 4.5, 5.6, 2.2, "长期记忆与知识资产",
  "跨会话长期记忆支持查重、更新与遗忘；资料中心承载团队文档与 wiki；技能市场支持联网搜索一键安装，AGENT.md 作为基准提示词统一约束智能体行为。");
block(s, 6.7, 4.5, 5.7, 2.2, "桌面宠物与通知体系",
  "悬浮桌面的任务伙伴「牛哞」/ 白熊双形象，按任务状态切换待机 / 思考 / 干活动画，气泡实时滚动并行任务；会话回复与定时任务完成弹系统通知，在线更新一键升级。");

// ============ 06 产品形态矩阵 ============
s = pptx.addSlide(); header(s, "05", "产品形态矩阵", "一套后端 · 四种形态，终端形态经 ServeManager 走 HTTP/SSE");
const forms = [
  ["serve（默认）", "nanuk", "REST/SSE API + Web 页面 + 定时任务调度常驻服务"],
  ["TUI", "nanuk --tui", "终端交互界面，输出排版对齐 Java 版 TUI"],
  ["CLI", "nanuk --cli", "交互式 REPL，进程内直驱智能体"],
  ["桌面", "nanuk-desktop", "Tauri 2 壳：窗口 + WebView 内嵌 serve 与页面"],
];
forms.forEach((f, i) => {
  const x = 0.9 + i * 2.95;
  s.addShape("rect", { x, y: 2.0, w: 2.7, h: 3.4, fill: { color: "FFFFFF" }, line: { color: GOLD, width: 1 } });
  s.addShape("rect", { x, y: 2.0, w: 2.7, h: 0.65, fill: { color: NAVY } });
  s.addText(f[0], { x: x + 0.15, y: 2.08, w: 2.4, h: 0.5, fontSize: 16, bold: true, color: GOLDL, align: "center" });
  s.addText(f[1], { x: x + 0.15, y: 2.9, w: 2.4, h: 0.4, fontSize: 12, color: GRAY, fontFace: "Consolas", align: "center" });
  s.addText(f[2], { x: x + 0.2, y: 3.45, w: 2.3, h: 1.8, fontSize: 12, color: INK, valign: "top", align: "center", lineSpacingMultiple: 1.15 });
});
s.addText("「一次构建，处处运行」：cargo build --release 一次产出全部形态，桌面安装包经 cargo tauri build 生成 msi / nsis。",
  { x: 0.9, y: 5.9, w: 11.6, h: 0.5, fontSize: 13, color: GRAY, italic: true });

// ============ 07 产品功能面 ============
s = pptx.addSlide(); header(s, "06", "产品功能面", "开箱即用的完整工作台");
bullets(s, [
  "欢迎页与多会话：按时间分组会话列表、全局搜索（Ctrl+K）、近 30 日用量热力条",
  "工作区面板：文件树 / 审查变更 / 内置浏览器三页签，随会话绑定工作区",
  "文件预览：聊天位多标签页打开工作区文件，行号高亮阅读",
  "设置中心：模型 / MCP / 系统 / 工具 / 技能 / 记忆 / 通知 / 归档 / 个性 / 宠物 / 关于 整栏视图",
  "国际化与主题：Web 界面明暗双主题、中英双语（vue-i18n）",
  "定时任务：六段 cron 表达式调度，配合桌面通知形成无人值守工作流",
]);

// ============ 08 技术架构 ============
s = pptx.addSlide(); header(s, "07", "技术架构", "单 crate 分层，一条 cargo build 全产出");
const layers = [
  ["产品层", "serve / server · service · tui · cli · main.rs"],
  ["框架层", "agent · model · context · memory · mcp · parser · truncate · tools · util"],
  ["前端 / 桌面", "Vue 3 + Vite + TS + Pinia + vue-i18n ｜ Tauri 2 壳内嵌 serve，磁盘伺服 ui/dist"],
];
layers.forEach((l, i) => {
  const y = 1.85 + i * 1.4;
  s.addShape("rect", { x: 1.2, y, w: 10.9, h: 1.15, fill: { color: "FFFFFF" }, line: { color: "D9D2C0", width: 0.75 } });
  s.addShape("rect", { x: 1.2, y, w: 0.08, h: 1.15, fill: { color: i === 1 ? GOLD : NAVY } });
  s.addText(l[0], { x: 1.55, y: y + 0.12, w: 2.3, h: 0.5, fontSize: 17, bold: true, color: NAVY, fontFace: "Georgia" });
  s.addText(l[1], { x: 4.0, y: y + 0.15, w: 7.9, h: 0.85, fontSize: 13.5, color: INK, valign: "top" });
});
s.addShape("rect", { x: 1.2, y: 6.2, w: 10.9, h: 0.6, fill: { color: NAVY } });
s.addText("运行时底座：Tokio 异步运行时 + Axum 0.8 HTTP 服务 + reqwest（rustls）客户端 + serde 序列化",
  { x: 1.45, y: 6.28, w: 10.5, h: 0.45, fontSize: 13, color: GOLDL });

// ============ 09 数据与隐私治理（风控章节） ============
s = pptx.addSlide(); header(s, "08", "数据治理与安全", "本地优先：数据不出本机，密钥脱敏管理");
block(s, 0.9, 1.9, 5.6, 2.3, "数据资产目录（~/.nanuk/）",
  "config.json 全局配置（init 向导写入）；AGENT.md 基准提示词；skills/ 已安装技能；sessions/ 会话数据与附件；workspaces/ 工作区记录；materials/ 资料中心；memories.json 长期记忆；schedules.json 定时任务。");
block(s, 6.7, 1.9, 5.7, 2.3, "隐私与密钥安全",
  "全部数据与前端资源本地化，桌面版离线可用；API Key 脱敏展示、独立 secrets 管理；无云端账号体系，用户数据所有权完整归用户。");
block(s, 0.9, 4.5, 5.6, 2.2, "平滑迁移",
  "旧版 ~/.qualia/code 数据在首次运行时一次性合并迁移（仅当目标项缺失时复制），保障老用户升级无痛衔接。");
block(s, 6.7, 4.5, 5.7, 2.2, "在线更新与分发",
  "内置更新检查（Gitee Release + 签名安装包），设置→关于一键升级；桌面安装包产出 msi / nsis（Windows）。");

// ============ 10 风险与展望 ============
s = pptx.addSlide(); header(s, "09", "展望与路线", "下一财年重点投入方向");
bullets(s, [
  "智能体能力升级：多智能体协作、子智能体编排，提升复杂工程任务的自动化率",
  "生态扩展：技能市场持续丰富，MCP 工具生态深度对接",
  "体验深化：更深的编辑器与 IDE 集成，桌面宠物交互持续打磨",
  "质量与效能：golden 回归、bash / 网络冒烟、MCP 与技能探针测试体系持续加固",
  "开源社区：Apache 2.0 许可，欢迎社区共建——gitee.com/lunarlanding/nanuk",
]);

// ============ 11 结尾 ============
s = pptx.addSlide();
s.background = { color: NAVY };
s.addShape("rect", { x: 0, y: 0, w: 13.333, h: 0.25, fill: { color: GOLD } });
s.addShape("rect", { x: 0, y: 7.25, w: 13.333, h: 0.25, fill: { color: GOLD } });
s.addText("Nanuk · 为本地而生的 AI 编码助手", { x: 0, y: 2.8, w: 13.333, h: 1.0, align: "center", fontSize: 38, bold: true, color: "FFFFFF", fontFace: "Georgia" });
s.addShape("line", { x: 5.4, y: 4.0, w: 2.5, h: 0, line: { color: GOLD, width: 2 } });
s.addText("谢谢观看", { x: 0, y: 4.25, w: 13.333, h: 0.6, align: "center", fontSize: 20, color: GOLDL, charSpacing: 6 });
s.addText("gitee.com/lunarlanding/nanuk  ·  Apache License 2.0", { x: 0, y: 6.5, w: 13.333, h: 0.4, align: "center", fontSize: 12, color: "9FB0C6" });

pptx.writeFile({ fileName: "docs/Nanuk-项目年报.pptx" }).then(f => console.log("OK " + f));
