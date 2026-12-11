import { getMessages } from '@/api/chat'
import type { HistoryMessage } from '@/types'

/** 时间戳 → 本地短格式（yyyy-MM-dd HH:mm） */
function fmtTime(ms?: number): string {
  if (!ms || ms <= 0) return ''
  const d = new Date(ms)
  const p = (n: number) => String(n).padStart(2, '0')
  return `${d.getFullYear()}-${p(d.getMonth() + 1)}-${p(d.getDate())} ${p(d.getHours())}:${p(d.getMinutes())}`
}

/** 文件名安全化：非法字符换下划线，超长截断 */
function safeName(title: string): string {
  return title.replace(/[\\/:*?"<>|\n\r]/g, '_').trim().slice(0, 40) || '会话'
}

/**
 * 导出会话为 Markdown 并触发下载：服务端历史为源（含已停止轮的部分回答），
 * 逐条 用户/助手 分节；工具步骤不入导出（保持可读性），附件以引用行标注。
 */
export async function exportSessionMarkdown(sessionId: string, title: string): Promise<void> {
  const msgs = await getMessages(sessionId)
  const lines: string[] = [`# ${title}`, '', `> 导出自 Nanook · ${fmtTime(Date.now())} · ${msgs.length} 条消息`, '']
  for (const m of msgs) {
    const who = m.role === 'user' ? '用户' : '助手'
    const time = fmtTime(m.createdAt)
    lines.push(`### ${who}${time ? ` · ${time}` : ''}`, '')
    const content = m.content?.trim()
    lines.push(content || '（无文本内容）', '')
    if (m.attachments?.length) {
      lines.push(`> 附件：${m.attachments.map((a) => a.name).join('、')}`, '')
    }
    lines.push('---', '')
  }
  // 去掉末尾多余分隔，收一个换行
  while (lines.length && (lines[lines.length - 1] === '' || lines[lines.length - 1] === '---')) lines.pop()
  const blob = new Blob([lines.join('\n') + '\n'], { type: 'text/markdown;charset=utf-8' })
  const a = document.createElement('a')
  a.href = URL.createObjectURL(blob)
  a.download = `${safeName(title)}.md`
  a.click()
  URL.revokeObjectURL(a.href)
}
