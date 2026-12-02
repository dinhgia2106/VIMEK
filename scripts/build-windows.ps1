# Builds and tests VIMEK for Windows with Cargo (Rust, MSVC toolchain).
#
#   ./scripts/build-windows.ps1                 x64: test, then dist/x64/VIMEK64.exe
#   ./scripts/build-windows.ps1 -Platform x86   x86: dist/x86/VIMEK32.exe
#   ./scripts/build-windows.ps1 -TestsOnly
#
# Needs rustup with the target (rustup target add x86_64-pc-windows-msvc i686-pc-windows-msvc)
# and the Visual Studio C++ build tools (linker and rc.exe).
param(
    [ValidateSet('x64','x86')] [string]$Platform = 'x64',
    [string]$OutputRoot = 'dist',
    [switch]$TestsOnly
)
$ErrorActionPreference = 'Stop'
# Cargo reports progress on stderr; Windows PowerShell 5.1 would treat that as an error.
function Invoke-Cargo {
    $saved = $ErrorActionPreference
    $ErrorActionPreference = 'Continue'
    try { & cargo @args 2>&1 | ForEach-Object { "$_" } | Out-Host } finally { $ErrorActionPreference = $saved }
    if ($LASTEXITCODE -ne 0) { throw "cargo $($args[0]) failed." }
}
$vimekRoot = Split-Path -Parent $PSScriptRoot
Push-Location $vimekRoot
try {
    $vimekOutputRoot = [IO.Path]::GetFullPath((Join-Path $vimekRoot $OutputRoot))
    if (-not $vimekOutputRoot.StartsWith($vimekRoot + [IO.Path]::DirectorySeparatorChar, [StringComparison]::OrdinalIgnoreCase)) { throw 'OutputRoot must be inside this workspace.' }
    $vimekTarget = if ($Platform -eq 'x64') { 'x86_64-pc-windows-msvc' } else { 'i686-pc-windows-msvc' }

    Invoke-Cargo test --workspace --target $vimekTarget
    if ($TestsOnly) { return }

    Invoke-Cargo build --release -p vimek-windows --target $vimekTarget
    $vimekBits = if ($Platform -eq 'x64') { '64' } else { '32' }
    $vimekOutput = Join-Path $vimekOutputRoot $Platform
    New-Item -ItemType Directory -Force $vimekOutput | Out-Null
    Copy-Item "target/$vimekTarget/release/VIMEK.exe" "$vimekOutput/VIMEK$vimekBits.exe"
    Copy-Item LICENSE.md "$vimekOutput/LICENSE.md"
    Copy-Item NOTICE.md "$vimekOutput/NOTICE.md"
    Write-Host "Built $vimekOutput/VIMEK$vimekBits.exe"
} finally { Pop-Location }
