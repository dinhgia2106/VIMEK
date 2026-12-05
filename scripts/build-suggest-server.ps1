# Builds dist/suggest: vimek-suggest.exe (PyInstaller, one folder) and its ONNX models.
# VIMEK starts it for "Gợi ý dấu bằng AI"; package-windows.ps1 puts the folder next to VIMEK64.exe.
#
#   ./scripts/build-suggest-server.ps1 -Virestore E:\vi-restore-llm -Models E:\vi-restore-llm\runs -Omni
#
# -Virestore: a vi-restore-llm checkout (its src/virestore is bundled).
# -Models: with -Omni, a folder holding ds-boundary-v4, ds-tagger-v7-sfcrf and ds-syllable-lm-v7
#   (without -Omni, the legacy ds-tagger-prefix and ds-boundary-large-span bundle).
#   (python -m virestore.export_onnx --boundary ... --quantize ...).
# Only numpy and onnxruntime are installed in the build venv, so PyTorch is never bundled.
# onnxruntime has no 32-bit Windows wheel: the server exists for x64 only.
# -Omni -LmCache includes the chosen LM's cached graph; -Fuzzy opts into typo recovery.
param(
    [Parameter(Mandatory)] [string]$Virestore,
    [Parameter(Mandatory)] [string]$Models,
    [string]$Python = 'python',
    [string]$OutDir = 'dist/suggest',
    [switch]$Omni,
    [switch]$LmCache,
    [switch]$Fuzzy,
    [string]$BoundaryModel = 'ds-boundary-v4',
    [string]$TaggerModel = 'ds-tagger-v7-sfcrf',
    [string]$LmModel = 'ds-syllable-lm-v7',
    [string]$Weights,
    [switch]$Personalize
)
$ErrorActionPreference = 'Stop'
$callerDir = $PWD.ProviderPath
$virestoreFull = if ([IO.Path]::IsPathRooted($Virestore)) { [IO.Path]::GetFullPath($Virestore) } else { [IO.Path]::GetFullPath((Join-Path $callerDir $Virestore)) }
$modelsFull = if ([IO.Path]::IsPathRooted($Models)) { [IO.Path]::GetFullPath($Models) } else { [IO.Path]::GetFullPath((Join-Path $callerDir $Models)) }
$weightsResolved = if ($Weights) {
    if ([IO.Path]::IsPathRooted($Weights)) { [IO.Path]::GetFullPath($Weights) } else { [IO.Path]::GetFullPath((Join-Path $callerDir $Weights)) }
} else { '' }
$pythonResolved = if ($Python.Contains('\') -or $Python.Contains('/') -or $Python.EndsWith('.exe', [StringComparison]::OrdinalIgnoreCase)) {
    if ([IO.Path]::IsPathRooted($Python)) { [IO.Path]::GetFullPath($Python) }
    elseif (Test-Path -LiteralPath (Join-Path $callerDir $Python)) { [IO.Path]::GetFullPath((Join-Path $callerDir $Python)) }
    else { $Python }
} else { $Python }
$vimekRoot = Split-Path -Parent $PSScriptRoot
Push-Location $vimekRoot
try {
    if ($LmCache -and -not $Omni) { throw '-LmCache requires -Omni.' }
    $src = Join-Path $virestoreFull 'src'
    if (-not (Test-Path (Join-Path $src 'virestore/serve.py'))) { throw "No virestore package under $src." }
    $files = @{
        'tagger/config.json'          = 'ds-tagger-prefix/config.json'
        'tagger/tagger.int8.onnx'     = 'ds-tagger-prefix/tagger.int8.onnx'
        'boundary/config.json'        = 'ds-boundary-large-span/config.json'
        'boundary/lexicon.json'       = 'ds-boundary-large-span/lexicon.json'
        'boundary/boundary.int8.onnx' = 'ds-boundary-large-span/boundary.int8.onnx'
    }
    if ($Omni) {
        $files = @{
            'tagger/config.json' = "$TaggerModel/config.json"
            'tagger/tagger.int8.onnx' = "$TaggerModel/tagger.int8.onnx"
            'boundary/config.json' = "$BoundaryModel/config.json"
            'boundary/lexicon.json' = "$BoundaryModel/lexicon.json"
            'boundary/boundary.int8.onnx' = "$BoundaryModel/boundary.int8.onnx"
            'lm/config.json' = "$LmModel/config.json"
            'lm/syllables.json' = "$LmModel/syllables.json"
            'lm/lm.int8.onnx' = "$LmModel/lm.int8.onnx"
        }
        if ($LmCache) { $files['lm/lm.cached.int8.onnx'] = "$LmModel/lm.cached.int8.onnx" }
        if (Test-Path -LiteralPath (Join-Path $modelsFull "$LmModel/collocations.bin")) {
            $files['lm/collocations.bin'] = "$LmModel/collocations.bin"
        }
    }
    foreach ($f in $files.Values) { if (-not (Test-Path -LiteralPath (Join-Path $modelsFull $f))) { throw "Missing model file $f under $modelsFull." } }
    $venvFull = [IO.Path]::GetFullPath((Join-Path $vimekRoot 'build/suggest-venv'))
    $workFull = [IO.Path]::GetFullPath((Join-Path $vimekRoot 'build/suggest-pyinstaller'))
    $outPath = [IO.Path]::GetFullPath((Join-Path $vimekRoot $OutDir))
    $rootPrefix = [IO.Path]::GetFullPath($vimekRoot).TrimEnd('\') + '\'
    if (-not $outPath.StartsWith($rootPrefix, [StringComparison]::OrdinalIgnoreCase)) {
        throw "OutDir must be a child of the VIMEK workspace: $outPath"
    }
    $outPrefix = $outPath.TrimEnd('\') + '\'
    foreach ($protectedDir in @($modelsFull, $virestoreFull, $venvFull, $workFull)) {
        $inPrefix = $protectedDir.TrimEnd('\') + '\'
        if ($protectedDir.Equals($outPath, [StringComparison]::OrdinalIgnoreCase) -or
            $protectedDir.StartsWith($outPrefix, [StringComparison]::OrdinalIgnoreCase) -or
            $outPath.StartsWith($inPrefix, [StringComparison]::OrdinalIgnoreCase)) {
            throw "Protected path ($protectedDir) and OutDir ($outPath) must not overlap."
        }
    }
    $weightsFull = $weightsResolved
    if ($weightsFull) {
        if (-not (Test-Path -LiteralPath $weightsFull)) { throw "Missing weights file: $weightsFull" }
        if ($weightsFull.StartsWith($outPrefix, [StringComparison]::OrdinalIgnoreCase)) {
            throw "Weights ($weightsFull) must not be inside OutDir ($outPath)."
        }
    }

    $venv = 'build/suggest-venv'
    if (-not (Test-Path "$venv/Scripts/python.exe")) { & $pythonResolved -m venv $venv; if ($LASTEXITCODE) { throw 'venv failed.' } }
    $py = (Resolve-Path "$venv/Scripts/python.exe").Path
    & $py -m pip install --disable-pip-version-check -q 'numpy>=1.26,<3' 'onnxruntime>=1.18,<2' 'pyinstaller>=6.6,<7'
    if ($LASTEXITCODE) { throw 'pip install failed.' }

    $work = 'build/suggest-pyinstaller'
    & $py -m PyInstaller --noconfirm --clean --onedir --noconsole --name vimek-suggest `
        --distpath $work/dist --workpath $work/work --specpath $work `
        --paths $src --hidden-import virestore.serve --hidden-import virestore.boundary `
        --hidden-import virestore.models.tagger --hidden-import virestore.ime `
        --hidden-import virestore.syllable_lm --hidden-import virestore.personalization `
        --hidden-import virestore.orthography --hidden-import virestore.fuzzy --hidden-import virestore.tune_chunk `
        --exclude-module torch --exclude-module tkinter --exclude-module fastapi --exclude-module uvicorn `
        crates/vimek-windows/suggest/vimek_suggest.py
    if ($LASTEXITCODE) { throw 'PyInstaller failed.' }

    if (Test-Path -LiteralPath $outPath) { Remove-Item -LiteralPath $outPath -Recurse -Force }
    Copy-Item -Recurse "$work/dist/vimek-suggest" $OutDir
    foreach ($k in $files.Keys) {
        $dest = Join-Path $OutDir "models/$k"
        New-Item -ItemType Directory -Force (Split-Path $dest) | Out-Null
        Copy-Item -LiteralPath (Join-Path $modelsFull $files[$k]) -Destination $dest
    }
    if ($weightsFull) { Copy-Item -LiteralPath $weightsFull -Destination (Join-Path $OutDir 'models/weights.json') }
    if ($Personalize) { New-Item -ItemType File -Path (Join-Path $OutDir 'models/personalization.enabled') | Out-Null }
    if ($Fuzzy) { New-Item -ItemType File -Path (Join-Path $OutDir 'models/fuzzy.enabled') | Out-Null }
    # Licenses of what the folder contains: vi-restore-llm, Python, numpy, onnxruntime, PyInstaller.
    $licenses = Join-Path $OutDir 'licenses'
    New-Item -ItemType Directory -Force $licenses | Out-Null
    Copy-Item (Join-Path $virestoreFull 'LICENSE') (Join-Path $licenses 'vi-restore-llm.txt')
    $base = & $py -c 'import sys; print(sys.base_prefix)'
    Copy-Item (Join-Path $base 'LICENSE.txt') (Join-Path $licenses 'Python.txt')
    $site = & $py -c "import sysconfig; print(sysconfig.get_paths()['purelib'])"
    foreach ($pkg in 'numpy', 'onnxruntime', 'pyinstaller') {
        # numpy and PyInstaller keep them in dist-info; onnxruntime in its package folder
        $dirs = @(Get-ChildItem $site -Directory | Where-Object { $_.Name -like "$pkg-*.dist-info" -or $_.Name -eq $pkg })
        if (-not $dirs) { throw "No $pkg in the build venv." }
        $n = 0
        foreach ($f in $dirs | ForEach-Object { Get-ChildItem $_.FullName -File -Recurse -Depth 1 } | Where-Object { $_.Name -match '^(LICEN[CS]E|COPYING|NOTICE|ThirdPartyNotices)' }) {
            $n++
            Copy-Item $f.FullName (Join-Path $licenses "$pkg-$($f.Name)")
        }
        if (-not $n) { throw "No license file in $pkg." }
    }
    $mb = [math]::Round(((Get-ChildItem -Recurse $OutDir | Measure-Object Length -Sum).Sum) / 1MB, 1)
    Write-Host "Built $OutDir ($mb MB)."
} finally { Pop-Location }
