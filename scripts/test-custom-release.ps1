param([Parameter(Mandatory)][string]$Binary)
$ErrorActionPreference = 'Stop'
. "$PSScriptRoot\custom-windows-common.ps1"
$Binary = (Resolve-Path -LiteralPath $Binary).Path
$v = Get-AppVersion $Binary
if (!$v) { throw 'Expected a built Herdr executable.' }
$original = $env:LOCALAPPDATA
$sandbox = Join-Path ([IO.Path]::GetTempPath()) "herdr-release-test-$([guid]::NewGuid().ToString('N'))"
$client = "$PSScriptRoot\install-custom-release.ps1"
function Invoke-RestMethod {
    [pscustomobject]@{tag_name='v99.0.0'}
    [pscustomobject]@{tag_name="custom-windows-v$v"; assets=@([pscustomobject]@{
        name='herdr-custom-windows-x64.zip'; state='uploaded'; digest="sha256:$($mock.hash)"
        browser_download_url="https://github.com/ImmersiveSnow/herdr-app/releases/download/custom-windows-v$v/herdr-custom-windows-x64.zip"
    })}
}
function Invoke-WebRequest($Uri, $OutFile, $TimeoutSec, [switch]$UseBasicParsing) {
    $mock.downloads++
    Copy-Item -LiteralPath $fixture -Destination $OutFile
}
try {
    $env:LOCALAPPDATA = $sandbox
    $app = "$sandbox\Programs\herdr-app"
    $pkg = "$sandbox\pkg"
    $fixture = "$sandbox\asset.zip"
    New-Item -ItemType Directory -Path $app,$pkg -Force | Out-Null
    Copy-Item $Binary "$app\herdr-app.exe"
    Copy-Item $Binary "$pkg\herdr-app.exe"
    Set-Content "$app\old.txt" 'old'
    foreach ($f in 'herdr-app.svg','LICENSE','THIRD-PARTY-NOTICES') { Set-Content "$pkg\$f" 'fixture' }
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    [IO.Compression.ZipFile]::CreateFromDirectory($pkg,$fixture)
    $mock = @{ downloads = 0; hash = '0' * 64 }
    & $client -Check
    & $client
    if ($mock.downloads) { throw 'Check or same version downloaded an asset.' }
    try { & $client -Reinstall; throw 'Bad ZIP digest accepted.' }
    catch { if ($_ -notlike '*failed SHA-256 verification*') { throw } }
    if (!(Test-Path "$app\old.txt")) { throw 'Installation changed after a failed check.' }
    $mock.hash = (Get-BinaryHash $fixture).Replace('-','').ToLowerInvariant()
    & $client -Reinstall -ExpectedVersion $v
    if ((Test-Path "$app\old.txt") -or !(Test-Path "$app\LICENSE") -or !(Test-Path "$sandbox\HerdrCursorBackup\custom\*\old.txt")) { throw 'Installation or backup failed.' }
    Write-Host 'Isolated release checks passed.'
} finally {
    $env:LOCALAPPDATA = $original
    if (Test-Path $sandbox) { Remove-Item -LiteralPath $sandbox -Recurse -Force }
}
