export type AuthType = 'password' | 'key' | 'agent' | 'keyboard'

export interface ProxyConfig {
  kind: 'socks5' | 'http' | string
  host: string
  port: number
  username?: string
  password?: string
}

export interface JumpHop {
  host: string
  port: number
  username: string
  authType: string
  password?: string | null
  privateKey?: string | null
  passphrase?: string | null
  trustHostKey?: boolean
}

export interface PortForward {
  id: string
  kind: 'local' | 'remote' | 'dynamic' | string
  bindHost: string
  bindPort: number
  targetHost: string
  targetPort: number
  enabled: boolean
}

export interface HostItem {
  id: string
  name: string
  host: string
  port: number
  username: string
  authType: AuthType
  password?: string
  privateKey?: string
  passphrase?: string
  group: string
  tags: string[]
  /** 按连接顺序经过的跳板主机 id */
  jumpHostIds?: string[]
  proxy?: ProxyConfig | null
  forwards?: PortForward[]
  /** 登录后自动执行的初始化命令（多行） */
  startupCommand?: string
  /** 登录后自动执行延迟（毫秒，默认 500，范围 0~10000） */
  startupDelayMs?: number
  os?: string
  osName?: string
  status?: 'online' | 'offline' | 'unknown'
  ping?: string
  cpu?: number
  mem?: number
  disk?: number
  updatedAt?: string
}

export interface TerminalTab {
  id: string
  /**
   * 前端稳定的标签标识：重连会换 `id`（后端会话 id），但 UI key 与 xterm 实例
   * 靠 `uiId` 保持不变，这样重连后仍能看到断开前的回显历史。
   */
  uiId: string
  hostId: string
  title: string
  sub: string
  connected: boolean
  /** 断线原因（仅 `connected === false` 时有意义） */
  closeReason?: string
  /** 正在重建连接（避免重复点击重连） */
  reconnecting?: boolean
  /** 自动重连已尝试次数（运行态，不落盘） */
  reconnectAttempt?: number
  /** 下次自动重连时间戳（毫秒，运行态，不落盘） */
  reconnectNextAt?: number
  /** 用户已手动取消本轮自动重连（运行态，不落盘） */
  autoReconnectCancelled?: boolean
  /** SSH 为当前目录；本地终端为启动路径快照，不跟踪之后的 cd */
  cwd?: string
  /** 本地目录清单 id。主目录动作使用保留 id，不写入清单。 */
  folderId?: string
  /** 是否让左侧文件工作区跟随本标签页的终端目录（Tab 维度，默认关闭） */
  autoFollowTerminal?: boolean
  /** 缺省是 SSH。本地终端不走主机通道。 */
  transport?: 'ssh' | 'local'
  /** 本地终端实际启动的 shell 种类，历史键用 `local:<shellKind>` */
  shellKind?: string
}

/** 命令历史条目（与后端 history.rs 的 HistoryEntry 对应） */
export interface CommandHistoryEntry {
  cmd: string
  count: number
  lastUsedAt: number
}

/** OS 级文件拖放事件（Tauri webview 提供，坐标为 CSS 像素） */
export interface FileDragDropEvent {
  type: 'enter' | 'over' | 'drop' | 'leave'
  paths: string[]
  x: number
  y: number
}

/** 右键菜单项：divider 为 true 时渲染成分隔线，其余字段忽略 */
export interface ContextMenuItem {
  key?: string
  label?: string
  /** lucide 图标组件 */
  icon?: unknown
  /** 右侧灰色提示文案，如快捷键或 IP */
  hint?: string
  disabled?: boolean
  danger?: boolean
  divider?: boolean
}

export interface SftpFileItem {
  name: string
  isDir: boolean
  size: string
  sizeBytes: number
  permissions: string
  owner: string
  group: string
  modifiedTime: string
  editable: boolean
  isHidden: boolean
}

/** 远端递归搜索命中条目 */
export interface RemoteSearchMatch {
  path: string
  name: string
  isDir: boolean
  lineNumber?: number
  linePreview?: string
}

export interface RemoteSearchResponse {
  items: RemoteSearchMatch[]
  truncated: boolean
  engine: 'find' | 'rg' | 'grep'
}

/** 大日志流式分块读取响应 */
export interface FileChunkResponse {
  content: string
  startOffset: number
  endOffset: number
  fileSize: number
  truncatedHead: boolean
}

/** 大日志实时追踪推送载荷 */
export interface LogTailPayload {
  chunk: string
  newOffset: number
  fileSize: number
  rotated: boolean
  error?: string
}

/** 传输任务状态：cancelled 与 failed 区分，暂停可继续 */
export type TransferStatus = 'running' | 'paused' | 'completed' | 'failed' | 'cancelled'

export interface SftpProgressPayload {
  taskId: string
  progress: number
  speed: string
  /** scanning 仅在目录上传枚举阶段出现（进度百分比尚不可知） */
  status: TransferStatus | 'scanning'
  transferred: number
  total: number
}

/** 重试所需上下文：原样重放即可从已传字节续传。
 *  只有“重试”这条路径会带 resume 续传；重新拖拽/重新选择文件属于新任务，整段重写。 */
export interface TransferContext {
  sessionId: string
  localPath: string
  /** 上传时为目标父目录；下载时为远端完整路径 */
  remotePath: string
  upload: boolean
}

export interface TransferTask {
  id: string
  name: string
  type: 'upload' | 'download'
  progress: number
  speed: string
  size: string
  status: TransferStatus
  context?: TransferContext
}

/** 后端真实连通性测试结果 */
export interface TrustedEndpoint {
  host: string
  port: number
}

export interface SshKeyInfo {
  id: string
  name: string
  algorithm: string
  fingerprint: string
  publicKey: string
  path: string
  createdAt: string
}

export interface KnownHostEntry {
  hosts: string
  marker?: string | null
  keyType: string
  fingerprint: string
}

export interface ImportPreview {
  hosts: HostItem[]
  warnings: string[]
  sourcePath: string
}

export interface TunnelStatus {
  id: string
  label: string
  notes: string[]
}

export interface AuthPromptField {
  prompt: string
  secret: boolean
}

export interface AuthPromptEvent {
  requestId: string
  hostLabel: string
  name: string
  instructions: string
  prompts: AuthPromptField[]
}

export interface ConnectionTestResult {
  latencyMs: number
  hostKeyFingerprint: string
  hostKeyStatus: 'matched' | 'trusted' | string
}

/** 远端主机实时指标探测结果 */
export interface HostProbeResult {
  os?: string
  osName?: string
  cpu?: number
  mem?: number
  disk?: number
  pingMs?: number
}

/** 远端磁盘使用率指标 */
export interface RemoteDiskUsage {
  mountPoint: string
  usePercent: number
  total: string
  used: string
}

/** 远端服务器实时系统监控指标 (MobaXterm 底部监控条) */
export interface RemoteSystemMetrics {
  hostname: string
  osName?: string
  uptime: string
  users: string[]
  cpu: number
  memUsedBytes: number
  memTotalBytes: number
  memUsagePercent: number
  netUploadSpeed: number
  netDownloadSpeed: number
  disks: RemoteDiskUsage[]
}

/** 批量传输时引用的远端文件 */
export interface RemoteFileRef {
  file: SftpFileItem
  remotePath: string
}

export interface FileTreeNode {
  path: string
  name: string
  isDir: boolean
  size: string
  sizeBytes: number
  permissions: string
  owner: string
  group: string
  modifiedTime: string
  editable: boolean
  isHidden: boolean
  children?: FileTreeNode[]
  expanded?: boolean
  loading?: boolean
  loaded?: boolean
}

export type WorkspaceMode = 'split' | 'sftp'

export interface HostSession {
  id: string
  hostId: string
  host: HostItem
  title: string
  terminalTabs: TerminalTab[]
  activeTerminalIndex: number
  sftpSessionId?: string
  /** 按会话隔离的 SFTP 刷新信号，避免某台主机传输完成连带刷新后台其他会话 */
  sftpRefreshSignal?: number
  currentPath: string
  sidebarCollapsed: boolean
  sidebarWidth: number
  viewMode: 'tree' | 'list'
  remoteMonitorOpen?: boolean
  /** 当前工作区模式：'split' 为终端分栏协同，'sftp' 为独立全屏 SFTP 文件管理 */
  workspaceMode?: WorkspaceMode
}

/** 本机终端工作区。不是主机，没有 SFTP / 监控 / 环境色。 */
export interface LocalWorkspace {
  kind: 'local'
  id: string
  title: string
  terminalTabs: TerminalTab[]
  activeTerminalIndex: number
}

export type WorkspaceSession = HostSession | LocalWorkspace

export const isLocalWorkspace = (session: WorkspaceSession): session is LocalWorkspace =>
  (session as LocalWorkspace).kind === 'local'

export const isHostSession = (session: WorkspaceSession): session is HostSession =>
  !isLocalWorkspace(session)

export interface ToastMessage {
  id: string
  text: string
  type: 'info' | 'success' | 'warning' | 'error'
}

// ==========================================
// 应用设置（~/.snail-ssh/settings.json）
// ==========================================

/** 终端外观设置：改动即时应用到所有已打开终端 */
export interface TerminalSettings {
  fontFamily: string
  fontSize: number
  lineHeight: number
  cursorStyle: 'block' | 'underline' | 'bar'
  cursorBlink: boolean
  /** 内置配色预设 id，见 composables/useAppSettings.ts 的 TERMINAL_THEMES */
  themeId: string
}

/** 常用指令片段：终端工具栏与命令面板共用 */
export interface SnippetItem {
  id: string
  label: string
  /** 发送到终端的原始文本，支持 `{{变量名}}` / `{{变量名:默认值}}` 参数模板 */
  cmd: string
  /** 可选分类，空时归入「默认」 */
  category?: string
  /** 可选说明，在命令面板与片段抽屉展示 */
  description?: string
  /** 适用的主机分组 id 列表；空数组或未填表示所有主机可见 */
  groupIds?: string[]
  /** 是否钉选到终端顶部快捷栏；旧数据缺省视为 true，不破坏现有体验 */
  pinned?: boolean
}

/** SFTP 常用目录书签 */
export interface BookmarkItem {
  id: string
  label: string
  path: string
}

/** 本机目录清单。只决定下次打开本地终端时用哪条路径，不是主机，也不进 hosts.json。 */
export interface LocalFolderItem {
  id: string
  label: string
  path: string
}

/** 主机分组：颜色用于标签页/工作区环境标识，danger 触发危险命令确认 */
export interface HostGroupItem {
  id: string
  label: string
  /** 调色板 key，见 GROUP_COLORS */
  color: string
  /** 生产等高风险环境：危险命令发送前二次确认 */
  danger?: boolean
}

export type ShortcutActionId =
  | 'commandPalette'
  | 'newHost'
  | 'quickConnect'
  | 'toggleTransfers'
  | 'openSettings'
  | 'toggleComposeBar'
  | 'terminalFind'
  | 'terminalCopy'
  | 'terminalPaste'
  | 'nextTab'
  | 'prevTab'
  | 'fontZoomIn'
  | 'fontZoomOut'
  | 'fontZoomReset'

export interface AppSettings {
  terminal: TerminalSettings
  snippets: SnippetItem[]
  bookmarks: BookmarkItem[]
  groups: HostGroupItem[]
  /** 底部独立命令输入框（对标 Xshell Compose Bar / FinalShell 命令输入框） */
  commandBarEnabled: boolean
  /** 历史补全：开启后终端底部固定留一行，避免候选显隐把终端高度挤来挤去 */
  historySuggestEnabled: boolean
  /** 新建会话时默认展开底部远程监控条；关闭后仍可从文件树工具栏按会话手动开启 */
  remoteMonitorEnabled: boolean
  /** 拖选 / 双击选词 / 三击选行后自动写入剪贴板，不弹提示 */
  selectToCopy: boolean
  /** 终端内右键直接粘贴；Shift 或 Ctrl 再右键仍打开菜单 */
  pasteOnRightClick: boolean
  /** 全部传输任务结束后自动收起抽屉并清掉「已完成」记录；失败 / 取消记录保留 */
  transferPanelAutoHide: boolean
  /** 断线后是否按指数退避自动重连（默认关闭，不静默改变现有行为） */
  autoReconnect?: boolean
  /** 断线自动重连最大尝试次数（默认 5，范围 1~20） */
  autoReconnectMaxAttempts?: number
  /** 命令块交互（OSC 133 + 启发式回退：状态标记、耗时、输出复制与命令大纲） */
  commandBlocksEnabled?: boolean
  /** Zmodem (rz / sz) 自动检测与传输支持 */
  zmodemEnabled?: boolean
  /** 自定义快捷键覆盖映射（缺省时合并内置默认值） */
  shortcuts?: Partial<Record<ShortcutActionId, string>>
  /** 最近连接记录（原 localStorage `snail_ssh_recent`，现已并入 settings.json） */
  recentHosts?: RecentHostRecord[]
  /** 主机列表上次选中的分组 id。`all` 表示全部。不恢复已断开的会话。 */
  selectedGroup?: string
  /** 上次停留的资产页。只在服务器列表和本地目录之间记忆。 */
  assetPage?: 'hosts' | 'local-folders'
  /** 本机目录清单。缺字段时为空列表；旧的单一工作目录只在字段本身不存在时迁移一次。 */
  localFolders: LocalFolderItem[]
  /** 本地终端程序与参数。工作目录不再由这里决定；已打开的进程不因保存而重启。 */
  localShell: LocalShellSettings
}

export interface LocalShellSettings {
  program: string
  args: string
  /** 旧配置字段。读入后固定为空，不再作为启动目录。 */
  cwd: string
}

/** 一条最近连接记录。hostId 为去重键，lastUsedAt 为毫秒时间戳。 */
export interface RecentHostRecord {
  hostId: string
  name: string
  host: string
  port: number
  username: string
  lastUsedAt: number
}

/**
 * 存储健康状态：由后端 `get_storage_health` 汇报。
 * 钥匙串不可用时凭证会明文回退到 hosts.json，必须让用户看见而不是只写日志。
 */
export interface StorageHealth {
  /** 系统钥匙串可用；false 表示凭证正在明文回退 */
  keyringOk: boolean
  /** 钥匙串不可用的原因（如无 Secret Service） */
  keyringError?: string
  /** hosts.json 可正常解析；false 表示已回退到备份或空列表 */
  hostsFileOk: boolean
  /** hosts.json 损坏或读取失败的原因 */
  hostsFileError?: string
  /** 本次启动实际使用的备份文件路径（发生过损坏回退时才有） */
  restoredFromBackup?: string
  /** 现存备份数量（用于设置中心展示「已保留 N 份自动备份」） */
  backupCount: number
}

/**
 * 资源管理器右键菜单的真实状态。不写入 settings.json。
 * enabled 表示两条菜单都指向当前这个 exe；installed 表示注册表里还有残留。
 */
export interface ShellMenuStatus {
  supported: boolean
  enabled: boolean
  installed: boolean
  note: string
}

/** 资源管理器启动参数。前端取走后才打开本地终端，避免窗口还没就绪时丢掉路径。 */
export type ExplorerLaunchNotice =
  | { kind: 'open'; path: string }
  | { kind: 'error'; message: string }

/** Zmodem (rz / sz) 传输握手事件载荷 */
export interface ZmodemOfferPayload {
  sessionId: string
  direction: 'upload' | 'download'
}

/** Zmodem 传输结束通知载荷 */
export interface ZmodemDonePayload {
  sessionId: string
  taskId: string
  direction: 'upload' | 'download'
  ok: boolean
  cancelled: boolean
  message: string
}
