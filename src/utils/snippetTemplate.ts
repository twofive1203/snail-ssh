import type { SnippetItem } from '@/types'

export interface SnippetParam {
  name: string
  defaultValue: string
}

const PARAM_RE = /\{\{\s*([^{}:]+?)(?::([^{}]*))?\s*\}\}/g

/** 解析模板中的参数定义，同名参数去重并按首次出现顺序返回 */
export const parseSnippetParams = (cmd: string): SnippetParam[] => {
  const seen = new Map<string, SnippetParam>()
  PARAM_RE.lastIndex = 0
  let match: RegExpExecArray | null
  while ((match = PARAM_RE.exec(cmd)) !== null) {
    const name = match[1].trim()
    if (!name) continue
    const defaultValue = match[2] !== undefined ? match[2].trim() : ''
    const existing = seen.get(name)
    if (!existing) {
      seen.set(name, { name, defaultValue })
    } else if (!existing.defaultValue && defaultValue) {
      existing.defaultValue = defaultValue
    }
  }
  return Array.from(seen.values())
}

/** 是否包含需要填写的模板参数 */
export const hasSnippetParams = (cmd: string): boolean => parseSnippetParams(cmd).length > 0

/** 用填入值渲染命令模板 */
export const renderSnippetTemplate = (cmd: string, values: Record<string, string>): string => {
  PARAM_RE.lastIndex = 0
  return cmd.replace(PARAM_RE, (_full, rawName: string, rawDefault?: string) => {
    const name = rawName.trim()
    if (Object.prototype.hasOwnProperty.call(values, name)) {
      return values[name] ?? ''
    }
    return rawDefault !== undefined ? rawDefault.trim() : ''
  })
}

/** 片段是否对当前主机分组可见（未设置 groupIds 或为空表示全部可见） */
export const isSnippetVisibleForGroup = (snippet: SnippetItem, groupId?: string): boolean => {
  if (!snippet.groupIds || snippet.groupIds.length === 0) return true
  if (!groupId) return false
  return snippet.groupIds.includes(groupId)
}

/** 获取片段的归一化分类名 */
export const snippetCategoryOf = (snippet: SnippetItem): string => {
  const cat = snippet.category?.trim()
  return cat || '默认'
}

/** 将本地文件路径安全加引号后拼接，便于拖入本地终端插入命令行 */
export const quoteLocalPathsForShell = (paths: string[]): string => {
  return paths
    .filter(Boolean)
    .map((p) => {
      if (!/[\s"'`$&|;<>()!]/.test(p)) return p
      return `"${p.replace(/"/g, '\\"')}"`
    })
    .join(' ')
}
