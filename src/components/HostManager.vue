<template>
  <section ref="rootEl" class="flex-1 flex flex-col h-full overflow-hidden">
    <!-- 顶部操作条 -->
    <div class="h-14 px-6 border-b border-surface-border flex items-center justify-between shrink-0 bg-surface-card/20">
      <div class="flex items-center gap-4">
        <div>
          <h1 class="text-sm font-bold text-white flex items-center gap-2">
            <span>服务器列表</span>
            <span class="text-xs px-2 py-0.5 rounded-full bg-surface-card border border-surface-border text-surface-subtle font-mono font-normal">
              共 {{ filteredHosts.length }} 台主机
            </span>
          </h1>
          <p class="text-[11px] text-surface-subtle truncate">
            {{ filteredHosts.length > 1
              ? (searchQuery.trim()
                ? '清空搜索后才能拖拽排序'
                : (selectedGroup === 'all'
                  ? '拖动手柄调整全部服务器的顺序'
                  : '分组内拖拽不改变其它分组的位置'))
              : '统一管理集群资产、认证凭证及直连入口' }}
          </p>
        </div>
      </div>

      <!-- 搜索、视图切换、操作按键 -->
      <div class="flex items-center gap-3">
        <!-- 搜索框 -->
        <div class="relative w-64">
          <Search class="w-3.5 h-3.5 text-slate-400 absolute left-3 top-1/2 -translate-y-1/2" />
          <input
            v-model="searchQuery"
            type="text"
            placeholder="搜索主机名、IP、标签..."
            class="w-full bg-surface-card border border-surface-border rounded-lg pl-9 pr-3 py-1.5 text-xs text-slate-200 placeholder-slate-500 focus:outline-none focus:border-brand-500/60 focus:ring-1 focus:ring-brand-500/40 transition-all font-mono"
          />
        </div>

        <!-- 卡片/表格切换 -->
        <div class="flex items-center bg-surface-card border border-surface-border rounded-lg p-0.5">
          <button
            @click="layout = 'grid'"
            :class="layout === 'grid' ? 'bg-surface-elevated text-white' : 'text-surface-subtle hover:text-white'"
            class="p-1 rounded transition-colors"
            title="网格卡片视图"
          >
            <LayoutGrid class="w-3.5 h-3.5" />
          </button>
          <button
            @click="layout = 'list'"
            :class="layout === 'list' ? 'bg-surface-elevated text-white' : 'text-surface-subtle hover:text-white'"
            class="p-1 rounded transition-colors"
            title="紧凑列表视图"
          >
            <List class="w-3.5 h-3.5" />
          </button>
        </div>

        <!-- 批量导入/导出 -->
        <button
          @click="$emit('import-export')"
          class="flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-surface-card hover:bg-surface-elevated border border-surface-border text-xs text-slate-300 hover:text-white transition-all"
        >
          <FileUp class="w-3.5 h-3.5" />
          <span>导入/导出</span>
        </button>

        <!-- 新建服务器 -->
        <button
          @click="$emit('open-new-host')"
          class="flex items-center gap-1.5 px-3.5 py-1.5 rounded-lg bg-brand-500 hover:bg-brand-600 text-slate-950 font-semibold text-xs transition-all shadow-glow-emerald"
        >
          <Plus class="w-4 h-4 stroke-[2.5]" />
          <span>新建服务器</span>
        </button>
      </div>
    </div>

    <!-- 服务器卡片列表区 -->
    <div class="flex-1 overflow-y-auto p-6 custom-scrollbar">
      <!-- 空状态 -->
      <div v-if="filteredHosts.length === 0" class="flex flex-col items-center justify-center p-16 text-center">
        <div class="w-14 h-14 rounded-2xl bg-surface-card border border-surface-border flex items-center justify-center text-slate-500 mb-3">
          <ServerOff class="w-7 h-7" />
        </div>
        <div class="text-sm font-semibold text-slate-300">
          {{ hosts.length === 0 ? '还没有任何服务器' : '未找到匹配的服务器' }}
        </div>
        <div class="text-xs text-slate-500 mt-1">
          {{ hosts.length === 0
            ? '点击「新建服务器」添加第一台主机，密码与私钥会存入系统钥匙串'
            : '请尝试更换搜索关键字或清除筛选条件' }}
        </div>
        <button
          v-if="hosts.length > 0"
          @click="searchQuery = ''"
          class="mt-4 px-3.5 py-1.5 rounded-lg bg-surface-card hover:bg-surface-elevated border border-surface-border text-xs text-brand-400"
        >
          重置搜索
        </button>
        <button
          v-else
          @click="$emit('open-new-host')"
          class="mt-4 px-3.5 py-1.5 rounded-lg bg-brand-500 hover:bg-brand-600 text-slate-950 font-semibold text-xs"
        >
          新建服务器
        </button>
      </div>

      <!-- 网格视图 (Grid) -->
      <div v-else-if="layout === 'grid'" class="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-4">
        <div
          v-for="host in filteredHosts"
          :key="host.id"
          data-host-card
          :data-host-id="host.id"
          class="host-card min-w-0 rounded-xl border border-surface-border p-4 flex flex-col justify-between group shadow-glow-card"
          :class="dragClass(host)"
        >
          <!-- 头部信息 -->
          <div>
            <div class="flex items-start justify-between gap-2 mb-2.5">
              <div class="flex items-center gap-2.5 min-w-0 flex-1">
                <div class="w-8 h-8 shrink-0 rounded-lg bg-surface-card border border-surface-border/80 flex items-center justify-center text-brand-400 group-hover:border-brand-500/30 transition-colors">
                  <component :is="getOsIcon(host.os)" class="w-4 h-4 text-brand-400" />
                </div>
                <div class="min-w-0 flex-1">
                  <div class="text-xs font-bold text-white flex items-center gap-1.5 font-mono min-w-0">
                    <span class="truncate" :title="host.name">{{ host.name }}</span>
                    <span class="w-2 h-2 shrink-0 rounded-full" :class="statusDotClass(host)" :title="statusTitle(host)"></span>
                  </div>
                  <div class="text-[11px] font-mono text-surface-subtle flex items-center gap-1 mt-0.5 min-w-0">
                    <span class="truncate" :title="`${host.username}@${host.host}:${host.port}`">{{ host.username }}@{{ host.host }}:{{ host.port }}</span>
                  </div>
                </div>
              </div>

              <!-- 右侧更多操作 -->
              <div class="flex items-center gap-1 shrink-0">
                <div
                  v-if="showReorderGrip"
                  class="p-1 rounded transition-colors touch-none select-none"
                  :class="canReorder
                    ? 'cursor-grab text-slate-500 hover:text-slate-200 hover:bg-surface-highlight'
                    : 'cursor-not-allowed text-slate-600'"
                  :title="reorderTitle"
                  @click.stop
                  @dragstart.prevent
                  @pointerdown="onGripPointerDown(host, $event)"
                >
                  <GripVertical class="w-3.5 h-3.5 pointer-events-none" />
                </div>
                <button
                  @click.stop="$emit('edit-host', host)"
                  class="p-1 rounded text-surface-subtle hover:text-white hover:bg-surface-highlight transition-colors"
                  title="编辑配置"
                >
                  <Edit3 class="w-3.5 h-3.5" />
                </button>
                <button
                  @click.stop="$emit('delete-host', host)"
                  class="p-1 rounded text-surface-subtle hover:text-rose-400 hover:bg-surface-highlight transition-colors"
                  title="删除主机"
                >
                  <Trash2 class="w-3.5 h-3.5" />
                </button>
              </div>
            </div>

            <!-- 系统与硬件微型指标 -->
            <div class="my-3 p-2 rounded-lg bg-surface-base/60 border border-surface-border/50">
              <div class="grid grid-cols-3 gap-2 text-[11px] font-mono">
                <div class="flex flex-col">
                  <span class="text-slate-500 text-[10px]">CPU</span>
                  <div class="flex items-center gap-1.5 mt-0.5">
                    <div class="w-full bg-surface-highlight h-1.5 rounded-full overflow-hidden">
                      <div class="bg-brand-500 h-full rounded-full" :style="{ width: `${host.cpu ?? 0}%` }"></div>
                    </div>
                    <span class="text-slate-300 font-semibold text-[10px]">{{ host.cpu != null ? host.cpu + '%' : '—' }}</span>
                  </div>
                </div>

                <div class="flex flex-col">
                  <span class="text-slate-500 text-[10px]">MEM</span>
                  <div class="flex items-center gap-1.5 mt-0.5">
                    <div class="w-full bg-surface-highlight h-1.5 rounded-full overflow-hidden">
                      <div class="bg-cyan-500 h-full rounded-full" :style="{ width: `${host.mem ?? 0}%` }"></div>
                    </div>
                    <span class="text-slate-300 font-semibold text-[10px]">{{ host.mem != null ? host.mem + '%' : '—' }}</span>
                  </div>
                </div>

                <div class="flex flex-col">
                  <span class="text-slate-500 text-[10px]">延迟</span>
                  <div class="flex items-center gap-1 mt-0.5">
                    <span class="font-semibold text-[11px]" :class="metricsFresh(host) ? 'text-emerald-400' : 'text-slate-400'">{{ host.ping || '—' }}</span>
                  </div>
                </div>
              </div>
              <!-- 指标是连接成功后采集并存盘的，可能已经是几天前的数据；
                   不标时间的话这行百分数看起来像实时监控。 -->
              <div
                v-if="metricsNote(host)"
                class="mt-1.5 pt-1.5 border-t border-surface-border/40 text-[10px] font-mono text-slate-600 truncate"
              >
                {{ metricsNote(host) }}
              </div>
            </div>

            <!-- 标签列表 -->
            <div class="flex flex-wrap gap-1.5 mb-4">
              <span class="text-[10px] font-mono px-2 py-0.5 rounded bg-surface-highlight text-slate-300 border border-surface-border/60">
                {{ host.osName || '未知系统' }}
              </span>
              <span
                v-for="tag in host.tags"
                :key="tag"
                class="text-[10px] font-mono px-2 py-0.5 rounded bg-brand-500/10 text-brand-300 border border-brand-500/20"
              >
                #{{ tag }}
              </span>
            </div>
          </div>

          <!-- 卡片底部直连动作栏 -->
          <div class="pt-3 border-t border-surface-border/60 flex items-center justify-between gap-2 text-xs">
            <span class="text-[10px] font-mono text-slate-500 uppercase truncate">{{ host.authType }} 认证</span>
            <div class="flex items-center gap-2 shrink-0">
              <button
                @click="$emit('connect-sftp', host)"
                class="flex items-center gap-1.5 px-2.5 py-1 rounded-md bg-surface-card hover:bg-surface-elevated border border-surface-border hover:border-cyan-500/40 text-cyan-400 text-xs transition-all"
              >
                <FolderGit2 class="w-3.5 h-3.5" />
                <span>SFTP</span>
              </button>
              <button
                @click="$emit('connect-ssh', host)"
                class="flex items-center gap-1.5 px-3 py-1 rounded-md bg-brand-500 hover:bg-brand-600 text-slate-950 font-semibold text-xs transition-all shadow-glow-emerald"
              >
                <Terminal class="w-3.5 h-3.5" />
                <span>连接 SSH</span>
              </button>
            </div>
          </div>
        </div>
      </div>

      <!-- 列表视图 (List) -->
      <div v-else class="bg-surface-card/60 rounded-xl border border-surface-border overflow-hidden">
        <table class="w-full text-left text-xs border-collapse font-mono">
          <thead class="bg-surface-sidebar border-b border-surface-border text-[11px] text-slate-400 uppercase">
            <tr>
              <th v-if="showReorderGrip" class="py-2.5 pl-3 pr-1 font-medium w-8"></th>
              <th class="py-2.5 px-4 font-medium">服务器 / 别名</th>
              <th class="py-2.5 px-4 font-medium">系统</th>
              <th class="py-2.5 px-4 font-medium">IP & 端口</th>
              <th class="py-2.5 px-4 font-medium">认证方式</th>
              <th class="py-2.5 px-4 font-medium text-center">延迟</th>
              <th class="py-2.5 px-4 font-medium">标签</th>
              <th class="py-2.5 px-4 font-medium text-right">操作</th>
            </tr>
          </thead>
          <tbody class="divide-y divide-surface-border/40">
            <tr
              v-for="host in filteredHosts"
              :key="host.id"
              data-host-card
              :data-host-id="host.id"
              class="hover:bg-surface-card/50 transition-colors"
              :class="dragClass(host)"
            >
              <td v-if="showReorderGrip" class="py-3 pl-3 pr-1">
                <div
                  class="p-1 rounded transition-colors touch-none select-none"
                  :class="canReorder
                    ? 'cursor-grab text-slate-500 hover:text-slate-200 hover:bg-surface-highlight'
                    : 'cursor-not-allowed text-slate-600'"
                  :title="reorderTitle"
                  @click.stop
                  @dragstart.prevent
                  @pointerdown="onGripPointerDown(host, $event)"
                >
                  <GripVertical class="w-3.5 h-3.5 pointer-events-none" />
                </div>
              </td>
              <td class="py-3 px-4 font-medium text-white">
                <div class="flex items-center gap-2 min-w-0">
                  <span class="w-2 h-2 shrink-0 rounded-full" :class="statusDotClass(host)" :title="statusTitle(host)"></span>
                  <span class="font-bold truncate max-w-[14rem]" :title="host.name">{{ host.name }}</span>
                </div>
              </td>
              <td class="py-3 px-4 text-slate-300 text-[11px]">{{ host.osName || '未知系统' }}</td>
              <td class="py-3 px-4 text-slate-400 truncate max-w-[14rem]" :title="`${host.username}@${host.host}:${host.port}`">{{ host.username }}@{{ host.host }}:{{ host.port }}</td>
              <td class="py-3 px-4 text-slate-400 uppercase">{{ host.authType }}</td>
              <td class="py-3 px-4 text-center font-semibold" :class="metricsFresh(host) ? 'text-emerald-400' : 'text-slate-400'">{{ host.ping || '—' }}</td>
              <td class="py-3 px-4">
                <div class="flex gap-1 flex-wrap">
                  <span
                    v-for="t in host.tags"
                    :key="t"
                    class="text-[9px] px-1.5 py-0.2 rounded bg-brand-500/10 text-brand-300 border border-brand-500/20"
                  >
                    {{ t }}
                  </span>
                </div>
              </td>
              <td class="py-3 px-4 text-right">
                <div class="flex items-center justify-end gap-2">
                  <button
                    @click="$emit('connect-sftp', host)"
                    class="px-2 py-1 rounded bg-surface-card hover:bg-surface-elevated border border-surface-border text-cyan-400 text-xs"
                  >
                    SFTP
                  </button>
                  <button
                    @click="$emit('connect-ssh', host)"
                    class="px-2.5 py-1 rounded bg-brand-500 hover:bg-brand-600 text-slate-950 font-semibold text-xs"
                  >
                    连接
                  </button>
                  <button
                    @click="$emit('edit-host', host)"
                    class="p-1 rounded text-surface-subtle hover:text-white hover:bg-surface-highlight transition-colors"
                    title="编辑配置"
                  >
                    <Edit3 class="w-3.5 h-3.5" />
                  </button>
                  <button
                    @click="$emit('delete-host', host)"
                    class="p-1 rounded text-surface-subtle hover:text-rose-400 hover:bg-surface-highlight transition-colors"
                    title="删除主机"
                  >
                    <Trash2 class="w-3.5 h-3.5" />
                  </button>
                </div>
              </td>
            </tr>
          </tbody>
        </table>
      </div>
    </div>
  </section>
</template>

<script setup lang="ts">
import { ref, computed, onUnmounted } from 'vue'
import type { HostItem } from '@/types'
import { reorderVisibleHosts } from '@/utils/hostOrder'
import {
  Search,
  LayoutGrid,
  List,
  FileUp,
  Plus,
  ServerOff,
  Edit3,
  Trash2,
  FolderGit2,
  Terminal,
  Cpu,
  Box,
  HardDrive,
  Command,
  Server,
  GripVertical
} from 'lucide-vue-next'

const props = defineProps<{
  hosts: HostItem[]
  selectedGroup: string
}>()

const emit = defineEmits<{
  (e: 'connect-ssh', host: HostItem): void
  (e: 'connect-sftp', host: HostItem): void
  (e: 'edit-host', host: HostItem): void
  (e: 'delete-host', host: HostItem): void
  (e: 'open-new-host'): void
  (e: 'import-export'): void
  (e: 'reorder-hosts', ids: string[]): void
}>()

const layout = ref<'grid' | 'list'>('grid')
const searchQuery = ref('')

const filteredHosts = computed(() => {
  return props.hosts.filter(h => {
    const matchGroup = props.selectedGroup === 'all' || h.group === props.selectedGroup
    const q = searchQuery.value.trim().toLowerCase()
    const matchQuery = !q ||
      h.name.toLowerCase().includes(q) ||
      h.host.toLowerCase().includes(q) ||
      h.tags.some(t => t.toLowerCase().includes(q))
    return matchGroup && matchQuery
  })
})

const showReorderGrip = computed(() => filteredHosts.value.length > 1)
const canReorder = computed(() => showReorderGrip.value && searchQuery.value.trim() === '')
const reorderTitle = computed(() => {
  if (searchQuery.value.trim()) return '清空搜索后才能拖拽排序'
  if (props.selectedGroup === 'all') return '拖拽调整全部服务器的顺序'
  return '拖拽调整本组顺序；其它分组在「全部服务器」里的位置不变'
})

const rootEl = ref<HTMLElement | null>(null)
const draggingId = ref<string | null>(null)
const overId = ref<string | null>(null)

const dragClass = (host: HostItem) => {
  if (draggingId.value === host.id) return 'opacity-40'
  if (overId.value === host.id && draggingId.value) return 'bg-brand-500/10 ring-1 ring-inset ring-brand-500/60'
  return ''
}

// 不能用 HTML5 拖放。Windows 上 Tauri 的 dragDropEnabled（文件拖入上传要靠它）会接管
// webview 的 drop，手柄一拖就变成禁止光标，drop 也到不了页面。排序只跟指针走。
const REORDER_ARM_PX = 4
const REORDER_GAP_PX = 24
let reorderCleanup: (() => void) | null = null

const targetIdAt = (x: number, y: number): string | null => {
  const cards = rootEl.value?.querySelectorAll<HTMLElement>('[data-host-card]')
  if (!cards || cards.length === 0) return null
  let nearestId: string | null = null
  let nearest = REORDER_GAP_PX
  for (const card of cards) {
    const id = card.dataset.hostId
    if (!id) continue
    const rect = card.getBoundingClientRect()
    if (x >= rect.left && x <= rect.right && y >= rect.top && y <= rect.bottom) return id
    const cx = Math.min(Math.max(x, rect.left), rect.right)
    const cy = Math.min(Math.max(y, rect.top), rect.bottom)
    const dist = Math.hypot(x - cx, y - cy)
    if (dist < nearest) {
      nearest = dist
      nearestId = id
    }
  }
  return nearestId
}

const clearReorderGesture = () => {
  reorderCleanup?.()
  reorderCleanup = null
  draggingId.value = null
  overId.value = null
  document.body.classList.remove('snail-host-reordering')
}

const commitReorder = (x: number, y: number) => {
  const fromId = draggingId.value
  const toId = targetIdAt(x, y)
  clearReorderGesture()
  if (!fromId || !toId || fromId === toId || !canReorder.value) return
  const next = reorderVisibleHosts(
    props.hosts,
    filteredHosts.value.map(item => item.id),
    fromId,
    toId
  )
  emit('reorder-hosts', next.map(item => item.id))
}

const onGripPointerDown = (host: HostItem, event: PointerEvent) => {
  if (!canReorder.value || event.button !== 0) return
  event.preventDefault()
  const handle = event.currentTarget
  if (handle instanceof HTMLElement) {
    try { handle.setPointerCapture(event.pointerId) } catch { /* 指针已失效时忽略，仍靠 window 监听收尾 */ }
  }
  const startX = event.clientX
  const startY = event.clientY
  let armed = false

  const onMove = (e: PointerEvent) => {
    if (!armed) {
      if (Math.hypot(e.clientX - startX, e.clientY - startY) < REORDER_ARM_PX) return
      armed = true
      draggingId.value = host.id
      document.body.classList.add('snail-host-reordering')
    }
    const id = targetIdAt(e.clientX, e.clientY)
    overId.value = id && id !== host.id ? id : null
  }
  const onUp = (e: PointerEvent) => {
    if (!armed) {
      clearReorderGesture()
      return
    }
    commitReorder(e.clientX, e.clientY)
  }
  const onCancel = () => {
    clearReorderGesture()
  }

  reorderCleanup?.()
  window.addEventListener('pointermove', onMove)
  window.addEventListener('pointerup', onUp)
  window.addEventListener('pointercancel', onCancel)
  window.addEventListener('blur', onCancel)
  reorderCleanup = () => {
    window.removeEventListener('pointermove', onMove)
    window.removeEventListener('pointerup', onUp)
    window.removeEventListener('pointercancel', onCancel)
    window.removeEventListener('blur', onCancel)
  }
}

onUnmounted(clearReorderGesture)

const getOsIcon = (os?: string) => {
  switch (os) {
    case 'ubuntu':
    case 'debian':
      return Cpu
    case 'centos':
      return Box
    case 'alpine':
      return HardDrive
    case 'apple':
    case 'darwin':
      return Command
    default:
      return Server
  }
}

// 状态点只反映真实状态：只有最近一次采集足够新才算「在线」。
// 指标是连接成功后异步采集并存盘的，进程重启后旧值仍在文件里，
// 直接把它当成当前在线状态就是骗用户。
const METRICS_FRESH_MS = 10 * 60 * 1000
const lastProbeAt = (host: HostItem): number | null => {
  const ts = Date.parse(host.updatedAt || '')
  return Number.isNaN(ts) ? null : ts
}
const metricsFresh = (host: HostItem): boolean => {
  const ts = lastProbeAt(host)
  return ts !== null && Date.now() - ts < METRICS_FRESH_MS
}

const metricsNote = (host: HostItem): string => {
  if (host.cpu == null && host.mem == null && !host.ping) return ''
  const ts = lastProbeAt(host)
  // 老版本把 updatedAt 写成「刚刚」这类中文串，无法换算成时间
  if (ts === null) return '上次连接时采集'
  const diff = Date.now() - ts
  if (diff < 60 * 1000) return '刚刚采集'
  if (diff < 60 * 60 * 1000) return `${Math.floor(diff / 60000)} 分钟前采集`
  if (diff < 24 * 60 * 60 * 1000) return `${Math.floor(diff / 3600000)} 小时前采集`
  return `${Math.floor(diff / 86400000)} 天前采集`
}

const statusDotClass = (host: HostItem) => {
  if (host.status === 'offline') return 'bg-rose-500'
  if (host.status === 'online' && metricsFresh(host)) return 'bg-emerald-400'
  return 'bg-slate-500'
}

const statusTitle = (host: HostItem) => {
  if (host.status === 'offline') return '离线'
  if (host.status === 'online' && metricsFresh(host)) {
    return `在线${host.ping ? ` (${host.ping})` : ''} · ${metricsNote(host)}`
  }
  const note = metricsNote(host)
  return note ? `上次连接成功，当前未探测 · ${note}` : '尚未探测连接状态'
}
</script>
