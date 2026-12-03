# Puts the AI suggestion models where VIMEK reads them: dist/suggest/models/{boundary,tagger,lm}.
# package-windows.ps1 then ships the folder next to VIMEK64.exe.
#
#   ./scripts/prepare-suggest-models.ps1 -Models .build/models
#
# -Models: the extracted suggest-models-2 release asset (or a vi-restore-llm runs folder) holding
#   ds-boundary-v2/{config.json,lexicon.json,boundary.int8.onnx}, ds-tagger-large/{config.json,
#   tagger.int8.onnx} and ds-syllable-lm/{config.json,syllables.json,lm.int8.onnx}.
param(
    [Parameter(Mandatory)] [string]$Models,
    [string]$OutDir = 'dist/suggest'
)
$ErrorActionPreference = 'Stop'
$vimekRoot = Split-Path -Parent $PSScriptRoot
Push-Location $vimekRoot
try {
    $files = [ordered]@{
        'boundary/config.json'        = 'ds-boundary-v2/config.json'
        'boundary/lexicon.json'       = 'ds-boundary-v2/lexicon.json'
        'boundary/boundary.int8.onnx' = 'ds-boundary-v2/boundary.int8.onnx'
        'tagger/config.json'          = 'ds-tagger-large/config.json'
        'tagger/tagger.int8.onnx'     = 'ds-tagger-large/tagger.int8.onnx'
        'lm/config.json'              = 'ds-syllable-lm/config.json'
        'lm/syllables.json'           = 'ds-syllable-lm/syllables.json'
        'lm/lm.int8.onnx'             = 'ds-syllable-lm/lm.int8.onnx'
    }
    foreach ($f in $files.Values) { if (-not (Test-Path -LiteralPath (Join-Path $Models $f))) { throw "Missing model file $f under $Models." } }
    $outPath = [IO.Path]::GetFullPath((Join-Path $vimekRoot $OutDir))
    if (-not $outPath.StartsWith([IO.Path]::GetFullPath($vimekRoot).TrimEnd('\') + '\', [StringComparison]::OrdinalIgnoreCase)) { throw "OutDir must be inside the workspace: $outPath" }
    if (Test-Path -LiteralPath $outPath) { Remove-Item -LiteralPath $outPath -Recurse -Force }
    foreach ($k in $files.Keys) {
        $dest = Join-Path $outPath "models/$k"
        New-Item -ItemType Directory -Force (Split-Path $dest) | Out-Null
        Copy-Item -LiteralPath (Join-Path $Models $files[$k]) -Destination $dest
    }
    $license = Join-Path $Models 'LICENSE'
    if (-not (Test-Path -LiteralPath $license)) { throw 'The model archive must include its LICENSE.' }
    New-Item -ItemType Directory -Force (Join-Path $outPath 'licenses') | Out-Null
    Copy-Item -LiteralPath $license -Destination (Join-Path $outPath 'licenses/vi-restore-llm-models.txt')
    $mb = [math]::Round(((Get-ChildItem -Recurse -File $outPath | Measure-Object Length -Sum).Sum) / 1MB, 1)
    Write-Host "Prepared $OutDir ($mb MB)."
} finally { Pop-Location }
