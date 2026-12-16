function Get-AppVersion([string]$Binary) {
    if (-not (Test-Path -LiteralPath $Binary -PathType Leaf)) { return }
    $startInfo = [Diagnostics.ProcessStartInfo]::new($Binary, '--version')
    $startInfo.UseShellExecute = $false
    $startInfo.RedirectStandardOutput = $true
    $process = [Diagnostics.Process]::Start($startInfo)
    try {
        if (-not $process.WaitForExit(10000)) {
            $process.Kill()
            throw "Timed out reading the version of $Binary."
        }
        $result = $process.StandardOutput.ReadToEnd().Trim()
        if ($process.ExitCode -ne 0 -or $result -notmatch '^herdr-app (\d+\.\d+\.\d+)$') {
            throw "Unexpected version output from ${Binary}: $result (exit $($process.ExitCode))."
        }
        return [version]$Matches[1]
    } finally {
        $process.Dispose()
    }
}

function Get-BinaryHash([string]$Binary) {
    $stream = [IO.File]::OpenRead($Binary)
    try {
        $sha256 = [Security.Cryptography.SHA256]::Create()
        try { return [BitConverter]::ToString($sha256.ComputeHash($stream)) }
        finally { $sha256.Dispose() }
    } finally {
        $stream.Dispose()
    }
}

function Backup-CustomApp($destination, $installed, $installedHash) {
    $backupRoot = Join-Path $env:LOCALAPPDATA 'HerdrCursorBackup\custom'
    New-Item -ItemType Directory -Path $backupRoot -Force | Out-Null
    $backup = Join-Path $backupRoot "$installed-$(Get-Date -Format 'yyyyMMdd-HHmmss')-$([guid]::NewGuid().ToString('N').Substring(0, 8))"
    Copy-Item -LiteralPath $destination -Destination $backup -Recurse -Force
    if ((Get-BinaryHash (Join-Path $backup 'herdr-app.exe')) -ne $installedHash) {
        throw "Backup verification failed at $backup."
    }
    Write-Host "Previous installation backed up to $backup"
}
