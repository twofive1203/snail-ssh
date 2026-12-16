<template>
  <div
    v-if="open"
    data-snail-modal="log-viewer"
    class="fixed inset-0 bg-black/80 backdrop-blur-sm z-50 flex items-center justify-center p-5 transition-opacity"
  >
    <div
      class="w-full max-w-6xl h-[88vh] bg-surface-sidebar border border-surface-border rounded-2xl shadow-2xl flex flex-col overflow-hidden"
      @click.stop
    >
      <!-- 顶栏：文件信息与流式控制 -->
      <div class="px-4 py-2.5 border-b border-surface-border flex flex-wrap items-center justify-between gap-2 bg-surface-card/50 shrink-0">
        <div class="flex items-center gap-2.5 min-w-0 flex-1">
          <ScrollText class="w-4 h-4 text-cyan-400 shrink-0" />
          <div class="min-w-0">
            <div class="flex items-center gap-2">
              <span class="text-xs font-bold text-white font-mono truncate" :title="filePath">{{ filePath }}</span>
              <span class="text-[10px] px-1.5 py-0.2 rounded bg-cyan-500/15 text-cyan-300 border border-cyan-500/30 shrink-0">
                流式大日志预览
              </span>
              <span
                v-if="tailing"
                class="flex items-center gap-1 text-[10px] px-1.5 py-0.2 rounded bg-emerald-500/15 text-emerald-300 border border-emerald-500/30 shrink-0"
              >
                <span class="w-1.5 h-1.5 rounded-full bg-emerald-400 animate-pulse"></span>
                Tail 追踪中
              </span>
            </div>
            <div class="text-[10px] font-mono text-slate-400 flex items-center gap-2.5 mt-0.5">
              <span>总大小: {{ formatBytes(fileSize) }}</span>
              <span>展示区间: {{ formatBytes(startOffset) }} ~ {{ formatBytes(endOffset) }}</span>
              <span>当前 {{ lines.length }} 行<template v-if="trimmedOldLines > 0">（已自动淘汰 {{ trimmedOldLines }} 旧行）</template></span>
            </div>
          </div>
        </div>

        <div class="flex items-center gap-1.5 shrink-0 flex-wrap">
          <button
            @click="loadEarlierChunk"
            :disabled="loading || startOffset <= 0"
            class="flex items-center gap-1 px-2.5 py-1 rounded-lg bg-surface-card hover:bg-surface-elevated border border-surface-border text-[11px] text-slate-200 disabled:opacity-40 disabled:cursor-not-allowed transition-colors"
            title="向上加载更早 256KB 日志"
          >
            <ArrowUp class="w-3 h-3" />
            <span>更早 (+256KB)</span>
          </button>
          <button
            @click="loadFromHead"
            :disabled="loading || startOffset <= 0"
            class="px-2.5 py-1 rounded-lg bg-surface-card hover:bg-surface-elevated border border-surface-border text-[11px] text-slate-300 hover:text-white disabled:opacity-40 disabled:cursor-not-allowed transition-colors"
            title="从文件开头 (offset 0) 读取前 256KB"
          >
            文件开头
          </button>
          <button
            @click="toggleTail"
            :disabled="loading || !sessionId"
            class="flex items-center gap-1 px-2.5 py-1 rounded-lg border text-[11px] font-medium transition-colors disabled:opacity-40"
            :class="tailing
              ? 'bg-emerald-500/20 text-emerald-300 border-emerald-500/40 hover:bg-emerald-500/30'
              : 'bg-surface-card hover:bg-surface-elevated text-slate-200 border-surface-border'"
            title="使用 SFTP 增量轮询实时追踪日志追加（不残留远端 tail 进程）"
          >
            <Radio class="w-3 h-3" />
            <span>{{ tailing ? '停止追踪' : '实时追踪 Tail' }}</span>
          </button>
          <label class="flex items-center gap-1 px-2 py-1 rounded-lg bg-surface-card border border-surface-border text-[11px] text-slate-300 cursor-pointer select-none">
            <input v-model="autoScroll" type="checkbox" class="accent-emerald-500" />
            <span>自动滚底</span>
          </label>
          <button
            @click="handleDownloadFull"
            class="p-1.5 rounded-lg bg-surface-card hover:bg-surface-elevated border border-surface-border text-cyan-400 hover:text-cyan-300 transition-colors"
            title="下载完整文件到本地"
          >
            <Download class="w-3.5 h-3.5" />
          </button>
          <button
            @click="clearView"
            class="p-1.5 rounded-lg bg-surface-card hover:bg-surface-elevated border border-surface-border text-slate-400 hover:text-white transition-colors"
            title="清空当前视图（不修改远端文件）"
          >
            <Eraser class="w-3.5 h-3.5" />
          </button>
          <button
            @click="$emit('close')"
            class="p-1.5 rounded-lg hover:bg-surface-elevated text-slate-400 hover:text-white transition-colors"
            title="关闭 (Esc)"
          >
            <X class="w-4 h-4" />
          </button>
        </div>
      </div>

      <!-- 本地搜索过滤条 -->
      <div class="px-4 py-2 border-b border-surface-border/70 bg-surface-base/70 flex flex-wrap items-center gap-2.5 text-xs shrink-0">
        <div class="flex items-center gap-2 bg-surface-card border border-surface-border rounded-lg px-2.5 py-1 flex-1 min-w-[200px] max-w-md">
          <Search class="w-3.5 h-3.5 text-slate-500 shrink-0" />
          <input
            v-model="filterQuery"
            type="text"
            spellcheck="false"
            placeholder="过滤或高亮关键字..."
            class="flex-1 bg-transparent text-xs font-mono text-white placeholder:text-slate-500 outline-none"
          />
          <button
            v-if="filterQuery"
            @click="filterQuery = ''"
            class="text-slate-500 hover:text-white"
          >
            <X class="w-3 h-3" />
          </button>
        </div>

        <label class="flex items-center gap-1.5 text-[11px] text-slate-300 cursor-pointer select-none">
          <input v-model="onlyMatches" type="checkbox" class="accent-emerald-500" />
          <span>仅看匹配行</span>
        </label>
        <label class="flex items-center gap-1.5 text-[11px] text-slate-300 cursor-pointer select-none">
          <input v-model="ignoreCase" type="checkbox" class="accent-emerald-500" />
          <span>忽略大小写</span>
        </label>
        <span v-if="filterQuery.trim()" class="text-[11px] font-mono text-amber-300">
          命中 {{ matchedCount }} 行
        </span>
        <span v-if="rotatedNotice" class="ml-auto text-[11px] text-amber-300 bg-amber-500/10 border border-amber-500/30 px-2 py-0.5 rounded">
          {{ rotatedNotice }}
        </span>
      </div>

      <!-- 日志主体内容 -->
      <div
        ref="viewportRef"
        class="flex-1 overflow-y-auto custom-scrollbar bg-[#0a0d14] font-mono text-xs leading-5 p-3 select-text"
      >
        <div v-if="loading && lines.length === 0" class="h-full flex items-center justify-center text-slate-400 gap-2">
          <RefreshCw class="w-4 h-4 animate-spin text-cyan-400" />
          <span>正在加载日志尾部 256KB...</span>
        </div>
        <div v-else-if="loadError" class="h-full flex items-center justify-center text-rose-300 px-6 text-center">
          {{ loadError }}
        </div>
        <div v-else-if="displayedLines.length === 0" class="h-full flex items-center justify-center text-slate-500">
          {{ lines.length === 0 ? '文件内容为空' : '当前过滤条件下没有匹配的日志行' }}
        </div>
        <div v-else class="space-y-0">
          <div
            v-if="truncatedHead"
            class="mb-2 px-3 py-1.5 rounded bg-surface-card/60 border border-surface-border text-[11px] text-slate-400 flex items-center justify-between"
          >
            <span>上方还有 {{ formatBytes(startOffset) }} 更早日志未加载</span>
            <button
              @click="loadEarlierChunk"
              :disabled="loading"
              class="text-cyan-400 hover:text-cyan-300 underline disabled:opacity-40"
            >
              点击向上加载 +256KB
            </button>
          </div>
          <div
            v-for="row in displayedLines"
            :key="row.idx"
            class="flex hover:bg-white/[0.03] px-1 rounded-sm"
            :class="row.levelClass"
          >
            <span class="w-14 shrink-0 text-right pr-3 text-[10px] text-slate-600 select-none">{{ row.idx + 1 }}</span>
            <span class="whitespace-pre-wrap break-all flex-1">
              <template v-for="(seg, sIdx) in row.segments" :key="sIdx">
                <mark v-if="seg.hit" class="bg-amber-400/35 text-amber-100 rounded px-0.5">{{ seg.text }}</mark>
                <template v-else>{{ seg.text }}</template>
              </template>
            </span>
          </div>
        </div>
      </div>

      <!-- 底栏 -->
      <div class="h-7 px-4 border-t border-surface-border bg-surface-card/40 flex items-center justify-between text-[10px] font-mono text-slate-500 shrink-0">
        <span>只读流式视图 · 上限保留 {{ MAX_LINES.toLocaleString() }} 行防止长时追踪内存膨胀</span>
        <span>Esc 关闭</span>
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
import { ref, computed, watch, nextTick, onMounted, onBeforeUnmount } from 'vue'
import { ScrollText, ArrowUp, Radio, Download, Eraser, X, Search, RefreshCw } from 'lucide-vue-next'
import type { UnlistenFn } from '@tauri-apps/api/event'
import {
  sftpReadFileTailApi,
  sftpReadFileChunkApi,
  sftpStartLogTailApi,
  sftpStopLogTailApi,
  onSftpLogTail
} from '@/api/tauri'
import { dialogState } from '@/composables/useDialog'

const MAX_LINES = 20_000
const CHUNK_SIZE = 256 * 1024

const props = defineProps<{
  open: boolean
  filePath: string
  sessionId?: string
}>()

const emit = defineEmits<{
  (e: 'close'): void
  (e: 'download-file', path: string): void
  (e: 'toast', msg: string, type: 'info' | 'success' | 'warning' | 'error'): void
}>()

const loading = ref(false)
const loadError = ref('')
const lines = ref<string[]>([])
const startOffset = ref(0)
const endOffset = ref(0)
const fileSize = ref(0)
const truncatedHead = ref(false)
const trimmedOldLines = ref(0)

const tailing = ref(false)
const autoScroll = ref(true)
const rotatedNotice = ref('')
const filterQuery = ref('')
const onlyMatches = ref(false)
const ignoreCase = ref(true)

const viewportRef = ref<HTMLElement | null>(null)
let activeTailId: string | null = null
let tailUnlisten: UnlistenFn | null = null
let partialTailLine = ''
let loadSeq = 0

const formatBytes = (bytes: number) => {
  if (!bytes) return '0 B'
  if (bytes < 1024) return `${bytes} B`
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`
  if (bytes < 1024 * 1024 * 1024) return `${(bytes / 1024 / 1024).toFixed(1)} MB`
  return `${(bytes / 1024 / 1024 / 1024).toFixed(2)} GB`
}

const scrollToBottom = () => {
  nextTick(() => {
    const el = viewportRef.value
    if (el) el.scrollTop = el.scrollHeight
  })
}

const detectLevelClass = (line: string): string => {
  if (/\b(ERROR|FATAL|CRITICAL|PANIC|EXCEPTION)\b/i.test(line)) return 'text-rose-300'
  if (/\b(WARN|WARNING)\b/i.test(line)) return 'text-amber-300'
  if (/\b(INFO)\b/i.test(line)) return 'text-sky-200'
  return 'text-slate-300'
}

const splitHighlights = (line: string, needle: string, ci: boolean): Array<{ text: string; hit: boolean }> => {
  if (!needle) return [{ text: line, hit: false }]
  const hay = ci ? line.toLowerCase() : line
  const q = ci ? needle.toLowerCase() : needle
  const segs: Array<{ text: string; hit: boolean }> = []
  let pos = 0
  let idx = hay.indexOf(q, pos)
  while (idx >= 0) {
    if (idx > pos) segs.push({ text: line.slice(pos, idx), hit: false })
    segs.push({ text: line.slice(idx, idx + needle.length), hit: true })
    pos = idx + needle.length
    idx = hay.indexOf(q, pos)
  }
  if (pos < line.length) segs.push({ text: line.slice(pos), hit: false })
  return segs
}

const matchedCount = computed(() => {
  const q = filterQuery.value.trim()
  if (!q) return 0
  const ci = ignoreCase.value
  const needle = ci ? q.toLowerCase() : q
  let count = 0
  for (const line of lines.value) {
    const hay = ci ? line.toLowerCase() : line
    if (hay.includes(needle)) count++
  }
  return count
})

const displayedLines = computed(() => {
  const q = filterQuery.value.trim()
  const ci = ignoreCase.value
  const needle = ci ? q.toLowerCase() : q
  const out: Array<{ idx: number; levelClass: string; segments: Array<{ text: string; hit: boolean }> }> = []

  for (let i = 0; i < lines.value.length; i++) {
    const text = lines.value[i]
    const hit = q ? (ci ? text.toLowerCase() : text).includes(needle) : true
    if (onlyMatches.value && q && !hit) continue
    out.push({
      idx: i,
      levelClass: detectLevelClass(text),
      segments: hit && q ? splitHighlights(text, q, ci) : [{ text, hit: false }]
    })
  }
  return out
})

const applyLinesFromText = (text: string) => {
  if (!text) {
    lines.value = []
    partialTailLine = ''
    return
  }
  const endsWithNl = text.endsWith('\n')
  const parts = text.replace(/\r\n/g, '\n').split('\n')
  if (endsWithNl) {
    parts.pop()
    partialTailLine = ''
  } else {
    partialTailLine = parts.pop() || ''
  }
  const next = partialTailLine ? [...parts, partialTailLine] : parts
  if (next.length > MAX_LINES) {
    trimmedOldLines.value += next.length - MAX_LINES
    lines.value = next.slice(next.length - MAX_LINES)
  } else {
    lines.value = next
  }
}

const appendChunkText = (chunk: string) => {
  if (!chunk) return
  const combined = partialTailLine + chunk.replace(/\r\n/g, '\n')
  const hadPartial = partialTailLine.length > 0
  const endsWithNl = combined.endsWith('\n')
  const parts = combined.split('\n')
  if (endsWithNl) {
    parts.pop()
    partialTailLine = ''
  } else {
    partialTailLine = parts.pop() || ''
  }

  const next = lines.value.slice()
  if (hadPartial && next.length > 0) next.pop()
  for (const p of parts) next.push(p)
  if (partialTailLine) next.push(partialTailLine)

  if (next.length > MAX_LINES) {
    const excess = next.length - MAX_LINES
    trimmedOldLines.value += excess
    lines.value = next.slice(excess)
  } else {
    lines.value = next
  }
  if (autoScroll.value) scrollToBottom()
}

const stopTail = async () => {
  tailing.value = false
  if (tailUnlisten) {
    const fn = tailUnlisten
    tailUnlisten = null
    fn()
  }
  if (activeTailId) {
    const id = activeTailId
    activeTailId = null
    await sftpStopLogTailApi(id).catch(() => {})
  }
}

const loadTail = async () => {
  const seq = ++loadSeq
  await stopTail()
  loading.value = true
  loadError.value = ''
  rotatedNotice.value = ''
  trimmedOldLines.value = 0

  if (!props.sessionId) {
    loading.value = false
    loadError.value = '当前会话未连接，无法读取日志文件'
    return
  }

  try {
    const res = await sftpReadFileTailApi(props.sessionId, props.filePath, CHUNK_SIZE)
    if (seq !== loadSeq || !props.open) return
    startOffset.value = res.startOffset
    endOffset.value = res.endOffset
    fileSize.value = res.fileSize
    truncatedHead.value = res.truncatedHead
    applyLinesFromText(res.content)
    loading.value = false
    scrollToBottom()
  } catch (err: any) {
    if (seq !== loadSeq) return
    loading.value = false
    loadError.value = `读取日志失败: ${err?.message || err}`
    emit('toast', loadError.value, 'error')
  }
}

const loadEarlierChunk = async () => {
  if (!props.sessionId || loading.value || startOffset.value <= 0) return
  loading.value = true
  const prevHeight = viewportRef.value?.scrollHeight || 0
  const prevTop = viewportRef.value?.scrollTop || 0
  const targetStart = Math.max(0, startOffset.value - CHUNK_SIZE)
  const targetLen = startOffset.value - targetStart
  try {
    const res = await sftpReadFileChunkApi(props.sessionId, props.filePath, targetStart, targetLen)
    const olderParts = res.content.replace(/\r\n/g, '\n').split('\n')
    if (olderParts.length > 0 && olderParts[olderParts.length - 1] === '') olderParts.pop()
    const merged = [...olderParts, ...lines.value]
    if (merged.length > MAX_LINES) {
      lines.value = merged.slice(0, MAX_LINES)
    } else {
      lines.value = merged
    }
    startOffset.value = res.startOffset
    fileSize.value = Math.max(fileSize.value, res.fileSize)
    truncatedHead.value = res.truncatedHead
    nextTick(() => {
      const el = viewportRef.value
      if (el) el.scrollTop = prevTop + (el.scrollHeight - prevHeight)
    })
  } catch (err: any) {
    emit('toast', `加载更早日志失败: ${err?.message || err}`, 'error')
  } finally {
    loading.value = false
  }
}

const loadFromHead = async () => {
  if (!props.sessionId || loading.value) return
  await stopTail()
  loading.value = true
  rotatedNotice.value = ''
  trimmedOldLines.value = 0
  try {
    const res = await sftpReadFileChunkApi(props.sessionId, props.filePath, 0, CHUNK_SIZE)
    startOffset.value = res.startOffset
    endOffset.value = res.endOffset
    fileSize.value = res.fileSize
    truncatedHead.value = false
    applyLinesFromText(res.content)
    nextTick(() => {
      if (viewportRef.value) viewportRef.value.scrollTop = 0
    })
  } catch (err: any) {
    emit('toast', `加载文件开头失败: ${err?.message || err}`, 'error')
  } finally {
    loading.value = false
  }
}

const toggleTail = async () => {
  if (tailing.value) {
    await stopTail()
    return
  }
  if (!props.sessionId) return
  rotatedNotice.value = ''
  try {
    const tailId = await sftpStartLogTailApi(props.sessionId, props.filePath, endOffset.value)
    activeTailId = tailId
    tailing.value = true
    tailUnlisten = await onSftpLogTail(tailId, (payload) => {
      if (activeTailId !== tailId) return
      if (payload.error) {
        emit('toast', `实时追踪中断: ${payload.error}`, 'warning')
        void stopTail()
        return
      }
      if (payload.rotated) {
        rotatedNotice.value = '文件已滚动或清空，已从头继续追踪'
        emit('toast', rotatedNotice.value, 'info')
        lines.value = []
        partialTailLine = ''
        startOffset.value = 0
        truncatedHead.value = false
      }
      endOffset.value = payload.newOffset
      fileSize.value = payload.fileSize
      if (payload.chunk) {
        appendChunkText(payload.chunk)
      }
    })
  } catch (err: any) {
    emit('toast', `启动实时追踪失败: ${err?.message || err}`, 'error')
    await stopTail()
  }
}

const clearView = () => {
  lines.value = []
  partialTailLine = ''
  trimmedOldLines.value = 0
}

const handleDownloadFull = () => {
  emit('download-file', props.filePath)
}

watch(
  () => [props.open, props.filePath, props.sessionId] as const,
  ([open]) => {
    if (!open) {
      loadSeq++
      void stopTail()
      return
    }
    void loadTail()
  }
)

const onKeydown = (e: KeyboardEvent) => {
  if (!props.open || dialogState.open) return
  if (e.key === 'Escape') {
    e.preventDefault()
    emit('close')
  }
}

onMounted(() => window.addEventListener('keydown', onKeydown))
onBeforeUnmount(() => {
  loadSeq++
  void stopTail()
  window.removeEventListener('keydown', onKeydown)
})
</script>
