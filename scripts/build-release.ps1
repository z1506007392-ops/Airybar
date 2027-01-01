# Airybar release: the size-optimized exe (profile `dist`: opt-level "z", thin LTO, stripped), its NSIS
# installer Airybar_<version>_x64-setup.exe and the installer's SHA-256.
#
#   powershell -ExecutionPolicy Bypass -File scripts\build-release.ps1
#
# The app updates itself from the latest GitHub release (crates/lucent-core/src/updater.rs). It looks there for the tag
# v<version> and the installer under exactly this name; its size and SHA-256 come from GitHub itself, so the .sha256 file is
# only for whoever checks by hand.
param(
    [switch]$SkipBuild,
    [string]$MakeNsis = ""
)
$ErrorActionPreference = "Stop"
$root = Split-Path $PSScriptRoot -Parent
$manifest = Join-Path $root "Cargo.toml"

$meta = cargo metadata --format-version 1 --no-deps --manifest-path $manifest | ConvertFrom-Json
$app = $meta.packages | Where-Object name -eq "lucent-app"
$version = $app.version
$target = $meta.target_directory

if (-not $SkipBuild) {
    cargo build --profile dist -p lucent-app --manifest-path $manifest
    if ($LASTEXITCODE -ne 0) { throw "cargo build failed" }
}
$exe = Join-Path $target "dist\airybar.exe"
if (-not (Test-Path $exe)) { throw "$exe not found" }

if (-not $MakeNsis) {
    $found = Get-Command makensis -ErrorAction SilentlyContinue
    $MakeNsis = if ($found) { $found.Source } else { Join-Path $env:LOCALAPPDATA "tauri\NSIS\makensis.exe" }
}
if (-not (Test-Path $MakeNsis)) { throw "makensis not found (install NSIS 3 or pass -MakeNsis)" }

$outDir = Join-Path $target "dist\bundle\nsis"
New-Item -ItemType Directory -Force $outDir | Out-Null
$setup = Join-Path $outDir "Airybar_${version}_x64-setup.exe"
& $MakeNsis /V2 /INPUTCHARSET UTF8 "/DVERSION=$version" "/DEXE=$exe" "/DOUTFILE=$setup" (Join-Path $root "packaging\nsis\installer.nsi")
if ($LASTEXITCODE -ne 0) { throw "makensis failed" }

$hash = (Get-FileHash $setup -Algorithm SHA256).Hash.ToLower()
Set-Content -Path "$setup.sha256" -Value "$hash  $(Split-Path $setup -Leaf)" -Encoding ascii -NoNewline

$exeKb = [math]::Round((Get-Item $exe).Length / 1KB)
$setupKb = [math]::Round((Get-Item $setup).Length / 1KB)
Write-Host "exe        $exe ($exeKb KB)"
Write-Host "installer  $setup ($setupKb KB)"
Write-Host "SHA-256    $hash"
