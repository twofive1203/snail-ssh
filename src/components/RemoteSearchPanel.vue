<template>
  <div class="border-b border-surface-border bg-surface-card/60 px-3 py-2 space-y-2 shrink-0">
    <div class="flex items-center justify-between gap-2">
      <div class="flex items-center gap-1.5 text-[11px] font-medium text-cyan-300">
        <Search class="w-3.5 h-3.5" />
        <span>远端递归搜索</span>
        <span class="text-[10px] font-mono text-slate-500 truncate max-w-[200px]" :title="baseDir">({{ baseDir }})</span>
      </div>
      <button
        @click="$emit('close')"
        class="p-0.5 rounded hover:bg-surface-elevated text-slate-400 hover:text-white transition-colors"
        title="收起远端搜索"
      >
        <X class="w-3.5 h-3.5" />
      </button>
    </div>

    <form @submit.prevent="runSearch" class="flex flex-wrap items-center gap-1.5">
      <div class="flex rounded-md border border-surface-border overflow-hidden text-[10px] shrink-0">
        <button
          type="button"
          @click="mode = 'name'"
          class="px-2 py-1 transition-colors"
          :class="mode === 'name' ? 'bg-brand-500/20 text-emerald-300 font-medium' : 'bg-surface-card text-slate-400 hover:text-white'"
        >
          搜文件名
        </button>
        <button
          type="button"
          @click="mode = 'content'"
          class="px-2 py-1 transition-colors border-l border-surface-border"
          :class="mode === 'content' ? 'bg-brand-500/20 text-emerald-300 font-medium' : 'bg-surface-card text-slate-400 hover:text-white'"
        >
          搜内容
        </button>
      </div>

      <input
        ref="queryInputRef"
        v-model="query"
        type="text"
        spellcheck="false"
        :placeholder="mode === 'name' ? '文件名关键字（回车搜索）' : '文件内容关键字（回车搜索）'"
        class="flex-1 min-w-[140px] bg-surface-base border border-surface-border rounded-md px-2.5 py-1 text-xs font-mono text-white placeholder:text-slate-500 focus:outline-none focus:border-brand-500"
      />

      <button
        type="button"
        @click="caseSensitive = !caseSensitive"
        class="px-1.5 py-1 rounded border text-[10px] font-mono transition-colors shrink-0"
        :class="caseSensitive ? 'bg-brand-500/20 text-brand-300 border-brand-500/40' : 'bg-surface-card text-slate-400 border-surface-border hover:text-white'"
        title="区分大小写"
      >
        Aa
      </button>
      <button
        type="button"
        @click="includeHidden = !includeHidden"
        class="px-1.5 py-1 rounded border text-[10px] font-mono transition-colors shrink-0"
        :class="includeHidden ? 'bg-brand-500/20 text-brand-300 border-brand-500/40' : 'bg-surface-card text-slate-400 border-surface-border hover:text-white'"
        title="包含隐藏文件"
      >
        .*
      </button>

      <button
        type="submit"
        :disabled="searching || !query.trim() || !sessionId"
        class="px-2.5 py-1 rounded-md bg-brand-500 hover:bg-brand-600 text-slate-950 font-semibold text-[11px] disabled:opacity-40 transition-colors shrink-0"
      >
        {{ searching ? '搜索中…' : '搜索' }}
      </button>
    </form>

    <!-- 搜索结果区 -->
    <div v-if="searched || searching" class="space-y-1">
      <div class="flex items-center justify-between text-[10px] font-mono text-slate-500">
        <span v-if="searching" class="text-brand-400 flex items-center gap-1">
          <RefreshCw class="w-3 h-3 animate-spin" />
          正在远端执行搜索（最长 15s）...
        </span>
        <span v-else>
          共 {{ results.length }} 条命中（引擎: {{ engine }}）
          <span v-if="truncated" class="text-amber-400 ml-1">· 结果已截断（超过上限 200 条）</span>
        </span>
        <button v-if="results.length > 0 && !searching" @click="clearResults" class="hover:text-white">清空</button>
      </div>

      <div
        v-if="!searching && results.length > 0"
        class="max-h-56 overflow-y-auto custom-scrollbar rounded-lg border border-surface-border bg-surface-base/90 divide-y divide-surface-border/40"
      >
        <div
          v-for="(item, idx) in results"
          :key="`${item.path}:${item.lineNumber ?? ''}:${idx}`"
          class="px-2.5 py-1.5 hover:bg-surface-card/70 transition-colors group"
        >
          <div class="flex items-center justify-between gap-2">
            <button
              type="button"
              @click="handlePrimaryClick(item)"
              class="flex items-center gap-1.5 min-w-0 text-left flex-1"
              :title="item.path"
            >
              <component :is="item.isDir ? Folder : FileText" class="w-3.5 h-3.5 shrink-0" :class="item.isDir ? 'text-amber-400' : 'text-cyan-400'" />
              <span class="text-[11px] font-mono text-slate-200 truncate">{{ item.path }}</span>
              <span v-if="item.lineNumber" class="text-[10px] font-mono text-amber-300 shrink-0">:{{ item.lineNumber }}</span>
            </button>
            <div class="flex items-center gap-1 shrink-0 opacity-80 group-hover:opacity-100">
              <button
                type="button"
                @click="$emit('navigate', item.isDir ? item.path : parentDirOf(item.path))"
                class="px-1.5 py-0.5 rounded bg-surface-card hover:bg-surface-elevated border border-surface-border text-[10px] text-slate-300 hover:text-white"
                title="定位目录"
              >
                定位
              </button>
              <button
                v-if="!item.isDir"
                type="button"
                @click="$emit('edit-file', item.path, item.lineNumber)"
                class="px-1.5 py-0.5 rounded bg-surface-card hover:bg-surface-elevated border border-surface-border text-[10px] text-emerald-300 hover:text-emerald-200"
                title="在内置编辑器打开"
              >
                编辑
              </button>
              <button
                v-if="!item.isDir"
                type="button"
                @click="$emit('tail-file', item.path)"
                class="px-1.5 py-0.5 rounded bg-surface-card hover:bg-surface-elevated border border-surface-border text-[10px] text-cyan-300 hover:text-cyan-200"
                title="流式预览 / Tail"
              >
                日志预览
              </button>
            </div>
          </div>
          <p v-if="item.linePreview" class="mt-0.5 pl-5 text-[10px] font-mono text-slate-400 truncate">
            {{ item.linePreview }}
          </p>
        </div>
      </div>

      <div v-else-if="!searching && searched && results.length === 0" class="py-3 text-center text-[11px] text-slate-500">
        未找到匹配结果
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
import { ref, onMounted, nextTick } from 'vue'
import { Search, X, Folder, FileText, RefreshCw } from 'lucide-vue-next'
import type { RemoteSearchMatch } from '@/types'
import { sftpSearchFilesApi } from '@/api/tauri'

const props = defineProps<{
  sessionId?: string
  baseDir: string
}>()

const emit = defineEmits<{
  (e: 'close'): void
  (e: 'navigate', dir: string): void
  (e: 'edit-file', path: string, lineNumber?: number): void
  (e: 'tail-file', path: string): void
  (e: 'toast', msg: string, type: 'info' | 'success' | 'warning' | 'error'): void
}>()

const mode = ref<'name' | 'content'>('name')
const query = ref('')
const caseSensitive = ref(false)
const includeHidden = ref(false)
const searching = ref(false)
const searched = ref(false)
const results = ref<RemoteSearchMatch[]>([])
const truncated = ref(false)
const engine = ref<'find' | 'rg' | 'grep'>('find')
const queryInputRef = ref<HTMLInputElement | null>(null)

const parentDirOf = (p: string): string => {
  const clean = p.replace(/\/+$/, '')
  const idx = clean.lastIndexOf('/')
  return idx <= 0 ? '/' : clean.slice(0, idx)
}

const runSearch = async () => {
  const q = query.value.trim()
  if (!q || !props.sessionId || searching.value) return
  searching.value = true
  searched.value = true
  try {
    const res = await sftpSearchFilesApi(
      props.sessionId,
      props.baseDir || '/',
      q,
      mode.value,
      caseSensitive.value,
      includeHidden.value,
      200
    )
    results.value = res.items
    truncated.value = res.truncated
    engine.value = res.engine
  } catch (err: any) {
    emit('toast', `远端搜索失败: ${err?.message || err}`, 'error')
  } finally {
    searching.value = false
  }
}

const handlePrimaryClick = (item: RemoteSearchMatch) => {
  if (item.isDir) {
    emit('navigate', item.path)
  } else {
    emit('edit-file', item.path, item.lineNumber)
  }
}

const clearResults = () => {
  results.value = []
  searched.value = false
  truncated.value = false
}

onMounted(() => {
  nextTick(() => queryInputRef.value?.focus())
})
</script>
