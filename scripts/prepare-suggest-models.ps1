# Puts the AI suggestion models where VIMEK reads them: dist/suggest/models/{boundary,tagger,lm}.
# package-windows.ps1 then ships the folder next to VIMEK64.exe.
#
#   ./scripts/prepare-suggest-models.ps1 -Models .build/models
param(
    [Parameter(Mandatory)] [string]$Models,
    [string]$OutDir = 'dist/suggest',
    [string]$BoundaryModel = 'ds-boundary-v5',
    [string]$TaggerModel = 'ds-tagger-v8-sfcrf',
    [string]$LmModel = 'ds-syllable-lm-v8',
    [string]$Weights = ''
)
$ErrorActionPreference = 'Stop'
$callerDir = $PWD.ProviderPath
$modelsFull = if ([IO.Path]::IsPathRooted($Models)) { [IO.Path]::GetFullPath($Models) } else { [IO.Path]::GetFullPath((Join-Path $callerDir $Models)) }
$weightsResolved = if ($Weights) {
    if ([IO.Path]::IsPathRooted($Weights)) { [IO.Path]::GetFullPath($Weights) } else { [IO.Path]::GetFullPath((Join-Path $callerDir $Weights)) }
} else { '' }
$vimekRoot = Split-Path -Parent $PSScriptRoot
Push-Location $vimekRoot
try {
    $outPath = [IO.Path]::GetFullPath((Join-Path $vimekRoot $OutDir))
    $rootPrefix = [IO.Path]::GetFullPath($vimekRoot).TrimEnd('\') + '\'
    if (-not $outPath.StartsWith($rootPrefix, [StringComparison]::OrdinalIgnoreCase)) {
        throw "OutDir must be inside the workspace: $outPath"
    }
    $outPrefix = $outPath.TrimEnd('\') + '\'
    $modelsPrefix = $modelsFull.TrimEnd('\') + '\'
    if ($modelsFull.Equals($outPath, [StringComparison]::OrdinalIgnoreCase) -or
        $modelsFull.StartsWith($outPrefix, [StringComparison]::OrdinalIgnoreCase) -or
        $outPath.StartsWith($modelsPrefix, [StringComparison]::OrdinalIgnoreCase)) {
        throw "Models ($modelsFull) and OutDir ($outPath) must not overlap."
    }

    $files = [ordered]@{
        'boundary/config.json'        = "$BoundaryModel/config.json"
        'boundary/lexicon.json'       = "$BoundaryModel/lexicon.json"
        'boundary/boundary.int8.onnx' = "$BoundaryModel/boundary.int8.onnx"
        'tagger/config.json'          = "$TaggerModel/config.json"
        'tagger/tagger.int8.onnx'     = "$TaggerModel/tagger.int8.onnx"
        'lm/config.json'              = "$LmModel/config.json"
        'lm/syllables.json'           = "$LmModel/syllables.json"
        'lm/lm.int8.onnx'             = "$LmModel/lm.int8.onnx"
    }
    foreach ($f in $files.Values) {
        if (-not (Test-Path -LiteralPath (Join-Path $modelsFull $f))) {
            throw "Missing model file $f under $modelsFull."
        }
    }
    $license = Join-Path $modelsFull 'LICENSE'
    if (-not (Test-Path -LiteralPath $license)) {
        throw 'The model archive must include its LICENSE.'
    }
    $weightsFull = $weightsResolved
    if ($weightsFull) {
        if (-not (Test-Path -LiteralPath $weightsFull)) {
            throw "Missing weights file: $weightsFull"
        }
        if ($weightsFull.StartsWith($outPrefix, [StringComparison]::OrdinalIgnoreCase)) {
            throw "Weights ($weightsFull) must not be inside OutDir ($outPath)."
        }
    }

    if (Test-Path -LiteralPath $outPath) { Remove-Item -LiteralPath $outPath -Recurse -Force }
    foreach ($k in $files.Keys) {
        $dest = Join-Path $outPath "models/$k"
        New-Item -ItemType Directory -Force (Split-Path $dest) | Out-Null
        Copy-Item -LiteralPath (Join-Path $modelsFull $files[$k]) -Destination $dest
    }
    $collocSrc = Join-Path $modelsFull "$LmModel/collocations.bin"
    if (Test-Path -LiteralPath $collocSrc) {
        Copy-Item -LiteralPath $collocSrc -Destination (Join-Path $outPath 'models/lm/collocations.bin')
    }
    if ($weightsFull) {
        Copy-Item -LiteralPath $weightsFull -Destination (Join-Path $outPath 'models/weights.json')
    } elseif (Test-Path -LiteralPath (Join-Path $modelsFull 'weights.json')) {
        Copy-Item -LiteralPath (Join-Path $modelsFull 'weights.json') -Destination (Join-Path $outPath 'models/weights.json')
    }
    New-Item -ItemType Directory -Force (Join-Path $outPath 'licenses') | Out-Null
    Copy-Item -LiteralPath $license -Destination (Join-Path $outPath 'licenses/vimek-models.txt')
    $mb = [math]::Round(((Get-ChildItem -Recurse -File $outPath | Measure-Object Length -Sum).Sum) / 1MB, 1)
    Write-Host "Prepared $OutDir ($mb MB)."
} finally { Pop-Location }
