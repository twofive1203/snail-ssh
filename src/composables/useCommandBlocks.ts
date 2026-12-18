import type { IDecoration, IMarker, Terminal as Xterm } from '@xterm/xterm'

/**
 * 终端命令块交互（OSC 133 精确轨道 + 启发式回退轨道）。
 *
 * 设计边界：
 * - xterm.js 不支持原位隐藏缓冲区中间行，因此主视图仅通过 `registerDecoration`
 *   在行尾/概览尺叠加状态色点与耗时角标，超长输出折叠交由外部大纲抽屉承载；
 * - 未配置 OSC 133 时，仅在非 alt-buffer（排除 vim/htop/less）下基于回车与输出静默
 *   记录命令边界，不伪造退出码；
 * - 每终端最多保留 200 条块元数据，超出时淘汰最早条目并显式 dispose marker/decoration。
 */

const MAX_COMMAND_BLOCKS = 200
const HEURISTIC_IDLE_MS = 1200

export interface CommandBlockSnapshot {
  id: number
  command: string
  startedAt: number
  finishedAt?: number
  durationMs?: number
  exitCode?: number | null
  source: 'osc133' | 'heuristic'
  status: 'running' | 'done'
  line: number
}

interface InternalBlock {
  id: number
  command: string
  startedAt: number
  finishedAt?: number
  durationMs?: number
  exitCode?: number | null
  source: 'osc133' | 'heuristic'
  status: 'running' | 'done'
  startMarker: IMarker
  endMarker?: IMarker
  decoration?: IDecoration
}

export interface CommandBlockController {
  handleOsc133: (data: string) => void
  onHeuristicEnter: (cmdLine: string) => void
  onOutput: () => void
  setEnabled: (enabled: boolean) => void
  getSnapshots: () => CommandBlockSnapshot[]
  extractOutput: (blockId: number) => string
  extractLatestOutput: () => { command: string; output: string } | null
  scrollToBlock: (blockId: number) => boolean
  jumpRelative: (direction: -1 | 1) => CommandBlockSnapshot | null
  dispose: () => void
}

export const formatDurationMs = (ms?: number): string => {
  if (ms === undefined || !Number.isFinite(ms) || ms < 0) return ''
  if (ms < 1000) return `${Math.round(ms)}ms`
  if (ms < 60_000) return `${(ms / 1000).toFixed(ms < 10_000 ? 1 : 0)}s`
  const min = Math.floor(ms / 60_000)
  const sec = Math.floor((ms % 60_000) / 1000)
  return `${min}m${sec}s`
}

export const useCommandBlocks = (
  term: Xterm,
  options: {
    enabled: boolean
    onChange?: () => void
  }
): CommandBlockController => {
  let enabled = options.enabled
  let disposed = false
  let nextId = 1
  let seenOsc133 = false
  let promptStartMarker: IMarker | null = null
  let commandStartMarker: IMarker | null = null
  let lastTypedCommand = ''
  let activeBlock: InternalBlock | null = null
  let heuristicTimer: number | null = null
  const blocks: InternalBlock[] = []

  const isAltBuffer = () => term.buffer.active.type === 'alternate'

  const notify = () => {
    if (!disposed) options.onChange?.()
  }

  const clearHeuristicTimer = () => {
    if (heuristicTimer !== null) {
      window.clearTimeout(heuristicTimer)
      heuristicTimer = null
    }
  }

  const disposeBlock = (block: InternalBlock) => {
    try {
      block.decoration?.dispose()
    } catch {
      // ignore
    }
    try {
      block.startMarker.dispose()
    } catch {
      // ignore
    }
    try {
      block.endMarker?.dispose()
    } catch {
      // ignore
    }
  }

  const enforceLimit = () => {
    while (blocks.length > MAX_COMMAND_BLOCKS) {
      const oldest = blocks.shift()
      if (oldest) {
        if (activeBlock === oldest) activeBlock = null
        disposeBlock(oldest)
      }
    }
  }

  const attachDecoration = (block: InternalBlock) => {
    try {
      block.decoration?.dispose()
    } catch {
      // ignore
    }
    block.decoration = undefined
    if (!enabled || disposed || block.startMarker.isDisposed) return

    const ok = block.exitCode === 0
    const failed = typeof block.exitCode === 'number' && block.exitCode !== 0
    const color = failed ? '#f43f5e' : ok ? '#10b981' : '#38bdf8'

    // xterm 的右锚点实现是 `style.right = x ? px : ''`，x 为 0 会被当成没设置，
    // 角标既没有 left 也没有 right，绝对定位就落在屏幕最左侧。
    // 宽度只有 2 格时，"95ms" / "8.9s" 会被裁成截图里那种残缺数字，并盖住行首。
    const deco = term.registerDecoration({
      marker: block.startMarker,
      anchor: 'right',
      x: 2,
      width: 12,
      height: 1,
      layer: 'top',
      overviewRulerOptions: {
        color,
        position: 'right'
      }
    })
    if (!deco) return

    deco.onRender((el) => {
      // 视口外或 alt-buffer 时，xterm 先把 display 设成 none 再触发 onRender。
      // 这里如果改回 flex，滚出视口的角标会粘在旧的 top 上，叠到别的行。
      if (el.style.display === 'none') return

      const screen = term.element?.querySelector('.xterm-screen') as HTMLElement | null
      if (screen && term.cols > 0 && term.rows > 0) {
        const cellW = screen.clientWidth / term.cols
        const cellH = screen.clientHeight / term.rows
        if (cellW > 0 && cellH > 0) {
          const cells = Math.min(14, Math.max(6, term.cols - 4))
          el.style.left = 'auto'
          el.style.right = `${Math.round(cellW * 2)}px`
          el.style.width = `${Math.round(cellW * cells)}px`
          el.style.height = `${Math.round(cellH)}px`
          el.style.lineHeight = `${Math.round(cellH)}px`
        }
      }

      el.style.pointerEvents = 'none'
      el.style.display = 'flex'
      el.style.alignItems = 'center'
      el.style.justifyContent = 'flex-end'
      el.style.overflow = 'hidden'
      el.style.background = 'transparent'
      const dur = formatDurationMs(block.durationMs)
      const badge = document.createElement('span')
      badge.style.cssText = [
        'display:inline-flex',
        'align-items:center',
        'gap:3px',
        'max-width:100%',
        'height:calc(100% - 2px)',
        'box-sizing:border-box',
        'padding:0 4px',
        'border-radius:999px',
        'font-size:10px',
        'line-height:1',
        'font-family:ui-monospace,monospace',
        'white-space:nowrap',
        'overflow:hidden',
        'opacity:0.92',
        `background:${failed ? 'rgba(244,63,94,0.18)' : ok ? 'rgba(16,185,129,0.16)' : 'rgba(56,189,248,0.14)'}`,
        `color:${failed ? '#fda4af' : ok ? '#6ee7b7' : '#7dd3fc'}`,
        `border:1px solid ${failed ? 'rgba(244,63,94,0.35)' : ok ? 'rgba(16,185,129,0.3)' : 'rgba(56,189,248,0.28)'}`
      ].join(';')
      const dot = document.createElement('span')
      dot.style.cssText = `width:5px;height:5px;border-radius:999px;background:${color};display:inline-block;flex:0 0 auto;`
      badge.appendChild(dot)
      if (failed && typeof block.exitCode === 'number') {
        badge.appendChild(document.createTextNode(`exit ${block.exitCode}`))
      }
      if (dur) {
        badge.appendChild(document.createTextNode(failed ? ` · ${dur}` : dur))
      }
      el.replaceChildren(badge)
    })
    block.decoration = deco
  }

  const readLineText = (absLine: number): string => {
    if (absLine < 0) return ''
    return term.buffer.active.getLine(absLine)?.translateToString(true) ?? ''
  }

  const finishActiveBlock = (exitCode?: number | null) => {
    clearHeuristicTimer()
    if (!activeBlock) return
    const block = activeBlock
    activeBlock = null
    block.status = 'done'
    block.finishedAt = Date.now()
    block.durationMs = Math.max(0, block.finishedAt - block.startedAt)
    if (exitCode !== undefined) block.exitCode = exitCode
    try {
      block.endMarker?.dispose()
      block.endMarker = term.registerMarker(0)
    } catch {
      // ignore
    }
    attachDecoration(block)
    notify()
  }

  const handleOsc133 = (raw: string) => {
    if (disposed || !enabled) return
    seenOsc133 = true
    const parts = raw.split(';')
    const tag = (parts[0] || '').trim()

    if (tag === 'A') {
      // 新提示符开始：收口尚未结束的上一块
      if (activeBlock && activeBlock.source === 'heuristic') {
        finishActiveBlock(undefined)
      }
      try {
        promptStartMarker?.dispose()
        promptStartMarker = term.registerMarker(0)
      } catch {
        // ignore
      }
      return
    }

    if (tag === 'B') {
      try {
        commandStartMarker?.dispose()
        commandStartMarker = term.registerMarker(0)
      } catch {
        // ignore
      }
      return
    }

    if (tag === 'C') {
      clearHeuristicTimer()
      if (activeBlock) finishActiveBlock(undefined)

      let cmdText = lastTypedCommand.trim()
      if (!cmdText && commandStartMarker && !commandStartMarker.isDisposed) {
        const lineStr = readLineText(commandStartMarker.line).trim()
        // 去除常见提示符前缀（如 user@host:~$ ）
        const stripped = lineStr.replace(/^.*?[#$%>]\s+/, '').trim()
        cmdText = stripped || lineStr
      }
      lastTypedCommand = ''

      const marker = term.registerMarker(0)
      if (!marker) return
      const block: InternalBlock = {
        id: nextId++,
        command: cmdText || '(命令)',
        startedAt: Date.now(),
        source: 'osc133',
        status: 'running',
        startMarker: marker
      }
      blocks.push(block)
      activeBlock = block
      enforceLimit()
      notify()
      return
    }

    if (tag === 'D') {
      const codeStr = parts[1]?.trim()
      const parsed = codeStr !== undefined && codeStr !== '' && /^-?\d+$/.test(codeStr)
        ? Number(codeStr)
        : null
      finishActiveBlock(parsed)
    }
  }

  const scheduleHeuristicClose = () => {
    clearHeuristicTimer()
    if (!activeBlock || activeBlock.source !== 'heuristic') return
    heuristicTimer = window.setTimeout(() => {
      heuristicTimer = null
      if (activeBlock && activeBlock.source === 'heuristic') {
        finishActiveBlock(undefined)
      }
    }, HEURISTIC_IDLE_MS)
  }

  const onHeuristicEnter = (cmdLine: string) => {
    if (disposed) return
    const trimmed = cmdLine.trim()
    if (trimmed) lastTypedCommand = trimmed
    if (!enabled || seenOsc133 || isAltBuffer()) return

    // 先收口上一条未闭合的启发式命令块
    if (activeBlock && activeBlock.source === 'heuristic') {
      finishActiveBlock(undefined)
    }
    if (!trimmed) return

    const marker = term.registerMarker(0)
    if (!marker) return
    const block: InternalBlock = {
      id: nextId++,
      command: trimmed,
      startedAt: Date.now(),
      source: 'heuristic',
      status: 'running',
      startMarker: marker
    }
    blocks.push(block)
    activeBlock = block
    enforceLimit()
    attachDecoration(block)
    scheduleHeuristicClose()
    notify()
  }

  const onOutput = () => {
    if (disposed || !enabled) return
    if (activeBlock && activeBlock.source === 'heuristic') {
      if (isAltBuffer()) {
        // 进入 vim / htop / less 等全屏交互程序：不误把全屏刷屏记成普通命令输出
        clearHeuristicTimer()
        return
      }
      scheduleHeuristicClose()
    }
  }

  const setEnabled = (next: boolean) => {
    if (enabled === next) return
    enabled = next
    if (!enabled) {
      clearHeuristicTimer()
      for (const b of blocks) {
        try {
          b.decoration?.dispose()
        } catch {
          // ignore
        }
        b.decoration = undefined
      }
    } else {
      for (const b of blocks) {
        if (!b.startMarker.isDisposed) attachDecoration(b)
      }
    }
    notify()
  }

  const getSnapshots = (): CommandBlockSnapshot[] => {
    return blocks
      .filter(b => !b.startMarker.isDisposed && b.startMarker.line >= 0)
      .map(b => ({
        id: b.id,
        command: b.command,
        startedAt: b.startedAt,
        finishedAt: b.finishedAt,
        durationMs: b.durationMs,
        exitCode: b.exitCode,
        source: b.source,
        status: b.status,
        line: b.startMarker.line
      }))
  }

  const extractOutput = (blockId: number): string => {
    const block = blocks.find(b => b.id === blockId)
    if (!block || block.startMarker.isDisposed) return ''
    const startLine = block.startMarker.line
    if (startLine < 0) return ''

    const buf = term.buffer.active
    const currentCursorAbs = buf.baseY + buf.cursorY
    const endLine =
      block.endMarker && !block.endMarker.isDisposed && block.endMarker.line >= startLine
        ? block.endMarker.line
        : currentCursorAbs

    const outLines: string[] = []
    // 跳过命令输入行本身（启发式通常在命令行，OSC 133 C 在命令后一行或同行）
    const firstOutputLine = block.source === 'heuristic' ? startLine + 1 : startLine
    for (let i = firstOutputLine; i <= endLine; i++) {
      const line = buf.getLine(i)
      if (!line) continue
      const text = line.translateToString(true)
      if (i === firstOutputLine && text.trim() === block.command.trim()) continue
      outLines.push(text)
    }

    // 去掉末尾空白行与常见 shell 提示符行
    while (outLines.length > 0 && outLines[outLines.length - 1].trim() === '') {
      outLines.pop()
    }
    if (outLines.length > 0) {
      const last = outLines[outLines.length - 1].trim()
      if (/^[\w.-]+@[\w.-]+:.*[#$%>]\s*$/.test(last) || /^\[[^\]\n]+\][#$%>]\s*$/.test(last)) {
        outLines.pop()
      }
    }
    return outLines.join('\n')
  }

  const extractLatestOutput = (): { command: string; output: string } | null => {
    for (let i = blocks.length - 1; i >= 0; i--) {
      const b = blocks[i]
      if (!b.startMarker.isDisposed && b.startMarker.line >= 0) {
        return { command: b.command, output: extractOutput(b.id) }
      }
    }
    return null
  }

  const scrollToBlock = (blockId: number): boolean => {
    const block = blocks.find(b => b.id === blockId)
    if (!block || block.startMarker.isDisposed || block.startMarker.line < 0) return false
    term.scrollToLine(Math.max(0, block.startMarker.line - 1))
    term.focus()
    return true
  }

  const jumpRelative = (direction: -1 | 1): CommandBlockSnapshot | null => {
    const snaps = getSnapshots()
    if (snaps.length === 0) return null
    const anchor = term.buffer.active.viewportY
    let target: CommandBlockSnapshot | undefined
    if (direction < 0) {
      for (const s of snaps) {
        if (s.line < anchor) target = s
      }
      if (!target) target = snaps[snaps.length - 1]
    } else {
      target = snaps.find(s => s.line > anchor + 1) ?? snaps[0]
    }
    term.scrollToLine(Math.max(0, target.line - 1))
    term.focus()
    return target
  }

  const dispose = () => {
    disposed = true
    clearHeuristicTimer()
    try {
      promptStartMarker?.dispose()
      commandStartMarker?.dispose()
    } catch {
      // ignore
    }
    promptStartMarker = null
    commandStartMarker = null
    for (const b of blocks) disposeBlock(b)
    blocks.length = 0
    activeBlock = null
  }

  return {
    handleOsc133,
    onHeuristicEnter,
    onOutput,
    setEnabled,
    getSnapshots,
    extractOutput,
    extractLatestOutput,
    scrollToBlock,
    jumpRelative,
    dispose
  }
}

/** 供设置中心一键复制的 Bash / Zsh OSC 133 集成脚本（不自动注入远端，保持生产环境洁净） */
export const BASH_OSC133_SNIPPET = `# SnailSSH OSC 133 命令块集成 (写入 ~/.bashrc)
__snail_preexec() { printf '\\e]133;C\\a'; }
__snail_precmd() {
  local rc=$?
  printf '\\e]133;D;%s\\a\\e]133;A\\a' "$rc"
}
trap '__snail_preexec' DEBUG
PROMPT_COMMAND="__snail_precmd\${PROMPT_COMMAND:+;\$PROMPT_COMMAND}"
PS1="\\[\x1b]133;B\x07\\]\${PS1}"`

export const ZSH_OSC133_SNIPPET = `# SnailSSH OSC 133 命令块集成 (写入 ~/.zshrc)
__snail_precmd() { printf '\\e]133;D;%s\\a\\e]133;A\\a' "$?"; }
__snail_preexec() { printf '\\e]133;C\\a'; }
autoload -Uz add-zsh-hook
add-zsh-hook precmd __snail_precmd
add-zsh-hook preexec __snail_preexec
PROMPT="%{\\e]133;B\\a%}\${PROMPT}"`
