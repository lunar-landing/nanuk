const pptxgen = require("pptxgenjs");

const p = new pptxgen();
p.defineLayout({ name: "W", width: 13.33, height: 7.5 });
p.layout = "W";

const C = { primary: "1B3A5C", accent: "3E7CB1", bg: "F4F7FA", text: "2B2B2B", light: "6B7B8C" };

function slide(title, sub) {
  const s = p.addSlide();
  s.background = { color: "FFFFFF" };
  s.addShape("rect", { x: 0, y: 0, w: 13.33, h: 0.06, fill: { color: C.accent } });
  s.addText(title, { x: 0.6, y: 0.35, w: 12, h: 0.8, fontSize: 30, bold: true, color: C.primary });
  if (sub) s.addText(sub, { x: 0.65, y: 1.1, w: 12, h: 0.5, fontSize: 14, color: C.light });
  return s;
}

// 1 封面
let s = p.addSlide();
s.background = { color: C.primary };
s.addText("Nanuk", { x: 1, y: 2.1, w: 11.3, h: 1.3, fontSize: 60, bold: true, color: "FFFFFF", align: "center" });
s.addText("本地优先的 AI 编码助手 —— Rust 单二进制", { x: 1, y: 3.5, w: 11.3, h: 0.7, fontSize: 22, color: "D6E4F0", align: "center" });
s.addText("ReAct 智能体 × MCP 工具链 · 一套后端，四种形态：桌面 / Web / TUI / CLI", { x: 1, y: 4.4, w: 11.3, h: 0.6, fontSize: 16, color: "9FC1DC", align: "center" });
s.addText("v0.3.0 · Apache 2.0", { x: 1, y: 6.4, w: 11.3, h: 0.4, fontSize: 12, color: "9FC1DC", align: "center" });

// 2 项目定位
s = slide("项目定位：本地优先的 AI 编码助手");
s.addText([
  { text: "单个 Rust 二进制，数据全部落在本地 ~/.nanuk/，无云端依赖。", options: { bullet: true, fontSize: 18, paraSpaceAfter: 10 } },
  { text: "默认以 serve 模式常驻，提供 REST / SSE 服务与 Web 界面（端口 9090）。", options: { bullet: true, fontSize: 18, paraSpaceAfter: 10 } },
  { text: "同一后端承载 TUI / CLI 终端形态，桌面形态由 Tauri 2 壳承载。", options: { bullet: true, fontSize: 18, paraSpaceAfter: 10 } },
  { text: "内置 ReAct 智能体循环与 MCP 工具协议，迭代上限可配（默认 100）。", options: { bullet: true, fontSize: 18, paraSpaceAfter: 10 } },
  { text: "Java 版 0.2.0 的 1:1 Rust 重写，体量与能力对齐。", options: { bullet: true, fontSize: 18, paraSpaceAfter: 10 } },
], { x: 0.8, y: 1.8, w: 11.7, h: 4.8, color: C.text });

// 3 技术栈
s = slide("技术栈");
const box = (x, y, w, t1, t2) => {
  s.addShape("roundRect", { x, y, w, h: 1.5, fill: { color: C.bg }, line: { color: C.accent, width: 1 } });
  s.addText([{ text: t1 + "\n", options: { bold: true, fontSize: 15, color: C.primary } }, { text: t2, options: { fontSize: 12.5, color: C.text } }],
    { x: x + 0.15, y: y + 0.1, w: w - 0.3, h: 1.3 });
};
box(0.7, 2.0, 3.8, "后端：Rust", "tokio + axum + reqwest，edition 2021，单 crate 分层");
box(4.75, 2.0, 3.8, "前端：Vue 3", "Vite + TypeScript + Pinia + vue-i18n，全 npm 本地化资源");
box(8.8, 2.0, 3.8, "桌面：Tauri 2", "进程内嵌 serve 服务，WebView 加载 ui/dist");
box(0.7, 3.8, 3.8, "终端：reedline / crossterm", "TUI 与 CLI 两种终端形态");
box(4.75, 3.8, 3.8, "协议：MCP", "Model Context Protocol 工具接入");
box(8.8, 3.8, 3.8, "数据：JSON 落盘", "会话 / 记忆 / 定时任务 / 技能全部本地文件");
s.addText("代码体量：Rust 后端约 1.4 万行，核心文件 api.rs 1742 行、agent.rs 1681 行", { x: 0.8, y: 5.7, w: 11.7, h: 0.5, fontSize: 14, color: C.light, italic: true });

// 4 架构总览
s = slide("架构总览：一套后端，四种形态", "src/ 单 crate 分层：框架层 + 产品层 + 终端形态");
const arch = (x, y, w, h, t1, t2, c) => {
  s.addShape("roundRect", { x, y, w, h, fill: { color: c } });
  s.addText([{ text: t1 + "\n", options: { bold: true, fontSize: 15 } }, { text: t2, options: { fontSize: 12 } }],
    { x: x + 0.12, y: y + 0.08, w: w - 0.24, h: h - 0.16, color: "FFFFFF", align: "center" });
};
arch(0.7, 2.0, 12.0, 0.9, "入口层  main.rs / lib.rs", "serve（默认）· --tui · --cli · 桌面 Tauri 壳", C.primary);
arch(0.7, 3.1, 12.0, 0.9, "服务层  server/api.rs + service/*", "REST / SSE · 会话 · 资料 · 记忆 · 定时任务 · 技能市场 · 附件 · 权限", C.accent);
arch(0.7, 4.2, 12.0, 0.9, "智能体  agent.rs + compact.rs + context.rs", "ReAct 循环 · 上下文自动压缩 · 流式可观测", C.accent);
arch(0.7, 5.3, 5.9, 0.9, "工具层  tools/*", "read / write / edit / glob / grep / bash / web / ask", "2E6B5E");
arch(6.9, 5.3, 5.8, 0.9, "模型层  model.rs + mcp.rs", "十一家预设厂商 + MCP 工具链", "2E6B5E");

// 5 框架层核心
s = slide("框架层核心模块");
const item = (y, name, desc) => {
  s.addText(name, { x: 0.8, y, w: 2.6, h: 0.45, fontSize: 16, bold: true, color: C.accent });
  s.addText(desc, { x: 3.5, y, w: 9.2, h: 0.45, fontSize: 14.5, color: C.text });
};
item(1.9, "agent.rs（1681 行）", "ReAct 智能体主循环：思考 → 调用工具 → 观察结果，直到给出答案");
item(2.5, "model.rs", "模型接入层，十一家预设 + 自定义 OpenAI 兼容端点");
item(3.1, "compact.rs / context.rs / truncate.rs", "上下文预算推导、自动压缩（70% 触发）、历史裁剪");
item(3.7, "tools/", "内置工具：文件读写编辑（file.rs 684 行）、网络抓取与搜索（net.rs）、用户反问（ask.rs）");
item(4.3, "mcp.rs", "MCP 协议客户端，接入外部工具服务器");
item(4.9, "memory.rs / parser.rs / secrets.rs", "长期记忆、SSE 事件流解析、Windows DPAPI 密钥加密存储");
item(5.5, "config.rs / serve_client.rs", "全局配置与终端形态到常驻服务的桥接");

// 6 产品层
s = slide("产品层 service/ 与 API 层 server/");
item2 = (y, name, desc) => {
  s.addText(name, { x: 0.8, y, w: 3.2, h: 0.45, fontSize: 16, bold: true, color: C.accent });
  s.addText(desc, { x: 4.1, y, w: 8.6, h: 0.45, fontSize: 14.5, color: C.text });
};
item2(1.9, "api.rs（1742 行）", "全部 REST / SSE 接口：会话、聊天流、工作区、设置、技能…");
item2(2.5, "chat.rs（955 行）", "聊天编排：会话流、并行任务、编辑重发 / 继续 / 导出 Markdown");
item2(3.1, "material.rs（863 行）", "资料中心：目录树、全文检索、文章读写");
item2(3.7, "skills.rs + skill_market.rs", "技能系统 + 技能市场（联网搜索一键安装）");
item2(4.3, "schedule.rs", "定时任务调度，支持 6 段 cron 表达式");
item2(4.9, "product_tools.rs / permission.rs / fsdiff.rs", "产品级工具集、权限管控、变更文件审查（fsdiff）");
item2(5.5, "attachment.rs / longterm.rs / data_store.rs", "附件解析（图片/PDF/Word/文本）、长期记忆服务、数据落盘");

// 7 前端
s = slide("前端 ui/：Vue 3 单页应用", "构建前自动 vue-tsc 类型检查，明暗双主题 + 中英双语");
itemF = (y, name, desc) => {
  s.addText(name, { x: 0.8, y, w: 3.2, h: 0.45, fontSize: 16, bold: true, color: C.accent });
  s.addText(desc, { x: 4.1, y, w: 8.6, h: 0.45, fontSize: 14.5, color: C.text });
};
itemF(2.0, "api/", "HTTP + SSE 封装：chat / stream / config / materials / memory / schedules…");
itemF(2.6, "ChatArea / MessageItem", "聊天主区：流式回复、工具调用芯片（ChipDetail*）、文件多标签预览");
itemF(3.2, "ConversationList / CommandPalette", "多会话管理、全局搜索（Ctrl+K）、用量热力条");
itemF(3.8, "FileTree / ChangesPanel / BrowserPane", "工作区三页签：文件树、审查变更、内置浏览器");
itemF(4.4, "ContextMeter / InputArea", "输入框常驻上下文占用条（70% 压缩线 + 构成占比）");
itemF(5.0, "materials/ memory/ schedules/", "资料中心、长期记忆、定时任务等完整功能页面");
itemF(5.6, "OnboardingWizard / Settings", "init 初始化向导 + 十一页设置中心（模型/MCP/技能/宠物…）");

// 8 运行形态
s = slide("运行形态：一套后端，四种入口");
const form = (x, t1, t2) => {
  s.addShape("roundRect", { x, y: 2.2, w: 2.9, h: 2.6, fill: { color: C.bg }, line: { color: C.accent, width: 1.5 } });
  s.addText([{ text: t1 + "\n\n", options: { bold: true, fontSize: 20, color: C.primary } }, { text: t2, options: { fontSize: 13, color: C.text } }],
    { x: x + 0.15, y: 2.4, w: 2.6, h: 2.2, align: "center" });
};
form(0.75, "serve", "默认模式，REST/SSE + Web 页面 + 定时任务常驻服务");
form(3.8, "TUI", "nanuk --tui，终端交互界面");
form(6.85, "CLI", "nanuk --cli，交互式 REPL");
form(9.9, "桌面", "Tauri 2 壳 nanuk-desktop，msi/nsis 安装包");
s.addText("终端形态经 ServeManager 自动拉起常驻服务后统一走 HTTP / SSE，与 Web 共享全部能力", { x: 0.8, y: 5.3, w: 11.7, h: 0.5, fontSize: 15, color: C.light, italic: true });

// 9 特色功能
s = slide("特色功能");
itemG = (y, name, desc) => {
  s.addText(name, { x: 0.8, y, w: 3.0, h: 0.45, fontSize: 16, bold: true, color: C.accent });
  s.addText(desc, { x: 3.9, y, w: 8.8, h: 0.45, fontSize: 14.5, color: C.text });
};
itemG(1.9, "多模型接入", "智谱 / DashScope / OpenAI / DeepSeek / Claude / Kimi / 豆包 / SiliconFlow / Gemini / OpenRouter / Ollama");
itemG(2.55, "上下文自动压缩", "预算按模型推导，SSE 全程可观测，输入框占用条 + 70% 触发线");
itemG(3.2, "桌面宠物", "悬浮任务伙伴（牛哞 / 白熊），气泡实时滚动并行任务，拖拽记忆位置");
itemG(3.85, "技能 + 长期记忆", "技能市场联网一键安装；跨会话长期记忆自动查重沉淀");
itemG(4.5, "定时任务", "6 段 cron 调度，完成后弹系统通知");
itemG(5.15, "在线更新", "Gitee Release + 签名安装包，设置→关于一键升级");

// 10 数据与配置
s = slide("数据与配置：本地优先", "全局数据根 ~/.nanuk/，无云端依赖");
itemD = (y, name, desc) => {
  s.addText(name, { x: 1.2, y, w: 2.8, h: 0.42, fontSize: 15, bold: true, color: C.accent, fontFace: "Consolas" });
  s.addText(desc, { x: 4.1, y, w: 8.6, h: 0.42, fontSize: 14, color: C.text });
};
itemD(2.0, "config.json", "全局配置（厂商 / Key / 参数 / 宠物偏好），init 向导写入");
itemD(2.55, "AGENT.md", "基准提示词，新会话生效");
itemD(3.1, "skills/", "已安装技能");
itemD(3.65, "sessions/  workspaces/", "会话数据（含附件）与工作区记录");
itemD(4.2, "materials/  memories.json", "资料中心与长期记忆");
itemD(4.75, "schedules.json  pet-pos.json", "定时任务与桌面宠物位置记忆");
s.addText("旧版 ~/.qualia/code 数据在首次运行时一次性合并迁移", { x: 1.2, y: 5.6, w: 11, h: 0.5, fontSize: 14, color: C.light, italic: true });

// 11 总结
s = slide("总结");
s.addText([
  { text: "轻量可靠：Rust 单二进制，约 1.4 万行后端 + Vue 3 前端，部署零依赖。", options: { bullet: true, fontSize: 18, paraSpaceAfter: 12 } },
  { text: "架构清晰：框架层 / 产品层 / 终端形态分层，一套后端服务四种入口。", options: { bullet: true, fontSize: 18, paraSpaceAfter: 12 } },
  { text: "能力完整：ReAct 循环 + MCP 工具链 + 自动压缩 + 技能 / 记忆 / 定时任务。", options: { bullet: true, fontSize: 18, paraSpaceAfter: 12 } },
  { text: "体验用心：桌面宠物、双主题双语、系统通知、在线更新。", options: { bullet: true, fontSize: 18, paraSpaceAfter: 12 } },
  { text: "本地优先：数据全落 ~/.nanuk/，离线可用，隐私可控。", options: { bullet: true, fontSize: 18, paraSpaceAfter: 12 } },
], { x: 0.8, y: 1.9, w: 11.7, h: 4.5, color: C.text });

p.writeFile({ fileName: "Nanuk-项目介绍.pptx" }).then(f => console.log("written:", f));
