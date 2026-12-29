# Third-party notices

Captionr is free software, licensed under GPL-3.0-or-later. See [LICENSE](LICENSE). The speech runtime and model files it uses carry an additional app-store permission; see [LICENSE-EXCEPTION.md](LICENSE-EXCEPTION.md).

## Speech runtime and models

### TinyASR

- **Component:** the TinyASR runtime and the language packs distributed with Captionr.
- **Copyright:** dkaraush and TinyASR contributors.
- **License:** GPL-3.0-or-later, with the additional app-store permission in [LICENSE-EXCEPTION.md](LICENSE-EXCEPTION.md).
- **Source:** <https://github.com/dkaraush/tinyasr>

TinyASR and its model files are the reason Captionr is distributed under GPL-3.0-or-later. The corresponding source for Captionr is this repository.

### Silero VAD

- **Component:** `silero_vad.onnx`, used for voice activity detection.
- **Copyright:** 2020-present Silero Team.
- **Source:** <https://github.com/snakers4/silero-vad>
- **License:** MIT.

```text
MIT License

Copyright (c) 2020-present Silero Team

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

### Training data

The TinyASR language models were trained primarily on **YODAS v3**, released under the CC BY 3.0 license.

- **Dataset:** <https://huggingface.co/datasets/espnet/yodas3>
- **Paper:** *YODAS v3: Over 1 Million Hours of High-Bandwidth, Stereophonic, Multilingual Speech* (<https://arxiv.org/abs/2609.29448>)

Attribution to the YODAS v3 authors and the original media creators is required by the dataset license.

## Runtime, UI, and application libraries

| Component | License | Project |
| --- | --- | --- |
| Tauri | MIT OR Apache-2.0 | <https://github.com/tauri-apps/tauri> |
| tao / wry | MIT OR Apache-2.0 | <https://github.com/tauri-apps/tao> · <https://github.com/tauri-apps/wry> |
| GTK 3 | LGPL-2.1-or-later | <https://www.gtk.org/> |
| WebKitGTK | LGPL-2.1-or-later and BSD-3-Clause | <https://webkitgtk.org/> |
| GLib / GIO | LGPL-2.1-or-later | <https://docs.gtk.org/glib/> |
| libgtk-layer-shell | MIT | <https://github.com/wmww/gtk-layer-shell> |
| libpulse (PulseAudio client) | LGPL-2.1-or-later | <https://www.freedesktop.org/wiki/Software/PulseAudio/> |
| libayatana-appindicator | LGPL-2.1-or-later / LGPL-3.0-or-later | <https://github.com/AyatanaIndicators/libayatana-appindicator> |
| React and React DOM | MIT | <https://react.dev/> |
| Lucide icons | ISC | <https://lucide.dev/> |
| Vite | MIT | <https://vite.dev/> |
| TypeScript | Apache-2.0 | <https://www.typescriptlang.org/> |
| Rust standard library and crates | Mostly MIT / Apache-2.0 / BSD-3-Clause / ISC / MPL-2.0 | exact versions and repositories are recorded in `Cargo.lock` |

Captionr's full source, build scripts, and lockfiles are distributed with the application. The complete license text for each Rust and JavaScript dependency is available from the upstream project listed in the lockfiles.

## Distribution notes

- Captionr and TinyASR are licensed under GPL-3.0-or-later. If you distribute binaries, you must also make the complete corresponding source available under the same license.
- Keep `LICENSE`, `LICENSE-EXCEPTION.md`, and this file with binary distributions.
- The GPL-3.0 license text is available at <https://www.gnu.org/licenses/gpl-3.0.html>.
