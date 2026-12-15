[CmdletBinding(DefaultParameterSetName = 'Update')]
param(
    [Parameter(Mandatory, ParameterSetName = 'Check')][switch]$Check,
    [Parameter(Mandatory, ParameterSetName = 'Build')][switch]$BuildOnly,
    [Parameter(ParameterSetName = 'Update')][switch]$Rebuild
)

$ErrorActionPreference = 'Stop'
if ($env:OS -ne 'Windows_NT') { throw 'This updater requires Windows.' }

function Invoke-Checked([string]$Program, [string[]]$Arguments) {
    & $Program @Arguments
    if ($LASTEXITCODE -ne 0) {
        throw "$Program $($Arguments -join ' ') failed (exit $LASTEXITCODE)."
    }
}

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

$root = Split-Path $PSScriptRoot -Parent
$destination = Join-Path $env:LOCALAPPDATA 'Programs\herdr-app'
$installedBinary = Join-Path $destination 'herdr-app.exe'
$target = Join-Path $root 'target\custom-windows'
$branch = 'custom/windows'
$worktree = $null
$lockHeld = $false
$userSid = [Security.Principal.WindowsIdentity]::GetCurrent().User.Value
$mutex = [Threading.Mutex]::new($false, "Local\HerdrCustomWindows-$userSid")
. "$PSScriptRoot\install-windows.ps1"

Push-Location $root
try {
    try { $lockHeld = $mutex.WaitOne(0) }
    catch [Threading.AbandonedMutexException] { $lockHeld = $true }
    if (-not $lockHeld) { throw 'A Herdr custom update is already running.' }

    $release = Invoke-RestMethod 'https://releases.herdr.dev/app/latest.json' -TimeoutSec 30
    if ($release.version -notmatch '^\d+\.\d+\.\d+$' -or -not $release.targets.'windows-x86_64') {
        throw 'The official release feed did not return a stable Windows x64 release.'
    }
    $version = [version]$release.version
    $tag = "v$version"
    $installed = Get-AppVersion $installedBinary
    Write-Host "Official stable: $tag. Installed: $installed."
    if ($Check) { return }

    if ((Invoke-Checked git @('branch', '--show-current')) -ne $branch) {
        throw "Switch to $branch before running the updater."
    }
    if (Invoke-Checked git @('status', '--porcelain', '--ignore-submodules=none')) {
        throw 'Commit or stash local changes before updating.'
    }
    if (-not $BuildOnly) {
        if (-not $installed) { throw "Herdr must already be installed at $destination." }
        if ($installed -gt $version) { throw "Installed Herdr is newer than $tag. Refusing to downgrade." }
        foreach ($suffix in @('.new', '.new.json', '.download')) {
            if (Test-Path -LiteralPath "$destination$suffix") { throw "An official update is staged at $destination$suffix." }
        }
    }

    $start = Invoke-Checked git @('rev-parse', 'HEAD')
    $releaseRef = "refs/herdr-custom/upstream/$tag"
    Invoke-Checked git @('fetch', '--no-tags', 'upstream', "refs/tags/${tag}:$releaseRef")
    $upstreamCommit = Invoke-Checked git @('rev-parse', "${releaseRef}^{commit}")
    & git merge-base --is-ancestor $upstreamCommit $start
    $ancestorStatus = $LASTEXITCODE
    if ($ancestorStatus -gt 1) { throw 'Could not check official release ancestry.' }
    if ($ancestorStatus -eq 0 -and $installed -eq $version -and -not ($BuildOnly -or $Rebuild)) {
        Write-Host "The custom branch and installed app are already on $tag."
        return
    }

    $installedHash = if (-not $BuildOnly) { Get-BinaryHash $installedBinary }
    Write-Host "Building $tag from upstream commit $upstreamCommit."
    New-Item -ItemType Directory -Path $target -Force | Out-Null
    $worktree = Join-Path $target "src-$([guid]::NewGuid().ToString('N').Substring(0, 8))"
    $gitOptions = @('-c', 'core.autocrlf=false', '-c', 'core.longpaths=true')
    Invoke-Checked git ($gitOptions + @('worktree', 'add', '--detach', $worktree, $start))
    $localGhostty = Join-Path $root 'vendor\ghostty'
    $buildEnvironment = & git config --get herdr-custom.buildEnvironment
    if ($LASTEXITCODE -gt 1) { throw 'Could not read herdr-custom.buildEnvironment.' }

    Push-Location $worktree
    try {
        Invoke-Checked git ($gitOptions + @('merge', '--no-edit', $upstreamCommit))
        $candidate = Invoke-Checked git @('rev-parse', 'HEAD')
        $ghostty = Join-Path $worktree 'vendor\ghostty'
        if (Test-Path -LiteralPath (Join-Path $localGhostty '.git')) {
            # Borrow objects only if the local submodule already has the required commit.
            $requiredGhostty = Invoke-Checked git @('rev-parse', 'HEAD:vendor/ghostty')
            $currentGhostty = Invoke-Checked git @('-C', $localGhostty, 'rev-parse', 'HEAD')
            if ($requiredGhostty -eq $currentGhostty) {
                Invoke-Checked git ($gitOptions + @('clone', '--local', '--no-checkout', $localGhostty, $ghostty))
                Invoke-Checked git ($gitOptions + @('-C', $ghostty, 'switch', '--detach', $requiredGhostty))
                Invoke-Checked git @('submodule', 'absorbgitdirs', 'vendor/ghostty')
            }
        }
        Invoke-Checked git ($gitOptions + @('submodule', 'update', '--init', '--depth', '1'))
        & {
            if ($buildEnvironment) { . $buildEnvironment }
            $releaseFlag = $env:HERDR_APP_RELEASE
            try {
                Remove-Item Env:HERDR_APP_RELEASE -ErrorAction SilentlyContinue
                Invoke-Checked bun @('test', 'scripts/settings.test.ts')
                # GPUI's layout selectors require debug assertions, as in upstream CI.
                $testArgs = @('test', '--locked', '-p', 'herdr-app', '--bins', '--target-dir', $target,
                    '--config', 'profile.dev.debug=0', '--config', "profile.dev.package.'*'.opt-level=0",
                    '--config', 'profile.dev.package.herdr-shell.opt-level=0')
                foreach ($test in Get-ChildItem 'tests\*.rs' -Exclude 'shot_pixels.rs') {
                    $testArgs += @('--test', $test.BaseName)
                }
                Invoke-Checked cargo $testArgs
                Invoke-Checked cargo @('build', '--locked', '--release', '-p', 'herdr-app', '--target-dir', $target)
            } finally {
                $env:HERDR_APP_RELEASE = $releaseFlag
            }
        }
        $binary = Join-Path $target 'release\herdr-app.exe'
        if ((Get-AppVersion $binary) -ne $version) { throw "Built binary does not match release $tag." }
        if ($BuildOnly) {
            Write-Host "Tested $tag ($candidate). Build: $binary"
            return
        }
    } finally {
        Pop-Location
    }

    if ((Invoke-Checked git @('branch', '--show-current')) -ne $branch -or
        (Invoke-Checked git @('rev-parse', 'HEAD')) -ne $start -or
        (Invoke-Checked git @('status', '--porcelain', '--ignore-submodules=none'))) {
        throw 'The source worktree changed during the build. Run the updater again from a clean custom branch.'
    }
    if ((Get-BinaryHash $installedBinary) -ne $installedHash) { throw 'The installed binary changed during the build.' }
    foreach ($suffix in @('.new', '.new.json', '.download')) {
        if (Test-Path -LiteralPath "$destination$suffix") { throw "An official update is staged at $destination$suffix." }
    }

    $backupRoot = Join-Path $env:LOCALAPPDATA 'HerdrCursorBackup\custom'
    New-Item -ItemType Directory -Path $backupRoot -Force | Out-Null
    $backup = Join-Path $backupRoot "$installed-$(Get-Date -Format 'yyyyMMdd-HHmmss')-$([guid]::NewGuid().ToString('N').Substring(0, 8))"
    Copy-Item -LiteralPath $destination -Destination $backup -Recurse -Force
    if ((Get-BinaryHash (Join-Path $backup 'herdr-app.exe')) -ne $installedHash) {
        throw "Backup verification failed at $backup."
    }
    Write-Host "Previous installation backed up to $backup"

    $ghosttyToSwitch = $null
    if ($candidate -ne $start -and (Test-Path -LiteralPath (Join-Path $localGhostty '.git'))) {
        $newGhostty = Invoke-Checked git @('rev-parse', "${candidate}:vendor/ghostty")
        $oldGhostty = Invoke-Checked git @('rev-parse', "${start}:vendor/ghostty")
        if ($newGhostty -ne $oldGhostty) {
            Invoke-Checked git @('-C', $localGhostty, 'fetch', '--depth', '1', $ghostty, $newGhostty)
            $ghosttyToSwitch = $newGhostty
        }
    }
    Invoke-Checked git ($gitOptions + @('merge', '--ff-only', $candidate))
    if ($ghosttyToSwitch) {
        Invoke-Checked git ($gitOptions + @('-C', $localGhostty, 'switch', '--detach', $ghosttyToSwitch))
    }
    Install-HerdrAppFiles $binary (Join-Path $worktree 'assets\icons\herdr-ui-icon-clean.svg') $destination `
        -AdditionalFiles @((Join-Path $worktree 'LICENSE'), (Join-Path $worktree 'THIRD-PARTY-NOTICES'))
    Write-Host "Installed custom Herdr $tag. Quit and reopen the desktop app when convenient."
} finally {
    if ($worktree -and (Test-Path -LiteralPath $worktree)) {
        & git -c core.longpaths=true worktree remove --force $worktree
        if ($LASTEXITCODE -ne 0) { Write-Warning "Temporary worktree remains at $worktree" }
    }
    Pop-Location
    if ($lockHeld) { $mutex.ReleaseMutex() }
    $mutex.Dispose()
}
