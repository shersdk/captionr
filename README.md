# Captionr

Captionr is a Linux desktop application for live captions. It captures speech
from a microphone, system audio, or both, displays the latest captions in an
overlay that allows pointer input to pass through, and stores completed sessions
locally for export. Speech recognition runs locally, and Captionr does not
record audio.

![Captionr main window](docs/screenshots/main.png)

Release notes are in [CHANGELOG.md](CHANGELOG.md).

## Features

* **Live overlay.** The overlay displays the latest one to three caption lines
  above other applications. It never takes keyboard focus, and pointer input
  passes through to the desktop. Font size, width, opacity, position, line
  count, monitor, quiet collapse, high contrast, and reduced motion are
  configurable. Captions use sentence blocks by default, replacing the whole
  block when a sentence is finalized. Select Streaming in Settings to update
  captions as words are recognized. Choose **Move & resize on screen** in
  Settings to drag the overlay and resize the caption panel directly.
* **Audio capture.** Captionr accepts a microphone, system audio from the
  desktop output, or a mix of both. Configured devices are remembered.
* **Languages.** TinyASR language packs cover 75 languages and scripts. The
  default pack includes English, Spanish, Italian, and Portuguese. Additional
  packs can be downloaded from the Models page with resume support and SHA256
  verification.
* **Shortcut and tray.** A global shortcut toggles captions. The tray menu can
  start or stop captions, open the app, hide or move the overlay, or quit
  Captionr. On KDE Wayland the shortcut is registered directly with KDE's
  global shortcut service. Other Wayland desktops use the XDG GlobalShortcuts
  portal, and X11 uses a native key grab.
* **Sessions.** Caption words, timings, source, and language are stored locally
  in SQLite. Sessions can be searched, renamed, deleted, copied, and exported to
  SRT, WebVTT, or plain text. Empty sessions are deleted automatically.

## Installation

Release packages are available from GitHub Releases:

* `Captionr_<version>_amd64.deb` for Debian and Ubuntu.
* `Captionr_<version>_amd64.AppImage` for other Linux distributions.

Install the Debian package and launch Captionr:

```bash
sudo apt install ./Captionr_1.0.0_amd64.deb
captionr
```

Run the AppImage:

```bash
chmod +x Captionr_1.0.0_amd64.AppImage
./Captionr_1.0.0_amd64.AppImage
```

The Debian package and AppImage include the default language pack and Silero
VAD, so initial setup can be completed without a network connection.

Captionr requires a running PulseAudio server or PipeWire's PulseAudio
compatibility. On Wayland, full overlay support requires a compositor that
implements the wlr layer shell protocol. KDE Plasma is the tested compositor.
When the packaged desktop entry is not installed, Captionr writes a hidden entry
to `~/.local/share/applications` so the GlobalShortcuts portal can identify the
app.

## First launch

Setup asks which audio source to capture, which language pack to use, and how
captions should look. The default toggle shortcut is `Ctrl+Alt+C`. On KDE
Wayland, the shortcut is registered directly through KDE's global shortcut
service, so no additional confirmation dialog is needed. On other Wayland
desktops, the portal may ask for confirmation once.

To change or restore the key, open **Settings → Shortcut**. On X11, edit the
preferred shortcut there. On Wayland, use the shortcut button to open the
desktop's shortcut settings.

## Using Captionr

1. Start captions from the **Live** page, the tray menu, or the global shortcut.
2. Speak or play audio. The overlay updates during speech and collapses to a
   small "Captions on" indicator when the audio is quiet.
3. Stop captions with the same shortcut. The finalized words are saved in
   **Sessions** when history is enabled.

The main window contains the following pages:

* **Live:** Start and stop captions, choose the audio source and language, view
  the live transcript, and check shortcut status.
* **Sessions:** Browse local history, search, copy, and export captions.
* **Models:** Download, remove, and activate language packs.
* **Settings:** Configure audio devices, caption updates, overlay appearance,
  shortcuts, history, startup, and updates.
* **About:** View privacy information, license details, credits, diagnostics, and
  release checks.

## Privacy and security

* Speech recognition runs locally through TinyASR.
* Audio buffers are processed in memory and discarded. Captionr does not record
  audio or video.
* Caption text is stored in `captionr.sqlite3` under the app's data directory
  only when session saving is enabled.
* Captionr does not use analytics, accounts, remote logging, or telemetry.
* The only network requests are downloads of language packs from the pinned
  TinyASR revision on Hugging Face and optional update checks against the public
  GitHub Releases API.
* Language packs are verified against SHA256 hashes in the bundled manifest.
* The app's webview uses a restrictive Content Security Policy and loads only
  local application assets.
* URLs opened from the app are restricted to Captionr and TinyASR project pages.
  File manager opens are limited to Captionr's data directories.

## Platform support

Captionr 1.0.0 supports Linux. It is tested on Ubuntu 26.04 with KDE Plasma 6.6
on Wayland and PipeWire's PulseAudio compatibility. X11 is supported as a
fallback and is tested on a virtual display. Other Wayland compositors that
implement the wlr layer shell protocol may work, but they are not tested. GNOME
is not supported.

## Limitations

* Captionr recognizes one language per session. It does not detect the language
  automatically, separate speakers, translate, or switch languages within a
  session.
* Captionr is a caption viewer, not a dictation tool. It does not type into
  other applications.
* Audio and video are not recorded, and existing media cannot be imported.
* Cue editing is not available inside the app. Export to SRT or WebVTT and edit
  with another tool.
* Update checks show release notes and a link to the release page. Updates are
  not downloaded or installed automatically.
* KDE Wayland uses KDE's global shortcut service for the toggle action. Other
  Wayland desktops use the XDG GlobalShortcuts portal. If the shortcut is
  unassigned, set it in Settings → Shortcut.
* System audio device names and availability come from PulseAudio and can vary
  by output.

## Development

### Requirements

* Rust 1.100.1 with the `clippy` and `rustfmt` components, as specified in
  `rust-toolchain.toml`.
* Node.js 24 and pnpm 12.30.1.
* Linux build and runtime libraries:
  `libwebkit2gtk-4.1-dev`, `libgtk-3-dev`, `libgtk-layer-shell-dev`,
  `libpulse-dev`, `libayatana-appindicator3-dev`, `libxdo-dev`, `librsvg2-dev`,
  `librsvg2-bin`, `patchelf`, and `build-essential`.
* A PulseAudio or PipeWire session for live caption tests.
* The pinned model assets, fetched by `scripts/fetch_models.sh`, are required
  to compile the Tauri crate and build release packages.

### Commands

```bash
pnpm install
pnpm build

# Run the app
pnpm tauri dev

# Fetch the pinned default model and Silero VAD into ./models
bash scripts/fetch_models.sh

# Run tests and lints
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings

# Regenerate the Vector C exports and app icons
bash scripts/export_brand_assets.sh

# Build .deb and AppImage packages
pnpm tauri build
```

Captionr stores application data in the XDG directories for the current user.
To isolate a test run, set `CAPTIONR_HOME` to a directory. Captionr uses
`config/`, `data/`, and `state/` beneath that directory. `CAPTIONR_MODEL_DIR`
can point to an additional set of model files. Tests that require an audio
server are skipped automatically when no PulseAudio or PipeWire session is
available.

### Repository layout

```text
crates/caption-core/       ASR engine worker, caption projection, cue export, SQLite, models, settings
crates/caption-audio/      PulseAudio/PipeWire capture and device inventory
crates/caption-platform/   layer shell FFI, KGlobalAccel, GlobalShortcuts portal, screen lock watcher
src-tauri/                 Tauri app: controller, commands, tray, overlay, windows, packaging
src/                       React UI: live, sessions, models, settings, onboarding, overlay
branding/                  Vector C mark, variants, exports, and usage notes
scripts/                   model fetch and verify, brand export, and manifest generation
```

## License

Captionr is licensed under the GNU General Public License version 3 or later.
The TinyASR runtime and model files are also licensed under the GNU GPL version
3 or later with an additional app store permission. See [LICENSE](LICENSE) and
[LICENSE-EXCEPTION.md](LICENSE-EXCEPTION.md).

Credits for third party components, including Silero VAD (MIT), YODAS v3 (CC BY
3.0), and runtime libraries, are in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

Because Captionr is GPL software, any binary distribution must be accompanied by
the complete corresponding source.
