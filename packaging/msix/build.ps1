# Build Download Fast for the Microsoft Store: dist\DownloadFast-<version>-x64.msix (unsigned).
#   powershell -ExecutionPolicy Bypass -File packaging\msix\build.ps1
# Needs: Rust with the MSVC build tools (run from a Developer PowerShell, or after vcvars64.bat)
# and the Windows 10/11 SDK (for makeappx.exe).
# The Store signs the package on submission, so nothing is signed here.
# -AllowPlaceholders builds even while AppxManifest.xml still has the TODO identity values
# (for a local check only: Partner Center rejects such a package).
param([switch]$AllowPlaceholders)
$ErrorActionPreference = 'Stop'
$root = Resolve-Path "$PSScriptRoot\..\.."
Set-Location $root

$version = (Select-String -Path Cargo.toml -Pattern '^version = "(\d+)\.(\d+)\.(\d+)"').Matches[0]
if (-not $version) { throw 'Cargo.toml has no plain x.y.z version' }
# The Store needs four numbers and reserves the last one, which must be 0.
$msixVersion = '{0}.{1}.{2}.0' -f $version.Groups[1].Value, $version.Groups[2].Value, $version.Groups[3].Value
$target = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $root 'target' }
$bin = Join-Path $target 'release'
Write-Host "==> Download Fast $msixVersion (MSIX)"

$manifest = Get-Content packaging\msix\AppxManifest.xml -Raw
if ($manifest -match 'Name="TODO|Publisher="CN=TODO|<PublisherDisplayName>TODO') {
    if (-not $AllowPlaceholders) {
        throw 'AppxManifest.xml still has TODO identity values. Paste Name, Publisher and PublisherDisplayName from Partner Center > Product identity first (or pass -AllowPlaceholders for a local test build).'
    }
    Write-Warning 'Building with TODO identity values: this package is for a local check only and the Store will reject it.'
}

$makeappx = Get-ChildItem "${env:ProgramFiles(x86)}\Windows Kits\10\bin\*\x64\makeappx.exe" -ErrorAction SilentlyContinue |
    Sort-Object { [version]$_.Directory.Parent.Name } | Select-Object -Last 1
if (-not $makeappx) { throw 'makeappx.exe not found. Install the Windows SDK.' }

Write-Host '==> Release build'
cargo build --release --locked -p downloadfast
if ($LASTEXITCODE) { throw 'cargo build failed' }

Write-Host '==> Package layout'
$stage = Join-Path $target 'msix-stage'
if (Test-Path $stage) { Remove-Item -Recurse -Force $stage }
New-Item -ItemType Directory -Force "$stage\Assets" | Out-Null
Copy-Item "$bin\downloadfast.exe", "$bin\downloadfastw.exe" $stage
Copy-Item packaging\msix\Assets\*.png "$stage\Assets\"
Copy-Item LICENSE "$stage\LICENSE.txt"
$manifest = $manifest -replace 'Version="0\.0\.0\.0"', "Version=""$msixVersion"""
[IO.File]::WriteAllText("$stage\AppxManifest.xml", $manifest)

Write-Host '==> makeappx'
New-Item -ItemType Directory -Force dist | Out-Null
$msix = Join-Path $root "dist\DownloadFast-$($version.Groups[1].Value).$($version.Groups[2].Value).$($version.Groups[3].Value)-x64.msix"
& $makeappx.FullName pack /o /d $stage /p $msix
if ($LASTEXITCODE) { throw 'makeappx failed' }

Write-Host "==> Done: $msix (unsigned; upload it in Partner Center)"
