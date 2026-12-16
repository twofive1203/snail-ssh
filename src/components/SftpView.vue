<template>
  <section
    class="flex-1 flex flex-col h-full overflow-hidden bg-surface-base"
    data-drop-target="sftp"
    :data-remote-path="currentPath"
    :data-session-id="activeSessionId"
  >
    <!-- SFTP 顶部工具控制栏 -->
    <div class="h-12 border-b border-surface-border px-4 flex items-center justify-between shrink-0 bg-surface-card/30">
      <!-- 目标主机选择器与当前路径面包屑 -->
      <div class="flex items-center gap-3 flex-1 mr-4">
        <!-- 主机切换下拉 -->
        <div class="relative">
          <button
            @click="showHostDropdown = !showHostDropdown"
            class="flex items-center gap-2 px-2.5 py-1 rounded-lg bg-surface-card border border-surface-border hover:border-brand-500/40 text-xs font-mono text-slate-200"
          >
            <span class="w-2 h-2 rounded-full" :class="groupColorOf(groupById(currentHost?.group || '').color).dot"></span>
            <span>{{ currentHost?.name || '选择服务器' }}</span>
            <ChevronDown class="w-3 h-3 text-slate-400" />
          </button>

          <!-- 下拉菜单 -->
          <div
            v-if="showHostDropdown"
            class="absolute left-0 top-full mt-1 w-52 bg-surface-sidebar border border-surface-border rounded-xl shadow-xl z-30 py-1"
          >
            <div
              v-for="h in hosts"
              :key="h.id"
              @click="switchHost(h)"
              class="px-3 py-1.5 hover:bg-surface-elevated text-xs flex items-center justify-between cursor-pointer"
            >
              <span class="font-mono text-slate-200">{{ h.name }}</span>
              <span class="text-[10px] text-slate-500">{{ h.host }}</span>
            </div>
          </div>
        </div>

        <!-- 面包屑路径 / 路径直输 -->
        <div class="flex-1 flex items-center bg-surface-card border border-surface-border rounded-lg px-2.5 py-1 text-xs font-mono">
          <Folder class="w-3.5 h-3.5 text-amber-400 mr-2 shrink-0" />
          <input
            v-if="editingPath"
            ref="pathInputRef"
            v-model="pathBuffer"
            type="text"
            spellcheck="false"
            placeholder="/var/log 或 ~"
            class="flex-1 bg-transparent text-slate-200 outline-none font-mono"
            @keydown.enter.prevent="submitPath"
            @keydown.esc.prevent="editingPath = false"
            @blur="editingPath = false"
          />
          <div v-else class="flex items-center gap-1 text-slate-300 overflow-x-auto no-scrollbar flex-1">
            <span
              @click="navigateTo('/')"
              class="hover:text-white cursor-pointer px-1 py-0.5 rounded hover:bg-surface-elevated font-semibold"
            >
              /
            </span>
            <template v-for="(seg, idx) in pathSegments" :key="idx">
              <span class="text-slate-600">/</span>
              <span
                @click="navigateToSegment(idx)"
                :class="idx === pathSegments.length - 1 ? 'text-brand-400 font-bold' : 'hover:text-white text-slate-300'"
                class="cursor-pointer px-1.5 py-0.5 rounded hover:bg-surface-elevated truncate max-w-[120px]"
              >
                {{ seg }}
              </span>
            </template>
          </div>
          <button @click="startEditPath" class="text-slate-500 hover:text-white p-0.5 rounded transition-colors ml-2 shrink-0" title="直接输入绝对路径跳转">
            <PenLine class="w-3.5 h-3.5" />
          </button>
          <button @click="copyPath" class="text-slate-500 hover:text-white p-0.5 rounded transition-colors ml-1 shrink-0" title="复制完整路径">
            <Copy class="w-3.5 h-3.5" />
          </button>

          <!-- 常用目录书签 -->
          <div class="relative shrink-0">
            <button
              @click="showBookmarks = !showBookmarks"
              class="text-slate-500 hover:text-amber-400 p-0.5 rounded transition-colors ml-1 shrink-0"
              title="常用目录快捷书签"
            >
              <Bookmark class="w-3.5 h-3.5" />
            </button>
            <div
              v-if="showBookmarks"
              class="absolute right-0 top-full mt-1.5 w-52 bg-surface-sidebar border border-surface-border rounded-lg shadow-xl z-30 py-1 text-xs"
            >
              <div
                v-for="b in settings.bookmarks"
                :key="b.id"
                @click="jumpBookmark(b.path)"
                class="px-2.5 py-1.5 hover:bg-surface-elevated text-slate-300 hover:text-white cursor-pointer flex items-center justify-between gap-2"
              >
                <span class="truncate">{{ b.label }}</span>
                <span class="text-[10px] text-slate-500 font-mono truncate max-w-[90px]">{{ b.path }}</span>
              </div>
              <div v-if="settings.bookmarks.length === 0" class="px-2.5 py-2 text-[11px] text-slate-500">
                暂无书签，可在设置中心添加
              </div>
            </div>
          </div>
        </div>
      </div>

      <!-- 操作按钮：上传、新建、刷新、隐藏文件、终端联动 -->
      <div class="flex items-center gap-2 text-xs">
        <button
          @click="triggerUpload"
          class="flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-brand-500 hover:bg-brand-600 text-slate-950 font-semibold transition-all shadow-glow-emerald"
        >
          <Upload class="w-3.5 h-3.5 stroke-[2.5]" />
          <span>上传文件</span>
        </button>

        <button
          @click="openNewFolderPrompt"
          class="flex items-center gap-1.5 px-2.5 py-1.5 rounded-lg bg-surface-card hover:bg-surface-elevated border border-surface-border text-slate-300 hover:text-white transition-colors"
        >
          <FolderPlus class="w-3.5 h-3.5" />
          <span>新建文件夹</span>
        </button>

        <button
          @click="createNewFile"
          class="flex items-center gap-1.5 px-2.5 py-1.5 rounded-lg bg-surface-card hover:bg-surface-elevated border border-surface-border text-slate-300 hover:text-white transition-colors"
        >
          <FilePlus class="w-3.5 h-3.5" />
          <span>新建文件</span>
        </button>

        <button
          @click="refreshFiles"
          class="p-1.5 rounded-lg bg-surface-card hover:bg-surface-elevated border border-surface-border text-slate-300 hover:text-white transition-colors"
          title="刷新目录"
        >
          <RefreshCw class="w-3.5 h-3.5" :class="{ 'animate-spin': loading }" />
        </button>

        <button
          @click="showHidden = !showHidden"
          :class="showHidden ? 'text-brand-400 bg-brand-500/10' : 'text-slate-300 bg-surface-card'"
          class="p-1.5 rounded-lg hover:bg-surface-elevated border border-surface-border transition-colors"
          title="显示/隐藏以点开头的文件"
        >
          <Eye class="w-3.5 h-3.5" />
        </button>

        <button
          @click="remoteSearchOpen = !remoteSearchOpen"
          :class="remoteSearchOpen ? 'text-cyan-300 bg-cyan-500/15 border-cyan-500/40' : 'text-slate-300 bg-surface-card border-surface-border hover:text-white hover:bg-surface-elevated'"
          class="flex items-center gap-1.5 px-2.5 py-1.5 rounded-lg border transition-colors"
          title="在远端目录递归搜索文件名或文件内容"
        >
          <Search class="w-3.5 h-3.5" />
          <span>远端搜索</span>
        </button>

        <button
          @click="$emit('open-in-terminal', currentPath)"
          class="flex items-center gap-1.5 px-2.5 py-1.5 rounded-lg bg-surface-card hover:bg-surface-elevated border border-surface-border text-slate-300 hover:text-white transition-colors"
          title="在此目录打开终端"
        >
          <Terminal class="w-3.5 h-3.5 text-emerald-400" />
          <span>在终端打开</span>
        </button>

        <button
          @click="$emit('switch-to-terminal')"
          class="flex items-center gap-1.5 px-2.5 py-1.5 rounded-lg bg-surface-card hover:bg-surface-elevated border border-surface-border hover:border-brand-500/40 text-slate-200 transition-colors"
          title="切换回终端分栏工作区"
        >
          <Columns2 class="w-3.5 h-3.5 text-cyan-400" />
          <span>终端分栏</span>
        </button>
      </div>
    </div>

    <!-- 多选操作栏 -->
    <div
      v-if="selectedFileNames.size > 0"
      class="h-9 px-4 flex items-center justify-between bg-brand-500/10 border-b border-brand-500/20 text-xs shrink-0"
    >
      <span class="text-brand-300 font-medium">已选中 {{ selectedFileNames.size }} 项</span>
      <div class="flex items-center gap-2">
        <button
          @click="compressSelected('tar.gz')"
          class="flex items-center gap-1.5 px-2.5 py-1 rounded-md bg-surface-card hover:bg-surface-elevated border border-surface-border text-purple-300 transition-colors"
          title="将选中项打包为 .tar.gz"
        >
          <Archive class="w-3.5 h-3.5" />
          <span>压缩 .tar.gz</span>
        </button>
        <button
          @click="compressSelected('zip')"
          class="flex items-center gap-1.5 px-2.5 py-1 rounded-md bg-surface-card hover:bg-surface-elevated border border-surface-border text-purple-300 transition-colors"
          title="将选中项打包为 .zip"
        >
          <Archive class="w-3.5 h-3.5" />
          <span>压缩 .zip</span>
        </button>
        <button
          @click="downloadSelected"
          class="flex items-center gap-1.5 px-2.5 py-1 rounded-md bg-surface-card hover:bg-surface-elevated border border-surface-border text-cyan-400 transition-colors"
        >
          <Download class="w-3.5 h-3.5" />
          <span>下载选中</span>
        </button>
        <button
          @click="deleteSelected"
          class="flex items-center gap-1.5 px-2.5 py-1 rounded-md bg-surface-card hover:bg-surface-elevated border border-surface-border text-rose-400 transition-colors"
        >
          <Trash2 class="w-3.5 h-3.5" />
          <span>删除选中</span>
        </button>
        <button
          @click="selectedFileNames.clear()"
          class="px-2.5 py-1 rounded-md text-surface-subtle hover:text-white transition-colors"
        >
          取消选择
        </button>
      </div>
    </div>

    <!-- 远端递归搜索面板（与下方当前目录纯前端过滤框区分） -->
    <RemoteSearchPanel
      v-if="remoteSearchOpen"
      :session-id="activeSessionId"
      :base-dir="currentPath"
      @close="remoteSearchOpen = false"
      @navigate="navigateTo"
      @edit-file="(p, line) => $emit('edit-file', p, line)"
      @tail-file="(p) => $emit('tail-file', p)"
      @toast="(msg, type) => $emit('toast', msg, type)"
    />

    <!-- 名称过滤 -->
    <div class="h-10 px-4 flex items-center gap-2 border-b border-surface-border bg-surface-base shrink-0">
      <Search class="w-3.5 h-3.5 text-slate-500 shrink-0" />
      <input
        v-model="filterText"
        type="text"
        spellcheck="false"
        placeholder="按名称过滤当前目录"
        class="w-56 bg-surface-card border border-surface-border rounded-lg px-2.5 py-1 text-xs text-slate-200 placeholder:text-slate-600 outline-none focus:border-brand-500 font-mono"
      />
      <span v-if="filterText" class="text-[11px] font-mono text-slate-500">{{ visibleFiles.length }} 项匹配</span>
      <button
        v-if="filterText"
        @click="filterText = ''"
        class="text-[11px] text-slate-500 hover:text-white px-1.5 py-0.5 rounded hover:bg-surface-elevated transition-colors"
      >
        清除
      </button>
    </div>

    <!-- SFTP 表格区域 -->
    <div class="flex-1 overflow-y-auto custom-scrollbar select-none">
      <table class="w-full text-left text-xs border-collapse">
        <thead class="sticky top-0 bg-surface-sidebar border-b border-surface-border text-[11px] font-mono text-slate-400 uppercase tracking-wider z-10">
          <tr>
            <th class="py-2.5 px-4 font-medium w-12 text-center">
              <input
                type="checkbox"
                :checked="isAllSelected"
                @change="toggleSelectAll"
                class="rounded bg-surface-card border-surface-border text-brand-500 focus:ring-0"
              />
            </th>
            <th class="py-2.5 px-4 font-medium">名称</th>
            <th class="py-2.5 px-4 font-medium w-28 text-right">大小</th>
            <th class="py-2.5 px-4 font-medium w-36 font-mono">权限 (chmod)</th>
            <th class="py-2.5 px-4 font-medium w-28">用户/组</th>
            <th class="py-2.5 px-4 font-medium w-40">修改时间</th>
            <th class="py-2.5 px-4 font-medium w-28 text-center">操作</th>
          </tr>
        </thead>
        <tbody class="divide-y divide-surface-border/40 font-mono">
          <tr
            v-for="file in visibleFiles"
            :key="file.name"
            @click="handleFileClick(file)"
            @dblclick="handleFileDoubleClick(file)"
            @contextmenu.prevent="openFileMenu($event, file)"
            class="sftp-row hover:bg-surface-card/60 transition-colors group cursor-pointer"
            :class="{ 'bg-brand-500/10': selectedFileNames.has(file.name) }"
            :title="file.name === '..' ? '返回上级目录' : file.isDir ? '双击进入目录' : file.editable ? '双击在线编辑' : '双击下载到本地'"
          >
            <td class="py-2.5 px-4 text-center" @click.stop>
              <input
                v-if="file.name !== '..'"
                type="checkbox"
                :checked="selectedFileNames.has(file.name)"
                @change="toggleSelectFile(file.name)"
                class="rounded bg-surface-card border-surface-border text-brand-500 focus:ring-0"
              />
            </td>
            <td class="py-2.5 px-4">
              <div class="flex items-center gap-2.5 font-medium" :class="file.isDir ? 'text-white' : 'text-slate-200'">
                <component :is="getFileIcon(file)" class="w-4 h-4 shrink-0" :class="getFileIconColor(file)" />
                <span :class="file.isDir ? 'hover:underline text-cyan-300 font-semibold' : 'text-slate-200'">{{ file.name }}</span>
              </div>
            </td>
            <td class="py-2.5 px-4 text-right text-slate-400 text-[11px]">{{ file.size }}</td>
            <td class="py-2.5 px-4 text-slate-400 text-[11px]">{{ file.permissions }}</td>
            <td class="py-2.5 px-4 text-slate-400 text-[11px]">{{ file.owner }}:{{ file.group }}</td>
            <td class="py-2.5 px-4 text-slate-400 text-[11px]">{{ file.modifiedTime }}</td>
            <td class="py-2.5 px-4 text-center" @click.stop>
              <div class="flex items-center justify-center gap-1 opacity-0 group-hover:opacity-100 transition-opacity">
                <button
                  v-if="!file.isDir"
                  @click="openFileSmart(file)"
                  class="p-1 rounded hover:bg-surface-elevated text-brand-400 hover:text-brand-300"
                  :title="file.sizeBytes > MAX_EDITABLE_FILE_BYTES ? '超过 8MB，以大日志流式预览打开' : '使用内置编辑器打开'"
                >
                  <Edit3 class="w-3.5 h-3.5" />
                </button>
                <button
                  v-if="file.name !== '..'"
                  @click="handleDownload(file)"
                  class="p-1 rounded hover:bg-surface-elevated text-cyan-400 hover:text-cyan-300"
                  :title="file.isDir ? '递归下载整个目录' : '下载至本地'"
                >
                  <Download class="w-3.5 h-3.5" />
                </button>
                <button
                  v-if="file.name !== '..'"
                  @click="handleDelete(file)"
                  class="p-1 rounded hover:bg-surface-elevated text-rose-400 hover:text-rose-300"
                  title="删除"
                >
                  <Trash2 class="w-3.5 h-3.5" />
                </button>
              </div>
            </td>
          </tr>

          <!-- 首次加载提示 -->
          <tr v-if="loading && files.length === 0">
            <td colspan="7" class="py-16 text-center text-xs text-slate-500 font-mono">
              <RefreshCw class="w-4 h-4 animate-spin inline mr-2 text-brand-400" />
              正在读取远端目录...
            </td>
          </tr>

          <!-- 空目录状态：后端总会返回 ".."，因此用是否有真实条目判断 -->
          <tr v-else-if="!loading && !hasRealEntries">
            <td colspan="7" class="py-16 text-center font-mono">
              <FolderOpen class="w-6 h-6 mx-auto mb-2 text-slate-600" />
              <div class="text-xs text-slate-400">此目录为空</div>
              <div class="text-[11px] text-slate-600 mt-1">
                {{ showHidden ? '也没有隐藏文件' : '若目录内只有隐藏文件，可点击右上角的眼睛图标查看' }}
              </div>
            </td>
          </tr>
        </tbody>
      </table>
    </div>

    <!-- 底部状态指示条 -->
    <div class="h-8 bg-surface-sidebar border-t border-surface-border px-4 flex items-center justify-between text-xs text-surface-subtle shrink-0">
      <div class="flex items-center gap-4">
        <span>{{ visibleFiles.length }} 项</span>
        <span class="text-slate-600">|</span>
        <span :class="selectedFileNames.size > 0 ? 'text-brand-400 font-semibold' : ''">
          {{ selectedFileNames.size > 0 ? `已选中 ${selectedFileNames.size} 项` : '未选中项目' }}
        </span>
      </div>
      <div class="flex items-center text-[11px] font-mono text-slate-500">
        <span v-if="loading" class="flex items-center gap-1.5 text-brand-400">
          <RefreshCw class="w-3 h-3 animate-spin" />
          正在同步远端目录...
        </span>
        <span v-else :class="activeSessionId ? 'text-emerald-400' : 'text-amber-400'">
          {{ activeSessionId ? 'SFTP 通道已就绪' : '未建立 SSH 会话' }}
        </span>
      </div>
    </div>
    <!-- 文件行右键菜单 -->
    <ContextMenu
      :open="fileMenu.open"
      :x="fileMenu.x"
      :y="fileMenu.y"
      :items="fileMenuItems"
      @select="handleFileMenuSelect"
      @close="fileMenu.open = false"
    />
  </section>
</template>

<script setup lang="ts">
import { ref, computed, onMounted, onUnmounted, watch, nextTick } from 'vue'
import type { ContextMenuItem, HostItem, RemoteFileRef, SftpFileItem } from '@/types'
import {
  sftpReadDirApi,
  sftpMkdirApi,
  sftpRemoveFileApi,
  sftpHomeDirApi,
  sftpTouchApi,
  sftpRenameApi,
  sftpChmodApi,
  sftpChownApi,
  sftpStatApi,
  sftpCompressApi,
  sftpExtractApi
} from '@/api/tauri'
import { confirmDialog, promptDialog } from '@/composables/useDialog'
import { settings, groupById, groupColorOf } from '@/composables/useAppSettings'
import { MAX_EDITABLE_FILE_BYTES, defaultArchiveName, ensureArchiveExtension, isExtractableArchive } from '@/utils/archive'
import ContextMenu from '@/components/ContextMenu.vue'
import RemoteSearchPanel from '@/components/RemoteSearchPanel.vue'
import {
  Folder,
  FolderOpen,
  ChevronDown,
  Copy,
  Upload,
  FolderPlus,
  RefreshCw,
  Eye,
  Terminal,
  Edit3,
  Download,
  Trash2,
  CornerLeftUp,
  FileCode,
  FileText,
  Archive,
  ShieldCheck,
  File,
  Search,
  PenLine,
  Compass,
  Lock,
  Users,
  Info,
  FilePlus,
  Bookmark,
  Columns2,
  ScrollText,
  FolderArchive
} from 'lucide-vue-next'

const props = withDefaults(
  defineProps<{
    hosts?: HostItem[]
    currentHost?: HostItem
    activeSessionId?: string
    /** 传输完成后由父组件自增，触发目录刷新 */
    refreshSignal?: number
    initialPath?: string
  }>(),
  {
    hosts: () => [],
    initialPath: '~'
  }
)

const emit = defineEmits<{
  (e: 'select-host', host: HostItem): void
  (e: 'edit-file', fullPath: string, lineNumber?: number): void
  (e: 'tail-file', fullPath: string): void
  (e: 'download-file', file: SftpFileItem, remotePath: string): void
  (e: 'download-files', refs: RemoteFileRef[]): void
  (e: 'upload-trigger', remoteDir: string): void
  (e: 'open-in-terminal', path: string): void
  (e: 'switch-to-terminal'): void
  (e: 'update:current-path', path: string): void
  (e: 'toast', msg: string, type: 'info' | 'success' | 'warning' | 'error'): void
}>()

const showBookmarks = ref(false)
const remoteSearchOpen = ref(false)

const showHostDropdown = ref(false)
// 进入视图后由 sftp_home_dir 解析为远端家目录
const currentPath = ref('/')
const files = ref<SftpFileItem[]>([])
const loading = ref(false)
const showHidden = ref(false)
const selectedFileNames = ref<Set<string>>(new Set())
const filterText = ref('')

// 路径直输
const editingPath = ref(false)
const pathBuffer = ref('/')
const pathInputRef = ref<HTMLInputElement | null>(null)

const joinPath = (dir: string, name: string) => (dir === '/' ? `/${name}` : `${dir}/${name}`)

/** 从 "-rw-r--r-- (644)" 中提取八进制位 */
const currentOctal = (permissions: string) => {
  const m = permissions.match(/\((\d{3,4})\)/)
  return m ? m[1] : '644'
}

const pathSegments = computed(() => {
  return currentPath.value.split('/').filter(Boolean)
})

const visibleFiles = computed(() => {
  const q = filterText.value.trim().toLowerCase()
  return files.value.filter(f => {
    if (!showHidden.value && f.isHidden) return false
    if (!q) return true
    return f.name.toLowerCase().includes(q)
  })
})

// 当前选中的非 ".." 项（基于全量列表，避免过滤时丢失已选项）
const selectedFiles = computed(() =>
  files.value.filter(f => f.name !== '..' && selectedFileNames.value.has(f.name))
)

// 除 ".." 外是否有真实条目，用于空目录空状态
const hasRealEntries = computed(() => visibleFiles.value.some(f => f.name !== '..'))

// 远端家目录（失败时保留当前路径）
const resolveHome = async () => {
  if (!props.activeSessionId) return
  try {
    const home = await sftpHomeDirApi(props.activeSessionId)
    if (home) currentPath.value = home
  } catch (err) {
    console.warn('sftp_home_dir failed:', err)
  }
}

const isAllSelected = computed(() => {
  const selectable = visibleFiles.value.filter(f => f.name !== '..')
  return selectable.length > 0 && selectable.every(f => selectedFileNames.value.has(f.name))
})

// 慢的旧列目录不能盖掉后发的结果，否则刚传上的文件会从列表里消失。
let listSeq = 0
let isUnmounted = false

const loadFiles = async () => {
  // 没有会话时不发请求，避免出现"会话不存在"的报错
  if (!props.activeSessionId) {
    listSeq++
    files.value = []
    selectedFileNames.value.clear()
    loading.value = false
    return
  }

  const seq = ++listSeq
  const sessionId = props.activeSessionId
  const path = currentPath.value
  loading.value = true
  try {
    const list = await sftpReadDirApi(sessionId, path)
    if (isUnmounted || seq !== listSeq || sessionId !== props.activeSessionId) return
    files.value = list
    selectedFileNames.value.clear()
  } catch (err: any) {
    if (isUnmounted || seq !== listSeq || sessionId !== props.activeSessionId) return
    emit('toast', `加载目录失败: ${err?.message || err}`, 'error')
  } finally {
    if (!isUnmounted && seq === listSeq) loading.value = false
  }
}

const navigateTo = (path: string) => {
  currentPath.value = path
  emit('update:current-path', path)
  loadFiles()
}

const jumpBookmark = async (path: string) => {
  showBookmarks.value = false
  let target = path
  if ((path === '~' || path.startsWith('~/')) && props.activeSessionId) {
    const home = await sftpHomeDirApi(props.activeSessionId).catch(() => '')
    if (home) {
      target = path === '~' ? home : `${home.replace(/\/+$/, '')}/${path.slice(2)}`
    }
  }
  navigateTo(target)
}

/** 路径直输：支持 ~ 与 ~/xxx 自动展开为家目录 */
const startEditPath = () => {
  pathBuffer.value = currentPath.value
  editingPath.value = true
  nextTick(() => {
    pathInputRef.value?.focus()
    pathInputRef.value?.select()
  })
}

const submitPath = async () => {
  editingPath.value = false
  const input = pathBuffer.value.trim()
  if (!input) return

  let target = input
  if ((input === '~' || input.startsWith('~/')) && props.activeSessionId) {
    const home = await sftpHomeDirApi(props.activeSessionId).catch(() => '')
    if (home) {
      target = input === '~' ? home : `${home.replace(/\/+$/, '')}/${input.slice(2)}`
    }
  }

  if (!target.startsWith('/')) {
    emit('toast', '请输入以 / 开头的绝对路径（支持 ~ 表示家目录）', 'warning')
    return
  }
  navigateTo(target)
}

const navigateToSegment = (idx: number) => {
  const target = '/' + pathSegments.value.slice(0, idx + 1).join('/')
  navigateTo(target)
}

const openFileSmart = (file: SftpFileItem) => {
  const fullPath = joinPath(currentPath.value, file.name)
  if (file.sizeBytes > MAX_EDITABLE_FILE_BYTES) {
    emit('toast', `${file.name} 超过 8MB，已自动切换为流式大日志预览模式`, 'info')
    emit('tail-file', fullPath)
    return
  }
  emit('edit-file', fullPath)
}

const handleFileClick = (file: SftpFileItem) => {
  if (file.isDir) {
    if (file.name === '..') {
      const segs = pathSegments.value.slice(0, -1)
      navigateTo('/' + segs.join('/'))
    } else {
      navigateTo(joinPath(currentPath.value, file.name))
    }
  } else if (file.editable) {
    openFileSmart(file)
  }
  // 不可编辑文件单击不做任何事，避免误触下载；改用双击
}

// 双击：目录进入、可编辑或超 8MB 文件打开编辑器/大日志预览、其余文件直接下载
const handleFileDoubleClick = (file: SftpFileItem) => {
  if (file.isDir || file.editable) return
  if (file.sizeBytes > MAX_EDITABLE_FILE_BYTES && /\.(log|txt|out|err|json|csv|sql)$/i.test(file.name)) {
    openFileSmart(file)
    return
  }
  handleDownload(file)
}

const switchHost = (host: HostItem) => {
  showHostDropdown.value = false
  emit('select-host', host)
}

const copyPath = () => {
  navigator.clipboard?.writeText(currentPath.value)
  emit('toast', `已复制路径: ${currentPath.value}`, 'success')
}

const refreshFiles = () => {
  loadFiles()
}

const triggerUpload = () => {
  emit('upload-trigger', currentPath.value)
}

const openNewFolderPrompt = async () => {
  if (!props.activeSessionId) {
    emit('toast', '尚未建立 SSH 会话，无法创建目录', 'warning')
    return
  }
  const name = await promptDialog({
    title: '新建文件夹',
    message: '将在当前目录下创建文件夹：',
    detail: currentPath.value,
    input: { label: '文件夹名称', placeholder: 'new_folder', value: '', required: true },
    confirmText: '创建'
  })
  if (!name) return

  if (name.includes('/')) {
    emit('toast', '文件夹名称不能包含 "/"', 'warning')
    return
  }

  try {
    await sftpMkdirApi(props.activeSessionId, joinPath(currentPath.value, name))
    emit('toast', `已新建文件夹: ${name}`, 'success')
    loadFiles()
  } catch (e: any) {
    emit('toast', `新建文件夹失败: ${e?.message || e}`, 'error')
  }
}

const handleDownload = (file: SftpFileItem) => {
  emit('download-file', file, joinPath(currentPath.value, file.name))
}

// 批量下载：文件与目录均支持（目录由后端递归下载）
const downloadSelected = () => {
  const refs = selectedFiles.value.map(f => ({ file: f, remotePath: joinPath(currentPath.value, f.name) }))
  if (refs.length === 0) {
    emit('toast', '请先选择要下载的文件或目录', 'warning')
    return
  }
  emit('download-files', refs)
}

// 批量删除：后端递归删除目录
const deleteSelected = async () => {
  if (!props.activeSessionId) {
    emit('toast', '尚未建立 SSH 会话，无法删除', 'warning')
    return
  }
  const targets = selectedFiles.value
  if (targets.length === 0) return
  const label = targets.length === 1 ? targets[0].name : `${targets.length} 项`
  const hasDir = targets.some(t => t.isDir)
  const group = groupById(props.currentHost?.group || '')
  const confirmed = await confirmDialog({
    title: '删除远端文件',
    variant: 'danger',
    message: group.danger
      ? `确定要在高风险环境「${group.label}」删除 ${label} 吗？此操作不可撤销。`
      : `确定要删除 ${label} 吗？此操作不可撤销。`,
    detail:
      (hasDir
        ? `其中包含目录，目录内的所有内容都会被递归删除。\n\n${targets.map(t => t.name + (t.isDir ? '/' : '')).join('\n')}`
        : currentPath.value) +
      (group.danger ? `\n\n主机：${props.currentHost?.username}@${props.currentHost?.host}:${props.currentHost?.port}` : ''),
    confirmText: '删除',
    cancelText: '取消'
  })
  if (!confirmed) return

  const sessionId = props.activeSessionId
  let failed = 0
  for (const file of targets) {
    try {
      await sftpRemoveFileApi(sessionId, joinPath(currentPath.value, file.name))
    } catch (e: any) {
      failed++
      emit('toast', `删除 ${file.name} 失败: ${e?.message || e}`, 'error')
    }
  }
  selectedFileNames.value.clear()
  await loadFiles()
  if (failed === 0) emit('toast', `已删除 ${label}`, 'success')
  else emit('toast', `${label} 中有 ${failed} 项删除失败`, 'error')
}

const handleDelete = async (file: SftpFileItem) => {
  if (!props.activeSessionId) {
    emit('toast', '尚未建立 SSH 会话，无法删除', 'warning')
    return
  }
  const group = groupById(props.currentHost?.group || '')
  const confirmed = await confirmDialog({
    title: file.isDir ? '删除远端目录' : '删除远端文件',
    variant: 'danger',
    message: group.danger
      ? `确定要在高风险环境「${group.label}」删除 ${file.name} 吗？此操作不可撤销。`
      : `确定要删除 ${file.name} 吗？此操作不可撤销。`,
    detail: file.isDir
      ? `目录内的所有内容都会被递归删除。\n\n${joinPath(currentPath.value, file.name)}`
      : joinPath(currentPath.value, file.name),
    confirmText: '删除',
    cancelText: '取消'
  })
  if (!confirmed) return

  try {
    await sftpRemoveFileApi(props.activeSessionId, joinPath(currentPath.value, file.name))
    emit('toast', `已删除 ${file.name}`, 'success')
    await loadFiles()
  } catch (e: any) {
    emit('toast', `删除失败: ${e?.message || e}`, 'error')
  }
}

const toggleSelectAll = (e: Event) => {
  const checked = (e.target as HTMLInputElement).checked
  if (checked) {
    visibleFiles.value.forEach(f => {
      if (f.name !== '..') selectedFileNames.value.add(f.name)
    })
  } else {
    selectedFileNames.value.clear()
  }
}

const toggleSelectFile = (name: string) => {
  if (selectedFileNames.value.has(name)) {
    selectedFileNames.value.delete(name)
  } else {
    selectedFileNames.value.add(name)
  }
}

const getFileIcon = (file: SftpFileItem) => {
  if (file.name === '..') return CornerLeftUp
  if (file.isDir) return Folder
  if (file.name.endsWith('.conf') || file.name.endsWith('.yaml') || file.name.endsWith('.json')) return FileCode
  if (file.name.endsWith('.log')) return FileText
  if (file.name.endsWith('.tar.gz') || file.name.endsWith('.zip')) return Archive
  if (file.name.endsWith('.crt') || file.name.endsWith('.key')) return ShieldCheck
  return File
}

const getFileIconColor = (file: SftpFileItem) => {
  if (file.name === '..') return 'text-slate-400'
  if (file.isDir) return 'text-amber-400 fill-amber-400/20'
  if (file.name.endsWith('.conf') || file.name.endsWith('.yaml')) return 'text-brand-400'
  if (file.name.endsWith('.log')) return 'text-blue-400'
  if (file.name.endsWith('.tar.gz')) return 'text-purple-400'
  return 'text-slate-400'
}

// ==========================================
// 文件行右键菜单（重命名 / 权限 / 属主 / 属性）
// ==========================================
const fileMenu = ref({ open: false, x: 0, y: 0, target: null as SftpFileItem | null })

const openFileMenu = (event: MouseEvent, file: SftpFileItem) => {
  if (file.name === '..') return
  fileMenu.value = { open: true, x: event.clientX, y: event.clientY, target: file }
}

const fileMenuItems = computed<ContextMenuItem[]>(() => {
  const file = fileMenu.value.target
  if (!file) return []
  const items: ContextMenuItem[] = []
  const batchCount = selectedFileNames.value.has(file.name) ? selectedFileNames.value.size : 1
  const compressSuffix = batchCount > 1 ? `（已选 ${batchCount} 项）` : ''
  if (!file.isDir) {
    items.push({ key: 'edit', label: file.sizeBytes > MAX_EDITABLE_FILE_BYTES ? '流式预览（超过 8MB）' : '使用内置编辑器打开', icon: Edit3 })
    items.push({ key: 'tail', label: '流式预览 / 实时追踪 (Tail)', icon: ScrollText })
  }
  items.push({ key: 'download', label: file.isDir ? '下载整个目录' : '下载到本地', icon: Download })
  items.push({ divider: true })
  items.push({ key: 'compress-targz', label: `压缩为 .tar.gz${compressSuffix}`, icon: Archive })
  items.push({ key: 'compress-zip', label: `压缩为 .zip${compressSuffix}`, icon: Archive })
  if (!file.isDir && isExtractableArchive(file.name)) {
    items.push({ key: 'extract-here', label: '解压到当前目录', icon: FolderArchive })
    items.push({ key: 'extract-subdir', label: '解压到同名文件夹', icon: FolderArchive })
  }
  items.push({ divider: true })
  items.push({ key: 'rename', label: '重命名', icon: Compass })
  items.push({ key: 'chmod', label: '修改权限', icon: Lock })
  items.push({ key: 'chown', label: '修改属主/属组', icon: Users })
  items.push({ key: 'copy-path', label: '复制绝对路径', icon: Copy })
  items.push({ key: 'props', label: '属性', icon: Info })
  items.push({ divider: true })
  items.push({ key: 'delete', label: '删除', icon: Trash2, danger: true })
  return items
})

const runCompress = async (names: string[], format: 'tar.gz' | 'zip') => {
  if (!props.activeSessionId || names.length === 0) return
  const input = await promptDialog({
    title: `压缩为 .${format}`,
    message: `将 ${names.length === 1 ? names[0] : `${names.length} 项`} 打包到当前目录：`,
    detail: currentPath.value,
    input: {
      label: '归档文件名',
      value: defaultArchiveName(names, format),
      placeholder: defaultArchiveName(names, format),
      required: true
    },
    confirmText: '开始压缩'
  })
  if (!input) return
  const archiveName = ensureArchiveExtension(input, format)
  emit('toast', `正在远端压缩 ${archiveName}...`, 'info')
  try {
    const outPath = await sftpCompressApi(props.activeSessionId, currentPath.value, names, archiveName, format, false)
    emit('toast', `压缩完成: ${outPath}`, 'success')
    await loadFiles()
  } catch (e: any) {
    const msg = String(e?.message || e)
    if (msg.startsWith('ARCHIVE_EXISTS:')) {
      const ok = await confirmDialog({
        title: '归档文件已存在',
        variant: 'warning',
        message: `${archiveName} 已存在，是否覆盖？`,
        detail: msg.slice('ARCHIVE_EXISTS:'.length),
        confirmText: '覆盖压缩',
        cancelText: '取消'
      })
      if (!ok) return
      try {
        const outPath = await sftpCompressApi(props.activeSessionId, currentPath.value, names, archiveName, format, true)
        emit('toast', `压缩完成: ${outPath}`, 'success')
        await loadFiles()
      } catch (retryErr: any) {
        emit('toast', `压缩失败: ${retryErr?.message || retryErr}`, 'error')
      }
      return
    }
    emit('toast', msg, 'error')
  }
}

const compressSelected = async (format: 'tar.gz' | 'zip') => {
  const names = selectedFiles.value.map(f => f.name)
  if (names.length === 0) return
  await runCompress(names, format)
}

const runExtract = async (file: SftpFileItem, createSubdir: boolean) => {
  if (!props.activeSessionId) return
  const fullPath = joinPath(currentPath.value, file.name)
  emit('toast', `正在远端解压 ${file.name}...`, 'info')
  try {
    const dest = await sftpExtractApi(props.activeSessionId, fullPath, currentPath.value, createSubdir)
    emit('toast', `解压完成: ${dest}`, 'success')
    await loadFiles()
  } catch (e: any) {
    emit('toast', String(e?.message || e), 'error')
  }
}

const handleFileMenuSelect = async (item: ContextMenuItem) => {
  const file = fileMenu.value.target
  if (!file || !item.key) return
  switch (item.key) {
    case 'download': handleDownload(file); break
    case 'edit': openFileSmart(file); break
    case 'tail': emit('tail-file', joinPath(currentPath.value, file.name)); break
    case 'compress-targz': {
      const names = selectedFileNames.value.has(file.name) ? selectedFiles.value.map(f => f.name) : [file.name]
      await runCompress(names, 'tar.gz')
      break
    }
    case 'compress-zip': {
      const names = selectedFileNames.value.has(file.name) ? selectedFiles.value.map(f => f.name) : [file.name]
      await runCompress(names, 'zip')
      break
    }
    case 'extract-here': await runExtract(file, false); break
    case 'extract-subdir': await runExtract(file, true); break
    case 'copy-path':
      await navigator.clipboard.writeText(joinPath(currentPath.value, file.name))
      emit('toast', '已复制绝对路径到剪贴板', 'success')
      break
    case 'rename': await renameFile(file); break
    case 'chmod': await changePermissions(file); break
    case 'chown': await changeOwnership(file); break
    case 'props': await showProperties(file); break
    case 'delete': await handleDelete(file); break
  }
}

const renameFile = async (file: SftpFileItem) => {
  if (!props.activeSessionId) return
  const input = await promptDialog({
    title: file.isDir ? '重命名目录' : '重命名文件',
    message: `为 ${file.name} 输入新名称：`,
    detail: joinPath(currentPath.value, file.name),
    input: { label: '新名称', value: file.name, placeholder: file.name, required: true },
    confirmText: '重命名'
  })
  if (!input) return
  const newName = input.trim()
  if (!newName || newName === file.name) return
  if (newName.includes('/') || newName === '.' || newName === '..') {
    emit('toast', '名称无效（不能包含 "/"）', 'warning')
    return
  }

  const from = joinPath(currentPath.value, file.name)
  const target = joinPath(currentPath.value, newName)
  let overwrite = false
  const existing = await sftpStatApi(props.activeSessionId, target).catch(() => null)
  if (existing) {
    overwrite = await confirmDialog({
      title: '目标已存在',
      variant: 'warning',
      message: `${newName} 已存在，确定要覆盖吗？`,
      detail: target,
      confirmText: '覆盖',
      cancelText: '取消'
    })
    if (!overwrite) return
  }

  try {
    await sftpRenameApi(props.activeSessionId, from, target, overwrite)
    emit('toast', `已重命名为 ${newName}`, 'success')
    await loadFiles()
  } catch (e: any) {
    emit('toast', `重命名失败: ${e?.message || e}`, 'error')
  }
}

const changePermissions = async (file: SftpFileItem) => {
  if (!props.activeSessionId) return
  const input = await promptDialog({
    title: '修改权限',
    message: `修改 ${file.name} 的权限位（八进制）：`,
    detail: `${joinPath(currentPath.value, file.name)}\n当前: ${file.permissions}`,
    input: {
      label: '权限（3~4 位八进制）',
      value: currentOctal(file.permissions),
      placeholder: '755',
      required: true
    },
    confirmText: '应用'
  })
  if (!input) return
  const mode = input.trim()
  if (!/^[0-7]{3,4}$/.test(mode)) {
    emit('toast', '权限格式不正确，请输入 3~4 位八进制（如 644、0755）', 'warning')
    return
  }
  try {
    await sftpChmodApi(props.activeSessionId, joinPath(currentPath.value, file.name), parseInt(mode, 8))
    emit('toast', `已修改 ${file.name} 权限为 ${mode}`, 'success')
    await loadFiles()
  } catch (e: any) {
    emit('toast', `修改权限失败: ${e?.message || e}`, 'error')
  }
}

const changeOwnership = async (file: SftpFileItem) => {
  if (!props.activeSessionId) return
  const input = await promptDialog({
    title: '修改属主 / 属组',
    message: `修改 ${file.name} 的属主/属组（数字 id）：`,
    detail: `${joinPath(currentPath.value, file.name)}\n当前: uid=${file.owner} gid=${file.group}\n格式 uid:gid，留空表示不修改该项`,
    input: { label: 'uid:gid', value: '', placeholder: '例如 1000:1000', required: true },
    confirmText: '应用'
  })
  if (input === null) return

  const [uidStr, gidStr] = input.trim().split(':')
  const parseId = (s?: string): number | undefined | 'invalid' => {
    if (s === undefined || s.trim() === '') return undefined
    return /^\d+$/.test(s.trim()) ? Number(s.trim()) : 'invalid'
  }
  const uid = parseId(uidStr)
  const gid = parseId(gidStr)
  if (uid === 'invalid' || gid === 'invalid') {
    emit('toast', 'uid / gid 必须是数字', 'warning')
    return
  }
  if (uid === undefined && gid === undefined) {
    emit('toast', '未填写 uid 或 gid', 'warning')
    return
  }

  try {
    await sftpChownApi(props.activeSessionId, joinPath(currentPath.value, file.name), uid, gid)
    emit('toast', `已更新 ${file.name} 的属主/属组`, 'success')
    await loadFiles()
  } catch (e: any) {
    emit('toast', `修改属主失败: ${e?.message || e}`, 'error')
  }
}

const showProperties = async (file: SftpFileItem) => {
  const fullPath = joinPath(currentPath.value, file.name)
  const remote = props.activeSessionId
    ? await sftpStatApi(props.activeSessionId, fullPath).catch(() => null)
    : null
  const item = remote ?? file
  await confirmDialog({
    title: '文件属性',
    message: item.name,
    detail: [
      `路径: ${fullPath}`,
      `类型: ${item.isDir ? '目录' : '普通文件'}`,
      `大小: ${item.size}（${item.sizeBytes} 字节）`,
      `权限: ${item.permissions}`,
      `属主: uid=${item.owner}`,
      `属组: gid=${item.group}`,
      `修改时间: ${item.modifiedTime}`
    ].join('\n'),
    confirmText: '关闭',
    hideCancel: true
  })
}

/** 新建空白文件（工具栏可选，右键菜单已覆盖改名/权限/属主/属性） */
const createNewFile = async () => {
  if (!props.activeSessionId) {
    emit('toast', '尚未建立 SSH 会话，无法创建文件', 'warning')
    return
  }
  const name = await promptDialog({
    title: '新建空白文件',
    message: `在 ${currentPath.value} 下创建新文件：`,
    input: { label: '文件名', placeholder: '例如: app.log, config.yaml', required: true },
    confirmText: '创建'
  })
  if (!name || !name.trim()) return
  const fileName = name.trim()
  if (fileName.includes('/')) {
    emit('toast', '文件名不能包含 "/"', 'warning')
    return
  }
  try {
    await sftpTouchApi(props.activeSessionId, joinPath(currentPath.value, fileName))
    emit('toast', `文件「${fileName}」创建成功`, 'success')
    await loadFiles()
  } catch (e: any) {
    emit('toast', `创建失败: ${e?.message || e}`, 'error')
  }
}

onMounted(async () => {
  if (props.initialPath && props.initialPath !== '~' && props.initialPath !== '/') {
    currentPath.value = props.initialPath
  } else if (props.activeSessionId) {
    await resolveHome()
  }
  loadFiles()
})

// 传输完成后刷新当前目录，让新上传/下载的文件立刻可见。
// 批量传输时每个文件都会触发一次：合并防抖，避免重复读目录与重复报错。
let refreshTimer: ReturnType<typeof setTimeout> | null = null

const clearRefreshTimer = () => {
  if (refreshTimer) clearTimeout(refreshTimer)
  refreshTimer = null
}

// 主机/会话切换后重新解析家目录并加载
watch(
  () => [props.activeSessionId, props.currentHost?.id].join('|'),
  async () => {
    clearRefreshTimer()
    const sid = props.activeSessionId
    if (!sid) {
      await loadFiles()
      return
    }
    if (props.initialPath && props.initialPath !== '~' && props.initialPath !== '/') {
      currentPath.value = props.initialPath
    } else {
      currentPath.value = '/'
      await resolveHome()
      if (isUnmounted || sid !== props.activeSessionId) return
    }
    loadFiles()
  }
)

defineExpose({
  jumpToPath: navigateTo,
  getCurrentPath: () => currentPath.value,
  refresh: loadFiles
})

watch(
  () => props.refreshSignal,
  (val, old) => {
    if (val === undefined || old === undefined) return
    if (!props.activeSessionId) return
    clearRefreshTimer()
    refreshTimer = setTimeout(() => {
      refreshTimer = null
      if (!isUnmounted && props.activeSessionId) void loadFiles()
    }, 250)
  }
)

onUnmounted(() => {
  isUnmounted = true
  listSeq++
  clearRefreshTimer()
})
</script>
