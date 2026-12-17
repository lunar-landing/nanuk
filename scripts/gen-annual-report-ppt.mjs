// 金融年报风格 · Nanuk 项目介绍 PPT 生成器
import pptxgen from "pptxgenjs";

const NAVY = "0B2545";      // 深藏青
const NAVY2 = "13315C";
const GOLD = "C9A227";      // 金融金
const GOLD_L = "E4C65B";
const INK = "1B2733";
const GREY = "6B7684";
const PAPER = "F7F8FA";
const LINE = "D8DDE3";
const W = 13.333, H = 7.5;

const p = new pptxgen();
p.defineLayout({ name: "WIDE", width: W, height: H });
p.layout = "WIDE";
p.author = "Nanuk";

// ---------- 公共元素 ----------
function pageChrome(slide, idx, total, section) {
  // 顶部细金线
  slide.addShape("line", { x: 0, y: 0.62, w: W, h: 0, line: { color: GOLD, width: 1.2 } });
  // 页眉
  slide.addText("NANUK · 项目年报", { x: 0.55, y: 0.18, w: 4, h: 0.3, fontFace: "微软雅黑", fontSize: 10, color: GREY, charSpacing: 2 });
  slide.addText(section, { x: W - 4.55, y: 0.18, w: 4, h: 0.3, align: "right", fontFace: "微软雅黑", fontSize: 10, color: GREY, charSpacing: 2 });
  // 页脚
  slide.addShape("line", { x: 0.55, y: H - 0.5, w: W - 1.1, h: 0, line: { color: LINE, width: 0.75 } });
  slide.addText(`第 ${idx} 页 / 共 ${total} 页`, { x: 0.55, y: H - 0.42, w: 3, h: 0.3, fontFace: "微软雅黑", fontSize: 9, color: GREY });
  slide.addText("本材料仅供技术交流参考", { x: W - 4.55, y: H - 0.42, w: 4, h: 0.3, align: "right", fontFace: "微软雅黑", fontSize: 9, color: GREY });
}

function sectionTitle(slide, kicker, title) {
  slide.addText(kicker, { x: 0.55, y: 0.85, w: 6, h: 0.32, fontFace: "Arial", fontSize: 12, bold: true, color: GOLD, charSpacing: 3 });
  slide.addText(title, { x: 0.55, y: 1.14, w: 10, h: 0.65, fontFace: "微软雅黑", fontSize: 28, bold: true, color: NAVY });
  slide.addShape("line", { x: 0.57, y: 1.85, w: 1.6, h: 0, line: { color: GOLD, width: 2.5 } });
}

function kpiCard(slide, x, y, w, h, num, unit, label, sub) {
  slide.addShape("roundRect", { x, y, w, h, rectRadius: 0.04, fill: { color: "FFFFFF" }, line: { color: LINE, width: 1 }, shadow: { type: "outer", color: "9AA5B1", blur: 6, offset: 2, opacity: 0.25 } });
  slide.addShape("rect", { x, y, w: 0.06, h, fill: { color: GOLD } });
  slide.addText([
    { text: num, options: { fontFace: "Arial", fontSize: 34, bold: true, color: NAVY } },
    { text: " " + unit, options: { fontFace: "微软雅黑", fontSize: 13, color: GREY } },
  ], { x: x + 0.2, y: y + 0.12, w: w - 0.35, h: 0.62 });
  slide.addText(label, { x: x + 0.2, y: y + 0.78, w: w - 0.35, h: 0.3, fontFace: "微软雅黑", fontSize: 13, bold: true, color: INK });
  if (sub) slide.addText(sub, { x: x + 0.2, y: y + 1.08, w: w - 0.35, h: 0.55, fontFace: "微软雅黑", fontSize: 10, color: GREY });
}

const TOTAL = 13;

// ---------- 图表辅助 ----------
function barPair(slide, x, y, w, h, label, vOff, vOn, maxV, unitOn) {
  const bh = h - 0.42;
  const bw = 0.62, gap = 0.35;
  const h1 = (vOff / maxV) * bh, h2 = (vOn / maxV) * bh;
  slide.addText(label, { x, y: y + h - 0.38, w: bw * 2 + gap + 0.3, h: 0.3, align: "center", fontFace: "微软雅黑", fontSize: 10, color: GREY });
  slide.addShape("rect", { x: x + 0.15, y: y + h - 0.42 - h1, w: bw, h: h1, fill: { color: "B4553F" } });
  slide.addShape("rect", { x: x + bw + 0.5, y: y + h - 0.42 - h2, w: bw, h: h2, fill: { color: GOLD } });
  slide.addText(String(vOff), { x: x - 0.2, y: y + h - 0.72 - h1, w: bw + 0.5, h: 0.28, align: "center", fontFace: "Arial", fontSize: 11, bold: true, color: "B4553F" });
  slide.addText(unitOn || String(vOn), { x: x + bw + 0.15, y: y + h - 0.72 - h2, w: bw + 0.5, h: 0.28, align: "center", fontFace: "Arial", fontSize: 11, bold: true, color: GOLD });
}
function legendPair(slide, x, y) {
  slide.addShape("rect", { x, y, w: 0.18, h: 0.18, fill: { color: "B4553F" } });
  slide.addText("优化前", { x: x + 0.24, y: y - 0.04, w: 0.8, h: 0.26, fontFace: "微软雅黑", fontSize: 10, color: GREY });
  slide.addShape("rect", { x: x + 1.05, y, w: 0.18, h: 0.18, fill: { color: GOLD } });
  slide.addText("优化后", { x: x + 1.29, y: y - 0.04, w: 0.8, h: 0.26, fontFace: "微软雅黑", fontSize: 10, color: GREY });
}

// ================= 封面 =================
let s = p.addSlide();
s.background = { color: NAVY };
s.addShape("rect", { x: 0, y: 0, w: W, h: 0.09, fill: { color: GOLD } });
s.addShape("rect", { x: 0, y: H - 0.55, w: W, h: 0.55, fill: { color: NAVY2 } });
// 装饰性同心弧（极简金融风）
s.addShape("ellipse", { x: 8.6, y: -1.6, w: 7.2, h: 7.2, fill: { type: "none" }, line: { color: NAVY2, width: 1.5 } });
s.addShape("ellipse", { x: 9.6, y: -0.6, w: 5.2, h: 5.2, fill: { type: "none" }, line: { color: GOLD, width: 1, transparency: 40 } });
s.addText("NANUK", { x: 0.9, y: 1.55, w: 9, h: 1.2, fontFace: "Arial", fontSize: 66, bold: true, color: "FFFFFF", charSpacing: 6 });
s.addText("项 目 年 度 报 告", { x: 0.95, y: 2.8, w: 8, h: 0.7, fontFace: "微软雅黑", fontSize: 26, color: GOLD_L, charSpacing: 8 });
s.addShape("line", { x: 0.98, y: 3.75, w: 3.2, h: 0, line: { color: GOLD, width: 2 } });
s.addText("本地优先的 AI 编码助手 · Rust 单二进制", { x: 0.95, y: 3.95, w: 9, h: 0.5, fontFace: "微软雅黑", fontSize: 16, color: "D6DEE8" });
s.addText("ReAct 智能体 × MCP 工具链 · 一套后端，四种形态：桌面 / Web / TUI / CLI", { x: 0.95, y: 4.45, w: 10, h: 0.45, fontFace: "微软雅黑", fontSize: 13, color: "9FB0C4" });
s.addText([
  { text: "报告期间  ", options: { color: "9FB0C4" } },
  { text: "2026 财年    ", options: { color: "FFFFFF", bold: true } },
  { text: "版本基线  ", options: { color: "9FB0C4" } },
  { text: "v0.3.0    ", options: { color: "FFFFFF", bold: true } },
  { text: "开源许可  ", options: { color: "9FB0C4" } },
  { text: "Apache-2.0", options: { color: "FFFFFF", bold: true } },
], { x: 0.95, y: 5.6, w: 10, h: 0.4, fontFace: "微软雅黑", fontSize: 13 });
s.addText("编制：Nanuk 项目组", { x: 0.95, y: H - 0.45, w: 6, h: 0.3, fontFace: "微软雅黑", fontSize: 10, color: "8CA0B8" });

// ================= 目录 =================
s = p.addSlide();
s.background = { color: PAPER };
pageChrome(s, 2, TOTAL, "目录");
s.addShape("rect", { x: 0, y: 0, w: 4.1, h: H, fill: { color: NAVY } });
s.addText("目录", { x: 0.55, y: 2.5, w: 3, h: 0.9, fontFace: "微软雅黑", fontSize: 40, bold: true, color: "FFFFFF", charSpacing: 6 });
s.addText("CONTENTS", { x: 0.58, y: 3.45, w: 3, h: 0.4, fontFace: "Arial", fontSize: 14, color: GOLD_L, charSpacing: 4 });
const toc = [
  ["01", "摘要 · 执行概览", "项目定位与核心指标速览"],
  ["02", "业务板块 · 产品能力", "智能体、模型、产品面全景"],
  ["03", "技术架构", "单 crate 分层与一次提问的旅程"],
  ["04", "运营形态 · 渠道", "桌面 / Web / TUI / CLI 四形态"],
  ["05", "资产质量 · 工程治理", "测试、安全与本地优先数据"],
  ["06", "路线图 · 展望与风险披露", "迭代节奏与已知限制"],
];
toc.forEach((t, i) => {
  const y = 1.0 + i * 0.92;
  s.addText(t[0], { x: 4.7, y, w: 0.9, h: 0.6, fontFace: "Arial", fontSize: 26, bold: true, color: GOLD });
  s.addText(t[1], { x: 5.7, y: y + 0.02, w: 6.5, h: 0.4, fontFace: "微软雅黑", fontSize: 18, bold: true, color: NAVY });
  s.addText(t[2], { x: 5.7, y: y + 0.4, w: 6.8, h: 0.3, fontFace: "微软雅黑", fontSize: 11, color: GREY });
  if (i < toc.length - 1) s.addShape("line", { x: 4.7, y: y + 0.78, w: 7.9, h: 0, line: { color: LINE, width: 0.75 } });
});

// ================= 01 摘要 =================
s = p.addSlide();
s.background = { color: "FFFFFF" };
pageChrome(s, 3, TOTAL, "01 摘要 · 执行概览");
sectionTitle(s, "01 · EXECUTIVE SUMMARY", "执行摘要");
s.addText("Nanuk 是一个本地优先的 AI 编码助手：单个 Rust 二进制默认以 serve 模式常驻，提供 REST/SSE 服务与 Web 界面，同一后端承载 TUI / CLI 终端形态，桌面形态由 Tauri 2 壳承载。核心引擎为 ReAct 智能体循环，内置七类基础工具并支持 MCP 协议扩展，接入十一家模型厂商预设。数据全部落盘本机（~/.nanuk/），无云端依赖。",
  { x: 0.55, y: 2.0, w: 12.2, h: 0.95, fontFace: "微软雅黑", fontSize: 12.5, color: INK, lineSpacingMultiple: 1.25 });
s.addText("核心指标一览", { x: 0.55, y: 3.1, w: 4, h: 0.35, fontFace: "微软雅黑", fontSize: 13, bold: true, color: NAVY });
kpiCard(s, 0.55, 3.55, 2.95, 1.7, "14,334", "行", "Rust 后端代码", "单 crate 分层，28 个源文件模块");
kpiCard(s, 3.7, 3.55, 2.95, 1.7, "27,615", "行", "前端代码", "Vue 3 + TS + Pinia，明暗双主题");
kpiCard(s, 6.85, 3.55, 2.95, 1.7, "11", "家", "模型厂商预设", "另支持自定义 OpenAI 兼容端点");
kpiCard(s, 10.0, 3.55, 2.78, 1.7, "4", "种", "运行形态", "桌面 / Web / TUI / CLI 共用后端");
s.addShape("roundRect", { x: 0.55, y: 5.55, w: 12.23, h: 1.2, rectRadius: 0.04, fill: { color: PAPER }, line: { color: LINE, width: 1 } });
s.addText([
  { text: "亮点速览  ", options: { bold: true, color: GOLD, fontSize: 12 } },
  { text: "上下文自动压缩（70% 触发线）· 桌面宠物任务伴侣 · 技能市场一键安装 · 定时任务（6 段 cron）· 长期记忆 · 密钥 DPAPI 静态加密 · 三平台 CI 发布（单二进制约 12.1MB）", options: { color: INK, fontSize: 12 } },
], { x: 0.8, y: 5.75, w: 11.7, h: 0.85, fontFace: "微软雅黑", lineSpacingMultiple: 1.2 });

// ================= 02 业务板块 =================
s = p.addSlide();
s.background = { color: PAPER };
pageChrome(s, 4, TOTAL, "02 业务板块 · 产品能力");
sectionTitle(s, "02 · BUSINESS SEGMENTS", "产品能力全景：五大业务板块");
const segs = [
  ["智能体引擎", "ReAct 循环 · 迭代上限可配（默认 100，1~1000）", "read / write / edit / glob / grep / bash / web_fetch 内置工具，MCP 协议接入外部工具"],
  ["模型接入", "十一家厂商预设 · 自定义兼容端点", "智谱 / DashScope / OpenAI / DeepSeek / Claude / Kimi / 豆包 / SiliconFlow / Gemini / OpenRouter / Ollama"],
  ["上下文治理", "自动压缩 · 用量可观测", "预算按模型推导，SSE 流式全程可视；输入框常驻占用条，70% 压缩触发线与构成占比明细"],
  ["产品功能面", "多会话 · 资料中心 · 记忆 · 定时任务", "工作区绑定切换、附件（图片/PDF/Word）、技能市场、AGENT.md、编辑重发 / 导出 Markdown"],
  ["体验增值", "桌面宠物 · 通知 · 在线更新", "牛哞宠物按任务状态切换动画，多气泡实时滚动并行任务；系统通知与签名安装包一键升级"],
];
segs.forEach((g, i) => {
  const y = 2.05 + i * 0.98;
  s.addShape("roundRect", { x: 0.55, y, w: 12.23, h: 0.88, rectRadius: 0.03, fill: { color: "FFFFFF" }, line: { color: LINE, width: 1 } });
  s.addShape("rect", { x: 0.55, y, w: 0.07, h: 0.88, fill: { color: GOLD } });
  s.addText(`0${i + 1}`, { x: 0.8, y: y + 0.22, w: 0.7, h: 0.45, fontFace: "Arial", fontSize: 22, bold: true, color: GOLD });
  s.addText(g[0], { x: 1.6, y: y + 0.08, w: 2.3, h: 0.35, fontFace: "微软雅黑", fontSize: 14, bold: true, color: NAVY });
  s.addText(g[1], { x: 1.6, y: y + 0.45, w: 4.6, h: 0.3, fontFace: "微软雅黑", fontSize: 10.5, color: GREY });
  s.addText(g[2], { x: 6.4, y: y + 0.08, w: 6.2, h: 0.75, fontFace: "微软雅黑", fontSize: 10.5, color: INK, lineSpacingMultiple: 1.15, valign: "middle" });
});

// ================= 03 技术架构 =================
s = p.addSlide();
s.background = { color: "FFFFFF" };
pageChrome(s, 5, TOTAL, "03 技术架构");
sectionTitle(s, "03 · ARCHITECTURE", "技术架构：单 crate 分层");
const layers = [
  ["入口层", "main.rs · tui.rs · cli.rs", NAVY],
  ["服务层", "server/（axum REST + SSE）· service/（chat / data_store / skills / schedule / material / longterm …）", NAVY2],
  ["框架层", "agent（ReAct 循环）· model（Provider 表驱动）· context / compact / truncate · memory · mcp · parser · tools · secrets", "1B4062"],
  ["基座", "tokio 异步运行时 · axum 0.8 · reqwest（rustls）· serde · cron · pdf-extract · Tauri 2 桌面壳", "274B77"],
];
layers.forEach((l, i) => {
  const y = 2.05 + i * 0.92;
  s.addShape("roundRect", { x: 1.3, y, w: 10.7, h: 0.8, rectRadius: 0.03, fill: { color: l[2] }, line: { type: "none" } });
  s.addText(l[0], { x: 1.55, y: y + 0.06, w: 1.6, h: 0.35, fontFace: "微软雅黑", fontSize: 14, bold: true, color: GOLD_L });
  s.addText(l[1], { x: 1.55, y: y + 0.4, w: 10.2, h: 0.35, fontFace: "微软雅黑", fontSize: 10.5, color: "E6EDF5" });
  s.addShape("triangle", { x: 0.85, y: y + 0.28, w: 0.35, h: 0.24, fill: { color: GOLD }, rotate: 180 });
});
s.addText("一次提问的旅程：用户输入 → 提示词三段组装（系统基准 + AGENT.md + 上下文）→ 模型流式响应 → ReAct 工具循环（读写/检索/命令，权限审批闸门）→ 上下文超预算时滞回摘要压缩 → SSE 推流至前端并落盘会话历史。",
  { x: 1.3, y: 5.85, w: 10.7, h: 0.95, fontFace: "微软雅黑", fontSize: 11.5, color: INK, lineSpacingMultiple: 1.25 });

// ================= 04 运营形态 =================
s = p.addSlide();
s.background = { color: PAPER };
pageChrome(s, 6, TOTAL, "04 运营形态 · 渠道");
sectionTitle(s, "04 · DELIVERY CHANNELS", "四种运行形态，一套后端");
const forms = [
  ["Serve（默认）", "nanuk", "REST/SSE API + Web 页面 + 定时任务调度常驻服务，浏览器访问 localhost:9090"],
  ["TUI", "nanuk --tui", "终端交互界面，全功能键盘操作"],
  ["CLI", "nanuk --cli", "交互式 REPL，脚本与管道友好"],
  ["桌面", "nanuk-desktop", "Tauri 2 壳内嵌 serve，msi / nsis 安装包，离线可用"],
];
forms.forEach((f, i) => {
  const x = 0.55 + i * 3.13;
  s.addShape("roundRect", { x, y: 2.1, w: 2.93, h: 2.5, rectRadius: 0.04, fill: { color: "FFFFFF" }, line: { color: LINE, width: 1 }, shadow: { type: "outer", color: "9AA5B1", blur: 6, offset: 2, opacity: 0.2 } });
  s.addShape("rect", { x, y: 2.1, w: 2.93, h: 0.09, fill: { color: GOLD } });
  s.addText(f[0], { x: x + 0.22, y: 2.35, w: 2.5, h: 0.4, fontFace: "微软雅黑", fontSize: 16, bold: true, color: NAVY });
  s.addText(f[1], { x: x + 0.22, y: 2.78, w: 2.5, h: 0.3, fontFace: "Consolas", fontSize: 11, color: GOLD });
  s.addText(f[2], { x: x + 0.22, y: 3.15, w: 2.5, h: 1.3, fontFace: "微软雅黑", fontSize: 10.5, color: INK, lineSpacingMultiple: 1.2 });
});
s.addText("分发渠道", { x: 0.55, y: 4.95, w: 3, h: 0.35, fontFace: "微软雅黑", fontSize: 13, bold: true, color: NAVY });
const chans = [
  ["三平台 CI 发布", "GitHub Release：Windows zip / macOS·Linux tar.gz，tag 推送自动挂载"],
  ["单二进制约 12.1 MB", "零运行时依赖，下载即用；前端资源 npm 全本地化，无 CDN"],
  ["在线更新", "内置更新检查 + 签名安装包，设置→关于一键升级"],
];
chans.forEach((c, i) => {
  const x = 0.55 + i * 4.13;
  s.addShape("roundRect", { x, y: 5.4, w: 3.93, h: 1.35, rectRadius: 0.03, fill: { color: "FFFFFF" }, line: { color: LINE, width: 1 } });
  s.addText(c[0], { x: x + 0.2, y: 5.52, w: 3.5, h: 0.35, fontFace: "微软雅黑", fontSize: 12.5, bold: true, color: GOLD });
  s.addText(c[1], { x: x + 0.2, y: 5.9, w: 3.55, h: 0.75, fontFace: "微软雅黑", fontSize: 10.5, color: INK, lineSpacingMultiple: 1.15 });
});

// ================= 05 资产质量 =================
s = p.addSlide();
s.background = { color: "FFFFFF" };
pageChrome(s, 7, TOTAL, "05 资产质量 · 工程治理");
sectionTitle(s, "05 · ENGINEERING QUALITY", "资产质量与工程治理");
const q = [
  ["测试资产", "golden 解析回归 · bash / 网络冒烟 · MCP 与技能探针，cargo test 一键回归"],
  ["数据治理", "全部落盘 ~/.nanuk/：config / sessions / skills / materials / memories / schedules；旧版数据一次性无损迁移"],
  ["信息安全", "密钥 DPAPI 静态加密（secrets.rs）；serve 默认 127.0.0.1，--lan 显式开启局域网；文件工具两档权限 + 审批卡"],
  ["上下文经济", "消息截断 + 滞回摘要压缩双机制，长会话成本可控，预算按当前模型自动推导"],
  ["国际化与主题", "中英双语 i18n 全量覆盖，明暗双主题，设置中心十一页整栏视图"],
  ["迭代治理", "功能迭代以原子提交入库，文档区 14 页架构与使用手册随代码同步"],
];
q.forEach((it, i) => {
  const col = i % 2, row = Math.floor(i / 2);
  const x = 0.55 + col * 6.22, y = 2.05 + row * 1.55;
  s.addShape("roundRect", { x, y, w: 6.0, h: 1.4, rectRadius: 0.03, fill: { color: PAPER }, line: { color: LINE, width: 1 } });
  s.addText("◆ " + it[0], { x: x + 0.25, y: y + 0.12, w: 5.5, h: 0.35, fontFace: "微软雅黑", fontSize: 13, bold: true, color: NAVY });
  s.addText(it[1], { x: x + 0.25, y: y + 0.5, w: 5.55, h: 0.85, fontFace: "微软雅黑", fontSize: 10.5, color: INK, lineSpacingMultiple: 1.15 });
});

// ================= 05A Rust 硬件要求 =================
s = p.addSlide();
s.background = { color: "FFFFFF" };
pageChrome(s, 8, TOTAL, "附注 · Rust 硬件要求");
sectionTitle(s, "05A · HARDWARE REQUIREMENTS", "Rust 带来的硬件友好性：轻装上阵");
const hw = [
  ["内存占用", "≈ 30 MB", "常驻 serve 模式实测", "与 Electron 系动辄 300MB+ 形成量级差距"],
  ["安装包体积", "12.1 MB", "单二进制 · 零运行时依赖", "无 JVM / Node 运行时，下载即用"],
  ["冷启动耗时", "< 100 ms", "编译型原生二进制", "无虚拟机预热，秒开"],
  ["最低硬件门槛", "4 GB", "内存即可流畅运行全功能", "老旧笔记本与迷你主机均可部署"],
];
hw.forEach((hItem, i) => {
  const x = 0.55 + i * 3.13;
  s.addShape("roundRect", { x, y: 2.1, w: 2.93, h: 1.85, rectRadius: 0.04, fill: { color: PAPER }, line: { color: LINE, width: 1 } });
  s.addShape("rect", { x, y: 2.1, w: 2.93, h: 0.07, fill: { color: GOLD } });
  s.addText(hItem[0], { x: x + 0.22, y: 2.3, w: 2.5, h: 0.32, fontFace: "微软雅黑", fontSize: 12.5, bold: true, color: GREY });
  s.addText([
    { text: hItem[1], options: { fontFace: "Arial", fontSize: 30, bold: true, color: NAVY } },
    { text: "  " + hItem[2], options: { fontFace: "微软雅黑", fontSize: 10, color: GREY } },
  ], { x: x + 0.22, y: 2.62, w: 2.6, h: 0.55 });
  s.addText(hItem[3], { x: x + 0.22, y: 3.28, w: 2.55, h: 0.6, fontFace: "微软雅黑", fontSize: 10, color: INK, lineSpacingMultiple: 1.15 });
});
// 横向对比条形图：安装包体积
s.addText("安装包体积对比（MB · 越小越轻）", { x: 0.55, y: 4.25, w: 6, h: 0.35, fontFace: "微软雅黑", fontSize: 13, bold: true, color: NAVY });
const vol = [
  ["传统 Java 桌面应用（含 JRE）", 250, "B4553F"],
  ["Electron 桌面应用", 150, "D08A6A"],
  ["Nanuk（Rust 单二进制）", 12.1, GOLD],
];
vol.forEach((v, i) => {
  const y = 4.75 + i * 0.62;
  const bw = (v[1] / 250) * 8.2;
  s.addShape("rect", { x: 3.4, y, w: bw, h: 0.38, fill: { color: v[2] } });
  s.addText(v[0], { x: 0.55, y: y + 0.03, w: 2.8, h: 0.32, fontFace: "微软雅黑", fontSize: 10.5, color: INK, align: "right" });
  s.addText(String(v[1]) + " MB", { x: 3.45 + bw, y: y + 0.03, w: 1.2, h: 0.32, fontFace: "Arial", fontSize: 11, bold: true, color: NAVY });
});
// 右侧内存对比环形示意
s.addText("常驻内存对比（MB）", { x: 9.1, y: 4.25, w: 3.5, h: 0.35, fontFace: "微软雅黑", fontSize: 13, bold: true, color: NAVY });
const mem = [["Nanuk (Rust)", 30, GOLD], ["Electron 应用", 320, "B4553F"]];
mem.forEach((m, i) => {
  const y = 4.85 + i * 0.7;
  const bw = (m[1] / 320) * 2.4;
  s.addShape("rect", { x: 9.1, y, w: bw, h: 0.4, fill: { color: m[2] } });
  s.addText(m[0], { x: 9.1, y: y + 0.44, w: 2.4, h: 0.25, fontFace: "微软雅黑", fontSize: 9.5, color: GREY });
  s.addText(String(m[1]), { x: 9.15 + bw, y: y + 0.05, w: 0.9, h: 0.3, fontFace: "Arial", fontSize: 12, bold: true, color: NAVY });
});
s.addText("注：Electron / Java 数值为同类产品公开数据的典型量级，用于量级对比示意；Nanuk 数值取自本项目实测（Windows x64，release 构建）。",
  { x: 0.55, y: 6.6, w: 12.2, h: 0.35, fontFace: "微软雅黑", fontSize: 9, italic: true, color: GREY });

// ================= 05B 上下文经济性优化效果 =================
s = p.addSlide();
s.background = { color: PAPER };
pageChrome(s, 9, TOTAL, "附注 · 上下文经济性");
sectionTitle(s, "05B · CONTEXT ECONOMY", "上下文经济性：优化效果实测");
s.addText("隔离双实例 AB 对照（截断/压缩关阀 vs 开阀）× 3 类任务 × 3 遍 = 18 个真实 LLM 会话（智谱 glm-5.3-flash），API usage 实测口径 · 2026-12-13",
  { x: 0.55, y: 1.98, w: 12.2, h: 0.35, fontFace: "微软雅黑", fontSize: 11, color: GREY });
// 左：峰值 tokens 对比
s.addShape("roundRect", { x: 0.55, y: 2.45, w: 6.0, h: 3.5, rectRadius: 0.04, fill: { color: "FFFFFF" }, line: { color: LINE, width: 1 } });
s.addText("会话峰值 tokens（判别格 t2 · 强制全量读取）", { x: 0.8, y: 2.6, w: 5.5, h: 0.3, fontFace: "微软雅黑", fontSize: 12, bold: true, color: NAVY });
barPair(s, 1.3, 3.0, 2.0, 2.8, "截断前", 497.1, 46.8, 500, "46.8k");
s.addText([
  { text: "-91%", options: { fontFace: "Arial", fontSize: 30, bold: true, color: GOLD } },
  { text: "\n峰值 token 降幅", options: { fontFace: "微软雅黑", fontSize: 10.5, color: GREY } },
], { x: 4.0, y: 3.6, w: 2.2, h: 1.2, align: "center" });
legendPair(s, 4.0, 5.0);
// 右：时延与正确率
s.addShape("roundRect", { x: 6.8, y: 2.45, w: 6.0, h: 3.5, rectRadius: 0.04, fill: { color: "FFFFFF" }, line: { color: LINE, width: 1 } });
s.addText("均值耗时与任务效果（响应性 ≠ 牺牲质量）", { x: 7.05, y: 2.6, w: 5.5, h: 0.3, fontFace: "微软雅黑", fontSize: 12, bold: true, color: NAVY });
barPair(s, 7.6, 3.0, 2.0, 2.8, "均值耗时(s)", 22.7, 6.0, 25, "6.0s");
s.addText([
  { text: "3.8×", options: { fontFace: "Arial", fontSize: 30, bold: true, color: GOLD } },
  { text: "\n响应提速", options: { fontFace: "微软雅黑", fontSize: 10.5, color: GREY } },
], { x: 10.3, y: 3.6, w: 2.2, h: 1.2, align: "center" });
s.addText("任务产物正确率：优化前后 18/18 全对，无退化", { x: 7.05, y: 5.35, w: 5.5, h: 0.35, fontFace: "微软雅黑", fontSize: 11, bold: true, color: "2E7D5B" });
// 底部机制条
s.addShape("roundRect", { x: 0.55, y: 6.15, w: 12.23, h: 0.85, rectRadius: 0.04, fill: { color: NAVY }, line: { type: "none" } });
s.addText([
  { text: "双机制  ", options: { bold: true, color: GOLD_L } },
  { text: "消息截断（2000 行 / 50KB 双帽）+ 滞回摘要压缩（70% 触发线，切点法保留近 2 万原文）；预算按当前模型窗口自动推导，长会话成本与时延确定性可控。", options: { color: "E6EDF5" } },
], { x: 0.85, y: 6.32, w: 11.6, h: 0.55, fontFace: "微软雅黑", fontSize: 11.5, lineSpacingMultiple: 1.15 });

// ================= 06 路线图 =================
s = p.addSlide();
s.background = { color: PAPER };
pageChrome(s, 10, TOTAL, "06 路线图");
sectionTitle(s, "06 · ROADMAP", "发展轨迹与路线展望");
const tl = [
  ["Pharos", "Java 版原型", "功能基线：ReAct 循环、多厂商接入、TUI 排版"],
  ["Nanook", "品牌更名 · Rust 重写", "1:1 重写 Java 0.2.0，体积与启动性能大幅优化（对照优势见白皮书）"],
  ["Nanuk", "全线 v0.3.0", "宠物全链、并行任务气泡、密钥加密、用量采集、压缩截断、在线更新、三平台 CI"],
];
tl.forEach((t, i) => {
  const y = 2.3 + i * 1.3;
  s.addShape("ellipse", { x: 1.15, y: y + 0.08, w: 0.28, h: 0.28, fill: { color: GOLD }, line: { color: "FFFFFF", width: 2 } });
  if (i < tl.length - 1) s.addShape("line", { x: 1.29, y: y + 0.4, w: 0, h: 1.0, line: { color: LINE, width: 2 } });
  s.addText(t[0], { x: 1.75, y, w: 1.9, h: 0.4, fontFace: "Arial", fontSize: 17, bold: true, color: NAVY });
  s.addText(t[1], { x: 3.7, y: y + 0.03, w: 3.2, h: 0.35, fontFace: "微软雅黑", fontSize: 12.5, bold: true, color: GOLD });
  s.addText(t[2], { x: 7.0, y: y + 0.03, w: 5.7, h: 0.6, fontFace: "微软雅黑", fontSize: 11, color: INK, lineSpacingMultiple: 1.15 });
});
s.addShape("roundRect", { x: 0.55, y: 6.05, w: 12.23, h: 0.75, rectRadius: 0.03, fill: { color: NAVY }, line: { type: "none" } });
s.addText("展望：深化技能生态与 MCP 工具市场 · 强化上下文治理与长任务稳定性 · 扩大多平台分发覆盖",
  { x: 0.85, y: 6.2, w: 11.6, h: 0.45, fontFace: "微软雅黑", fontSize: 12.5, color: "FFFFFF", align: "center" });

// ================= 风险披露 =================
s = p.addSlide();
s.background = { color: "FFFFFF" };
pageChrome(s, 11, TOTAL, "附注 · 风险披露");
sectionTitle(s, "APPENDIX · RISK DISCLOSURE", "风险披露与免责声明");
const risks = [
  ["模型供应商依赖", "能力与定价受上游厂商政策影响，通过多厂商预设与自定义端点分散单一依赖风险。"],
  ["本地环境差异", "bash 工具与系统通知在不同操作系统表现存在差异，已通过测试套件冒烟覆盖主要平台。"],
  ["上下文成本", "长会话 token 成本随对话增长，已内置截断与压缩机制，但极端场景仍需人工关注占用条。"],
  ["安全边界", "默认仅监听本机回环地址；开启局域网模式请确保网络环境可信；文件操作有权限审批闸门兜底。"],
];
risks.forEach((r, i) => {
  const col = i % 2, row = Math.floor(i / 2);
  const x = 0.55 + col * 6.22, y = 2.1 + row * 1.5;
  s.addShape("roundRect", { x, y, w: 6.0, h: 1.35, rectRadius: 0.03, fill: { color: PAPER }, line: { color: GOLD, width: 1 } });
  s.addText(r[0], { x: x + 0.25, y: y + 0.12, w: 5.5, h: 0.35, fontFace: "微软雅黑", fontSize: 13, bold: true, color: NAVY });
  s.addText(r[1], { x: x + 0.25, y: y + 0.5, w: 5.55, h: 0.8, fontFace: "微软雅黑", fontSize: 10.5, color: INK, lineSpacingMultiple: 1.15 });
});
s.addText("免责声明：本材料基于项目源代码与仓库文档编制，仅供技术交流参考，不构成任何投资建议或商业承诺。项目按 Apache License 2.0 开源，按“现状”提供。",
  { x: 0.55, y: 5.4, w: 12.23, h: 0.8, fontFace: "微软雅黑", fontSize: 10.5, italic: true, color: GREY, lineSpacingMultiple: 1.25 });

// ================= 封底 =================
s = p.addSlide();
s.background = { color: NAVY };
s.addShape("rect", { x: 0, y: H - 0.09, w: W, h: 0.09, fill: { color: GOLD } });
s.addShape("ellipse", { x: -2.5, y: 3.5, w: 7, h: 7, fill: { type: "none" }, line: { color: NAVY2, width: 1.5 } });
s.addText("NANUK", { x: 0, y: 2.6, w: W, h: 1, align: "center", fontFace: "Arial", fontSize: 48, bold: true, color: "FFFFFF", charSpacing: 8 });
s.addShape("line", { x: 5.5, y: 3.8, w: 2.33, h: 0, line: { color: GOLD, width: 2 } });
s.addText("本地优先 · 单二进制 · 四种形态 · 无云端依赖", { x: 0, y: 4.0, w: W, h: 0.45, align: "center", fontFace: "微软雅黑", fontSize: 14, color: GOLD_L });
s.addText("感谢阅读 · 欢迎参与开源共建", { x: 0, y: 4.7, w: W, h: 0.4, align: "center", fontFace: "微软雅黑", fontSize: 12, color: "9FB0C4" });
s.addText("Gitee: lunarlanding/nanuk  ·  Apache License 2.0", { x: 0, y: H - 0.7, w: W, h: 0.35, align: "center", fontFace: "Arial", fontSize: 10, color: "8CA0B8" });

p.writeFile({ fileName: "Nanuk-项目年报.pptx" }).then(f => console.log("OK", f));
