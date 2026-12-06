# Windows 个人版卸载脚本：停止已安装 HUB 实例、移除程序文件与开始菜单/注册表入口，默认保留 ~/.hub 用户数据。
[CmdletBinding()]
param(
    [string]$InstallDir = (Join-Path $env:LOCALAPPDATA 'Programs\HUB'),
    [string]$HubHome = (Join-Path $env:USERPROFILE '.hub'),
    [switch]$PurgeUserData
)
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
if ($env:PATHEXT -notmatch '(?i)(^|;)\.EXE(;|$)') {
    $env:PATHEXT = '.COM;.EXE;.BAT;.CMD;' + $env:PATHEXT
}

$fullInstall = [IO.Path]::GetFullPath($InstallDir).TrimEnd('\')
$fullHome = [IO.Path]::GetFullPath($HubHome).TrimEnd('\')

Write-Host "正在检查并停止已安装的旧版 HUB 进程（$fullInstall）..."
$stopFile = Join-Path $fullHome 'run\stop'
if (Test-Path -LiteralPath (Join-Path $fullHome 'run\endpoint.json') -PathType Leaf) {
    try {
        [IO.File]::WriteAllText($stopFile, "quit`n", [Text.UTF8Encoding]::new($false))
        Start-Sleep -Milliseconds 500
    } catch {}
}

foreach ($proc in @(Get-Process -Name 'hub-app','hubd','hub','hub-shim' -ErrorAction SilentlyContinue)) {
    try {
        if ($proc.Path -and $proc.Path.StartsWith($fullInstall + '\', [StringComparison]::OrdinalIgnoreCase)) {
            Write-Host "  结束进程：$($proc.ProcessName) (PID=$($proc.Id))"
            Stop-Process -Id $proc.Id -Force -ErrorAction SilentlyContinue
            try { [void]$proc.WaitForExit(3000) } catch {}
        }
    } catch {}
}

foreach ($lockName in @('run\endpoint.json', 'run\hubd.lock', 'run\stop')) {
    $lockPath = Join-Path $fullHome $lockName
    if (Test-Path -LiteralPath $lockPath -PathType Leaf) {
        Remove-Item -LiteralPath $lockPath -Force -ErrorAction SilentlyContinue
    }
}

$startMenuShortcut = Join-Path $env:APPDATA 'Microsoft\Windows\Start Menu\Programs\HUB.lnk'
if (Test-Path -LiteralPath $startMenuShortcut -PathType Leaf) {
    Remove-Item -LiteralPath $startMenuShortcut -Force
    Write-Host "已移除开始菜单快捷方式：$startMenuShortcut"
}

$uninstallReg = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\org.makehub.desktop'
if (Test-Path -LiteralPath $uninstallReg) {
    Remove-Item -LiteralPath $uninstallReg -Recurse -Force
    Write-Host "已移除应用卸载注册表项：$uninstallReg"
}

$userPath = [Environment]::GetEnvironmentVariable('Path', 'User')
if ($userPath) {
    $binPath = Join-Path $fullHome 'bin'
    $filtered = @(
        ($userPath -split ';') | Where-Object {
            $_ -and
            ([IO.Path]::GetFullPath($_.TrimEnd('\')) -ne $fullInstall) -and
            ((-not $PurgeUserData) -or ([IO.Path]::GetFullPath($_.TrimEnd('\')) -ne $binPath))
        }
    )
    $updatedPath = ($filtered -join ';')
    if ($updatedPath -ne $userPath) {
        [Environment]::SetEnvironmentVariable('Path', $updatedPath, 'User')
        Write-Host "已从用户 PATH 移除：$fullInstall"
    }
}

if (Test-Path -LiteralPath $fullInstall -PathType Container) {
    Remove-Item -LiteralPath $fullInstall -Recurse -Force
    Write-Host "已卸载程序目录：$fullInstall"
} else {
    Write-Host "程序目录不存在，跳过删除：$fullInstall"
}

if ($PurgeUserData -and (Test-Path -LiteralPath $fullHome -PathType Container)) {
    Remove-Item -LiteralPath $fullHome -Recurse -Force
    Write-Host "已清理用户数据目录：$fullHome"
} else {
    Write-Host "已保留用户数据目录：$fullHome"
}
