const pptxgen = require("pptxgenjs");

const p = new pptxgen();
p.defineLayout({ name: "W16x9", width: 13.33, height: 7.5 });
p.layout = "W16x9";

const DARK = "1B2A41";
const ACCENT = "3D7EFF";
const LIGHT = "F5F7FA";

function base(slide, title, subtitle) {
  slide.background = { color: LIGHT };
  slide.addText(title, { x: 0.6, y: 0.4, w: 12, h: 0.8, fontSize: 30, bold: true, color: DARK });
  slide.addShape("rect", { x: 0.62, y: 1.15, w: 1.6, h: 0.06, fill: { color: ACCENT } });
  if (subtitle) slide.addText(subtitle, { x: 0.6, y: 1.25, w: 12, h: 0.5, fontSize: 14, color: "5A6473" });
  slide.addText("Nanuk · 本地优先的 AI 编码助手", { x: 0.6, y: 7.05, w: 6, h: 0.3, fontSize: 10, color: "9AA3AF" });
}

// 封面
let s = p.addSlide();
s.background = { color: DARK };
s.addText("Nanuk", { x: 0.8, y: 2.2, w: 12, h: 1.2, fontSize: 60, bold: true, color: "FFFFFF" });
s.addText("本地优先的 AI 编码助手", { x: 0.85, y: 3.5, w: 11, h: 0.7, fontSize: 26, color: ACCENT });
s.addText("ReAct 智能体 × MCP 工具链 · 一套后端，四种形态：桌面 · Web · TUI · CLI", {
  x: 0.85, y: 4.3, w: 11, h: 0.5, fontSize: 16, color: "C7D0DD",
});
s.addText("产品介绍 · v0.3.0 · Apache 2.0 开源", { x: 0.85, y: 6.5, w: 8, h: 0.4, fontSize: 12, color: "8A94A3" });

// 产品定位
s = p.addSlide();
base(s, "产品定位", "一个 Rust 单二进制，装进所有开发场景");
s.addText([
  { text: "Nanuk 是一个本地优先的 AI 编码助手：单个 Rust 二进制默认以 serve 模式常驻，提供 REST/SSE 服务与 Web 界面；同一后端承载 TUI / CLI 终端形态，桌面形态由 Tauri 2 壳（nanuk-desktop）承载。", options: { fontSize: 16, color: DARK, breakLine: true } },
  { text: "", options: { breakLine: true } },
  { text: "数据全部落在本地 ~/.nanuk/，无云端依赖；前端资源全部 npm 本地化，桌面版离线可用。", options: { fontSize: 16, color: DARK } },
], { x: 0.6, y: 1.7, w: 12.1, h: 2.2 });
const cards = [
  ["🖥 桌面", "Tauri 2 壳，窗口 + WebView 内嵌服务，离线可用"],
  ["🌐 Web", "浏览器打开 http://localhost:9090 即用"],
  ["⌨ TUI", "终端交互界面，nanuk --tui"],
  ["> CLI", "交互式 REPL，nanuk --cli"],
];
cards.forEach(([t, d], i) => {
  const x = 0.6 + i * 3.05;
  s.addShape("roundRect", { x, y: 4.2, w: 2.85, h: 2.2, fill: { color: "FFFFFF" }, line: { color: "DDE3EA" }, rectRadius: 0.08 });
  s.addText(t, { x: x + 0.2, y: 4.45, w: 2.45, h: 0.5, fontSize: 20, bold: true, color: ACCENT });
  s.addText(d, { x: x + 0.2, y: 5.05, w: 2.45, h: 1.2, fontSize: 12, color: "5A6473" });
});

// 核心能力
s = p.addSlide();
base(s, "核心能力", "ReAct 智能体循环 + 丰富工具链");
const feats = [
  ["ReAct 智能体循环", "内置 read / write / edit / glob / grep / bash / web_fetch 工具，支持 MCP 工具接入，迭代上限可配（默认 100，范围 1~1000）"],
  ["多模型接入", "内置智谱、DashScope、OpenAI、DeepSeek、Claude、Kimi、豆包、SiliconFlow、Gemini、OpenRouter、Ollama 本地 十一家预设，另支持自定义 OpenAI 兼容端点"],
  ["上下文自动压缩", "预算按当前模型自动推导，流式输出（SSE）全程可观测；输入框常驻占用条，含 70% 压缩触发线与构成占比明细"],
  ["完整产品面", "多会话管理、工作区绑定切换、附件（图片/PDF/Word）、资料中心、长期记忆、定时任务（6 段 cron）、技能市场（联网一键安装）、AGENT.md 基准提示词"],
  ["桌面通知与在线更新", "会话回复 / 定时任务完成弹系统通知；内置更新检查（Gitee Release + 签名安装包），设置→关于一键升级"],
  ["本地优先", "零云端依赖，配置、会话、技能、记忆全部本地存储，旧版数据自动合并迁移"],
];
feats.forEach(([t, d], i) => {
  const col = i % 2, row = Math.floor(i / 2);
  const x = 0.6 + col * 6.15, y = 1.7 + row * 1.72;
  s.addShape("roundRect", { x, y, w: 5.9, h: 1.55, fill: { color: "FFFFFF" }, line: { color: "DDE3EA" }, rectRadius: 0.06 });
  s.addText(t, { x: x + 0.25, y: y + 0.12, w: 5.4, h: 0.4, fontSize: 15, bold: true, color: ACCENT });
  s.addText(d, { x: x + 0.25, y: y + 0.55, w: 5.4, h: 0.95, fontSize: 11, color: "5A6473" });
});

// 桌面宠物
s = p.addSlide();
base(s, "特色功能：桌面宠物", "悬浮桌面的任务伙伴");
s.addText([
  { text: "桌面形态启动后自动出现，可按住拖到桌面任意位置（位置自动记忆）。", options: { fontSize: 16, color: DARK, breakLine: true } },
  { text: "", options: { breakLine: true } },
  { text: "· 默认形象「牛哞」，可切换经典白熊", options: { fontSize: 14, color: "444B55", breakLine: true } },
  { text: "· 按任务状态自动切换待机 / 思考 / 干活动画，完成蹦跳庆祝", options: { fontSize: 14, color: "444B55", breakLine: true } },
  { text: "· 头顶多气泡实时滚动每个并行任务的输入与回答", options: { fontSize: 14, color: "444B55", breakLine: true } },
  { text: "· 每张任务卡对应一个并行会话，支持单卡停止、右键菜单", options: { fontSize: 14, color: "444B55" } },
], { x: 0.6, y: 1.8, w: 6.2, h: 4.5, paraSpaceAfter: 6 });
s.addShape("roundRect", { x: 7.2, y: 1.8, w: 5.5, h: 4.5, fill: { color: "FFFFFF" }, line: { color: "DDE3EA" }, rectRadius: 0.08 });
s.addText("🐮", { x: 7.2, y: 2.3, w: 5.5, h: 1.6, fontSize: 80, align: "center" });
s.addText("任务在跑，牛哞在干；气泡滚完蹦一蹦 🎉", { x: 7.4, y: 4.6, w: 5.1, h: 0.6, fontSize: 14, color: "5A6473", align: "center" });

// 界面亮点
s = p.addSlide();
base(s, "界面一览", "明暗双主题 · 中英双语 · Vue 3");
const ui = [
  ["欢迎页与会话管理", "按时间分组的会话列表、全局搜索（Ctrl+K）、近 30 日用量热力条"],
  ["工作区面板", "文件树 / 审查 / 内置浏览器三页签，随会话绑定工作区"],
  ["文件预览", "点击工作区文件在聊天区以多标签页打开，行号高亮阅读"],
  ["设置中心", "模型 / MCP / 系统 / 工具 / 技能 / 记忆 / 通知 / 归档 / 个性 / 宠物 / 关于 十一页视图，令牌脱敏展示"],
];
ui.forEach(([t, d], i) => {
  const y = 1.8 + i * 1.2;
  s.addShape("roundRect", { x: 0.6, y, w: 12.1, h: 1.05, fill: { color: "FFFFFF" }, line: { color: "DDE3EA" }, rectRadius: 0.06 });
  s.addText(t, { x: 0.85, y: y + 0.1, w: 3.2, h: 0.85, fontSize: 15, bold: true, color: DARK, valign: "middle" });
  s.addText(d, { x: 4.2, y: y + 0.1, w: 8.3, h: 0.85, fontSize: 12, color: "5A6473", valign: "middle" });
});

// 架构与数据
s = p.addSlide();
base(s, "架构与数据", "单 crate 分层，干净的数据边界");
s.addText([
  { text: "代码结构", options: { fontSize: 17, bold: true, color: DARK, breakLine: true } },
  { text: "src/  框架层（agent / model / context / memory / mcp / parser / tools）+ 产品层（service / server）+ 终端形态（tui / cli）", options: { fontSize: 13, color: "444B55", breakLine: true } },
  { text: "ui/  Vue 3 + Vite + TypeScript + Pinia + vue-i18n，FontAwesome / highlight.js 全本地化，无 CDN 依赖", options: { fontSize: 13, color: "444B55", breakLine: true } },
  { text: "desktop/  Tauri 2 桌面壳，进程内嵌 serve 服务，可产出 msi / nsis 安装包", options: { fontSize: 13, color: "444B55", breakLine: true } },
  { text: "tests/  golden 解析回归、bash / 网络冒烟、MCP 与技能探针", options: { fontSize: 13, color: "444B55", breakLine: true } },
], { x: 0.6, y: 1.7, w: 12.1, h: 2.6, paraSpaceAfter: 8 });
s.addShape("roundRect", { x: 0.6, y: 4.5, w: 12.1, h: 2.1, fill: { color: "EAF1FF" }, line: { color: ACCENT }, rectRadius: 0.08 });
s.addText([
  { text: "数据与配置（~/.nanuk/）", options: { fontSize: 15, bold: true, color: DARK, breakLine: true } },
  { text: "config.json 全局配置 · AGENT.md 基准提示词 · skills/ 技能 · sessions/ 会话 · workspaces/ 工作区 · materials/ 资料中心 · memories.json 长期记忆 · schedules.json 定时任务", options: { fontSize: 12, color: "3A4453", breakLine: true } },
  { text: "旧版 ~/.qualia/code 数据首次运行时一次性自动合并迁移，升级无感", options: { fontSize: 12, color: "3A4453" } },
], { x: 0.9, y: 4.7, w: 11.5, h: 1.7, paraSpaceAfter: 6 });

// 快速开始
s = p.addSlide();
base(s, "快速开始", "三行命令上手");
s.addText("git clone https://gitee.com/lunarlanding/nanuk.git\ncd nanuk\ncargo build --release\n./target/release/nanuk init   # 初始化：选厂商 + 填 Key + 定模型\n./target/release/nanuk        # 浏览器打开 http://localhost:9090", {
  x: 0.6, y: 1.8, w: 12.1, h: 2.3, fontSize: 13, color: "E6EDF5", fill: { color: DARK }, fontFace: "Consolas",
});
const kv = [
  ["开源协议", "Apache License 2.0"],
  ["技术栈", "Rust · Vue 3 · Tauri 2 · MCP"],
  ["形态", "serve（默认）/ TUI / CLI / 桌面"],
  ["文档", "docs/usage-guide.html · docs/architecture.html"],
];
kv.forEach(([t, d], i) => {
  const col = i % 2, row = Math.floor(i / 2);
  const x = 0.6 + col * 6.15, y = 4.5 + row * 1.1;
  s.addText([
    { text: t + "：", options: { bold: true, color: ACCENT } },
    { text: d, options: { color: "444B55" } },
  ], { x, y, w: 5.9, h: 0.9, fontSize: 14 });
});

// 结尾
s = p.addSlide();
s.background = { color: DARK };
s.addText("Nanuk", { x: 0.8, y: 2.6, w: 12, h: 1, fontSize: 54, bold: true, color: "FFFFFF" });
s.addText("白熊在本地醒着，AI 为你写代码 🐻‍❄️", { x: 0.85, y: 3.7, w: 11, h: 0.6, fontSize: 20, color: ACCENT });
s.addText("gitee.com/lunarlanding/nanuk", { x: 0.85, y: 6.5, w: 8, h: 0.4, fontSize: 13, color: "8A94A3" });

p.writeFile({ fileName: "nanuk-产品介绍.pptx" }).then(f => console.log("OK:", f));
