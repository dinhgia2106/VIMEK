# VIMEK — Attribution

VIMEK is developed and maintained by **GrazT**.
Copyright © 2026 GrazT.

VIMEK (version 0.3.0 and later) is new code written in Rust by GrazT. It contains no code from
OpenKey or any other input method: the engine was written from Vietnamese orthography and VIMEK's
own behaviour specification ([docs/spec/engine.md](docs/spec/engine.md)), and its acceptance tests
were written independently from that specification. Versions up to 0.2.0 were based on OpenKey
and are still available, under their own license, in the Git history and earlier releases.

VIMEK is licensed under the [PolyForm Noncommercial License 1.0.0](LICENSE.md): you may use,
change and share it for any noncommercial purpose.

Required Notice: Copyright (C) 2026 GrazT (https://github.com/dinhgia2106/VIMEK)

## Third-party components

The Rust crates VIMEK depends on are listed in `Cargo.lock`; their licenses (MIT, Apache-2.0,
BSD, Zlib and similar permissive licenses) allow this use. The control panel uses the Segoe UI
font installed with Windows; it is not distributed with VIMEK.

The Windows x64 package includes the AI suggestion models in `suggest/models/` by GrazT,
licensed under the PolyForm Noncommercial License 1.0.0 (the text is in
`suggest/licenses/vimek-models.txt`; copies received earlier under the MIT License remain under
it), and ONNX Runtime (MIT; see `native-licenses/`). The models were trained on sentence pairs
derived from [WanJuan-Vietnamese](https://huggingface.co/datasets/opendatalab/WanJuan-Vietnamese),
the Vietnamese subset of WanJuan3.0 by OpenDataLab (Shanghai AI Laboratory), licensed under
[CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) (Yu et al., 2025,
arXiv:2501.14506), together with curated multi-domain and conversational Vietnamese text; the
training corpora are not distributed with VIMEK.

The native suggestion backend ports the inference pipeline from vi-restore-llm by GrazT and
uses ONNX Runtime through the Rust `ort` crate. Native builds carry runtime
license texts in `native-licenses/`. Its generated Unicode property/mapping tables use the
Unicode Character Database, as documented in `crates/vimek-onnx/src/unicode.rs`.
The Unicode permission notice is in `crates/vimek-onnx/UNICODE-LICENSE.txt` and is copied into
native build packages.
