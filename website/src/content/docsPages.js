// 由 scripts/convert-docs.mjs 从旧站生成；侧栏分组与各页 meta 的事实来源
export const DOC_GROUPS = [
  { label: '文档 · DOCS', items: [{ slug: 'index', label: '文档中心' }] },
  { label: '入门 · START', items: [{ slug: 'quickstart', label: '快速开始' }, { slug: 'forms', label: '四种形态' }, { slug: 'sessions', label: '会话管理' }] },
  { label: '接入 · CONNECT', items: [{ slug: 'models', label: '模型接入' }, { slug: 'mcp-skills', label: '扩展能力' }, { slug: 'plugin-dev', label: '插件开发' }, { slug: 'plugin-market', label: '插件市场' }] },
  { label: '进阶 · ADVANCED', items: [{ slug: 'memory-cron', label: '记忆定时' }, { slug: 'usage-security', label: '用量安全' }, { slug: 'compact', label: '会话压缩' }, { slug: 'agent-md', label: '全局提示' }] },
  { label: '参考 · REFERENCE', items: [{ slug: 'cli-reference', label: '命令参考' }, { slug: 'config', label: '配置文件' }, { slug: 'faq', label: '常见问题' }] },
  { label: '更新 · CHANGELOG', items: [{ slug: 'changelog', label: '更新日志' }] },
]

export const DOC_PAGES = {
  "quickstart": {
    "title": "快速开始 · Nanuk 文档",
    "description": "Nanuk 快速开始：下载安装、nanuk init 三步配置、跑通第一个任务。"
  },
  "forms": {
    "title": "四种形态 · Nanuk 文档",
    "description": "Nanuk 四种形态：桌面壳、serve 常驻、TUI 终端、CLI 管道——同一内核同一份会话。"
  },
  "sessions": {
    "title": "会话管理 · Nanuk 文档",
    "description": "Nanuk 会话管理：新建与切换、重命名、导出、归档、token 统计，WAL 原生存史数据零删除。"
  },
  "models": {
    "title": "模型接入 · Nanuk 文档",
    "description": "Nanuk 模型接入：11 家厂商预设、OpenAI 兼容端点、init 向导三步配置。"
  },
  "mcp-skills": {
    "title": "MCP 与技能市场 · Nanuk 文档",
    "description": "Nanuk 扩展能力：MCP 服务挂载与技能市场一键安装。"
  },
  "plugin-dev": {
    "title": "插件开发 · Nanuk 文档",
    "description": "Nanuk 外部插件开发规范：plugin.json 清单字段、工具型（MCP）与界面型（ui）插件、zip 与 git 仓库安装、启停卸载语义与图钉固定。"
  },
  "memory-cron": {
    "title": "记忆与定时任务 · Nanuk 文档",
    "description": "Nanuk 长期记忆与 cron 定时任务：跨会话沉淀，常驻执行，桌面通知回执。"
  },
  "usage-security": {
    "title": "用量账本与数据安全 · Nanuk 文档",
    "description": "Nanuk 用量账本、上下文自动压缩与数据安全：token 按月归档、DPAPI 加密、无遥测。"
  },
  "compact": {
    "title": "会话压缩 · Nanuk 文档",
    "description": "Nanuk 会话压缩：上下文窗口撞顶前自动摘要较早内容，实测 47,826 → 516 tokens（-98.9%）。"
  },
  "agent-md": {
    "title": "全局提示 · Nanuk 文档",
    "description": "Nanuk 全局基准提示词 AGENT.md：定义模型人格与回答风格，在线编辑保存即热生效。"
  },
  "cli-reference": {
    "title": "命令参考 · Nanuk 文档",
    "description": "nanuk 命令参考：全局参数、serve/init/desktop 子命令、四种形态启动矩阵与自动拉起机制。"
  },
  "config": {
    "title": "配置文件 · Nanuk 文档",
    "description": "Nanuk 配置文件参考：~/.nanuk/config.json 核心配置逐键说明——模型、MCP、压缩、工具帽、宠物。"
  },
  "faq": {
    "title": "常见问题 · Nanuk 文档",
    "description": "Nanuk 常见问题：平台支持、更新方式、数据与密钥安全、端口与局域网、迁移备份。"
  },
  "changelog": {
    "title": "更新日志 · Nanuk 文档",
    "description": "nanuk 更新时间线：每一次发布、每一批能力，全部实测可溯。"
  },
  "plugin-market": {
    "title": "插件市场 · Nanuk 文档",
    "description": "Nanuk 插件市场：社区插件上架与下载。PR 审核 merge 即上架，CI 自动打包发版，zip 一键安装进插件中心。"
  }
}
