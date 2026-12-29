import {
  Check,
  ChevronDown,
  ExternalLink,
  FolderOpen,
  Keyboard,
  Layers,
  Mic,
  Monitor,
  Move,
  RefreshCw,
  Shield,
  Trash2,
  Type,
} from "lucide-react";
import { useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { api } from "../api";
import { languageName } from "../languages";
import type {
  AppConfig,
  AppInfo,
  AudioDevice,
  AudioInventory,
  AudioMode,
  CaptionMode,
  HotkeyStatus,
  LiveSnapshot,
  MonitorInfo,
  Notify,
  OverlaySettings,
  UpdateInfo,
} from "../types";
import { OverlayPreview } from "./OverlayPreview";
import {
  Button,
  ConfirmDialog,
  Segmented,
  Spinner,
  Switch,
} from "./ui";

function Section({
  title,
  description,
  icon,
  children,
}: {
  title: string;
  description?: string;
  icon: ReactNode;
  children: ReactNode;
}) {
  return (
    <section className="settings-section">
      <header className="settings-section-header">
        <span className="settings-section-icon">{icon}</span>
        <div>
          <h2>{title}</h2>
          {description ? <p>{description}</p> : null}
        </div>
      </header>
      <div className="settings-section-body">{children}</div>
    </section>
  );
}

function DeviceSelect({
  id,
  label,
  value,
  devices,
  disabled,
  onChange,
}: {
  id: string;
  label: string;
  value: string | null;
  devices: AudioDevice[];
  disabled?: boolean;
  onChange: (value: string | null) => void;
}) {
  const missing = value && !devices.some((device) => device.id === value);
  return (
    <div className="field">
      <label htmlFor={id}>{label}</label>
      <div className="select-wrap">
        <select
          id={id}
          value={value ?? ""}
          disabled={disabled}
          onChange={(event) => onChange(event.target.value || null)}
        >
          <option value="">System default</option>
          {devices.map((device) => (
            <option key={device.id} value={device.id}>
              {device.label}
              {device.is_default ? " (default)" : ""}
            </option>
          ))}
          {missing ? <option value={value}>{value} (unavailable)</option> : null}
        </select>
        <ChevronDown size={15} aria-hidden="true" />
      </div>
    </div>
  );
}

export function SettingsPage({
  config,
  live,
  audio,
  audioError,
  hotkey,
  appInfo,
  onSaveConfig,
  refreshAudio,
  notify,
  updateInfo,
  checkingUpdates,
  onCheckUpdates,
}: {
  config: AppConfig;
  live: LiveSnapshot;
  audio: AudioInventory | null;
  audioError: string | null;
  hotkey: HotkeyStatus;
  appInfo: AppInfo | null;
  onSaveConfig: (config: AppConfig) => Promise<AppConfig>;
  refreshAudio: () => Promise<void>;
  notify: Notify;
  updateInfo: UpdateInfo | null;
  checkingUpdates: boolean;
  onCheckUpdates: () => Promise<void>;
}) {
  const [draft, setDraft] = useState(config);
  const [saving, setSaving] = useState(false);
  const [refreshingAudio, setRefreshingAudio] = useState(false);
  const [shortcutBusy, setShortcutBusy] = useState(false);
  const [overlayEditBusy, setOverlayEditBusy] = useState(false);
  const [monitors, setMonitors] = useState<MonitorInfo[]>([]);
  const [clearTarget, setClearTarget] = useState(false);
  const [clearing, setClearing] = useState(false);
  const savedRef = useRef(JSON.stringify(config));
  const latestDraftRef = useRef(JSON.stringify(draft));
  latestDraftRef.current = JSON.stringify(draft);

  const active = live.phase === "starting" || live.phase === "captioning" || live.phase === "stopping";
  const dirty = JSON.stringify(draft) !== savedRef.current;

  // The live overlay can save layout changes while Settings is open. Pull
  // those changes in when there are no unsaved local edits.
  useEffect(() => {
    const next = JSON.stringify(config);
    if (next === savedRef.current) return;
    const hadLocalEdits = latestDraftRef.current !== savedRef.current;
    savedRef.current = next;
    if (!hadLocalEdits) setDraft(config);
  }, [config]);

  useEffect(() => {
    let cancelled = false;
    void api
      .getMonitors()
      .then((result) => {
        if (!cancelled) setMonitors(result);
      })
      .catch(() => undefined);
    return () => {
      cancelled = true;
    };
  }, []);

  useEffect(() => {
    if (!dirty || saving) return;
    const draftJson = JSON.stringify(draft);
    const timer = window.setTimeout(async () => {
      setSaving(true);
      try {
        const saved = await onSaveConfig(draft);
        savedRef.current = JSON.stringify(saved);
        if (latestDraftRef.current === draftJson) setDraft(saved);
      } catch (error) {
        notify(String(error), "error");
        if (latestDraftRef.current === draftJson) {
          const previous = JSON.parse(savedRef.current) as AppConfig;
          setDraft(previous);
        }
      } finally {
        setSaving(false);
      }
    }, 650);
    return () => window.clearTimeout(timer);
  }, [draft, dirty, saving, onSaveConfig, notify]);

  const microphones = useMemo(
    () => audio?.devices.filter((device) => device.kind === "microphone") ?? [],
    [audio],
  );
  const systemDevices = useMemo(
    () => audio?.devices.filter((device) => device.kind === "system_audio") ?? [],
    [audio],
  );
  const activePackLanguage = languageName(config.language);

  function update(mutator: (current: AppConfig) => AppConfig) {
    setDraft((current) => mutator(current));
  }

  function updateOverlay(patch: Partial<OverlaySettings>) {
    update((current) => ({ ...current, overlay: { ...current.overlay, ...patch } }));
  }

  async function startOverlayEditing() {
    setOverlayEditBusy(true);
    try {
      const draftJson = JSON.stringify(draft);
      const saved = await onSaveConfig(draft);
      savedRef.current = JSON.stringify(saved);
      if (latestDraftRef.current === draftJson) setDraft(saved);
      await api.startOverlayEdit();
      notify("Drag the overlay to move or resize it. Choose Done or press Esc when finished.");
    } catch (error) {
      notify(String(error), "error");
    } finally {
      setOverlayEditBusy(false);
    }
  }

  async function handleRefreshAudio() {
    setRefreshingAudio(true);
    try {
      await refreshAudio();
    } catch (error) {
      notify(String(error), "error");
    } finally {
      setRefreshingAudio(false);
    }
  }

  async function retryShortcut() {
    setShortcutBusy(true);
    try {
      await api.registerHotkey();
      notify("Asking your desktop to register the shortcut…");
    } catch (error) {
      notify(String(error), "error");
    } finally {
      setShortcutBusy(false);
    }
  }

  async function openShortcutSettings() {
    setShortcutBusy(true);
    try {
      await api.openHotkeySettings();
    } catch (error) {
      notify(String(error), "error");
    } finally {
      setShortcutBusy(false);
    }
  }

  async function clearHistory() {
    setClearing(true);
    try {
      await api.clearHistory();
      notify("Caption history cleared.", "success");
      setClearTarget(false);
    } catch (error) {
      notify(String(error), "error");
    } finally {
      setClearing(false);
    }
  }

  const deviceSelectsDisabled = active || !audio;

  return (
    <div className="page">
      <header className="page-header">
        <div>
          <h1>Settings</h1>
          <p className="page-subtitle">
            Changes apply automatically. Audio and model changes take effect on the next session.
          </p>
        </div>
        <span className={`save-indicator ${saving ? "is-saving" : dirty ? "is-dirty" : ""}`}>
          {saving ? (
            <>
              <Spinner /> Saving
            </>
          ) : dirty ? (
            "Unsaved changes"
          ) : (
            <>
              <Check size={14} /> All changes saved
            </>
          )}
        </span>
      </header>

      <div className="settings-layout">
        <div className="settings-main">
          <Section
            title="Audio"
            description="Choose what Captionr listens to. Audio is processed in memory and never recorded."
            icon={<Mic size={19} />}
          >
            <div className="field">
              <span className="field-label">Source</span>
              <Segmented<AudioMode>
                ariaLabel="Audio source"
                value={draft.audio.source}
                onChange={(source) => {
                  if (active) return;
                  update((current) => ({ ...current, audio: { ...current.audio, source } }));
                }}
                options={[
                  {
                    value: "microphone",
                    label: "Microphone",
                    icon: <Mic size={15} />,
                    disabled: active,
                  },
                  {
                    value: "system",
                    label: "System audio",
                    icon: <Monitor size={15} />,
                    disabled: active,
                  },
                  {
                    value: "both",
                    label: "Both",
                    icon: <Layers size={15} />,
                    disabled: active,
                  },
                ]}
              />
            </div>

            {audioError ? (
              <div className="callout callout-error compact">
                <span>{audioError}</span>
              </div>
            ) : null}

            <div className="field-grid">
              <DeviceSelect
                id="settings-microphone"
                label="Microphone"
                value={draft.audio.microphone}
                devices={microphones}
                disabled={deviceSelectsDisabled || draft.audio.source === "system"}
                onChange={(value) =>
                  update((current) => ({
                    ...current,
                    audio: { ...current.audio, microphone: value },
                  }))
                }
              />
              <DeviceSelect
                id="settings-system"
                label="System audio"
                value={draft.audio.system_source}
                devices={systemDevices}
                disabled={deviceSelectsDisabled || draft.audio.source === "microphone"}
                onChange={(value) =>
                  update((current) => ({
                    ...current,
                    audio: { ...current.audio, system_source: value },
                  }))
                }
              />
            </div>
            <div className="inline-actions">
              <button
                type="button"
                className="text-link"
                onClick={() => void handleRefreshAudio()}
                disabled={refreshingAudio}
              >
                <RefreshCw size={14} className={refreshingAudio ? "spin" : ""} />
                {refreshingAudio ? "Refreshing…" : "Refresh devices"}
              </button>
              {active ? <span className="hint">Stop captions to change the source.</span> : null}
            </div>
            {draft.audio.source === "both" ? (
              <p className="hint">
                Use headphones when capturing both to avoid hearing the same voice twice.
              </p>
            ) : null}
          </Section>

          <Section
            title="Caption overlay"
            description="The floating window that appears over your desktop. It never takes keyboard focus."
            icon={<Type size={19} />}
          >
            <OverlayPreview settings={draft.overlay} />
            <div className="overlay-edit-row">
              <Button
                variant="secondary"
                icon={<Move size={15} />}
                disabled={overlayEditBusy || saving}
                onClick={() => void startOverlayEditing()}
              >
                {overlayEditBusy ? "Preparing…" : "Move & resize on screen"}
              </Button>
              <span className="hint">
                Drag the live overlay to move it, or drag its right edge to resize it.
              </span>
            </div>
            <div className="field-grid field-grid-overlay">
              <div className="field field-full">
                <span className="field-label">Caption updates</span>
                <Segmented<CaptionMode>
                  ariaLabel="Caption update mode"
                  value={draft.overlay.caption_mode}
                  onChange={(caption_mode) => updateOverlay({ caption_mode })}
                  options={[
                    { value: "streaming", label: "Streaming" },
                    { value: "sentence_blocks", label: "Sentence blocks" },
                  ]}
                />
                <p className="hint">
                  {draft.overlay.caption_mode === "sentence_blocks"
                    ? "Sentence blocks replace the whole caption when a sentence is complete. Longer sentences split to fit the selected line count."
                    : "Streaming updates captions as words are recognized."}
                </p>
              </div>
              <div className="field">
                <label htmlFor="overlay-font">Font size</label>
                <div className="range-row">
                  <input
                    id="overlay-font"
                    type="range"
                    min={24}
                    max={72}
                    step={2}
                    value={draft.overlay.font_size}
                    onChange={(event) => updateOverlay({ font_size: Number(event.target.value) })}
                  />
                  <span className="range-value">{draft.overlay.font_size}px</span>
                </div>
              </div>
              <div className="field">
                <span className="field-label">Lines</span>
                <Segmented<string>
                  ariaLabel="Caption lines"
                  value={String(draft.overlay.lines)}
                  onChange={(value) => updateOverlay({ lines: Number(value) })}
                  options={["1", "2", "3"].map((value) => ({
                    value,
                    label: value,
                  }))}
                />
              </div>
              <div className="field">
                <label htmlFor="overlay-width">Maximum width</label>
                <div className="range-row">
                  <input
                    id="overlay-width"
                    type="range"
                    min={360}
                    max={2400}
                    step={20}
                    value={draft.overlay.max_width}
                    onChange={(event) => updateOverlay({ max_width: Number(event.target.value) })}
                  />
                  <span className="range-value">{draft.overlay.max_width}px</span>
                </div>
              </div>
              <div className="field">
                <label htmlFor="overlay-opacity">Background opacity</label>
                <div className="range-row">
                  <input
                    id="overlay-opacity"
                    type="range"
                    min={0.4}
                    max={1}
                    step={0.02}
                    value={draft.overlay.opacity}
                    onChange={(event) => updateOverlay({ opacity: Number(event.target.value) })}
                  />
                  <span className="range-value">{Math.round(draft.overlay.opacity * 100)}%</span>
                </div>
              </div>
              <div className="field">
                <span className="field-label">Position</span>
                <Segmented<"bottom" | "top">
                  ariaLabel="Overlay position"
                  value={draft.overlay.anchor}
                  onChange={(anchor) => updateOverlay({ anchor })}
                  options={[
                    { value: "bottom", label: "Bottom" },
                    { value: "top", label: "Top" },
                  ]}
                />
              </div>
              <div className="field">
                <label htmlFor="overlay-monitor">Monitor</label>
                <div className="select-wrap">
                  <select
                    id="overlay-monitor"
                    value={draft.overlay.monitor ?? ""}
                    onChange={(event) => updateOverlay({ monitor: event.target.value || null })}
                  >
                    <option value="">Primary monitor</option>
                    {monitors.map((monitor) => (
                      <option key={monitor.index} value={String(monitor.index)}>
                        {monitor.name}
                        {monitor.is_primary ? " (primary)" : ""} · {monitor.width}×{monitor.height}
                      </option>
                    ))}
                    {draft.overlay.monitor &&
                    !monitors.some(
                      (monitor) => String(monitor.index) === draft.overlay.monitor,
                    ) ? (
                      <option value={draft.overlay.monitor}>{draft.overlay.monitor} (unavailable)</option>
                    ) : null}
                  </select>
                  <ChevronDown size={15} aria-hidden="true" />
                </div>
              </div>
              <div className="field">
                <label htmlFor="overlay-margin">Screen margin</label>
                <div className="range-row">
                  <input
                    id="overlay-margin"
                    type="range"
                    min={0}
                    max={2000}
                    step={4}
                    value={draft.overlay.margin}
                    onChange={(event) => updateOverlay({ margin: Number(event.target.value) })}
                  />
                  <span className="range-value">{draft.overlay.margin}px</span>
                </div>
              </div>
              <div className="field">
                <label htmlFor="overlay-collapse">Collapse when quiet</label>
                <div className="range-row">
                  <input
                    id="overlay-collapse"
                    type="range"
                    min={0}
                    max={120}
                    step={5}
                    value={draft.overlay.collapse_after_secs}
                    onChange={(event) =>
                      updateOverlay({ collapse_after_secs: Number(event.target.value) })
                    }
                  />
                  <span className="range-value">
                    {draft.overlay.collapse_after_secs === 0
                      ? "Never"
                      : `${draft.overlay.collapse_after_secs}s`}
                  </span>
                </div>
              </div>
            </div>
            <div className="switch-stack">
              <Switch
                checked={
                  draft.overlay.show_metadata &&
                  draft.overlay.caption_mode === "streaming"
                }
                disabled={draft.overlay.caption_mode === "sentence_blocks"}
                onChange={(show_metadata) => updateOverlay({ show_metadata })}
                label="Show source, language, and timer"
                description={
                  draft.overlay.caption_mode === "sentence_blocks"
                    ? "Hidden while sentence blocks are selected."
                    : "A subtle status row above the caption text."
                }
              />
              <Switch
                checked={draft.overlay.high_contrast}
                onChange={(high_contrast) => updateOverlay({ high_contrast })}
                label="High contrast panel"
                description="Use a solid near-black background for maximum readability."
              />
              <Switch
                checked={draft.overlay.reduced_motion}
                onChange={(reduced_motion) => updateOverlay({ reduced_motion })}
                label="Reduce motion"
                description="Disable subtle fade and expand animations."
              />
            </div>
          </Section>

          <Section
            title="Shortcut"
            description="Toggle captions from any application."
            icon={<Keyboard size={19} />}
          >
            <div className="shortcut-settings">
              <div className="shortcut-current">
                {hotkey.ok && hotkey.shortcut ? (
                  <kbd>{hotkey.shortcut}</kbd>
                ) : (
                  <span className="shortcut-unset">Not assigned</span>
                )}
                <span className={`hotkey-state ${hotkey.ok ? "is-ok" : "is-warn"}`}>
                  {hotkey.ok ? "Registered" : "Not registered"}
                </span>
              </div>
              <p className="hint">{hotkey.message}</p>
            </div>
            {hotkey.backend === "x11" ? (
              <div className="field">
                <label htmlFor="settings-shortcut">Preferred shortcut</label>
                <input
                  id="settings-shortcut"
                  type="text"
                  value={draft.general.toggle_shortcut}
                  disabled={active}
                  spellCheck={false}
                  onChange={(event) =>
                    update((current) => ({
                      ...current,
                      general: { ...current.general, toggle_shortcut: event.target.value },
                    }))
                  }
                />
                <p className="hint">
                  Use a chord like Ctrl+Alt+C. The shortcut is registered with X11 while the app is running.
                </p>
                {!hotkey.ok ? (
                  <div className="inline-actions">
                    <Button
                      variant="secondary"
                      icon={<RefreshCw size={15} className={shortcutBusy ? "spin" : ""} />}
                      disabled={shortcutBusy || active}
                      onClick={() => void retryShortcut()}
                    >
                      Try again
                    </Button>
                  </div>
                ) : null}
              </div>
            ) : (
              <>
                <p className="hint">
                  {hotkey.backend === "kde"
                    ? "Use KDE’s shortcut settings to choose or change this key, or to restore Ctrl+Alt+C if it was removed."
                    : "Use your desktop’s shortcut settings to choose or change this key, or to restore it if it was removed. Changes are reflected here automatically."}
                </p>
                <div className="inline-actions">
                  <Button
                    variant="secondary"
                    icon={<ExternalLink size={15} />}
                    disabled={shortcutBusy}
                    onClick={() => void openShortcutSettings()}
                  >
                    {hotkey.ok ? "Change shortcut" : "Open shortcut settings"}
                  </Button>
                  {!hotkey.ok ? (
                    <Button
                      variant="ghost"
                      icon={<RefreshCw size={15} className={shortcutBusy ? "spin" : ""} />}
                      disabled={shortcutBusy || active}
                      onClick={() => void retryShortcut()}
                    >
                      Try again
                    </Button>
                  ) : null}
                </div>
              </>
            )}
          </Section>

          <Section
            title="Storage & privacy"
            description="Caption text lives on this device. Audio is never stored."
            icon={<Shield size={19} />}
          >
            <Switch
              checked={draft.storage.save_sessions}
              onChange={(save_sessions) =>
                update((current) => ({
                  ...current,
                  storage: { ...current.storage, save_sessions },
                }))
              }
              label="Save caption sessions"
              description="Keep transcripts and timings in local history for copying and export."
            />
            <div className="path-row">
              <div>
                <span className="field-label">Local data</span>
                <code>{appInfo?.database_file ?? "Configured at first launch"}</code>
              </div>
              {appInfo ? (
                <Button
                  variant="ghost"
                  icon={<FolderOpen size={15} />}
                  onClick={() =>
                    void api
                      .openPath(appInfo.models_dir.replace(/\/models$/, ""))
                      .catch((error) => notify(String(error), "error"))
                  }
                >
                  Open folder
                </Button>
              ) : null}
            </div>
            <div className="danger-zone">
              <div>
                <strong>Clear caption history</strong>
                <p>Delete every saved session from this device. This cannot be undone.</p>
              </div>
              <Button
                variant="danger"
                icon={<Trash2 size={15} />}
                onClick={() => setClearTarget(true)}
              >
                Clear history
              </Button>
            </div>
          </Section>

          <Section
            title="General"
            description="Startup and background behavior."
            icon={<Monitor size={19} />}
          >
            <Switch
              checked={draft.general.autostart}
              onChange={(autostart) =>
                update((current) => ({
                  ...current,
                  general: { ...current.general, autostart },
                }))
              }
              label="Start Captionr with my desktop session"
              description="Captionr starts hidden in the tray and is ready for your shortcut."
            />
            <Switch
              checked={draft.general.check_updates}
              onChange={(check_updates) =>
                update((current) => ({
                  ...current,
                  general: { ...current.general, check_updates },
                }))
              }
              label="Check for updates"
              description="Captionr checks for new releases but never sends caption data or telemetry."
            />
            <div className="update-row">
              <div>
                <span className="field-label">Version {appInfo?.version ?? "1.0.0"}</span>
                {updateInfo ? (
                  <p className={updateInfo.available ? "update-available" : "hint"}>
                    {updateInfo.available
                      ? `Version ${updateInfo.latest_version} is available.`
                      : "You’re running the latest version."}
                  </p>
                ) : (
                  <p className="hint">Check GitHub for a newer release.</p>
                )}
              </div>
              <div className="inline-actions">
                <Button
                  variant="secondary"
                  icon={<RefreshCw size={15} className={checkingUpdates ? "spin" : ""} />}
                  disabled={checkingUpdates}
                  onClick={() => void onCheckUpdates()}
                >
                  {checkingUpdates ? "Checking…" : "Check now"}
                </Button>
                {updateInfo?.available && updateInfo.url ? (
                  <Button
                    variant="ghost"
                    icon={<ExternalLink size={15} />}
                    onClick={() =>
                      void api
                        .openUrl(updateInfo.url)
                        .catch((error) => notify(String(error), "error"))
                    }
                  >
                    Release notes
                  </Button>
                ) : null}
              </div>
            </div>
            {appInfo ? (
              <p className="hint">
                Active language: {activePackLanguage} · Model revision {appInfo.model_revision.slice(0, 8)}
              </p>
            ) : null}
          </Section>
        </div>
      </div>

      {clearTarget ? (
        <ConfirmDialog
          title="Clear caption history?"
          message="Every saved session will be permanently deleted from this device. Your settings and language models stay."
          confirmLabel={clearing ? "Clearing…" : "Clear history"}
          danger
          busy={clearing}
          onConfirm={() => void clearHistory()}
          onCancel={() => {
            if (!clearing) setClearTarget(false);
          }}
        />
      ) : null}
    </div>
  );
}
