import { createRouter, createWebHistory } from 'vue-router'
import { DOC_GROUPS, DOC_PAGES } from '../content/docsPages.js'
import HomeView from '../views/HomeView.vue'

const docViews = import.meta.glob('../views/docs/*View.vue')

const pascal = (s) => s.split('-').map((p) => p[0].toUpperCase() + p.slice(1)).join('')
const docSlugs = DOC_GROUPS.flatMap((g) => g.items.map((it) => it.slug)).filter((s) => s !== 'index')

const docRoutes = docSlugs.map((slug) => {
  const page = DOC_PAGES[slug] || {}
  return {
    path: `/docs/${slug}`,
    name: `doc-${slug}`,
    component: docViews[`../views/docs/${pascal(slug)}View.vue`],
    meta: { section: 'docs', title: page.title, description: page.description },
  }
})

const router = createRouter({
  history: createWebHistory(import.meta.env.BASE_URL),
  routes: [
    {
      path: '/',
      name: 'home',
      component: HomeView,
      meta: {
        section: 'home',
        title: 'Nanuk · 本地优先的编码智能体',
        description: 'Nanuk 是本地优先的 AI 编码助手：21MB 单二进制，serve/TUI/CLI/桌面四种形态共用一个内核，数据不出本机。Apache-2.0 开源。',
      },
    },
    {
      path: '/plugins',
      name: 'plugins',
      component: () => import('../views/PluginsView.vue'),
      meta: { section: 'plugins', title: '资源市场 · Nanuk', description: 'Nanuk 资源市场：浏览并下载桌面宠物和社区插件。' },
    },
    {
      path: '/plugins/:category(plugin|pet)/:id',
      name: 'resource',
      component: () => import('../views/PluginsView.vue'),
      meta: { section: 'plugins', title: '资源详情 · Nanuk' },
    },
    {
      path: '/blog',
      name: 'blog',
      component: () => import('../views/BlogView.vue'),
      meta: { section: 'blog', title: '博客 · Nanuk', description: '记录 Nanuk 的产品变化、工程取舍和真实使用现场。' },
    },
    {
      path: '/blog/:slug',
      name: 'blog-article',
      component: () => import('../views/BlogView.vue'),
      meta: { section: 'blog', title: '从一个空白页面开始 · Nanuk 0.5.2', description: 'Nanuk 0.5.2 的产品记录，从需要我页面的空白问题写到真实安装验证。' },
    },
    {
      path: '/docs',
      name: 'docs-index',
      component: () => import('../views/docs/DocsIndexView.vue'),
      meta: { section: 'docs', title: '文档 · Nanuk', description: '从快速开始到插件开发，查找模型配置、会话管理、命令行参考和常见问题。' },
    },
    ...docRoutes,
    // 旧站 .html 深度链接兼容（pages 部署后由 404.html 兜底进入 SPA）
    { path: '/index.html', redirect: '/' },
    { path: '/plugins.html', redirect: '/plugins' },
    { path: '/docs/index.html', redirect: '/docs' },
    { path: '/docs/:slug.html', redirect: (to) => `/docs/${to.params.slug}` },
    {
      path: '/:pathMatch(.*)*',
      name: 'not-found',
      component: () => import('../views/NotFoundView.vue'),
      meta: { section: 'other', title: '页面不存在 · Nanuk' },
    },
  ],
  scrollBehavior(to, from, savedPosition) {
    if (savedPosition) return savedPosition
    if (to.hash) return { el: to.hash, behavior: 'smooth' }
    return { top: 0 }
  },
})

function setMeta(meta) {
  document.title = meta.title || 'Nanuk · 本地优先的编码智能体'
  const desc = document.querySelector('meta[name="description"]')
  if (desc && meta.description) desc.setAttribute('content', meta.description)
}

router.afterEach((to) => {
  setMeta(to.meta)
  const section = to.meta.section || 'other'
  document.body.className = `page-${section}`
  // 文档页正文字号/行高与锚点偏移按分页口径切换
  document.documentElement.style.scrollPaddingTop = section === 'docs' ? '90px' : '100px'
})

export default router
