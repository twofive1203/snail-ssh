<template>
  <div
    v-if="open && snippet"
    data-snail-modal="snippet-param"
    class="fixed inset-0 bg-black/70 backdrop-blur-sm z-50 flex items-center justify-center p-4"
    @click="$emit('close')"
  >
    <div
      class="w-full max-w-lg bg-surface-sidebar border border-surface-border rounded-2xl shadow-2xl overflow-hidden flex flex-col"
      @click.stop
    >
      <!-- 顶栏 -->
      <div class="px-5 py-3.5 border-b border-surface-border flex items-center justify-between bg-surface-card/30">
        <div class="flex items-center gap-2.5 min-w-0">
          <div class="w-8 h-8 rounded-lg bg-amber-500/10 border border-amber-500/20 flex items-center justify-center text-amber-400 shrink-0">
            <Zap class="w-4 h-4" />
          </div>
          <div class="min-w-0">
            <h3 class="text-sm font-bold text-white truncate">{{ snippet.label }}</h3>
            <p class="text-[11px] text-surface-subtle truncate">
              {{ snippet.description || '填写参数后发送到终端或填入命令输入框' }}
            </p>
          </div>
        </div>
        <button
          @click="$emit('close')"
          class="p-1.5 rounded-lg hover:bg-surface-elevated text-slate-400 hover:text-white transition-colors"
        >
          <X class="w-4 h-4" />
        </button>
      </div>

      <!-- 参数表单 -->
      <form @submit.prevent="handleSend" class="p-5 space-y-4">
        <div class="space-y-3 max-h-60 overflow-y-auto custom-scrollbar pr-1">
          <div v-for="(param, idx) in params" :key="param.name" class="space-y-1">
            <label class="text-xs font-medium text-slate-300 flex items-center justify-between">
              <span class="font-mono">{{ param.name }}</span>
              <span v-if="param.defaultValue" class="text-[10px] text-slate-500 font-mono">默认: {{ param.defaultValue }}</span>
            </label>
            <input
              :ref="el => setInputRef(idx, el)"
              v-model="values[param.name]"
              type="text"
              spellcheck="false"
              :placeholder="param.defaultValue ? `默认 ${param.defaultValue}` : `请输入 ${param.name}`"
              class="w-full bg-surface-card border border-surface-border rounded-lg px-3 py-2 text-xs text-white focus:outline-none focus:border-brand-500 transition-colors font-mono"
            />
          </div>
        </div>

        <!-- 实时渲染预览 -->
        <div class="space-y-1.5">
          <div class="flex items-center justify-between text-[11px] text-slate-400">
            <span>命令预览</span>
            <span v-if="dangerMatch" class="text-rose-400 flex items-center gap-1 text-[10px]">
              <TriangleAlert class="w-3 h-3" />
              <span>危险命令：{{ dangerMatch.label }}</span>
            </span>
          </div>
          <pre
            class="p-3 rounded-lg bg-[#0a0d14] border border-surface-border text-xs font-mono text-emerald-300 whitespace-pre-wrap break-all max-h-32 overflow-y-auto custom-scrollbar select-text"
          >{{ previewCommand }}</pre>
        </div>

        <!-- 底部操作栏 -->
        <div class="flex items-center justify-end gap-2 pt-2 border-t border-surface-border/60">
          <button
            type="button"
            @click="$emit('close')"
            class="px-3.5 py-1.5 rounded-lg bg-surface-card hover:bg-surface-elevated text-xs text-slate-300 hover:text-white transition-colors"
          >
            取消
          </button>
          <button
            type="button"
            @click="handleFillCompose"
            class="px-3.5 py-1.5 rounded-lg bg-surface-elevated border border-surface-border hover:border-brand-500/50 text-xs text-slate-200 hover:text-white transition-colors"
          >
            填入命令输入框
          </button>
          <button
            type="submit"
            class="px-4 py-1.5 rounded-lg bg-brand-500 hover:bg-brand-600 text-slate-950 font-semibold text-xs transition-all"
          >
            立即发送 (Enter)
          </button>
        </div>
      </form>
    </div>
  </div>
</template>

<script setup lang="ts">
import { ref, reactive, computed, watch, nextTick, onMounted, onBeforeUnmount } from 'vue'
import { Zap, X, TriangleAlert } from 'lucide-vue-next'
import type { SnippetItem } from '@/types'
import { parseSnippetParams, renderSnippetTemplate } from '@/utils/snippetTemplate'
import { detectDangerousCommand } from '@/utils/commandSafety'
import { dialogState } from '@/composables/useDialog'

const props = defineProps<{
  open: boolean
  snippet: SnippetItem | null
}>()

const emit = defineEmits<{
  (e: 'close'): void
  (e: 'send', rendered: string): void
  (e: 'fill-compose', rendered: string): void
}>()

const values = reactive<Record<string, string>>({})
const inputRefs = ref<Array<HTMLInputElement | null>>([])

const setInputRef = (idx: number, el: unknown) => {
  inputRefs.value[idx] = (el as HTMLInputElement) || null
}

const params = computed(() => (props.snippet ? parseSnippetParams(props.snippet.cmd) : []))

const previewCommand = computed(() => {
  if (!props.snippet) return ''
  return renderSnippetTemplate(props.snippet.cmd, values)
})

const dangerMatch = computed(() => detectDangerousCommand(previewCommand.value))

watch(
  () => [props.open, props.snippet] as const,
  ([open, snippet]) => {
    if (!open || !snippet) return
    for (const k of Object.keys(values)) delete values[k]
    const list = parseSnippetParams(snippet.cmd)
    for (const p of list) {
      values[p.name] = p.defaultValue
    }
    inputRefs.value = []
    nextTick(() => {
      // 自动聚焦首个没有默认值的参数；若全有默认值则聚焦第一个
      const firstEmptyIdx = list.findIndex(p => !p.defaultValue)
      const targetIdx = firstEmptyIdx >= 0 ? firstEmptyIdx : 0
      inputRefs.value[targetIdx]?.focus()
      inputRefs.value[targetIdx]?.select()
    })
  },
  { immediate: true }
)

const handleSend = () => {
  if (!props.snippet) return
  emit('send', previewCommand.value)
}

const handleFillCompose = () => {
  if (!props.snippet) return
  emit('fill-compose', previewCommand.value)
}

const onKeydown = (e: KeyboardEvent) => {
  if (!props.open || dialogState.open) return
  if (e.key === 'Escape') {
    e.preventDefault()
    emit('close')
  }
}

onMounted(() => window.addEventListener('keydown', onKeydown))
onBeforeUnmount(() => window.removeEventListener('keydown', onKeydown))
</script>
