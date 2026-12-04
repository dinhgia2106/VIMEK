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
    [switch]$TestsOnly,
    [switch]$NativeOnnx,
    [string]$OnnxRuntimePackage,
    # Folder with the Visual C++ runtime DLLs ONNX Runtime needs; found through vswhere if empty.
    [string]$CrtDirectory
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
    $vimekFeatures = @()
    if ($NativeOnnx) {
        if ($Platform -ne 'x64') { throw 'Native ONNX is supported in the x64 build only.' }
        $vimekFeatures = @('--features', 'vimek-windows/native-onnx')
        if (-not $TestsOnly) {
            if (-not $OnnxRuntimePackage) { throw 'Pass the extracted official Microsoft.ML.OnnxRuntime package with -OnnxRuntimePackage.' }
            $vimekNativeDir = Join-Path $OnnxRuntimePackage 'runtimes/win-x64/native'
            if (-not (Test-Path -LiteralPath (Join-Path $vimekNativeDir 'onnxruntime.dll'))) { throw 'The package has no Windows x64 runtime.' }
            $vimekRuntimeVersion = (Get-Item -LiteralPath (Join-Path $vimekNativeDir 'onnxruntime.dll')).VersionInfo
            if ($vimekRuntimeVersion.FileMajorPart -ne 1 -or $vimekRuntimeVersion.FileMinorPart -lt 24) { throw 'This native backend requires ONNX Runtime 1.24 or newer in the 1.x series.' }
            if (-not (Test-Path -LiteralPath (Join-Path $OnnxRuntimePackage 'LICENSE'))) { throw 'The runtime package must include its LICENSE.' }
            # onnxruntime.dll imports MSVCP140, MSVCP140_1 and VCRUNTIME140_1, which a Windows without a
            # recent Visual C++ Redistributable lacks (or holds too old): ship them beside VIMEK.
            $vimekCrtFiles = @('msvcp140.dll', 'msvcp140_1.dll', 'vcruntime140.dll', 'vcruntime140_1.dll')
            if (-not $CrtDirectory) {
                $vimekVsWhere = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio\Installer\vswhere.exe'
                if (-not (Test-Path -LiteralPath $vimekVsWhere)) { throw 'vswhere.exe not found: pass -CrtDirectory.' }
                $vimekVs = & $vimekVsWhere -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
                $vimekRedist = Join-Path "$vimekVs" 'VC\Redist\MSVC'
                $CrtDirectory = Get-ChildItem -LiteralPath $vimekRedist -Directory -ErrorAction SilentlyContinue |
                    Where-Object { $_.Name -match '^[0-9]+(\.[0-9]+)+$' } |
                    Sort-Object { [version]$_.Name } -Descending |
                    ForEach-Object { Get-ChildItem -LiteralPath (Join-Path $_.FullName 'x64') -Directory -Filter 'Microsoft.VC*.CRT' -ErrorAction SilentlyContinue } |
                    Where-Object { $vimekCrtDir = $_.FullName; -not ($vimekCrtFiles | Where-Object { -not (Test-Path -LiteralPath (Join-Path $vimekCrtDir $_)) }) } |
                    Select-Object -First 1 -ExpandProperty FullName
                if (-not $CrtDirectory) { throw 'No x64 Visual C++ runtime found under the Visual Studio redist folder: pass -CrtDirectory.' }
            }
            foreach ($vimekFile in $vimekCrtFiles) {
                if (-not (Test-Path -LiteralPath (Join-Path $CrtDirectory $vimekFile))) { throw "$vimekFile is missing from $CrtDirectory." }
            }
        }
    }

    Invoke-Cargo test --workspace --target $vimekTarget @vimekFeatures
    if ($TestsOnly) { return }

    Invoke-Cargo build --release -p vimek-windows --target $vimekTarget @vimekFeatures
    $vimekBits = if ($Platform -eq 'x64') { '64' } else { '32' }
    $vimekOutput = Join-Path $vimekOutputRoot $Platform
    New-Item -ItemType Directory -Force $vimekOutput | Out-Null
    Copy-Item "target/$vimekTarget/release/VIMEK.exe" "$vimekOutput/VIMEK$vimekBits.exe"
    if ($Platform -eq 'x64') {
        Invoke-Cargo build --release -p vimek-ime --target x86_64-pc-windows-msvc
        Copy-Item "target/x86_64-pc-windows-msvc/release/vimek_ime.dll" "$vimekOutput/VIMEK-IME64.dll"
        Invoke-Cargo build --release -p vimek-ime --target i686-pc-windows-msvc
        Copy-Item "target/i686-pc-windows-msvc/release/vimek_ime.dll" "$vimekOutput/VIMEK-IME32.dll"
    } else {
        Invoke-Cargo build --release -p vimek-ime --target i686-pc-windows-msvc
        Copy-Item "target/i686-pc-windows-msvc/release/vimek_ime.dll" "$vimekOutput/VIMEK-IME32.dll"
    }
    Copy-Item LICENSE.md "$vimekOutput/LICENSE.md"
    Copy-Item NOTICE.md "$vimekOutput/NOTICE.md"
    if ($NativeOnnx) {
        Get-ChildItem -LiteralPath $vimekNativeDir -Filter 'onnxruntime*.dll' | Copy-Item -Destination $vimekOutput
        foreach ($vimekFile in $vimekCrtFiles) { Copy-Item -LiteralPath (Join-Path $CrtDirectory $vimekFile) -Destination $vimekOutput }
        $vimekNativeLicenses = Join-Path $vimekOutput 'native-licenses'
        New-Item -ItemType Directory -Force $vimekNativeLicenses | Out-Null
        Copy-Item -LiteralPath (Join-Path $OnnxRuntimePackage 'LICENSE') -Destination "$vimekNativeLicenses/ONNX-Runtime.txt"
        Copy-Item -LiteralPath 'crates/vimek-onnx/UNICODE-LICENSE.txt' -Destination "$vimekNativeLicenses/Unicode.txt"
        $vimekNotices = Join-Path $OnnxRuntimePackage 'ThirdPartyNotices.txt'
        if (Test-Path -LiteralPath $vimekNotices) { Copy-Item -LiteralPath $vimekNotices -Destination $vimekNativeLicenses }
    }
    Write-Host "Built $vimekOutput/VIMEK$vimekBits.exe"
} finally { Pop-Location }
