# Copyright (C) 2026 GrazT. SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
"""Entry point of vimek-suggest.exe, the bundled suggestion server.

VIMEK starts it when "Gợi ý dấu bằng AI" is on. It runs `virestore.serve` from
vi-restore-llm on onnxruntime only (no PyTorch), with the models next to the exe:

    models/tagger/    config.json, tagger.int8.onnx
    models/boundary/  config.json, lexicon.json, boundary.int8.onnx

Arguments are passed to virestore.serve after these defaults, so `--port` and `--threads` can be
overridden. Built by scripts/build-suggest-server.ps1.
"""

import os
import sys


def main() -> None:
    here = os.path.dirname(os.path.abspath(sys.executable if getattr(sys, "frozen", False) else __file__))
    models = os.path.join(here, "models")
    extra = []
    lm = os.path.join(models, "lm")
    if os.path.isfile(os.path.join(lm, "config.json")):
        if os.path.isfile(os.path.join(lm, "lm.cached.int8.onnx")):
            extra += ["--lm", lm, "--lm-onnx", "lm.cached.int8.onnx", "--lm-cache"]
        else:
            extra += ["--lm", lm, "--lm-onnx", "lm.int8.onnx"]
    if os.path.isfile(os.path.join(models, "fuzzy.enabled")):
        extra += ["--fuzzy"]
    weights = os.path.join(models, "weights.json")
    if os.path.isfile(weights):
        extra += ["--weights", weights]
    local = os.environ.get("LOCALAPPDATA")
    if local and not os.path.isfile(os.path.join(models, "personalization.disabled")):
        extra += ["--history", os.path.join(local, "VIMEK", "suggest-history.json")]
    sys.argv = [sys.argv[0],
                "--model", "tagger-onnx", "--tagger", os.path.join(models, "tagger"), "--onnx-file", "tagger.int8.onnx",
                "--boundary", os.path.join(models, "boundary"), "--boundary-onnx", "boundary.int8.onnx",
                "--threads", str(min(4, os.cpu_count() or 1)), "--stdlib",
                *extra,
                *sys.argv[1:]]
    from virestore.serve import main as serve

    serve()


if __name__ == "__main__":
    main()
