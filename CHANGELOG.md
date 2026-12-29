# Changelog

## 1.0.0 — 2026-12-29

The first Linux release of Captionr. It is focused on one job: live captions
that stay readable over the desktop without getting in the way.

### Added

- Live overlay with layered click-through surface, configurable font size,
  width, opacity, line count, monitor selection, bottom/top anchoring, margins,
  metadata, quiet collapse, high contrast, and reduced motion.
- Microphone, system-audio, and combined capture through PulseAudio (including
  PipeWire's PulseAudio compatibility).
- TinyASR speech engine worker with 38 language packs across 75 languages and
  scripts. The English/Spanish/Italian/Portuguese pack and Silero VAD are
  bundled in release packages; other packs download in-app with resume,
  progress, and SHA-256 verification.
- Global toggle shortcut via KDE's global shortcut service on KDE Wayland,
  the XDG GlobalShortcuts portal on other Wayland desktops, and a native grab
  on X11, with recovery controls in Settings when the desktop leaves the
  shortcut unassigned.
- Tray controls for starting/stopping captions, opening the app, hiding the
  overlay, and quitting.
- Local SQLite session history with search, rename, delete, copy, and SRT,
  WebVTT, and TXT export. Empty sessions are automatically discarded.
- First-run onboarding, model manager, audio-device picker, settings with
  automatic saving, and About/diagnostics page.
- A refreshed minimal interface with a charcoal and violet palette, an icon-rail
  navigation bar, flatter cards, compact page headers, and restyled onboarding,
  sessions, models, settings, About, dialogs, and overlay surfaces.
- On-screen overlay layout editing: drag to move the caption panel, drag its
  right edge to resize it, and save from the overlay. Layout editing is
  available from **Settings → Caption overlay**, the tray menu, and
  `captionr --edit-overlay`.
- Sentence block caption mode, now the default. The overlay shows completed
  caption blocks and replaces a block when the next sentence is finalized.
  Streaming updates remain available in Settings, and the status row is hidden
  while sentence blocks are selected.
- Horizontal overlay offset and a wider range of caption width and vertical
  placement controls.
- A refined dark Vector C app icon with a violet caption node. The master SVG,
  grayscale variant, and PNG exports live under `branding/vector-c/`; the app
  sidebar, onboarding header, loading screen, tray, and package icons use it.
- Crash recovery for active sessions; lock-screen pause via a persistent D-Bus
  watcher; graceful SIGINT/SIGTERM shutdown that finalizes the active session.
- Bundled GPL and third-party license notices, branded icons, Debian package,
  and AppImage packaging configuration.
- Strict Content Security Policy, restricted opener commands, and isolated
  `CAPTIONR_HOME` support for tests.
- GitHub Actions CI for frontend checks, workspace tests, and clippy.

### Fixed

- Saving overlay-related settings before the caption overlay has been shown no
  longer triggers a background GTK panic.
- On Wayland, the window's application ID now matches the installed
  `Captionr.desktop` entry, so KDE taskbars and title bars show the Captionr
  icon instead of the generic Wayland fallback.
- The caption overlay now spans the selected monitor and centers its panel
  correctly; previously it was constrained to an 1180px-wide window and could
  appear left-aligned.
- On KDE Wayland, `Ctrl+Alt+C` is registered directly and works without
  accepting a global-shortcuts confirmation dialog.
- The full-monitor overlay now sets an empty GTK input region rather than
  relying on a GdkWindow shape that Wayland discards when the surface is
  recreated. Clicks pass through again after captions start and after layout
  editing.
- KDE global shortcut actions are re-asserted as active on every launch, so
  toggling keeps working after using the layout editor.

### Notes

- Update checks read the GitHub Releases API and link to release notes. They do
  not silently download or install an update.
- The repository must be public for public release artifacts, release notes,
  and in-app update checks to be reachable. Captionr is GPL-3.0-or-later and any
  binary distribution must be accompanied by its corresponding source.
- The speech model is single-stream and recognizes one language per session.
  Speaker diarization, translation, audio recording, and dictation into other
  apps are not included.
