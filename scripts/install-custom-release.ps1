[CmdletBinding(DefaultParameterSetName='Install')]
param(
    [Parameter(Mandatory, ParameterSetName='Check')][switch]$Check,
    [Parameter(ParameterSetName='Install')][switch]$Reinstall,
    [Parameter(ParameterSetName='Install')][version]$ExpectedVersion
)
$ErrorActionPreference = 'Stop'
. "$PSScriptRoot\custom-windows-common.ps1"
. "$PSScriptRoot\install-windows.ps1"
$repo = 'ImmersiveSnow/herdr-app'
$name = 'herdr-custom-windows-x64.zip'
$destination = Join-Path $env:LOCALAPPDATA 'Programs\herdr-app'
$exe = Join-Path $destination 'herdr-app.exe'
$installed = Get-AppVersion $exe
if (!$installed) { throw "No app found at $exe" }
$manifest = Invoke-RestMethod "https://github.com/$repo/releases/latest/download/herdr-custom-windows-x64.json" -TimeoutSec 20
if ($manifest.version -cnotmatch '^[0-9]+\.[0-9]+\.[0-9]+$' -or $manifest.sha256 -cnotmatch '^[0-9a-f]{64}$') {
    throw 'Invalid custom Windows release manifest.'
}
$version = [version]$manifest.version
$tag = "custom-windows-v$version"
$url = "https://github.com/$repo/releases/download/$tag/$name"
Write-Host "Custom release: v$version. Installed: $installed."
if ($Check) { return }
if ($ExpectedVersion -and $version -ne $ExpectedVersion) { throw 'Release changed. Check again before installing.' }
if ($version -lt $installed) { throw 'Refusing to downgrade.' }
if ($version -eq $installed -and !$Reinstall) { return }

$sid = [Security.Principal.WindowsIdentity]::GetCurrent().User.Value
$mutex = [Threading.Mutex]::new($false, "Local\HerdrCustomWindows-$sid")
$held = $false
$temp = Join-Path ([IO.Path]::GetTempPath()) "herdr-update-$([guid]::NewGuid().ToString('N'))"
try {
    try { $held = $mutex.WaitOne(0) } catch [Threading.AbandonedMutexException] { $held = $true }
    if (!$held) { throw 'Another update is running.' }
    if ((Get-AppVersion $exe) -ne $installed) { throw 'Installation changed. Check again.' }
    $previous = Get-BinaryHash $exe
    New-Item $temp -ItemType Directory | Out-Null
    $zip = Join-Path $temp $name
    Write-Host "Downloading $tag from $repo ..."
    $ProgressPreference = 'SilentlyContinue'
    Invoke-WebRequest -UseBasicParsing -Uri $url -OutFile $zip -TimeoutSec 300
    if ((Get-BinaryHash $zip).Replace('-', '') -ne $manifest.sha256) { throw 'Downloaded ZIP failed SHA-256 verification.' }
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    $archive = [IO.Compression.ZipFile]::OpenRead($zip)
    try {
        $files = @('herdr-app.exe','herdr-app.svg','LICENSE','THIRD-PARTY-NOTICES')
        if ($archive.Entries.Count -ne $files.Count) { throw 'Unexpected package contents.' }
        foreach ($file in $files) {
            $entry = $archive.GetEntry($file)
            if (!$entry -or $entry.Length -le 0 -or $entry.Length -gt 512MB) { throw "Invalid file: $file" }
            [IO.Compression.ZipFileExtensions]::ExtractToFile($entry, (Join-Path $temp $file))
        }
    } finally { $archive.Dispose() }
    $binary = Join-Path $temp 'herdr-app.exe'
    if ((Get-AppVersion $binary) -ne $version) { throw 'Unexpected binary version.' }
    if ((Get-BinaryHash $exe) -ne $previous) { throw 'Installed executable changed.' }
    foreach ($suffix in @('.new','.new.json','.download')) {
        if (Test-Path -LiteralPath "$destination$suffix") { throw 'An official update is staged.' }
    }
    Backup-CustomApp $destination $installed $previous
    Install-HerdrAppFiles $binary "$temp\herdr-app.svg" $destination -AdditionalFiles @("$temp\LICENSE", "$temp\THIRD-PARTY-NOTICES")
    Write-Host "Installed $tag. Quit and reopen Herdr App when convenient."
} finally {
    if ($held) { $mutex.ReleaseMutex() }
    $mutex.Dispose()
    if (Test-Path -LiteralPath $temp) { Remove-Item -LiteralPath $temp -Recurse -Force }
}
