# Captionr — real-time caption creator

**Status:** Implemented for Linux (v1.0.0) · **Date:** 2026-12-29 · **App ID:** `io.github.shersdk.captionr` · **Repo:** [shersdk/captionr](https://github.com/shersdk/captionr) (private during development)
**Supersedes:** the earlier hotkey-dictation/clipboard-paste plan. Captionr is now a continuous, local captioning app: no text injection and no clipboard manipulation.

> **Implementation note (v1.0.0):** The Linux product described below is implemented in this repository. Release packages bundle the default model + Silero VAD, the KDE global shortcut is registered directly with KGlobalAccel with a portal fallback, the live overlay has an on-screen move/resize editor, and update checks link to GitHub Releases. Automatic in-app update installation/signing is deliberately deferred; it is not part of 1.0. The remaining release QA items are long-duration (multi-hour) soak testing and acceptance of the desktop's GlobalShortcuts confirmation dialog on physical hardware. See [README.md](README.md) and [CHANGELOG.md](CHANGELOG.md) for the shipped surface and known limitations.

---

## 1. Product definition

Captionr turns speech into real-time captions on the desktop and saves timestamped sessions that can be exported as SRT, VTT, or plain text. It runs entirely on-device.

The target workflow is one action: press the captions hotkey, captions appear over whatever is playing or being said, press it again to stop. The overlay must be readable at a glance, stay above full-screen video, pass mouse clicks through, and never take keyboard focus. A control window handles setup and history; the overlay and tray handle daily use.

### 1.1 What 1.0 does

- **Live overlay** of the last 1–3 lines of speech, updated while the speaker talks, with a stable high-contrast style, configurable font size, opacity, width, position, line count, and monitor.
- **Audio sources:** microphone, system audio (desktop output), or both mixed. Settings remember the chosen source and devices.
- **Languages:** pick one language from the installed TinyASR packs. A session uses exactly one language. Language auto-detection is not in 1.0.
- **Hotkey and tray:** a global shortcut toggles captions. Tray menu also starts/stops, selects source/language, shows or hides the overlay, opens the app, and quits.
- **Sessions:** every non-empty caption session is saved locally with start/end time, source, language, and caption cues. Searchable history, open, rename, delete, copy, export.
- **Exports:** SRT, WebVTT, and TXT. A session can be exported while it is still running; the export contains the finalized words so far.
- **Model manager:** English is ready out of the box. Other language packs download in-app with checksum verification, resume support, and clear progress.
- **Onboarding, settings, diagnostics, updates:** first-run setup, persistent settings, logs without caption text, and GitHub release checks that link to release notes. Automatic in-app update installation is deferred.
- **Linux first:** KDE Plasma Wayland (primary), Linux X11, and other layer-shell-capable Wayland compositors. Windows and macOS are follow-up platform adapters, not part of the 1.0 release claim.

### 1.2 Not in 1.0

- Dictation into other apps, clipboard paste, or keyboard injection.
- Translation, speaker diarization, speaker labels, or multi-language code-switching (TinyASR accepts one language per session).
- Audio or video recording, and importing existing audio/video files.
- In-app cue editing or a timeline editor. Users can export and edit externally.
- Cloud sync, accounts, telemetry, or any service dependency.
- Windows, macOS, mobile, or browser versions.
- Automatic language detection (`tinylid`), paragraph formatting (`tinypar`), and custom vocabulary (`set_context_phrases`). These are small 1.1 features and are kept out of the 1.0 critical path.

**Explicit non-goal for 1.0:** TinyASR is a single-stream recognizer. It does not identify speakers, and overlapping speakers are a known limitation. The UI must not imply diarization.

### 1.3 What “production ready” means

1. The documented Linux support matrix is tested end to end on real hardware: install, first run, live captions, system audio, hotkey, overlay over a full-screen video, export, update, uninstall.
2. First caption text appears within the latency budget below on the reference machine; a 2-hour session and an 8-hour soak run do not leak memory, lose the audio queue, or corrupt the session record.
3. No focus theft: the overlay and tray actions never take keyboard focus from the active application.
4. A crash or audio-device failure never silently loses already-committed captions; recovery is offered on next start.
5. Packages and models are checksum-verifiable, update checks are transparent, and no data leaves the machine except explicit model downloads and update checks.
6. Unit, integration, frontend, packaging, and manual accessibility tests are green and documented.

---

## 2. What TinyASR gives us

Sources: [tinyasr repository](https://github.com/dkaraush/tinyasr), [model card](https://huggingface.co/TelegramMessenger/TinyASR), [benchmark](https://huggingface.co/TelegramMessenger/TinyASR/blob/main/benchmark.svg), [C API header](https://github.com/dkaraush/tinyasr/blob/main/include/tinyasr.h).

- **Runtime:** a zero-dependency Rust library with multi-threaded SIMD kernels and a C API. It is not a Hugging Face Transformers pipeline. There is no GPU runtime to integrate; the model runs on the CPU.
- **Pinned version for this project:** TinyASR commit `8bdecc4d2bdd3eb53f3c7961372f8b102ea86dd0`, API/model version `10` (TZF7 runtime models). TinyASR has no releases yet, so the dependency is pinned by revision and upgraded deliberately. Model files are pinned to Hugging Face revision `fd84d0d9d53869464859e521b7e783ddae89f056`.
- **Model footprint:** 38 ASR packs for 75 languages/scripts, about 30–38 MiB each compressed and 40–46 MB loaded. Silence detection (`silero_vad.onnx`) is required. `tinylid.bin` and `tinypar.tpar` are optional and not needed for 1.0.
- **Live API:** `Models` loads the model and VAD; `Session::new` takes exactly one language; `push` accepts 16 kHz mono `f32`; events are `Commit`, `Replace`, `Partial { open, tail }`, and `Eou`; `finish` freezes the final text. The live session processes 320 ms streaming chunks, updates the open sentence with full-context re-decodes, and uses the model’s end-of-turn head. `Session` is not thread-safe; one worker thread owns it.
- **Persistence semantics:** committed words have start/end times; cut words carry a `join` flag that controls spacing (important for Chinese, Khmer, and paragraph newlines). Final exports must use the authoritative final word list, not just the last partial.
- **Measured quality (upstream benchmark):** English FLEURS WER 7.8 / CER 3.4; Common Voice 17 WER 13.5 / CER 6.6. Good for a ~34 MiB model, not perfect; names and jargon will sometimes be wrong. The UI must make export/correction possible and must not overpromise accuracy.
- **Speed:** upstream reports about 120–155× realtime on Apple Silicon with four threads and 39–48× on a high-end phone. These are upstream claims; Phase 0 measures this machine. The model is fast enough that audio capture and UI scheduling, not decode, will dominate perceived latency.
- **License:** TinyASR and its model files are GPL-3.0-or-later with an additional app-store permission. If Captionr is distributed, its source must be GPL-compatible and available. Captionr’s own code will be GPL-3.0-or-later. Training checkpoints and fine-tuning scripts are irrelevant to the runtime app.

### 2.1 Decisions driven by TinyASR

- Use the **Rust API**, not the C API, and not ONNX Runtime/Candle/Python.
- Use **`Session`**, not `Transcription`, for live captions. `Transcription` is for finished files and is not part of 1.0.
- Use `Models::load_file` to stream tensors from disk; keep the raw model buffer out of RAM. Store uncompressed `.tzf` and VAD files in the app data directory and load from there.
- Load `silero_vad.onnx` for every model load. Do not ship the model without it.
- Do not use `tinypar` or `tinylid` in 1.0. This keeps the live path simpler and avoids `Replace`-on-finish and language-detection latency.
- Use `Options { beam: 4, low_cpu: false, clock: Some(...) }` on desktop. Expose thread count and a low-power option later; do not add them to onboarding.
- Use `Session::set_context_phrases` only after 1.0; no ad-hoc post-correction or LLM rewriting in the caption path.

---

## 3. Architecture

### 3.1 Shape

```text
┌───────────────────────────── Captionr main process (Tauri 2) ─────────────────────────────┐
│  React main window (created on demand)          React caption overlay window (always alive) │
│            │ commands / events                              │ caption snapshots              │
│            ▼                                                 ▼                               │
│  ┌──────────────────── CaptionService / state machine ───────────────────────────────┐      │
│  │ Idle → Starting → Captioning → Stopping → Idle, plus error/recovery states         │      │
│  └──────────────┬───────────────────────┬───────────────────────┬──────────────────────┘      │
│                 │                       │                       │                             │
│      ┌──────────▼─────────┐  ┌──────────▼──────────┐  ┌─────────▼──────────┐                 │
│      │ Hotkey providers   │  │ Audio capture       │  │ Session store      │                 │
│      │ portal / X11       │  │ Pulse mic + monitor │  │ SQLite + exports   │                 │
│      └────────────────────┘  └──────────┬──────────┘  └────────────────────┘                 │
│                                         │ 16 kHz mono f32                                  │
│                              ┌──────────▼──────────┐                                         │
│                              │ ASR worker (owns     │── events ──> CaptionService             │
│                              │ Models + Session)    │                                          │
│                              └──────────────────────┘                                         │
└─────────────────────────────────────────────────────────────────────────────────────────────┘
```

The Tauri process is the only long-running process in 1.0. A separate overlay process is a contingency if the in-window Wayland overlay spike fails; it is not the default design.

### 3.2 Crates and repository layout

```text
captionr/
├─ Cargo.toml                 # workspace
├─ PLAN.md                    # this document
├─ README.md
├─ crates/
│  ├─ caption-core/           # domain: ASR wrapper, caption projection, cues, exports, config, model store
│  ├─ caption-audio/          # audio-source traits + Linux PulseAudio implementation
│  ├─ caption-platform/       # Linux overlay + hotkey integration, platform traits
│  └─ caption-cli/            # headless test tool; `captionr --toggle` fallback
├─ src-tauri/                 # Tauri app: windows, tray, commands, events, lifecycle
├─ src/                       # React UI: overlay, main window, onboarding
├─ scripts/                   # model fetch/verify, dev provisioning
├─ tests/                     # fixtures and end-to-end test assets
└─ docs/                      # ADRs, privacy, testing, troubleshooting
```

- `caption-core` is UI-independent and testable on a machine without a display. It owns the caption state machine, cue generation, export writers, settings, and SQLite.
- `caption-audio` and `caption-platform` sit behind traits so Windows/macOS adapters can be added without rewriting the domain.
- `src-tauri` is deliberately thin: tray, window creation, global shortcut, Tauri commands, emitting events. It does not hold audio or decode state.
- `caption-cli` gives us a fast development harness (`--input-wav`, `--captions`, `--benchmark`) and the `--toggle` fallback for a desktop-assigned shortcut.

### 3.3 Process, thread, and ownership model

- The **CaptionService** is the single owner of session state. All input—hotkey, tray, UI commands, audio errors, model events—arrives as messages to it. Only it starts or stops a session.
- **Audio capture threads** own platform streams. They push 16 kHz mono `f32` chunks into bounded channels. The PulseAudio backend requests 16 kHz mono f32 directly; if a source refuses, it captures its native format and resamples with `rubato`.
- **ASR worker thread** owns `Models` and the current `Session`. It receives audio chunks in order, calls `Session::push`, and emits parsed events. On stop it flushes the capture queue, calls `Session::finish`, and returns the final word list. A panic is caught at the worker boundary; the session is ended as `interrupted` and the error is surfaced.
- **Model loader** runs in the worker thread. The UI is never blocked by a 34 MiB model load. A hotkey press while the model is loading receives a “Preparing captions…” state and starts when ready or fails with a clear error.
- **Persistence worker** writes committed caption segments to SQLite in small batches. Writes never run on the audio or ASR thread. A session record is created before audio starts and segments are appended as they commit.
- **UI events** are coalesced. The overlay receives only the small visible caption state, throttled to a sensible update rate. The main window receives transcript snapshots from the store, not unbounded copies of every partial event.
- The main window is **created on demand and destroyed on close**. The overlay window and tray are created at startup so the hotkey path is fast. Closing the main window does not stop captioning or quit the app.

### 3.4 Session state machine

```text
Idle
 └─ start() ──> Starting ──failure──> Error ──reset──> Idle
                    │ success
                    ▼
                Captioning ──stop()──> Stopping ──> Idle
                    │ audio failure
                    ▼
                 Error (session finalized/partial saved)
```

- **Starting:** validate model availability (load if necessary), resolve the audio source, open capture streams, create the ASR session, show the overlay. Capture starts as early as possible and early PCM is buffered while the session is created, so the first syllable is not lost.
- **Captioning:** pump audio and events until stop or an unrecoverable audio/model error. Source, device, language, and model changes are disabled while captioning; the UI says “Stop captions to change this.”
- **Stopping:** stop capture, drain pending PCM, flush the resampler, call `Session::finish`, append remaining words, finalize the session record, stop capturing, and let the overlay fade out. Stopping saves the session; it never “discards” silently.
- **Error:** stop capture, finalize whatever committed words exist, mark the session `interrupted`, show an action-oriented message, and allow retry.
- A second start request while starting or stopping is ignored/queued according to state; hotkey toggles are idempotent. There is only one active session.

### 3.5 Audio capture (Linux, 1.0)

Use `libpulse-binding` / `libpulse-simple-binding` through the PulseAudio protocol, which is how PipeWire’s Pulse compatibility layer is accessed on modern Linux. The package requires the system `libpulse` runtime (present on desktop Linux) and `libpulse-dev` at build time.

- Enumerate sources and sinks with friendly descriptions. Sources include microphones; each sink exposes a `.monitor` source for system audio.
- Source modes: **Microphone** (a selected input source), **System audio** (monitor of the selected output sink, default sink by default), **Both** (microphone + monitor mixed). The default is chosen by onboarding and remembered.
- Request 16 kHz mono `f32`. If the server cannot satisfy that stream format, request the native format, downmix to mono, and resample with `rubato`; tests cover both paths.
- For `Both`, capture each stream into a bounded ring, align by arrival time, resample to the common 16 kHz timeline, mix at equal weight with a soft limiter, and feed the existing session. Warn in the UI that speakers can cause duplicate captions through the microphone; headphones are recommended.
- Build a separate level meter from captured PCM for onboarding/settings diagnostics. Do not use the level meter to drive the model.
- Device changes: if the selected default output changes while idle, follow it on the next start. During an active session, a lost source ends the session with a recoverable error rather than silently switching and splicing audio. Device enumeration is refreshed on focus/start.
- Audio starts only while captioning is active. No background microphone access while Idle.
- No audio is written to disk by default. The ASR session holds only the working window it needs.

**Linux implementation risk:** Pulse/PipeWire capture is the mature route, but tests must cover both a microphone and a monitor source on the reference KDE/PipeWire machine. A fallback microphone-only path via `cpal` is acceptable if a Pulse stream cannot be opened; the product should still caption.

### 3.6 ASR worker configuration

- Model: English pack `en-es-it-pt.tzf.gz` by default (English, Spanish, Italian, Portuguese), plus `silero_vad.onnx.gz`; both are bundled in the release installer and extracted/verified on first run. Other packs are downloadable. The language picker lists languages from installed packs.
- Pin and verify model files by SHA-256. Use `Models::load_file`; never ship checkpoints.
- `Models::set_threads(n)`: default to four performance cores (cap at the number of physical/performance cores; expose a setting in Advanced).
- `Options`: `beam = 4`, `low_cpu = false`, monotonic clock. Streaming text is always greedy; `beam` affects full-context re-decodes and finalization. A “low power” option can enable `low_cpu` later.
- One `Session` per captioning run; create with the selected language. The session continues across pauses and long silences; do not restart on end-of-turn.
- Keep the model loaded while the app is running. Optional unload after long idle is a post-1.0 optimization. The 46 MB resident cost is acceptable for instant start.
- **No GPU path.** Do not spend time on CUDA/Metal/ONNX. Optimize the surrounding pipeline and thread configuration instead.

### 3.7 Caption projection and source of truth

Two related views of the same data:

1. **Final words** — appended on `Commit`; never rewritten. If `Replace` ever appears (future `tinypar`), it replaces all final words. Final words and their timestamps are what get saved and exported.
2. **Live partial** — the latest `Partial { open, tail }`; it replaces the previous partial and is shown only in the live overlay and live main-window view.

The overlay’s visible text is derived from the last N lines of `final words + partial`. Final words are authoritative; a partial may revise the open tail. The overlay must handle updates without flicker or focus changes. Committed segments are persisted as they arrive; partials are not persisted.

Caption display must not re-run the model or perform its own punctuation restoration. All punctuation, capitalization, and word timing come from TinyASR.

### 3.8 Cue building and export

Exports are generated from finalized words with timestamps, not from raw UI strings. Implement a deterministic cue builder in `caption-core`:

- Segment at sentence-ending punctuation and long pauses first.
- Split overlong segments at the best preceding pause/clause boundary.
- Default constraints: max 2 lines, about 42 display columns per line, max 7 s per cue, reading-speed sanity check; respect a minimum cue duration.
- Use Unicode-width-aware wrapping and the model’s `join` semantics. Handle CJK (character/unit joins), RTL text with bidi rendering, and Khmer syllable joins.
- Never split inside a word; preserve punctuation with its word.
- Output SRT (`HH:MM:SS,mmm`), WebVTT (`HH:MM:SS.mmm` with the `WEBVTT` header), and TXT. Export options include optional timestamp offset for aligning with media that did not start at the same moment.
- Keep durations and end times monotonic and non-overlapping. Test exact output with golden tests.

Live overlay display does not need cue boundaries; use CSS wrapping and a bottom-anchored, clipped container to show the newest N lines. Do not build a full editor in 1.0.

### 3.9 Overlay implementation

The overlay is the defining feature and the highest platform risk.

- Use a Tauri `WebviewWindow`: transparent, undecorated, always-on-top, skipped from taskbar, and—except while the layout editor is open—never focused. It is created at app startup with `visible(false)` and shown when captions start. The window spans the selected monitor so the caption panel can be centered and moved freely.
- **Linux Wayland (KDE/KWin, and other layer-shell compositors):** convert the Tauri window into a `wlr-layer-shell` surface using `gtk-layer-shell` before it is mapped: layer `overlay`, anchored to the monitor edges, exclusive zone disabled, keyboard interactivity `none`, and an empty input region for click-through. `libgtk-layer-shell` is a runtime/build dependency. Test on KDE Plasma 6.6.7 Wayland as the reference.
- **Linux X11:** use the standard Tauri always-on-top window covering the selected monitor and set an empty input shape/ignore-cursor-events so clicks pass through. Verify above full-screen video.
- **Click-through:** set an empty GTK widget input region for the normal overlay (the GdkWindow shape is discarded by Wayland when the surface is recreated), and re-apply it on map. Normal captions have no buttons. An explicit **Move & resize on screen** mode temporarily enables pointer/keyboard input, shows controls, and saves the resulting panel offset, anchor, margin, and width; all other control remains via tray, hotkey, and main window.
- **No focus:** the overlay must not activate the app or request keyboard focus. Verify by typing into a target app while captions update. The fallback (if a platform can’t guarantee a non-activating overlay) is an overlay that is shown but never focused via native flags, plus a focus-preservation measure; this must be proven in the Phase 0 spike, not assumed.
- **Over full-screen:** layer-shell `overlay` layer for Wayland; always-on-top window for X11. Test over full-screen video in a browser and a video player.
- **Hide on screen lock:** listen to the session lock signal (logind on Linux) and hide the overlay; do not show captured transcript on a lock screen. Pause captioning while locked unless the user explicitly enables “continue while locked” in Advanced.
- **Runtime:** keep only the visible lines in the DOM. Do not create/delete the overlay for every session. Avoid blur and heavy animations; update styles only when caption text or settings change. Respect `prefers-reduced-motion`.

**Contingency:** if the in-process Tauri + gtk-layer-shell integration cannot be made reliable, ship a separate minimal GTK3/WebKitGTK overlay process launched by the main app and fed through a local IPC channel. The main app, hotkeys, and ASR stay unchanged. That decision is made after the Phase 0 spike and recorded in an ADR.

### 3.10 Global hotkeys

- **KDE Wayland:** register the toggle-captions action directly with KDE's KGlobalAccel service and install the default `Ctrl+Alt+C` binding without a confirmation dialog. Read back an existing user assignment rather than overwriting it.
- **Other Wayland desktops:** use the XDG Desktop Portal `GlobalShortcuts` interface through `ashpd` to register the toggle-captions action. The portal may show a shortcut-assignment dialog on first run; onboarding must explain this. Register with the correct app ID (`io.github.shersdk.captionr`) and a desktop entry.
- **X11 and future Windows/macOS:** use a global shortcut implementation. Do not require a modifier-only key; the only hotkey is a **toggle** with a key combination.
- **Fallback:** the `captionr --toggle` CLI entry point connects to the running instance through single-instance IPC and toggles captions. This also enables users to assign the action to a desktop-environment shortcut if the portal is unavailable.
- Tray menu start/stop is always available. Never make hotkey registration failure block captioning.
- Default chord: `Ctrl+Alt+C` on Linux. On KDE it is installed automatically with KGlobalAccel; elsewhere display the assigned shortcut as returned to the app or tell the user where it is configured.
- No push-to-talk. Holding a modifier is unnecessary for continuous captioning and creates avoidable cross-platform friction.

### 3.11 Persistence and data model

- **Config:** JSON (or TOML) in the platform config directory, written atomically with a version field and migrations. Settings are the source of truth in Rust; the UI reads typed commands.
- **Sessions:** SQLite through `rusqlite` with bundled SQLite, WAL mode, foreign keys, and a schema version. Suggested tables:
  - `sessions(id, title, started_at, ended_at, source, language, model_pack, status, duration_ms)`
  - `segments(id, session_id, seq, start_ms, end_ms, text, words_json)` — finalized words, committed incrementally.
  - FTS index for transcript search.
- Create the session record before capture; append finalized segments in batches; mark completed/interrupted on end. Empty sessions are deleted on stop.
- On startup, detect sessions left in an active state after a crash and mark them `interrupted`; the committed segments remain exportable.
- **No audio retained.** No audio files are written in 1.0.
- **Paths:** config `~/.config/captionr/`, data `~/.local/share/captionr/` (SQLite and model cache), logs `~/.local/state/captionr/` on Linux; use platform directories for later ports.
- Data deletion: deleting a session removes its segments; “clear history” is explicit and confirmed. There is no silent retention limit in 1.0; retention policies are a 1.1 feature.

### 3.12 Model management

- A checked-in manifest lists pack ID, languages, download URL, compressed size, SHA-256, and TinyASR API compatibility. It is generated/updated by a reviewed script pinned to the HF revision above.
- Bundle the default English pack + VAD with release builds. On first run, decompress into the data directory atomically and verify. The installer therefore works offline for English.
- Other packs download from the pinned source with resume support, progress, cancellation, verification, and atomic installation. Do not execute anything from the download. Limit extracted size against the manifest.
- Switching packs unloads/reloads models in the background; captioning must be stopped first. The model manifest and TinyASR model-format version are checked before loading.
- Remove unused packs; show disk usage. Model data must not be synced or uploaded.
- Include all model licenses/attribution in About and in the installer. The app bundle includes `LICENSE` and `LICENSE-EXCEPTION.md` from TinyASR.

### 3.13 Reliability and failure handling

- **Model missing/corrupt/incompatible:** block start, show a specific message, offer re-download. `Models::load_file` errors are validated; never crash on a bad file.
- **No audio source / permission:** show source-specific recovery (open audio settings, choose microphone, or fall back to microphone). Do not leave an empty overlay implying success.
- **Device disconnect / default sink change:** finalize the current session with committed text, mark interrupted, offer retry. No silent source splicing.
- **ASR worker panic:** catch at the thread boundary, save the committed session, surface “Captions stopped unexpectedly,” and allow restart. Build with unwind semantics for the worker.
- **Database failure/disk full:** keep the in-memory session, show a warning, allow export before stopping; do not panic.
- **Overlay creation failure:** continue captioning in the main window and tray, show a one-time dismissible banner with remediation; never crash.
- **Update while captioning:** defer until idle.
- **Shutdown:** stop capture, finalize session, flush DB, exit. No partially written records.
- Agent-style crash recovery: session records and WAL make the last committed captions recoverable.

### 3.14 Privacy and security

- Local-only processing. No account, cloud, analytics, or remote logging.
- System audio capture is a broad capability; make the active source visible in the overlay pill, tray, and main window. Start only on explicit user action.
- Do not persist audio. Caption text is stored locally only when sessions are saved; make deletion obvious. Do not log caption text, window titles, or audio by default.
- Hide the overlay on screen lock and pause capture while locked by default.
- Tauri configuration: strict CSP, no remote assets, minimal capabilities/ACL, no shell plugin unless required, validate IPC payloads. Use `#![forbid(unsafe_code)]` in portable crates; confine `unsafe` to small platform FFI modules with safety comments.
- Verify model downloads by hash and size. Update checks read GitHub Releases metadata and fail closed when verifiable release information is unavailable. 1.0 does not download or install updates automatically.
- Network: only user-initiated model downloads and update checks. Document exactly what is contacted. No caption data is ever part of a network request.
- Dependency hygiene: `cargo deny`, `cargo audit`, lockfile, pin TinyASR and platform crates. Review third-party licenses.
- Code signing: sign release installers/AppImages; publish hashes. Model pack attribution and GPL obligations are included in the app and repository.

### 3.15 Performance budgets (reference machine)

| Metric | Budget / target |
|---|---|
| First caption text from speech onset | median < 700 ms, p95 < 1.2 s (TinyASR’s 320 ms streaming chunk is a floor) |
| Hotkey → overlay visible | < 150 ms when model is warm |
| Start → audio capture begins | < 200 ms |
| Stop → finalized session | < 1 s for a typical utterance; no unbounded wait |
| Idle CPU | ~0% with captions off and overlay hidden |
| Working RAM | < 300 MB total with model (~46 MB) and overlay WebView; measure |
| Long session | 8h with stable memory and no audio queue growth; 2h automated soak |
| Main window | created on demand; destroyed on close; no unbounded transcript DOM |

Tuning rules: keep the model resident; use four performance cores; let Pulse resample; never add a second ASR pass; cap visible text; coalesce UI updates; render the overlay only when its text changes; do not keep a hidden main WebView alive unless measurement shows it is free. Measure on this machine before and after each phase.

---

## 4. UI/UX

### 4.1 Principles

1. **Captions are the product.** The overlay is the primary surface; settings and history support it.
2. **Never interrupt the thing being captioned.** No focus change, no click interception, no modal windows, no window chrome.
3. **Immediate, honest feedback.** Captions appear as soon as the model has words; errors explain exactly what to do.
4. **Quiet by default.** No sounds, no success notifications, no badge spam. The tray icon and list are enough.
5. **Privacy is felt, not just claimed.** Source indicator, no audio retention, no telemetry, local-only wording.
6. **Configurable accessibility.** Font, line count, contrast, position, and motion are user-controlled.

### 4.2 Caption overlay

Default: bottom-center of the primary monitor, a fixed-width translucent black panel with white text, large system sans, two lines, no blur, 16 px corner radius, an 8 px border gap, about 64 px above the work area.

```text
┌──────────────────────────────────────────────────────────────┐
│ ● Captions on · System audio · English                   0:07 │
│ The quick brown fox jumps over the lazy dog, but the         │
│ speaker continues…                                            │
└──────────────────────────────────────────────────────────────┘
```

- **Caption line:** maximum two lines by default (1–3 configurable). Text wraps at word boundaries and is bottom-anchored so old text is clipped from the top. Direction is automatic (`dir="auto"`); alignment is centered.
- **Status line:** compact, low-emphasis metadata: active source, language, elapsed time. It is part of the overlay pill when idle; it can be hidden by setting.
- **Idle state:** after 20 seconds without new caption text while captions are on, collapse to a small “Captions on” pill (source + language). Speech expands it again. This is configurable.
- **Starting:** small “Starting captions…” pill while the model/audio initializes; it becomes the caption panel on first words.
- **Stopping:** final text stays briefly, then the overlay fades out. No abrupt disappearance.
- **Error:** compact error pill (e.g., “Microphone unavailable — open settings”); also mirrored in tray/main window. No clickable controls inside the click-through overlay.
- **Appearance settings:** font size 24–64 px, line count 1–3, panel width, opacity, background contrast, monitor, anchor (bottom/top), vertical margin, show/hide metadata, idle collapse delay. Defaults: 40 px, 2 lines, 80% opaque black background, bottom center, primary monitor, metadata shown, idle collapse after 20 s.
- **No controls in the overlay.** Tray, global hotkey, and main window control it. This guarantees click-through and avoids focus issues.
- **Full-screen and multi-monitor:** overlay is placed in the compositor seat/monitor; settings let users choose the monitor. Verify above full-screen browser video and a media player.
- **RTL/CJK:** automatic direction; fonts fall back per glyph; line wrapping respects the segmentation/joins that TinyASR provides.
- **Accessibility:** high-contrast theme, large-font presets, reduced-motion, no flashing. The overlay text is not the only output: the main window and exported transcript provide parity.

### 4.3 Main window

A standard desktop window with a slim left icon rail (with tooltips) for **Live**, **Sessions**, **Models**, **Settings**, and **About**. It is created on demand from the tray or first run; closing it hides the window but does not quit. The app starts in the tray when configured.

- **Live:** big Start/Stop control, state (off/starting/on/stopping), source pills (Microphone / System audio / Both), language selector, active model, elapsed time, live transcript with partial text marked subtly, source level meters, and a prominent hint showing the global hotkey. Changing source/language while active requires stopping; be explicit.
- **Sessions:** searchable, filterable list (date, source, language). Detail shows full transcript, duration, source, language, timestamps. Actions: export SRT/VTT/TXT, copy, rename, delete. Empty state explains the first session.
- **Models:** active pack, installed packs, available packs grouped by language, download/verify/remove, disk usage. Explain one language per session and the pack sizes.
- **Settings:** sections below, all auto-saved. Show a visible “applies to next session” note where needed.
- **About:** version, TinyASR/model credits, GPL license and source link, privacy statement, update channel, diagnostics.
- **No settings inside the overlay.** No “click to start” overlay, no tooltip, no accessibility focus traps.

### 4.4 Tray

- Left click: open/show the main window.
- Menu: **Captions on/off**, source (radio), language (radio), **Show overlay** (if captions are on), **Open Captionr**, **Quit**.
- Tooltip/status: “Captionr — captions on · System audio · English” or “off.”
- Icon states: idle, starting, captioning, error. Use shape + color, not color alone.
- Quit finalizes an active session rather than silently dropping it.
- If no tray support is available (rare Linux desktop), the main window remains accessible through the launcher; document the limitation.

### 4.5 Onboarding (first run, under 90 seconds)

1. **Welcome / privacy:** “Captions that stay on your computer.” Three lines: local-only, no account, no audio saved. The model is already included.
2. **Audio source:** cards for Microphone, System audio, Both; test meter; choose devices; explain meeting/echo caveats. Start with a 3-second visual test.
3. **Language / model:** choose language. English is ready; other languages show pack size and download. Explain one language per session.
4. **Caption appearance:** live preview on the overlay itself (or a focused preview in the window), position, size, lines, opacity. Include a “Test caption” with sample text to demonstrate wrapping.
5. **Hotkey & startup:** show the proposed shortcut, let the portal/monitor config it, offer a “Test by pressing it now” step; optional autostart (off by default).
6. **Ready:** a single “Start captions” button and a reminder of the hotkey. Afterwards, the main window can close; the app lives in the tray.

Onboarding can be skipped to the main window, but the app must not mark itself ready with an unusable configuration. Permissions/portal dialogs happen at the point of use with plain-language explanations.

### 4.6 Settings and defaults

- **Audio:** source, microphone, output-sink monitor, device refresh, test meter. Default source chosen in onboarding. (No gain/EQ in 1.0.)
- **Captions:** language, overlay font size, line count, position/monitor, opacity, metadata, idle collapse, reduced motion.
- **Hotkeys:** toggle captions; show assigned shortcut; on Wayland, explain the system portal; `captionr --toggle` fallback; no push-to-talk.
- **Sessions & storage:** save history on/off, clear history, export folder behavior, database size. Default: save onboarded sessions locally; no audio.
- **General:** start hidden at login (off until chosen), check for updates (on), open config/log folders, diagnostics.
- **Advanced:** threads, low-power mode, overlay diagnostic/preview, model unload-after-idle. These are intentionally out of the main flow.
- **About/license:** GPL, TinyASR, YODAS, Silero, source link.
- **Defaults:** system audio source for meetings? No: the user chooses in onboarding, and the remembered value is used. The initial default before choice is System audio if a monitor exists, else Microphone. Language: OS locale pack if installed, else English. English pack bundled. 2 lines, 40 px, bottom center, primary monitor, 20 s idle collapse, hotkey `Ctrl+Alt+C` (or portal result), autostart off, updates on, history on, audio capture only while active.

### 4.7 Error and empty-state copy

Use short, actionable text; never a raw error code alone. Examples:

- “No microphone found. Choose another device or switch to system audio.”
- “The English model is missing. Download it again (34 MB).”
- “System audio is unavailable. Is PipeWire/PulseAudio running?”
- “Captions stopped unexpectedly. Your transcript up to 14:32 was saved.”
- “Can’t show the overlay on this desktop. Captions are still visible in the main window.”
- “Screen locked — captions paused.”
- “No speech yet. Check the source meter and that the right device is selected.”
- “This model was built for a newer Captionr. Update Captionr or re-download the pack.”

Tone: direct, calm, no blame, no exclamation marks.

### 4.8 Accessibility and visual design

- High-contrast settings and a large-font preset; don’t rely on color alone for state; respect OS light/dark and reduced motion.
- Main window fully keyboard navigable with visible focus rings, labelled controls, semantic headings, and predictable tab order. No custom drag-only interactions.
- Caption overlay scales to 200% without clipping; minimum contrast ratio 4.5:1 for text; default text is near-white on near-black.
- No flashing or rapid animation. State changes use short opacity transitions (≈120–180 ms) with reduced-motion bypass.
- System UI fonts by default; no remote fonts. Use a bundled open font only if it materially improves consistency, with license included.
- Brand mark: a gradient caption speech bubble on a light rounded tile, paired with the violet UI accent.
- UI language: English in 1.0. Caption output supports installed TinyASR languages. Do not promise UI localization yet.
- All features are reachable via tray main window; hotkey is an accelerator, not the only way.

---

## 5. Platform plan

### 5.1 Linux (1.0)

Reference environment detected: Ubuntu 26.04, KDE Plasma 6.6.7 / KWin, Wayland, PipeWire 1.6.2 via the PulseAudio protocol, WebKit2GTK 4.1 runtime present, `libpulse` runtime present. Build-time packages are currently missing and will be provisioned: `libwebkit2gtk-4.1-dev`, `libsoup-3.0-dev`, `libgtk-3-dev`, `libjavascriptcoregtk-4.1-dev`, `libpulse-dev`, `libgtk-layer-shell-dev`, `libayatana-appindicator3-dev`, plus standard Tauri build tooling.

- **Wayland overlay:** layer-shell via `gtk-layer-shell`; KDE/KWin, Sway, Hyprland. GNOME Wayland does not implement layer-shell; it is not a tier-1 overlay target. On GNOME, users can run an X11 session or accept a fallback window; document it honestly.
- **Hotkeys:** portal `GlobalShortcuts` on Wayland; X11 fallback via a global shortcut provider. If portal registration is impossible, tray + `captionr --toggle` remain.
- **Audio:** PulseAudio protocol via PipeWire (and PulseAudio). Microphone, system monitor, both.
- **Packaging:** `.deb` for Ubuntu/Debian and an AppImage for other distributions. AppImage is the portable path; `.deb` updates via package replacement. Update checks link to release notes. Tauri resources include the English pack + VAD. Flatpak is a later consideration.
- **Dependencies at runtime:** WebKitGTK 4.1, GTK 3, `libgtk-layer-shell`, `libpulse`, AppIndicator. The `.deb` declares them; AppImage users may need their distro packages. Document.
- **X11:** verify overlay, click-through, always-on-top, and global hotkey on an X11 session or Xvfb-based smoke tests. Do not make X11 the only supported path.

### 5.2 Windows (after 1.0)

- Microphone and system audio via WASAPI (including loopback); topmost non-activating overlay via Win32 window styles; global hotkey; NSIS/MSI installer; code signing. Not production-claimed until tested on Windows 10/11.
- Core traits and the caption engine are already OS-neutral. The main work is audio capture, overlay flags, hotkeys, packaging, and QA.

### 5.3 macOS (after Linux/Windows)

- Microphone via CoreAudio; system audio via ScreenCaptureKit (or CoreAudio process taps on current macOS); screen-recording TCC permission; non-activating NSPanel overlay; notarization/signing; app-store distribution is not planned because sandboxing conflicts with global overlay/capture.
- Not part of the 1.0 claim. This is the hardest platform and must not delay Linux production hardening.

---

## 6. Delivery plan

Estimates are for one engineer including tests and docs; they are intentionally ranges. Work may move faster with parallel tooling, but the exit criteria do not move.

| Milestone | Deliverable | Exit criteria | Indicative |
|---|---|---|---|
| **M0 — Plan** | This plan, private GitHub repo, commit history, issue/milestone map | Plan shown and approved | now |
| **M1 — Spikes** | Working proof of (a) Pulse mic + system monitor capture, (b) TinyASR live session on PCM, (c) Tauri overlay over full-screen on KDE Wayland, (d) portal hotkey, (e) 10-minute capture stability | Every spike has a result and an ADR; fallback chosen for overlay/hotkey if needed | 1–2 days |
| **M2 — Core engine** | `caption-core`, `caption-audio`, ASR worker, caption projection, cue builder, SQLite store, CLI harness, fixtures | Unit/integration tests pass; CLI produces live caption events and SRT/VTT from PCM; latency measured | 3–5 days |
| **M3 — Desktop shell** | Tauri app: overlay, tray, global hotkey, service IPC, main Live page, onboarding skeleton | Start/stop via hotkey/tray; overlay over full-screen; no focus theft; 30-minute run stable | 5–7 days |
| **M4 — Product UX** | Sessions history, export UI, models downloader, settings, onboarding, autostart, diagnostics, update flow | A new user can install and caption a meeting without docs; all P0 flows usable with keyboard/mouse | 4–6 days |
| **M5 — Hardening** | Crash recovery, audio device-change handling, lock-screen pause, 8h soak, security/licensing review, docs, CI, packaged .deb/AppImage, update checks | Tests/CI green; clean install/uninstall on reference; 2h automated and 8h manual soak; no data loss | 4–6 days |
| **M6 — 1.0** | Release candidate, changelog, release notes, public source at release, tag, artifacts | Definition of done met; known limitations documented | 1–2 days |

**Total:** roughly **3–5 weeks** of focused engineering plus QA. A functional daily-driver build should exist after M3; do not call it production ready until M5.

### 6.1 Commit and GitHub workflow

- This plan is committed first. Thereafter, commit and push after every self-contained change (at least once per working session); no uncommitted work should be left behind.
- Conventional Commits (`feat:`, `fix:`, `docs:`, `chore:`, `test:`); small, reviewable commits; no direct secrets/keys/model binaries in history.
- GitHub Actions run on every push: formatting, clippy, unit/integration tests, frontend typecheck/tests, and a release build. Green CI is required before moving on.
- Use GitHub milestones matching M0–M6 and issues for work items. PRs are optional for a solo project; commit messages and release notes carry the history.
- Repository stays **private during development**; flip public when the GPL source-availability obligation takes effect at first distribution (or earlier if desired).

### 6.2 Test strategy

- **Unit:** caption cue builder, SRT/VTT formatting, wrapping/Unicode width, join semantics, settings migration, manifest validation, model-store integrity, state machine transitions, database migrations.
- **Integration with TinyASR:** deterministic PCM fixtures through the live session and finalization, asserting text/cue results and timing; model download only in a dedicated integration job (cached), not required for ordinary unit tests.
- **Audio:** PulseAudio/PipeWire capture from microphone and a monitor source on the reference machine; both-mix tests; sample-rate/format fallback; device removal; no-audio errors.
- **UI:** frontend component tests with mocked IPC; Playwright/browser tests for onboarding/settings/history; Tauri-level smoke tests where feasible. Screenshot snapshots for the main states.
- **Manual platform matrix (KDE Wayland):** overlay above full-screen browser video and a media player; click-through (click a control underneath); focus stays in the target app; hotkey portal prompt and toggle; system audio monitor from a known 48 kHz sine/speech source; mic; both; multi-monitor; font size/opacity/position; idle collapse; screen lock; device unplug; suspend/resume; autostart; update; uninstall.
- **Soak/performance:** 2h automated PCM replay through the full service (no audio device) and 8h manual real-session run; memory/RSS sampling; CPU; queue-depth alarms; no leaked sessions or WebView memory growth.
- **Security/privacy:** verify no network traffic during captioning; model hash failure; malformed update metadata; malformed DB; malformed model files; logs do not contain caption text.
- **Accessibility:** keyboard-only onboarding/settings/session export; high-contrast and large-font presets; reduced-motion; contrast checks; screen-reader sanity check of main window.

### 6.3 Definition of done

- Linux support matrix works from packaged artifacts, not just `cargo run`.
- All P0 features are implemented; all P1/2 items are documented as later.
- Performance budgets are measured and recorded on the reference machine.
- No unresolved P0/P1 defects; no known data-loss path for committed captions.
- Checksummed installers, update checks, reproducible build instructions, GPL notices, source link.
- README, privacy page, troubleshooting, supported-platform matrix, and changelog are accurate.
- CI is green on the release commit; the release is tagged and pushed.

### 6.4 Risks and mitigations

| Risk | Mitigation |
|---|---|
| Tauri/gtk-layer-shell integration unreliable on Wayland | Phase 0 spike; fallback separate GTK3/WebKitGTK overlay process; ADR before M2 |
| Portal global shortcuts unavailable or awkward | Tray toggle + `captionr --toggle`; onboarding explains system shortcut settings; never block captions |
| System audio capture unavailable on a system | libpulse implementation; microphone fallback; clear error; test with Pulse null sink |
| Latency higher than expected on user hardware | Measure in M1; tune threads, queueing, UI coalescing; documented hardware/performance results; low-power option |
| Audio clocks/echo when capturing both | Align at 16 kHz; soft limiter; recommend headphones; test on reference; fallback to one source |
| Small model accuracy (names, accents, overlapping speech) | Accurate product copy; export/edit externally; context phrases/language auto later; no false diarization claims |
| TinyASR API/model churn | Pin commit + model revision; compatibility checks; upgrade only with fixtures and tests |
| GPL obligations | App source GPL-3.0-or-later; include licenses; private only until distribution; no closed-source plan |
| Tauri/WebKit dependency and memory | Lazy main window; single overlay WebView; measure; Linux packages/AppImage and documented dependencies |
| GNOME Wayland limitations | Explicitly unsupported for true overlay in 1.0; X11 session or fallback window; don't overpromise |
| Missing build packages on this machine | Provisioning script for the known Ubuntu 26.04 prerequisites; verify clean build in CI |
| Accidental privacy exposure | No audio storage, no telemetry, redacted logs, screen-lock pause/hide, visible active-source state |

### 6.5 Decisions I am assuming for approval

1. **Linux-first 1.0** (KDE Plasma Wayland primary, X11; other layer-shell compositors). Windows/macOS follow. If Windows must be in the 1.0 claim, tell me before implementation; it changes M1/M3/M5 materially.
2. **No editing, file import, translation, diarization, auto language, or audio recording in 1.0.** Export + sessions cover the core product.
3. **Bundle English model + VAD.** GPL-3.0-or-later for the app and models; repo private until release.
4. **Tauri overlay with layer-shell** and portal hotkey are the intended design; Phase 0 may switch to a separate overlay process if the spike fails.
5. **Private GitHub repo during development.** I will keep committing and pushing as work proceeds.

If these are acceptable, the next action is M1: provision the machine, run the five technical spikes, write ADRs, and commit the results. No release claim will be made for an untested platform or path.

---

## 7. References

- [tinyasr source](https://github.com/dkaraush/tinyasr) · [C API header](https://github.com/dkaraush/tinyasr/blob/main/include/tinyasr.h) · [Rust API](https://github.com/dkaraush/tinyasr/blob/main/src/lib.rs)
- [Model card / downloads](https://huggingface.co/TelegramMessenger/TinyASR) · [benchmark](https://huggingface.co/TelegramMessenger/TinyASR/blob/main/benchmark.svg)
- [License](https://github.com/dkaraush/tinyasr/blob/main/LICENSE) · [app-store exception](https://github.com/dkaraush/tinyasr/blob/main/LICENSE-EXCEPTION.md)
- [gtk-layer-shell](https://github.com/wmww/gtk-layer-shell) · [xdg-desktop-portal GlobalShortcuts](https://flatpak.github.io/xdg-desktop-portal/docs/doc-org.freedesktop.portal.GlobalShortcuts.html)
- [Tauri 2](https://tauri.app/) · [PulseAudio](https://www.freedesktop.org/wiki/Software/PulseAudio/)
