import type { AgentStep, FsChange } from '@/types'
import { stepFilePath, baseName, changeKeyOf, normPath } from '@/utils/steps'
import { buildMarkdownPage, isMarkdownFile } from '@/utils/markdownPage'
import { useBrowserStore } from '@/stores/browser'
import { useWorkspaceStore } from '@/stores/workspace'
import { readFileContent } from '@/api/config'
import { useTheme } from '@/composables/theme'

/** 保留每个文件在本轮的操作顺序。仅由快照发现的变更没有文本步骤。 */
export interface ChangedFile extends FsChange {
  steps: AgentStep[]
}

/**
 * 工具步骤派生 + 回合快照 diff 合并：脚本（bash/node）产出的文件没有 write/edit 工具步骤，
 * 服务端回合快照 diff 先落底，工具步骤派生（精确）覆盖。
 */
export function mergeChangedFiles(
  steps: AgentStep[] | undefined,
  fsChanges: FsChange[] | undefined,
): ChangedFile[] {
  const byPath = new Map<string, ChangedFile>()
  for (const fc of fsChanges ?? []) {
    const path = normPath(fc.path)
    byPath.set(path, { path, op: fc.op, steps: [] })
  }
  // fsChanges = 回合末工作区净快照（含 bash 产出文件）。非空时以它为准绳：
  // 步骤派生但快照没有的路径 = 当轮写完又删（agent 生成文档固定的「写脚本→node 跑→rm 脚本」流），
  // 文件已不存在，不再生成点击即「文件不存在」的死条目；快照为空的旧消息保持步骤派生兜底
  const trustSnapshot = !!fsChanges?.length
  const byPathSteps = new Map<string, AgentStep[]>()
  for (const s of steps ?? []) {
    const key = changeKeyOf(s)
    if (!key) continue
    if (trustSnapshot && !byPath.has(key)) continue
    const list = byPathSteps.get(key)
    if (list) list.push(s)
    else byPathSteps.set(key, [s])
  }
  for (const [key, list] of byPathSteps) {
    let op: ChangedFile['op'] = 'write'
    if (list[list.length - 1]?.toolName === 'delete') op = 'delete'
    else if (list.some((s) => s.toolName === 'edit')) op = 'edit'
    byPath.set(key, { path: key, op, steps: list })
  }
  return [...byPath.values()]
}

/** 消息卡片与审查面板使用相同的文件列表和排序，行数未知的文件排在最后。 */
export function reviewFiles(steps?: AgentStep[], fsChanges?: FsChange[]) {
  return mergeChangedFiles(steps, fsChanges)
    .map((file) => {
      let added = 0
      let removed = 0
      for (const step of file.steps) {
        const args = step.toolArgs
        if (step.toolName === 'write') {
          if (typeof args?.content === 'string') added += countLines(args.content)
        } else if (step.toolName === 'edit') {
          if (typeof args?.new_text === 'string') added += countLines(args.new_text)
          if (typeof args?.old_text === 'string') removed += countLines(args.old_text)
        }
      }
      return { ...file, added, removed, known: added + removed > 0 }
    })
    .sort((a, b) => (b.added + b.removed) - (a.added + a.removed))
}

/**
 * 回答完成后的自动预览候选提取：
 * 扫描本轮 steps 中的 write / edit 调用，挑出「写入与编辑行数最多」的 HTML 文件，
 * 供工作区浏览器区域（srcdoc）自动打开。非 HTML 不入候选——浏览器区域的渲染能力决定。
 */

/** 浏览器区域可渲染的扩展名 */
const HTML_EXT = /\.html?$/i

export interface HtmlWriteCandidate {
  /** 归一化的库内相对路径 */
  path: string
  /** 行数口径：write 记 content，edit 记 new_text */
  lines: number
  /** write（overwrite）的完整内容——免读盘直接 srcdoc；edit 为 null 需读工作区文件 */
  content: string | null
}

/** ACTION 的执行是否落盘：紧随 OBSERVATION 存在且非「错误：」开头（WriteTool/EditTool 失败文案） */
function succeeded(steps: AgentStep[], index: number): boolean {
  const next = steps[index + 1]
  return !!next && next.stepType === 'OBSERVATION' && !/^错误/.test(next.content)
}

function countLines(text: string): number {
  return text ? text.split('\n').length : 0
}

/** 本轮 HTML 写入候选中行数最多的一份；无 HTML 写入返回 null */
export function pickHtmlWrite(steps: AgentStep[]): HtmlWriteCandidate | null {
  let best: HtmlWriteCandidate | null = null
  steps.forEach((step, i) => {
    if (step.stepType !== 'ACTION' || !succeeded(steps, i)) return
    if (step.toolName !== 'write' && step.toolName !== 'edit') return
    const path = stepFilePath(step)
    if (!path || !HTML_EXT.test(path)) return
    const args = (step.toolArgs ?? {}) as Record<string, unknown>
    const isWrite = step.toolName === 'write'
    const text = isWrite ? args.content : args.new_text
    if (typeof text !== 'string' || !text) return
    const cand: HtmlWriteCandidate = {
      path,
      lines: countLines(text),
      content: isWrite ? text : null,
    }
    if (!best || cand.lines > best.lines) best = cand
  })
  return best
}

/**
 * 指定路径在本条消息 steps 里的最近一次 write 内容（倒序扫，成功落盘的才算）。
 * 历史消息的文件可能已不在磁盘——消息 steps 里的写入内容是唯一可靠渲染源；edit-only 返回 null（走读盘）。
 */
export function stepHtmlContent(steps: AgentStep[], path: string): string | null {
  const norm = path.replace(/\\/g, '/')
  for (let i = steps.length - 1; i >= 0; i--) {
    const step = steps[i]
    if (!step || step.stepType !== 'ACTION' || !succeeded(steps, i)) continue
    if (step.toolName !== 'write') continue
    const p = stepFilePath(step)
    if (!p || p.replace(/\\/g, '/') !== norm) continue
    const args = (step.toolArgs ?? {}) as Record<string, unknown>
    if (typeof args.content === 'string' && args.content) return args.content
  }
  return null
}

/**
 * diff 产出差异文件的预览（气泡/终端变更清单共用）：一律进入工作区「浏览器」Tab，不占聊天区。
 * html/md 渲染页内容源两级：①steps 里的写入内容（历史文件可能已不在磁盘，消息内容是唯一可靠源）
 * ②磁盘现读（edit 只改片段的文件走这里）；两者都无 → 文件模式签（FilePreview 渲染，缺失时其内有错误态）。
 * 非 html/md 文件直接文件模式签（代码/图片预览）。
 * 文件树与变更卡片的源码查看走「文件」Tab，渲染结果走「浏览器」Tab。
 */
export async function openChangedFilePreview(path: string, steps: AgentStep[] | undefined, sid: string | null) {
  const browser = useBrowserStore()
  const workspace = useWorkspaceStore()
  workspace.panelCollapsed = false
  workspace.switchTab('wsPreview')
  const htmlLike = /\.html?$/i.test(path)
  const mdLike = isMarkdownFile(path)
  if (htmlLike || mdLike) {
    const fromSteps = steps ? stepHtmlContent(steps, path) : null
    if (fromSteps != null) {
      browser.openHtml(mdLike ? buildMarkdownPage(fromSteps, useTheme().isLight.value) : fromSteps, baseName(path), path)
      return
    }
    try {
      const res = await readFileContent(path, sid)
      if (res.type === 'text') {
        const content = String(res.content ?? '')
        browser.openHtml(mdLike ? buildMarkdownPage(content, useTheme().isLight.value) : content, baseName(path), path)
        return
      }
    } catch {
      // 磁盘读取失败（文件已删）→ 文件模式签兜底（其内有加载错误态 UI）
    }
    browser.openFile(path)
    return
  }
  browser.openFile(path)
}
