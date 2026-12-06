# Windows 个人版安装脚本：卸载旧版程序文件、将最新 Release 构建安装至 %LOCALAPPDATA%\Programs\HUB 并刷新系统图标缓存。
[CmdletBinding()]
param(
    [string]$InstallDir = (Join-Path $env:LOCALAPPDATA 'Programs\HUB'),
    [string]$HubHome = (Join-Path $env:USERPROFILE '.hub'),
    [switch]$NoBuild
)
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
if ($env:PATHEXT -notmatch '(?i)(^|;)\.EXE(;|$)') {
    $env:PATHEXT = '.COM;.EXE;.BAT;.CMD;' + $env:PATHEXT
}

$projectRoot = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..')).TrimEnd('\')
$targetRoot = Join-Path $projectRoot 'target'
$binaryRoot = Join-Path $targetRoot 'c04-target'
$releaseDir = Join-Path $binaryRoot 'release'

& (Join-Path $PSScriptRoot 'uninstall-windows.ps1') -InstallDir $InstallDir -HubHome $HubHome

if (-not $NoBuild) {
    $nodeDir = Join-Path $targetRoot '06-runtime-node2214\node-v22.14.0-win-x64'
    $node = Join-Path $nodeDir 'node.exe'
    if (-not (Test-Path -LiteralPath $node -PathType Leaf)) {
        $node = (Get-Command 'node.exe' -CommandType Application | Select-Object -First 1).Source
        $nodeDir = Split-Path -Parent $node
    }
    $corepack = Join-Path $nodeDir 'node_modules\corepack\dist\corepack.js'
    $env:COREPACK_HOME = Join-Path $targetRoot '06-runtime-corepack'
    $env:PATH = $nodeDir + ';' + $env:PATH

    Write-Host "正在构建前端 @hub/desktop-ui..."
    Push-Location $projectRoot
    try {
        & $node $corepack pnpm --filter @hub/desktop-ui build
        if ($LASTEXITCODE -ne 0) { throw "前端构建失败（exit=$LASTEXITCODE）" }
    } finally {
        Pop-Location
    }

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
                $env:VCINSTALLDIR = $vcRoot + '\'
                $env:VCToolsInstallDir = $msvcDir.FullName + '\'
                $env:WindowsSdkDir = $sdkRoot + '\'
                $env:WindowsSDKVersion = $sdkVer + '\'
                $env:PATH = (Join-Path $msvcDir.FullName 'bin\Hostx64\x64') + ';' + (Join-Path $sdkRoot ('bin\' + $sdkVer + '\x64')) + ';' + $env:PATH
                $env:LIB = (Join-Path $msvcDir.FullName 'lib\x64') + ';' + (Join-Path $sdkRoot ('Lib\' + $sdkVer + '\ucrt\x64')) + ';' + (Join-Path $sdkRoot ('Lib\' + $sdkVer + '\um\x64'))
                $env:INCLUDE = (Join-Path $msvcDir.FullName 'include') + ';' + (Join-Path $sdkRoot ('Include\' + $sdkVer + '\ucrt')) + ';' + (Join-Path $sdkRoot ('Include\' + $sdkVer + '\um')) + ';' + (Join-Path $sdkRoot ('Include\' + $sdkVer + '\shared')) + ';' + (Join-Path $sdkRoot ('Include\' + $sdkVer + '\winrt')) + ';' + (Join-Path $sdkRoot ('Include\' + $sdkVer + '\cppwinrt'))
            }
        }
    }

    $cargo = 'C:\Users\32867\.cargo\bin\cargo.exe'
    if (-not (Test-Path -LiteralPath $cargo -PathType Leaf)) {
        $cargo = (Get-Command 'cargo.exe' -CommandType Application | Select-Object -First 1).Source
    }
    $env:CARGO_HOME = Join-Path $targetRoot 'cargo-home'
    $env:CARGO_TARGET_DIR = $binaryRoot
    $env:CARGO_NET_OFFLINE = 'true'

    Push-Location $projectRoot
    try {
        Write-Host "正在编译 Release 版 hub / hubd / hub-shim..."
        & $cargo build --release --locked --offline -p hub-cli --bin hub --bin hubd --bin hub-shim
        if ($LASTEXITCODE -ne 0) { throw "hub-cli Release 编译失败（exit=$LASTEXITCODE）" }

        Write-Host "正在编译 Release 版 hub-app（正式蓝色中转图标）..."
        & $cargo build --release --locked --offline -p hub-app --features desktop --bin hub-app
        if ($LASTEXITCODE -ne 0) { throw "hub-app Release 编译失败（exit=$LASTEXITCODE）" }
    } finally {
        Pop-Location
    }
}

$requiredBins = @('hub.exe', 'hubd.exe', 'hub-shim.exe', 'hub-app.exe')
foreach ($bin in $requiredBins) {
    $src = Join-Path $releaseDir $bin
    if (-not (Test-Path -LiteralPath $src -PathType Leaf)) {
        throw "缺少 Release 产物：$src"
    }
}

$fullInstall = [IO.Path]::GetFullPath($InstallDir).TrimEnd('\')
$fullHome = [IO.Path]::GetFullPath($HubHome).TrimEnd('\')
$shimBinDir = Join-Path $fullHome 'bin'

New-Item -ItemType Directory -Path $fullInstall -Force | Out-Null
New-Item -ItemType Directory -Path $shimBinDir -Force | Out-Null

foreach ($bin in $requiredBins) {
    Copy-Item -LiteralPath (Join-Path $releaseDir $bin) -Destination (Join-Path $fullInstall $bin) -Force
}
Copy-Item -LiteralPath (Join-Path $projectRoot 'crates\hub-app\icons\icon.ico') -Destination (Join-Path $fullInstall 'icon.ico') -Force
Copy-Item -LiteralPath (Join-Path $PSScriptRoot 'uninstall-windows.ps1') -Destination (Join-Path $fullInstall 'uninstall.ps1') -Force

# 将安装目录与 ~/.hub/bin 幂等加入用户 PATH
$userPath = [Environment]::GetEnvironmentVariable('Path', 'User')
$parts = @()
if ($userPath) { $parts = @($userPath -split ';' | Where-Object { $_ }) }
foreach ($entry in @($fullInstall, $shimBinDir)) {
    $exists = $parts | Where-Object { [IO.Path]::GetFullPath($_.TrimEnd('\')) -eq $entry }
    if (-not $exists) {
        $parts += $entry
    }
}
[Environment]::SetEnvironmentVariable('Path', ($parts -join ';'), 'User')

# 创建开始菜单快捷方式
$startMenuShortcut = Join-Path $env:APPDATA 'Microsoft\Windows\Start Menu\Programs\HUB.lnk'
$wsh = New-Object -ComObject WScript.Shell
$sc = $wsh.CreateShortcut($startMenuShortcut)
$sc.TargetPath = Join-Path $fullInstall 'hub-app.exe'
$sc.WorkingDirectory = $fullInstall
$sc.Description = 'HUB 工具链中转控制台'
$sc.IconLocation = (Join-Path $fullInstall 'hub-app.exe') + ',0'
$sc.Save()

# 注册 Windows「已安装的应用」卸载入口
$uninstallReg = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\org.makehub.desktop'
New-Item -Path $uninstallReg -Force | Out-Null
$totalBytes = (Get-ChildItem -LiteralPath $fullInstall -File | Measure-Object -Property Length -Sum).Sum
Set-ItemProperty -LiteralPath $uninstallReg -Name 'DisplayName' -Value 'HUB'
Set-ItemProperty -LiteralPath $uninstallReg -Name 'DisplayVersion' -Value '0.1.0'
Set-ItemProperty -LiteralPath $uninstallReg -Name 'Publisher' -Value 'MakeHub'
Set-ItemProperty -LiteralPath $uninstallReg -Name 'InstallLocation' -Value $fullInstall
Set-ItemProperty -LiteralPath $uninstallReg -Name 'DisplayIcon' -Value ((Join-Path $fullInstall 'hub-app.exe') + ',0')
Set-ItemProperty -LiteralPath $uninstallReg -Name 'UninstallString' -Value ('powershell.exe -NoProfile -ExecutionPolicy Bypass -File "' + (Join-Path $fullInstall 'uninstall.ps1') + '"')
Set-ItemProperty -LiteralPath $uninstallReg -Name 'NoModify' -Type DWord -Value 1
Set-ItemProperty -LiteralPath $uninstallReg -Name 'NoRepair' -Type DWord -Value 1
Set-ItemProperty -LiteralPath $uninstallReg -Name 'EstimatedSize' -Type DWord -Value ([int][Math]::Ceiling($totalBytes / 1024.0))

# 通知 Windows Shell 刷新开始菜单与任务栏图标缓存
try {
    Add-Type -Namespace Win32 -Name ShellNotify -MemberDefinition '[System.Runtime.InteropServices.DllImport("shell32.dll")] public static extern void SHChangeNotify(int wEventId, uint uFlags, System.IntPtr dwItem1, System.IntPtr dwItem2);' -ErrorAction SilentlyContinue
    [Win32.ShellNotify]::SHChangeNotify(0x08000000, 0x0000, [IntPtr]::Zero, [IntPtr]::Zero)
} catch {}
try {
    & "$env:SystemRoot\System32\ie4uinit.exe" -show
} catch {}

Write-Host "HUB 0.1.0 安装完成："
Write-Host "  安装目录：$fullInstall"
Write-Host "  开始菜单：$startMenuShortcut"
Write-Host "  用户数据：$fullHome"
