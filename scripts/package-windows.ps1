param(
    [ValidateSet('x64','x86')] [string]$Platform = 'x64',
    [string]$BinaryRoot = 'dist',
    [ValidatePattern('^[0-9]+\.[0-9]+\.[0-9]+(?:-[A-Za-z0-9.-]+)?$')] [string]$Version = '1.15.0'
)
$ErrorActionPreference = 'Stop'
$vimekRoot = Split-Path -Parent $PSScriptRoot
Push-Location $vimekRoot
try {
    $vimekBits = if ($Platform -eq 'x64') { '64' } else { '32' }
    $vimekBinaryRoot = [IO.Path]::GetFullPath((Join-Path $vimekRoot $BinaryRoot))
    if (-not $vimekBinaryRoot.StartsWith($vimekRoot + [IO.Path]::DirectorySeparatorChar, [StringComparison]::OrdinalIgnoreCase)) { throw 'BinaryRoot must be inside this workspace.' }
    $vimekBinaryDir = Join-Path $vimekBinaryRoot $Platform
    $vimekBinary = Join-Path $vimekBinaryDir "VIMEK$vimekBits.exe"
    if (-not (Test-Path -LiteralPath $vimekBinary)) { throw 'Run build-windows.ps1 first.' }
    Copy-Item README.md "$vimekBinaryDir/README.md"
    Copy-Item README.vi.md "$vimekBinaryDir/README.vi.md"
    $vimekItems = @($vimekBinary,"$vimekBinaryDir/LICENSE.md","$vimekBinaryDir/NOTICE.md","$vimekBinaryDir/README.md","$vimekBinaryDir/README.vi.md")
    $vimekImeDlls = if ($Platform -eq 'x64') { @('VIMEK-IME64.dll', 'VIMEK-IME32.dll') } else { @('VIMEK-IME32.dll') }
    foreach ($vimekImeDll in $vimekImeDlls) {
        $vimekImePath = Join-Path $vimekBinaryDir $vimekImeDll
        if (-not (Test-Path -LiteralPath $vimekImePath)) { throw "$vimekImeDll is missing: run build-windows.ps1 first." }
        $vimekItems += $vimekImePath
    }
    # AI suggestions, x64 only (ONNX Runtime has no 32-bit build): the models
    # (prepare-suggest-models.ps1) and ONNX Runtime (build-windows.ps1 -NativeOnnx) next to the exe.
    if ($Platform -eq 'x64') {
        $vimekModelFiles = @('models/boundary/config.json', 'models/boundary/lexicon.json', 'models/boundary/boundary.int8.onnx',
            'models/tagger/config.json', 'models/tagger/tagger.int8.onnx',
            'models/lm/config.json', 'models/lm/syllables.json', 'models/lm/lm.int8.onnx', 'licenses/vimek-models.txt')
        foreach ($vimekFile in $vimekModelFiles) {
            if (-not (Test-Path -LiteralPath "dist/suggest/$vimekFile")) { throw "dist/suggest/$vimekFile is missing: run prepare-suggest-models.ps1 first." }
        }
        if (Test-Path -LiteralPath 'dist/suggest/vimek-suggest.exe') { throw 'dist/suggest holds an old suggestion server: run prepare-suggest-models.ps1 again.' }
        $vimekNativeDll = Join-Path $vimekBinaryDir 'onnxruntime.dll'
        if (-not (Test-Path -LiteralPath $vimekNativeDll)) { throw 'Build with -NativeOnnx first: the x64 package carries ONNX Runtime.' }
        $vimekItems += (Resolve-Path 'dist/suggest').Path
        $vimekItems += @(Get-ChildItem -LiteralPath $vimekBinaryDir -Filter 'onnxruntime*.dll' | ForEach-Object FullName)
        # The Visual C++ runtime ONNX Runtime needs (build-windows.ps1 copies it).
        foreach ($vimekFile in @('msvcp140.dll', 'msvcp140_1.dll', 'vcruntime140.dll', 'vcruntime140_1.dll')) {
            $vimekCrt = Join-Path $vimekBinaryDir $vimekFile
            if (-not (Test-Path -LiteralPath $vimekCrt)) { throw "$vimekFile is missing: build with -NativeOnnx again." }
            $vimekItems += $vimekCrt
        }
        $vimekItems += (Resolve-Path (Join-Path $vimekBinaryDir 'native-licenses')).Path
    }
    Compress-Archive -Path $vimekItems -DestinationPath "dist/VIMEK-$Version-Windows-$Platform.zip" -Force

    # Include actual working-tree changes and new files, preserving directories.
    # Exclude the Git database, compiler and outputs via .gitignore.
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    $vimekArchivePath = Join-Path $vimekRoot "dist/VIMEK-$Version-source.zip"
    $vimekStream = [System.IO.File]::Open($vimekArchivePath, [System.IO.FileMode]::Create)
    $vimekArchive = [System.IO.Compression.ZipArchive]::new($vimekStream, [System.IO.Compression.ZipArchiveMode]::Create)
    try {
        $vimekFiles = git -c core.quotepath=false ls-files -co --exclude-standard
        if ($LASTEXITCODE -ne 0) { throw 'Cannot enumerate source files.' }
        foreach ($vimekFile in ($vimekFiles | Sort-Object -Unique)) {
            $vimekAbsolute = Join-Path $vimekRoot $vimekFile
            if (Test-Path -LiteralPath $vimekAbsolute -PathType Leaf) {
                [System.IO.Compression.ZipFileExtensions]::CreateEntryFromFile($vimekArchive, $vimekAbsolute, $vimekFile.Replace('\','/'), [System.IO.Compression.CompressionLevel]::Optimal) | Out-Null
            }
        }
    } finally { $vimekArchive.Dispose(); $vimekStream.Dispose() }
    Get-FileHash "dist/VIMEK-$Version-Windows-$Platform.zip",$vimekArchivePath -Algorithm SHA256 | ForEach-Object { "$($_.Hash)  $(Split-Path -Leaf $_.Path)" } | Set-Content -Encoding utf8 "dist/SHA256-$Platform.txt"
    Write-Host "Packaged Windows $Platform and corresponding VIMEK source."
} finally { Pop-Location }
