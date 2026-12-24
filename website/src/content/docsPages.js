export const DOC_GROUPS = [
  { label: '文档导航', items: [{ slug: 'index', label: '文档中心' }] },
  { label: '开始使用', items: [
    { slug: 'quickstart', label: '快速开始', description: '安装 Nanuk，连接模型，完成第一次项目问答。' },
    { slug: 'models', label: '模型接入', description: '选择服务商并填写 API Key，或配置本地模型和自定义接口。' },
    { slug: 'forms', label: '启动方式', description: '比较桌面端、浏览器和两种终端模式，找到适合你的启动命令。' },
  ] },
  { label: '日常使用', items: [
    { slug: 'sessions', label: '会话管理', description: '按项目查找会话，导出记录，或将暂时不用的会话归档。' },
    { slug: 'agent-md', label: '项目规则', description: '用 AGENT.md 统一回答语言、代码风格和项目约定。' },
    { slug: 'memory-cron', label: '记忆调度', description: '管理项目记忆，创建定时任务，按计划执行重复工作。' },
    { slug: 'usage-security', label: '用量隐私', description: '查看模型用量，了解本机保存的数据和发送给模型的内容。' },
    { slug: 'compact', label: '会话压缩', description: '查看上下文占用，手动生成摘要，或调整自动压缩条件。' },
  ] },
  { label: '扩展功能', items: [
    { slug: 'mcp-skills', label: '工具技能', description: '通过 MCP 接入外部工具，用技能复用常见任务的操作步骤。' },
    { slug: 'plugin-market', label: '插件指南', description: '安装 ZIP 插件，或提交自己的插件申请上架。' },
    { slug: 'plugin-dev', label: '插件开发', description: '从示例面板开始，编写插件清单，添加界面或工具。' },
    { slug: 'theme-dev', label: '主题开发', description: '编写主题包、准备预览资源，并提交到 Nanuk 资源市场。' },
    { slug: 'pet-dev', label: '宠物制作', description: '制作桌面宠物动画，导入本地测试，提交资源市场。' },
  ] },
  { label: '参考排错', items: [
    { slug: 'faq', label: '常见问题', description: '排查启动和端口问题，了解如何更新、备份和迁移数据。' },
    { slug: 'cli-reference', label: '命令参考', description: '查询启动参数、子命令和服务端口。' },
    { slug: 'config', label: '配置文件', description: '查找 config.json 中的设置项，以及会话、记忆和用量文件。' },
    { slug: 'changelog', label: '更新日志', description: '按版本查看新增功能、行为变化和问题修复。' },
  ] },
]

export const articles = DOC_GROUPS.slice(1).flatMap(group =>
  group.items.map(item => ({ ...item, group: group.label }))
)
export const DOC_PAGES = Object.fromEntries(articles.map(item => [
  item.slug, { title: item.label + ' · Nanuk 文档', description: item.description },
]))
