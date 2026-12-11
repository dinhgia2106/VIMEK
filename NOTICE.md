# VIMEK — Attribution

VIMEK is developed and maintained by **GrazT**.
Copyright © 2026 GrazT.

VIMEK (version 0.3.0 and later) is new code written in Rust by GrazT. It contains no code from
OpenKey or any other input method: the engine was written from Vietnamese orthography and VIMEK's
own behaviour specification, and its acceptance tests were written independently from that
specification. Versions up to 0.2.0 were based on OpenKey and licensed under the GNU General
Public License v3.0; their corresponding source code is available on request for at least three
years after their last distribution: open an issue at https://github.com/dinhgia2106/VIMEK/issues.

VIMEK is proprietary software licensed under the [VIMEK Software License 1.0](LICENSE.md): you may
use it free of charge for personal non-commercial use and non-profit educational or academic
research, and share unmodified official packages for those non-commercial purposes. Any commercial
or enterprise use requires a separate written license (contact grazt@vimek.vn). Reverse engineering,
decompilation, decryption, and extraction are prohibited. VIMEK's source code is not published.

Required Notice: Copyright (C) 2026 GrazT (https://vimek.vn)

## Third-party components

The Android app includes ONNX Runtime (MIT), AndroidX and Material Components for Android (Apache
License 2.0), and icons from [Material Symbols](https://github.com/google/material-design-icons) by
Google (Apache License 2.0). The AI suggestion package it downloads is the same as the one in the
Windows x64 package and comes under the same VIMEK Model License 2.0, with its license text inside.

The Rust crates VIMEK is built with are under MIT, Apache-2.0, BSD, Zlib and similar permissive
licenses, which allow this use. The control panel uses the Segoe UI
font installed with Windows; it is not distributed with VIMEK.

The Windows x64 package includes the AI suggestion models in `suggest/models/` by GrazT,
licensed under the **VIMEK Model License 2.0** (the text is in `suggest/licenses/vimek-models.txt`):
they may be used only inside an unmodified official VIMEK package, for personal non-commercial or
non-profit educational/research use, and may not be decrypted, extracted, or reverse engineered.
Commercial and enterprise use requires a separate license (contact grazt@vimek.vn). Copies received
with earlier releases up to 2.0.2 remain under the license they came with (VIMEK Model License 1.0,
PolyForm Noncommercial 1.0.0, or MIT before that). The
package also includes ONNX Runtime (MIT; see `native-licenses/`). The models were trained on data
derived from [WanJuan-Vietnamese](https://huggingface.co/datasets/opendatalab/WanJuan-Vietnamese),
the Vietnamese subset of WanJuan3.0 by OpenDataLab (Shanghai AI Laboratory), licensed under
[CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) (Yu et al., 2025,
arXiv:2501.14506), together with OpenAssistant (`OpenAssistant/oasst1`, `OpenAssistant/oasst2`, and `llm-jp/oasst1-21k-ja`,
Apache License 2.0), AllenAI C4 (ODC-By-1.0), and curated multi-domain and conversational text;
the training corpora are not distributed with VIMEK.

Multilingual dictionary data derives in part from [OpenCC](https://github.com/BYVoid/OpenCC)
(Copyright 2010-2020 Carbo Kuo and contributors, Apache License 2.0; license text in
`suggest/licenses/apache-2.0.txt`) and the open-source dictionary data of
[Google Mozc](https://github.com/google/mozc) (BSD 3-Clause License), which incorporates lexical
entries from `mecab-ipadic-2.7.0` (IPAdic) and the Okinawa Dictionary (Public Domain). Per the
Mozc BSD 3-Clause license and IPAdic distribution terms, the required notices are reproduced below:

```text
Copyright 2010-2018, Google Inc.
All rights reserved.

Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions are
met:

    * Redistributions of source code must retain the above copyright
notice, this list of conditions and the following disclaimer.
    * Redistributions in binary form must reproduce the above
copyright notice, this list of conditions and the following disclaimer
in the documentation and/or other materials provided with the
distribution.
    * Neither the name of Google Inc. nor the names of its
contributors may be used to endorse or promote products derived from
this software without specific prior written permission.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS
"AS IS" AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT
LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR
A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT
OWNER OR CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL,
SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT
LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES; LOSS OF USE,
DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY
THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT
(INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE
OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
```

```text
Copyright 2000, 2001, 2002, 2003 Nara Institute of Science
and Technology.  All Rights Reserved.

Use, reproduction, and distribution of this software is permitted.
Any copy of this software, whether in its original form or modified,
must include both the above copyright notice and the following
paragraphs.

Nara Institute of Science and Technology (NAIST),
the copyright holders, disclaims all warranties with regard to this
software, including all implied warranties of merchantability and
fitness, in no event shall NAIST be liable for
any special, indirect or consequential damages or any damages
whatsoever resulting from loss of use, data or profits, whether in an
action of contract, negligence or other tortuous action, arising out
of or in connection with the use or performance of this software.

A large portion of the dictionary entries
originate from ICOT Free Software.  The following conditions for ICOT
Free Software applies to the current dictionary as well.

Each User may also freely distribute the Program, whether in its
original form or modified, to any third party or parties, PROVIDED
that the provisions of Section 3 ("NO WARRANTY") will ALWAYS appear
on, or be attached to, the Program, which is distributed substantially
in the same form as set out herein and that such intended
distribution, if actually made, will neither violate or otherwise
contravene any of the laws and regulations of the countries having
jurisdiction over the User or the intended distribution itself.

NO WARRANTY

The program was produced on an experimental basis in the course of the
research and development conducted during the project and is provided
to users as so produced on an experimental basis.  Accordingly, the
program is provided without any warranty whatsoever, whether express,
implied, statutory or otherwise.  The term "warranty" used herein
includes, but is not limited to, any warranty of the quality,
performance, merchantability and fitness for a particular purpose of
the program and the nonexistence of any infringement or violation of
any right of any third party.

Each user of the program will agree and understand, and be deemed to
have agreed and understood, that there is no warranty whatsoever for
the program and, accordingly, the entire risk arising from or
otherwise connected with the program is assumed by the user.

Therefore, neither ICOT, the copyright holder, or any other
organization that participated in or was otherwise related to the
development of the program and their respective officials, directors,
officers and other employees shall be held liable for any and all
damages, including, without limitation, general, special, incidental
and consequential damages, arising out of or otherwise in connection
with the use or inability to use the program or any product, material
or result produced or otherwise obtained by using the program,
regardless of whether they have been advised of, or otherwise had
knowledge of, the possibility of such damages at any time during the
project or thereafter.  Each user will be deemed to have agreed to the
foregoing by his or her commencement of use of the program.  The term
"use" as used herein includes, but is not limited to, the use,
modification, copying and distribution of the program and the
production of secondary products from the program.

In the case where the program, whether in its original form or
modified, was distributed or delivered to or received by a user from
any person, organization or entity other than ICOT, unless it makes or
grants independently of ICOT any specific warranty to the user in
writing, such person, organization or entity, will also be exempted
from and not be held liable to the user for any such damages as noted
above as far as the program is concerned.
```

The AI suggestion engine uses ONNX Runtime through the Rust `ort` crate, and its Unicode
property/mapping tables use the Unicode Character Database. The Windows x64 package carries the
runtime license texts, including the Unicode permission notice, in `native-licenses/`.
