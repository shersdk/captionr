import {
  AudioLines,
  CircleAlert,
  Keyboard,
  Layers,
  Mic,
  Monitor,
  Play,
  Settings,
  Square,
} from "lucide-react";
import { useEffect, useMemo, useRef, useState } from "react";
import { formatElapsed, languageDisplay, sourceLabel } from "../format";
import type {
  AppConfig,
  AudioInventory,
  AudioMode,
  HotkeyStatus,
  LiveSnapshot,
  ModelsView,
  Notify,
  Page,
} from "../types";
import { Segmented, Spinner } from "./ui";

export function LivePage({
  config,
  live,
  hotkey,
  models,
  audio,
  audioError,
  onSaveConfig,
  onStart,
  onStop,
  notify,
  onNavigate,
}: {
  config: AppConfig;
  live: LiveSnapshot;
  hotkey: HotkeyStatus;
  models: ModelsView | null;
  audio: AudioInventory | null;
  audioError: string | null;
  onSaveConfig: (config: AppConfig) => Promise<AppConfig>;
  onStart: () => Promise<void>;
  onStop: () => Promise<void>;
  notify: Notify;
  onNavigate: (page: Page) => void;
}) {
  const [now, setNow] = useState(Date.now());
  const [busy, setBusy] = useState(false);
  const transcriptRef = useRef<HTMLDivElement | null>(null);

  useEffect(() => {
    if (!live.started_at_ms || live.phase === "idle" || live.phase === "error") return;
    const timer = window.setInterval(() => setNow(Date.now()), 1000);
    return () => window.clearInterval(timer);
  }, [live.started_at_ms, live.phase]);

  useEffect(() => {
    const element = transcriptRef.current;
    if (element) element.scrollTop = element.scrollHeight;
  }, [live.display_text]);

  const active = live.phase === "starting" || live.phase === "captioning" || live.phase === "stopping";
  const pack = models?.packs.find((candidate) => candidate.id === config.model_pack);
  const languages = useMemo(() => {
    if (
      live.model_languages.length > 0 &&
      live.model_pack_loaded === config.model_pack
    ) {
      return [...new Set([...live.model_languages, config.language])];
    }
    return pack?.languages ?? [config.language];
  }, [live.model_languages, live.model_pack_loaded, config.language, config.model_pack, pack]);

  const devices = audio?.devices ?? [];
  const hasMicrophone = devices.some((device) => device.kind === "microphone");
  const hasSystem = devices.some((device) => device.kind === "system_audio");
  const canUse = (mode: AudioMode) => {
    if (!audio) return true;
    if (mode === "microphone") return hasMicrophone;
    if (mode === "system") return hasSystem;
    return hasMicrophone && hasSystem;
  };

  async function updateConfig(next: AppConfig) {
    try {
      await onSaveConfig(next);
    } catch (error) {
      notify(String(error), "error");
    }
  }

  async function startOrStop() {
    if (busy) return;
    setBusy(true);
    try {
      if (live.phase === "captioning" || live.phase === "starting") {
        await onStop();
      } else if (live.phase !== "stopping") {
        await onStart();
      }
    } catch (error) {
      notify(String(error), "error");
    } finally {
      setBusy(false);
    }
  }

  const statusText = {
    idle: "Ready",
    starting: "Starting captions",
    captioning: "Captions on",
    stopping: "Finishing",
    error: "Needs attention",
  }[live.phase];

  return (
    <div className="page">
      <header className="page-header">
        <div>
          <p className="eyebrow">Live captions</p>
          <h1>What you hear, in words.</h1>
          <p className="page-subtitle">
            Captions appear in a click-through overlay above your desktop. Nothing leaves this computer.
          </p>
        </div>
        <span className={`status-pill status-${live.phase}`}>
          <span className="status-dot" aria-hidden="true" />
          {statusText}
        </span>
      </header>

      <section className={`live-hero phase-${live.phase}`}>
        <div className="live-hero-main">
          <div className="live-control-row">
            <button
              className={`primary-action ${live.phase === "captioning" || live.phase === "starting" ? "is-stop" : ""}`}
              onClick={startOrStop}
              disabled={busy || live.phase === "stopping"}
            >
              {busy ? (
                <Spinner />
              ) : live.phase === "captioning" || live.phase === "starting" ? (
                <Square size={19} fill="currentColor" />
              ) : (
                <Play size={19} fill="currentColor" />
              )}
              <span>
                {live.phase === "captioning" || live.phase === "starting"
                  ? "Stop captions"
                  : live.phase === "stopping"
                    ? "Finishing…"
                    : "Start captions"}
              </span>
            </button>
            <div className="live-clock" aria-label="Caption timer">
              {live.started_at_ms ? formatElapsed(live.started_at_ms, now) : "0:00"}
            </div>
          </div>
          <p className="live-description">
            {live.phase === "captioning"
              ? "Listening for speech. Captions update as you speak or play audio."
              : live.phase === "starting"
                ? "Preparing the model and opening your audio source."
                : live.phase === "stopping"
                  ? "Finishing the last words and saving this session."
                  : "Start captions, then speak or play something. Press the shortcut from any application."}
          </p>
          <div className="hotkey-row">
            {hotkey.ok && hotkey.shortcut ? (
              <span className="shortcut-chip">
                <Keyboard size={15} aria-hidden="true" />
                <kbd>{hotkey.shortcut}</kbd>
              </span>
            ) : (
              <span className="shortcut-chip shortcut-chip-unset">
                <Keyboard size={15} aria-hidden="true" />
                <span>Shortcut not set</span>
              </span>
            )}
            <span className="hotkey-note">
              {hotkey.ok
                ? "Works from any app."
                : hotkey.message || "Use this shortcut or the tray icon."}
            </span>
          </div>
        </div>

        <div className="live-side">
          <div className="side-label">Audio source</div>
          <Segmented<AudioMode>
            ariaLabel="Audio source"
            value={config.audio.source}
            onChange={(source) => {
              if (active) return;
              void updateConfig({ ...config, audio: { ...config.audio, source } });
            }}
            options={[
              {
                value: "microphone",
                label: "Microphone",
                icon: <Mic size={15} />,
                disabled: active || !canUse("microphone"),
              },
              {
                value: "system",
                label: "System audio",
                icon: <Monitor size={15} />,
                disabled: active || !canUse("system"),
              },
              {
                value: "both",
                label: "Both",
                icon: <Layers size={15} />,
                disabled: active || !canUse("both"),
              },
            ]}
          />
          <div className="select-field">
            <label htmlFor="live-language">Language</label>
            <select
              id="live-language"
              value={config.language}
              disabled={active}
              onChange={(event) =>
                void updateConfig({ ...config, language: event.target.value })
              }
            >
              {languages.map((code) => (
                <option key={code} value={code}>
                  {languageDisplay(code)}
                </option>
              ))}
            </select>
          </div>
          {audioError ? (
            <p className="inline-warning">
              <CircleAlert size={14} /> {audioError}
            </p>
          ) : null}
          <button className="text-link" onClick={() => onNavigate("settings")}>
            <Settings size={14} /> Audio devices and overlay
          </button>
        </div>
      </section>

      {live.phase === "error" && live.error ? (
        <div className="callout callout-error" role="alert">
          <CircleAlert size={18} />
          <div>
            <strong>Captions couldn’t start</strong>
            <p>{live.error}</p>
          </div>
        </div>
      ) : null}

      <section className="transcript-card">
        <header className="card-header">
          <div>
            <h2>Latest transcript</h2>
            <p>Shown live in the overlay. A copy is kept in Sessions.</p>
          </div>
          <div className="transcript-meta">
            <span>
              <AudioLines size={14} /> {sourceLabel(live.source ?? config.audio.source)}
            </span>
            <span>{languageDisplay(live.language ?? config.language)}</span>
          </div>
        </header>
        <div className="transcript-scroll" ref={transcriptRef}>
          {live.display_text ? (
            <p className="transcript-text" dir="auto">
              {live.display_text}
            </p>
          ) : (
            <div className="transcript-placeholder">
              {live.phase === "captioning" ? (
                <>
                  <span className="listening-dot" aria-hidden="true" />
                  <span>Listening for speech…</span>
                </>
              ) : (
                <>
                  <span className="transcript-placeholder-icon">
                    <AudioLines size={22} />
                  </span>
                  <span>Your captions will appear here when you start.</span>
                </>
              )}
            </div>
          )}
        </div>
      </section>

      <div className="quick-info-grid">
        <div className="quick-card">
          <h3>Private by design</h3>
          <p>Audio stays in memory. Captions are saved only in local history.</p>
        </div>
        <div className="quick-card">
          <h3>Overlay ready</h3>
          <p>Adjust text size, position, opacity, and monitor in Settings.</p>
        </div>
        <div className="quick-card">
          <h3>Captions on demand</h3>
          <p>
            {hotkey.ok
              ? `Press ${hotkey.shortcut ?? config.general.toggle_shortcut} from anywhere.`
              : "Use the tray or the button above if the shortcut is unavailable."}
          </p>
        </div>
      </div>
    </div>
  );
}
