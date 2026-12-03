import type { SchemaValidationIssue } from "@hub/ui";

export type Language = "zh" | "en";
export type CopyKey = keyof typeof zh;

const zh = {
  library: "工具库",
  detail: "工具详情",
  add: "添加工具",
  monitor: "运行监控",
  plugins: "插件",
  settings: "设置",
  navGroup: "工作区",
  localMode: "独立模式",
  user: "个人工作区",
  titleLibrary: "工具库",
  subtitleLibrary: "查找已安装和可用工具，查看版本与能力。",
  titleDetail: "工具详情",
  subtitleDetail: "查看能力、依赖与版本信息。",
  titleAdd: "添加工具",
  subtitleAdd: "从本地目录或 GitHub 仓库准备工具来源。",
  titleMonitor: "运行监控",
  subtitleMonitor: "了解当前连接、调用状态和最近活动。",
  titlePlugins: "插件",
  subtitlePlugins: "查看为 HUB 提供扩展能力的插件。",
  titleSettings: "设置",
  subtitleSettings: "管理此设备上的 HUB 显示偏好。",
  search: "搜索工具名称、ID 或能力…",
  searchLabel: "搜索工具",
  category: "分类",
  catalogView: "目录视图",
  catalogAll: "全部显示",
  catalogPinned: "置顶工具",
  catalogHidden: "已隐藏工具",
  catalogSources: "可安装目录",
  catalogExplicitNetwork:
    "读取与本地添加不访问网络；只有点击“检查来源”才会查询外部来源。",
  catalogReading: "正在读取目录…",
  catalogReload: "重新读取",
  catalogReadFailed: "无法读取可安装目录",
  catalogReadUnavailable: "当前桌面服务没有目录读取实现。",
  catalogDemoUnavailable:
    "浏览器示例模式不连接桌面目录；下方手动表单仅按示例流程运行。",
  catalogQueryBeforeRetry:
    "上次目录操作结果未确认。请先重新读取目录，核对持久状态后再操作。",
  catalogNotLoaded: "目录尚未读取",
  catalogReloadHelp: "使用上方按钮显式读取已保存的来源和最近观察。",
  catalogNoSources: "还没有目录来源",
  catalogAddSource: "添加来源",
  catalogAddSourceHelp: "添加来源只保存配置，不会访问网络；之后可单独检查。",
  catalogLocalSourceHint: "输入本机或网络共享上的绝对目录路径。",
  catalogCapabilityUnavailable: "当前桌面服务未提供此目录操作。",
  catalogSourceReady: "来源已检查",
  catalogSourceStale: "观察已过期",
  catalogSourceError: "最近一次来源检查失败",
  catalogSourceNotChecked: "尚未检查",
  catalogRefreshSource: "检查来源",
  catalogRemoveSource: "移除来源",
  catalogRemoveSourceHelp: "移除仅删除目录来源，不会卸载由它安装的工具。",
  catalogNotChecked: "尚无来源观察",
  catalogRefreshHelp: "显式检查此来源后，目录才会列出候选工具。",
  catalogOldItemsRetained: "上次成功观察仍保留并标为过期。",
  catalogOldEmptyRetained:
    "上次成功观察没有候选；本次检查失败，状态不是空目录成功。",
  catalogCandidates: "来源候选工具",
  catalogSourceEmpty: "最近观察没有候选工具",
  catalogSourceEmptyHelp: "这是一次成功的空观察，不代表来源尚未检查。",
  catalogCurrentVersion: "当前版本",
  catalogInstalled: "已安装此版本",
  catalogUnsupported: "此平台不支持",
  catalogInstallExact: "安装此版本",
  pinTool: "置顶",
  unpinTool: "取消置顶",
  hideTool: "隐藏",
  showTool: "显示",
  moveToolUp: "上移",
  moveToolDown: "下移",
  personalCatalog: "仅此设备的目录显示偏好，不会更改 HUB 权限或安装状态。",
  catalogPreferenceSaveFailed:
    "无法保存目录显示偏好。当前目录数据未更改，请检查此 WebView 的存储权限。",
  personalCatalogNative:
    "这些偏好由当前 HUB 目录保存，不会更改工具权限或安装状态。",
  personalCatalogFallback:
    "当前桌面服务未提供持久目录偏好；这些显示设置仅保存在此 WebView。",
  directoryPreferenceSaveFailed:
    "目录偏好保存未确认。界面已尝试重新读取当前目录；请核对状态后再明确重试。",
  directoryMovePartial:
    "顺序移动未完成，前序更改可能已保存且不会自动回滚。界面已尝试重新读取目录；请核对当前顺序后再明确重试。",
  directoryMigrationTitle: "迁移此设备上的旧目录偏好？",
  directoryMigrationHelp:
    "先核对将迁移到当前 HUB 目录的工具偏好。此操作逐项保存，不会自动重放失败项。",
  directoryMigrationPreview: "预览 {count} 个工具",
  directoryMigrationConfirm: "确认迁移未匹配的偏好",
  directoryMigrationBusy: "正在逐项保存…",
  directoryMigrationSaved: "已保存 {count} 项偏好。",
  directoryMigrationCurrent: "目录中的偏好已与所选项目一致。",
  directoryMigrationPartial:
    "部分保存未确认。目录已重新查询；请核对预览后再明确继续。",
  directoryStatePinned: "置顶",
  directoryStateUnpinned: "未置顶",
  directoryStateVisible: "显示",
  directoryStateHidden: "隐藏",
  customUiPanels: "自定义界面",
  customUiMainMenu: "扩展菜单",
  customUiToolActions: "工具操作",
  customUiEligibleTool: "适用工具：{toolId} · {version}",
  customUiDisabled: "尚未启用",
  customUiIsolationPending: "桌面隔离验证尚未完成，此入口暂不可打开。",
  customUiUnavailable: "此桌面服务当前无法挂载自定义界面。",
  customUiOpen: "打开面板",
  customUiOpenMenu: "打开菜单项",
  customUiOpenAction: "打开工具操作",
  customUiReadUnavailable: "无法读取此工具或插件的自定义界面清单。",
  customUiOlderServiceUnknown:
    "此桌面服务未报告自定义界面清单，不能据此判断没有面板。",
  switchLanguageToEnglish: "切换到英文",
  switchLanguageToChinese: "切换到简体中文",
  toolCount: "{count} 个工具",
  pluginCount: "{count} 个插件",
  tryCapability: "试调能力",
  runtimeDependencies: "运行依赖",
  sampleDependenciesNote: "以上是示例清单信息，当前未检查本机依赖。",
  manifestDependenciesNote:
    "依赖信息来自已安装清单；此界面尚未检查本机依赖状态。",
  sourceLabel: "来源",
  sourceTypeLabel: "来源类型",
  currentVersionLabel: "（当前）",
  sampleReleaseNote: "版本记录来自示例目录，未连接更新服务。",
  releaseNotesUnavailable: "桌面服务尚未提供版本说明。",
  logsTruncatedMessage: "日志已截断；省略 {count} 条或更多。",
  logsTruncatedWithoutCount: "日志已截断；部分较早内容不可用。",
  noOperationLogs: "没有可显示的操作日志。",
  cancelRequestOnly: "仅提交取消请求",
  configuredLogLevel: "已配置日志级别",
  runningLogLevel: "当前运行日志级别",
  idleTimeout: "空闲回收时间（毫秒）",
  settingsUpdateUnavailable: "此桌面服务未声明设置保存能力。修改尚未提交。",
  saveSystemSettings: "保存后台设置",
  invalidIdleTimeout: "空闲时间必须是 1 到 86400000 之间的整数毫秒。",
  settingsSaved: "后台设置已保存",
  settingsSavedRestartRequired:
    "后台设置已保存；需正常重启对应 HUB 后台服务后生效。若复用了其他 daemon，请由其所有者按正常流程重启；界面不会擅自停止它。",
  settingsSavedRefreshFailed:
    "native 已确认设置已保存，但无法刷新显示状态。当前配置值来自保存回执；请稍后重试刷新。",
  settingsNoChanges: "没有可保存的设置更改。",
  settingsInvalidLogLevel: "请选择支持的日志级别。",
  runningLogLevelUnknown: "当前后台运行日志级别未知。",
  settingsReadError: "后台配置读取失败",
  allCategories: "全部分类",
  installed: "已安装",
  updateAvailable: "有可用更新",
  available: "可添加",
  refresh: "刷新状态",
  refreshSample: "刷新示例",
  statsInstalled: "已安装工具",
  statsCalls: "当前调用",
  statsPlugins: "已启用插件",
  addTool: "添加工具",
  viewDetails: "查看详情",
  openDetails: "查看工具详情",
  libraryEmptyTitle: "没有匹配的工具",
  libraryEmptyBody: "试试其他关键词，或调整分类筛选。",
  noTools: "没有可显示的工具",
  noToolsBody: "工具目录为空，或当前数据提供者尚未返回目录。",
  noCalls: "暂无调用记录",
  noCallsBody: "连接本地 HUB 并运行工具后，调用历史会显示在这里。",
  clearFilters: "清除筛选",
  detailOverview: "概览",
  capabilities: "能力",
  inputSchemaLabel: "输入结构",
  outputSchemaLabel: "输出结构",
  dependencies: "依赖",
  versionHistory: "版本信息",
  currentVersion: "当前版本",
  installedVersion: "已安装版本",
  runningVersion: "运行版本",
  runtimeStatus: "运行状态",
  runtimeCatalogMissing:
    "运行目录未返回此工具能力，表单结构取自已安装清单；此状态不能说明运行版本是否与已安装版本一致。",
  runtimeCatalogAvailable:
    "运行目录已返回此工具能力，但这不能证明运行代码与已安装版本一致；运行版本未上报。",
  runtimeStatusUnknown: "运行目录与当前运行版本状态均未提供。",
  restartRequired: "需重启 HUB 后台服务",
  toolCatalogFallback:
    "运行目录未返回此能力，表单结构取自已安装清单；运行版本状态仍未知。",
  transactionRestartRequired:
    "版本已安装；该 HUB_HOME 对应的 hubd 未成功重新装配。需正常停止并重启对应 HUB 后台服务后生效。若复用了其他 daemon，请由其所有者按正常流程操作；界面不会擅自停止它。",
  transactionRestartNotRequired:
    "native 报告本次已重启并连上本壳启动的 hubd；这不保证工具持续在线，后续状态以真实刷新或调用结果为准。",
  runtimeRefreshed:
    "native 报告本次已重启并连上本壳启动的 hubd；这不证明工具持续在线或运行版本与安装版本一致。",
  latestVersion: "最新版本",
  sourceCandidateVersion: "来源候选版本",
  updateCheckAction: "检查更新",
  updateCheckStatusLabel: "更新检查状态",
  updateCheckPending: "正在检查来源…",
  updateCheckUnavailable: "此桌面服务未提供更新检查能力；更新状态未知。",
  updateCheckNotReported: "桌面服务尚未报告检查状态；更新情况未知。",
  updateCheckNotChecked: "尚未检查此工具的安装来源。",
  updateCheckAvailable: "当前来源发现候选更新。",
  updateCheckCurrent:
    "当前来源未发现高于已安装版本的候选；这不代表其他分支或仓库没有更新。",
  updateCheckUnknown:
    "当前来源没有可确认的候选版本；不能据此判断工具已是最新。",
  updateCheckError: "检查失败",
  updateCheckStale: "检查结果已过期；请点击检查更新以显式重新查询。",
  updateCheckScopeNote: "仅查询当前保存的来源和ref，不自动扫描其他仓库或分支。",
  updateCheckCannotCancel: "检查开始后不可取消；检查不会安装或升级工具。",
  publisher: "发布者",
  updatedAt: "最近更新",
  packageSize: "安装包大小",
  requestPending: "连接待接入",
  requestPendingBody:
    "此预览尚未连接 hubd。操作没有发送，连接真实 HUB 服务后才能执行。",
  requestStatus: "操作未发送",
  localOnly: "仅在此页面预览，不会修改安装状态或工具数据。",
  installAction: "安装工具",
  startAction: "启动工具",
  openFolder: "打开目录",
  folderOpenRequested: "已请求打开工具目录",
  folderOpenRequestedBody: "桌面服务已接受打开此工具版本目录的请求：",
  toolStartUnavailable: "此桌面版本未广告启动工具能力；没有启动请求。",
  openFolderUnavailable:
    "此桌面版本未提供受控打开工具目录能力；没有访问本地路径。",
  autostart: "开机自启",
  autostartUnavailable: "此桌面服务未提供自启能力；没有读取或更改系统启动项。",
  autostartHelp: "仅在点击查询或切换时访问当前用户的系统启动项。",
  autostartEnabled: "已启用",
  autostartDisabled: "未启用",
  queryAutostart: "查询状态",
  enableAutostart: "启用自启",
  disableAutostart: "关闭自启",
  systemActionPending: "处理中…",
  systemOutcomeUnknown: "结果待确认",
  autostartQueryBeforeRetry: "先查询当前状态，再决定是否重试。",
  credentialQueryBeforeRetry: "先查询该仓库的凭据状态，再决定是否重试。",
  credentialPresent: "已保存凭据",
  credentialMissing: "未保存凭据",
  queryCredential: "查询凭据状态",
  removeCredential: "删除凭据",
  saveCredential: "安全保存凭据",
  credentialRepository: "GitHub 仓库",
  credentialRepositoryHelp: "仅支持 https://github.com/owner/repo。",
  credentialToken: "访问令牌",
  credentialTokenHelp:
    "请输入 1–16384 个可见 ASCII 字符；令牌仅在保存请求中短暂使用，不会回显或写入界面偏好。",
  credentialTokenInvalid: "令牌必须为 1–16384 个可见 ASCII 字符。",
  credentialDemoUnavailable:
    "浏览器示例不会访问系统凭据库；桌面能力未提供时操作保持禁用。",
  githubAuthMode: "GitHub 认证方式",
  githubAuthModeHelp:
    "匿名模式不会读取环境变量或系统凭据；自动模式沿用当前凭据优先级。",
  githubAuthAuto: "自动使用可用凭据",
  githubAuthAnonymous: "匿名访问（忽略凭据）",
  autostartStatusChecked: "已查询自启状态",
  autostartSaved: "已更新自启设置",
  autostartEnabledBody: "该应用将在当前用户下次登录时启动。",
  autostartDisabledBody: "已移除该应用的当前用户登录启动项。",
  credentialStatusChecked: "已查询凭据状态",
  credentialSaved: "凭据已安全保存",
  credentialRemoved: "凭据已删除",
  credentialPresentBody: "此仓库存在已保存凭据；不会显示令牌内容。",
  credentialMissingBody: "此仓库没有已保存凭据。",
  autostartActionFailed: "系统未确认自启更改。检查能力或状态后再操作。",
  credentialActionFailed: "系统未确认凭据更改。检查仓库和状态后再操作。",
  pluginSettingsUnavailable:
    "桌面快照未提供插件设置贡献或Schema保存能力；不会写入任意配置。",
  pluginSettingsTitle: "插件普通设置",
  pluginSettingsOrdinaryOnly:
    "这里只保存插件声明的普通配置。不要填写密码、令牌或其他凭据；这些值不会写入桌面操作记录。",
  pluginSettingsOpen: "配置",
  pluginSettingsClose: "收起",
  pluginSettingsDescriptorsUnknown: "此服务尚未报告插件设置贡献。",
  pluginSettingsNoContributions: "此插件未声明设置贡献。",
  pluginSettingsCapabilityMissing: "桌面服务未提供插件设置读取能力。",
  pluginSettingsWriteCapabilityMissing:
    "桌面服务未提供插件设置保存能力；当前仅可查看。",
  pluginSettingsWriteUnavailable:
    "当前连接或操作状态不允许保存；恢复桌面实时事件后再试。",
  pluginSettingsLoadPrompt: "打开配置后，显式读取当前Schema和已保存值。",
  pluginSettingsLoading: "正在读取…",
  pluginSettingsReload: "读取/刷新配置",
  pluginSettingsDiscardQuestion: "重新读取会丢弃尚未保存的编辑。",
  pluginSettingsKeepEditing: "保留编辑",
  pluginSettingsDiscardChanges: "丢弃更改",
  pluginSettingsDiscardReload: "丢弃并重新读取",
  pluginSettingsIdentityStale:
    "插件版本、连接或设置身份已变化。当前草稿已保留且不能保存；确认丢弃后重新读取。",
  schemaValueUnset: "未设置",
  schemaValueTrue: "是",
  schemaValueFalse: "否",
  pluginSettingsReadError: "插件设置读取失败",
  pluginSettingsUnknownQuery:
    "保存结果尚未确认。请显式重新读取设置核对；不要自动重复保存。",
  pluginSettingsConflictReload:
    "本次保存未应用。修订或Schema可能已变化；请先重新读取，确认后再编辑和提交。",
  pluginSettingsConfirmByReading: "重新读取以确认状态",
  pluginSettingsSave: "保存普通设置",
  pluginSettingsSaving: "正在保存…",
  pluginSettingsSaved: "设置已保存。",
  pluginSettingsSavedStopped: "插件已停止；下次启动时会读取新值。",
  pluginSettingsRestartRequired: "请正式停用后再启用插件以应用新设置。",
  pluginSettingsSaveFailed: "插件设置保存失败。",
  pluginSettingsSchemaMismatch:
    "已保存值或Schema与当前定义不一致。保留旧值；重新读取当前定义后再决定如何处理。",
  pluginSettingsRevision: "修订",
  pluginSettingsApplyState: "应用状态",
  pluginSettingsSavedVersion: "已保存版本",
  pluginSettingsApplyStopped: "已停止，将在下次启动时生效",
  pluginSettingsApplyCurrent: "运行值与保存值一致",
  pluginSettingsApplyRestart: "需要停用并重新启用",
  updateStatus: "HUB 更新",
  updateStatusUnavailable: "此桌面服务未提供更新状态；当前版本未知。",
  exitOptions: "退出与后台服务",
  exitOptionsUnavailable:
    "当前桌面服务未声明退出确认能力。关闭主窗口仍按实际托盘行为处理。",
  exitOptionsAvailable: "请求桌面服务确认退出界面或停止本实例后台服务。",
  exitDialogTitle: "退出 HUB？",
  exitInProgress: "正在等待退出",
  exitDrainBlocksWrites:
    "后台正在排空操作。此时不能启动新的写入；仍可查看状态、日志或取消运行中的调用。",
  exitOwnedDescription:
    "请选择仅退出界面，或停止本窗口获准停止的后台服务后退出。取消不会发送退出请求。",
  exitReusedDescription:
    "原生报告该服务并非本壳独占或当前离线；本窗口不会停止服务，服务由其所有者管理。",
  exitUnknownDescription:
    "桌面服务未确认此后台服务可由本窗口停止。你仍可仅退出界面，或取消。",
  exitUiOnly: "仅退出界面",
  exitStopOwned: "停止本实例服务并退出",
  cancel: "取消",
  exitPending: "正在等待后台服务…",
  exitStillWaiting: "仍在等待后台任务",
  exitStillWaitingBody:
    "退出请求尚未完成。你可以继续等待；界面不会把等待超时当作退出成功。",
  exitReady: "退出已就绪",
  exitReadyBody: "桌面服务已确认退出就绪，应用正在关闭。",
  updateAction: "更新工具",
  upgradeFromSourceAction: "从来源升级",
  upgradeUnavailable: "升级当前不可用：请检查来源路径和桌面服务能力。",
  rollbackAction: "回滚版本",
  uninstallAction: "卸载工具",
  invokeAction: "调用能力",
  confirmUninstall: "确认卸载这个工具吗？",
  enablePlugin: "启用插件",
  disablePlugin: "停用插件",
  sourceType: "来源类型",
  githubSource: "GitHub 仓库",
  localSource: "本地目录",
  repoLabel: "仓库地址",
  repoPlaceholder: "https://github.com/org/tool",
  branchLabel: "分支、标签或提交（可选）",
  localPathLabel: "本地工具目录",
  localPathPlaceholder: "输入工具包目录路径",
  sourceHelp: "预览只检查输入格式，不会下载、安装或读取本机目录。",
  sourceHelpDesktop:
    "仅当桌面服务声明来源能力时才可安装。输入本机绝对路径后由原生服务校验；此处没有文件选择器，也不会经浏览器连接或传递凭据。",
  localInstallUnavailable:
    "此桌面版本尚未声明本地目录安装能力。没有发送路径，也未执行安装。",
  sourceUnavailable: "尚未接入",
  invalidSource: "请填写有效的 GitHub 仓库地址。",
  invalidPath: "请填写本机绝对目录路径。",
  addSubmit: "开始安装",
  sourcePreviewTitle: "来源信息已填写",
  sourcePreviewBody: "尚未连接安装服务；本次没有创建安装任务或更改文件。",
  activeConnections: "活跃连接",
  currentInvocations: "当前调用",
  history: "最近调用",
  caller: "调用方",
  targetTool: "目标工具",
  capability: "能力",
  state: "状态",
  elapsed: "耗时",
  running: "运行中",
  succeeded: "已完成",
  failed: "失败",
  cancelled: "已取消",
  cancelCall: "取消调用",
  logs: "查看日志",
  connectedTools: "已连接工具",
  noConnections: "当前没有实时连接",
  noConnectionsBody: "接入本地 HUB 后，运行中的工具会显示在这里。",
  pluginState: "插件状态",
  enabled: "已启用",
  disabled: "已停用",
  extension: "扩展点",
  pluginAction: "管理插件",
  noPlugins: "没有可显示的插件",
  noPluginsBody: "本地插件连接后会显示在这里。",
  appearance: "外观",
  theme: "主题",
  themeHelp: "为 HUB 选择浅色或深色显示主题。",
  light: "浅色",
  dark: "深色",
  language: "界面语言",
  languageHelp: "界面文案支持简体中文与英文。",
  languageNativeHelp:
    "保存后写入当前 HUB_HOME 的专用语言设置；界面收到更新事件后切换。不会自动重启服务，也不能据此确认系统托盘已重绘。",
  languageLocalFallbackHelp:
    "当前桌面服务不支持持久语言设置；此选择仅保存在本窗口的 WebView 中。",
  languageLocalFallback: "使用本地语言偏好",
  languageLocalFallbackBody:
    "此服务版本未提供 settings.set-language，语言仅保存在当前 WebView，不会写入 HUB_HOME。",
  languageSaving: "正在保存语言…",
  languageSaved: "语言设置已保存。",
  languageSavedTrayNote: "界面已收到持久化回执；系统托盘是否已重绘尚未验证。",
  languageSaveFailed: "语言设置保存失败。",
  languageOutcomeUnknown: "语言保存结果尚未确定。",
  languageRefreshBeforeRetry:
    "请先显式刷新语言状态；确认实际值后再决定是否重试。",
  languageRefresh: "刷新语言状态",
  languageStorageError: "无法读取当前持久语言设置；显示语言为临时回退值。",
  languageFallbackDisplay: "尚无有效持久语言值，当前暂以简体中文显示。",
  chinese: "简体中文",
  english: "English",
  interfaceLabel: "界面",
  interfaceValue: "桌面界面",
  themeLabel: "主题",
  localeLabel: "语言",
  preferenceHelp: "主题与语言偏好保存在此浏览器中；这不会修改 HUB 配置。",
  preferenceHelpDesktop:
    "主题保存在此桌面窗口的 WebView 中；支持时，界面语言单独写入当前 HUB_HOME。",
  savePreference: "保存显示偏好",
  preferenceSaved: "此浏览器的显示偏好已保存。",
  preferenceSavedLocalDesktop: "主题与本地语言偏好已保存在此 WebView。",
  preferenceSavedDesktop:
    "主题保存在此 WebView；界面语言已写入当前 HUB_HOME 的专用设置。",
  connection: "连接状态",
  hubService: "HUB 本地服务",
  notConnected: "尚未连接",
  serviceConnected: "已连接",
  serviceConnectedBody: "桌面界面正在使用此设备上的 HUB 本地服务。",
  liveEventsUnavailable: "实时事件未连接",
  liveEventsUnavailableBody:
    "目录快照仍可读取，但进度、终态和目录变更可能无法实时更新。依赖实时事件的写入操作暂不可用；可手动重试连接。",
  retryLiveEvents: "重试实时连接",
  snapshotUpdatedEventsUnavailable:
    "目录快照已更新，但实时事件仍未连接；依赖事件的操作仍不可用。",
  serverConnection: "Server 团队连接",
  serverHelp: "Server 登录与同步将在后续 Server 集成阶段接入。",
  storage: "本地存储",
  storageGc: "清理未引用对象",
  storageClearCache: "一键清空缓存",
  storageHelp: "展示各受管目录的逻辑占用；统计由用户显式触发。",
  storageUsageTitle: "管理目录逻辑占用",
  storageUsageHelp:
    "只统计各受管目录中的逻辑文件长度，不代表磁盘物理占用或整个 home。",
  storageRefresh: "统计目录",
  storageQuerying: "正在统计…",
  storageQueryUnavailable: "此服务未提供目录统计能力。",
  storageNotMeasured: "尚未统计",
  storageMeasured: "目录统计完成",
  storageComplete: "全部受管目录已完整观察；这是逻辑占用，不是可释放空间。",
  storagePartial: "本次统计不完整；观察字节数不是总量或严格下界。",
  storageStale: "此结果已过期，请显式重新统计。",
  storageFresh: "最近一次显式统计",
  storageUsed: "完整逻辑占用",
  storageObserved: "观察到的字节数（非总量）",
  storageScope: "统计范围",
  storageStateComplete: "完整",
  storageStateMissing: "目录不存在（0）",
  storageStatePartial: "部分观察",
  storageStateUnavailable: "不可用",
  storageReasonBudget: "达到协作时间预算",
  storageReasonDepth: "达到目录深度限制",
  storageReasonDirectoryUnreadable: "目录不可读",
  storageReasonEntryUnreadable: "条目被拒绝或不可读",
  storageReasonChildDirectoryUnreadable: "子目录被拒绝或不可读",
  storageReasonOverflow: "字节计数溢出",
  storageReasonUnavailable: "home 或平台不可用",
  storageScopeRepos: "开发仓库 (repos)",
  storageScopeReleases: "发布存档 (releases)",
  storageScopeStore: "对象存储 (store)",
  storageScopeTools: "工具",
  storageScopeCache: "统一缓存 (cache)",
  storageScopeUserdata: "用户数据 (userdata)",
  storageScopeData: "系统数据 (data)",
  storageScopePlugins: "插件 (plugins)",
  storageScopeLogs: "日志 (logs)",
  storageScopeDesktop: "桌面应用 (desktop)",
  storageQueryAlreadyRunning: "统计请求仍在进行，请稍候。",
  toolSettingsNotDeclared:
    "此清单未声明可编辑的 HUB 工具设置；请使用工具自身的配置方式。",
  resourceMonitoring: "运行资源观察",
  resourceMonitoringUnsupported: "此服务未报告受管资源观察能力；数值保持未知。",
  resourceDaemonUnsupported: "此 daemon 未提供资源观察字段；数值保持未知。",
  resourceStateAvailable: "已采样",
  resourceStateWarming: "预热中",
  resourceStateUnknown: "未知",
  resourceOwnerVersion: "运行版本",
  resourceProcessId: "进程 ID",
  resourceRuntimeId: "运行代际 ID",
  resourceCpuPercent: "CPU 占比",
  resourceCpuTime: "累计 CPU 时间",
  resourceCpuScope: "CPU 统计范围",
  resourceOwnedTree: "受管进程树",
  resourceMemory: "当前工作集",
  resourcePeakMemory: "峰值工作集",
  resourceMemoryScope: "内存范围",
  resourceMemoryState: "内存状态",
  resourceMemoryAvailable: "已观察",
  resourceMemoryUnknown: "未知",
  resourceOwnedProcess: "受管工具进程",
  resourceMemoryHelp:
    "工作集包含共享与私有驻留页；只表示该工具进程，不是进程树或独占物理内存。数值以字节显示。",
  resourceMemoryUnavailable: "当前不可用",
  resourceMemoryReason: "内存原因",
  runtimeVersionObserved: "来自当前运行实例的资源观察",
  resourceSpawnObserved: "宿主观察到启动",
  resourceOsStart: "操作系统启动时间",
  resourceOsStartUnavailable: "尚未提供",
  resourceSampledAt: "最近样本时间",
  resourceCpuSource: "CPU 数据源",
  resourceCpuUnavailable: "此平台不可用",
  resourceWindowsJob: "Windows Job 进程树",
  resourceSamplingNote: "CPU 按单核基准；进程树占比可超过 100%。采样至少间隔",
  resourceCpuNormalization: "单核归一化",
  resourceSamplesTruncated:
    "受管记录超过本次样本上限；未显示的工具不能推断为未运行。",
  resourceSnapshotStale: "服务仍在整理状态；当前显示的是可能过时的快照样本。",
  resourceRefresh: "刷新资源状态",
  resourceRefreshPending: "正在读取状态…",
  resourceRefreshThrottled:
    "请至少间隔 1 秒刷新；服务可能复用最近的 CPU 样本。",
  resourceRefreshComplete:
    "状态快照已读取；样本时间显示在面板中，读取不保证产生新 CPU 样本。",
  resourceReasonNotSampled: "尚无样本",
  resourceReasonIdentityMismatch: "运行进程身份无法确认",
  resourceReasonExited: "受管进程已退出",
  resourceReasonLivenessUnknown: "无法确认受管进程仍在运行",
  resourceReasonCpuUnavailable: "当前平台无法安全读取 CPU 时间",
  resourceReasonWarming: "需要至少两个样本才能计算 CPU 占比",
  resourceReasonDaemonUnsupported: "此 daemon 不支持资源观察",
  resourceReasonVersionMismatch: "实际运行版本与当前安装版本不同",
  resourceReasonSamplingLimit: "已达到本次受管样本上限",
  resourceReasonNotManaged: "工具当前没有本地受管进程",
  resourceReasonMemoryUnavailable: "安全的内存读取能力尚未接入",
  resourceReasonMemoryOutOfRange: "内存计数超出有效范围",
  logLevel: "日志级别",
  githubCredentials: "GitHub 凭据",
  credentialsHelp: "凭据只按仓库查询或更改；令牌不会显示在已保存状态中。",
  demoLabel: "示例数据",
  demoDescription: "当前为浏览器预览，未连接本地服务",
  adapterLabel: "数据适配器",
  adapterDemo: "浏览器示例",
  adapterDesktop: "桌面服务",
  adapterLoading: "连接中",
  adapterUnavailable: "不可用",
  desktopData: "桌面服务",
  desktopDescription: "数据来自此设备上的 HUB 本地服务。",
  loadingStatus: "正在连接 HUB",
  loadingBody: "正在读取本地目录和服务状态。",
  desktopUnavailable: "桌面接口不可用",
  desktopUnavailableBody:
    "hub-app 尚未提供前端所需的受控 Tauri 命令。没有发送操作。",
  serviceOffline: "HUB 本地服务离线",
  offlineBody: "显示可用的本地目录快照；启动、安装和调用暂时不可用。",
  snapshotReconciling: "本地目录正在更新",
  snapshotReconcilingBody:
    "当前显示的是事务期间保留的上次目录快照。操作最终结果已单独显示；完成同步前请勿据此判断工具目录已更新。",
  permissionDenied: "没有操作权限",
  invalidRequest: "输入无效",
  resourceMissing: "目标不存在",
  operationConflict: "操作冲突",
  operationFailed: "操作失败",
  operationCancelled: "调用已取消",
  operationRunning: "操作处理中",
  operationAccepted: "请求已接受，等待进度",
  cancelRequested: "已请求取消，等待最终结果",
  callCannotCancel: "此调用无法由当前桌面窗口取消",
  operationSubmitted: "请求已交给桌面服务，正在刷新状态。",
  operationComplete: "操作已完成",
  operationRefreshed: "桌面服务已返回结果并更新当前视图。",
  catalogRefreshErrorSaved:
    "来源检查已完成，但来源返回错误；旧的成功候选已保留并标为过期。",
  operationBusy: "另一个操作仍在处理中。请等待完成，或在运行监控中取消调用。",
  cancelRequestAccepted: "已提交取消请求",
  cancelRequestBody: "请求已送达桌面服务；调用结束事件到达前，结果仍未确定。",
  operationOutcomeUnknown: "操作结果尚未确认",
  operationOutcomeUnknownBody:
    "连接中断，当前快照无法确认操作是否完成。恢复连接后刷新状态。",
  bootstrapEventsDropped:
    "初始化期间超出事件缓冲上限；已触发快照重同步，部分实时日志可能缺失。",
  operationLogs: "操作日志",
  operationOutput: "调用结果",
  operationProgress: "进度",
  operationCancelledBody: "桌面服务确认调用已取消。",
  closeKeepsHubd: "关闭此窗口会将 HUB 隐藏到托盘；hubd 会继续运行。",
  closeBehavior: "关闭窗口",
  capabilityUnavailable: "此桌面版本没有声明支持此操作。没有发送请求。",
  schemaRequired: "{field}为必填项。",
  schemaInvalidNumber: "{field}必须是有效的{kind}。",
  schemaMinimum: "{field}不能小于{limit}。",
  schemaMaximum: "{field}不能大于{limit}。",
  schemaInvalidJson: "{field}必须是有效的 JSON。",
  schemaExpectedArray: "{field}必须是 JSON 数组。",
  schemaExpectedObject: "{field}必须是 JSON 对象。",
  schemaMinLength: "{field}至少需要 {limit} 个字符。",
  schemaMaxLength: "{field}最多允许 {limit} 个字符。",
  schemaPattern: "{field}的格式不符合要求。",
  schemaEnum: "{field}必须是允许的选项之一。",
  schemaTypeMismatch: "{field}必须是{kind}。",
  schemaUnknownProperty: "{field}包含未允许的字段。",
  schemaEmpty: "此能力没有可编辑的输入字段。",
  schemaInvalid: "此能力的输入结构无效，无法安全提交。",
  notReported: "未提供",
  preferenceSaveFailed:
    "无法在此窗口保存显示偏好。检查 WebView 存储权限后重试。",
  actionUnavailableShort: "此桌面版本未提供此操作。",
  logUnavailable: "此桌面版本没有提供调用日志。",
  rawErrorDetails: "服务错误详情",
  permissionBody: "HUB 拒绝了此操作。检查当前账户和工具权限后重试。",
  notFoundBody: "目标已不存在或不在当前目录中。刷新后重试。",
  timeoutBody: "本次请求超时，结果可能仍在恢复。刷新状态后再重试。",
  storageErrorBody: "本地存储读取或更新失败。保留当前数据并检查 HUB 日志。",
  invalidResponseBody: "桌面服务返回的数据不完整或格式无效。重启 HUB 后重试。",
  operationFailedBody: "桌面服务未完成此操作。查看错误详情后再重试。",
  operationNotSent: "操作未发送",
  operationUnsupported: "当前操作不可用",
  operationUnsupportedBody: "此桌面服务没有声明支持该操作，因此没有发送请求。",
  demoActionBody:
    "浏览器示例模式只展示示例数据，不会执行桌面操作。请在 HUB 桌面应用中使用此功能。",
  navigation: "主导航",
  backToLibrary: "返回工具库",
  toolNotFound: "找不到这个工具",
  toolNotFoundBody: "示例目录中没有该工具，请返回工具库选择其他条目。",
  versionColumn: "已安装版本",
  releaseNotes: "版本说明",
  sample: "示例",
  waiting: "等待接入",
  categoryContent: "内容制作",
  categoryFiles: "文件管理",
  categoryQuality: "质量检查",
  sampleWorkspace: "示例工作区",
  statusLegend: "状态同时包含文字与图标，不依赖颜色表达。",
  appsPlugin: "应用",
  logsPlugin: "日志",
  builtinPluginBadge: "内置插件",
  backToApps: "返回应用",
  copyAiDoc: "添加工具",
  aiDocCopied: "已复制接入文档",
  aiDocCopiedTitle: "AI 接入文档已复制到剪贴板",
  aiDocCopiedBody:
    "请直接粘贴给 AI Agent，由它自动完成工具清单、协议接入与本地联调。",
  aiDocCopyFailed: "复制失败，请检查剪贴板权限后重试。",
  tabToolCalls: "工具调用记录",
  tabHubLogs: "HUB 日志记录",
  consoleTitle: "Console",
  consoleEmpty: "暂无引擎日志",
  consoleExpand: "展开全部日志",
  consoleCollapse: "收起日志",
  viewInHubLogs: "去 HUB 日志记录查看详情",
  logsPluginDisabledHint:
    "日志插件当前已停用；已在底部 Console 展示全部核心日志，可在「插件」中启用日志插件以使用分栏视图。",
  logFilterAllLevels: "全部级别",
  logFilterAllSources: "全部来源",
  logSearchPlaceholder: "搜索日志内容或来源…",
  noHubLogs: "暂无匹配的 HUB 日志",
  noHubLogsBody: "HUB 引擎运行期间产生的连接、调用与服务日志会实时记录在此。",
  windowRefresh: "刷新",
  windowMinimize: "最小化",
  windowMaximize: "最大化",
  windowRestore: "向下还原",
  windowClose: "关闭",
  runSourceLabel: "当前运行源",
  runSourceRelease: "发布版",
  runSourceDev: "开发态",
  runSourceUpdatedTitle: "运行源已切换",
  runSourceUpdatedReleaseBody:
    "已切换至发布版（读写独立 userdata/<id>/release/，经 current 联接无锁拉起）。",
  runSourceUpdatedDevBody:
    "已切换至开发态（直接运行 repos/<id> 源码，读写独立 userdata/<id>/dev/，不污染正式数据）。",
  openReleaseFolder: "发布目录",
  openRepoFolder: "源码目录",
  openUserdataFolder: "用户数据",
  openCacheFolder: "缓存目录",
  copyShimPath: "复制固定入口",
  shimPathCopied: "已复制入口",
  shimPathCopiedTitle: "固定外部启动入口已复制",
  shimPathCopiedBody:
    "系统右键菜单、快捷方式与文件关联请统一绑定此路径，升级版本或切换开发态均永久有效：",
  copyPublishDoc: "复制发版指引",
  publishDocCopied: "已复制发版指引",
  publishDocCopiedTitle: "AI 发版指引已复制到剪贴板",
  publishDocCopiedBody:
    "请粘贴给 AI Agent，由它按发版 Skill 完成纯净构建、CAS 去重写入与无锁版本切换。",
} as const;

const en: Record<keyof typeof zh, string> = {
  library: "Tool library",
  detail: "Tool details",
  add: "Add a tool",
  monitor: "Run monitor",
  plugins: "Plugins",
  settings: "Settings",
  navGroup: "Workspace",
  localMode: "Standalone",
  user: "Personal workspace",
  titleLibrary: "Tool library",
  subtitleLibrary:
    "Find installed and available tools, then review versions and capabilities.",
  titleDetail: "Tool details",
  subtitleDetail: "Review capabilities, dependencies, and version information.",
  titleAdd: "Add a tool",
  subtitleAdd:
    "Prepare a tool source from a local folder or GitHub repository.",
  titleMonitor: "Run monitor",
  subtitleMonitor:
    "Review connected tools, invocation state, and recent activity.",
  titlePlugins: "Plugins",
  subtitlePlugins: "Review the plugins that extend HUB.",
  titleSettings: "Settings",
  subtitleSettings: "Manage display preferences on this device.",
  search: "Search tools, IDs, or capabilities…",
  searchLabel: "Search tools",
  category: "Category",
  catalogView: "Catalog view",
  catalogAll: "All visible",
  catalogPinned: "Pinned tools",
  catalogHidden: "Hidden tools",
  catalogSources: "Installable catalogs",
  catalogExplicitNetwork:
    "Reading and adding a local source do not access the network. A source is queried only when you choose Check source.",
  catalogReading: "Reading catalog…",
  catalogReload: "Read again",
  catalogReadFailed: "Could not read the installable catalog",
  catalogReadUnavailable:
    "This desktop service does not implement catalog reads.",
  catalogDemoUnavailable:
    "The browser demo is not connected to the desktop catalog; the manual form below only follows the sample flow.",
  catalogQueryBeforeRetry:
    "The previous catalog action is unconfirmed. Read the catalog again and review its persisted state before another action.",
  catalogNotLoaded: "Catalog not read yet",
  catalogReloadHelp:
    "Use the button above to read saved sources and their latest observations.",
  catalogNoSources: "No catalog sources yet",
  catalogAddSource: "Add source",
  catalogAddSourceHelp:
    "Adding a source saves its configuration without network access; check it separately afterward.",
  catalogLocalSourceHint:
    "Enter an absolute path to a local folder or network share.",
  catalogCapabilityUnavailable:
    "This desktop service does not provide this catalog action.",
  catalogSourceReady: "Source checked",
  catalogSourceStale: "Observation is stale",
  catalogSourceError: "The latest source check failed",
  catalogSourceNotChecked: "Not checked yet",
  catalogRefreshSource: "Check source",
  catalogRemoveSource: "Remove source",
  catalogRemoveSourceHelp:
    "Removing a source only removes the catalog entry; tools installed from it remain installed.",
  catalogNotChecked: "No source observation yet",
  catalogRefreshHelp:
    "Check this source explicitly before browsing its tool candidates.",
  catalogOldItemsRetained:
    "The last successful observation is retained and marked stale.",
  catalogOldEmptyRetained:
    "The last successful observation had no candidates; this check failed and is not a successful empty result.",
  catalogCandidates: "Catalog tool candidates",
  catalogSourceEmpty: "The latest observation has no tool candidates",
  catalogSourceEmptyHelp:
    "This is a successful empty observation, not an unchecked source.",
  catalogCurrentVersion: "Current version",
  catalogInstalled: "This version is installed",
  catalogUnsupported: "Unsupported on this platform",
  catalogInstallExact: "Install this version",
  pinTool: "Pin",
  unpinTool: "Unpin",
  hideTool: "Hide",
  showTool: "Show",
  moveToolUp: "Move up",
  moveToolDown: "Move down",
  personalCatalog:
    "These display preferences are local to this device and do not change HUB permissions or installation state.",
  catalogPreferenceSaveFailed:
    "Catalog display preferences could not be saved. The catalog was not changed; check this WebView's storage access.",
  personalCatalogNative:
    "These preferences are stored by the current HUB directory and do not change tool permissions or installation state.",
  personalCatalogFallback:
    "This desktop service does not provide persistent directory preferences; these display settings are stored only in this WebView.",
  directoryPreferenceSaveFailed:
    "The directory preference write was not confirmed. The UI attempted to reread the directory; check its state before explicitly retrying.",
  directoryMovePartial:
    "The reorder did not finish; earlier changes may be saved and are not rolled back automatically. The UI attempted to reread the directory; verify its current order before explicitly retrying.",
  directoryMigrationTitle: "Migrate this device's old catalog preferences?",
  directoryMigrationHelp:
    "Review the tool preferences that will be copied into the current HUB directory. Items are saved one at a time; failed writes are not replayed automatically.",
  directoryMigrationPreview: "Preview {count} tools",
  directoryMigrationConfirm: "Migrate unmatched preferences",
  directoryMigrationBusy: "Saving items…",
  directoryMigrationSaved: "Saved {count} preference items.",
  directoryMigrationCurrent:
    "Directory preferences already match the selected items.",
  directoryMigrationPartial:
    "Some writes were not confirmed. The directory was queried again; review the preview before explicitly continuing.",
  directoryStatePinned: "Pinned",
  directoryStateUnpinned: "Not pinned",
  directoryStateVisible: "Visible",
  directoryStateHidden: "Hidden",
  customUiPanels: "Custom UI",
  customUiMainMenu: "Extensions menu",
  customUiToolActions: "Tool actions",
  customUiEligibleTool: "Eligible tool: {toolId} · {version}",
  customUiDisabled: "Not enabled",
  customUiIsolationPending:
    "Desktop isolation checks are incomplete; this entry cannot be opened yet.",
  customUiUnavailable: "This desktop service cannot mount custom UI right now.",
  customUiOpen: "Open panel",
  customUiOpenMenu: "Open menu item",
  customUiOpenAction: "Open tool action",
  customUiReadUnavailable:
    "Could not read the custom UI list for this tool or plugin.",
  customUiOlderServiceUnknown:
    "This desktop service did not report a custom UI list, so panel availability is unknown.",
  switchLanguageToEnglish: "Switch to English",
  switchLanguageToChinese: "Switch to Simplified Chinese",
  toolCount: "{count} tools",
  pluginCount: "{count} plugins",
  tryCapability: "Try capability",
  runtimeDependencies: "Runtime dependencies",
  sampleDependenciesNote:
    "Dependencies are sample manifest data; the local environment has not been checked.",
  manifestDependenciesNote:
    "Dependency records come from the installed manifest; this UI has not checked local availability.",
  sourceLabel: "Source",
  sourceTypeLabel: "Source type",
  currentVersionLabel: " (current)",
  sampleReleaseNote:
    "Version details come from the sample catalog; updates are not connected.",
  releaseNotesUnavailable:
    "The desktop service has not provided release notes.",
  logsTruncatedMessage: "Logs truncated; {count} or more entries omitted.",
  logsTruncatedWithoutCount:
    "Logs were truncated; earlier entries are unavailable.",
  noOperationLogs: "No operation log entries are available.",
  cancelRequestOnly: "Request only",
  configuredLogLevel: "Configured log level",
  runningLogLevel: "Running log level",
  idleTimeout: "Idle timeout (milliseconds)",
  settingsUpdateUnavailable:
    "This desktop service does not declare settings updates. Changes have not been submitted.",
  saveSystemSettings: "Save HUB settings",
  invalidIdleTimeout:
    "Idle timeout must be an integer from 1 to 86400000 milliseconds.",
  settingsSaved: "HUB settings saved",
  settingsSavedRestartRequired:
    "HUB settings were saved; restart the corresponding HUB service normally for them to take effect. If the service is reused, its owner must restart it; this UI will not stop it.",
  settingsSavedRefreshFailed:
    "Native confirmed the settings were saved, but the displayed state could not be refreshed. Values shown come from the save receipt; retry refresh later.",
  settingsNoChanges: "There are no settings changes to save.",
  settingsInvalidLogLevel: "Choose a supported log level.",
  runningLogLevelUnknown: "The running service log level is unknown.",
  settingsReadError: "HUB settings could not be read",
  allCategories: "All categories",
  installed: "Installed",
  updateAvailable: "Update available",
  available: "Available",
  refresh: "Refresh status",
  refreshSample: "Refresh sample",
  statsInstalled: "Installed tools",
  statsCalls: "Active calls",
  statsPlugins: "Enabled plugins",
  addTool: "Add a tool",
  viewDetails: "View details",
  openDetails: "Open tool details",
  libraryEmptyTitle: "No tools match",
  libraryEmptyBody: "Try another keyword or change the category filter.",
  noTools: "No tools to display",
  noToolsBody:
    "The catalog is empty or the current data provider returned no tools.",
  noCalls: "No call history",
  noCallsBody:
    "Call history will appear here after a local HUB service runs a tool.",
  clearFilters: "Clear filters",
  detailOverview: "Overview",
  capabilities: "Capabilities",
  inputSchemaLabel: "Input schema",
  outputSchemaLabel: "Output schema",
  dependencies: "Dependencies",
  versionHistory: "Version",
  currentVersion: "Current version",
  installedVersion: "Installed version",
  runningVersion: "Running version",
  runtimeStatus: "Runtime status",
  runtimeCatalogMissing:
    "The runtime catalog did not return this capability, so the installed manifest supplies the form schema. This does not establish whether the running version matches the installed version.",
  runtimeCatalogAvailable:
    "The runtime catalog returned this capability, but that does not prove the running code matches the installed version; the running version was not reported.",
  runtimeStatusUnknown:
    "Runtime catalog and running-version status were not provided.",
  restartRequired: "Restart the HUB background service",
  toolCatalogFallback:
    "The runtime catalog did not return this capability, so the installed manifest supplies its schema; running-version status remains unknown.",
  transactionRestartRequired:
    "The version is installed, but hubd for this HUB_HOME was not successfully reassembled. Normally stop and restart the corresponding HUB background service for it to take effect. If another daemon was reused, its owner must handle it; this UI will not stop it.",
  transactionRestartNotRequired:
    "Native reports that this transaction restarted and reconnected to the daemon started by this app. This does not guarantee the tool remains online; use a fresh status or call result.",
  runtimeRefreshed:
    "Native reports that this transaction restarted and reconnected to the daemon started by this app; it does not prove the tool remains online or that its running version matches the installed version.",
  latestVersion: "Latest version",
  sourceCandidateVersion: "Source candidate version",
  updateCheckAction: "Check for updates",
  updateCheckStatusLabel: "Update check status",
  updateCheckPending: "Checking source…",
  updateCheckUnavailable:
    "This desktop service does not provide update checks; update status is unknown.",
  updateCheckNotReported:
    "The desktop service has not reported a check; update status is unknown.",
  updateCheckNotChecked:
    "This tool's installation source has not been checked.",
  updateCheckAvailable: "The current source has a candidate update.",
  updateCheckCurrent:
    "The current source has no candidate newer than the installed version; this does not rule out updates on other refs or repositories.",
  updateCheckUnknown:
    "The current source has no confirmed candidate; this does not mean the tool is up to date.",
  updateCheckError: "Check failed",
  updateCheckStale:
    "The check result expired. Select Check for updates to query again.",
  updateCheckScopeNote:
    "Only the saved source and ref are checked; other repositories and refs are not scanned automatically.",
  updateCheckCannotCancel:
    "A started check cannot be cancelled; it does not install or upgrade the tool.",
  publisher: "Publisher",
  updatedAt: "Last updated",
  packageSize: "Package size",
  requestPending: "Service not connected",
  requestPendingBody:
    "This preview is not connected to hubd. No operation was sent; connect a real HUB service to continue.",
  requestStatus: "Operation not sent",
  localOnly:
    "This is a page preview only. It will not change installation state or tool data.",
  installAction: "Install tool",
  startAction: "Start tool",
  openFolder: "Open folder",
  folderOpenRequested: "Folder open requested",
  folderOpenRequestedBody:
    "The desktop service accepted a request to open this tool version folder:",
  toolStartUnavailable:
    "This desktop build does not advertise tool start; no start request was sent.",
  openFolderUnavailable:
    "This desktop build does not provide controlled folder opening; no local path was accessed.",
  autostart: "Start on login",
  autostartUnavailable:
    "This desktop service does not expose autostart; no startup item was read or changed.",
  autostartHelp:
    "The current user's startup item is accessed only when you query or change it.",
  autostartEnabled: "Enabled",
  autostartDisabled: "Disabled",
  queryAutostart: "Check status",
  enableAutostart: "Enable startup",
  disableAutostart: "Disable startup",
  systemActionPending: "Working…",
  systemOutcomeUnknown: "Result needs confirmation",
  autostartQueryBeforeRetry:
    "Check the current status before deciding whether to retry.",
  credentialQueryBeforeRetry:
    "Check this repository's credential status before deciding whether to retry.",
  credentialPresent: "Credential saved",
  credentialMissing: "No credential saved",
  queryCredential: "Check credential status",
  removeCredential: "Remove credential",
  saveCredential: "Save securely",
  credentialRepository: "GitHub repository",
  credentialRepositoryHelp: "Only https://github.com/owner/repo is supported.",
  credentialToken: "Access token",
  credentialTokenHelp:
    "Enter 1–16384 visible ASCII characters. The token is used briefly for this save request and is never shown again or stored in interface preferences.",
  credentialTokenInvalid:
    "The token must contain 1–16384 visible ASCII characters.",
  credentialDemoUnavailable:
    "The browser demo never accesses the system credential store; controls remain disabled without desktop capabilities.",
  githubAuthMode: "GitHub authentication",
  githubAuthModeHelp:
    "Anonymous mode skips environment and system credentials; automatic mode follows the configured credential priority.",
  githubAuthAuto: "Use available credentials",
  githubAuthAnonymous: "Anonymous (ignore credentials)",
  autostartStatusChecked: "Startup status checked",
  autostartSaved: "Startup setting updated",
  autostartEnabledBody:
    "This app will start the next time the current user signs in.",
  autostartDisabledBody: "The current user's login startup item was removed.",
  credentialStatusChecked: "Credential status checked",
  credentialSaved: "Credential saved securely",
  credentialRemoved: "Credential removed",
  credentialPresentBody:
    "A credential exists for this repository; its token is never shown.",
  credentialMissingBody: "No credential is saved for this repository.",
  autostartActionFailed:
    "The system did not confirm the autostart change. Check capability or status before acting again.",
  credentialActionFailed:
    "The system did not confirm the credential change. Check the repository and status before acting again.",
  pluginSettingsUnavailable:
    "The desktop snapshot does not expose plugin settings contributions or schema persistence; no arbitrary configuration was written.",
  pluginSettingsTitle: "Plugin settings",
  pluginSettingsOrdinaryOnly:
    "Only ordinary settings declared by this plugin belong here. Do not enter passwords, tokens, or other credentials; values are excluded from desktop operation records.",
  pluginSettingsOpen: "Configure",
  pluginSettingsClose: "Close",
  pluginSettingsDescriptorsUnknown:
    "This service has not reported plugin settings contributions.",
  pluginSettingsNoContributions:
    "This plugin declares no settings contributions.",
  pluginSettingsCapabilityMissing:
    "The desktop service does not provide plugin settings read access.",
  pluginSettingsWriteCapabilityMissing:
    "The desktop service does not provide plugin settings write access; these settings are read-only.",
  pluginSettingsWriteUnavailable:
    "The current connection or operation state does not allow saving. Restore live desktop events before trying again.",
  pluginSettingsLoadPrompt:
    "Open settings to explicitly read the current schema and saved values.",
  pluginSettingsLoading: "Reading…",
  pluginSettingsReload: "Read / refresh settings",
  pluginSettingsDiscardQuestion: "Reloading will discard unsaved edits.",
  pluginSettingsKeepEditing: "Keep editing",
  pluginSettingsDiscardChanges: "Discard changes",
  pluginSettingsDiscardReload: "Discard and reload",
  pluginSettingsIdentityStale:
    "The plugin version, connection, or settings identity changed. This draft is preserved and cannot be saved; confirm discarding it before reloading.",
  schemaValueUnset: "Unset",
  schemaValueTrue: "True",
  schemaValueFalse: "False",
  pluginSettingsReadError: "Could not read plugin settings",
  pluginSettingsUnknownQuery:
    "The save outcome is unconfirmed. Explicitly reload settings to check; do not retry the save automatically.",
  pluginSettingsConflictReload:
    "This save was not applied. The revision or schema may have changed; reload it before editing and submitting again.",
  pluginSettingsConfirmByReading: "Reload to confirm status",
  pluginSettingsSave: "Save ordinary settings",
  pluginSettingsSaving: "Saving…",
  pluginSettingsSaved: "Settings saved.",
  pluginSettingsSavedStopped:
    "The plugin is stopped; the next start will read the new values.",
  pluginSettingsRestartRequired:
    "Disable and then enable the plugin to apply the new settings.",
  pluginSettingsSaveFailed: "Could not save plugin settings.",
  pluginSettingsSchemaMismatch:
    "The saved value or schema differs from the current definition. The old value is preserved; reload the current definition before deciding what to do.",
  pluginSettingsRevision: "Revision",
  pluginSettingsApplyState: "Apply state",
  pluginSettingsSavedVersion: "Saved version",
  pluginSettingsApplyStopped: "Stopped; applies at next start",
  pluginSettingsApplyCurrent: "Running value matches saved value",
  pluginSettingsApplyRestart: "Disable and re-enable to apply",
  updateStatus: "HUB updates",
  updateStatusUnavailable:
    "This desktop service does not report update status; the current version is unknown.",
  exitOptions: "Exit and background service",
  exitOptionsUnavailable:
    "This desktop service does not advertise exit confirmation. Closing the main window follows the actual tray behavior.",
  exitOptionsAvailable:
    "Ask the desktop service whether to exit the interface or stop this app's owned background service.",
  exitDialogTitle: "Exit HUB?",
  exitInProgress: "Waiting for exit",
  exitDrainBlocksWrites:
    "The background service is draining work. New writes are blocked; status, logs, and cancellation remain available.",
  exitOwnedDescription:
    "Choose to exit only the interface or stop the background service this window is permitted to stop. Cancel sends no exit request.",
  exitReusedDescription:
    "Native reports that this service is not exclusive to this app or is offline; this window will not stop it, and its owner manages it.",
  exitUnknownDescription:
    "The desktop service has not confirmed that this window may stop the background service. You can exit the interface only or cancel.",
  exitUiOnly: "Exit interface only",
  exitStopOwned: "Stop this instance's service and exit",
  cancel: "Cancel",
  exitPending: "Waiting for the background service…",
  exitStillWaiting: "Background tasks are still running",
  exitStillWaitingBody:
    "The exit request has not completed. You can keep waiting; a timeout is not treated as a successful exit.",
  exitReady: "Exit is ready",
  exitReadyBody:
    "The desktop service confirmed exit readiness. The app is closing.",
  updateAction: "Update tool",
  upgradeFromSourceAction: "Upgrade from source",
  upgradeUnavailable:
    "Upgrade is unavailable. Check the source and desktop service capabilities.",
  rollbackAction: "Rollback version",
  uninstallAction: "Uninstall tool",
  invokeAction: "Invoke capability",
  confirmUninstall: "Uninstall this tool?",
  enablePlugin: "Enable plugin",
  disablePlugin: "Disable plugin",
  sourceType: "Source type",
  githubSource: "GitHub repository",
  localSource: "Local folder",
  repoLabel: "Repository URL",
  repoPlaceholder: "https://github.com/org/tool",
  branchLabel: "Branch, tag, or commit (optional)",
  localPathLabel: "Local tool folder",
  localPathPlaceholder: "Enter a package directory path",
  sourceHelp:
    "The preview checks input format only. It will not download, install, or read local folders.",
  sourceHelpDesktop:
    "Installation is available only when the desktop service declares each source capability. Enter an absolute local path for native validation; this is not a file picker. No browser connection or credential forwarding is used.",
  localInstallUnavailable:
    "This desktop build has not declared local folder installation. No path was sent and nothing was installed.",
  sourceUnavailable: "Not connected",
  invalidSource: "Enter a valid GitHub repository URL.",
  invalidPath: "Enter an absolute local folder path.",
  addSubmit: "Start installation",
  sourcePreviewTitle: "Source details entered",
  sourcePreviewBody:
    "The installer is not connected. No install task or file change was created.",
  activeConnections: "Active connections",
  currentInvocations: "Current calls",
  history: "Recent calls",
  caller: "Caller",
  targetTool: "Target tool",
  capability: "Capability",
  state: "State",
  elapsed: "Elapsed",
  running: "Running",
  succeeded: "Completed",
  failed: "Failed",
  cancelled: "Cancelled",
  cancelCall: "Cancel call",
  logs: "View logs",
  connectedTools: "Connected tools",
  noConnections: "No live connections",
  noConnectionsBody:
    "Connected tools will appear here when a local HUB service is available.",
  pluginState: "Plugin state",
  enabled: "Enabled",
  disabled: "Disabled",
  extension: "Extension",
  pluginAction: "Manage plugin",
  noPlugins: "No plugins to show",
  noPluginsBody: "Local plugins will appear here when connected.",
  appearance: "Appearance",
  theme: "Theme",
  themeHelp: "Choose a light or dark appearance for HUB.",
  light: "Light",
  dark: "Dark",
  language: "Language",
  languageHelp:
    "Interface copy is available in Simplified Chinese and English.",
  languageNativeHelp:
    "Saving writes the dedicated language setting for the current HUB_HOME. The interface changes after receiving its update event. This does not restart the service or confirm that the OS tray has redrawn.",
  languageLocalFallbackHelp:
    "This desktop service does not support persistent language settings; this choice is stored only in this window's WebView.",
  languageLocalFallback: "Using a local language preference",
  languageLocalFallbackBody:
    "This service version does not provide settings.set-language. The language is stored only in this WebView and is not written to HUB_HOME.",
  languageSaving: "Saving language…",
  languageSaved: "Language setting saved.",
  languageSavedTrayNote:
    "The interface received the persistence receipt; OS tray redraw has not been verified.",
  languageSaveFailed: "Language setting could not be saved.",
  languageOutcomeUnknown: "The language save outcome is unknown.",
  languageRefreshBeforeRetry:
    "Refresh the language state explicitly first. Decide whether to retry only after confirming the stored value.",
  languageRefresh: "Refresh language state",
  languageStorageError:
    "The persisted language setting could not be read; a temporary display fallback is in use.",
  languageFallbackDisplay:
    "No valid persisted language value is available; displaying Simplified Chinese for now.",
  chinese: "简体中文",
  english: "English",
  interfaceLabel: "Interface",
  interfaceValue: "Desktop interface",
  themeLabel: "Theme",
  localeLabel: "Language",
  preferenceHelp:
    "Theme and language are stored in this browser; they do not change HUB configuration.",
  preferenceHelpDesktop:
    "Theme is stored in this desktop window's WebView. When supported, interface language is stored separately for the current HUB_HOME.",
  savePreference: "Save display preferences",
  preferenceSaved: "Display preferences saved in this browser.",
  preferenceSavedLocalDesktop:
    "Theme and local language preference were saved in this WebView.",
  preferenceSavedDesktop:
    "Theme is stored in this WebView; interface language was written to the current HUB_HOME's dedicated setting.",
  connection: "Connections",
  hubService: "Local HUB service",
  notConnected: "Not connected",
  serviceConnected: "Connected",
  serviceConnectedBody:
    "The desktop UI is using the HUB service on this device.",
  liveEventsUnavailable: "Live events are disconnected",
  liveEventsUnavailableBody:
    "The catalog snapshot is readable, but progress, terminal results, and catalog changes may not update live. Writes that depend on events are unavailable; retry the event connection manually.",
  retryLiveEvents: "Retry live connection",
  snapshotUpdatedEventsUnavailable:
    "The catalog snapshot was refreshed, but live events are still disconnected. Event-dependent operations remain unavailable.",
  serverConnection: "Team Server",
  serverHelp:
    "Server sign-in and sync will be added with the Server integration.",
  storage: "Local storage",
  storageGc: "Collect unused objects",
  storageClearCache: "Clear all cache",
  storageHelp:
    "Shows logical usage across managed directories; measurement is user-triggered.",
  storageUsageTitle: "Managed directory logical usage",
  storageUsageHelp:
    "Counts logical file lengths in managed directories; it is not physical disk usage or the entire home.",
  storageRefresh: "Measure directories",
  storageQuerying: "Measuring…",
  storageQueryUnavailable: "This service does not provide directory usage.",
  storageNotMeasured: "Not measured",
  storageMeasured: "Directory measurement finished",
  storageComplete:
    "All managed directories were observed completely; this is logical usage, not reclaimable space.",
  storagePartial:
    "This measurement is partial; observed bytes are not a total or strict lower bound.",
  storageStale: "This result is stale. Measure again explicitly.",
  storageFresh: "Most recent explicit measurement",
  storageUsed: "Complete logical usage",
  storageObserved: "Observed bytes (not a total)",
  storageScope: "Scope",
  storageStateComplete: "Complete",
  storageStateMissing: "Missing directory (0)",
  storageStatePartial: "Partially observed",
  storageStateUnavailable: "Unavailable",
  storageReasonBudget: "Cooperative time budget reached",
  storageReasonDepth: "Directory depth limit reached",
  storageReasonDirectoryUnreadable: "Directory is unreadable",
  storageReasonEntryUnreadable: "Entry was denied or unreadable",
  storageReasonChildDirectoryUnreadable:
    "Child directory was denied or unreadable",
  storageReasonOverflow: "Byte count overflow",
  storageReasonUnavailable: "Home or platform unavailable",
  storageScopeRepos: "Source repos (repos)",
  storageScopeReleases: "Release archives (releases)",
  storageScopeStore: "Object store (store)",
  storageScopeTools: "Tools",
  storageScopeCache: "Unified cache (cache)",
  storageScopeUserdata: "User data (userdata)",
  storageScopeData: "System data (data)",
  storageScopePlugins: "Plugins (plugins)",
  storageScopeLogs: "Logs (logs)",
  storageScopeDesktop: "Desktop app (desktop)",
  storageQueryAlreadyRunning: "A directory measurement is still running.",
  toolSettingsNotDeclared:
    "This manifest does not declare editable HUB tool settings. Use the tool's own configuration method.",
  resourceMonitoring: "Runtime resource observation",
  resourceMonitoringUnsupported:
    "This service did not report managed resource observation support; values remain unknown.",
  resourceDaemonUnsupported:
    "This daemon does not provide resource observation fields; values remain unknown.",
  resourceStateAvailable: "Sampled",
  resourceStateWarming: "Warming up",
  resourceStateUnknown: "Unknown",
  resourceOwnerVersion: "Runtime version",
  resourceProcessId: "Process ID",
  resourceRuntimeId: "Runtime generation ID",
  resourceCpuPercent: "CPU usage",
  resourceCpuTime: "Cumulative CPU time",
  resourceCpuScope: "CPU scope",
  resourceOwnedTree: "Managed process tree",
  resourceMemory: "Current working set",
  resourcePeakMemory: "Peak working set",
  resourceMemoryScope: "Memory scope",
  resourceMemoryState: "Memory status",
  resourceMemoryAvailable: "Observed",
  resourceMemoryUnknown: "Unknown",
  resourceOwnedProcess: "Managed tool process",
  resourceMemoryHelp:
    "Working set includes shared and private resident pages. It describes this tool process, not its process tree or exclusive physical memory. Values are shown in bytes.",
  resourceMemoryUnavailable: "Currently unavailable",
  resourceMemoryReason: "Memory reason",
  runtimeVersionObserved: "Reported by the current runtime observation",
  resourceSpawnObserved: "Host observed process start",
  resourceOsStart: "Operating system start time",
  resourceOsStartUnavailable: "Not provided",
  resourceSampledAt: "Most recent sample",
  resourceCpuSource: "CPU source",
  resourceCpuUnavailable: "Unavailable on this platform",
  resourceWindowsJob: "Windows Job process tree",
  resourceSamplingNote:
    "CPU uses a single-core baseline; process-tree usage can exceed 100%. Sampling is at least",
  resourceCpuNormalization: "single-core normalization",
  resourceSamplesTruncated:
    "Managed records exceeded this sample limit; omitted tools cannot be assumed stopped.",
  resourceSnapshotStale:
    "The service is reconciling state; this snapshot sample may be stale.",
  resourceRefresh: "Refresh resource status",
  resourceRefreshPending: "Reading status…",
  resourceRefreshThrottled:
    "Wait at least 1 second between refreshes; the service may reuse its latest CPU sample.",
  resourceRefreshComplete:
    "The status snapshot was read. The sample time is shown here; a read may reuse the existing CPU sample.",
  resourceReasonNotSampled: "No sample yet",
  resourceReasonIdentityMismatch:
    "The runtime process identity could not be confirmed",
  resourceReasonExited: "The managed process exited",
  resourceReasonLivenessUnknown:
    "The managed process could not be confirmed alive",
  resourceReasonCpuUnavailable:
    "CPU time cannot be read safely on this platform",
  resourceReasonWarming:
    "At least two samples are needed to calculate CPU usage",
  resourceReasonDaemonUnsupported:
    "This daemon does not support resource observation",
  resourceReasonVersionMismatch:
    "The running version differs from the installed version",
  resourceReasonSamplingLimit: "The managed sample limit was reached",
  resourceReasonNotManaged: "The tool has no locally managed process",
  resourceReasonMemoryUnavailable:
    "Safe memory-reading support is not available",
  resourceReasonMemoryOutOfRange: "Memory counter is outside the valid range",
  logLevel: "Log level",
  githubCredentials: "GitHub credentials",
  credentialsHelp:
    "Credentials are queried or changed per repository; saved status never reveals the token.",
  demoLabel: "Sample data",
  demoDescription: "Browser preview; local service is not connected",
  adapterLabel: "Data provider",
  adapterDemo: "Browser demo",
  adapterDesktop: "Desktop service",
  adapterLoading: "Connecting",
  adapterUnavailable: "Unavailable",
  desktopData: "Desktop service",
  desktopDescription: "Data comes from the HUB service on this device.",
  loadingStatus: "Connecting to HUB",
  loadingBody: "Reading the local catalog and service status.",
  desktopUnavailable: "Desktop bridge unavailable",
  desktopUnavailableBody:
    "hub-app has not provided the controlled Tauri commands required by this UI. No operation was sent.",
  serviceOffline: "HUB service is offline",
  offlineBody:
    "An available local catalog snapshot is shown; start, install, and invoke actions are unavailable.",
  snapshotReconciling: "Local catalog is being updated",
  snapshotReconcilingBody:
    "This is the last cached catalog while a transaction is active. The operation result is shown separately; wait for a fresh snapshot before treating the catalog as updated.",
  permissionDenied: "Permission denied",
  invalidRequest: "Invalid input",
  resourceMissing: "Target not found",
  operationConflict: "Operation conflict",
  operationFailed: "Operation failed",
  operationCancelled: "Call cancelled",
  operationRunning: "Operation in progress",
  operationAccepted: "Request accepted; waiting for progress",
  cancelRequested: "Cancellation requested; waiting for the final result",
  callCannotCancel: "This call cannot be cancelled from this desktop window",
  operationSubmitted:
    "The request was sent to the desktop service. Refreshing the view.",
  operationComplete: "Operation completed",
  operationRefreshed:
    "The desktop service returned a result and the current view was refreshed.",
  catalogRefreshErrorSaved:
    "The source check completed with an error. Its last successful candidates were retained and marked stale.",
  operationBusy:
    "Another operation is still running. Wait for it to finish or cancel the call in Run monitor.",
  cancelRequestAccepted: "Cancellation request sent",
  cancelRequestBody:
    "The request reached the desktop service. The call result remains unknown until its terminal event arrives.",
  operationOutcomeUnknown: "Operation outcome not confirmed",
  operationOutcomeUnknownBody:
    "The connection dropped and the current snapshot cannot confirm the outcome. Reconnect and refresh the state.",
  bootstrapEventsDropped:
    "The event buffer filled during startup. A snapshot resync was requested; some live logs may be missing.",
  operationLogs: "Operation logs",
  operationOutput: "Call result",
  operationProgress: "Progress",
  operationCancelledBody:
    "The desktop service confirmed that the call was cancelled.",
  closeKeepsHubd:
    "Closing this window hides HUB in the tray; hubd keeps running.",
  closeBehavior: "Closing the window",
  capabilityUnavailable:
    "This desktop build does not declare support for this operation. No request was sent.",
  schemaRequired: "{field} is required.",
  schemaInvalidNumber: "{field} must be a valid {kind}.",
  schemaMinimum: "{field} must be at least {limit}.",
  schemaMaximum: "{field} must be at most {limit}.",
  schemaInvalidJson: "{field} must contain valid JSON.",
  schemaExpectedArray: "{field} must be a JSON array.",
  schemaExpectedObject: "{field} must be a JSON object.",
  schemaMinLength: "{field} must contain at least {limit} characters.",
  schemaMaxLength: "{field} must contain at most {limit} characters.",
  schemaPattern: "{field} does not match the required format.",
  schemaEnum: "{field} must match one of the allowed values.",
  schemaTypeMismatch: "{field} must be a {kind}.",
  schemaUnknownProperty: "{field} contains a field that is not allowed.",
  schemaEmpty: "This capability has no editable input fields.",
  schemaInvalid:
    "This capability has an invalid input schema and cannot be submitted safely.",
  notReported: "Not reported",
  preferenceSaveFailed:
    "Display preferences could not be saved in this window. Check WebView storage access and retry.",
  actionUnavailableShort: "This desktop build does not provide this operation.",
  logUnavailable: "This desktop build does not provide call logs.",
  rawErrorDetails: "Service error details",
  permissionBody:
    "HUB denied this operation. Check the current account and tool permissions, then retry.",
  notFoundBody:
    "The target no longer exists or is not in the current catalog. Refresh and retry.",
  timeoutBody:
    "The request timed out and may still be recovering. Refresh the state before retrying.",
  storageErrorBody:
    "Reading or updating local storage failed. Keep the current data and inspect HUB logs.",
  invalidResponseBody:
    "The desktop service returned incomplete or invalid data. Restart HUB and retry.",
  operationFailedBody:
    "The desktop service did not complete the operation. Review the error details before retrying.",
  operationNotSent: "Operation not sent",
  operationUnsupported: "Operation unavailable",
  operationUnsupportedBody:
    "This desktop service did not declare support for the operation, so no request was sent.",
  demoActionBody:
    "Browser sample mode displays sample data only and does not run desktop operations. Use this feature in the HUB desktop app.",
  navigation: "Primary navigation",
  backToLibrary: "Back to tool library",
  toolNotFound: "Tool not found",
  toolNotFoundBody:
    "This sample catalog has no matching tool. Return to the library to choose another item.",
  versionColumn: "Installed version",
  releaseNotes: "Release notes",
  sample: "Sample",
  waiting: "Not connected",
  categoryContent: "Content",
  categoryFiles: "Files",
  categoryQuality: "Quality",
  sampleWorkspace: "Sample workspace",
  statusLegend:
    "Every status includes text and an icon; color is not the only signal.",
  appsPlugin: "Apps",
  logsPlugin: "Logs",
  builtinPluginBadge: "Built-in",
  backToApps: "Back to Apps",
  copyAiDoc: "Add tool",
  aiDocCopied: "Integration guide copied",
  aiDocCopiedTitle: "AI integration guide copied to clipboard",
  aiDocCopiedBody:
    "Paste it to your AI Agent so it can automatically create the manifest, wire the protocol, and link the tool into HUB.",
  aiDocCopyFailed:
    "Clipboard copy failed. Check clipboard permissions and retry.",
  tabToolCalls: "Tool call records",
  tabHubLogs: "HUB log records",
  consoleTitle: "Console",
  consoleEmpty: "No engine logs yet",
  consoleExpand: "Expand all logs",
  consoleCollapse: "Collapse logs",
  viewInHubLogs: "View details in HUB logs",
  logsPluginDisabledHint:
    "The Logs plugin is currently disabled; all core logs remain visible in Console. Enable the Logs plugin in Plugins for the tabbed viewer.",
  logFilterAllLevels: "All levels",
  logFilterAllSources: "All sources",
  logSearchPlaceholder: "Filter logs or sources…",
  noHubLogs: "No matching HUB logs",
  noHubLogsBody:
    "Core connection, invocation, and daemon logs generated by the HUB engine appear here.",
  windowRefresh: "Refresh",
  windowMinimize: "Minimize",
  windowMaximize: "Maximize",
  windowRestore: "Restore",
  windowClose: "Close",
  runSourceLabel: "Active run source",
  runSourceRelease: "Release",
  runSourceDev: "Dev",
  runSourceUpdatedTitle: "Run source switched",
  runSourceUpdatedReleaseBody:
    "Switched to Release mode (uses isolated userdata/<id>/release/ via atomic current link).",
  runSourceUpdatedDevBody:
    "Switched to Dev mode (runs repos/<id> directly with isolated userdata/<id>/dev/).",
  openReleaseFolder: "Release folder",
  openRepoFolder: "Source repo",
  openUserdataFolder: "User data",
  openCacheFolder: "Cache folder",
  copyShimPath: "Copy fixed entry",
  shimPathCopied: "Entry copied",
  shimPathCopiedTitle: "Fixed launcher path copied",
  shimPathCopiedBody:
    "Bind OS context menus, shortcuts, and file associations to this version-independent path:",
  copyPublishDoc: "Copy publish guide",
  publishDocCopied: "Publish guide copied",
  publishDocCopiedTitle: "AI publish guide copied to clipboard",
  publishDocCopiedBody:
    "Paste to your AI Agent to build a clean staging folder and publish into CAS releases without file-lock conflicts.",
};

export function translate(language: Language, key: keyof typeof zh): string {
  return language === "zh" ? zh[key] : en[key];
}

export function translateCount(
  language: Language,
  key: "toolCount" | "pluginCount",
  count: number,
): string {
  return translate(language, key).replace("{count}", String(count));
}

export function schemaValidationMessage(
  language: Language,
  issue: SchemaValidationIssue,
): string {
  const key =
    issue.code === "required"
      ? "schemaRequired"
      : issue.code === "invalid-number"
        ? "schemaInvalidNumber"
        : issue.code === "minimum"
          ? "schemaMinimum"
          : issue.code === "maximum"
            ? "schemaMaximum"
            : issue.code === "invalid-json"
              ? "schemaInvalidJson"
              : issue.code === "expected-array"
                ? "schemaExpectedArray"
                : issue.code === "expected-object"
                  ? "schemaExpectedObject"
                  : issue.code === "min-length"
                    ? "schemaMinLength"
                    : issue.code === "max-length"
                      ? "schemaMaxLength"
                      : issue.code === "pattern"
                        ? "schemaPattern"
                        : issue.code === "enum"
                          ? "schemaEnum"
                          : issue.code === "type-mismatch"
                            ? "schemaTypeMismatch"
                            : issue.code === "unknown-property"
                              ? "schemaUnknownProperty"
                              : issue.code === "empty-schema"
                                ? "schemaEmpty"
                                : "schemaInvalid";
  const parameters: Record<string, string> = {};
  if ("field" in issue) parameters.field = issue.field;
  if ("kind" in issue) {
    parameters.kind =
      language === "zh"
        ? issue.kind === "integer"
          ? "整数"
          : issue.kind === "number"
            ? "数值"
            : issue.kind
        : issue.kind;
  }
  if ("limit" in issue) parameters.limit = String(issue.limit);
  return translate(language, key).replace(
    /\{(field|kind|limit)\}/g,
    (_, name: string) => parameters[name] ?? "",
  );
}
