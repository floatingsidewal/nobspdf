# Fetches the pinned PDFium build from its official releases
# (https://github.com/bblanchon/pdfium-binaries) for x64 or arm64 into
# vendor\pdfium-<arch>, and checks it against the SHA-256 that GitHub publishes
# for the release asset. build.rs embeds vendor\pdfium-<arch>\bin\pdfium.dll in nbpdf.exe.
# Run from the repo root: pwsh ./fetch-pdfium.ps1 [-Arch x64|arm64]
# To move to a newer PDFium, change $Tag and both hashes below
# (gh api repos/bblanchon/pdfium-binaries/releases/tags/<tag> --jq '.assets[] | .name + " " + .digest').
param([ValidateSet('x64', 'arm64')][string]$Arch = $(if ($env:PROCESSOR_ARCHITECTURE -eq 'ARM64') { 'arm64' } else { 'x64' }))
$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot

$Tag = 'chromium/8206'
$Pins = @{
    x64   = @{ Name = 'pdfium-win-x64.tgz';   Sha256 = '6B24B1D1247E2471EF90042546EC8500BFFC3D6948B03C367BC148E87DD45489' }
    arm64 = @{ Name = 'pdfium-win-arm64.tgz'; Sha256 = '3CC5480AE11832940B54D974B7F1030FB42503361AE8D9FFD235673D3C6CF93D' }
}
$Name = $Pins[$Arch].Name
$Sha256 = $Pins[$Arch].Sha256
$Url = "https://github.com/bblanchon/pdfium-binaries/releases/download/$Tag/$Name"

$dir = Join-Path $PSScriptRoot "vendor\pdfium-$Arch"
$dll = Join-Path $dir 'bin\pdfium.dll'
$stamp = Join-Path $dir 'BUILD'
if ((Test-Path $dll) -and (Test-Path $stamp) -and ((Get-Content $stamp) -eq "$Tag $Sha256")) {
    Write-Host "PDFium $Tag ($Arch) is already in vendor\pdfium-$Arch"
    exit 0
}
Remove-Item -Recurse -Force $dir -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force $dir | Out-Null
$archive = Join-Path $dir $Name
Write-Host "Downloading $Url"
Invoke-WebRequest $Url -OutFile $archive
$hash = (Get-FileHash $archive -Algorithm SHA256).Hash
if ($hash -ne $Sha256) {
    Remove-Item $archive
    throw "Hash mismatch for $Name ($Tag): got $hash, expected $Sha256"
}
tar -xzf $archive -C $dir
if ($LASTEXITCODE -ne 0) { throw "Could not extract $Name" }
if (-not (Test-Path $dll)) { throw "pdfium.dll missing after extracting $Name" }

# Make sure the DLL is for the machine we asked for (PE header machine field).
$bytes = [IO.File]::ReadAllBytes($dll)
$machine = [BitConverter]::ToUInt16($bytes, [BitConverter]::ToInt32($bytes, 0x3c) + 4)
$want = @{ x64 = 0x8664; arm64 = 0xAA64 }[$Arch]
if ($machine -ne $want) { throw ("{0} pdfium.dll is for machine 0x{1:X4}, expected 0x{2:X4}" -f $Arch, $machine, $want) }

Remove-Item $archive
Set-Content $stamp "$Tag $Sha256"
Write-Host "PDFium $Tag ($Arch) is in vendor\pdfium-$Arch"
