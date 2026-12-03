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

The Windows x64 package includes the AI suggestion models in `suggest/models/` (MIT, by GrazT;
the license text is in `suggest/licenses/`) and ONNX Runtime (MIT; see `native-licenses/`).

The optional native suggestion backend ports the inference pipeline from vi-restore-llm
(MIT, by GrazT) and uses ONNX Runtime through the Rust `ort` crate. Native builds carry runtime
license texts in `native-licenses/`. Its generated Unicode property/mapping tables use the
Unicode Character Database, as documented in `crates/vimek-onnx/src/unicode.rs`.
The Unicode permission notice is in `crates/vimek-onnx/UNICODE-LICENSE.txt` and is copied into
native build packages.
