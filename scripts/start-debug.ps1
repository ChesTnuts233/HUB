# Windows Debug入口：不改用户环境、不下载依赖、不清理调试数据。
[CmdletBinding()]
param(
    [switch]$NoBuild,
    [switch]$CheckOnly,
    [string]$HubHome
)
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
if ($env:PATHEXT -notmatch '(?i)(^|;)\.EXE(;|$)') {
    $env:PATHEXT = '.COM;.EXE;.BAT;.CMD;' + $env:PATHEXT
}
[Console]::OutputEncoding = New-Object Text.UTF8Encoding($false)
$OutputEncoding = [Console]::OutputEncoding
$script:ExitCode = 2
$script:LogRoot = $null
$script:CommandIndex = 0
$guard = $null
$guardHeld = $false

function Assert-IsolatedPath([string]$Value) {
    $full = [IO.Path]::GetFullPath($Value).TrimEnd([IO.Path]::DirectorySeparatorChar)
    if (-not $full.StartsWith($script:TargetRoot + [IO.Path]::DirectorySeparatorChar, [StringComparison]::OrdinalIgnoreCase)) {
        throw '调试路径必须是本仓库target内的独立子目录。'
    }
    $cursor = $full
    while ($cursor.Length -ge $script:ProjectRoot.Length) {
        if (Test-Path -LiteralPath $cursor) {
            $item = Get-Item -LiteralPath $cursor -Force
            if (($item.Attributes -band [IO.FileAttributes]::ReparsePoint) -ne 0) { throw ('调试路径包含链接/reparse，停止：' + $cursor) }
        }
        $parent = [IO.Path]::GetDirectoryName($cursor)
        if (-not $parent -or $parent -eq $cursor) { break }
        $cursor = $parent
    }
    return $full
}

function Quote-Argument([string]$Value) {
    if ($Value.Length -gt 0 -and $Value -notmatch '[\s"]') { return $Value }
    $escaped = [regex]::Replace($Value, '(\\*)"', '$1$1\"')
    $escaped = [regex]::Replace($escaped, '(\\+)$', '$1$1')
    return '"' + $escaped + '"'
}

function New-ChildInfo([string]$File, [string[]]$Arguments) {
    $info = New-Object Diagnostics.ProcessStartInfo
    $info.FileName = $File
    $info.Arguments = (($Arguments | ForEach-Object { Quote-Argument $_ }) -join ' ')
    $info.WorkingDirectory = $script:ProjectRoot
    $info.UseShellExecute = $false
    $info.RedirectStandardOutput = $true
    $info.RedirectStandardError = $true
    $info.StandardOutputEncoding = New-Object Text.UTF8Encoding($false)
    $info.StandardErrorEncoding = New-Object Text.UTF8Encoding($false)
    foreach ($key in $script:ChildEnvironment.Keys) { $info.EnvironmentVariables[$key] = $script:ChildEnvironment[$key] }
    foreach ($key in @('HUB_GITHUB_TOKEN','HUB_SOURCE','HUB_GITHUB_API_BASE','HUB_TEST_CREDENTIAL_TOKEN','HUB_TEST_STAGE','HUB_TOKEN','HUB_ENDPOINT','HUB_TOOL_ID','WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS','WEBVIEW2_USER_DATA_FOLDER','NODE_OPTIONS')) {
        $info.EnvironmentVariables.Remove($key)
    }
    $info.EnvironmentVariables['WEBVIEW2_USER_DATA_FOLDER'] = Join-Path $script:DebugHome 'desktop/webview'
    return $info
}

function Invoke-Checked([string]$File, [string[]]$Arguments, [string]$Label, [switch]$Capture) {
    $info = New-ChildInfo $File $Arguments
    $info.CreateNoWindow = $true
    Write-Host ('执行：' + $Label)
    $child = New-Object Diagnostics.Process
    $child.StartInfo = $info
    $outFile = $null; $errFile = $null
    try {
        if ($Capture) {
            [void]$child.Start()
            $outTask = $child.StandardOutput.ReadToEndAsync()
            $errTask = $child.StandardError.ReadToEndAsync()
            $child.WaitForExit()
            $stdout = $outTask.GetAwaiter().GetResult()
            $stderr = $errTask.GetAwaiter().GetResult()
            if ($stdout) { Write-Host $stdout.TrimEnd() }
            if ($stderr) { Write-Host $stderr.TrimEnd() }
        } else {
            $script:CommandIndex++
            $prefix = Join-Path $script:LogRoot ('{0:D2}-{1}' -f $script:CommandIndex, $Label)
            $outFile = [IO.File]::Open($prefix + '.stdout.log', [IO.FileMode]::CreateNew, [IO.FileAccess]::Write, [IO.FileShare]::Read)
            $errFile = [IO.File]::Open($prefix + '.stderr.log', [IO.FileMode]::CreateNew, [IO.FileAccess]::Write, [IO.FileShare]::Read)
            Write-Host ('完整输出：' + $prefix + '.*.log')
            [void]$child.Start()
            $outTask = $child.StandardOutput.BaseStream.CopyToAsync($outFile)
            $errTask = $child.StandardError.BaseStream.CopyToAsync($errFile)
            $child.WaitForExit()
            [void]$outTask.GetAwaiter().GetResult(); [void]$errTask.GetAwaiter().GetResult()
            $stdout = ''; $stderr = ''
        }
        $result = $child.ExitCode
        if ($result -ne 0) {
            $script:ExitCode = $result
            if (-not $Capture) {
                $outFile.Dispose(); $outFile = $null; $errFile.Dispose(); $errFile = $null
                Get-Content -LiteralPath ($prefix + '.stdout.log') -Encoding UTF8 -Tail 16 | ForEach-Object { Write-Host $_ }
                Get-Content -LiteralPath ($prefix + '.stderr.log') -Encoding UTF8 -Tail 16 | ForEach-Object { Write-Host $_ }
            }
            throw ($Label + '失败，退出码 ' + $result + '；未启动旧程序。请根据原始错误补齐已安装工具/离线缓存后重试。')
        }
        return $stdout.Trim()
    } finally {
        if ($outFile) { $outFile.Dispose() }; if ($errFile) { $errFile.Dispose() }; $child.Dispose()
    }
}

function Resolve-Tool([string]$Name) {
    $command = Get-Command $Name -CommandType Application -All -ErrorAction SilentlyContinue |
        Where-Object {
            $_.Source -and
            $_.Source -notmatch '[\\/]Microsoft[\\/]WindowsApps[\\/]' -and
            (Test-Path -LiteralPath $_.Source -PathType Leaf) -and
            ((Get-Item -LiteralPath $_.Source -Force).Length -gt 0)
        } |
        Select-Object -First 1
    if (-not $command) { throw ('缺少已安装工具 ' + $Name + '；请先按docs/building.md准备工具，本入口不会自动安装。') }
    return $command.Source
}

function Get-FileDigest([string]$Path) {
    $stream = [IO.File]::OpenRead($Path)
    $digest = [Security.Cryptography.SHA256]::Create()
    try { return [BitConverter]::ToString($digest.ComputeHash($stream)).Replace('-','') }
    finally { $digest.Dispose(); $stream.Dispose() }
}

try {
    $script:ProjectRoot = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..')).TrimEnd([IO.Path]::DirectorySeparatorChar)
    $script:TargetRoot = Join-Path $script:ProjectRoot 'target'
    if (-not $HubHome) { $HubHome = Join-Path $script:TargetRoot 'local-debug/home' }
    elseif (-not [IO.Path]::IsPathRooted($HubHome)) { $HubHome = Join-Path $script:ProjectRoot $HubHome }
    $script:DebugHome = Assert-IsolatedPath $HubHome
    if ((Test-Path -LiteralPath $script:DebugHome) -and -not (Test-Path -LiteralPath $script:DebugHome -PathType Container)) { throw 'HUB_HOME已存在但不是真实目录。' }
    $binaryRoot = Assert-IsolatedPath (Join-Path $script:TargetRoot 'c04-target')
    $cacheRoot = Assert-IsolatedPath (Join-Path $script:TargetRoot 'cargo-home')
    foreach ($protected in @($binaryRoot,$cacheRoot)) {
        if ($script:DebugHome -eq $protected -or $script:DebugHome.StartsWith($protected + '\', [StringComparison]::OrdinalIgnoreCase)) { throw 'HUB_HOME不能指向构建输出或Cargo依赖缓存。' }
    }
    $registryRoot = Assert-IsolatedPath (Join-Path $script:TargetRoot 'local-debug/launches')
    $binary = Join-Path $binaryRoot 'debug/hub-app.exe'
    $hub = Join-Path $binaryRoot 'debug/hub.exe'
    $hubd = Join-Path $binaryRoot 'debug/hubd.exe'
    foreach ($path in @($hub,$hubd,$binary)) { [void](Assert-IsolatedPath $path) }
    $hash = [Security.Cryptography.SHA256]::Create()
    try { $projectKey = [BitConverter]::ToString($hash.ComputeHash([Text.Encoding]::UTF8.GetBytes($script:ProjectRoot.ToLowerInvariant()))).Replace('-','') } finally { $hash.Dispose() }
    $guard = New-Object Threading.Mutex($false, ('HUB-Debug-' + $projectKey))
    try { $guardHeld = $guard.WaitOne(0) } catch [Threading.AbandonedMutexException] { $guardHeld = $true }
    if (-not $guardHeld) { throw '另一个本仓库Debug入口正在检查/构建/启动；请等待它结束，不会重复启动。' }
    Write-Host ('项目：' + $script:ProjectRoot)
    Write-Host ('HUB_HOME：' + $script:DebugHome + '（持久调试数据，重复启动保留）')
    Write-Host ('程序：' + $binary)
    if (Test-Path -LiteralPath $registryRoot) {
        foreach ($record in Get-ChildItem -LiteralPath $registryRoot -File -Filter '*.json') {
            $metadata = Get-Content -LiteralPath $record.FullName -Encoding UTF8 -Raw | ConvertFrom-Json
            if ($metadata.binary -ne $binary) { Write-Host ('忽略其它仓库路径的旧记录，不据此复用或停止进程：' + $record.FullName); continue }
            $recordHome = Assert-IsolatedPath $metadata.hubHome
            $running = Get-Process -Id $metadata.processId -ErrorAction SilentlyContinue
            if ($running) {
                if (-not $running.Path) { throw ('记录PID存活但无法核对程序路径，请人工核对，不重复启动：' + $record.FullName) }
                if ($running.Path -eq $binary -and $running.StartTime.ToUniversalTime().Ticks.ToString() -eq $metadata.startTimeUtcTicks) {
                    if ($CheckOnly) {
                        Write-Host ('检测到Debug实例正在运行，PID=' + $running.Id + '（CheckOnly模式不停止）。')
                        continue
                    }
                    Write-Host ('检测到旧版Debug实例正在运行（PID=' + $running.Id + '），正在自动结束旧实例...')
                    $stopSignal = Join-Path $recordHome 'run/stop'
                    if (Test-Path -LiteralPath (Join-Path $recordHome 'run/endpoint.json') -PathType Leaf) {
                        [IO.File]::WriteAllText($stopSignal, "quit`n", (New-Object Text.UTF8Encoding($false)))
                        Start-Sleep -Milliseconds 400
                    }
                    Stop-Process -Id $running.Id -Force -ErrorAction SilentlyContinue
                    try { [void]$running.WaitForExit(3000) } catch {}
                } else { Write-Host ('记录已陈旧/PID被复用，不会停止该进程：' + $record.FullName) }
            }
        }
    }
    if (-not $CheckOnly) {
        foreach ($staleProc in @(Get-Process -Name 'hub-app','hubd' -ErrorAction SilentlyContinue)) {
            if ($staleProc.Path -and ($staleProc.Path -eq $binary -or $staleProc.Path -eq $hubd)) {
                Write-Host ('清理残留同仓库Debug进程：' + $staleProc.ProcessName + ' (PID=' + $staleProc.Id + ')')
                Stop-Process -Id $staleProc.Id -Force -ErrorAction SilentlyContinue
                try { [void]$staleProc.WaitForExit(3000) } catch {}
            }
        }
    }
    $minimum = 4.0
    if ($env:HUB_BUILD_MIN_FREE_GIB) { $minimum = [Math]::Max(4.0, [double]::Parse($env:HUB_BUILD_MIN_FREE_GIB, [Globalization.CultureInfo]::InvariantCulture)) }
    $warning = [Math]::Max(8.0, $minimum)
    $nodeDir = Join-Path $script:TargetRoot '06-runtime-node2214/node-v22.14.0-win-x64'
    $script:ChildEnvironment = @{
        HUB_HOME=$script:DebugHome; CARGO_TARGET_DIR=$binaryRoot; CARGO_HOME=$cacheRoot; CARGO_INCREMENTAL='0';
        CARGO_PROFILE_DEV_DEBUG='1'; CARGO_PROFILE_TEST_DEBUG='0'; CARGO_NET_OFFLINE='true'; RUSTUP_AUTO_INSTALL='0';
        HUB_BUILD_MIN_FREE_GIB=$minimum.ToString([Globalization.CultureInfo]::InvariantCulture); HUB_BUILD_WARN_FREE_GIB=$warning.ToString([Globalization.CultureInfo]::InvariantCulture);
        TMP=(Join-Path $script:TargetRoot 'test-tmp'); TEMP=(Join-Path $script:TargetRoot 'test-tmp'); RUST_BACKTRACE='1';
        COREPACK_HOME=(Join-Path $script:TargetRoot '06-runtime-corepack'); COREPACK_ENABLE_NETWORK='0'; COREPACK_ENABLE_DOWNLOAD_PROMPT='0';
        npm_config_cache=(Join-Path $script:TargetRoot 'npm-cache'); npm_config_store_dir=(Join-Path $script:TargetRoot 'pnpm-store'); npm_config_offline='true';
        npm_config_userconfig=(Join-Path $script:TargetRoot 'local-debug/user.npmrc'); npm_config_globalconfig=(Join-Path $script:TargetRoot 'local-debug/global.npmrc');
        XDG_CACHE_HOME=(Join-Path $script:TargetRoot 'local-debug/cache'); XDG_CONFIG_HOME=(Join-Path $script:TargetRoot 'local-debug/config');
        PYTHONDONTWRITEBYTECODE='1'; PYTHONIOENCODING='utf-8'
    }
    foreach ($key in @('HUB_HOME','CARGO_TARGET_DIR','CARGO_HOME','TMP','TEMP','COREPACK_HOME','npm_config_cache','npm_config_store_dir','npm_config_userconfig','npm_config_globalconfig','XDG_CACHE_HOME','XDG_CONFIG_HOME')) { [void](Assert-IsolatedPath $script:ChildEnvironment[$key]) }
    $python = Resolve-Tool 'python.exe'
    [void](Invoke-Checked $python @('-I','-B',(Join-Path $script:ProjectRoot 'scripts/cargo.py'),'--check-space') 'space-check' -Capture)
    if ($NoBuild) {
        foreach ($path in @($hub,$hubd,$binary)) { if (-not (Test-Path -LiteralPath $path -PathType Leaf)) { throw ('缺少现有构建：' + $path + '；请去掉-NoBuild完成构建。') } }
        Write-Host '模式：现有构建（-NoBuild），不保证对应最新源码。'
    } else {
        $node = Join-Path $nodeDir 'node.exe'
        if (-not (Test-Path -LiteralPath $node -PathType Leaf)) { $node = Resolve-Tool 'node.exe'; $nodeDir = Split-Path -Parent $node }
        $nodeVersion = Invoke-Checked $node @('--version') 'node-version' -Capture
        if ($nodeVersion -ne 'v22.14.0') { throw ('需要已有Node22.14.0，实际：' + $nodeVersion) }
        $corepack = Join-Path $nodeDir 'node_modules/corepack/dist/corepack.js'
        if (-not (Test-Path -LiteralPath $corepack -PathType Leaf)) { throw '缺少现有Corepack JS入口；请准备Node22.14.0配套Corepack及target/06-runtime-corepack离线pnpm9.15.5缓存，不会下载。' }
        $script:ChildEnvironment['PATH'] = $nodeDir + [IO.Path]::PathSeparator + $env:PATH
        $pnpmVersion = Invoke-Checked $node @($corepack,'pnpm','--version') 'pnpm-version' -Capture
        if ($pnpmVersion -ne '9.15.5') { throw ('需要已有pnpm9.15.5，实际：' + $pnpmVersion) }
        if (-not (Test-Path -LiteralPath (Join-Path $script:ProjectRoot 'node_modules/.modules.yaml') -PathType Leaf)) { throw '缺少现有node_modules；请按仓库约定准备依赖/离线缓存，本入口不执行install。' }
        $cargo = Resolve-Tool 'cargo.exe'
        [void](Invoke-Checked $cargo @('--version') 'cargo-version' -Capture)
        if (-not (Get-Command 'link.exe' -CommandType Application -ErrorAction SilentlyContinue)) {
            $vcRoot = @(
                'C:\Program Files\Microsoft Visual Studio\2022\Community\VC',
                'C:\Program Files\Microsoft Visual Studio\2022\BuildTools\VC',
                'C:\Program Files\Microsoft Visual Studio\2022\Professional\VC',
                'C:\Program Files\Microsoft Visual Studio\2022\Enterprise\VC',
                'C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools\VC'
            ) | Where-Object { Test-Path -LiteralPath (Join-Path $_ 'Tools\MSVC') -PathType Container } | Select-Object -First 1
            $sdkRoot = 'C:\Program Files (x86)\Windows Kits\10'
            if ($vcRoot -and (Test-Path -LiteralPath (Join-Path $sdkRoot 'Lib') -PathType Container)) {
                $msvcDir = Get-ChildItem -LiteralPath (Join-Path $vcRoot 'Tools\MSVC') -Directory | Sort-Object Name -Descending | Select-Object -First 1
                $sdkVerDir = Get-ChildItem -LiteralPath (Join-Path $sdkRoot 'Lib') -Directory | Where-Object { Test-Path -LiteralPath (Join-Path $_.FullName 'ucrt\x64') } | Sort-Object Name -Descending | Select-Object -First 1
                if ($msvcDir -and $sdkVerDir) {
                    $sdkVer = $sdkVerDir.Name
                    $msvcBin = Join-Path $msvcDir.FullName 'bin\Hostx64\x64'
                    $sdkBin = Join-Path $sdkRoot ('bin\' + $sdkVer + '\x64')
                    $script:ChildEnvironment['VCINSTALLDIR'] = $vcRoot + '\'
                    $script:ChildEnvironment['VCToolsInstallDir'] = $msvcDir.FullName + '\'
                    $script:ChildEnvironment['WindowsSdkDir'] = $sdkRoot + '\'
                    $script:ChildEnvironment['WindowsSDKVersion'] = $sdkVer + '\'
                    $script:ChildEnvironment['PATH'] = ($msvcBin + [IO.Path]::PathSeparator + $sdkBin + [IO.Path]::PathSeparator + $script:ChildEnvironment['PATH'])
                    $script:ChildEnvironment['LIB'] = ((Join-Path $msvcDir.FullName 'lib\x64') + ';' + (Join-Path $sdkRoot ('Lib\' + $sdkVer + '\ucrt\x64')) + ';' + (Join-Path $sdkRoot ('Lib\' + $sdkVer + '\um\x64')))
                    $script:ChildEnvironment['INCLUDE'] = ((Join-Path $msvcDir.FullName 'include') + ';' + (Join-Path $sdkRoot ('Include\' + $sdkVer + '\ucrt')) + ';' + (Join-Path $sdkRoot ('Include\' + $sdkVer + '\um')) + ';' + (Join-Path $sdkRoot ('Include\' + $sdkVer + '\shared')) + ';' + (Join-Path $sdkRoot ('Include\' + $sdkVer + '\winrt')) + ';' + (Join-Path $sdkRoot ('Include\' + $sdkVer + '\cppwinrt')))
                }
            }
        }
        Write-Host '模式：先前端build，再定向构建默认hub/hubd/hub-shim与desktop hub-app；失败不启动旧exe。'
    }
    if ($CheckOnly) { Write-Host '检查通过；未构建、未启动、未创建调试home。'; exit 0 }
    foreach ($directory in @($script:DebugHome,$registryRoot,$script:ChildEnvironment.TEMP,$script:ChildEnvironment.CARGO_HOME,$script:ChildEnvironment.COREPACK_HOME,$script:ChildEnvironment.npm_config_cache,$script:ChildEnvironment.npm_config_store_dir)) {
        [void](Assert-IsolatedPath $directory)
        [void][IO.Directory]::CreateDirectory($directory)
    }
    $script:LogRoot = Assert-IsolatedPath (Join-Path $script:TargetRoot ('local-debug/logs/' + (Get-Date -Format 'yyyyMMdd-HHmmss-fff') + '-' + [Guid]::NewGuid().ToString('N')))
    [void][IO.Directory]::CreateDirectory($script:LogRoot)
    Write-Host ('本次日志：' + $script:LogRoot)
    if (-not $NoBuild) {
        [void](Invoke-Checked $node @($corepack,'pnpm','--filter','@hub/desktop-ui','build') 'frontend-build')
        [void](Invoke-Checked $python @('-I','-B',(Join-Path $script:ProjectRoot 'scripts/cargo.py'),'build','--locked','--offline','-j1','-p','hub-cli','--bin','hub','--bin','hubd','--bin','hub-shim') 'hub-hubd-build')
        [void](Invoke-Checked $python @('-I','-B',(Join-Path $script:ProjectRoot 'scripts/cargo.py'),'build','--locked','--offline','-j1','-p','hub-app','--features','desktop','--bin','hub-app') 'desktop-build')
    }
    # 先完成所有文件检查与哈希，避免在GUI启动后才发现缺少源文件/哈希工具。
    $sourceHashes = [ordered]@{}
    foreach ($name in @('Start-HUB-Debug.cmd','scripts/start-debug.ps1','Cargo.lock','Cargo.toml','crates/hub-app/src/lib.rs','crates/hub-cli/src/lib.rs','web/hub/src/App.tsx','web/hub/dist/index.html')) { $sourceHashes[$name] = Get-FileDigest (Join-Path $script:ProjectRoot $name) }
    foreach ($asset in Get-ChildItem -LiteralPath (Join-Path $script:ProjectRoot 'web/hub/dist/assets') -File) {
        if ($asset.Extension -in @('.js','.css')) { $sourceHashes['web/hub/dist/assets/' + $asset.Name] = Get-FileDigest $asset.FullName }
    }
    $binaryDigest = Get-FileDigest $binary
    $hubDigest = Get-FileDigest $hub
    $hubdDigest = Get-FileDigest $hubd
    $info = New-ChildInfo $binary @()
    # 主界面可见；只重定向控制台流，不隐藏Tauri窗口，不启CDP/DevTools。
    $info.CreateNoWindow = $true
    $application = New-Object Diagnostics.Process
    $application.StartInfo = $info
    $outStream = [IO.File]::Open((Join-Path $script:LogRoot 'app.stdout.log'),[IO.FileMode]::CreateNew,[IO.FileAccess]::Write,[IO.FileShare]::Read)
    $errStream = [IO.File]::Open((Join-Path $script:LogRoot 'app.stderr.log'),[IO.FileMode]::CreateNew,[IO.FileAccess]::Write,[IO.FileShare]::Read)
    # 需要持续持有流才能完整落日志；入口等待本实例界面退出，关闭窗口仅隐藏不会结束等待。
    try {
        [void]$application.Start()
        Write-Host ('本轮桌面Child已启动，PID=' + $application.Id)
        $outCopy = $application.StandardOutput.BaseStream.CopyToAsync($outStream)
        $errCopy = $application.StandardError.BaseStream.CopyToAsync($errStream)
        $metadata = [ordered]@{ version=1; binary=$binary; processId=$application.Id; startTimeUtcTicks=$application.StartTime.ToUniversalTime().Ticks.ToString(); hubHome=$script:DebugHome; logs=$script:LogRoot; launchedAt=(Get-Date).ToString('o'); mode=$(if ($NoBuild) {'existing-build'} else {'rebuilt'}) }
        $metadata['hubBinary'] = $hub; $metadata['hubdBinary'] = $hubd
        $metadata['cargoTargetDir'] = $binaryRoot; $metadata['cargoHome'] = $cacheRoot
        $metadata['buildContract'] = $(if ($NoBuild) {'未重建，现有产物features/profile不由本次启动证明'} else {'hub/hubd default；hub-app desktop；dev debug1/test debug0/incrementalfalse'})
        $metadata['binarySha256'] = $binaryDigest
        $metadata['hubSha256'] = $hubDigest
        $metadata['hubdSha256'] = $hubdDigest
        $metadata['sourceSha256'] = $sourceHashes
        $json = $metadata | ConvertTo-Json -Depth 5
        $encoding = New-Object Text.UTF8Encoding($false)
        [IO.File]::WriteAllText((Join-Path $script:LogRoot 'launch.json'),$json,$encoding)
        $homeHash = [Security.Cryptography.SHA256]::Create()
        try { $homeKey = [BitConverter]::ToString($homeHash.ComputeHash([Text.Encoding]::UTF8.GetBytes($script:DebugHome.ToLowerInvariant()))).Replace('-','') } finally { $homeHash.Dispose() }
        [IO.File]::WriteAllText((Join-Path $registryRoot ($homeKey + '.json')),$json,$encoding)
        Write-Host ('已启动真实Debug桌面，PID=' + $application.Id + '，时间=' + $metadata.launchedAt)
        Write-Host '关闭窗口只隐藏到托盘；托盘“打开 HUB”可恢复，托盘右键“退出”将直接退出 HUB 并停止本实例后台服务。'
        Write-Host '本控制台负责收集日志，请保留；不会以杀进程代替安全退出。'
        $guard.ReleaseMutex(); $guardHeld = $false
        $application.WaitForExit()
        [void]$outCopy.GetAwaiter().GetResult(); [void]$errCopy.GetAwaiter().GetResult()
        $script:ExitCode = $application.ExitCode
        Write-Host ('桌面已退出，退出码=' + $script:ExitCode + '；日志：' + $script:LogRoot)
        exit $script:ExitCode
    } finally { $outStream.Dispose(); $errStream.Dispose(); $application.Dispose() }
} catch {
    Write-Host ('HUB Debug启动失败：' + $_.Exception.Message) -ForegroundColor Red
    if ($script:LogRoot) { Write-Host ('日志：' + $script:LogRoot) }
    Write-Host '未清理或停止其他实例；请修正上述问题后重新运行。若PowerShell执行策略禁止脚本，请让环境管理员按本地策略处理；入口不会修改/绕过策略。'
    exit $script:ExitCode
} finally {
    if ($guardHeld) { $guard.ReleaseMutex() }; if ($guard) { $guard.Dispose() }
}
