# Captionr

Real-time, on-device captions for the Linux desktop, with a click-through
caption overlay, microphone/system-audio capture, local session history, and
SRT/VTT/TXT export.

**Status:** `1.0.0` — Linux desktop release (KDE Plasma Wayland is the primary
target; X11 is the fallback). Captionr runs entirely on the computer. It has no
accounts, cloud, telemetry, or audio recording.

The product and architecture brief lives in [PLAN.md](PLAN.md). Release notes
are in [CHANGELOG.md](CHANGELOG.md).

![Captionr main window](docs/screenshots/main.png)

## What it does

- **Live overlay** — the latest 1–3 caption lines float above other windows,
  never take keyboard focus, and pass mouse clicks through. Font size, width,
  opacity, position, line count, monitor, quiet-state collapse, high contrast,
  and reduced motion are configurable. Choose **Move & resize on screen** in
  Settings to drag the live overlay and resize the caption panel directly.
- **Audio sources** — microphone, system audio (desktop output, via the
  PulseAudio/PipeWire monitor), or both mixed. Configured devices are remembered.
- **Languages** — TinyASR packs cover 75 languages/scripts. English, Spanish,
  Italian, and Portuguese ship in the default pack; other packs download in-app
  with resume, progress, and checksum verification.
- **Hotkey and tray** — a global shortcut toggles captions. The tray menu can
  also start/stop them, open the app, hide or move the overlay, or quit. On KDE
  Wayland the default shortcut is registered directly with KDE's global
  shortcut service; other Wayland desktops use the XDG GlobalShortcuts portal,
  and X11 uses a native key grab.
- **Sessions** — caption words, timings, source, and language are stored
  locally in SQLite. Search, rename, delete, copy, and export to SRT, WebVTT, or
  plain text. Empty sessions are discarded.
- **Privacy** — audio stays in memory and is never written to disk. Caption
  text is only stored when "Save caption sessions" is enabled. The only network
  requests are explicit language-pack downloads and optional GitHub release
  checks.
- **One-click install support** — the Debian package bundles the English pack
  and Silero VAD, so first-run setup works offline. The AppImage bundles the
  same assets.

## Install

Tagged builds produce two Linux artifacts under `target/release/bundle/`
(and are uploaded by CI); attach them to a GitHub Release when publishing:

- `Captionr_<version>_amd64.deb` — Debian/Ubuntu package.
- `Captionr_<version>_amd64.AppImage` — portable executable.

For the `.deb`:

```bash
sudo apt install ./Captionr_1.0.0_amd64.deb
captionr
```

For the AppImage:

```bash
chmod +x Captionr_1.0.0_amd64.AppImage
./Captionr_1.0.0_amd64.AppImage
```

Captionr needs a working PulseAudio server or PipeWire's PulseAudio
compatibility. On Wayland, a compositor with `wlr-layer-shell` support (KDE
Plasma is the tested one) gives the full overlay experience. The app creates a
hidden desktop entry in `~/.local/share/applications` when the packaged one is
not installed, so the GlobalShortcuts portal can find its app ID.

## First run

Captionr's setup asks where it should listen, which language pack to use, and
how captions should look. The default toggle shortcut is `Ctrl+Alt+C`. On KDE
Wayland it is installed directly through KDE's global shortcut service, so
there is no extra confirmation dialog. On other Wayland desktops the portal may
ask for confirmation; accept it once. To change or restore the key, open
**Settings → Shortcut** and use the shortcut/change button, or use your
desktop's shortcut settings directly.

## Using Captionr

1. Start captions from the **Live** page, the tray, or the shortcut.
2. Speak or play audio. The overlay updates while speech is recognized and
   collapses to a small "Captions on" pill when the stream is quiet.
3. Stop with the same shortcut. The finalized words are saved to **Sessions**
   if history is enabled.

The main window has five sections:

| Page | Purpose |
| --- | --- |
| Live | Start/stop, source and language, live transcript, shortcut status |
| Sessions | Local history, search, copy, SRT/VTT/TXT export |
| Models | Download, remove, and activate language packs |
| Settings | Audio devices, overlay style, shortcut, history, startup, updates |
| About | Privacy, license, credits, diagnostics, release checks |

## Privacy and security

- Speech recognition runs locally using TinyASR.
- Audio buffers are processed in memory and dropped; Captionr does not record
  audio or video.
- Caption text is stored in `captionr.sqlite3` under the app's data directory
  only when session saving is enabled.
- No analytics, account, remote logging, or telemetry.
- The only outbound requests are:
  - language-pack downloads from the pinned TinyASR revision on Hugging Face;
  - optional update checks against the public GitHub Releases API.
- Language packs are verified against SHA-256 hashes from the bundled manifest.
- The app's webview uses a restrictive Content Security Policy and only
  loads local application assets.
- URLs opened from the app are restricted to Captionr/TinyASR project pages;
  file-manager opens are restricted to Captionr's own data directories.

## Supported platform

**Linux 1.0** — tested on Ubuntu 26.04 with KDE Plasma 6.6 Wayland and PulseAudio
(through PipeWire's PulseAudio protocol). X11 fallback is implemented and
exercised on a virtual display. Other layer-shell Wayland compositors are
best-effort; GNOME is not part of the tested support matrix.

Windows and macOS are follow-up adapters. They are not part of this release.

## Known limitations

- One language per session; there is no auto language detection, speaker
  diarization, translation, or code-switching.
- Captionr is a caption viewer, not a dictation tool: it never injects text into
  another application.
- No audio/video recording or importing existing media.
- No in-app cue editing; export and edit SRT/VTT externally if needed.
- Update checks notify and link to the release notes. Captionr does not
  automatically download or install an update.
- KDE Wayland uses KDE's global shortcut service for the toggle action. Other
  Wayland desktops use the XDG GlobalShortcuts portal; if one leaves the
  shortcut unassigned, assign it from Settings → Shortcut.
- System-audio device names and availability come from the PulseAudio server
  and can differ between headphones, speakers, and docks.

## Development

### Requirements

- Rust 1.100.1 with the `clippy` and `rustfmt` components (see
  `rust-toolchain.toml`)
- Node.js 24 and pnpm 12.30.1
- Linux build and runtime libraries:
  `libwebkit2gtk-4.1-dev`, `libgtk-3-dev`, `libgtk-layer-shell-dev`,
  `libpulse-dev`, `libayatana-appindicator3-dev`, `libxdo-dev`, `librsvg2-dev`,
  `librsvg2-bin`, `patchelf`, and `build-essential`
- A PulseAudio or PipeWire-Pulse session for live-caption tests
- The pinned model assets (fetched by `scripts/fetch_models.sh`) for compiling
  the Tauri crate and building release packages

### Commands

```bash
pnpm install
pnpm build                 # TypeScript check + Vite production build

# Run the app
pnpm tauri dev

# Fetch the pinned default model + Silero VAD into ./models.
# Tauri's build script verifies these resources, so fetch them before compiling
# or testing the Tauri crate.
bash scripts/fetch_models.sh

# Unit and integration tests
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings

# Regenerate Vector C PNG exports and the app/tray icon set
bash scripts/export_brand_assets.sh

# Create .deb + AppImage releases (fetches models if missing)
pnpm tauri build
```

The app stores per-user data under the XDG directories. For isolated tests,
point `CAPTIONR_HOME` at a directory; Captionr will use `config/`, `data/`, and
`state/` beneath it. `CAPTIONR_MODEL_DIR` can point at an extra bundle of
model files. An audio-server test is skipped automatically when no
PulseAudio/PipeWire session is available.

### Repository layout

```text
crates/caption-core/       ASR engine worker, caption projection, cue export, SQLite, models, settings
crates/caption-audio/      PulseAudio/PipeWire capture and device inventory
crates/caption-platform/   layer-shell FFI, KGlobalAccel, GlobalShortcuts portal, screen-lock watcher
src-tauri/                 Tauri app: controller, commands, tray, overlay, windows, packaging
src/                       React UI: live, sessions, models, settings, onboarding, overlay
branding/                  Vector C master mark, variants, exports, and usage notes
scripts/                   model fetch/verify, brand export, and manifest generation
```

## License

Captionr is licensed under **GPL-3.0-or-later**. The TinyASR runtime and model
files are also GPL-3.0-or-later with an additional app-store permission; see
[LICENSE](LICENSE) and [LICENSE-EXCEPTION.md](LICENSE-EXCEPTION.md).

Third-party credits, including Silero VAD (MIT), YODAS v3 (CC BY 3.0), and
runtime libraries, are in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

Because Captionr is GPL software, any binary distribution must be accompanied by
the complete corresponding source.
