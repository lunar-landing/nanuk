import type { AgentStep } from '@/types'

/**
 * pptxgenjs 产物轻量形状渲染器：pptx-preview 1.0.7 对这类文件解析出 0 页（实测），
 * 这里直接 DOMParser 解 slide XML，把 p:sp 形状按 xfrm(EMU→px) 绝对定位还原——
 * 背景/填充色/圆角/边框/文字段落（字号 sz、色 srgbClr、粗体、对齐）+ 图片（slide rels→media）。
 * 覆盖 pptxgenjs 输出子集（纯形状+文字+图片）；复杂元素（表格/图表）渲染为占位框。
 */

const EMU_PER_PX = 9525 // 914400 EMU/inch ÷ 96 px/inch

function q(el: Element | Document, tag: string): Element[] {
  return [...el.getElementsByTagName(tag)]
}
function first(el: Element | Document, tag: string): Element | null {
  return q(el, tag)[0] ?? null
}
function emuToPx(el: Element | null, scale: number): { x: number; y: number; w: number; h: number } | null {
  if (!el) return null
  const off = el.getElementsByTagName('a:off')[0]
  const ext = el.getElementsByTagName('a:ext')[0]
  if (!off || !ext) return null
  return {
    x: (Number(off.getAttribute('x')) || 0) / EMU_PER_PX * scale,
    y: (Number(off.getAttribute('y')) || 0) / EMU_PER_PX * scale,
    w: (Number(ext.getAttribute('cx')) || 0) / EMU_PER_PX * scale,
    h: (Number(ext.getAttribute('cy')) || 0) / EMU_PER_PX * scale,
  }
}
function fillColor(el: Element | null): string | null {
  if (!el) return null
  const no = el.getElementsByTagName('a:noFill')[0]
  if (no) return 'transparent'
  const srgb = el.getElementsByTagName('a:srgbClr')[0]
  const val = srgb?.getAttribute('val')
  if (val) return '#' + val
  return null
}

/** 渲染入口：zip = pptx 解包映射，host = 容器（内部建各页纸片），width = 容器可用宽度 px */
export async function renderPptxLite(
  zip: Record<string, Uint8Array>,
  host: HTMLElement,
  width: number,
): Promise<{ slides: number }> {
  const decode = (name: string): string | null => {
    const f = zip[name]
    return f ? new TextDecoder().decode(f) : null
  }
  const presXml = decode('ppt/presentation.xml')
  if (!presXml) throw new Error('no presentation.xml')
  const pres = new DOMParser().parseFromString(presXml, 'application/xml')
  const sldSz = first(pres, 'p:sldSz')
  const slideWpx = (Number(sldSz?.getAttribute('cx')) || 9144000) / EMU_PER_PX
  const slideHpx = (Number(sldSz?.getAttribute('cy')) || 5143500) / EMU_PER_PX
  const scale = width / slideWpx

  // 页序 = presentation.xml sldIdLst → rels rId → target
  const presRelsXml = decode('ppt/_rels/presentation.xml.rels') ?? ''
  const relMap = new Map<string, string>()
  for (const m of presRelsXml.matchAll(/Id="([^"]+)"[^>]*Target="([^"]+)"/g)) relMap.set(m[1] ?? '', m[2] ?? '')
  const slideOrder: string[] = []
  for (const m of presXml.matchAll(/<p:sldId[^>]*r:id="([^"]+)"/g)) {
    const target = relMap.get(m[1] ?? '')
    if (target) slideOrder.push('ppt/' + target.replace(/^\//, ''))
  }
  if (!slideOrder.length) throw new Error('no slides in presentation')

  const blobUrls: string[] = []
  host.innerHTML = ''
  const wrap = document.createElement('div')
  wrap.style.cssText = `display:flex;flex-direction:column;align-items:center;gap:14px;width:${slideWpx * scale}px`

  for (let i = 0; i < slideOrder.length; i++) {
    const slidePath = slideOrder[i]
    if (slidePath === undefined) continue
    const xml = decode(slidePath)
    if (xml == null) continue
    const doc = new DOMParser().parseFromString(xml, 'application/xml')
    const slide = document.createElement('div')
    slide.style.cssText =
      `position:relative;width:${slideWpx * scale}px;height:${slideHpx * scale}px;background:#ffffff;` +
      'border:1px solid var(--border-color);border-radius:4px;overflow:hidden;flex:none'

    // 页背景
    const bg = first(doc, 'p:bg')
    const bgFill = fillColor(bg)
    if (bgFill) slide.style.background = bgFill

    // 本页 rels：rId → media 路径（图片用）
    const relsName = slidePath.replace('ppt/slides/', 'ppt/slides/_rels/') + '.rels'
    const relsXml = decode(relsName)
    const slideRels = new Map<string, string>()
    if (relsXml) {
      for (const m of relsXml.matchAll(/Id="([^"]+)"[^>]*Target="([^"]+)"/g)) {
        const target = (m[2] ?? '').replace('../', 'ppt/').replace(/^\//, '')
        slideRels.set(m[1] ?? '', target)
      }
    }

    // 形状遍历（spTree 直属 p:sp / p:pic / p:graphicFrame）
    const tree = first(doc, 'p:spTree')
    if (tree) {
      for (const sp of q(tree, 'p:sp')) {
        const xfrm = emuToPx(first(sp, 'p:spPr'), scale)
        if (!xfrm) continue
        const div = document.createElement('div')
        div.style.cssText = `position:absolute;left:${xfrm.x}px;top:${xfrm.y}px;width:${xfrm.w}px;height:${xfrm.h}px;`
        const geom = first(sp, 'a:prstGeom')?.getAttribute('prst')
        if (geom === 'roundRect') div.style.borderRadius = Math.min(xfrm.h / 6, 18) + 'px'
        else if (geom === 'ellipse') div.style.borderRadius = '50%'
        const fill = fillColor(first(sp, 'p:spPr'))
        if (fill) div.style.background = fill
        const ln = first(sp, 'p:spPr') ? first(sp, 'p:spPr')!.getElementsByTagName('a:ln')[0] : null
        if (ln) {
          const lnColor = fillColor(ln)
          const lnW = (Number(ln.getAttribute('w')) || 0) / EMU_PER_PX * scale
          if (lnColor && lnColor !== 'transparent') div.style.border = `${Math.max(lnW, 1)}px solid ${lnColor}`
        }
        // 文字
        const tx = first(sp, 'p:txBody')
        if (tx) {
          const box = document.createElement('div')
          box.style.cssText = 'width:100%;height:100%;display:flex;flex-direction:column;justify-content:flex-start;overflow:hidden;padding:4px 6px;box-sizing:border-box;'
          const anchor = first(tx, 'a:bodyPr')?.getAttribute('anchor')
          if (anchor === 'ctr') box.style.justifyContent = 'center'
          else if (anchor === 'b') box.style.justifyContent = 'flex-end'
          for (const pEl of q(tx, 'a:p')) {
            const runs = q(pEl, 'a:r')
            const line = document.createElement('div')
            const algn = first(pEl, 'a:pPr')?.getAttribute('algn')
            if (algn === 'ctr') line.style.textAlign = 'center'
            else if (algn === 'r') line.style.textAlign = 'right'
            line.style.lineHeight = '1.35'
            if (!runs.length) {
              line.style.height = '0.6em'
              line.innerHTML = '&nbsp;'
            }
            for (const rEl of runs) {
              const rPr = first(rEl, 'a:rPr')
              const span = document.createElement('span')
              const textEl = first(rEl, 'a:t')
              span.textContent = textEl?.textContent ?? ''
              if (rPr) {
                const szPt = Number(rPr.getAttribute('sz')) / 100
                if (szPt) span.style.fontSize = szPt * (96 / 72) * scale + 'px'
                if (rPr.getAttribute('b') === '1') span.style.fontWeight = '700'
                const clr = fillColor(rPr)
                if (clr && clr !== 'transparent') span.style.color = clr
              }
              line.appendChild(span)
            }
            box.appendChild(line)
          }
          div.appendChild(box)
        }
        slide.appendChild(div)
      }
      // 图片
      for (const pic of q(tree, 'p:pic')) {
        const xfrm = emuToPx(first(pic, 'p:spPr'), scale)
        const blip = first(pic, 'a:blip')?.getAttribute('r:embed')
        if (!xfrm || !blip) continue
        const target = slideRels.get(blip)
        const bytes = target ? zip[target] : null
        if (!bytes) continue
        const url = URL.createObjectURL(new Blob([bytes as BlobPart]))
        blobUrls.push(url)
        const img = document.createElement('img')
        img.src = url
        img.style.cssText = `position:absolute;left:${xfrm.x}px;top:${xfrm.y}px;width:${xfrm.w}px;height:${xfrm.h}px;object-fit:fill;`
        slide.appendChild(img)
      }
      // 表格/图表等未支持元素：占位框提示
      for (const gf of q(tree, 'p:graphicFrame')) {
        const xfrm = emuToPx(first(gf, 'p:xfrm') ?? gf, scale)
        if (!xfrm) continue
        const ph = document.createElement('div')
        ph.style.cssText = `position:absolute;left:${xfrm.x}px;top:${xfrm.y}px;width:${xfrm.w}px;height:${xfrm.h}px;border:1px dashed #999;`
        slide.appendChild(ph)
      }
    }

    wrap.appendChild(slide)
  }

  host.innerHTML = ''
  host.appendChild(wrap)
  // blob URL 不主动 revoke：签存续期间图片有效
  void blobUrls
  return { slides: slideOrder.length }
}
