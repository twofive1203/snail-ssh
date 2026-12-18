<template>
  <div class="h-screen w-screen flex flex-col bg-surface-base text-slate-100 font-sans antialiased overflow-hidden select-none">
    <!-- 1. 现代化顶栏 (含主机会话多标签栏) -->
    <TitleBar
      :active-transfers-count="activeTransfersCount"
      :transfer-speed="currentTransferSpeed"
      :sessions="sessions"
      :active-session-id="activeSessionId"
      @select-session="handleSelectSession"
      @close-session="handleCloseSession"
      @open-palette="paletteOpen = true"
      @toggle-transfers="toggleTransfers"
      @open-new-host="openNewHostModal"
      @open-settings="openSettings"
      @close-window="handleCloseWindow"
    />

    <!-- 2. 主体工作区 -->
    <div class="flex flex-1 overflow-hidden relative">
      <!-- 视图 A: 服务器资产管理 (activeSessionId === 'hosts') -->
      <div v-show="activeSessionId === 'hosts'" class="flex flex-1 overflow-hidden">
        <!-- 主机分类侧边栏 -->
        <Sidebar
          :active-view="currentActiveView"
          :selected-group="selectedGroup"
          :total-hosts="hosts.length"
          :active-sessions-count="sshSessionCount"
          :group-counts="groupCounts"
          :recent-hosts="recentHostItems"
          @switch-view="handleSidebarSwitchView"
          @filter-group="val => selectedGroup = val"
          @connect-host="handleConnectSsh"
          @open-vault="vaultOpen = true"
          @open-tunnels="tunnelsOpen = true"
          @open-settings="openSettings"
        />

        <!-- 主机资产管理视图 / 本地目录列表。两者都留在资产壳里，侧边栏不卸掉。 -->
        <main class="flex-1 flex flex-col overflow-hidden bg-surface-base relative">
          <HostManager
            v-show="assetPage === 'hosts'"
            :hosts="hosts"
            :selected-group="selectedGroup"
            @connect-ssh="handleConnectSsh"
            @connect-sftp="handleConnectSftp"
            @edit-host="handleEditHost"
            @delete-host="handleDeleteHost"
            @open-new-host="openNewHostModal"
            @import-export="importOpen = true"
            @reorder-hosts="handleReorderHosts"
          />
          <LocalFolderManager
            v-show="assetPage === 'local-folders'"
            @open-folder="openCatalogFolder"
            @open-home="openHomeFolder"
            @toast="triggerToast"
          />
        </main>
      </div>

      <!-- 视图 B: 主机会话协同工作区 (左侧树形文件 + 右侧交互终端 / 全屏 SFTP) -->
      <SessionWorkspace
        v-for="s in hostSessions"
        :key="s.id"
        :ref="el => setWorkspaceRef(s.id, el)"
        v-show="s.id === activeSessionId"
        :session="s"
        :hosts="hosts"
        :is-active="s.id === activeSessionId"
        :refresh-signal="s.sftpRefreshSignal ?? 0"
        @switch-terminal-tab="(idx: number) => s.activeTerminalIndex = idx"
        @close-terminal-tab="(idx: number) => handleCloseSessionTerminalTab(s, idx)"
        @add-terminal-tab="() => handleAddTerminalTab(s)"
        @duplicate-terminal-tab="() => handleDuplicateTerminalTab(s)"
        @reconnect-terminal-tab="(idx: number) => handleReconnectTerminalTab(s, idx)"
        @cancel-auto-reconnect="(idx: number) => handleCancelAutoReconnect(s, idx)"
        @rename-terminal-tab="(idx: number) => handleRenameTerminalTab(s, idx)"
        @copy-terminal-info="(idx: number, kind: 'ip' | 'login' | 'ssh-command') => handleCopyTerminalInfo(s, idx, kind)"
        @close-other-terminal-tabs="(idx: number) => handleCloseOtherTerminalTabs(s, idx)"
        @close-tabs-after="(idx: number) => handleCloseTerminalTabsAfter(s, idx)"
        @session-closed="(tabId: string, reason: string) => handleSessionClosed(s, tabId, reason)"
        @zmodem-offer="(payload: ZmodemOfferPayload) => handleZmodemOffer(s, payload)"
        @zmodem-done="(payload: ZmodemDonePayload) => handleZmodemDone(payload)"
        @edit-file="(path: string, line?: number) => handleOpenEditor(s, path, line)"
        @tail-file="(path: string) => handleOpenLogViewer(s, path)"
        @download-file="(file: SftpFileItem, path: string) => handleDownloadFile(s, file, path)"
        @download-files="(refs: RemoteFileRef[]) => handleDownloadFiles(s, refs)"
        @upload-trigger="(dir: string) => handleUploadTrigger(s, dir)"
        @select-host="handleConnectSsh"
        @toast="triggerToast"
      />

      <LocalWorkspace
        v-if="localWorkspace"
        v-show="localWorkspace.id === activeSessionId"
        :session="localWorkspace"
        :is-active="localWorkspace.id === activeSessionId"
        @switch-terminal-tab="(idx: number) => { if (localWorkspace) localWorkspace.activeTerminalIndex = idx }"
        @close-terminal-tab="(idx: number) => localWorkspace && handleCloseLocalTab(localWorkspace, idx)"
        @add-terminal-tab="handleAddLocalTab"
        @reconnect-terminal-tab="(idx: number) => handleReconnectLocalTab(idx)"
        @rename-terminal-tab="(idx: number) => localWorkspace && handleRenameLocalTab(localWorkspace, idx)"
        @close-other-terminal-tabs="(idx: number) => handleCloseOtherLocalTabs(idx)"
        @close-tabs-after="(idx: number) => handleCloseLocalTabsAfter(idx)"
        @session-closed="handleLocalSessionClosed"
        @show-folder-list="showLocalFolderList"
        @toast="triggerToast"
      />

      <!-- 传输任务浮动抽屉 -->
      <TransferDrawer
        :open="transfersOpen"
        :tasks="transferTasks"
        @close="closeTransfers"
        @clear-completed="handleClearCompletedTasks"
        @remove-task="handleRemoveTask"
        @pause-task="handlePauseTask"
        @resume-task="handleResumeTask"
        @cancel-task="handleCancelTask"
        @retry-task="handleRetryTask"
      />
    </div>

    <!-- 弹窗 1: 新建/编辑服务器 / 快速连接 -->
    <HostModal
      :open="hostModalVisible"
      :host-data="editingHost"
      :hosts="hosts"
      :mode="hostModalMode"
      @close="closeHostModal"
      @save="handleSaveHost"
      @connect-quick="handleQuickConnect"
      @toast="triggerToast"
    />
    <KeyVaultModal :open="vaultOpen" @close="vaultOpen = false" @toast="triggerToast" @use-key="useVaultKey" />
    <TunnelModal :open="tunnelsOpen" :hosts="hosts" @close="tunnelsOpen = false" @toast="triggerToast" />
    <ImportExportModal :open="importOpen" :hosts="hosts" @close="importOpen = false" @toast="triggerToast" @imported="loadHosts" />
    <AuthPromptModal :prompt="authPrompt" @done="authPrompt = null" />

    <!-- 弹窗 2: 在线文件代码编辑器 -->
    <EditorModal
      :open="editorOpen"
      :file-path="editingFilePath"
      :session-id="currentEditingSessionId"
      :initial-line="editingInitialLine"
      @close="editorOpen = false"
      @toast="triggerToast"
    />

    <!-- 弹窗 2.5: 大日志流式预览与实时追踪 (Tail) -->
    <LogViewerModal
      :open="logViewerOpen"
      :file-path="logViewerFilePath"
      :session-id="logViewerSessionId"
      @close="logViewerOpen = false"
      @download-file="handleDownloadFromLogViewer"
      @toast="triggerToast"
    />

    <!-- 弹窗 3: 全局命令面板 (Ctrl+K) -->
    <CommandPalette
      :open="paletteOpen"
      :hosts="hosts"
      :recents="recentHostItems"
      :has-active-ssh="!!activeHostSession"
      :active-group-id="activeHostSession?.host.group"
      @close="paletteOpen = false"
      @select-host="handleConnectSsh"
      @action="handlePaletteAction"
      @open-local-folder="openLocalFolderById"
      @run-snippet="handleRunPaletteSnippet"
    />

    <!-- 弹窗 4: 应用内确认 / 文本输入（替代原生 confirm / prompt） -->
    <DialogHost />

    <!-- 弹窗 5: 设置中心（终端外观 / 片段 / 书签 / 分组 / 右键菜单 / 快捷键） -->
    <SettingsModal
      :open="settingsOpen"
      :initial-tab="settingsTab"
      @close="settingsOpen = false"
      @toast="triggerToast"
    />

    <!-- 拖拽上传：全屏目标高亮 + 跟随鼠标的提示标签（pointer-events-none 不干扰命中判定） -->
    <div
      v-if="dragActive && dragTargetHint"
      class="fixed inset-0 z-[55] pointer-events-none border-2 border-brand-500/70 bg-brand-500/5"
    ></div>
    <div
      v-if="dragActive"
      class="fixed z-[60] pointer-events-none"
      :style="{ left: dragCursor.x + 'px', top: dragCursor.y + 'px' }"
    >
      <div
        class="px-3 py-1.5 rounded-lg text-xs font-medium shadow-2xl border whitespace-nowrap"
        :class="dragTargetHint
          ? 'bg-brand-500 text-white border-brand-400'
          : 'bg-surface-sidebar/95 text-slate-300 border-surface-border'"
      >
        {{ dragTargetHint || '请拖拽到文件树、SFTP 列表或已连接的终端区域' }}
      </div>
    </div>

    <!-- 全局 Toast 提示组件 -->
    <Toast :messages="toastList" @dismiss="dismissToast" />
  </div>
</template>

<script setup lang="ts">
import { ref, reactive, computed, watch, defineAsyncComponent, onMounted, onBeforeUnmount } from 'vue'
import { getCurrentWindow } from '@tauri-apps/api/window'
import TitleBar from '@/components/TitleBar.vue'
import Sidebar from '@/components/Sidebar.vue'
import HostManager from '@/components/HostManager.vue'
import LocalFolderManager from '@/components/LocalFolderManager.vue'
import SessionWorkspace from '@/components/SessionWorkspace.vue'
import LocalWorkspace from '@/components/LocalWorkspace.vue'
import TransferDrawer from '@/components/TransferDrawer.vue'
import CommandPalette from '@/components/CommandPalette.vue'
import HostModal from '@/components/HostModal.vue'
import AuthPromptModal from '@/components/AuthPromptModal.vue'
import DialogHost from '@/components/DialogHost.vue'
import Toast from '@/components/Toast.vue'

// 低频弹窗改为异步分包，减小主入口 JS 体积
const KeyVaultModal = defineAsyncComponent(() => import('@/components/KeyVaultModal.vue'))
const TunnelModal = defineAsyncComponent(() => import('@/components/TunnelModal.vue'))
const ImportExportModal = defineAsyncComponent(() => import('@/components/ImportExportModal.vue'))
const EditorModal = defineAsyncComponent(() => import('@/components/EditorModal.vue'))
const LogViewerModal = defineAsyncComponent(() => import('@/components/LogViewerModal.vue'))
const SettingsModal = defineAsyncComponent(() => import('@/components/SettingsModal.vue'))
import { confirmDialog, promptDialog, dialogState } from '@/composables/useDialog'
import { useRecentHosts, MAX_RECENT_DISPLAY } from '@/composables/useRecentHosts'
import { loadSettings, groupById, settings, settingsLoaded } from '@/composables/useAppSettings'
import type { AuthPromptEvent, FileDragDropEvent, HostItem, HostSession, LocalFolderItem, LocalWorkspace as LocalWorkspaceSession, RemoteFileRef, SftpFileItem, SnippetItem, TerminalTab, TransferContext, TransferTask, ToastMessage, TrustedEndpoint, WorkspaceSession, ZmodemDonePayload, ZmodemOfferPayload } from '@/types'
import { isHostSession, isLocalWorkspace } from '@/types'
import { splitShellArgs } from '@/utils/shellArgs'
import { LOCAL_HOME_FOLDER_ID, folderLabelFromPath, pathCompareKey, sameLocalPath } from '@/utils/localFolder'
import { parseHostKeyError } from '@/utils/hostKey'
import { detectDangerousCommand } from '@/utils/commandSafety'
import { matchesShortcut } from '@/utils/shortcuts'
import { quoteLocalPathsForShell } from '@/utils/snippetTemplate'
import {
  getHostsApi,
  saveHostApi,
  deleteHostApi,
  reorderHostsApi,
  createSshSessionApi,
  writeSshSessionApi,
  onSshAuthPrompt,
  onForwardStatus,
  submitSshAuthPromptApi,
  closeSshSessionApi,
  createLocalSessionApi,
  writeLocalSessionApi,
  closeLocalSessionApi,
  onExplorerLaunch,
  takeExplorerLaunchNoticesApi,
  probeHostInfoApi,
  sftpHomeDirApi,
  sftpUploadPathApi,
  sftpDownloadPathApi,
  sftpTransferControlApi,
  setZmodemEnabledApi,
  zmodemAcceptUploadApi,
  zmodemAcceptDownloadApi,
  zmodemCancelApi,
  onSftpProgress,
  onFileDragDrop,
  pickLocalFiles,
  pickSavePath,
  pickDirectory,
  isTauri
} from '@/api/tauri'

// 核心多会话状态
const activeSessionId = ref<string>(isTauri() ? 'hosts' : 'session-demo-144')
/** 资产壳里的页。不是会话，不能写进 activeSessionId，否则侧边栏会跟着卸掉。 */
const assetPage = ref<'hosts' | 'local-folders'>('hosts')
const selectedGroup = ref<string>('all')

// 分组和资产页写进 settings.json。SSH 会话本身不恢复：进程退出后连接已经没了。
watch(settingsLoaded, (loaded) => {
  if (!loaded) return
  const group = settings.selectedGroup?.trim()
  if (group) selectedGroup.value = group
  if (settings.assetPage === 'hosts' || settings.assetPage === 'local-folders') {
    assetPage.value = settings.assetPage
  }
})
watch(selectedGroup, (value) => {
  if (!settingsLoaded.value || settings.selectedGroup === value) return
  settings.selectedGroup = value
})
watch(assetPage, (value) => {
  if (!settingsLoaded.value || settings.assetPage === value) return
  settings.assetPage = value
})

const showLocalFolderList = () => {
  assetPage.value = 'local-folders'
  activeSessionId.value = 'hosts'
}

// 数据状态
const hosts = ref<HostItem[]>([])

// 浏览器端演示用的初始会话（还原与截图一致的初始呈现）
const demoSession: HostSession = {
  id: 'session-demo-144',
  hostId: 'prod-k8s-master-01',
  host: {
    id: 'prod-k8s-master-01',
    name: 'quickea144',
    host: '47.98.112.24',
    port: 22,
    username: 'root',
    authType: 'key',
    group: 'production',
    tags: ['k8s', 'master'],
    os: 'ubuntu',
    osName: 'Ubuntu 22.04 LTS',
    status: 'online',
    ping: '24ms',
    cpu: 28,
    mem: 64,
    disk: 42,
    updatedAt: '2分钟前'
  },
  title: 'quickea144',
  terminalTabs: [
    {
      id: 'tab-0',
      uiId: 'ui-tab-0',
      hostId: 'prod-k8s-master-01',
      title: '终端 1',
      sub: 'root@47.98.112.24',
      connected: true
    }
  ],
  activeTerminalIndex: 0,
  sftpSessionId: 'session-demo-144',
  currentPath: '~',
  sidebarCollapsed: false,
  sidebarWidth: 280,
  viewMode: 'list',
  remoteMonitorOpen: true
}

const sessions = ref<WorkspaceSession[]>(isTauri() ? [] : [demoSession])
const hostSessions = computed(() => sessions.value.filter(isHostSession))
const localWorkspace = computed(() => sessions.value.find(isLocalWorkspace) ?? null)
const sshSessionCount = computed(() => hostSessions.value.length)
const activeHostSession = computed<HostSession | null>(
  () => hostSessions.value.find(s => s.id === activeSessionId.value) ?? null
)
const workspaceRefs = new Map<string, InstanceType<typeof SessionWorkspace>>()
const setWorkspaceRef = (sessionId: string, el: unknown) => {
  if (el) workspaceRefs.set(sessionId, el as InstanceType<typeof SessionWorkspace>)
  else workspaceRefs.delete(sessionId)
}
const LOCAL_WORKSPACE_ID = 'local'

/** 终端标签的稳定 UI 标识：重连换后端会话 id 时 xterm 实例与回显历史不丢 */
const makeTabUiId = () => `ui-tab-${Date.now()}-${Math.random().toString(36).slice(2, 8)}`

// 传输队列
const transfersOpen = ref(false)
const transferTasks = ref<TransferTask[]>([])

/** 全部任务结束后等待时长：够看清完成状态与速度，又不至于让面板一直占着右下角 */
const TRANSFER_AUTO_HIDE_DELAY = 5000
let transferAutoHideTimer: number | null = null

// 弹窗状态
const paletteOpen = ref(false)
const hostModalOpen = ref(false)
const quickConnectOpen = ref(false)
const editingHost = ref<HostItem | null>(null)
const editorOpen = ref(false)
const editingFilePath = ref('')
const editingInitialLine = ref<number | undefined>(undefined)
const currentEditingSessionId = ref('')
const logViewerOpen = ref(false)
const logViewerFilePath = ref('')
const logViewerSessionId = ref('')
const logViewerHostSession = ref<HostSession | null>(null)
const settingsOpen = ref(false)
const settingsTab = ref<string | undefined>(undefined)
const vaultOpen = ref(false)
const tunnelsOpen = ref(false)
const importOpen = ref(false)
const authPrompt = ref<AuthPromptEvent | null>(null)
let authUnlisten: (() => void) | undefined
let forwardUnlisten: (() => void) | undefined
let explorerUnlisten: (() => void) | undefined

// Toast 状态
const toastList = ref<ToastMessage[]>([])

// 计算属性
const activeTransfersCount = computed(() => {
  return transferTasks.value.filter(t => t.status === 'running' || t.status === 'paused').length
})

const currentTransferSpeed = computed(() => {
  const running = transferTasks.value.find(t => t.status === 'running')
  return running ? running.speed : '0 B/s'
})

const cancelTransferAutoHide = () => {
  if (transferAutoHideTimer !== null) {
    window.clearTimeout(transferAutoHideTimer)
    transferAutoHideTimer = null
  }
}

/** 收起面板。自动收起时传 `pruneCompleted`：面板不再可见，「已完成」卡片已无回看机会，
 *  直接清掉；失败 / 取消保留给用户重试。手动点 ✕ 只折叠、不动记录，不做隐式删除。 */
const closeTransfers = (pruneCompleted = false) => {
  cancelTransferAutoHide()
  transfersOpen.value = false
  if (pruneCompleted) transferTasks.value = transferTasks.value.filter(t => t.status !== 'completed')
}

const toggleTransfers = () => {
  if (transfersOpen.value) {
    closeTransfers()
    return
  }
  // 用户主动打开时取消本轮倒计时，避免刚点开就被自动收起
  cancelTransferAutoHide()
  transfersOpen.value = true
}

/** 只在「有任务 → 全部结束」的下降沿排一次倒计时；暂停中的任务也算活跃，不会收起。
 *  有失败记录时保持面板展开：失败 toast 3.2s 就消失，面板再跟着收起会让用户错过原因。 */
watch(activeTransfersCount, (count, prev) => {
  if (count > 0) {
    cancelTransferAutoHide()
    return
  }
  const hasFailed = transferTasks.value.some(t => t.status === 'failed')
  if (prev > 0 && settings.transferPanelAutoHide && !hasFailed) {
    cancelTransferAutoHide()
    transferAutoHideTimer = window.setTimeout(() => {
      transferAutoHideTimer = null
      if (activeTransfersCount.value > 0) return
      closeTransfers(true)
    }, TRANSFER_AUTO_HIDE_DELAY)
  }
})

// 用户在设置里关掉自动收起时，立刻停掉已经排队的倒计时
watch(() => settings.transferPanelAutoHide, (enabled) => {
  if (!enabled) cancelTransferAutoHide()
})

// Zmodem 全局开关同步到 Rust 侧输出泵
watch(() => settings.zmodemEnabled, (enabled) => {
  void setZmodemEnabledApi(enabled !== false).catch(() => {})
})

const groupCounts = computed(() => {
  const counts: Record<string, number> = {}
  hosts.value.forEach(h => {
    counts[h.group] = (counts[h.group] || 0) + 1
  })
  return counts
})

// ==========================================
// 快速连接 & 最近连接
// ==========================================
const { recents, touchRecent } = useRecentHosts()

/** 最近连接中已被删除的主机需要过滤掉，且只展示前 N 条 */
const recentHostItems = computed<HostItem[]>(() =>
  recents.value
    .map(r => hosts.value.find(h => h.id === r.hostId))
    .filter((h): h is HostItem => !!h)
    .slice(0, MAX_RECENT_DISPLAY)
)

const hostModalVisible = computed(() => hostModalOpen.value || quickConnectOpen.value)
const hostModalMode = computed<'edit' | 'new' | 'quick'>(() =>
  quickConnectOpen.value ? 'quick' : editingHost.value ? 'edit' : 'new'
)

// 动作方法
const triggerToast = (text: string, type: 'info' | 'success' | 'warning' | 'error' = 'info') => {
  const item: ToastMessage = { id: 'toast-' + Date.now() + Math.random(), text, type }
  toastList.value.push(item)
  if (type !== 'error') {
    setTimeout(() => dismissToast(item.id), 3200)
  }
}

const dismissToast = (id: string) => {
  toastList.value = toastList.value.filter(t => t.id !== id)
}

const handleSelectSession = (sessionId: string) => {
  // 顶栏「主机资产」必须回到主机列表。只改 activeSessionId 会把用户留在目录页。
  if (sessionId === 'hosts') assetPage.value = 'hosts'
  activeSessionId.value = sessionId
}

const currentActiveView = computed(() => {
  if (activeSessionId.value === 'hosts') {
    return assetPage.value === 'local-folders' ? 'local-folders' : 'hosts'
  }
  const current = sessions.value.find(s => s.id === activeSessionId.value)
  if (current && isHostSession(current) && current.workspaceMode === 'sftp') return 'sftp'
  return 'terminal'
})

const handleSidebarSwitchView = (v: string) => {
  if (v === 'hosts') {
    assetPage.value = 'hosts'
    activeSessionId.value = 'hosts'
    return
  }
  if (v === 'local-folders') {
    showLocalFolderList()
    return
  }
  const hostsOnly = hostSessions.value
  if (v === 'terminal' || v === 'sftp') {
    if (hostsOnly.length === 0) {
      triggerToast(
        v === 'sftp'
          ? '暂无进行中的会话，请先连接一台服务器或点击卡片 SFTP'
          : '暂无进行中的会话，请先连接一台服务器',
        'info'
      )
      return
    }
    const current = hostsOnly.find(s => s.id === activeSessionId.value) || hostsOnly[0]
    current.workspaceMode = v === 'sftp' ? 'sftp' : 'split'
    activeSessionId.value = current.id
    return
  }
  if (hostsOnly.length > 0) activeSessionId.value = hostsOnly[0].id
}

// 加载服务器数据
const loadHosts = async () => {
  hosts.value = await getHostsApi()
}

/** 拖拽排序：先改内存里的数组，再把 id 顺序写回 hosts.json。失败则还原。 */
const handleReorderHosts = async (ids: string[]) => {
  const previous = hosts.value.slice()
  const byId = new Map(previous.map(host => [host.id, host]))
  const next: HostItem[] = []
  const seen = new Set<string>()
  for (const id of ids) {
    const host = byId.get(id)
    if (!host || seen.has(id)) continue
    next.push(host)
    seen.add(id)
  }
  for (const host of previous) {
    if (!seen.has(host.id)) next.push(host)
  }
  hosts.value = next
  try {
    await reorderHostsApi(next.map(host => host.id))
  } catch (err) {
    hosts.value = previous
    triggerToast(`保存主机顺序失败: ${err}`, 'error')
  }
}

// ==========================================
// SSH 会话建立、登录自动脚本与断线自动重连
// ==========================================
const probingHosts = new Set<string>()
const startupTimers = new Map<string, number>()
const reconnectTimers = new Map<string, number>()
const RECONNECT_BACKOFF_SEC = [2, 4, 8, 16, 30]

const clearStartupTimer = (uiId: string) => {
  const timer = startupTimers.get(uiId)
  if (timer !== undefined) {
    window.clearTimeout(timer)
    startupTimers.delete(uiId)
  }
}

const clearReconnectTimer = (uiId: string) => {
  const timer = reconnectTimers.get(uiId)
  if (timer !== undefined) {
    window.clearTimeout(timer)
    reconnectTimers.delete(uiId)
  }
}

/** 关键熔断条件：认证失败、密码错误、主机密钥不匹配/待确认、交互式 OTP、用户主动断开均不自动重连 */
const shouldBlockAutoReconnect = (host: HostItem, reason: string): boolean => {
  if (host.authType === 'keyboard') return true
  return /auth|password|passphrase|permission denied|publickey|host key|known_hosts|mitm|fingerprint|user cancelled|认证|密码|口令|密钥|指纹|权限被拒绝|主动断开|已取消/i.test(reason)
}

const cancelAutoReconnect = (tab: TerminalTab, markCancelled = true) => {
  clearReconnectTimer(tab.uiId)
  tab.reconnectNextAt = undefined
  if (markCancelled) {
    tab.autoReconnectCancelled = true
    tab.reconnectAttempt = 0
  }
}

const handleCancelAutoReconnect = (session: HostSession, index: number) => {
  const tab = session.terminalTabs[index]
  if (!tab) return
  cancelAutoReconnect(tab, true)
  triggerToast(`已取消 ${tab.title} 的自动重连`, 'info')
}

/** 登录后自动执行启动脚本（高风险分组命中危险命令时弹出二次确认，绝不静默发送） */
const scheduleStartupCommand = (host: HostItem, session: HostSession, tab: TerminalTab) => {
  const raw = host.startupCommand?.trim()
  if (!raw) return
  clearStartupTimer(tab.uiId)
  const delay = Math.min(10000, Math.max(0, host.startupDelayMs ?? 500))
  const boundSessionId = tab.id
  const timer = window.setTimeout(async () => {
    startupTimers.delete(tab.uiId)
    if (!session.terminalTabs.includes(tab) || !tab.connected || tab.id !== boundSessionId) return

    const group = groupById(host.group)
    const danger = detectDangerousCommand(raw)
    if (danger && group.danger) {
      const ok = await confirmDialog({
        title: '高风险环境：确认执行登录启动脚本',
        variant: 'danger',
        message: `${group.label} 下的主机 ${host.name} 配置的启动脚本命中危险命令（${danger.label}），是否继续执行？`,
        detail: `${raw}\n\n确认后将发送到终端；取消则跳过本次自动执行。`,
        confirmText: '确认执行',
        cancelText: '跳过'
      })
      if (!ok) {
        triggerToast('已跳过高风险启动脚本', 'warning')
        return
      }
      // 弹窗确认期间标签可能已关闭或断开
      if (!session.terminalTabs.includes(tab) || !tab.connected || tab.id !== boundSessionId) return
    }

    const payload = raw.endsWith('\n') ? raw : raw + '\n'
    if (isTauri()) {
      try {
        await writeSshSessionApi(boundSessionId, payload)
      } catch (e: any) {
        triggerToast(`执行登录启动脚本失败: ${e?.message || e}`, 'warning')
      }
    } else {
      triggerToast(`[预览模式] 已触发启动脚本: ${raw.split('\n')[0]}`, 'info')
    }
  }, delay)
  startupTimers.set(tab.uiId, timer)
}

interface OpenSessionResult {
  sessionId: string | null
  error?: string
  /** 是否触发了不可自动重连的认证/主机密钥熔断错误 */
  fatal?: boolean
}

const openSessionDetailed = async (
  host: HostItem,
  options: { cols?: number; rows?: number; silentError?: boolean; nonInteractiveHostKey?: boolean } = {}
): Promise<OpenSessionResult> => {
  const { cols = 80, rows = 24, silentError = false, nonInteractiveHostKey = false } = options
  const trusted: TrustedEndpoint[] = []
  for (let attempt = 0; attempt < 8; attempt++) {
    try {
      const res = await createSshSessionApi(host, cols, rows, trusted, hosts.value)
      return { sessionId: res.sessionId }
    } catch (e: any) {
      const msg = String(e?.message || e)
      const challenge = parseHostKeyError(msg)
      if (!challenge) {
        if (!silentError) triggerToast(`SSH 连接失败: ${msg}`, 'error')
        return { sessionId: null, error: msg, fatal: shouldBlockAutoReconnect(host, msg) }
      }
      if (nonInteractiveHostKey) {
        return { sessionId: null, error: msg, fatal: true }
      }
      const where = challenge.host ? `${challenge.host}:${challenge.port ?? ''}` : `${host.host}:${host.port}`
      const proceed = await confirmDialog({
        title: challenge.kind === 'mismatch' ? '主机密钥不一致' : '首次连接该主机',
        variant: challenge.kind === 'mismatch' ? 'danger' : 'warning',
        message: challenge.kind === 'mismatch'
          ? `${where} 的主机密钥与 ~/.ssh/known_hosts 不一致。这可能是服务器重装，也可能是中间人攻击。`
          : `首次见到 ${where} 的主机密钥。是否只信任这一跳并写入 ~/.ssh/known_hosts？`,
        detail: `指纹：\n${challenge.fingerprint}${challenge.oldFingerprints.length ? `\n\n已知记录：\n${challenge.oldFingerprints.join('\n')}` : ''}`,
        confirmText: '信任这一跳并继续',
        cancelText: '取消连接'
      })
      if (!proceed || !challenge.host || challenge.port == null) {
        triggerToast('已取消连接：未信任主机密钥', 'warning')
        return { sessionId: null, error: '未信任主机密钥', fatal: true }
      }
      trusted.push({ host: challenge.host, port: challenge.port })
    }
  }
  triggerToast('跳板链路的主机密钥确认次数过多，已停止', 'error')
  return { sessionId: null, error: '主机密钥确认次数过多', fatal: true }
}

const openSession = async (host: HostItem, cols = 80, rows = 24): Promise<string | null> => {
  const res = await openSessionDetailed(host, { cols, rows })
  return res.sessionId
}

/** 排程下一次指数退避自动重连 */
const scheduleAutoReconnect = (session: HostSession, tab: TerminalTab, reason: string) => {
  if (!settings.autoReconnect || tab.autoReconnectCancelled) return
  if (shouldBlockAutoReconnect(session.host, reason)) return
  if (!session.terminalTabs.includes(tab)) return

  const maxAttempts = Math.min(20, Math.max(1, settings.autoReconnectMaxAttempts ?? 5))
  const nextAttempt = (tab.reconnectAttempt ?? 0) + 1
  if (nextAttempt > maxAttempts) {
    tab.reconnectNextAt = undefined
    triggerToast(`${tab.title} 自动重连已达上限（${maxAttempts} 次），请检查网络后手动重连`, 'warning')
    return
  }

  const delaySec = RECONNECT_BACKOFF_SEC[Math.min(nextAttempt - 1, RECONNECT_BACKOFF_SEC.length - 1)]
  tab.reconnectAttempt = nextAttempt
  tab.reconnectNextAt = Date.now() + delaySec * 1000
  clearReconnectTimer(tab.uiId)

  const timer = window.setTimeout(() => {
    reconnectTimers.delete(tab.uiId)
    const idx = session.terminalTabs.indexOf(tab)
    if (idx < 0 || tab.connected || tab.autoReconnectCancelled) return
    void handleReconnectTerminalTab(session, idx, { isAuto: true })
  }, delaySec * 1000)
  reconnectTimers.set(tab.uiId, timer)
}

// 连接成功后异步采集真实指标
const refreshHostMetrics = async (host: HostItem, sessionId: string) => {
  if (!isTauri() || probingHosts.has(host.id)) return
  probingHosts.add(host.id)
  try {
    const info = await probeHostInfoApi(sessionId)
    const updated: HostItem = {
      ...host,
      os: info.os || host.os,
      osName: info.osName || host.osName,
      cpu: info.cpu ?? host.cpu,
      mem: info.mem ?? host.mem,
      disk: info.disk ?? host.disk,
      ping: info.pingMs != null ? `${info.pingMs}ms` : host.ping,
      status: 'online',
      // 存 ISO 时间戳而不是「刚刚」：主机卡片靠它判断指标是否过期，
      // 不写时间就只能把几天前的 CPU/内存当成实时数据展示
      updatedAt: new Date().toISOString()
    }
    const idx = hosts.value.findIndex(h => h.id === host.id)
    if (idx < 0) return
    // 先更新本地列表再落盘，避免把快速连接的临时主机写进 hosts.json
    hosts.value[idx] = updated
    await saveHostApi(updated)
  } catch (e) {
    console.warn('probe_host_info failed:', e)
  } finally {
    probingHosts.delete(host.id)
  }
}

// 连接主机：支持指定初始工作区模式（'split' 为终端协同分栏，'sftp' 为独立全屏 SFTP）
const handleConnectHost = async (host: HostItem, mode: 'split' | 'sftp' = 'split') => {
  // 如果已存在该主机会话，直接激活并切换到指定模式
  const existing = hostSessions.value.find(s => s.hostId === host.id)
  if (existing) {
    existing.workspaceMode = mode
    activeSessionId.value = existing.id
    triggerToast(
      mode === 'sftp'
        ? `已切换至 ${existing.title} 的 SFTP 文件管理`
        : `已切换至会话: ${existing.title}`,
      'info'
    )
    return
  }

  triggerToast(
    mode === 'sftp'
      ? `正在建立 SFTP 连接至 ${host.name} (${host.host})...`
      : `正在建立 SSH 会话至 ${host.name} (${host.host})...`,
    'info'
  )

  let sessionId: string | null = null
  if (isTauri()) {
    sessionId = await openSession(host)
    if (!sessionId) return
  } else {
    sessionId = 'session-mock-' + Date.now()
  }

  const newSession: HostSession = {
    id: sessionId,
    hostId: host.id,
    host,
    title: host.name,
    terminalTabs: [
      {
        id: sessionId,
        uiId: makeTabUiId(),
        hostId: host.id,
        title: '终端 1',
        sub: `${host.username}@${host.host}`,
        connected: true
      }
    ],
    activeTerminalIndex: 0,
    sftpSessionId: sessionId,
    currentPath: '~',
    sidebarCollapsed: false,
    sidebarWidth: 280,
    viewMode: 'list',
    // 目录跟随已下移到终端标签页维度（TerminalTab.autoFollowTerminal）
    // 底部监控条是否默认展开由设置中心控制（默认开），关闭后仍可从文件树工具栏单独开启
    remoteMonitorOpen: settings.remoteMonitorEnabled,
    workspaceMode: mode
  }

  sessions.value.push(newSession)
  activeSessionId.value = newSession.id

  // 仅记录已入库主机的最近使用时间（临时主机不入列表）
  if (hosts.value.some(h => h.id === host.id)) touchRecent(host)

  triggerToast(
    mode === 'sftp'
      ? `已连通 ${host.name}，SFTP 文件系统就绪`
      : `已连通 ${host.name}，文件树与终端就绪`,
    'success'
  )
  refreshHostMetrics(host, sessionId)
  scheduleStartupCommand(host, newSession, newSession.terminalTabs[0])
}

const handleConnectSsh = (host: HostItem) => handleConnectHost(host, 'split')
const handleConnectSftp = (host: HostItem) => handleConnectHost(host, 'sftp')

// 快速连接：不落库，直接建立临时会话
const handleQuickConnect = async (host: HostItem) => {
  quickConnectOpen.value = false
  editingHost.value = null
  await handleConnectSsh(host)
}

// 关闭整个主机会话
const handleCloseSession = async (sessionId: string) => {
  const idx = sessions.value.findIndex(s => s.id === sessionId)
  if (idx < 0) return
  const s = sessions.value[idx]

  if (isLocalWorkspace(s)) {
    if (isTauri()) {
      await Promise.all(s.terminalTabs.map(t =>
        t.id.startsWith('local-') ? closeLocalSessionApi(t.id).catch(() => {}) : Promise.resolve()
      ))
    }
  } else {
    // 先清空 SFTP 绑定，避免关闭瞬间的延迟刷新或目录同步继续命中即将移除的后端会话
    s.sftpSessionId = ''
    s.terminalTabs.forEach(t => {
      clearStartupTimer(t.uiId)
      clearReconnectTimer(t.uiId)
      if (isTauri() && t.id.startsWith('ssh-')) closeSshSessionApi(t.id).catch(() => {})
    })
  }

  const currentIdx = sessions.value.findIndex(item => item.id === sessionId)
  if (currentIdx >= 0) sessions.value.splice(currentIdx, 1)
  if (activeSessionId.value === sessionId) {
    if (sessions.value.length > 0) {
      activeSessionId.value = sessions.value[Math.max(0, currentIdx - 1)].id
    } else {
      activeSessionId.value = 'hosts'
    }
  }
  triggerToast(`已关闭会话 ${s.title}`, 'info')
}

const localLaunchInput = (cwd: string | null) => ({
  program: settings.localShell.program.trim() || null,
  args: splitShellArgs(settings.localShell.args),
  cwd: cwd?.trim() || null,
  cols: 80,
  rows: 24
})

/** 清单里还在的目录用当前路径；删掉的目录用标签上的启动快照。主目录保留 id 始终传空 cwd。 */
const launchCwdForTab = (tab: TerminalTab): string | null => {
  if (tab.folderId === LOCAL_HOME_FOLDER_ID) return null
  if (tab.folderId) {
    const folder = settings.localFolders.find(item => item.id === tab.folderId)
    if (folder) return folder.path
  }
  return tab.cwd?.trim() || null
}

const lastLocalTabIndex = (session: LocalWorkspaceSession, folderId: string) => {
  let found = -1
  session.terminalTabs.forEach((tab, index) => {
    if (tab.folderId === folderId) found = index
  })
  return found
}

let openingLocalFolder = false

const openLocalTarget = async (target: { folderId: string; title: string; cwd: string | null }, forceNew = false) => {
  const existing = sessions.value.find(isLocalWorkspace)
  if (!forceNew && existing) {
    // 目录列表和资源管理器右键用的 folderId 不同，同一路径只聚焦已有标签。
    const wanted = target.cwd?.trim() || ''
    const byPath = wanted
      ? existing.terminalTabs.findIndex(tab => tab.cwd && sameLocalPath(tab.cwd, wanted))
      : -1
    const index = byPath >= 0 ? byPath : lastLocalTabIndex(existing, target.folderId)
    if (index >= 0) {
      existing.activeTerminalIndex = index
      activeSessionId.value = existing.id
      return
    }
  }
  if (openingLocalFolder) return
  openingLocalFolder = true
  try {
    if (!isTauri()) {
      const tab: TerminalTab = {
        id: `local-preview-${Date.now()}-${Math.random().toString(36).slice(2, 6)}`,
        uiId: makeTabUiId(),
        hostId: 'local',
        title: target.title,
        sub: '预览',
        connected: true,
        transport: 'local',
        folderId: target.folderId,
        cwd: target.cwd || ''
      }
      attachLocalTab(tab)
      return
    }

    let created: Awaited<ReturnType<typeof createLocalSessionApi>>
    try {
      created = await createLocalSessionApi(localLaunchInput(target.cwd))
    } catch (e: any) {
      triggerToast(`打开本地终端失败: ${e?.message || e}`, 'error')
      return
    }
    const tab: TerminalTab = {
      id: created.sessionId,
      uiId: makeTabUiId(),
      hostId: 'local',
      title: target.title,
      sub: created.label,
      connected: true,
      transport: 'local',
      shellKind: created.kind,
      folderId: target.folderId,
      cwd: target.cwd || ''
    }
    // 加号是在已有工作区上追加。创建期间工作区被关掉时，不能留下一个没挂上的进程。
    if (forceNew && !sessions.value.some(isLocalWorkspace)) {
      await closeLocalSessionApi(created.sessionId).catch(() => {})
      return
    }
    try {
      attachLocalTab(tab)
    } catch (e) {
      await closeLocalSessionApi(created.sessionId).catch(() => {})
      triggerToast('本地终端没能打开', 'error')
    }
  } finally {
    openingLocalFolder = false
  }
}

const attachLocalTab = (tab: TerminalTab) => {
  const existing = sessions.value.find(isLocalWorkspace)
  if (!existing) {
    const session: LocalWorkspaceSession = {
      kind: 'local',
      id: LOCAL_WORKSPACE_ID,
      title: '本地终端',
      terminalTabs: [tab],
      activeTerminalIndex: 0
    }
    sessions.value.push(session)
    activeSessionId.value = session.id
    return
  }
  existing.terminalTabs.push(tab)
  existing.activeTerminalIndex = existing.terminalTabs.length - 1
  activeSessionId.value = existing.id
}

const openCatalogFolder = (folder: LocalFolderItem) => {
  void openLocalTarget({ folderId: folder.id, title: folder.label, cwd: folder.path })
}

const openHomeFolder = () => {
  void openLocalTarget({ folderId: LOCAL_HOME_FOLDER_ID, title: '用户主目录', cwd: null })
}

const openLocalFolderById = (folderId: string) => {
  const folder = settings.localFolders.find(item => item.id === folderId)
  if (folder) openCatalogFolder(folder)
}

const handleCloseLocalTab = async (session: LocalWorkspaceSession, index: number) => {
  const tab = session.terminalTabs[index]
  if (!tab) return
  if (isTauri() && tab.id.startsWith('local-')) {
    await closeLocalSessionApi(tab.id).catch(() => {})
  }
  const current = sessions.value.find(item => item.id === session.id)
  if (!current || !isLocalWorkspace(current)) return
  current.terminalTabs.splice(index, 1)
  if (current.terminalTabs.length === 0) {
    const idx = sessions.value.findIndex(item => item.id === current.id)
    if (idx >= 0) sessions.value.splice(idx, 1)
    if (activeSessionId.value === current.id) {
      activeSessionId.value = sessions.value[Math.max(0, idx - 1)]?.id || 'hosts'
    }
    return
  }
  if (current.activeTerminalIndex >= current.terminalTabs.length) {
    current.activeTerminalIndex = current.terminalTabs.length - 1
  }
}

const handleAddLocalTab = async () => {
  const session = sessions.value.find(isLocalWorkspace)
  const tab = session?.terminalTabs[session.activeTerminalIndex]
  // 没有活动标签就不猜目录。加号不是「打开主目录」的入口。
  if (!session || !tab?.folderId) return
  await openLocalTarget({
    folderId: tab.folderId,
    title: tab.title,
    cwd: launchCwdForTab(tab)
  }, true)
}

const handleReconnectLocalTab = async (index: number) => {
  const session = sessions.value.find(isLocalWorkspace)
  const tab = session?.terminalTabs[index]
  if (!session || !tab || tab.reconnecting) return
  tab.reconnecting = true
  const oldId = tab.id
  const cwd = launchCwdForTab(tab)
  try {
    if (!isTauri()) {
      tab.connected = true
      tab.closeReason = undefined
      tab.cwd = cwd || ''
      return
    }
    if (oldId.startsWith('local-')) closeLocalSessionApi(oldId).catch(() => {})
    const created = await createLocalSessionApi(localLaunchInput(cwd))
    if (!session.terminalTabs.includes(tab)) {
      await closeLocalSessionApi(created.sessionId).catch(() => {})
      return
    }
    tab.id = created.sessionId
    tab.sub = created.label
    tab.shellKind = created.kind
    tab.connected = true
    tab.closeReason = undefined
    tab.cwd = cwd || ''
    triggerToast(`已重新打开 ${tab.title}`, 'success')
  } catch (e: any) {
    // 旧进程已经关掉。保留原标签和原会话 id，但标成失败，避免看起来还连着。
    tab.connected = false
    tab.closeReason = String(e?.message || e)
    triggerToast(`重新打开失败: ${e?.message || e}`, 'error')
  } finally {
    tab.reconnecting = false
  }
}

const handleRenameLocalTab = async (session: LocalWorkspaceSession, index: number) => {
  const tab = session.terminalTabs[index]
  if (!tab) return
  const name = await promptDialog({
    title: '重命名终端',
    message: '为终端设置显示名称',
    input: { label: '名称', value: tab.title, placeholder: '例如：构建、日志', required: true },
    confirmText: '保存'
  })
  if (!name) return
  tab.title = name.trim()
}

const handleCloseOtherLocalTabs = async (index: number) => {
  const session = sessions.value.find(isLocalWorkspace)
  if (!session) return
  for (let i = session.terminalTabs.length - 1; i >= 0; i--) {
    if (i !== index) await handleCloseLocalTab(session, i)
  }
  const current = sessions.value.find(isLocalWorkspace)
  if (current) current.activeTerminalIndex = 0
}

const handleCloseLocalTabsAfter = async (index: number) => {
  const session = sessions.value.find(isLocalWorkspace)
  if (!session) return
  for (let i = session.terminalTabs.length - 1; i > index; i--) {
    await handleCloseLocalTab(session, i)
  }
}

const handleLocalSessionClosed = (tabId: string, reason: string) => {
  const session = sessions.value.find(isLocalWorkspace)
  const tab = session?.terminalTabs.find(item => item.id === tabId)
  if (!tab || tab.reconnecting) return
  tab.connected = false
  tab.closeReason = reason
  triggerToast(`本地终端已退出: ${reason}`, 'warning')
}

// 远端断开
const handleSessionClosed = (session: HostSession, tabId: string, reason: string) => {
  const tab = session.terminalTabs.find(t => t.id === tabId)
  // 主动关闭的标签 / 已被重连替换的旧会话：找不到就不提示，避免误报断开
  if (!tab) return
  clearStartupTimer(tab.uiId)
  tab.connected = false
  tab.closeReason = reason
  // 重连流程本身就是先关旧会话：这时的断线事件属于预期，不弹提示
  if (tab.reconnecting) return
  triggerToast(`终端连接已断开: ${reason}`, 'warning')
  scheduleAutoReconnect(session, tab, reason)
}

/** 从剩余终端标签里挑一个仍可用于 SFTP 的会话 ID（优先当前已连接标签，其次其他已连接标签） */
const pickLiveSftpSessionId = (session: HostSession, excludeId?: string): string => {
  const candidates = session.terminalTabs.filter(t => t.id !== excludeId)
  const active = session.terminalTabs[session.activeTerminalIndex]
  if (active && active.id !== excludeId && active.connected && !active.reconnecting) {
    return active.id
  }
  const live = candidates.find(t => t.connected && !t.reconnecting)
  if (live) return live.id
  const idle = candidates.find(t => !t.reconnecting)
  return idle ? idle.id : ''
}

/** 按目标 SSH 会话反查所属主机工作区并只刷新该工作区，避免全局广播惊动后台其他会话 */
const findHostSessionBySessionId = (sessionId?: string): HostSession | undefined => {
  if (!sessionId) return undefined
  return sessions.value.find(
    (s): s is HostSession =>
      isHostSession(s)
      && (s.sftpSessionId === sessionId || s.id === sessionId || s.terminalTabs.some(t => t.id === sessionId))
  )
}

const bumpSessionSftpRefresh = (sessionId?: string) => {
  const target = findHostSessionBySessionId(sessionId)
  if (target) {
    target.sftpRefreshSignal = (target.sftpRefreshSignal ?? 0) + 1
  }
}

// 单会话内的终端管理
const handleCloseSessionTerminalTab = (session: HostSession, index: number) => {
  const tab = session.terminalTabs[index]
  if (!tab) return

  clearStartupTimer(tab.uiId)
  clearReconnectTimer(tab.uiId)
  const closedId = tab.id
  session.terminalTabs.splice(index, 1)
  if (session.terminalTabs.length === 0) {
    // 若该主机所有终端均关闭，先清空 SFTP 绑定再关会话，防止关闭瞬间再发目录请求
    session.sftpSessionId = ''
    if (isTauri() && closedId.startsWith('ssh-')) {
      closeSshSessionApi(closedId).catch(() => {})
    }
    handleCloseSession(session.id)
    return
  }

  if (session.activeTerminalIndex >= session.terminalTabs.length) {
    session.activeTerminalIndex = session.terminalTabs.length - 1
  }
  // 关闭的正是 SFTP 绑定的终端时，先迁移到剩余存活终端再关闭后端连接，避免文件树继续拿着已关闭 ID 报错
  if (session.sftpSessionId === closedId) {
    session.sftpSessionId = pickLiveSftpSessionId(session, closedId)
  }
  if (isTauri() && closedId.startsWith('ssh-')) {
    closeSshSessionApi(closedId).catch(() => {})
  }
}

const handleAddTerminalTab = async (session: HostSession) => {
  triggerToast(`正在为 ${session.host.name} 打开新终端...`, 'info')
  let newId = 'sub-mock-' + Date.now()
  if (isTauri()) {
    const resId = await openSession(session.host)
    if (!resId) return
    newId = resId
  }
  const idx = session.terminalTabs.length + 1
  const newTab: TerminalTab = {
    id: newId,
    uiId: makeTabUiId(),
    hostId: session.host.id,
    title: `终端 ${idx}`,
    sub: `${session.host.username}@${session.host.host}`,
    connected: true
  }
  session.terminalTabs.push(newTab)
  session.activeTerminalIndex = session.terminalTabs.length - 1
  if (!session.sftpSessionId) {
    session.sftpSessionId = newId
  }
  triggerToast(`终端 ${idx} 已就绪`, 'success')
  scheduleStartupCommand(session.host, session, newTab)
}

const handleDuplicateTerminalTab = (session: HostSession) => {
  handleAddTerminalTab(session)
}

/** 断线重连：只换后端会话 id，`uiId` 不变 —— 终端回显历史保留，文件区跟随切换 */
const handleReconnectTerminalTab = async (
  session: HostSession,
  index: number,
  options: { isAuto?: boolean } = {}
) => {
  const tab = session.terminalTabs[index]
  if (!tab || tab.reconnecting) return
  const isAuto = !!options.isAuto

  clearReconnectTimer(tab.uiId)
  clearStartupTimer(tab.uiId)
  tab.reconnectNextAt = undefined
  if (!isAuto) {
    // 手动触发「立即重连」重置取消标记与计数
    tab.autoReconnectCancelled = false
    tab.reconnectAttempt = 0
  }

  const oldId = tab.id
  const wasSftpOwner = session.sftpSessionId === oldId
  tab.reconnecting = true
  if (wasSftpOwner) {
    // 关闭旧会话前先把 SFTP 切到其他存活终端或置空，避免重连期间/失败后文件树继续请求已关闭的 oldId
    session.sftpSessionId = pickLiveSftpSessionId(session, oldId)
  }
  try {
    if (isTauri() && oldId.startsWith('ssh-')) {
      closeSshSessionApi(oldId).catch(() => {})
    }
    let newId = oldId
    if (isTauri()) {
      const res = await openSessionDetailed(session.host, {
        silentError: isAuto,
        nonInteractiveHostKey: isAuto
      })
      if (!res.sessionId) {
        tab.closeReason = res.error || tab.closeReason || '重连失败'
        if (isAuto) {
          if (res.fatal) {
            cancelAutoReconnect(tab, true)
            triggerToast(`已停止自动重连 ${tab.title}: ${tab.closeReason}`, 'error')
          } else {
            // 继续退避重试
            tab.reconnecting = false
            scheduleAutoReconnect(session, tab, tab.closeReason)
            return
          }
        } else {
          triggerToast(`重连 ${tab.title} 失败`, 'error')
        }
        return
      }
      newId = res.sessionId
    }
    // 重连期间标签可能被关掉：把刚建好的会话收掉，避免泄漏一条 SSH 连接
    if (!session.terminalTabs.includes(tab)) {
      if (isTauri() && newId.startsWith('ssh-')) closeSshSessionApi(newId).catch(() => {})
      return
    }
    tab.id = newId
    tab.connected = true
    tab.closeReason = undefined
    tab.reconnectAttempt = 0
    tab.reconnectNextAt = undefined
    tab.autoReconnectCancelled = false
    // 若重连期间无其他存活终端接管 SFTP，此时切到新会话；否则刷新关联 SFTP 目录
    if (!session.sftpSessionId) {
      session.sftpSessionId = newId
    } else {
      bumpSessionSftpRefresh(newId)
    }
    triggerToast(`已重新连接终端 ${tab.title}`, 'success')
    scheduleStartupCommand(session.host, session, tab)
  } finally {
    tab.reconnecting = false
  }
}

const handleRenameTerminalTab = async (session: HostSession, index: number) => {
  const tab = session.terminalTabs[index]
  if (!tab) return
  const name = await promptDialog({
    title: '重命名终端',
    message: `为终端设置显示名称`,
    input: { label: '名称', value: tab.title, placeholder: '例如：监控、日志', required: true },
    confirmText: '保存'
  })
  if (!name) return
  tab.title = name.trim()
}

const handleCopyTerminalInfo = async (session: HostSession, _index: number, kind: 'ip' | 'login' | 'ssh-command') => {
  const host = session.host
  const text = kind === 'ip'
    ? host.host
    : kind === 'login'
      ? `${host.username}@${host.host}`
      : `ssh -p ${host.port} ${host.username}@${host.host}`
  const label = kind === 'ip' ? 'IP 地址' : kind === 'login' ? '登录信息' : 'SSH 命令'
  await navigator.clipboard.writeText(text)
  triggerToast(`已复制${label}: ${text}`, 'success')
}

const handleCloseOtherTerminalTabs = (session: HostSession, index: number) => {
  const keep = session.terminalTabs[index]
  if (!keep) return
  for (let i = session.terminalTabs.length - 1; i >= 0; i--) {
    if (i !== index) handleCloseSessionTerminalTab(session, i)
  }
  session.activeTerminalIndex = 0
}

const handleCloseTerminalTabsAfter = (session: HostSession, index: number) => {
  for (let i = session.terminalTabs.length - 1; i > index; i--) {
    handleCloseSessionTerminalTab(session, i)
  }
}

// 主机增删改查
const openNewHostModal = () => {
  editingHost.value = null
  quickConnectOpen.value = false
  hostModalOpen.value = true
}

const openQuickConnect = () => {
  editingHost.value = null
  hostModalOpen.value = false
  quickConnectOpen.value = true
}

const closeHostModal = () => {
  hostModalOpen.value = false
  quickConnectOpen.value = false
}

const handleEditHost = (host: HostItem) => {
  editingHost.value = host
  quickConnectOpen.value = false
  hostModalOpen.value = true
}

const handleSaveHost = async (host: HostItem) => {
  await saveHostApi(host)
  await loadHosts()
  closeHostModal()
  triggerToast(`已保存服务器: ${host.name}`, 'success')
}

const handleDeleteHost = async (host: HostItem) => {
  const group = groupById(host.group)
  const confirmed = await confirmDialog({
    title: '删除服务器',
    variant: 'danger',
    message: group.danger
      ? `确定要从高风险分组「${group.label}」删除服务器 ${host.name} 吗？`
      : `确定要删除服务器 ${host.name} 吗？`,
    detail:
      `${host.username}@${host.host}:${host.port}\n` +
      '保存在系统钥匙串中的密码 / 私钥也会一并删除。\n\n' +
      (group.danger ? '注意：这是生产等高危分组，删除后需重新录入凭证才能恢复。' : '此操作不可撤销。'),
    confirmText: '删除',
    cancelText: '取消'
  })
  if (!confirmed) return

  await deleteHostApi(host.id)
  await loadHosts()
  triggerToast(`已移除主机: ${host.name}`, 'warning')
}

// 安全关闭窗口
const handleCloseWindow = async () => {
  const running = transferTasks.value.filter(t => t.status === 'running' || t.status === 'paused').length
  const activeSessCount = sessions.value.length

  if (running > 0 || activeSessCount > 0) {
    const parts: string[] = []
    if (running > 0) parts.push(`${running} 个传输任务正在执行`)
    if (activeSessCount > 0) parts.push(`${activeSessCount} 个会话仍处于连接状态`)
    const confirmed = await confirmDialog({
      title: '退出 SnailSSH',
      variant: 'warning',
      message: `当前${parts.join('，')}，确定要退出应用吗？`,
      confirmText: '退出',
      cancelText: '取消'
    })
    if (!confirmed) return
  }

  if (!isTauri()) return
  const local = sessions.value.find(isLocalWorkspace)
  if (local) {
    await Promise.all(local.terminalTabs.map(tab =>
      tab.id.startsWith('local-') ? closeLocalSessionApi(tab.id).catch(() => {}) : Promise.resolve()
    ))
  }
  try {
    await getCurrentWindow().close()
  } catch (e) {
    console.warn('Tauri window close error:', e)
  }
}

// 文件编辑、大日志预览与传输
const handleOpenEditor = (session: HostSession, filePath: string, lineNumber?: number) => {
  const sid = session.sftpSessionId ?? session.id
  if (!sid) {
    triggerToast('当前会话正在重连或已断开，暂时无法打开文件', 'warning')
    return
  }
  editingFilePath.value = filePath
  editingInitialLine.value = lineNumber
  currentEditingSessionId.value = sid
  editorOpen.value = true
}

const handleOpenLogViewer = (session: HostSession, filePath: string) => {
  const sid = session.sftpSessionId ?? session.id
  if (!sid) {
    triggerToast('当前会话正在重连或已断开，暂时无法预览日志', 'warning')
    return
  }
  logViewerFilePath.value = filePath
  logViewerSessionId.value = sid
  logViewerHostSession.value = session
  logViewerOpen.value = true
}

const handleDownloadFromLogViewer = (remotePath: string) => {
  const session = logViewerHostSession.value
  if (!session) return
  const name = remotePath.split('/').filter(Boolean).pop() || 'file.log'
  const dummyFile: SftpFileItem = {
    name,
    isDir: false,
    size: '-',
    sizeBytes: 0,
    permissions: '',
    owner: '',
    group: '',
    modifiedTime: '',
    editable: false,
    isHidden: name.startsWith('.')
  }
  void handleDownloadFile(session, dummyFile, remotePath)
}

const formatBytes = (bytes: number) => {
  if (!bytes) return '0 B'
  if (bytes < 1024) return `${bytes} B`
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`
  if (bytes < 1024 * 1024 * 1024) return `${(bytes / 1024 / 1024).toFixed(1)} MB`
  return `${(bytes / 1024 / 1024 / 1024).toFixed(2)} GB`
}

/** 比较两次传输是不是同一会话、同一本地文件、同一远端目标。斜杠差异不算不同路径。 */
const isSameTransfer = (a: TransferTask, b: TransferTask): boolean => {
  if (a.type !== b.type || !a.context || !b.context) return false
  const norm = (p: string) => p.replace(/\\/g, '/').replace(/\/+$/, '')
  return a.context.sessionId === b.context.sessionId
    && norm(a.context.localPath) === norm(b.context.localPath)
    && norm(a.context.remotePath) === norm(b.context.remotePath)
}

/** 传输卡片上的主机名。拖拽只有 sessionId，按会话、SFTP 会话或终端标签反查。 */
const transferHostLabel = (sessionId: string): string => {
  const session = sessions.value.find(s => {
    if (isLocalWorkspace(s)) return s.terminalTabs.some(t => t.id === sessionId)
    return s.id === sessionId
      || s.sftpSessionId === sessionId
      || s.terminalTabs.some(t => t.id === sessionId)
  })
  if (!session) return '未知主机'
  if (isHostSession(session)) return session.host.name || session.title || session.host.host
  return session.title || '本地终端'
}

/** 主机放在文件名前面：抽屉宽度不够时先截掉文件名，两台机器的同名文件仍能分开。 */
const transferTaskName = (action: '上传' | '下载', fileName: string, sessionId: string) =>
  `${action}: ${transferHostLabel(sessionId)} / ${fileName}`

/** 任务 ID 必须全局唯一：进度事件名 `sftp-progress-<taskId>` 与后端控制信号都按它索引。
 *  批量拖拽会在同一毫秒建出多个任务，仅用时间戳 + 小范围随机数会撞车，
 *  一旦撞车另一台主机的任务会收到别人的进度（表现为瞬间完成、内容却不对）。 */
let transferTaskSeq = 0
const makeTransferTaskId = (): string => {
  const uuid = globalThis.crypto?.randomUUID?.()
  if (uuid) return `task-${uuid}`
  // 老 webview 没有 randomUUID 时退化为时间戳 + 进程内自增序号，仍保证不重复
  transferTaskSeq += 1
  return `task-${Date.now()}-${transferTaskSeq}`
}

const createTransferTask = (
  name: string,
  type: 'upload' | 'download',
  size = '准备中...',
  context?: TransferContext
): TransferTask => {
  const task = reactive<TransferTask>({
    id: makeTransferTaskId(),
    name,
    type,
    progress: 0,
    speed: '准备中...',
    size,
    status: 'running',
    context
  })
  // 同路径再传时，抽屉会被上一次已结束的「传输完成」卡片占住。
  // 进行中 / 暂停的不动，只拿掉已结束的同身份记录，让新任务从 0% 开始显示进度。
  transferTasks.value = transferTasks.value.filter(
    existing => existing.status === 'running' || existing.status === 'paused' || !isSameTransfer(existing, task)
  )
  transferTasks.value.unshift(task)
  transfersOpen.value = true
  return task
}

const runTransfer = async (task: TransferTask, start: (taskId: string) => Promise<void>) => {
  // 重试/重放也从 running 起步（进度由后端按续传 offset 重新上报）
  task.status = 'running'
  task.speed = task.progress > 0 ? '继续中...' : '准备中...'

  const unlisten = await onSftpProgress(task.id, (payload) => {
    // 事件名已按 taskId 隔离；再按队列里的对象写，避免闭包拿到的代理和列表里的不是同一个。
    if (payload.taskId !== task.id) return
    const current = transferTasks.value.find(t => t.id === payload.taskId) ?? task
    current.progress = payload.progress
    current.speed = payload.speed
    current.size = `${formatBytes(payload.transferred)} / ${formatBytes(payload.total)}`
    if (payload.status === 'paused') {
      current.status = 'paused'
    } else if (payload.status === 'cancelled') {
      current.status = 'cancelled'
    } else if ((payload.status === 'running' || payload.status === 'scanning') && current.status !== 'paused') {
      current.status = 'running'
    }
  })

  try {
    await start(task.id)
    task.progress = 100
    task.status = 'completed'
    task.speed = '传输完成'
    triggerToast(`${task.name} 已完成`, 'success')
    bumpSessionSftpRefresh(task.context?.sessionId)
  } catch (e: any) {
    if (String(e?.message || e).includes('TRANSFER_CANCELLED')) {
      // 取消不是失败：保留已传部分文件供续传，不刷新目录
      task.status = 'cancelled'
      task.speed = '已取消'
      triggerToast(`${task.name} 已取消`, 'info')
    } else {
      task.status = 'failed'
      task.speed = `失败: ${e?.message || e}`
      triggerToast(`传输失败: ${e?.message || e}`, 'error')
    }
  } finally {
    unlisten()
  }
}

const runMockTransfer = (task: TransferTask, sessionId?: string) => {
  const timer = setInterval(() => {
    task.progress = Math.min(100, task.progress + 25)
    task.speed = '12.4 MB/s'
    if (task.progress >= 100) {
      task.status = 'completed'
      task.speed = '传输完成'
      bumpSessionSftpRefresh(sessionId ?? task.context?.sessionId)
      clearInterval(timer)
    }
  }, 400)
}

const handleDownloadFile = async (session: HostSession, file: SftpFileItem, remotePath: string) => {
  const sessionId = session.sftpSessionId ?? session.id
  if (!sessionId) {
    triggerToast('当前会话正在重连或已断开，请稍后重试', 'warning')
    return
  }
  if (!isTauri()) {
    runMockTransfer(createTransferTask(transferTaskName('下载', file.name, sessionId), 'download', file.size), sessionId)
    return
  }

  const localPath = await pickSavePath(file.name)
  if (!localPath) return

  // 计算远程绝对路径：如果 remotePath 已包含文件名或以文件名结尾，则直接使用；否则进行拼接
  let fullRemote = remotePath
  if (!fullRemote.endsWith('/' + file.name) && fullRemote !== file.name) {
    fullRemote = remotePath === '/' ? `/${file.name}` : `${remotePath.replace(/\/+$/, '')}/${file.name}`
  }

  const task = createTransferTask(transferTaskName('下载', file.name, sessionId), 'download', file.size, {
    sessionId,
    localPath,
    remotePath: fullRemote,
    upload: false
  })
  await runTransfer(task, (taskId) =>
    sftpDownloadPathApi(sessionId, fullRemote, localPath, taskId)
  )
}

// 批量下载文件或目录
const handleDownloadFiles = async (session: HostSession, refs: RemoteFileRef[]) => {
  if (refs.length === 0) return
  const sessionId = session.sftpSessionId ?? session.id
  if (!sessionId) {
    triggerToast('当前会话正在重连或已断开，请稍后重试', 'warning')
    return
  }
  if (!isTauri()) {
    refs.forEach(r => runMockTransfer(createTransferTask(transferTaskName('下载', r.file.name, sessionId), 'download', r.file.size), sessionId))
    return
  }

  const targetDir = await pickDirectory()
  if (!targetDir) return

  for (const ref of refs) {
    const localPath = `${targetDir.replace(/[/\\]+$/, '')}/${ref.file.name}`
    const task = createTransferTask(transferTaskName('下载', ref.file.name, sessionId), 'download', ref.file.size, {
      sessionId,
      localPath,
      remotePath: ref.remotePath,
      upload: false
    })
    await runTransfer(task, (taskId) =>
      sftpDownloadPathApi(sessionId, ref.remotePath, localPath, taskId)
    )
  }
}

/** 批量入队上传：先一次性建好所有任务卡片，再顺序执行（同一 SFTP 会话不并发混用）。
 *  新建任务一律 `resume = false`：远端同名文件可能来自上一次未完成的传输或别人放的，
 *  按长度续传会拼接出内容错误但长度“正确”的文件。 */
const enqueueUploadPaths = async (localPaths: string[], sessionId: string, remoteDir: string) => {
  const jobs = localPaths.map(localPath => {
    const name = localPath.split(/[/\\]/).filter(Boolean).pop() || 'file'
    return {
      localPath,
      task: createTransferTask(transferTaskName('上传', name, sessionId), 'upload', '准备中...', {
        sessionId,
        localPath,
        remotePath: remoteDir,
        upload: true
      })
    }
  })
  for (const job of jobs) {
    await runTransfer(job.task, (taskId) => sftpUploadPathApi(sessionId, job.localPath, remoteDir, taskId, false))
  }
}

const handleUploadTrigger = async (session: HostSession, remoteDir: string) => {
  const sessionId = session.sftpSessionId ?? session.id
  if (!sessionId) {
    triggerToast('当前会话正在重连或已断开，请稍后重试', 'warning')
    return
  }
  if (!isTauri()) {
    runMockTransfer(createTransferTask(transferTaskName('上传', 'mock_package.tar.gz', sessionId), 'upload', '24.5 MB'), sessionId)
    return
  }

  const localPaths = await pickLocalFiles()
  if (localPaths.length === 0) return
  await enqueueUploadPaths(localPaths, sessionId, remoteDir)
}

// ==========================================
// OS 级拖拽上传（Tauri webview 拖放事件：支持 SFTP 面板 / SSH 终端 / 本地终端）
// ==========================================
const dragActive = ref(false)
const dragTargetHint = ref<string | null>(null)
const dragCursor = reactive({ x: 0, y: 0 })
let dragUnlisten: (() => void) | null = null
let lastDragOverAt = 0

interface ResolvedDropTarget {
  kind: 'sftp' | 'terminal' | 'local-terminal' | null
  dir: string | null
  sessionId: string
  hint: string | null
}

/** 用 elementFromPoint 命中最内层带 data-drop-target 的元素（遮罩必须 pointer-events-none） */
const resolveDropTarget = (x: number, y: number): ResolvedDropTarget => {
  const el = document.elementFromPoint(x, y) as HTMLElement | null
  const target = el && typeof el.closest === 'function'
    ? (el.closest('[data-drop-target="sftp"], [data-drop-target="terminal"], [data-drop-target="local-terminal"]') as HTMLElement | null)
    : null
  if (!target) return { kind: null, dir: null, sessionId: '', hint: null }

  const kind = target.getAttribute('data-drop-target') as ResolvedDropTarget['kind']
  const sessionId = target.getAttribute('data-session-id') || ''
  if (!sessionId) return { kind: null, dir: null, sessionId: '', hint: null }

  if (kind === 'local-terminal') {
    return { kind, dir: null, sessionId, hint: '释放以插入本地路径到命令行' }
  }

  const rawDir = target.getAttribute('data-remote-path') || ''
  if (kind === 'sftp') {
    const dir = rawDir.startsWith('/') ? rawDir : null
    return { kind, dir, sessionId, hint: dir ? `释放以上传到 ${dir}` : null }
  }

  if (kind === 'terminal') {
    const dir = rawDir.startsWith('/') || rawDir === '~' ? rawDir : '~'
    return { kind, dir, sessionId, hint: `释放以上传到终端目录 ${dir}` }
  }

  return { kind: null, dir: null, sessionId: '', hint: null }
}

const handleFileDragEvent = (e: FileDragDropEvent) => {
  if (e.type === 'leave') {
    dragActive.value = false
    dragTargetHint.value = null
    return
  }

  if (e.type === 'drop') {
    dragActive.value = false
    const target = resolveDropTarget(e.x, e.y)
    dragTargetHint.value = null
    if (!target.kind || !target.sessionId) {
      triggerToast('请拖拽到文件树、SFTP 列表或已连接的终端区域', 'warning')
      return
    }
    if (target.kind === 'local-terminal') {
      const quoted = quoteLocalPathsForShell(e.paths)
      if (!quoted) return
      void writeLocalSessionApi(target.sessionId, quoted).catch((err: any) => {
        triggerToast(`插入本地路径失败: ${err?.message || err}`, 'error')
      })
      return
    }
    if (!target.dir) {
      triggerToast('目标目录尚未就绪，请稍后再试', 'warning')
      return
    }
    void (async () => {
      let uploadDir = target.dir!
      if (uploadDir === '~') {
        try {
          uploadDir = await sftpHomeDirApi(target.sessionId)
        } catch (err: any) {
          triggerToast(`解析远端家目录失败: ${err?.message || err}`, 'error')
          return
        }
      }
      await enqueueUploadPaths(e.paths, target.sessionId, uploadDir)
    })()
    return
  }

  dragCursor.x = e.x
  dragCursor.y = e.y
  dragActive.value = true

  if (e.type === 'enter') {
    dragTargetHint.value = resolveDropTarget(e.x, e.y).hint
    return
  }

  // Windows 上经过子元素会高频触发 over，节流避免 elementFromPoint 抖动
  const now = Date.now()
  if (now - lastDragOverAt < 50) return
  lastDragOverAt = now
  dragTargetHint.value = resolveDropTarget(e.x, e.y).hint
}

// ==========================================
// Zmodem (rz / sz) 传输握手与队列联动
// ==========================================
const zmodemTaskMap = new Map<string, { sessionId: string; unlisten: () => void }>()

const handleZmodemOffer = async (session: HostSession, payload: ZmodemOfferPayload) => {
  const { sessionId, direction } = payload
  const hostLabel = session.host.name || session.title || session.host.host

  if (direction === 'upload') {
    const paths = await pickLocalFiles()
    if (paths.length === 0) {
      await zmodemCancelApi(sessionId).catch(() => {})
      triggerToast('已取消 Zmodem 上传', 'info')
      return
    }
    const label = paths.length === 1
      ? (paths[0].split(/[/\\]/).filter(Boolean).pop() || '文件')
      : `${paths.length} 个文件`
    const task = createTransferTask(`Zmodem 上传: ${hostLabel} / ${label}`, 'upload', '传输中...')
    const unlisten = await onSftpProgress(task.id, (p) => {
      const current = transferTasks.value.find(t => t.id === p.taskId) ?? task
      current.progress = p.progress
      current.speed = p.speed
      current.size = `${formatBytes(p.transferred)} / ${formatBytes(p.total)}`
    })
    zmodemTaskMap.set(task.id, { sessionId, unlisten })
    try {
      await zmodemAcceptUploadApi(sessionId, paths, task.id)
    } catch (e: any) {
      unlisten()
      zmodemTaskMap.delete(task.id)
      task.status = 'failed'
      task.speed = `失败: ${e?.message || e}`
      triggerToast(`启动 Zmodem 上传失败: ${e?.message || e}`, 'error')
    }
    return
  }

  const targetDir = await pickDirectory()
  if (!targetDir) {
    await zmodemCancelApi(sessionId).catch(() => {})
    triggerToast('已取消 Zmodem 下载', 'info')
    return
  }
  const task = createTransferTask(`Zmodem 下载: ${hostLabel} → ${targetDir}`, 'download', '等待文件...')
  const unlisten = await onSftpProgress(task.id, (p) => {
    const current = transferTasks.value.find(t => t.id === p.taskId) ?? task
    current.progress = p.progress
    current.speed = p.speed
    current.size = `${formatBytes(p.transferred)} / ${formatBytes(p.total)}`
  })
  zmodemTaskMap.set(task.id, { sessionId, unlisten })
  try {
    await zmodemAcceptDownloadApi(sessionId, targetDir, task.id)
  } catch (e: any) {
    unlisten()
    zmodemTaskMap.delete(task.id)
    task.status = 'failed'
    task.speed = `失败: ${e?.message || e}`
    triggerToast(`启动 Zmodem 下载失败: ${e?.message || e}`, 'error')
  }
}

const handleZmodemDone = (payload: ZmodemDonePayload) => {
  const entry = zmodemTaskMap.get(payload.taskId)
  if (entry) {
    entry.unlisten()
    zmodemTaskMap.delete(payload.taskId)
  }
  const task = transferTasks.value.find(t => t.id === payload.taskId)
  if (task) {
    if (payload.ok) {
      task.progress = 100
      task.status = 'completed'
      task.speed = '传输完成'
    } else if (payload.cancelled) {
      task.status = 'cancelled'
      task.speed = '已取消'
    } else {
      task.status = 'failed'
      task.speed = payload.message || 'Zmodem 传输失败'
    }
  }
  if (payload.ok) {
    triggerToast(payload.message, 'success')
  } else if (payload.cancelled) {
    triggerToast(payload.message || 'Zmodem 传输已取消', 'info')
  } else {
    triggerToast(payload.message || 'Zmodem 传输失败', 'error')
  }
}

const handleRemoveTask = (taskId: string) => {
  transferTasks.value = transferTasks.value.filter(t => t.id !== taskId)
}

const handlePauseTask = async (task: TransferTask) => {
  try {
    await sftpTransferControlApi(task.id, 'pause')
    task.status = 'paused'
    task.speed = '已暂停'
  } catch (e: any) {
    triggerToast(`暂停失败: ${e?.message || e}`, 'error')
  }
}

const handleResumeTask = async (task: TransferTask) => {
  try {
    await sftpTransferControlApi(task.id, 'resume')
    task.status = 'running'
    task.speed = '继续中...'
  } catch (e: any) {
    triggerToast(`继续失败: ${e?.message || e}`, 'error')
  }
}

const handleCancelTask = async (task: TransferTask) => {
  const zmodemEntry = zmodemTaskMap.get(task.id)
  if (zmodemEntry) {
    try {
      await zmodemCancelApi(zmodemEntry.sessionId)
      task.status = 'cancelled'
      task.speed = '已取消'
    } catch (e: any) {
      triggerToast(`取消 Zmodem 失败: ${e?.message || e}`, 'error')
    }
    return
  }
  try {
    await sftpTransferControlApi(task.id, 'cancel')
    task.status = 'cancelled'
    task.speed = '已取消'
  } catch (e: any) {
    triggerToast(`取消失败: ${e?.message || e}`, 'error')
  }
}

/** 失败/取消后重试：原样重放 context，只有这条路径允许按已传 offset 续传 */
const handleRetryTask = async (task: TransferTask) => {
  const ctx = task.context
  if (!ctx) {
    triggerToast('该任务缺少重试信息，请重新发起传输', 'warning')
    return
  }
  // 原会话若已迁移/重连，优先用该主机工作区当前存活的 SFTP 会话
  const owner = findHostSessionBySessionId(ctx.sessionId)
  if (owner?.sftpSessionId) {
    ctx.sessionId = owner.sftpSessionId
  }
  await runTransfer(task, (taskId) => ctx.upload
    ? sftpUploadPathApi(ctx.sessionId, ctx.localPath, ctx.remotePath, taskId, true)
    : sftpDownloadPathApi(ctx.sessionId, ctx.remotePath, ctx.localPath, taskId))
}

const handleClearCompletedTasks = () => {
  const before = transferTasks.value.length
  // 暂停中的任务不能当作“已结束”清掉
  transferTasks.value = transferTasks.value.filter(t => t.status === 'running' || t.status === 'paused')
  const removed = before - transferTasks.value.length
  triggerToast(removed > 0 ? `已清理 ${removed} 条已结束的传输记录` : '没有可清理的传输记录', 'info')
}

const handlePaletteAction = (act: string) => {
  if (act === 'new-host') openNewHostModal()
  if (act === 'quick-connect') openQuickConnect()
  if (act === 'toggle-transfers') toggleTransfers()
  if (act === 'open-settings') openSettings()
  if (act === 'open-local-terminal') showLocalFolderList()
}

const handleRunPaletteSnippet = (snippet: SnippetItem) => {
  const active = activeHostSession.value
  if (!active) {
    triggerToast('请先切换到一台已连接的 SSH 主机会话', 'warning')
    return
  }
  const refInst = workspaceRefs.get(active.id)
  if (!refInst) return
  refInst.runSnippet(snippet)
}

/** 打开设置中心；`tab` 可直接定位到某个分区（侧边栏入口用） */
const openSettings = (tab?: string) => {
  settingsTab.value = tab
  settingsOpen.value = true
}

const isTerminalOrEditorTarget = (target: EventTarget | null): boolean => {
  const el = target as HTMLElement | null
  if (!el || typeof el.closest !== 'function') return false
  if (el.tagName === 'TEXTAREA' || el.isContentEditable) return true
  return !!el.closest('.xterm')
}

const setupGlobalKeybindings = () => {
  window.addEventListener('keydown', (e) => {
    if (dialogState.open) return
    if (document.querySelector('[data-snail-editor], [data-snail-modal]')) return
    if (isTerminalOrEditorTarget(e.target)) return

    if (matchesShortcut(e, 'commandPalette', settings.shortcuts)) {
      e.preventDefault()
      paletteOpen.value = true
      return
    }
    if (matchesShortcut(e, 'quickConnect', settings.shortcuts)) {
      e.preventDefault()
      openQuickConnect()
      return
    }
    if (matchesShortcut(e, 'newHost', settings.shortcuts)) {
      e.preventDefault()
      openNewHostModal()
      return
    }
    if (matchesShortcut(e, 'toggleTransfers', settings.shortcuts)) {
      e.preventDefault()
      toggleTransfers()
      return
    }
    if (matchesShortcut(e, 'openSettings', settings.shortcuts)) {
      e.preventDefault()
      openSettings()
    }
  })
}

const useVaultKey = async (path: string) => {
  try {
    await navigator.clipboard.writeText(path)
    triggerToast('私钥路径已复制，可粘贴到主机的私钥字段', 'success')
  } catch {
    triggerToast(path, 'info')
  }
}

/** 资源管理器可能在本地终端还在创建时又点一次。等上一轮结束再开，避免被 openingLocalFolder 直接丢掉。 */
const waitLocalOpenIdle = async () => {
  for (let i = 0; i < 200 && openingLocalFolder; i++) {
    await new Promise(resolve => setTimeout(resolve, 30))
  }
}

const openExplorerFolder = async (path: string) => {
  const trimmed = path.trim()
  if (!trimmed) return
  await waitLocalOpenIdle()
  const existing = sessions.value.find(isLocalWorkspace)
  if (existing) {
    const index = existing.terminalTabs.findIndex(tab =>
      (tab.cwd && sameLocalPath(tab.cwd, trimmed)) || tab.folderId === `explorer:${pathCompareKey(trimmed)}`
    )
    if (index >= 0) {
      existing.activeTerminalIndex = index
      activeSessionId.value = existing.id
      return
    }
  }
  await openLocalTarget({
    folderId: `explorer:${pathCompareKey(trimmed)}`,
    title: folderLabelFromPath(trimmed),
    cwd: trimmed
  })
}

let flushingExplorer = false
let explorerFlushAgain = false
const flushExplorerLaunches = async () => {
  if (flushingExplorer) {
    explorerFlushAgain = true
    return
  }
  flushingExplorer = true
  try {
    do {
      explorerFlushAgain = false
      const notices = await takeExplorerLaunchNoticesApi()
      for (const notice of notices) {
        if (notice.kind === 'error') {
          triggerToast(notice.message, 'error')
          continue
        }
        await openExplorerFolder(notice.path)
      }
    } while (explorerFlushAgain)
  } finally {
    flushingExplorer = false
  }
}

onMounted(async () => {
  // 设置要先于主机列表加载：分组颜色/名称参与首屏渲染，晚到会闪一下默认值
  await loadSettings()
  if (isTauri()) {
    void setZmodemEnabledApi(settings.zmodemEnabled !== false).catch(() => {})
  }
  await loadHosts()
  setupGlobalKeybindings()
  if (isTauri()) {
    dragUnlisten = await onFileDragDrop(handleFileDragEvent)
    authUnlisten = await onSshAuthPrompt((payload) => { authPrompt.value = payload })
    forwardUnlisten = await onForwardStatus((payload) => {
      for (const note of payload.notes || []) triggerToast(note, note.includes('失败') ? 'warning' : 'info')
    })
    // 先订阅再取队列：启动参数在窗口出来前就放进去了，单靠事件会丢。
    explorerUnlisten = await onExplorerLaunch(() => { void flushExplorerLaunches() })
    await flushExplorerLaunches()
  }
  triggerToast('SnailSSH 桌面客户端已就绪！支持 Ctrl+K 全局搜索、Ctrl+, 设置中心', 'success')
})

onBeforeUnmount(() => {
  cancelTransferAutoHide()
  for (const timer of startupTimers.values()) window.clearTimeout(timer)
  startupTimers.clear()
  for (const timer of reconnectTimers.values()) window.clearTimeout(timer)
  reconnectTimers.clear()
  for (const entry of zmodemTaskMap.values()) entry.unlisten()
  zmodemTaskMap.clear()
  dragUnlisten?.()
  authUnlisten?.()
  forwardUnlisten?.()
  explorerUnlisten?.()
  if (authPrompt.value) submitSshAuthPromptApi(authPrompt.value.requestId, null).catch(() => {})
  if (!isTauri()) return
  for (const s of sessions.value) {
    for (const tab of s.terminalTabs) {
      if (tab.id.startsWith('ssh-')) closeSshSessionApi(tab.id).catch(() => {})
      if (tab.id.startsWith('local-')) closeLocalSessionApi(tab.id).catch(() => {})
    }
  }
})
</script>
