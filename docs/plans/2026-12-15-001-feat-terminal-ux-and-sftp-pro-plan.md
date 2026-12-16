---
title: feat: 终端效率交互升级与 SFTP 进阶能力规划
type: feat
status: completed
date: 2026-12-15
---

# feat: 终端效率交互升级与 SFTP 进阶能力规划

## 1. Overview

本规划面向 SnailSSH v1.1.0 之后的下一阶段体验升级，聚焦两类社区口碑极高、日常高频提效但当前尚未实现的能力：

1. **终端效率与现代交互细节**（6 项）：
   - `Ctrl + 滚轮` / 快捷键实时缩放字号
   - 快捷键自定义（替代当前只读速查表）
   - 登录后自动执行脚本（Startup Command）
   - 断线自动重连（带指数退避与倒计时，可选开关）
   - 参数化命令片段 + 分组 / 搜索 / 顶栏钉选（Workflows / Snippets v2）
   - 终端内直接拖入文件上传 + Zmodem（`rz` / `sz`）传输
   - 命令块交互（OSC 133 集成 + 启发式回退：耗时/退出码标记、命令跳转、一键复制整段输出与大纲折叠查看）
2. **SFTP 进阶操作**（3 项）：
   - 远端文件递归搜索（按文件名 / 按文件内容）
   - 右键远端压缩与解压（`.tar.gz` / `.zip` 等）
   - 大日志流式预览与实时追踪（Tail，突破 8MB 编辑器上限）

全规划拆分为 **4 个可独立开发、独立验收、互不阻塞的 Phase**，方便后续按需开新会话分批推进。

---

## 2. 现状基线与硬性架构约束

> 所有改动必须遵守根目录 `AGENTS.md` 与当前代码基线（核实日期：2026-12-15）。

### 2.1 现有关键模块基线
- **后端命令与并发模型**：`src-tauri/src/lib.rs` 中所有耗时/阻塞命令走 `run_blocking(...)`，传输走 `run_transfer(...)`，幂等 SFTP 操作走 `run_sftp(...)`；新命令必须注册进 `tauri::generate_handler![...]`。
- **连接与执行通道**：`src-tauri/src/conn.rs` 已提供 `Conn::exec` / `exec_with_timeout` / `exec_async`（一次性 exec 通道），以及 `KEEPALIVE_INTERVAL = 30s`；`src-tauri/src/ssh.rs` 已提供 `SshManager::exec_command` 与独立输出泵（`ssh-stdout-<id>`）。
- **SFTP 通道与上限**：`src-tauri/src/sftp.rs` 当前 `MAX_EDITABLE_FILE_SIZE = 8 * 1024 * 1024`（8MB）；文件列表与树分别由 `src/components/SftpView.vue` 和 `src/components/FileTree.vue` 承载。
- **数据落盘与向后兼容**：
  - `~/.snail-ssh/hosts.json`（`src-tauri/src/storage.rs`）：信封结构 `HostsEnvelope`，`HostItem` 新增可选字段统一使用 `#[serde(default)]`，不升 `HOSTS_SCHEMA_VERSION`。
  - `~/.snail-ssh/settings.json`（`src-tauri/src/settings.rs` + `src/composables/useAppSettings.ts`）：后端整块透传 JSON，结构与缺省值补齐由前端 `defaultSettings` / `normalizeSettings` 负责。
- **前端桥接与降级**：所有新后端命令统一加到 `src/api/tauri.ts`，且必须保留 `isTauri()` 降级分支，确保 `pnpm dev` 浏览器预览模式不崩。
- **拖放机制**：Tauri `dragDropEnabled` 接管原生拖放，前端 `src/App.vue` 通过 `FileDragDropEvent` + `document.elementFromPoint(x, y).closest(...)` 判定落点，禁止混用 HTML5 Drag & Drop。
- **交互弹窗规范**：确认/输入统一使用 `src/composables/useDialog.ts`（`confirmDialog` / `promptDialog`），不使用浏览器原生 `confirm` / `prompt`。

### 2.2 关键技术边界（防踩坑事先约定）
1. **远端 Shell 命令安全（搜索 / 压缩 / 解压）**：凡是通过 `exec` 拼装远端命令的参数（路径、关键字、归档名），Rust 侧必须统一做 POSIX 单引号转义（`shell_quote`），并对归档名禁止 `/` 与 `..`，杜绝命令注入与路径穿越。
2. **大日志实时追踪（Live Tail）不用长驻远端 `tail -f`**：优先采用 **SFTP `stat` 轮询 + `seek/read` 增量拉取**，天然避免断线残留远端孤儿进程，且可自动识别 logrotate 截断（`new_size < offset` 时重置偏移）。
3. **Zmodem 必须在 Rust 原始字节层拦截**：前端 `ssh-stdout-<id>` 已经是 UTF-8 解码后的文本，二进制帧经过 UTF-8 解码会损坏；因此检测状态机必须放在 `src-tauri/src/ssh.rs` 的原始输出泵中。
4. **xterm.js 命令块“折叠”的务实边界**：xterm.js 缓冲区不支持原位隐藏中间行（强改会破坏 alt-buffer、行号索引与光标同步）。因此命令块在终端主视图内提供 **Marker 边条（状态/耗时）+ 快捷复制输出 + 上下命令跳转**，而超长输出折叠通过轻量「命令输出大纲/折叠抽屉」承载，不魔改 xterm 内核。

---

## 3. 分阶段路线图总览

| Phase | 主题 | 包含功能 | 主要改动面 | 预估风险 |
| :--- | :--- | :--- | :--- | :--- |
| **Phase 1** | 终端轻量高频交互 | 字号滚轮缩放、快捷键自定义、登录自动执行脚本、断线自动重连 | 前端为主 + `HostItem` 2 个可选字段 | 低 |
| **Phase 2** | 片段升级与终端拖放 | 参数化命令片段（分组/搜索/填参）、终端内拖入文件上传 | 纯前端（复用 SFTP 传输队列） | 低 |
| **Phase 3** | SFTP 进阶三件套 | 远端递归搜索、右键压缩/解压、大日志流式预览 & Live Tail | Rust 后端新命令 + 前端新视图/弹窗 | 中 |
| **Phase 4** | 深度协议与终端结构化 | 命令块交互（OSC 133 + 启发式）、Zmodem (`rz`/`sz`) | Rust 输出泵协议状态机 + xterm 装饰器 | 中高 |

---

## 4. Phase 1：终端轻量高频交互

> 目标：补齐日常操作中最高频的“顺手细节”，全部可向下兼容旧配置，无需改变后端传输与 SSH 握手核心。

### 4.1 `Ctrl + 滚轮` 与快捷键缩放终端字号
- **交互设计**：
  - 终端区域聚焦或鼠标悬停时：`Ctrl + 滚轮上/下`（macOS 兼容 `Meta`）按 1px 步进调整字号（边界沿用现有 `9 ~ 28px`）。
  - 键盘快捷：`Ctrl + =` 放大、`Ctrl + -` 缩小、`Ctrl + 0` 重置为默认 `14px`。
  - 缩放时在终端右上角短暂浮现半透明胶囊提示（如 `字号 15px`，1.2s 自动消失），直接修改 `settings.terminal.fontSize`（自动享受现有 400ms 防抖落盘与全终端即时同步）。
- **涉及文件**：
  - `src/components/TerminalView.vue`：在 xterm 容器绑定 `@wheel`（注意 `{ passive: false }` 下 `e.preventDefault()` 拦截 WebView 整页缩放）与键盘处理；触发 `fitAddon.fit()` 并上报远端 PTY Resize。
- **边界条件**：
  - 在线编辑器（`EditorModal`）、设置中心等弹窗打开时，不拦截键盘缩放。
  - 快速连续滚动时对 `fit()` 做 `requestAnimationFrame` 合并，避免频繁向远端发 resize 抖动。

### 4.2 快捷键自定义
- **数据模型**（`src/types/index.ts` & `src/composables/useAppSettings.ts`）：
  ```ts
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

  // AppSettings 新增（缺省时合并默认映射）
  shortcuts?: Partial<Record<ShortcutActionId, string>>
  ```
- **核心实现**：
  - 新增 `src/utils/shortcuts.ts`：
    - `DEFAULT_SHORTCUTS: Record<ShortcutActionId, string>`（保持当前全部默认键位不变）。
    - `normalizeKeyEvent(e: KeyboardEvent): string`：标准化为如 `Ctrl+Shift+N` 的稳定串。
    - `matchesShortcut(e: KeyboardEvent, action: ShortcutActionId, overrides?)`: 供 `App.vue` 与 `TerminalView.vue` 统一调用，替换现有硬编码快捷键判断。
    - `detectConflict(action, combo, currentMap)`：录入时若与其他动作冲突，标红提示冲突项并提供「覆盖」或「取消」。
    - **保留键拦截**：禁止把裸 `Ctrl+C`、`Ctrl+D`、`Ctrl+Z`、`Tab`、`Esc` 或无修饰键的单字母绑为全局快捷键，避免破坏远端 Shell 交互。
  - 改造 `src/components/SettingsModal.vue` 的「快捷键」Tab：
    - 从只读 `shortcutList` 升级为可交互录制列表（点击键帽进入「请按下组合键…」，按 `Esc` 取消录入，支持单条还原与「恢复全部默认快捷键」）。
- **边界条件**：
  - `Ctrl+1~9` 直达标签与 `↑↓/Enter` 补全保持为固定导航习惯，在下方只读展示即可，不过度参数化。

### 4.3 登录后自动执行脚本（Startup Command）
- **数据模型**：
  - `src-tauri/src/storage.rs` 的 `HostItem` 与 `src/types/index.ts` 的 `HostItem` 新增可选字段：
    - `startupCommand?: string`（多行命令，按行发送）
    - `startupDelayMs?: number`（默认 `500`，范围 `0 ~ 10000`）
  - 保持 `#[serde(default)]`，旧 `hosts.json` 无需迁移脚本。
- **前端配置 UI**：
  - `src/components/HostModal.vue`：在「常规设置」底部（或可折叠的「连接后行为」区块）增加多行文本框与延迟毫秒输入，底部给出简短安全说明：「用于 `cd`、`tmux attach`、`sudo -i` 等环境初始化；请勿在此填写明文密码」。
- **执行时机与安全护栏**：
  - 在 `src/App.vue` 中 SSH 会话创建成功（含 `handleReconnectTerminalTab` 重建成功）且该主机配置了非空 `startupCommand` 时，延迟 `startupDelayMs` 后通过现有终端发送通道写入（自动补末尾 `\n`）。
  - **高风险分组保护**：发送前先经过 `src/utils/commandSafety.ts` 检查；若主机属于 `danger` 分组且脚本命中危险命令，不自动静默发送，改为弹窗确认或写入 Compose Bar 等待手动确认。
  - **不做复杂 Expect 问答机**（KISS 原则）：避免因远端提示词变化导致卡死或把密码错发到普通命令行。

### 4.4 断线自动重连（带指数退避与倒计时）
- **数据模型**（`AppSettings` 新增）：
  ```ts
  autoReconnect?: boolean          // 默认 false，不静默打破现有行为
  autoReconnectMaxAttempts?: number // 默认 5（1 ~ 20）
  ```
- **核心逻辑**（`src/App.vue` & `src/components/TerminalView.vue`）：
  - 在 `TerminalTab`（`src/types/index.ts`）新增运行态字段（不落盘）：
    - `reconnectAttempt?: number`
    - `reconnectNextAt?: number`（下次重试时间戳，供提示条 1s 倒计时展示）
    - `autoReconnectCancelled?: boolean`
  - **退避节奏**：`2s → 4s → 8s → 16s → 30s`（上限 30s）。
  - 复用 `handleReconnectTerminalTab(session, idx)`：保留 `uiId` 与回显历史，重连成功后清零计数并刷新关联 SFTP 目录。
- **关键熔断条件（绝不进入自动重连）**：
  1. 用户主动关闭标签或本地主动断开（区分 `reason`）。
  2. 失败原因属于 **认证失败 / 密码错误 / 主机密钥不匹配（MITM）/ 首次未知主机密钥待确认**。
  3. 主机认证方式为 `keyboard`（OTP 交互认证），自动重试会反复弹验证码框，应直接停在手动重连态。
  4. 用户点击提示条上的「取消自动重连」按钮，或标签页被关闭时立刻清除 timer。
- **UI 提示条**：
  - 断线横幅显示：`连接已断开 · 将在 4s 后自动重连（第 2/5 次）` + `[立即重连]` + `[取消]`。

### Phase 1 验收清单
- [ ] `Ctrl + 滚轮` 与 `Ctrl + +/-/0` 流畅缩放终端字号且不触发整个 WebView 缩放，重启后字号持久化。
- [ ] 设置中心可录制自定义快捷键、拦截冲突与危险保留键，录制后立即生效且支持恢复默认。
- [ ] 配置 `startupCommand` 后新连与重连均自动执行；高风险分组命中危险命令时不静默执行。
- [ ] 开启自动重连后模拟断开远端 sshd，倒计时按指数退避触发重连；手动取消或认证失败时可靠停止；关闭标签无孤儿定时器。
- [ ] `pnpm build` 与 `cd src-tauri && cargo check` 均无报错；浏览器预览模式不报错。

---

## 5. Phase 2：参数化命令片段 + 终端内拖入上传

> 目标：将现有的「静态片段条」与「仅文件树可拖放」升级为高频顺手的生产力工作流，纯前端闭环即可交付。

### 5.1 参数化命令片段 + 分组 / 搜索（Workflows / Snippets v2）
- **数据模型向后兼容扩展**（`src/types/index.ts`）：
  ```ts
  export interface SnippetItem {
    id: string
    label: string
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
  ```
- **模板解析器**（新增 `src/utils/snippetTemplate.ts`）：
  - 语法：`{{变量名}}` 或 `{{变量名:默认值}}`（例：`docker logs --tail={{lines:200}} -f {{container}}`）。
  - 同名变量在多处出现时合并为同一输入框，按首次出现顺序排列。
  - 纯静态片段（无 `{{...}}`）保持点击即发，零额外弹窗成本。
- **交互设计**：
  - **填参弹窗**（新增 `src/components/SnippetParamModal.vue`）：
    - 展示变量表单（带默认值预填，自动聚焦首个空参数）+ 底部实时只读预览渲染后的完整命令。
    - 底部双动作：「立即发送 (`Enter`)」与「填入命令输入框」（方便用户继续微调）。
    - 提交前照常过 `commandSafety.ts` 高风险检查。
  - **入口打通**：
    1. 终端顶栏快捷条：只显示 `pinned !== false` 且命中当前主机分组的片段；右侧新增「片段库」按钮，展开分类可搜索浮层。
    2. `src/components/CommandPalette.vue`（`Ctrl+K`）：在活动 SSH 会话中，支持直接模糊搜索片段标题 / 分类 / 命令内容，回车触发执行或填参。
  - **管理界面**（`src/components/SettingsModal.vue`「命令片段」Tab）：
    - 支持按分类筛选、编辑分类/描述/适用主机分组、切换「顶栏钉选」开关，并展示简短的参数语法示例。

### 5.2 终端内直接拖入文件上传
- **现状核实**：`src/App.vue` 的 `resolveDropTarget(x, y)` 目前只匹配 `[data-drop-target="sftp"]`，拖到终端黑框会弹 `请拖拽到左侧文件树或 SFTP 列表区域`。
- **改动方案**：
  - `src/components/TerminalView.vue` 的 xterm 容器增加属性：
    - SSH 会话且已连接：`data-drop-target="terminal"`、`:data-remote-path="effectiveUploadDir"`、`:data-session-id="sftpSessionId"`。
    - 本地终端会话：`data-drop-target="local-terminal"`。
  - `effectiveUploadDir` 回退链：`当前活动 Tab 的 cwd` → `SessionWorkspace 的 currentPath` → `~`（确保即使远端未发 OSC 7 也能上传到可靠目录，不静默失败）。
  - `src/App.vue` 的 `resolveDropTarget` 与悬浮跟随提示升级：
    - 命中 `sftp`：`释放以上传到 <dir>`（保持不变）。
    - 命中 `terminal`：`释放以上传到终端目录 <dir>`，释放后直接复用现有 SFTP 上传队列（与文件树拖放走完全同一条传输管线）。
    - 命中 `local-terminal`：`释放以插入本地路径到命令行`，释放后把转义/加引号后的本地文件路径写入当前本地终端输入流（不自动回车）。
- **边界条件**：
  - SSH 终端断开状态下不激活 `data-drop-target="terminal"`，避免向死会话投递任务。
  - 保持指针拖拽与 Tauri `dragDropEnabled` 协同，不引入 HTML5 drag 事件。

### Phase 2 验收清单
- [ ] 旧 `settings.json` 中的静态片段无缝兼容，默认仍显示在终端顶栏且点击无多余弹窗。
- [ ] 含 `{{var}}` / `{{var:default}}` 的片段弹出填参框、实时预览、同名复用、支持发送或填进 Compose Bar、高风险分组仍触发危险命令确认。
- [ ] `Ctrl+K` 可直接搜索并执行片段；按主机分组过滤生效。
- [ ] 从系统资源管理器拖单个/多个文件及文件夹到 SSH 终端区域，悬浮提示准确显示目标 `cwd`，释放后正常进入传输队列并上传；拖到本地终端正确插入路径。

---

## 6. Phase 3：SFTP 进阶三件套

> 目标：补齐重度 SFTP 运维场景的最后三块核心短板，严格遵守后端阻塞隔离、Shell 安全转义与资源释放规范。

### 6.0 后端公共安全辅助
- 在新模块 `src-tauri/src/sftp_ops.rs`（或在 `sftp.rs` 拆分独立子模块）提供：
  - `pub fn shell_quote(s: &str) -> String`：标准 POSIX 单引号转义（`'` 替换为 `'\''` 并包裹单引号），单测覆盖空格、引号、`$()`、反引号、分号、换行符、中文路径。
  - `pub fn validate_archive_name(name: &str) -> Result<(), String>`：拒绝空名、`/`、`\`、`..` 及控制字符。

### 6.1 远端搜索（文件名 / 文件内容）
- **后端命令**（注册到 `lib.rs`，走 `run_blocking`）：
  - `sftp_search_files(session_id, base_dir, query, mode, case_sensitive, include_hidden, max_results)`
  - 返回 `RemoteSearchResponse`：
    ```ts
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
    ```
- **远端执行策略**（走 `Conn::exec_with_timeout(..., Duration::from_secs(15))`）：
  - **按文件名（`mode = "name"`）**：
    - 使用 POSIX `find <dir> -maxdepth 8`（`include_hidden == false` 时排除 `*/.*`；匹配 `-name` 或 `-iname`），输出类型与路径，限制最多 `max_results + 1` 行（默认 200）以判定 `truncated`。
  - **按内容（`mode = "content"`）**：
    - 探测并优先使用 `rg --no-heading --line-number --max-count 5 --max-filesize 5M`；无 `rg` 时回退 `grep -rnI --binary-files=without-match`（默认跳过 `.git`、`node_modules`），同样限制输出条数与单行最大字符数（240 字符）防止长压缩 JS 行撑爆 IPC。
  - 所有查询词均加 `--` 终止选项解析，防止用户输入 `-rf` 等以 `-` 开头的关键字被当成参数。
- **前端交互**：
  - 在 `SftpView.vue` 工具栏（及 `FileTree.vue` 顶部图标）增加「远端搜索」抽屉/内联面板（保留原有当前目录纯前端过滤框，不混淆两者语义）。
  - 支持切换「搜文件名 / 搜内容」、区分大小写、包含隐藏文件、回车触发搜索、加载态与截断提示。
  - 点击结果项：目录直接导航进入；文件提供「定位目录」「编辑」「大日志预览」快捷操作（按内容命中且支持编辑时，尽量带入行号定位）。

### 6.2 右键压缩 / 解压
- **后端命令**（走 `run_blocking`，超时放宽至 `120s`）：
  - `sftp_compress(session_id, base_dir, names: Vec<String>, archive_name: String, format: "tar.gz" | "zip") -> Result<String, String>`
    - `tar.gz`：`cd <base_dir> && tar -czf <archive_name> -- <item1> <item2> ...`
    - `zip`：`cd <base_dir> && zip -rq <archive_name> -- <item1> <item2> ...`（若远端无 `zip`，返回明确提示「远端未安装 zip，建议改用 .tar.gz」）。
    - 执行前通过 SFTP `stat` 检查目标归档是否已存在，若已存在默认拒绝覆写（或由前端确认后带 `overwrite: true` 重试）。
  - `sftp_extract(session_id, archive_path: String, target_dir: String, create_subdir: bool) -> Result<String, String>`
    - 按扩展名分派：`.tar.gz`/`.tgz`（`tar -xzf`）、`.tar.bz2`（`tar -xjf`）、`.tar.xz`（`tar -xJf`）、`.tar`（`tar -xf`）、`.zip`（`unzip -o -q`）、`.gz` 单文件（`gzip -dc <src> > <dst>`）。
    - `create_subdir == true` 时先 `mkdir -p <target_dir>/<去后缀目录名>` 再解压进去，避免压缩包没有顶层目录时把当前目录解乱。
- **前端交互**：
  - `SftpView.vue` 与 `FileTree.vue` 右键菜单新增：
    - 任意文件/目录（`SftpView` 支持多选批量压缩）→「压缩为 .tar.gz」「压缩为 .zip」（走 `promptDialog` 确认归档名，自动补后缀）。
    - 匹配归档后缀的文件 →「解压到当前目录」「解压到同名文件夹」。
  - 执行中显示轻量 Toast/loading 状态，成功后自动刷新对应目录并提示生成路径。

### 6.3 大日志流式预览与实时追踪（Tail）
- **核心设计**：打破 `EditorModal.vue` 的 8MB 硬上限，提供专用的只读高性能日志查看器（支持数百 MB ~ 数 GB 文件秒开）。
- **后端命令**（`src-tauri/src/sftp.rs` + 独立 Tail 管理器 `src-tauri/src/log_tail.rs`）：
  1. `sftp_read_file_tail(session_id, path, tail_bytes: u64)`：
     - SFTP `stat` 获取文件总大小 `fileSize`；`offset = fileSize.saturating_sub(tail_bytes)`（默认 `256KB`），`seek(Start(offset))` 读取至文件尾。
     - 返回 `{ content, startOffset, endOffset, fileSize, truncatedHead: offset > 0 }`。
     - **UTF-8 与断行对齐**：若 `offset > 0`，跳过开头可能存在的 UTF-8 续字节（`0x80..=0xBF`）并推进到首个 `\n` 之后（若块内无换行则仅对齐 UTF-8 边界），确保首行完整不乱码。
  2. `sftp_read_file_chunk(session_id, path, start_offset, length)`：
     - 支持在查看器顶部点「向上加载更早日志（+256KB）」向前翻页，或点「加载文件开头」从 `0` 读取。
  3. `sftp_start_log_tail(app, session_id, path, from_offset)` → 返回 `tailId`：
     - 后端在 `rt::spawn` 启动轻量定时轮询任务（间隔 `800ms`，通过 `watch` channel 随时取消）：
       - 每次对文件做 `stat`：
         - `size > cursor`：增量读取 `min(size - cursor, 256KB)` 字节，经事件 `sftp-log-tail-<tailId>` 推送 `{ chunk, newOffset, fileSize, rotated: false }`。
         - `size < cursor`：判定为 logrotate / 截断，重置 `cursor = 0` 并推送 `rotated: true` 通知前端提示「文件已滚动或清空，已从头继续追踪」。
         - 连续出错（会话关闭）时发错误事件并自动退出任务。
  4. `sftp_stop_log_tail(tail_id)`：关闭弹窗或会话关闭时立即停止轮询并清理句柄（与会话关闭钩子联动，防泄漏）。
- **前端组件**：新增 `src/components/LogViewerModal.vue`
  - 顶栏：文件路径、文件总大小、当前展示字节区间、`[加载更早日志]`、`[实时追踪 Tail 开关]`、`[自动滚底]`、`[下载完整文件]`、`[清空视图]`。
  - 搜索过滤条：本地关键字过滤（支持高亮命中 / 仅看匹配行 / 忽略大小写），并复用轻量日志级别着色（ERROR 红 / WARN 黄 / INFO 蓝）。
  - 内存上限保护：前端视图行缓冲保留上限（如最多 20,000 行，实时追踪超出时淘汰最旧行），长时间挂 `Tail` 内存不涨。
- **入口整合**：
  - `SftpView.vue` / `FileTree.vue`：
    - 文件超过 `8MB` 时，双击或点「编辑」自动提示并直接以 `LogViewerModal` 打开（不再死胡同报错）。
    - 右键菜单对普通文本/日志文件增加「流式预览 / 实时追踪 (Tail)」入口。

### Phase 3 验收清单
- [ ] Rust 侧为 `shell_quote`、`validate_archive_name` 及 UTF-8 截断对齐补充单元测试并通过 `cargo test`。
- [ ] 远端搜索支持文件名与内容两种模式，含空格/引号/中文/`-` 开头关键字不注入、不报错；超 200 条有明确截断提示。
- [ ] 右键压缩单/多文件为 `.tar.gz` / `.zip` 成功并刷新列表；解压到当前目录与同名目录均正常；远端缺 `zip` 时给出清晰提示。
- [ ] 对 `> 8MB`（如 100MB）远端日志文件秒开尾部 256KB、中文不乱码、可向前加载更多；开启实时追踪后向远端追加日志 1s 内实时显示；模拟 `> file.log` 截断可自动检测并恢复；关闭弹窗后后端无残留轮询任务。
- [ ] 浏览器预览模式（`pnpm dev`）对上述三个入口均有合理 Mock 或友好降级提示，不抛未捕获异常。

---

## 7. Phase 4：命令块交互 + Zmodem 传输

> 目标：攻克两项技术复杂度较高的差异化特性，放最后独立推进，确保前 3 个 Phase 不受协议与终端渲染复杂度拖累。

### 7.1 命令块交互（OSC 133 + 启发式回退）
- **双轨信号采集**（新增 `src/composables/useCommandBlocks.ts`）：
  - **精确轨道（OSC 133）**：在 `TerminalView.vue` 中注册 `term.parser.registerOscHandler(133, ...)`（与现有 `OSC 7` / `1337` 同构）：
    - `133;A`：提示符开始；`133;B`：命令开始；`133;C`：命令输出开始（记录 `startTime` 与 `term.registerMarker()`）；`133;D;<exitCode>`：命令结束（计算 `durationMs`、`exitCode`、结束 marker）。
  - **启发式回退轨道（无 OSC 133 时默认启用）**：
    - 复用现有输入监听中对 `Enter` 的识别（仅非 alt-buffer 下）：记录提交命令文本、提交时刻与起始 marker；下一条命令提交或输出静默后收口，提供「复制该条输出」与「命令跳转」能力（不伪造退出码）。
- **UI 呈现（克制、不干扰原终端流）**：
  - 在终端左侧/右侧利用 xterm `registerDecoration` 渲染细微状态标记（成功绿点 / 失败红点 / 耗时角标如 `1.4s`）。
  - 鼠标悬停或通过快捷键触发命令块快捷动作：`复制命令`、`复制完整输出`（通过起止 marker 从 `term.buffer.active` 提取纯文本并去掉首尾提示符）、`跳到上一条 / 下一条命令`（如 `Ctrl+Shift+↑/↓`）。
  - **命令输出大纲 / 折叠抽屉**（轻量右侧或底部可切换面板）：列出当前会话最近的命令块列表（每条可展开/折叠查看输出、一键复制、点击跳回终端对应行），绕开 xterm.js 不能原位隐藏行的限制。
  - **设置项**：`AppSettings` 新增 `commandBlocksEnabled`（默认开启）；在设置中心提供可复制的 Bash / Zsh OSC 133 集成脚本片段（**不默认自动往远端注入脚本**，尊重生产环境洁净原则）。
- **内存治理**：每终端最多保留最近 `200` 条命令块元数据，超出淘汰最早记录并 `dispose()` 对应 xterm `marker` 与 `decoration`。

### 7.2 Zmodem (`rz` / `sz`) 传输支持
- **协议层改造**（新建 `src-tauri/src/zmodem.rs`，接入 `src-tauri/src/ssh.rs` 输出泵）：
  - **依赖评估**：优先评估轻量无阻塞的 Rust Zmodem 实现（如 `zmodem2` crate）或实现最小子集（ZRQINIT / ZRINIT / ZFILE / ZDATA / ZEOF / ZFIN / ZSKIP / CAN 中止）。
  - **字节流拦截机制**：
    1. `ssh.rs` 输出泵在 UTF-8 解码**之前**，将收到的原始 `&[u8]` 喂给轻量状态机检测 Zmodem 起始序列（`2a 2a 18 42 30 30` 等）。
    2. 检测到远端 `rz`（请求本地上传）：切换通道进入 Zmodem 模式（暂停转发控制字符到 xterm 与会话日志），向前端发事件 `ssh-zmodem-offer-<sessionId>`（`{ direction: 'upload' }`）。前端弹文件选择器后调 `zmodem_accept_upload(sessionId, localPaths)` 或 `zmodem_cancel(sessionId)`。
    3. 检测到远端 `sz`（远端下发文件）：通知前端弹保存目录选择器，用户确认后调 `zmodem_accept_download(sessionId, targetDir)`，开始接收落盘（同名冲突采用安全重命名或前端确认）。
    4. 传输进度通过统一事件接入现有 `TransferDrawer.vue` 展示（标注 `Zmodem 上传/下载`）。
    5. 超时/取消/出错：后端发送标准 Zmodem 中止序列（`5 × 0x18 + 5 × 0x08`）并立即切回普通 PTY 转发，向终端输出一行清晰状态提示，防止 Shell 卡死。
- **配置与开关**：
  - `AppSettings` 新增 `zmodemEnabled`（默认 `true`，遇奇异二进制输出误触发时用户可一键关闭）。
- **边界条件**：
  - 本地终端不启用 Zmodem 检测。
  - Zmodem 传输期间暂停将二进制传输帧写入会话日志（`LogSink`），避免日志瞬间膨胀。
  - Zmodem 传输期间前端发来的普通键盘输入（除 `Ctrl+C` 触发中止外）暂存或忽略，防止破坏协议帧。

### Phase 4 验收清单
- [ ] 未配置 OSC 133 的普通 Linux 主机下，启发式命令块能正确记录命令边界、支持一键复制输出与上下命令跳转，且在 `vim` / `htop` / `less`（alt-buffer）中完全静默不干扰。
- [ ] 配置 OSC 133 后，准确展示每条命令的退出码颜色与执行耗时；连续执行 300 条命令无内存/Decoration 泄漏。
- [ ] 远端执行 `rz` 自动弹出本地文件选择并成功上传；执行 `sz <file>` 自动弹出目录选择并成功下载，文件 MD5 与源一致；中途取消能干净恢复 Shell 提示符不卡死。

---

## 8. 新增接口与配置变更总览（速查表）

### 8.1 前端设置增量（`~/.snail-ssh/settings.json`）
| 字段 | 类型 | 默认值 | 所属 Phase |
| :--- | :--- | :--- | :--- |
| `shortcuts` | `Partial<Record<ShortcutActionId, string>>` | `{}`（回退内置默认） | Phase 1 |
| `autoReconnect` | `boolean` | `false` | Phase 1 |
| `autoReconnectMaxAttempts` | `number` | `5` | Phase 1 |
| `snippets[].category` | `string \| undefined` | `undefined` | Phase 2 |
| `snippets[].description` | `string \| undefined` | `undefined` | Phase 2 |
| `snippets[].groupIds` | `string[] \| undefined` | `undefined` | Phase 2 |
| `snippets[].pinned` | `boolean \| undefined` | `true`（缺省） | Phase 2 |
| `commandBlocksEnabled` | `boolean` | `true` | Phase 4 |
| `zmodemEnabled` | `boolean` | `true` | Phase 4 |

### 8.2 主机资产增量（`~/.snail-ssh/hosts.json`）
| 字段 | 类型 | 默认值 | 所属 Phase |
| :--- | :--- | :--- | :--- |
| `startupCommand` | `string \| undefined` | `undefined` | Phase 1 |
| `startupDelayMs` | `number \| undefined` | `500` | Phase 1 |

### 8.3 新增后端 Tauri 命令清单
| 命令名 | 所属模块 | 调度包装 | 所属 Phase |
| :--- | :--- | :--- | :--- |
| `sftp_search_files` | `sftp_ops.rs` | `run_blocking` | Phase 3 |
| `sftp_compress` | `sftp_ops.rs` | `run_blocking` | Phase 3 |
| `sftp_extract` | `sftp_ops.rs` | `run_blocking` | Phase 3 |
| `sftp_read_file_tail` | `sftp.rs` | `run_blocking` + `run_sftp` | Phase 3 |
| `sftp_read_file_chunk` | `sftp.rs` | `run_blocking` + `run_sftp` | Phase 3 |
| `sftp_start_log_tail` | `log_tail.rs` | `run_blocking` / `rt::spawn` | Phase 3 |
| `sftp_stop_log_tail` | `log_tail.rs` | 轻量状态操作 | Phase 3 |
| `zmodem_accept_upload` | `zmodem.rs` | 通道信号回传 | Phase 4 |
| `zmodem_accept_download` | `zmodem.rs` | 通道信号回传 | Phase 4 |
| `zmodem_cancel` | `zmodem.rs` | 通道信号回传 | Phase 4 |

---

## 9. 执行与交付纪律（供后续新会话遵循）

1. **按 Phase 独立开发与提交**：每开一次新会话建议只聚焦 1 个 Phase（或 Phase 内的独立子项），避免单次变更面过大。
2. **改动前备份**：修改既有核心文件前，按项目习惯备份到 `backups/<任务名>/`。
3. **同步更新文档**：每个 Phase 完成后，同步更新 `README.md` 的「核心功能」与「已知限制」章节（例如：自动重连的熔断条件、压缩/搜索对远端命令的依赖、Zmodem 开关、OSC 133 说明）。
4. **每次交付必跑验证**：
   ```bash
   pnpm build                      # vue-tsc --noEmit + vite build
   cd src-tauri && cargo check     # Rust 编译检查
   cd src-tauri && cargo test      # Phase 3/4 新增单测后必跑
   ```
5. 未做真实桌面端运行验证的项，交付说明中需如实标注「已完成静态检查，未执行运行验证」。
