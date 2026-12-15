# Builds dist\nbpdf-<arch>.exe (one self-contained file, PDFium inside). Run from the repo root:
#   pwsh ./build.ps1                 # for this machine (x64 or ARM64)
#   pwsh ./build.ps1 -Arch arm64     # cross-build (needs the VS ARM64 build tools)
# It first fetches the pinned PDFium (fetch-pdfium.ps1), checked against its SHA-256.
param([ValidateSet('', 'x64', 'arm64')] [string]$Arch = '')
$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot
if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) { $env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH" }
if (-not $Arch) { $Arch = if ($env:PROCESSOR_ARCHITECTURE -eq 'ARM64') { 'arm64' } else { 'x64' } }
$target = @{ x64 = 'x86_64-pc-windows-msvc'; arm64 = 'aarch64-pc-windows-msvc' }[$Arch]
& "$PSScriptRoot\fetch-pdfium.ps1" -Arch $Arch
rustup target add $target | Out-Null
cargo build --release --locked --target $target
if ($LASTEXITCODE -ne 0) { throw "cargo build failed ($LASTEXITCODE)" }
New-Item -ItemType Directory -Force dist | Out-Null
$out = "dist\nbpdf-$Arch.exe"
Copy-Item "target\$target\release\nbpdf.exe" $out -Force
$mb = (Get-Item $out).Length / 1MB
Write-Host ("$out ({0:N1} MB)" -f $mb)
