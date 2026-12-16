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
$releases = Invoke-RestMethod "https://api.github.com/repos/$repo/releases?per_page=100" -TimeoutSec 20
$release = $releases | Where-Object {
    !$_.draft -and !$_.prerelease -and $_.tag_name -cmatch '^custom-windows-v[0-9]+\.[0-9]+\.[0-9]+$'
} | Sort-Object { [version]($_.tag_name.Substring(16)) } -Descending | Select-Object -First 1
if (!$release) { throw 'No published custom Windows release on the fork yet.' }
$tag = $release.tag_name
$version = [version]$tag.Substring(16)
$assets = @($release.assets | Where-Object { $_.name -ceq $name -and $_.state -eq 'uploaded' })
$url = "https://github.com/$repo/releases/download/$tag/$name"
if ($assets.Count -ne 1 -or $assets[0].browser_download_url -cne $url -or $assets[0].digest -cnotmatch '^sha256:[0-9a-f]{64}$') {
    throw 'Missing or invalid GitHub release asset or SHA-256.'
}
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
    if ((Get-BinaryHash $zip).Replace('-', '') -ne $assets[0].digest.Substring(7)) { throw 'Downloaded ZIP failed SHA-256 verification.' }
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
