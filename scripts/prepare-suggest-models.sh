#!/usr/bin/env bash
# Places AI suggestion models into dist/suggest/models/{boundary,tagger,lm} for macOS packaging.
#
#   ./scripts/prepare-suggest-models.sh --models .build/models
set -euo pipefail

MODELS=""
OUT_DIR="dist/suggest"
BOUNDARY_MODEL="ds-boundary-v4"
TAGGER_MODEL="ds-tagger-v7-sfcrf"
LM_MODEL="ds-syllable-lm-v7"
WEIGHTS=""

while [[ $# -gt 0 ]]; do
  case "$1" in
    --models) MODELS="$2"; shift 2 ;;
    --out-dir) OUT_DIR="$2"; shift 2 ;;
    --boundary-model) BOUNDARY_MODEL="$2"; shift 2 ;;
    --tagger-model) TAGGER_MODEL="$2"; shift 2 ;;
    --lm-model) LM_MODEL="$2"; shift 2 ;;
    --weights) WEIGHTS="$2"; shift 2 ;;
    *) echo "Unknown argument: $1" >&2; exit 2 ;;
  esac
done

if [[ -z "$MODELS" ]]; then
  echo "Pass --models <extracted suggest-models directory>." >&2
  exit 2
fi

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
MODELS_FULL="$(cd "$MODELS" && pwd)"
OUT_FULL="$ROOT/$OUT_DIR"

case "$OUT_FULL" in
  "$ROOT"/*) ;;
  *) echo "OutDir must be inside workspace: $OUT_FULL" >&2; exit 1 ;;
esac

if [[ "$MODELS_FULL" == "$OUT_FULL" || "$MODELS_FULL" == "$OUT_FULL"/* || "$OUT_FULL" == "$MODELS_FULL"/* ]]; then
  echo "Models ($MODELS_FULL) and OutDir ($OUT_FULL) must not overlap." >&2
  exit 1
fi

FILES=(
  "boundary/config.json:$BOUNDARY_MODEL/config.json"
  "boundary/lexicon.json:$BOUNDARY_MODEL/lexicon.json"
  "boundary/boundary.int8.onnx:$BOUNDARY_MODEL/boundary.int8.onnx"
  "tagger/config.json:$TAGGER_MODEL/config.json"
  "tagger/tagger.int8.onnx:$TAGGER_MODEL/tagger.int8.onnx"
  "lm/config.json:$LM_MODEL/config.json"
  "lm/syllables.json:$LM_MODEL/syllables.json"
  "lm/lm.int8.onnx:$LM_MODEL/lm.int8.onnx"
)

for pair in "${FILES[@]}"; do
  src="${pair#*:}"
  if [[ ! -f "$MODELS_FULL/$src" ]]; then
    echo "Missing model file $src under $MODELS_FULL." >&2
    exit 1
  fi
done

if [[ ! -f "$MODELS_FULL/LICENSE" ]]; then
  echo "Model archive must include its LICENSE." >&2
  exit 1
fi

rm -rf "$OUT_FULL"
for pair in "${FILES[@]}"; do
  dst="${pair%%:*}"
  src="${pair#*:}"
  mkdir -p "$(dirname "$OUT_FULL/models/$dst")"
  cp "$MODELS_FULL/$src" "$OUT_FULL/models/$dst"
done

if [[ -f "$MODELS_FULL/$LM_MODEL/collocations.bin" ]]; then
  cp "$MODELS_FULL/$LM_MODEL/collocations.bin" "$OUT_FULL/models/lm/collocations.bin"
fi

if [[ -n "$WEIGHTS" ]]; then
  if [[ ! -f "$WEIGHTS" ]]; then
    echo "Missing weights file: $WEIGHTS" >&2
    exit 1
  fi
  cp "$WEIGHTS" "$OUT_FULL/models/weights.json"
elif [[ -f "$MODELS_FULL/weights.json" ]]; then
  cp "$MODELS_FULL/weights.json" "$OUT_FULL/models/weights.json"
fi

mkdir -p "$OUT_FULL/licenses"
cp "$MODELS_FULL/LICENSE" "$OUT_FULL/licenses/vimek-models.txt"
echo "Prepared $OUT_DIR."
