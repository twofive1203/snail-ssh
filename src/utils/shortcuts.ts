import type { ShortcutActionId } from '@/types'

/**
 * 快捷键配置与匹配工具。
 *
 * 约定：
 * - 所有组合键统一存储为规范化字符串，例如 `Ctrl+Shift+N`、`Ctrl+,`、`Ctrl+=`。
 * - macOS 下 `Meta`（Command）与 `Ctrl` 统一视为 `Ctrl` 主修饰键，保持跨平台配置可迁移。
 */

export interface ShortcutMeta {
  id: ShortcutActionId
  label: string
  scope: 'global' | 'terminal'
  /** 仅用于展示辅助键位（如 Ctrl+Insert） */
  extraHint?: string
}

export const DEFAULT_SHORTCUTS: Record<ShortcutActionId, string> = {
  commandPalette: 'Ctrl+K',
  newHost: 'Ctrl+N',
  quickConnect: 'Ctrl+Shift+N',
  toggleTransfers: 'Ctrl+T',
  openSettings: 'Ctrl+,',
  toggleComposeBar: 'Ctrl+Enter',
  terminalFind: 'Ctrl+F',
  terminalCopy: 'Ctrl+Shift+C',
  terminalPaste: 'Ctrl+Shift+V',
  nextTab: 'Ctrl+Tab',
  prevTab: 'Ctrl+Shift+Tab',
  fontZoomIn: 'Ctrl+=',
  fontZoomOut: 'Ctrl+-',
  fontZoomReset: 'Ctrl+0'
}

export const SHORTCUT_META_LIST: ShortcutMeta[] = [
  { id: 'commandPalette', label: '全局命令面板 / 快速搜索', scope: 'global' },
  { id: 'newHost', label: '新建服务器配置', scope: 'global' },
  { id: 'quickConnect', label: '快速连接（临时会话）', scope: 'global' },
  { id: 'toggleTransfers', label: '展开 / 折叠传输任务抽屉', scope: 'global' },
  { id: 'openSettings', label: '打开设置中心', scope: 'global' },
  { id: 'toggleComposeBar', label: '唤出 / 收起命令输入框', scope: 'terminal' },
  { id: 'terminalFind', label: '终端内查找', scope: 'terminal' },
  { id: 'terminalCopy', label: '复制选中内容', scope: 'terminal', extraHint: '兼容 Ctrl + Insert' },
  { id: 'terminalPaste', label: '粘贴到终端', scope: 'terminal', extraHint: '兼容 Shift + Insert' },
  { id: 'nextTab', label: '切换到下一个终端标签', scope: 'terminal' },
  { id: 'prevTab', label: '切换到上一个终端标签', scope: 'terminal' },
  { id: 'fontZoomIn', label: '放大终端字号', scope: 'terminal', extraHint: '支持 Ctrl + 滚轮上' },
  { id: 'fontZoomOut', label: '缩小终端字号', scope: 'terminal', extraHint: '支持 Ctrl + 滚轮下' },
  { id: 'fontZoomReset', label: '重置终端字号 (14px)', scope: 'terminal' }
]

const MODIFIER_KEYS = new Set(['Control', 'Shift', 'Alt', 'Meta', 'OS'])

/** 规范化单个按键名称 */
const normalizeKeyName = (e: KeyboardEvent): string => {
  const { key, code } = e
  if (!key || MODIFIER_KEYS.has(key)) return ''

  // 小键盘缩放符号归一化，便于 + / - / 0 直接触发缩放
  if (code === 'NumpadAdd') return '='
  if (code === 'NumpadSubtract') return '-'
  if (code === 'Numpad0' && (e.ctrlKey || e.metaKey)) return '0'

  if (key === ' ') return 'Space'
  if (key === '+') return '='
  if (key === '_') return '-'
  if (key.length === 1) {
    return /^[a-z]$/.test(key) ? key.toUpperCase() : key
  }
  if (key === 'Esc') return 'Escape'
  return key
}

/** 将 KeyboardEvent 转为稳定组合键串，如 `Ctrl+Shift+N`；仅按修饰键时返回空串 */
export const normalizeKeyEvent = (e: KeyboardEvent): string => {
  const mainKey = normalizeKeyName(e)
  if (!mainKey) return ''

  const parts: string[] = []
  if (e.ctrlKey || e.metaKey) parts.push('Ctrl')
  if (e.altKey) parts.push('Alt')
  if (e.shiftKey) {
    // 某些符号（如 `+`）在美式键盘本身需要按 Shift；若未单独识别为 Shift+字母，避免误把 Ctrl++ 拆成 Ctrl+Shift+=
    const isImplicitShiftSymbol =
      (e.key === '+' && e.code === 'Equal') || (e.key === '_' && e.code === 'Minus')
    if (!isImplicitShiftSymbol) {
      parts.push('Shift')
    }
  }
  parts.push(mainKey)
  return parts.join('+')
}

/** 校验用户录制的组合键是否合法；返回错误信息，合法时返回 null */
export const validateShortcutCombo = (combo: string): string | null => {
  if (!combo) return '请按下包含修饰键的组合键'

  const parts = combo.split('+')
  const mainKey = parts[parts.length - 1]
  const hasCtrl = parts.includes('Ctrl')
  const hasAlt = parts.includes('Alt')
  const hasShift = parts.includes('Shift')

  // 禁止保留的终端控制信号与导航键，避免破坏远端 Shell 交互
  const forbidden = new Set(['Ctrl+C', 'Ctrl+D', 'Ctrl+Z', 'Tab', 'Escape', 'Enter', 'Space', 'Backspace', 'Delete'])
  if (forbidden.has(combo)) {
    return `${formatShortcutDisplay(combo)} 为终端保留键，不能设为快捷键`
  }

  // 不带 Ctrl/Alt 的单键（含仅 Shift+单字符）会劫持正常打字
  const isFunctionKey = /^F([1-9]|1[0-2])$/.test(mainKey)
  if (!hasCtrl && !hasAlt && !isFunctionKey) {
    return hasShift
      ? '不能只用 Shift + 字符作为快捷键，请结合 Ctrl 或 Alt'
      : '不能将无修饰键的普通按键设为快捷键，请结合 Ctrl 或 Alt'
  }

  // Ctrl+1..9 固定用于标签直达
  if (hasCtrl && !hasAlt && !hasShift && /^[1-9]$/.test(mainKey)) {
    return 'Ctrl + 1~9 固定用于切换第 1~9 个终端标签'
  }

  return null
}

/** 获取某个动作当前的生效快捷键（含默认值回退） */
export const getShortcutCombo = (
  action: ShortcutActionId,
  overrides?: Partial<Record<ShortcutActionId, string>>
): string => {
  const custom = overrides?.[action]
  return typeof custom === 'string' && custom.trim() ? custom.trim() : DEFAULT_SHORTCUTS[action]
}

/** 返回完整快捷键映射表 */
export const getEffectiveShortcuts = (
  overrides?: Partial<Record<ShortcutActionId, string>>
): Record<ShortcutActionId, string> => {
  const result = { ...DEFAULT_SHORTCUTS }
  if (overrides) {
    for (const key of Object.keys(DEFAULT_SHORTCUTS) as ShortcutActionId[]) {
      const val = overrides[key]
      if (typeof val === 'string' && val.trim()) {
        result[key] = val.trim()
      }
    }
  }
  return result
}

/** 判定键盘事件是否命中指定动作 */
export const matchesShortcut = (
  e: KeyboardEvent,
  action: ShortcutActionId,
  overrides?: Partial<Record<ShortcutActionId, string>>
): boolean => {
  const combo = normalizeKeyEvent(e)
  if (!combo) return false

  const target = getShortcutCombo(action, overrides)
  if (combo === target) return true

  // 保留传统终端复制/粘贴习惯键（Ctrl+Insert / Shift+Insert）作为附加兜底
  if (action === 'terminalCopy' && combo === 'Ctrl+Insert') return true
  if (action === 'terminalPaste' && combo === 'Shift+Insert') return true

  // 放大字号兼容按 Shift+=（即 Ctrl+Shift+=）
  if (action === 'fontZoomIn' && target === 'Ctrl+=' && combo === 'Ctrl+Shift+=') return true

  return false
}

/** 检测冲突：返回与 combo 冲突的其它动作 ID，无冲突返回 null */
export const detectShortcutConflict = (
  action: ShortcutActionId,
  combo: string,
  overrides?: Partial<Record<ShortcutActionId, string>>
): ShortcutActionId | null => {
  const map = getEffectiveShortcuts(overrides)
  for (const id of Object.keys(map) as ShortcutActionId[]) {
    if (id === action) continue
    if (map[id] === combo) return id
  }
  return null
}

/** 格式化展示，例如 `Ctrl+Shift+N` -> `Ctrl + Shift + N` */
export const formatShortcutDisplay = (combo: string): string => {
  if (!combo) return '未设置'
  return combo
    .split('+')
    .map(part => (part === '=' ? '+' : part))
    .join(' + ')
}

export const shortcutLabelOf = (action: ShortcutActionId): string =>
  SHORTCUT_META_LIST.find(item => item.id === action)?.label || action
