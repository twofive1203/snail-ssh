<template>
  <div
    v-if="open"
    class="fixed inset-0 bg-black/60 backdrop-blur-sm z-50 flex items-start justify-center pt-24 p-4 transition-opacity"
    @click="$emit('close')"
  >
    <div
      class="w-full max-w-xl bg-surface-sidebar border border-surface-border rounded-xl shadow-2xl overflow-hidden flex flex-col"
      @click.stop
    >
      <div class="p-3 border-b border-surface-border flex items-center gap-3 bg-surface-card/40">
        <Search class="w-4 h-4 text-brand-400" />
        <input
          ref="inputRef"
          v-model="query"
          type="text"
          placeholder="输入主机名、目录或动作…"
          class="w-full bg-transparent border-none text-xs text-white placeholder-slate-500 focus:outline-none font-mono"
          @keydown="onInputKeydown"
        />
        <kbd class="text-[10px] bg-surface-highlight text-slate-400 px-1.5 py-0.5 rounded border border-surface-border">ESC</kbd>
      </div>

      <div ref="listEl" class="p-2 max-h-80 overflow-y-auto custom-scrollbar">
        <template v-for="group in groups" :key="group.key">
          <div class="text-[10px] font-mono text-slate-500 uppercase px-2 py-1">{{ group.label }}</div>
          <div
            v-for="item in group.items"
            :key="item.key"
            :data-palette-key="item.key"
            @click="run(item)"
            @mouseenter="activeKey = item.key"
            class="flex items-center justify-between gap-3 px-3 py-2 rounded-lg text-xs cursor-pointer transition-colors"
            :class="activeKey === item.key ? 'bg-brand-500/15 text-brand-300' : 'text-slate-200 hover:bg-surface-elevated'"
          >
            <span class="flex items-center gap-2 min-w-0">
              <component :is="item.icon" class="w-3.5 h-3.5 shrink-0" :class="item.iconClass" />
              <span class="truncate">{{ item.label }}</span>
            </span>
            <span class="text-[10px] font-mono text-slate-500 truncate max-w-[45%] shrink-0">{{ item.hint }}</span>
          </div>
        </template>

        <div v-if="flatItems.length === 0" class="px-3 py-8 text-center text-xs text-slate-500">
          没有匹配的主机、目录或动作
        </div>
      </div>

      <!-- 键盘导航提示：面板排出来就能用方向键选，别让用户以为只能点鼠标 -->
      <div class="px-3 py-1.5 border-t border-surface-border bg-surface-card/30 flex items-center justify-between text-[10px] font-mono text-slate-500 shrink-0">
        <span>↑↓ 选择 · Enter 打开 · Esc 关闭</span>
        <span v-if="flatItems.length > 0">{{ activeIndex + 1 }} / {{ flatItems.length }}</span>
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
import { ref, computed, watch, nextTick, onMounted, onBeforeUnmount } from 'vue'
import type { Component } from 'vue'
import { Search, Terminal, PlusCircle, ArrowUpDown, History, Zap, Settings, SquareTerminal, Folder } from 'lucide-vue-next'
import type { HostItem, LocalFolderItem } from '@/types'
import { settings } from '@/composables/useAppSettings'

const props = defineProps<{
  open: boolean
  hosts: HostItem[]
  /** 最近使用的主机（已过滤掉被删除的），输入为空时优先展示 */
  recents?: HostItem[]
}>()

const emit = defineEmits<{
  (e: 'close'): void
  (e: 'select-host', host: HostItem): void
  (e: 'action', act: string): void
  (e: 'open-local-folder', folderId: string): void
}>()

interface PaletteItem {
  key: string
  label: string
  hint: string
  icon: Component
  iconClass: string
  run: () => void
}

interface PaletteGroup {
  key: string
  label: string
  items: PaletteItem[]
}

const query = ref('')
const inputRef = ref<HTMLInputElement | null>(null)
const listEl = ref<HTMLElement | null>(null)
const activeKey = ref('')

const recents = computed(() => props.recents ?? [])
const normalizedQuery = computed(() => query.value.trim().toLowerCase())

const matchHost = (host: HostItem, q: string) =>
  host.name.toLowerCase().includes(q) || host.host.toLowerCase().includes(q)

const hostItem = (host: HostItem, icon: Component, iconClass: string): PaletteItem => ({
  key: `${host.id}`,
  label: host.name,
  hint: `${host.host}:${host.port}`,
  icon,
  iconClass,
  run: () => {
    emit('select-host', host)
    emit('close')
  }
})

/** 系统动作：和主机一起参与同一套关键字过滤，否则输入「设置」按回车会命中一台无关主机 */
const ACTIONS: Array<{ act: string; label: string; hint: string; keywords: string[]; icon: Component; iconClass: string }> = [
  { act: 'new-host', label: '新建服务器配置', hint: 'Ctrl + N', keywords: ['新建', '服务器', '主机', '添加', 'new', 'host'], icon: PlusCircle, iconClass: 'text-brand-400' },
  { act: 'quick-connect', label: '快速连接（临时会话，不保存）', hint: 'Ctrl + Shift + N', keywords: ['快速', '临时', '连接', 'quick', 'connect'], icon: Zap, iconClass: 'text-amber-400' },
  { act: 'toggle-transfers', label: '查看传输队列任务', hint: 'Ctrl + T', keywords: ['传输', '任务', '队列', '上传', '下载', 'transfer'], icon: ArrowUpDown, iconClass: 'text-cyan-400' },
  { act: 'open-local-terminal', label: '打开本地目录列表', hint: '本地', keywords: ['本地', '目录', 'powershell', 'pwsh', 'local', 'shell', '终端'], icon: SquareTerminal, iconClass: 'text-sky-400' },
  { act: 'open-settings', label: '设置中心（终端外观 / 片段 / 分组）', hint: 'Ctrl + ,', keywords: ['设置', '外观', '片段', '分组', '安全', 'settings'], icon: Settings, iconClass: 'text-slate-400' }
]

const groups = computed<PaletteGroup[]>(() => {
  const q = normalizedQuery.value
  const recentGroup: PaletteGroup = {
    key: 'recent',
    label: '最近连接',
    // 输入为空时才单独列最近连接；否则它会和下面的主机列表重复两次
    items: q || recents.value.length === 0
      ? []
      : recents.value.map(h => hostItem(h, History, 'text-amber-400'))
  }

  const recentIds = new Set(recents.value.map(h => h.id))
  const matchedHosts = q
    ? props.hosts.filter(h => matchHost(h, q))
    : props.hosts.filter(h => !recentIds.has(h.id))

  const hostGroup: PaletteGroup = {
    key: 'hosts',
    label: q ? '匹配的主机' : '全部主机',
    items: matchedHosts.map(h => hostItem(h, Terminal, 'text-emerald-400'))
  }

  const matchedFolders: LocalFolderItem[] = q
    ? settings.localFolders.filter(f => f.label.toLowerCase().includes(q) || f.path.toLowerCase().includes(q))
    : []

  const folderGroup: PaletteGroup = {
    key: 'folders',
    label: '本地目录',
    items: matchedFolders.map(f => ({
      key: `folder-${f.id}`,
      label: f.label,
      hint: f.path,
      icon: Folder,
      iconClass: 'text-sky-400',
      run: () => {
        emit('open-local-folder', f.id)
        emit('close')
      }
    }))
  }

  const actionGroup: PaletteGroup = {
    key: 'actions',
    label: '系统动作',
    items: ACTIONS.filter(a => !q || a.keywords.some(k => k.includes(q) || q.includes(k)) || a.label.toLowerCase().includes(q))
      .map(a => ({
        key: `action-${a.act}`,
        label: a.label,
        hint: a.hint,
        icon: a.icon,
        iconClass: a.iconClass,
        run: () => {
          emit('action', a.act)
          emit('close')
        }
      }))
  }

  return [recentGroup, hostGroup, folderGroup, actionGroup].filter(g => g.items.length > 0)
})

const flatItems = computed<PaletteItem[]>(() => groups.value.flatMap(g => g.items))

const activeIndex = computed(() => {
  const idx = flatItems.value.findIndex(i => i.key === activeKey.value)
  return idx < 0 ? 0 : idx
})

const resetActive = () => {
  activeKey.value = flatItems.value[0]?.key ?? ''
}

const moveActive = (delta: number) => {
  const items = flatItems.value
  if (items.length === 0) return
  const next = (activeIndex.value + delta + items.length) % items.length
  activeKey.value = items[next].key
  void nextTick(() => {
    const el = listEl.value?.querySelector<HTMLElement>(`[data-palette-key="${CSS.escape(items[next].key)}"]`)
    el?.scrollIntoView({ block: 'nearest' })
  })
}

const run = (item: PaletteItem) => item.run()

const onInputKeydown = (e: KeyboardEvent) => {
  if (e.key === 'ArrowDown') {
    e.preventDefault()
    moveActive(1)
    return
  }
  if (e.key === 'ArrowUp') {
    e.preventDefault()
    moveActive(-1)
    return
  }
  if (e.key === 'Enter') {
    e.preventDefault()
    const item = flatItems.value[activeIndex.value]
    if (item) run(item)
  }
}

watch(() => props.open, (val) => {
  if (val) {
    query.value = ''
    resetActive()
    nextTick(() => {
      inputRef.value?.focus()
    })
  }
})

// 查询变化后重新定位高亮项：原来选中的那一行可能已经不在结果里
watch(flatItems, () => {
  if (!flatItems.value.some(i => i.key === activeKey.value)) resetActive()
})

// 面板上标注了 ESC，这里必须真的能用
const onKeydown = (e: KeyboardEvent) => {
  if (!props.open) return
  if (e.key === 'Escape') {
    e.preventDefault()
    emit('close')
  }
}

onMounted(() => window.addEventListener('keydown', onKeydown))
onBeforeUnmount(() => window.removeEventListener('keydown', onKeydown))
</script>