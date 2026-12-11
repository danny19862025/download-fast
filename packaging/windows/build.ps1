# Build Download Fast for Windows: dist\DownloadFast-<version>-setup.exe and a portable zip.
#   powershell -ExecutionPolicy Bypass -File packaging\windows\build.ps1
# Needs: Rust with the MSVC build tools, Node 18+, and Inno Setup 6 (https://jrsoftware.org).
$ErrorActionPreference = 'Stop'
$root = Resolve-Path "$PSScriptRoot\..\.."
Set-Location $root

$version = (Select-String -Path Cargo.toml -Pattern '^version = "(.*)"').Matches[0].Groups[1].Value
$target = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $root 'target' }
$bin = Join-Path $target 'release'
Write-Host "==> Download Fast $version"

Write-Host '==> Extension'
node extension/build.js
if ($LASTEXITCODE) { throw 'extension build failed' }

Write-Host '==> Release build'
cargo build --release --locked -p downloadfast
if ($LASTEXITCODE) { throw 'cargo build failed' }
& "$bin\downloadfast.exe" --version

$iscc = @(
    "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe",
    "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe",
    "$env:ProgramFiles\Inno Setup 6\ISCC.exe"
) | Where-Object { Test-Path $_ } | Select-Object -First 1
if (-not $iscc) { throw 'Inno Setup 6 not found. Install it from https://jrsoftware.org/isdl.php' }

New-Item -ItemType Directory -Force dist | Out-Null
Write-Host '==> Installer'
& $iscc /Q "/DAppVersion=$version" "/DBinDir=$bin" packaging\windows\downloadfast.iss
if ($LASTEXITCODE) { throw 'Inno Setup failed' }

Write-Host '==> Portable zip'
$stage = Join-Path $target "DownloadFast-$version-portable"
Remove-Item -Recurse -Force $stage -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force "$stage\extension" | Out-Null
Copy-Item "$bin\downloadfast.exe", "$bin\downloadfastw.exe", README.md $stage
Copy-Item LICENSE "$stage\LICENSE.txt"
Copy-Item -Recurse extension\dist\chrome, extension\dist\firefox "$stage\extension\"
Copy-Item extension\dist\*.zip "$stage\extension\"
$zip = "dist\DownloadFast-$version-windows-x64-portable.zip"
Remove-Item -Force $zip -ErrorAction SilentlyContinue
Compress-Archive -Path "$stage\*" -DestinationPath $zip

Write-Host '==> Checksums'
# The About window's "Download and install" only runs an installer that matches this list.
$sums = Get-ChildItem dist -File | Where-Object { $_.Name -like "DownloadFast-$version-*" } | Sort-Object Name | ForEach-Object {
    $sha = [Security.Cryptography.SHA256]::Create()
    $stream = [IO.File]::OpenRead($_.FullName)
    try { $hash = -join ($sha.ComputeHash($stream) | ForEach-Object { $_.ToString('x2') }) } finally { $stream.Dispose(); $sha.Dispose() }
    "$hash  $($_.Name)"
}
[IO.File]::WriteAllText((Join-Path $root 'dist\SHA256SUMS.txt'), (($sums -join "`n") + "`n"))

Write-Host '==> Done'
Get-ChildItem dist | Format-Table Name, Length
