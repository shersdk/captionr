# Captionr

Real-time, on-device captions for the Linux desktop, with a click-through
caption overlay and export to SRT, VTT, and TXT.

**Status:** planning — no application code has started yet. The full product,
architecture, UX, and delivery plan is in [PLAN.md](PLAN.md).

Captionr is built on the [tinyasr](https://github.com/dkaraush/tinyasr) Rust
speech-recognition library and Tauri 2. Because tinyasr and its model files are
GPL-3.0-or-later, Captionr will be released under GPL-3.0-or-later.

## Planned 1.0 scope

- Live captions from the microphone, system audio, or both
- Always-on-top, click-through caption overlay
- Global hotkey and tray controls
- Local session history and SRT/VTT/TXT export
- Language-pack manager, onboarding, updates, and Linux packages

See [PLAN.md](PLAN.md) for decisions, supported platforms, test strategy, and
milestones.
