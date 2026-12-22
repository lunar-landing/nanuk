/* Nanuk 全站导航组件（单文件：公告条 + 顶栏 + 移动菜单，样式/行为/文案一处定义）
 * 用法：在页面原公告条位置放 <script src="{prefix}assets/site-nav.js"></script>
 * 模式自动：路径含 /docs/ → 文档态（品牌回首页、文档高亮、文档中心移动菜单）
 * 主题按钮/菜单按钮的开关逻辑由各页既有脚本接线（组件只渲染 id 原样：themeBtn/menuBtn/mobileMenu）
 */
;(function(){
  var VERSION = 'v0.3.1'
  var RELEASE = 'https://github.com/lunar-landing/nanuk/releases/latest'
  var GITHUB  = 'https://github.com/lunar-landing/nanuk'
  var ANNOUNCE = '已发布：深度思考三态开关（Auto/开/关 随模型记忆）· 强制思考模型 400 修复 · 输入区浮层互斥 · 弹窗实心化'

  var docs = /\/docs\//.test(location.pathname)
  var isPlugins = !docs && /plugins\.html?$/i.test(location.pathname)
  var homeHref = docs ? '../index.html' : 'index.html'
  var docsHref = docs ? 'index.html' : 'docs/quickstart.html'
  var pluginsHref = docs ? '../plugins.html' : 'plugins.html'
  var imgSrc   = docs ? '../assets/nanuk-logo.png' : 'assets/nanuk-logo.png'
  var wrapCls  = docs ? 'wrap-wide' : 'wrap'
  var homeActive = (docs || isPlugins) ? '' : ' class="active"'
  var docsActive = docs ? ' class="active"' : ''
  var pluginsActive = isPlugins ? ' class="active"' : ''

  var css = [
    ':root{--sn-bg:#ffffff;--sn-soft:#f6f6f7;--sn-alt:#f0f1f5;--sn-t1:#1f2a37;--sn-t2:rgba(60,60,67,.78);--sn-t3:rgba(60,60,67,.38);--sn-divider:rgba(60,60,67,.12);--sn-border:rgba(60,60,67,.29);--sn-brand:#0f8a4d;--sn-brand-strong:#0b6b3c;--sn-soft-brand:rgba(15,138,77,.14);--sn-on-brand:#ffffff}',
    'html.dark{--sn-bg:#0b0d12;--sn-soft:#161a21;--sn-alt:#11141a;--sn-t1:rgba(236,240,246,.94);--sn-t2:rgba(226,232,240,.68);--sn-t3:rgba(226,232,240,.42);--sn-divider:rgba(255,255,255,.09);--sn-border:rgba(255,255,255,.18);--sn-brand:#4ade80;--sn-brand-strong:#6ee7a0;--sn-soft-brand:rgba(74,222,128,.16);--sn-on-brand:#052b17}',
    /* 公告条 */
    '.announce{font-size:13px;padding:8px 44px 8px 24px;text-align:center;color:var(--sn-t2);background:var(--sn-alt);border-bottom:1px solid var(--sn-divider);position:relative}',
    '.announce a{color:var(--sn-brand);font-weight:600}',
    '.announce .v{font-family:var(--sn-mono,ui-monospace);font-size:12px}',
    '.announce-x{position:absolute;right:10px;top:50%;transform:translateY(-50%);background:none;border:none;color:var(--sn-t3);font-size:12px;padding:4px 8px;border-radius:6px;cursor:pointer}',
    '.announce-x:hover{color:var(--sn-t1);background:var(--sn-soft)}',
    /* 顶栏 */
    'header.site{position:sticky;top:0;z-index:50;background:color-mix(in srgb,var(--sn-bg) 82%,transparent);backdrop-filter:blur(12px);-webkit-backdrop-filter:blur(12px);border-bottom:1px solid var(--sn-divider);transition:box-shadow .2s ease}',
    'header.site.scrolled{box-shadow:0 6px 20px -8px rgba(0,0,0,.14)}',
    'html.dark header.site.scrolled{box-shadow:0 6px 20px -8px rgba(0,0,0,.5)}',
    '.nav{display:flex;align-items:center;gap:18px;height:60px}',
    '.brand{display:flex;align-items:center;gap:10px;font-weight:700;font-size:16px;letter-spacing:-.01em;color:var(--sn-t1)}',
    '.brand img{width:26px;height:26px;border-radius:7px}',
    '.brand .gd{color:var(--sn-brand)}',
    '.nav-links{display:flex;gap:2px;list-style:none;padding:0;margin:0 0 0 6px;padding-left:18px;border-left:1px solid var(--sn-divider)}',
    '.nav-links a{display:block;padding:7px 13px;border-radius:8px;color:var(--sn-t2);font-size:13.5px;font-weight:500;transition:color .15s ease,background .15s ease}',
    '.nav-links a:hover{color:var(--sn-t1);background:var(--sn-soft)}',
    '.nav-links a.active{color:var(--sn-t1);background:var(--sn-soft);font-weight:600}',
    '.nav-right{display:flex;align-items:center;gap:8px;margin-left:auto;padding-left:18px;border-left:1px solid var(--sn-divider)}',
    '.icon-btn{display:grid;place-items:center;width:34px;height:34px;border:1px solid var(--sn-divider);border-radius:8px;background:none;color:var(--sn-t2);font-size:13px;cursor:pointer;transition:color .15s ease,border-color .15s ease}',
    '.icon-btn:hover{color:var(--sn-t1);border-color:var(--sn-border)}',
    '.icon-btn svg{width:15px;height:15px}',
    '.gh-btn{display:inline-flex;align-items:center;gap:7px;height:34px;padding:0 13px;border:1px solid var(--sn-divider);border-radius:8px;font-size:13px;font-weight:600;color:var(--sn-t2);transition:color .15s ease,border-color .15s ease}',
    '.gh-btn:hover{color:var(--sn-t1);border-color:var(--sn-border);background:transparent}',
    '.gh-btn.sn-cta{background:var(--sn-brand);border-color:var(--sn-brand);color:var(--sn-on-brand);padding:0 15px}',
    '.gh-btn.sn-cta:hover{background:var(--sn-brand-strong);border-color:var(--sn-brand-strong);color:var(--sn-on-brand)}',
    '.menu-btn{display:none}',
    '.mobile-menu{display:none}',
    '@media (max-width:760px){',
    '  .nav-links,.nav-right .gh-btn:not(.sn-cta){display:none}',
    '  .menu-btn{display:grid;place-items:center;margin-left:auto}',
    '  .mobile-menu.show{display:block;position:fixed;z-index:49;left:12px;right:12px;top:70px;background:var(--sn-bg);border:1px solid var(--sn-divider);border-radius:14px;padding:8px;box-shadow:0 30px 70px -20px rgba(0,0,0,.35)}',
    '  .mobile-menu a{display:block;padding:11px 13px;border-radius:9px;color:var(--sn-t1);font-size:14px}',
    '  .mobile-menu a:hover{background:var(--sn-soft)}',
    '}'
  ].join('\n')

  /* 主题图标（线性月牙/太阳）：各页 apply() 通过 SN_ICONS 渲染，避免 emoji */
  window.SN_ICONS = {
    moon: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"><path d="M21 12.8A9 9 0 1 1 11.2 3a7 7 0 0 0 9.8 9.8z"/></svg>',
    sun: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="4"/><path d="M12 2v2m0 16v2M4.9 4.9l1.4 1.4m11.3 11.3 1.4 1.4M2 12h2m16 0h2M4.9 19.1l1.4-1.4m11.3-11.3 1.4-1.4"/></svg>'
  }

  var html =
    '<div class="announce" id="announce">' +
      '<span>🎉 <span class="v">' + VERSION + '</span> ' + ANNOUNCE +
      ' <a href="' + RELEASE + '" target="_blank" rel="noopener">查看发行说明 →</a></span>' +
      '<button class="announce-x" id="announceX" aria-label="关闭公告">✕</button>' +
    '</div>' +
    '<header class="site"' + (docs ? '' : ' id="top"') + '>' +
      '<div class="' + wrapCls + ' nav">' +
        '<a class="brand" href="' + (docs ? homeHref : '#top') + '"><img src="' + imgSrc + '" alt="Nanuk logo"><span class="gd">Nanuk</span></a>' +
        '<ul class="nav-links">' +
          '<li><a' + homeActive + ' href="' + homeHref + '">首页</a></li>' +
          '<li><a' + docsActive + ' href="' + docsHref + '">文档</a></li>' +
          '<li><a' + pluginsActive + ' href="' + pluginsHref + '">插件</a></li>' +
        '</ul>' +
        '<div class="nav-right">' +
          '<a class="gh-btn" href="' + GITHUB + '" target="_blank" rel="noopener">★ GitHub</a>' +
          '<button class="icon-btn" id="themeBtn" aria-label="切换主题">' + window.SN_ICONS.moon + '</button>' +
          '<a class="gh-btn sn-cta" href="' + RELEASE + '" target="_blank" rel="noopener">获取安装包</a>' +
          '<button class="icon-btn menu-btn" id="menuBtn" aria-label="菜单">☰</button>' +
        '</div>' +
      '</div>' +
    '</header>' +
    '<nav class="mobile-menu" id="mobileMenu">' +
      (docs
        ? '<a href="index.html">文档中心</a><a href="../index.html">首页</a>'
        : '<a href="' + GITHUB + '" target="_blank" rel="noopener">GitHub ↗</a>' +
          '<a href="plugins.html">插件市场</a>' +
          '<a href="docs/quickstart.html">快速开始</a>' +
          '<a href="' + RELEASE + '" target="_blank" rel="noopener">获取安装包 →</a>') +
    '</nav>'

  var style = document.createElement('style')
  style.textContent = css
  document.head.appendChild(style)

  var holder = document.createElement('div')
  holder.innerHTML = html
  var announce = holder.querySelector('.announce')
  var header = holder.querySelector('header.site')
  var xBtn = holder.querySelector('.announce-x')
  var here = document.currentScript
  var parent = here.parentNode
  while (holder.firstChild) parent.insertBefore(holder.firstChild, here)

  /* 公告按版本记忆关闭 */
  var dismissed = null
  try { dismissed = localStorage.getItem('nanuk-announce-dismissed') } catch (e) {}
  function hideAnnounce() { announce.style.display = 'none' }
  if (dismissed === VERSION) hideAnnounce()
  xBtn.addEventListener('click', function () {
    try { localStorage.setItem('nanuk-announce-dismissed', VERSION) } catch (e) {}
    hideAnnounce()
  })

  /* 滚动投影 */
  var onScroll = function () { header.classList.toggle('scrolled', window.scrollY > 4) }
  window.addEventListener('scroll', onScroll, { passive: true })
  onScroll()
})()
