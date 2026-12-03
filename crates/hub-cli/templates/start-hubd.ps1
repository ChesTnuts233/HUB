# Windows 标准句柄带继承标记时，ShellExecute 避免把 CLI 的 JSON 管道传给后台 daemon。
$ErrorActionPreference = 'Stop'
$ownedProcess = $null
try {
    $ownedProcess = Start-Process -FilePath '{{executable}}' -WindowStyle Hidden -PassThru
    $deadline = [DateTime]::UtcNow.AddSeconds(8)
    while ([DateTime]::UtcNow -lt $deadline) {
        if ($ownedProcess.HasExited) { throw ('hubd exited: ' + $ownedProcess.ExitCode) }
        if (Test-Path -LiteralPath '{{endpoint}}') {
            $endpoint = Get-Content -LiteralPath '{{endpoint}}' -Raw | ConvertFrom-Json
            if ($endpoint.process_id -eq $ownedProcess.Id) { exit 0 }
        }
        Start-Sleep -Milliseconds 25
    }
    throw 'hubd endpoint timeout'
} catch {
    if ($null -ne $ownedProcess -and -not $ownedProcess.HasExited) {
        $ownedProcess.Kill()
        $ownedProcess.WaitForExit(3000) | Out-Null
    }
    [Console]::Error.WriteLine($_.Exception.Message)
    exit 1
}

