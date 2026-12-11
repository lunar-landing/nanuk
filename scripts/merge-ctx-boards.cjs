// 合并 ctx-detail-board v1–v5 → 单文件 all（五份 style 拼接 + 各板 case 区按节归组）
const fs = require('fs')
const path = require('path')
const root = 'D:/Projects/qualia-rs/docs'
const boards = [
  { f: 'ctx-detail-board-v1.html', id: 'g1', label: 'v1 · 条形家族', range: 'V1–V6' },
  { f: 'ctx-detail-board-v2.html', id: 'g2', label: 'v2 · 换轴五案', range: 'V7–V11' },
  { f: 'ctx-detail-board-v3.html', id: 'g3', label: 'v3 · 再换轴', range: 'V12–V16' },
  { f: 'ctx-detail-board-v4.html', id: 'g4', label: 'v4 · 对账/仪表/披露/点阵/洞察', range: 'V17–V21' },
  { f: 'ctx-detail-board-v5.html', id: 'g5', label: 'v5 · 压缩叙事/增速/双环/文字缩放', range: 'V22–V25' },
]
const read = (f) => fs.readFileSync(path.join(root, f), 'utf8')
const styleOf = (html) => html.match(/<style>([\s\S]*?)<\/style>/)[1]
const bodyCases = (html) => {
  const start = html.indexOf('</p>') // note 结束后 = case 区
  const end = html.indexOf('<div class="foot">')
  return html.slice(start + 4, end)
}
const styles = boards.map((b) => styleOf(read(b.f))).join('\n')
const sections = boards
  .map((b) => `\n<section id="${b.id}">\n<div class="grp-head"><span class="grp-tag">${b.label}</span><span class="grp-range">${b.range}</span><span class="grp-src">docs/${b.f.replace('.html', '')}</span></div>\n${bodyCases(read(b.f))}\n</section>`)
  .join('\n')
const head = `<!DOCTYPE html>
<html lang="zh-CN">
<head>
<meta charset="UTF-8">
<title>压缩详情窗对照板 · 全 25 案合并 · Pharos</title>
<style>
${styles}
/* ===== 合并板追加：分节导航 ===== */
.nav { display: flex; flex-wrap: wrap; gap: 8px; margin-bottom: 26px; }
.nav a {
    display: inline-flex; align-items: baseline; gap: 8px;
    border: 1px solid var(--border-color); border-radius: 7px; padding: 5px 12px;
    color: var(--text-secondary); text-decoration: none; font-size: 12px;
    transition: background .12s, color .12s;
}
.nav a:hover { background: var(--bg-hover); color: var(--text-primary); }
.nav a .rg { color: var(--text-muted); font-size: 10.5px; }
section { margin-bottom: 10px; }
.grp-head { display: flex; align-items: baseline; gap: 12px; margin: 34px 0 16px; padding-bottom: 8px; border-bottom: 1px solid var(--border-color); }
.grp-tag { font-size: 16px; font-weight: 700; letter-spacing: .3px; }
.grp-range { font-size: 12px; color: var(--green); }
.grp-src { font-size: 11px; color: var(--text-muted); margin-left: auto; }
</style>
</head>
<body>
<div class="head">
    <h1>压缩详情窗对照板 · 全案合并</h1>
    <div class="meta">Pharos · 五板 25 案 · 真实 token · 点选字母拍板</div>
    <div class="theme-toggle">
        <button class="on" id="tNight">夜间</button>
        <button id="tLight">日间</button>
    </div>
</div>
<p class="note">25 案按五块分节（原板独立文件仍在 docs/ 存档）。hover 弹层形态为主，V23 为点击大弹窗。数据用真机值：工具 7,076 · 系统提示词 1,752 · 技能 862 · 消息 388；压缩演示 47,826→516。</p>
<div class="nav">
${boards.map((b) => `  <a href="#${b.id}">${b.label} <span class="rg">${b.range}</span></a>`).join('\n')}
</div>
`
const foot = `
<div class="foot">拍板字母（或组合）后落 ContextMeter.vue，气泡+终端两视图同步。</div>
<script>
document.getElementById('tNight').onclick = () => { document.body.classList.remove('light'); setT('tNight') };
document.getElementById('tLight').onclick = () => { document.body.classList.add('light'); setT('tLight') };
function setT(id) {
    document.getElementById('tNight').classList.toggle('on', id === 'tNight');
    document.getElementById('tLight').classList.toggle('on', id === 'tLight');
}
<\/script>
</body>
</html>
`
const out = head + sections + foot
fs.writeFileSync(path.join(root, 'ctx-detail-board-all.html'), out)
const n = (out.match(/class="case"/g) || []).length
console.log('written ctx-detail-board-all.html, cases:', n)
