<template>
  <div
    v-if="open"
    data-snail-modal="settings"
    class="fixed inset-0 bg-black/70 backdrop-blur-sm z-50 flex items-center justify-center p-4 transition-opacity"
    @click="$emit('close')"
  >
    <div
      class="w-full max-w-3xl h-[78vh] bg-surface-sidebar border border-surface-border rounded-2xl shadow-2xl overflow-hidden flex flex-col"
      @click.stop
    >
      <!-- 顶栏 -->
      <div class="px-5 py-3.5 border-b border-surface-border flex items-center justify-between bg-surface-card/30 shrink-0">
        <div class="flex items-center gap-2.5">
          <div class="w-8 h-8 rounded-lg bg-brand-500/10 border border-brand-500/20 flex items-center justify-center text-brand-400">
            <Settings class="w-4 h-4" />
          </div>
          <div>
            <h2 class="text-sm font-bold text-white">设置中心</h2>
            <p class="text-[11px] text-surface-subtle">
              改动即时生效；配置文件位置见「存储与安全」
            </p>
          </div>
        </div>
        <button @click="$emit('close')" class="p-1.5 rounded-lg hover:bg-surface-elevated text-slate-400 hover:text-white transition-colors">
          <X class="w-4 h-4" />
        </button>
      </div>

      <div class="flex-1 flex overflow-hidden">
        <!-- 左侧分区导航 -->
        <nav class="w-40 border-r border-surface-border bg-surface-card/20 p-2 space-y-0.5 shrink-0 overflow-y-auto custom-scrollbar">
          <button
            v-for="tab in tabs"
            :key="tab.key"
            @click="activeTab = tab.key"
            class="w-full flex items-center gap-2 px-2.5 py-2 rounded-lg text-xs transition-colors text-left"
            :class="activeTab === tab.key
              ? 'bg-brand-500/15 text-emerald-400 font-medium'
              : 'text-surface-subtle hover:text-slate-200 hover:bg-surface-card'"
          >
            <component :is="tab.icon" class="w-3.5 h-3.5 shrink-0" />
            <span class="truncate">{{ tab.label }}</span>
          </button>
        </nav>

        <!-- 右侧内容 -->
        <div class="flex-1 overflow-y-auto custom-scrollbar p-5 space-y-5">
          <!-- ============ 终端外观 ============ -->
          <template v-if="activeTab === 'terminal'">
            <section class="space-y-3">
              <h3 class="text-xs font-semibold text-slate-200">字体与字号</h3>
              <div class="space-y-1.5">
                <label class="text-[11px] text-slate-400">字体族</label>
                <input
                  v-model="fontFamilyInput"
                  type="text"
                  spellcheck="false"
                  placeholder="如: JetBrains Mono, Fira Code, Consolas, monospace"
                  class="w-full bg-surface-card border border-surface-border rounded-lg px-3 py-2 text-xs text-white focus:outline-none focus:border-brand-500 transition-colors font-mono"
                />
                <p class="text-[10px] text-slate-500">
                  按字体名填写，多个用逗号分隔、从左到右回退；名字带空格会自动加引号，本机未安装的字体由系统替换。
                </p>
              </div>
              <div class="grid grid-cols-2 gap-4">
                <div class="space-y-1.5">
                  <label class="text-[11px] text-slate-400">字号 ({{ settings.terminal.fontSize }}px)</label>
                  <input
                    v-model.number="settings.terminal.fontSize"
                    type="range"
                    min="9"
                    max="28"
                    step="1"
                    class="w-full accent-emerald-500"
                  />
                </div>
                <div class="space-y-1.5">
                  <label class="text-[11px] text-slate-400">行高 ({{ settings.terminal.lineHeight.toFixed(2) }})</label>
                  <input
                    v-model.number="settings.terminal.lineHeight"
                    type="range"
                    min="1"
                    max="2.4"
                    step="0.05"
                    class="w-full accent-emerald-500"
                  />
                </div>
              </div>
            </section>

            <section class="space-y-3 pt-1">
              <h3 class="text-xs font-semibold text-slate-200">光标</h3>
              <div class="grid grid-cols-2 gap-4">
                <div class="space-y-1.5">
                  <label class="text-[11px] text-slate-400">形状</label>
                  <select
                    v-model="settings.terminal.cursorStyle"
                    class="w-full bg-surface-card border border-surface-border rounded-lg px-3 py-2 text-xs text-white focus:outline-none focus:border-brand-500"
                  >
                    <option value="block">方块 (Block)</option>
                    <option value="underline">下划线 (Underline)</option>
                    <option value="bar">竖线 (Bar)</option>
                  </select>
                </div>
                <label class="flex items-center gap-2 pt-5 text-xs text-slate-300 cursor-pointer">
                  <input v-model="settings.terminal.cursorBlink" type="checkbox" class="accent-emerald-500" />
                  <span>光标闪烁</span>
                </label>
              </div>
            </section>

            <section class="space-y-2 pt-1">
              <h3 class="text-xs font-semibold text-slate-200">配色主题</h3>
              <div class="grid grid-cols-2 gap-2">
                <button
                  v-for="preset in TERMINAL_THEMES"
                  :key="preset.id"
                  @click="settings.terminal.themeId = preset.id"
                  class="flex items-center gap-2.5 p-2 rounded-lg border transition-all text-left"
                  :class="settings.terminal.themeId === preset.id
                    ? 'border-brand-500 bg-brand-500/10'
                    : 'border-surface-border bg-surface-card hover:border-brand-500/40'"
                >
                  <span
                    class="w-9 h-9 rounded-md border border-black/30 shrink-0 flex items-end justify-center gap-0.5 pb-1"
                    :style="{ background: preset.theme.background }"
                  >
                    <span class="w-1 h-2.5 rounded-sm" :style="{ background: preset.theme.red }"></span>
                    <span class="w-1 h-3.5 rounded-sm" :style="{ background: preset.theme.green }"></span>
                    <span class="w-1 h-2 rounded-sm" :style="{ background: preset.theme.yellow }"></span>
                    <span class="w-1 h-3 rounded-sm" :style="{ background: preset.theme.blue }"></span>
                  </span>
                  <span class="text-[11px] text-slate-300 leading-tight">{{ preset.label }}</span>
                </button>
              </div>
            </section>

            <section class="space-y-2 pt-1 border-t border-surface-border/60">
              <label class="flex items-start gap-2.5 cursor-pointer">
                <input v-model="settings.commandBarEnabled" type="checkbox" class="accent-emerald-500 mt-0.5" />
                <span>
                  <span class="text-xs text-slate-200 block">显示独立命令输入框</span>
                  <span class="text-[10px] text-slate-500 block leading-relaxed">
                    终端底部的输入条，适合粘贴长命令、写多行脚本后再一次性发送；
                    <span class="font-mono">vim</span> / <span class="font-mono">htop</span> 等交互式程序仍请直接在终端里操作。
                  </span>
                </span>
              </label>
              <label class="flex items-start gap-2.5 cursor-pointer">
                <input v-model="settings.historySuggestEnabled" type="checkbox" class="accent-emerald-500 mt-0.5" />
                <span>
                  <span class="text-xs text-slate-200 block">显示历史补全</span>
                  <span class="text-[10px] text-slate-500 block leading-relaxed">
                    开启后终端底部固定留出一行，输入时在该行显示历史候选，不再把终端内容挤上挤下。
                    方向键或悬停选中后按 <span class="font-mono">Enter</span> 写入命令行，不会直接执行；<span class="font-mono">Tab</span> 仍交给终端自身补全。
                    关闭后不显示，也不拦截方向键。
                  </span>
                </span>
              </label>
              <label class="flex items-start gap-2.5 cursor-pointer">
                <input v-model="settings.remoteMonitorEnabled" type="checkbox" class="accent-emerald-500 mt-0.5" />
                <span>
                  <span class="text-xs text-slate-200 block">新建会话默认展开远程监控条</span>
                  <span class="text-[10px] text-slate-500 block leading-relaxed">
                    开启后连接主机时自动在工作区底部显示 CPU / 内存 / 网速 / 磁盘指标栏（每 2.5 秒采样一次）。
                    只影响之后新建的会话；已打开的会话可用文件树工具栏的监控按钮或信息栏右侧红点单独开关。
                  </span>
                </span>
              </label>
              <div class="pt-2 border-t border-surface-border/60 space-y-2">
                <h3 class="text-xs font-semibold text-slate-200">本地终端</h3>
                <p class="text-[10px] text-slate-500 leading-relaxed">
                  工作目录在侧边栏「本地终端」的目录列表里维护，这里不再设置单一路径。
                  Windows 上程序留空时按这个顺序找 shell：PATH 里的 PowerShell 7（pwsh）、
                  <span class="font-mono">Program Files\PowerShell\7\pwsh.exe</span>、
                  Windows PowerShell、cmd。macOS / Linux 则是 <span class="font-mono">$SHELL</span>、bash、sh。
                  参数按空格和引号拆开，不会经过 <span class="font-mono">cmd /c</span>。
                  保存后只影响之后新开的标签和「重新打开」，已经在跑的进程不会重启，改目录列表也不会换掉正在跑的进程。
                </p>
                <div class="space-y-1.5">
                  <label class="text-[11px] text-slate-400">程序（留空则自动探测 PowerShell 7）</label>
                  <input
                    v-model="settings.localShell.program"
                    type="text"
                    spellcheck="false"
                    placeholder="例如 C:\Program Files\PowerShell\7\pwsh.exe"
                    class="w-full bg-surface-card border border-surface-border rounded-lg px-3 py-2 text-xs text-white focus:outline-none focus:border-brand-500 transition-colors font-mono"
                  />
                </div>
                <div class="space-y-1.5">
                  <label class="text-[11px] text-slate-400">参数（可空）</label>
                  <input
                    v-model="settings.localShell.args"
                    type="text"
                    spellcheck="false"
                    placeholder="例如 -NoLogo -NoProfile"
                    class="w-full bg-surface-card border border-surface-border rounded-lg px-3 py-2 text-xs text-white focus:outline-none focus:border-brand-500 transition-colors font-mono"
                  />
                </div>
              </div>
              <div class="pt-2 border-t border-surface-border/60 space-y-2">
                <h3 class="text-xs font-semibold text-slate-200">鼠标</h3>
                <label class="flex items-start gap-2.5 cursor-pointer">
                  <input v-model="settings.selectToCopy" type="checkbox" class="accent-emerald-500 mt-0.5" />
                  <span>
                    <span class="text-xs text-slate-200 block">选中即复制</span>
                    <span class="text-[10px] text-slate-500 block leading-relaxed">
                      拖选、双击选词或三击选行后，自动把选中文本写入剪贴板，不弹提示。
                      终端顶栏的选中按钮是同一个开关。
                    </span>
                  </span>
                </label>
                <label class="flex items-start gap-2.5 cursor-pointer">
                  <input v-model="settings.pasteOnRightClick" type="checkbox" class="accent-emerald-500 mt-0.5" />
                  <span>
                    <span class="text-xs text-slate-200 block">右键粘贴</span>
                    <span class="text-[10px] text-slate-500 block leading-relaxed">
                      在终端里单击右键直接粘贴剪贴板，不再弹出菜单。
                      需要复制、全选、查找或清屏时，按住 <span class="font-mono">Shift</span> 或 <span class="font-mono">Ctrl</span> 再右键。
                      <span class="font-mono">Ctrl+Shift+V</span> 仍然可用。
                    </span>
                  </span>
                </label>
              </div>
              <div class="pt-2 border-t border-surface-border/60 space-y-2">
                <h3 class="text-xs font-semibold text-slate-200">传输面板</h3>
                <label class="flex items-start gap-2.5 cursor-pointer">
                  <input v-model="settings.transferPanelAutoHide" type="checkbox" class="accent-emerald-500 mt-0.5" />
                  <span>
                    <span class="text-xs text-slate-200 block">传输结束后自动收起</span>
                    <span class="text-[10px] text-slate-500 block leading-relaxed">
                      全部任务结束 5 秒后自动折叠传输抽屉，并清掉「已完成」记录；
                      失败 / 取消记录会保留，有失败任务时面板保持展开，
                      随时可用 <span class="font-mono">Ctrl+T</span> 找回并重试。
                    </span>
                  </span>
                </label>
              </div>
              <div class="pt-2 border-t border-surface-border/60 space-y-2.5">
                <h3 class="text-xs font-semibold text-slate-200">断线自动重连</h3>
                <label class="flex items-start gap-2.5 cursor-pointer">
                  <input v-model="settings.autoReconnect" type="checkbox" class="accent-emerald-500 mt-0.5" />
                  <span>
                    <span class="text-xs text-slate-200 block">SSH 意外断线后自动重连</span>
                    <span class="text-[10px] text-slate-500 block leading-relaxed">
                      采用指数退避（2s → 4s → 8s → 16s → 30s），保留终端回显历史并刷新 SFTP。
                      认证失败、主机密钥异常、交互式 OTP 及手动取消不会进入自动重连。
                    </span>
                  </span>
                </label>
                <div v-if="settings.autoReconnect" class="flex items-center gap-3 pl-6">
                  <label class="text-[11px] text-slate-400">最大重试次数</label>
                  <input
                    v-model.number="settings.autoReconnectMaxAttempts"
                    type="number"
                    min="1"
                    max="20"
                    class="w-20 bg-surface-card border border-surface-border rounded-lg px-2.5 py-1 text-xs text-white focus:outline-none focus:border-brand-500 font-mono"
                  />
                  <span class="text-[10px] text-slate-500">默认 5 次（1 ~ 20）</span>
                </div>
              </div>
              <div class="pt-2 border-t border-surface-border/60 space-y-2.5">
                <h3 class="text-xs font-semibold text-slate-200">命令块交互与 Zmodem</h3>
                <label class="flex items-start gap-2.5 cursor-pointer">
                  <input v-model="settings.commandBlocksEnabled" type="checkbox" class="accent-emerald-500 mt-0.5" />
                  <span>
                    <span class="text-xs text-slate-200 block">启用命令块交互（OSC 133 + 启发式回退）</span>
                    <span class="text-[10px] text-slate-500 block leading-relaxed">
                      自动记录每条命令的边界，支持状态/耗时标记、一键复制整段输出、上下命令跳转（<span class="font-mono">Ctrl+Shift+↑/↓</span>）与命令输出大纲折叠查看。
                      未配置 OSC 133 时自动启用启发式轨道，且绝不自动向远端注入脚本。
                    </span>
                  </span>
                </label>
                <div v-if="settings.commandBlocksEnabled" class="pl-6 flex flex-wrap items-center gap-2 text-[10px]">
                  <span class="text-slate-500">可选 OSC 133 集成脚本（手动写入远端 Shell 配置以获取精确退出码与耗时）：</span>
                  <button
                    type="button"
                    @click="copyOsc133('bash')"
                    class="px-2 py-0.5 rounded bg-surface-card hover:bg-surface-elevated border border-surface-border text-emerald-300 transition-colors"
                  >
                    复制 Bash 集成脚本
                  </button>
                  <button
                    type="button"
                    @click="copyOsc133('zsh')"
                    class="px-2 py-0.5 rounded bg-surface-card hover:bg-surface-elevated border border-surface-border text-cyan-300 transition-colors"
                  >
                    复制 Zsh 集成脚本
                  </button>
                </div>
                <label class="flex items-start gap-2.5 cursor-pointer">
                  <input v-model="settings.zmodemEnabled" type="checkbox" class="accent-emerald-500 mt-0.5" />
                  <span>
                    <span class="text-xs text-slate-200 block">启用 Zmodem (rz / sz) 自动检测</span>
                    <span class="text-[10px] text-slate-500 block leading-relaxed">
                      在 SSH 终端中运行 <span class="font-mono">rz</span> / <span class="font-mono">sz</span> 时自动弹出本地文件或保存目录选择器，传输进度接入右下角传输队列，按 <span class="font-mono">Ctrl+C</span> 可随时中止。
                      如遇特殊二进制输出误触发，可在此一键关闭。
                    </span>
                  </span>
                </label>
              </div>
            </section>
          </template>

          <!-- ============ 命令片段 ============ -->
          <template v-else-if="activeTab === 'snippets'">
            <section class="space-y-3">
              <div class="flex items-center justify-between gap-2">
                <div>
                  <h3 class="text-xs font-semibold text-slate-200">常用指令片段（支持参数化模板）</h3>
                  <p class="text-[10px] text-slate-500">
                    钉选片段显示在终端顶栏，全部片段可在终端「片段库」与 <span class="font-mono">Ctrl+K</span> 中搜索执行
                  </p>
                </div>
                <button
                  @click="addSnippet"
                  class="flex items-center gap-1 px-2.5 py-1 rounded-lg bg-brand-500 hover:bg-brand-600 text-slate-950 font-semibold text-[11px] transition-all shrink-0"
                >
                  <Plus class="w-3 h-3" />
                  <span>新增</span>
                </button>
              </div>

              <!-- 参数语法示例提示 -->
              <div class="px-3 py-2 rounded-lg bg-surface-card/60 border border-surface-border/80 text-[10px] text-slate-400 leading-relaxed">
                参数语法：使用 <span class="font-mono text-amber-300" v-text="'{{变量名}}'"></span> 或
                <span class="font-mono text-amber-300" v-text="'{{变量名:默认值}}'"></span>，例如
                <code class="font-mono text-emerald-300 bg-surface-highlight px-1 py-0.5 rounded" v-text="'docker logs --tail={{lines:200}} -f {{container}}'"></code>。
                纯静态片段点击直接发送，含参数片段会弹出填参预览框。
              </div>

              <!-- 分类筛选与搜索 -->
              <div class="flex flex-wrap items-center gap-1.5">
                <button
                  v-for="cat in snippetCategories"
                  :key="cat"
                  @click="snippetCategoryFilter = cat"
                  class="px-2 py-0.5 rounded-full text-[10px] border transition-colors"
                  :class="snippetCategoryFilter === cat
                    ? 'bg-brand-500/15 text-emerald-300 border-brand-500/40'
                    : 'bg-surface-card text-slate-400 border-surface-border hover:text-slate-200'"
                >
                  {{ cat === '__all__' ? '全部分类' : cat }}
                </button>
                <input
                  v-model="snippetSearchQuery"
                  type="text"
                  placeholder="搜索片段..."
                  class="ml-auto w-40 bg-surface-card border border-surface-border rounded-lg px-2.5 py-1 text-[11px] text-white placeholder:text-slate-500 focus:outline-none focus:border-brand-500"
                />
              </div>

              <div v-if="filteredSnippets.length === 0" class="text-[11px] text-slate-500 py-6 text-center border border-dashed border-surface-border rounded-lg">
                {{ settings.snippets.length === 0 ? '还没有片段，点击「新增」添加第一条' : '当前筛选下没有匹配的片段' }}
              </div>

              <div
                v-for="entry in filteredSnippets"
                :key="entry.item.id"
                class="p-2.5 rounded-lg bg-surface-card/60 border border-surface-border space-y-2"
              >
                <div class="flex items-center gap-2">
                  <input
                    v-model="entry.item.label"
                    type="text"
                    placeholder="显示名称"
                    class="w-36 shrink-0 bg-surface-card border border-surface-border rounded-lg px-2 py-1.5 text-[11px] text-white focus:outline-none focus:border-brand-500 font-mono"
                  />
                  <input
                    v-model="entry.item.category"
                    type="text"
                    placeholder="分类（默认）"
                    class="w-28 shrink-0 bg-surface-card border border-surface-border rounded-lg px-2 py-1.5 text-[11px] text-white focus:outline-none focus:border-brand-500"
                  />
                  <input
                    v-model="entry.item.description"
                    type="text"
                    placeholder="简短说明（可选）"
                    class="flex-1 min-w-0 bg-surface-card border border-surface-border rounded-lg px-2 py-1.5 text-[11px] text-white focus:outline-none focus:border-brand-500"
                  />
                  <label class="flex items-center gap-1 text-[10px] text-slate-300 cursor-pointer shrink-0" title="勾选后显示在终端顶部快捷栏">
                    <input
                      type="checkbox"
                      :checked="entry.item.pinned !== false"
                      @change="entry.item.pinned = ($event.target as HTMLInputElement).checked"
                      class="accent-emerald-500"
                    />
                    <span>顶栏钉选</span>
                  </label>
                  <button
                    @click="moveSnippet(entry.index, -1)"
                    :disabled="entry.index === 0"
                    class="p-1 rounded hover:bg-surface-elevated text-slate-400 hover:text-white disabled:opacity-30 disabled:cursor-not-allowed"
                    title="上移"
                  >
                    <ChevronUp class="w-3.5 h-3.5" />
                  </button>
                  <button
                    @click="moveSnippet(entry.index, 1)"
                    :disabled="entry.index === settings.snippets.length - 1"
                    class="p-1 rounded hover:bg-surface-elevated text-slate-400 hover:text-white disabled:opacity-30 disabled:cursor-not-allowed"
                    title="下移"
                  >
                    <ChevronDown class="w-3.5 h-3.5" />
                  </button>
                  <button
                    @click="settings.snippets.splice(entry.index, 1)"
                    class="p-1 rounded hover:bg-rose-500/15 text-slate-400 hover:text-rose-400 transition-colors"
                    title="删除"
                  >
                    <Trash2 class="w-3.5 h-3.5" />
                  </button>
                </div>

                <input
                  v-model="entry.item.cmd"
                  type="text"
                  placeholder="发送到终端的命令（支持 {{变量}} / {{变量:默认值}}，末尾带 \n 立即执行）"
                  class="w-full bg-surface-card border border-surface-border rounded-lg px-2.5 py-1.5 text-[11px] text-emerald-300 focus:outline-none focus:border-brand-500 font-mono"
                />

                <!-- 适用主机分组 -->
                <div class="flex flex-wrap items-center gap-1.5 text-[10px] text-slate-500">
                  <span>适用分组:</span>
                  <button
                    type="button"
                    @click="entry.item.groupIds = undefined"
                    class="px-1.5 py-0.5 rounded border transition-colors"
                    :class="!entry.item.groupIds || entry.item.groupIds.length === 0
                      ? 'bg-brand-500/15 text-emerald-300 border-brand-500/40'
                      : 'bg-surface-card text-slate-400 border-surface-border hover:text-slate-200'"
                  >
                    全部主机
                  </button>
                  <button
                    v-for="g in settings.groups"
                    :key="g.id"
                    type="button"
                    @click="toggleSnippetGroup(entry.item, g.id)"
                    class="px-1.5 py-0.5 rounded border transition-colors flex items-center gap-1"
                    :class="entry.item.groupIds?.includes(g.id)
                      ? 'bg-brand-500/15 text-emerald-300 border-brand-500/40'
                      : 'bg-surface-card text-slate-400 border-surface-border hover:text-slate-200'"
                  >
                    <span class="w-1.5 h-1.5 rounded-full" :class="groupColorOf(g.color).dot"></span>
                    <span>{{ g.label }}</span>
                  </button>
                </div>
              </div>

              <p class="text-[10px] text-slate-500 leading-relaxed pt-1">
                命令末尾是否带换行由你自己决定：带 <span class="font-mono">\n</span> 会立即执行，不带则只填进命令行等待确认。
              </p>
            </section>
          </template>

          <!-- ============ 目录书签 ============ -->
          <template v-else-if="activeTab === 'bookmarks'">
            <section class="space-y-2">
              <div class="flex items-center justify-between">
                <div>
                  <h3 class="text-xs font-semibold text-slate-200">SFTP 常用目录</h3>
                  <p class="text-[10px] text-slate-500">文件工作区书签下拉中显示，支持 <span class="font-mono">~</span> 与绝对路径</p>
                </div>
                <button
                  @click="addBookmark"
                  class="flex items-center gap-1 px-2.5 py-1 rounded-lg bg-brand-500 hover:bg-brand-600 text-slate-950 font-semibold text-[11px] transition-all"
                >
                  <Plus class="w-3 h-3" />
                  <span>新增</span>
                </button>
              </div>

              <div v-if="settings.bookmarks.length === 0" class="text-[11px] text-slate-500 py-6 text-center border border-dashed border-surface-border rounded-lg">
                还没有书签
              </div>

              <div v-for="b in settings.bookmarks" :key="b.id" class="flex items-center gap-2">
                <input
                  v-model="b.label"
                  type="text"
                  placeholder="名称"
                  class="w-40 shrink-0 bg-surface-card border border-surface-border rounded-lg px-2 py-1.5 text-[11px] text-white focus:outline-none focus:border-brand-500"
                />
                <input
                  v-model="b.path"
                  type="text"
                  placeholder="/var/log"
                  class="flex-1 bg-surface-card border border-surface-border rounded-lg px-2 py-1.5 text-[11px] text-white focus:outline-none focus:border-brand-500 font-mono"
                />
                <button
                  @click="settings.bookmarks = settings.bookmarks.filter(x => x.id !== b.id)"
                  class="p-1 rounded hover:bg-rose-500/15 text-slate-400 hover:text-rose-400 transition-colors"
                  title="删除"
                >
                  <Trash2 class="w-3.5 h-3.5" />
                </button>
              </div>
            </section>
          </template>

          <!-- ============ 主机分组 ============ -->
          <template v-else-if="activeTab === 'groups'">
            <section class="space-y-2">
              <div class="flex items-center justify-between">
                <div>
                  <h3 class="text-xs font-semibold text-slate-200">主机分组</h3>
                  <p class="text-[10px] text-slate-500">
                    分组 id 与主机配置里的 <span class="font-mono">group</span> 字段对应；改名只影响显示，不影响已有主机
                  </p>
                </div>
                <button
                  @click="addGroup"
                  class="flex items-center gap-1 px-2.5 py-1 rounded-lg bg-brand-500 hover:bg-brand-600 text-slate-950 font-semibold text-[11px] transition-all"
                >
                  <Plus class="w-3 h-3" />
                  <span>新增分组</span>
                </button>
              </div>

              <div v-for="g in settings.groups" :key="g.id" class="p-2.5 rounded-lg bg-surface-card/60 border border-surface-border space-y-2">
                <div class="flex items-center gap-2">
                  <span class="w-2.5 h-2.5 rounded-full shrink-0" :class="groupColorOf(g.color).dot"></span>
                  <input
                    v-model="g.label"
                    type="text"
                    placeholder="分组显示名"
                    class="flex-1 bg-surface-card border border-surface-border rounded-lg px-2 py-1.5 text-[11px] text-white focus:outline-none focus:border-brand-500"
                  />
                  <span class="text-[10px] font-mono text-slate-500 px-1.5 py-0.5 rounded bg-surface-highlight shrink-0">
                    {{ g.id }}
                  </span>
                  <label class="flex items-center gap-1.5 text-[10px] text-slate-400 shrink-0 cursor-pointer" title="该分组下的主机会在发送危险命令、批量删除前额外确认">
                    <input v-model="g.danger" type="checkbox" class="accent-rose-500" />
                    <span>高风险</span>
                  </label>
                  <button
                    @click="removeGroup(g.id)"
                    :disabled="settings.groups.length <= 1"
                    class="p-1 rounded hover:bg-rose-500/15 text-slate-400 hover:text-rose-400 transition-colors disabled:opacity-30 disabled:cursor-not-allowed"
                    title="删除分组（组内主机不会被删除，会回退到「未分组」样式）"
                  >
                    <Trash2 class="w-3.5 h-3.5" />
                  </button>
                </div>
                <div class="flex items-center gap-1.5 pl-4">
                  <button
                    v-for="(palette, key) in GROUP_COLORS"
                    :key="key"
                    @click="g.color = key"
                    class="w-5 h-5 rounded-full border-2 transition-all"
                    :class="[palette.dot, g.color === key ? 'border-white scale-110' : 'border-transparent hover:scale-105']"
                    :title="palette.label"
                  ></button>
                </div>
              </div>
            </section>
          </template>

          <!-- ============ 存储与安全 ============ -->
          <template v-else-if="activeTab === 'security'">
            <section class="space-y-2">
              <div class="flex items-center justify-between">
                <div>
                  <h3 class="text-xs font-semibold text-slate-200">存储与安全</h3>
                  <p class="text-[10px] text-slate-500">凭证保管方式与 hosts.json 的落盘健康状态</p>
                </div>
                <button
                  @click="refreshStorageHealth"
                  :disabled="healthLoading"
                  class="flex items-center gap-1 px-2.5 py-1 rounded-lg bg-surface-card hover:bg-surface-elevated border border-surface-border text-[11px] text-slate-300 hover:text-white transition-colors disabled:opacity-50 disabled:cursor-not-allowed"
                >
                  <RefreshCw class="w-3 h-3" :class="healthLoading ? 'animate-spin' : ''" />
                  <span>重新检测</span>
                </button>
              </div>

              <!-- 查不到时只说查不到：旧后端 / 浏览器预览下不能渲染成故障 -->
              <div
                v-if="!storageHealth"
                class="text-[11px] text-slate-500 py-6 text-center border border-dashed border-surface-border rounded-lg leading-relaxed"
              >
                未获取到存储状态（浏览器预览或后端版本较旧）
              </div>

              <template v-else>
                <!-- 钥匙串正常 -->
                <div v-if="storageHealth.keyringOk" class="flex items-start gap-2.5 p-2.5 rounded-lg bg-surface-card/60 border border-surface-border">
                  <span class="mt-1 w-2 h-2 rounded-full bg-emerald-500 shrink-0"></span>
                  <div>
                    <p class="text-[11px] text-slate-200">凭证由系统钥匙串保管</p>
                    <p class="text-[10px] text-slate-500 leading-relaxed">
                      主机密码与私钥口令不会写入 <span class="font-mono">hosts.json</span>，该文件里只留标识与连接信息。
                    </p>
                  </div>
                </div>

                <!-- 钥匙串不可用：凭证正在明文落盘，必须让用户看见 -->
                <div v-else class="p-2.5 rounded-lg bg-amber-500/10 border border-amber-500/30 space-y-1.5">
                  <div class="flex items-center gap-1.5">
                    <ShieldAlert class="w-3.5 h-3.5 text-amber-400 shrink-0" />
                    <span class="text-[11px] font-semibold text-amber-300">系统钥匙串不可用</span>
                  </div>
                  <p class="text-[10px] text-amber-200/80 leading-relaxed">
                    凭证将以明文保存在 <span class="font-mono">~/.snail-ssh/hosts.json</span> 中，任何能读取该文件的进程都能拿到密码与私钥口令。
                  </p>
                  <p v-if="storageHealth.keyringError" class="text-[10px] text-amber-200/70 leading-relaxed font-mono break-all">
                    {{ storageHealth.keyringError }}
                  </p>
                  <p class="text-[10px] text-slate-400 leading-relaxed">
                    修复：Windows 在「服务」里重启 <span class="font-mono">Credential Manager</span>（凭据管理器）服务；
                    Linux 需要可用的 Secret Service 实现（如 <span class="font-mono">gnome-keyring</span>），并保证应用运行在桌面会话内。
                    修复后点「重新检测」。
                  </p>
                </div>

                <!-- hosts.json 损坏并已回退到备份 -->
                <div v-if="storageHealth.restoredFromBackup" class="p-2.5 rounded-lg bg-amber-500/10 border border-amber-500/30 space-y-1.5">
                  <div class="flex items-center gap-1.5">
                    <DatabaseBackup class="w-3.5 h-3.5 text-amber-400 shrink-0" />
                    <span class="text-[11px] font-semibold text-amber-300">已从备份恢复，请检查主机列表是否完整</span>
                  </div>
                  <p class="text-[10px] text-amber-200/80 leading-relaxed">
                    hosts.json 读取失败后改用了自动备份，主机数量、分组与跳板关系以备份为准，缺失条目需要重新添加。
                  </p>
                  <p class="text-[10px] text-slate-400 leading-relaxed font-mono break-all">
                    {{ storageHealth.restoredFromBackup }}
                  </p>
                </div>

                <!-- 备份也没用上，只能回退空列表 -->
                <div v-else-if="!storageHealth.hostsFileOk" class="p-2.5 rounded-lg bg-rose-500/10 border border-rose-500/30 space-y-1.5">
                  <div class="flex items-center gap-1.5">
                    <ShieldAlert class="w-3.5 h-3.5 text-rose-400 shrink-0" />
                    <span class="text-[11px] font-semibold text-rose-300">hosts.json 不可读</span>
                  </div>
                  <p class="text-[10px] text-rose-200/80 leading-relaxed">
                    本次启动没有可用的备份，主机列表可能为空；原始文件会留在原处，可手工修复后再重启应用。
                  </p>
                  <p v-if="storageHealth.hostsFileError" class="text-[10px] text-rose-200/70 leading-relaxed font-mono break-all">
                    {{ storageHealth.hostsFileError }}
                  </p>
                </div>

                <div class="flex items-center justify-between px-2.5 py-2 rounded-lg bg-surface-card/60 border border-surface-border text-[11px]">
                  <span class="text-slate-300">已保留 {{ storageHealth.backupCount }} 份自动备份</span>
                  <span class="text-[10px] text-slate-500 font-mono">~/.snail-ssh/hosts.json</span>
                </div>
              </template>
            </section>
          </template>

          <!-- ============ 右键菜单 ============ -->
          <template v-else-if="activeTab === 'shell'">
            <section class="space-y-3">
              <div>
                <h3 class="text-xs font-semibold text-slate-200">鼠标右键菜单</h3>
                <p class="text-[10px] text-slate-500 leading-relaxed mt-1">
                  启用后，资源管理器里右键文件夹，或在文件夹空白处右键，会出现「在 SnailSSH 中打开」。
                  点击后用本地终端进入该目录；同一个目录已经打开就只聚焦，不会写入左侧目录列表，也不进 settings.json。
                </p>
              </div>

              <div v-if="!shellMenu" class="text-[11px] text-slate-500 py-6 text-center border border-dashed border-surface-border rounded-lg">
                正在读取右键菜单…
              </div>

              <template v-else>
                <div class="flex items-start gap-2.5 p-2.5 rounded-lg bg-surface-card/60 border border-surface-border">
                  <span
                    class="mt-1 w-2 h-2 rounded-full shrink-0"
                    :class="shellMenu.enabled ? 'bg-emerald-500' : shellMenu.installed ? 'bg-amber-400' : 'bg-slate-500'"
                  ></span>
                  <div class="space-y-1">
                    <p class="text-[11px] text-slate-200">
                      {{ shellMenu.enabled ? '已启用' : shellMenu.installed ? '未指向当前程序' : '未启用' }}
                    </p>
                    <p v-if="shellMenu.note" class="text-[10px] text-slate-400 leading-relaxed">{{ shellMenu.note }}</p>
                    <p v-if="shellMenu.supported" class="text-[10px] text-slate-500 leading-relaxed">
                      写在当前用户注册表，不需要管理员。Windows 11 的新式菜单默认不显示这项，要点「显示更多选项」，或按住 Shift 再右键。
                      关闭后再启用，会把菜单改到当前正在运行的这个程序。
                    </p>
                  </div>
                </div>

                <div v-if="shellMenu.supported" class="flex items-center gap-2">
                  <button
                    v-if="!shellMenu.enabled"
                    @click="setShellMenu(true)"
                    :disabled="shellMenuLoading"
                    class="px-3 py-1.5 rounded-lg bg-brand-500 hover:bg-brand-600 text-slate-950 font-semibold text-[11px] transition-all disabled:opacity-50 disabled:cursor-not-allowed"
                  >
                    启用
                  </button>
                  <button
                    v-if="shellMenu.enabled || shellMenu.installed"
                    @click="setShellMenu(false)"
                    :disabled="shellMenuLoading"
                    class="px-3 py-1.5 rounded-lg bg-surface-card hover:bg-surface-elevated border border-surface-border text-[11px] text-slate-300 hover:text-white transition-colors disabled:opacity-50 disabled:cursor-not-allowed"
                  >
                    关闭
                  </button>
                </div>
              </template>
            </section>
          </template>

          <!-- ============ 快捷键 ============ -->
          <template v-else>
            <section class="space-y-2.5">
              <div class="flex items-center justify-between">
                <div>
                  <h3 class="text-xs font-semibold text-slate-200">快捷键自定义</h3>
                  <p class="text-[10px] text-slate-500">
                    点击右侧键帽录制新组合键，按 <span class="font-mono">Esc</span> 取消；保留键（如 <span class="font-mono">Ctrl+C/D/Z</span>）与无修饰单键不允许绑定。
                  </p>
                </div>
                <button
                  @click="resetAllShortcuts"
                  class="flex items-center gap-1 px-2.5 py-1 rounded-lg bg-surface-card hover:bg-surface-elevated border border-surface-border text-[11px] text-slate-300 hover:text-white transition-colors shrink-0"
                >
                  <RotateCcw class="w-3 h-3" />
                  <span>恢复全部默认</span>
                </button>
              </div>

              <!-- 冲突确认条 -->
              <div
                v-if="pendingConflict"
                class="p-2.5 rounded-lg bg-rose-500/10 border border-rose-500/35 flex items-center justify-between gap-3 text-[11px]"
              >
                <div class="text-rose-200 leading-relaxed">
                  组合键 <kbd class="font-mono px-1 py-0.5 rounded bg-rose-500/20 text-rose-100">{{ formatShortcutDisplay(pendingConflict.combo) }}</kbd>
                  已被「<span class="font-semibold">{{ shortcutLabelOf(pendingConflict.conflictAction) }}</span>」占用。
                </div>
                <div class="flex items-center gap-1.5 shrink-0">
                  <button
                    @click="confirmOverrideShortcut"
                    class="px-2.5 py-1 rounded bg-rose-500 hover:bg-rose-600 text-white text-[11px] font-medium transition-colors"
                  >
                    覆盖
                  </button>
                  <button
                    @click="pendingConflict = null"
                    class="px-2.5 py-1 rounded bg-surface-card hover:bg-surface-elevated border border-surface-border text-slate-300 text-[11px] transition-colors"
                  >
                    取消
                  </button>
                </div>
              </div>

              <div class="rounded-lg border border-surface-border overflow-hidden">
                <div
                  v-for="(item, i) in SHORTCUT_META_LIST"
                  :key="item.id"
                  class="flex items-center justify-between px-3 py-2 text-[11px] gap-2"
                  :class="i % 2 === 0 ? 'bg-surface-card/40' : ''"
                >
                  <div class="min-w-0">
                    <span class="text-slate-200">{{ item.label }}</span>
                    <span v-if="item.extraHint" class="ml-2 text-[10px] text-slate-500">({{ item.extraHint }})</span>
                  </div>
                  <div class="flex items-center gap-1.5 shrink-0">
                    <button
                      type="button"
                      @click="startRecordingShortcut(item.id)"
                      class="font-mono text-[10px] px-2 py-0.5 rounded border transition-colors min-w-[96px] text-center"
                      :class="recordingAction === item.id
                        ? 'bg-brand-500/20 text-brand-300 border-brand-500 animate-pulse'
                        : isCustomShortcut(item.id)
                          ? 'bg-emerald-500/15 text-emerald-300 border-emerald-500/40 hover:border-emerald-400'
                          : 'bg-surface-highlight text-slate-300 border-surface-border hover:border-slate-500'"
                      :title="recordingAction === item.id ? '请按下新的组合键，Esc 取消' : '点击修改快捷键'"
                    >
                      {{ recordingAction === item.id ? '请按下组合键…' : formatShortcutDisplay(getShortcutCombo(item.id, settings.shortcuts)) }}
                    </button>
                    <button
                      v-if="isCustomShortcut(item.id)"
                      type="button"
                      @click="resetSingleShortcut(item.id)"
                      class="p-1 rounded hover:bg-surface-elevated text-slate-400 hover:text-white transition-colors"
                      title="恢复默认"
                    >
                      <RotateCcw class="w-3 h-3" />
                    </button>
                  </div>
                </div>
              </div>

              <div class="pt-1 space-y-1.5">
                <h4 class="text-[11px] font-medium text-slate-400">固定导航快捷键（不可修改）</h4>
                <div class="rounded-lg border border-surface-border/70 overflow-hidden">
                  <div
                    v-for="(item, i) in fixedShortcutList"
                    :key="item.keys"
                    class="flex items-center justify-between px-3 py-1.5 text-[11px]"
                    :class="i % 2 === 0 ? 'bg-surface-card/25' : ''"
                  >
                    <span class="text-slate-400">{{ item.label }}</span>
                    <kbd class="font-mono text-[10px] px-1.5 py-0.5 rounded bg-surface-highlight/70 text-slate-400 border border-surface-border/70">
                      {{ item.keys }}
                    </kbd>
                  </div>
                </div>
              </div>

              <p class="text-[10px] text-slate-500 leading-relaxed">
                终端聚焦时，全局快捷键（如 <span class="font-mono">Ctrl+K</span>）仍会优先透传给远端 Shell，避免打断 <span class="font-mono">readline</span> 操作。
              </p>
            </section>

            <section class="space-y-2 pt-3 border-t border-surface-border/60">
              <h3 class="text-xs font-semibold text-slate-200">配置存储位置</h3>
              <ul class="text-[11px] text-slate-400 space-y-1 font-mono leading-relaxed">
                <li>~/.snail-ssh/settings.json <span class="text-slate-600 font-sans">— 本页所有设置</span></li>
                <li>~/.snail-ssh/hosts.json <span class="text-slate-600 font-sans">— 主机资产（凭证在系统钥匙串）</span></li>
                <li>~/.snail-ssh/history.json <span class="text-slate-600 font-sans">— 命令历史</span></li>
                <li>~/.snail-ssh/logs/ <span class="text-slate-600 font-sans">— 会话日志</span></li>
                <li>HKCU\…\Directory\shell\SnailSSH <span class="text-slate-600 font-sans">— 资源管理器右键，不在 settings.json</span></li>
              </ul>
            </section>
          </template>
        </div>
      </div>

      <!-- 底栏 -->
      <div class="px-5 py-3 border-t border-surface-border flex items-center justify-between bg-surface-card/20 shrink-0">
        <button
          @click="handleReset"
          class="flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-surface-card hover:bg-surface-elevated border border-surface-border text-[11px] text-slate-300 hover:text-white transition-colors"
        >
          <RotateCcw class="w-3.5 h-3.5" />
          <span>恢复默认设置</span>
        </button>
        <button
          @click="$emit('close')"
          class="px-4 py-1.5 rounded-lg bg-brand-500 hover:bg-brand-600 text-slate-950 font-semibold text-[11px] transition-all"
        >
          完成
        </button>
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
import { ref, computed, watch, onMounted, onBeforeUnmount } from 'vue'
import { Settings, X, Plus, Trash2, ChevronUp, ChevronDown, RotateCcw, TerminalSquare, Zap, Bookmark, Layers, Keyboard, ShieldAlert, DatabaseBackup, RefreshCw, MousePointerClick } from 'lucide-vue-next'
import {
  settings,
  TERMINAL_THEMES,
  GROUP_COLORS,
  groupColorOf,
  resetSettings,
  flushSettings
} from '@/composables/useAppSettings'
import { confirmDialog, dialogState } from '@/composables/useDialog'
import { getStorageHealthApi, getShellMenuStatusApi, setShellMenuEnabledApi } from '@/api/tauri'
import type { ShellMenuStatus, ShortcutActionId, SnippetItem, StorageHealth } from '@/types'
import { snippetCategoryOf } from '@/utils/snippetTemplate'
import { BASH_OSC133_SNIPPET, ZSH_OSC133_SNIPPET } from '@/composables/useCommandBlocks'
import {
  DEFAULT_SHORTCUTS,
  SHORTCUT_META_LIST,
  detectShortcutConflict,
  formatShortcutDisplay,
  getShortcutCombo,
  normalizeKeyEvent,
  shortcutLabelOf,
  validateShortcutCombo
} from '@/utils/shortcuts'

const props = defineProps<{ open: boolean; initialTab?: string }>()
const emit = defineEmits<{
  (e: 'close'): void
  (e: 'toast', msg: string, type: 'info' | 'success' | 'warning' | 'error'): void
}>()

const tabs = [
  { key: 'terminal', label: '终端外观', icon: TerminalSquare },
  { key: 'snippets', label: '命令片段', icon: Zap },
  { key: 'bookmarks', label: '目录书签', icon: Bookmark },
  { key: 'groups', label: '主机分组', icon: Layers },
  { key: 'security', label: '存储与安全', icon: ShieldAlert },
  { key: 'shell', label: '右键菜单', icon: MousePointerClick },
  { key: 'shortcuts', label: '快捷键', icon: Keyboard }
] as const

type TabKey = typeof tabs[number]['key']
const activeTab = ref<TabKey>('terminal')

const copyOsc133 = async (shell: 'bash' | 'zsh') => {
  const script = shell === 'bash' ? BASH_OSC133_SNIPPET : ZSH_OSC133_SNIPPET
  try {
    await navigator.clipboard.writeText(script)
    emit('toast', `已复制 ${shell === 'bash' ? 'Bash' : 'Zsh'} OSC 133 集成脚本`, 'success')
  } catch {
    emit('toast', '复制失败，请检查剪贴板权限', 'warning')
  }
}

const fixedShortcutList = [
  { label: '切换到第 1~9 个终端标签', keys: 'Ctrl + 1 … 9' },
  { label: '退出弹窗 / 关闭搜索条', keys: 'ESC' },
  { label: '历史补全：选中后写入命令行', keys: '↑↓ 选中，Enter 补全' }
]

const recordingAction = ref<ShortcutActionId | null>(null)
const pendingConflict = ref<{ action: ShortcutActionId; combo: string; conflictAction: ShortcutActionId } | null>(null)

const isCustomShortcut = (action: ShortcutActionId): boolean => {
  const custom = settings.shortcuts?.[action]
  return !!custom && custom !== DEFAULT_SHORTCUTS[action]
}

const applyShortcut = (action: ShortcutActionId, combo: string) => {
  const next = { ...(settings.shortcuts || {}) }
  if (combo === DEFAULT_SHORTCUTS[action]) {
    delete next[action]
  } else {
    next[action] = combo
  }
  settings.shortcuts = next
}

const startRecordingShortcut = (action: ShortcutActionId) => {
  pendingConflict.value = null
  recordingAction.value = recordingAction.value === action ? null : action
}

const resetSingleShortcut = (action: ShortcutActionId) => {
  const next = { ...(settings.shortcuts || {}) }
  delete next[action]
  settings.shortcuts = next
  if (pendingConflict.value?.action === action) pendingConflict.value = null
  emit('toast', `已恢复「${shortcutLabelOf(action)}」为默认快捷键`, 'info')
}

const resetAllShortcuts = () => {
  settings.shortcuts = {}
  recordingAction.value = null
  pendingConflict.value = null
  emit('toast', '已恢复全部默认快捷键', 'success')
}

const confirmOverrideShortcut = () => {
  if (!pendingConflict.value) return
  const { action, combo, conflictAction } = pendingConflict.value
  const oldCombo = getShortcutCombo(action, settings.shortcuts)
  const next = { ...(settings.shortcuts || {}) }
  // 互换或回退原动作，避免被覆盖的动作同时撞键
  if (oldCombo && oldCombo !== combo) {
    if (oldCombo === DEFAULT_SHORTCUTS[conflictAction]) delete next[conflictAction]
    else next[conflictAction] = oldCombo
  } else {
    delete next[conflictAction]
  }
  if (combo === DEFAULT_SHORTCUTS[action]) delete next[action]
  else next[action] = combo
  settings.shortcuts = next
  pendingConflict.value = null
  emit('toast', `已更新「${shortcutLabelOf(action)}」快捷键`, 'success')
}

const uid = (prefix: string) => `${prefix}-${Date.now()}-${Math.floor(Math.random() * 1000)}`

/**
 * 字体族输入框的双向代理。
 * 存储层是 CSS 字体栈（`"JetBrainsMono NFM", "Fira Code", Consolas, monospace`），
 * 直接把栈原文摆给用户看是开发者视角；这里展示成「JetBrainsMono NFM, Fira Code, Consolas, monospace」，
 * 用户按名字写、名字里有空格时自动补引号，落盘格式不变。
 */
const fontFamilyInput = computed({
  get: () => settings.terminal.fontFamily
    .split(',')
    .map(part => part.trim().replace(/^["']|["']$/g, ''))
    .filter(Boolean)
    .join(', '),
  set: (value: string) => {
    settings.terminal.fontFamily = value
      .split(',')
      .map(part => part.trim())
      .filter(Boolean)
      .map(part => (/[\s]/.test(part) && !/^["'].*["']$/.test(part) ? `"${part}"` : part))
      .join(', ')
  }
})

// 存储健康状态：null 同时代表「浏览器预览 / 后端未注册命令 / 尚未拉取」，一律按未知展示
const storageHealth = ref<StorageHealth | null>(null)
const healthLoading = ref(false)
const shellMenu = ref<ShellMenuStatus | null>(null)
const shellMenuLoading = ref(false)

const refreshStorageHealth = async () => {
  if (healthLoading.value) return
  healthLoading.value = true
  try {
    storageHealth.value = await getStorageHealthApi()
  } finally {
    healthLoading.value = false
  }
}

const snippetCategoryFilter = ref<string>('__all__')
const snippetSearchQuery = ref('')

const snippetCategories = computed<string[]>(() => {
  const cats = new Set<string>()
  for (const s of settings.snippets) cats.add(snippetCategoryOf(s))
  return ['__all__', ...Array.from(cats)]
})

const filteredSnippets = computed(() => {
  const q = snippetSearchQuery.value.trim().toLowerCase()
  return settings.snippets
    .map((item, index) => ({ item, index }))
    .filter(({ item }) => {
      if (snippetCategoryFilter.value !== '__all__' && snippetCategoryOf(item) !== snippetCategoryFilter.value) {
        return false
      }
      if (!q) return true
      return (
        item.label.toLowerCase().includes(q) ||
        item.cmd.toLowerCase().includes(q) ||
        (item.category || '').toLowerCase().includes(q) ||
        (item.description || '').toLowerCase().includes(q)
      )
    })
})

const toggleSnippetGroup = (item: SnippetItem, groupId: string) => {
  const list = [...(item.groupIds || [])]
  const idx = list.indexOf(groupId)
  if (idx >= 0) list.splice(idx, 1)
  else list.push(groupId)
  item.groupIds = list.length > 0 ? list : undefined
}

const addSnippet = () => {
  settings.snippets.push({
    id: uid('snip'),
    label: '',
    cmd: '',
    category: snippetCategoryFilter.value !== '__all__' ? snippetCategoryFilter.value : undefined,
    pinned: true
  })
}

const moveSnippet = (index: number, delta: number) => {
  const target = index + delta
  if (target < 0 || target >= settings.snippets.length) return
  const list = settings.snippets
  const [item] = list.splice(index, 1)
  list.splice(target, 0, item)
}

const addBookmark = () => {
  settings.bookmarks.push({ id: uid('bm'), label: '', path: '' })
}

const addGroup = () => {
  // id 参与 hosts.json 的 group 字段匹配，必须唯一且尽量语义化
  let index = settings.groups.length + 1
  let id = `group-${index}`
  while (settings.groups.some(g => g.id === id)) {
    index++
    id = `group-${index}`
  }
  settings.groups.push({ id, label: `新分组 ${index}`, color: 'slate', danger: false })
}

const removeGroup = async (id: string) => {
  if (settings.groups.length <= 1) return
  const group = settings.groups.find(g => g.id === id)
  const ok = await confirmDialog({
    title: '删除分组',
    variant: 'warning',
    message: `确定删除分组「${group?.label || id}」吗？`,
    detail: '该分组下的主机不会被删除，但会失去分组归属显示，需要重新编辑主机选择其它分组。',
    confirmText: '删除',
    cancelText: '取消'
  })
  if (!ok) return
  settings.groups = settings.groups.filter(g => g.id !== id)
}

const handleReset = async () => {
  const ok = await confirmDialog({
    title: '恢复默认设置',
    variant: 'danger',
    message: '确定把终端外观、片段、书签、分组全部恢复为默认值吗？',
    detail: '该操作会覆盖 ~/.snail-ssh/settings.json，不会影响主机资产与命令历史。',
    confirmText: '恢复默认',
    cancelText: '取消'
  })
  if (!ok) return
  resetSettings()
  emit('toast', '已恢复默认设置', 'success')
}

const onKeydown = (e: KeyboardEvent) => {
  if (!props.open || dialogState.open) return
  if (recordingAction.value) {
    e.preventDefault()
    e.stopPropagation()
    if (e.key === 'Escape') {
      recordingAction.value = null
      return
    }
    const combo = normalizeKeyEvent(e)
    if (!combo) return
    const err = validateShortcutCombo(combo)
    if (err) {
      emit('toast', err, 'warning')
      return
    }
    const targetAction = recordingAction.value
    recordingAction.value = null
    const conflict = detectShortcutConflict(targetAction, combo, settings.shortcuts)
    if (conflict) {
      pendingConflict.value = { action: targetAction, combo, conflictAction: conflict }
      return
    }
    applyShortcut(targetAction, combo)
    emit('toast', `已设置「${shortcutLabelOf(targetAction)}」为 ${formatShortcutDisplay(combo)}`, 'success')
    return
  }
  if (e.key === 'Escape') {
    e.preventDefault()
    void flushSettings()
    emit('close')
  }
}

watch(() => props.open, (val) => {
  if (val) {
    // 侧边栏与标题栏入口可指定要打开的分区（'security' 即标题栏钥匙串徽标）
    const target = tabs.find(t => t.key === props.initialTab)
    activeTab.value = (target?.key as TabKey) || activeTab.value
  } else {
    recordingAction.value = null
    pendingConflict.value = null
    void flushSettings()
  }
})

const refreshShellMenu = async () => {
  try {
    shellMenu.value = await getShellMenuStatusApi()
  } catch (e: any) {
    emit('toast', `读取右键菜单失败: ${e?.message || e}`, 'error')
  }
}

const setShellMenu = async (enabled: boolean) => {
  if (shellMenuLoading.value) return
  shellMenuLoading.value = true
  try {
    shellMenu.value = await setShellMenuEnabledApi(enabled)
    emit('toast', enabled ? '已添加「在 SnailSSH 中打开」' : '已移除鼠标右键菜单', 'success')
  } catch (e: any) {
    emit('toast', `${enabled ? '启用' : '关闭'}失败: ${e?.message || e}`, 'error')
    await refreshShellMenu()
  } finally {
    shellMenuLoading.value = false
  }
}

// 存储状态只在第一次看到该分区时拉。右键菜单每次进入都读注册表，避免和系统里的键不一致。
watch([() => props.open, activeTab], ([open, tab]) => {
  if (open && tab === 'security' && !storageHealth.value) void refreshStorageHealth()
  if (open && tab === 'shell') void refreshShellMenu()
})

onMounted(() => window.addEventListener('keydown', onKeydown))
onBeforeUnmount(() => {
  window.removeEventListener('keydown', onKeydown)
  void flushSettings()
})
</script>
