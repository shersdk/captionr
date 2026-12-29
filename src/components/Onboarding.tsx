import {
  ArrowRight,
  Captions,
  Check,
  ChevronDown,
  ChevronLeft,
  Download,
  Headphones,
  Keyboard,
  Languages,
  Layers,
  Mic,
  Monitor,
  Search,
  ShieldCheck,
  Type,
  Volume2,
} from "lucide-react";
import { useEffect, useMemo, useState } from "react";
import { formatBytes, languageChoices, languageName } from "../languages";
import type {
  AppConfig,
  AudioInventory,
  AudioMode,
  DownloadProgress,
  ModelsView,
  Notify,
  OverlayAnchor,
} from "../types";
import { OverlayPreview } from "./OverlayPreview";
import {
  Button,
  ProgressBar,
  Segmented,
  Spinner,
  Switch,
} from "./ui";

interface OnboardingProps {
  config: AppConfig;
  models: ModelsView | null;
  audio: AudioInventory | null;
  audioError: string | null;
  downloads: Record<string, DownloadProgress>;
  onSaveConfig: (config: AppConfig) => Promise<AppConfig>;
  onDownload: (packId: string) => Promise<void>;
  refreshAudio: () => Promise<void>;
  notify: Notify;
}

const STEPS = ["Welcome", "Sound", "Language", "Look", "Ready"];

function InlineSelect({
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
  devices: AudioInventory["devices"];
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

export function Onboarding({
  config,
  models,
  audio,
  audioError,
  downloads,
  onSaveConfig,
  onDownload,
  refreshAudio,
  notify,
}: OnboardingProps) {
  const [step, setStep] = useState(0);
  const [draft, setDraft] = useState(config);
  const [languageSearch, setLanguageSearch] = useState("");
  const [downloading, setDownloading] = useState(false);
  const [finishing, setFinishing] = useState(false);
  const [refreshing, setRefreshing] = useState(false);

  const microphones = useMemo(
    () => audio?.devices.filter((device) => device.kind === "microphone") ?? [],
    [audio],
  );
  const systemDevices = useMemo(
    () => audio?.devices.filter((device) => device.kind === "system_audio") ?? [],
    [audio],
  );
  const hasMicrophone = microphones.length > 0;
  const hasSystem = systemDevices.length > 0;

  useEffect(() => {
    if (!audio) return;
    const defaultMicrophone =
      audio.default_microphone ??
      microphones.find((device) => device.is_default)?.id ??
      microphones[0]?.id ??
      null;
    const defaultSystem =
      audio.default_system ??
      systemDevices.find((device) => device.is_default)?.id ??
      systemDevices[0]?.id ??
      null;
    setDraft((current) => {
      let source = current.audio.source;
      if (source === "microphone" && !defaultMicrophone) {
        source = defaultSystem ? "system" : source;
      } else if (source === "system" && !defaultSystem) {
        source = defaultMicrophone ? "microphone" : source;
      } else if (source === "both" && (!defaultMicrophone || !defaultSystem)) {
        source = defaultMicrophone ? "microphone" : defaultSystem ? "system" : source;
      }
      return {
        ...current,
        audio: {
          ...current.audio,
          source,
          microphone: current.audio.microphone ?? defaultMicrophone,
          system_source: current.audio.system_source ?? defaultSystem,
        },
      };
    });
  }, [audio, microphones, systemDevices]);

  const choices = useMemo(
    () => (models ? languageChoices(models.packs, draft.model_pack) : []),
    [models, draft.model_pack],
  );
  const filteredChoices = useMemo(() => {
    const query = languageSearch.trim().toLowerCase();
    if (!query) return choices;
    return choices.filter(
      (choice) =>
        choice.name.toLowerCase().includes(query) ||
        choice.code.toLowerCase().includes(query) ||
        choice.packId.toLowerCase().includes(query),
    );
  }, [choices, languageSearch]);
  const selectedChoice = choices.find(
    (choice) => choice.code === draft.language && choice.packId === draft.model_pack,
  );
  const selectedPack = models?.packs.find((candidate) => candidate.id === draft.model_pack) ?? null;
  const selectedPackInstalled = Boolean(selectedPack?.installed);
  const selectedProgress = downloads[draft.model_pack];
  const selectedDownloading =
    Boolean(selectedProgress) || Boolean(selectedPack && models?.downloading.includes(selectedPack.id));

  const sourceAvailable = (mode: AudioMode) => {
    if (mode === "microphone") return hasMicrophone;
    if (mode === "system") return hasSystem;
    return hasMicrophone && hasSystem;
  };
  const audioReady = Boolean(audio) && sourceAvailable(draft.audio.source);
  const languageReady = selectedPackInstalled;

  const canContinue =
    step === 1 ? audioReady : step === 2 ? languageReady : true;

  async function next() {
    if (step < STEPS.length - 1 && canContinue) {
      setStep((value) => value + 1);
    }
  }

  async function refresh() {
    setRefreshing(true);
    try {
      await refreshAudio();
    } catch (error) {
      notify(String(error), "error");
    } finally {
      setRefreshing(false);
    }
  }

  async function beginDownload() {
    if (!selectedPack || downloading) return;
    setDownloading(true);
    try {
      await onDownload(selectedPack.id);
    } catch (error) {
      notify(String(error), "error");
    } finally {
      setDownloading(false);
    }
  }

  async function finish() {
    setFinishing(true);
    try {
      await onSaveConfig({
        ...draft,
        onboarding_complete: true,
        audio: {
          ...draft.audio,
          microphone: draft.audio.microphone ?? null,
          system_source: draft.audio.system_source ?? null,
        },
      });
      notify("Captionr is ready. Press your shortcut from any app.", "success");
    } catch (error) {
      notify(String(error), "error");
    } finally {
      setFinishing(false);
    }
  }

  const sourceLabel = {
    microphone: "Microphone",
    system: "System audio",
    both: "Microphone + system audio",
  }[draft.audio.source];

  return (
    <div className="onboarding-shell">
      <aside className="onboarding-rail">
        <div className="brand-mark">
          <span className="brand-icon">
            <Captions size={19} />
          </span>
          <span className="brand-name">Captionr</span>
        </div>
        <div className="onboarding-rail-copy">
          <p className="eyebrow">First-run setup</p>
          <h2>One small step to captions everywhere.</h2>
          <p>
            Everything is processed on this computer. No account, no cloud, no audio saved.
          </p>
        </div>
        <ol className="step-list" aria-label="Setup steps">
          {STEPS.map((label, index) => (
            <li
              key={label}
              className={`${index === step ? "is-current" : ""} ${index < step ? "is-done" : ""}`}
            >
              <span className="step-number">{index < step ? <Check size={13} /> : index + 1}</span>
              <span>{label}</span>
            </li>
          ))}
        </ol>
        <div className="onboarding-rail-footer">
          <ShieldCheck size={16} />
          <span>Private by design</span>
        </div>
      </aside>

      <main className="onboarding-panel">
        <div className="onboarding-progress" aria-hidden="true">
          {STEPS.map((label, index) => (
            <span key={label} className={index <= step ? "is-filled" : ""} />
          ))}
        </div>

        <div className="onboarding-content">
          {step === 0 ? (
            <section className="onboarding-step welcome-step">
              <span className="step-kicker">Captions for your whole desktop</span>
              <h1>
                See what you hear.
                <br />
                Right on your screen.
              </h1>
              <p className="onboarding-lede">
                Captionr puts live captions over videos, calls, and anything else playing or being said. It runs the entire speech model on your computer.
              </p>
              <div className="welcome-points">
                <div>
                  <Mic size={18} />
                  <div>
                    <strong>Pick your source</strong>
                    <span>Microphone, system audio, or both.</span>
                  </div>
                </div>
                <div>
                  <Volume2 size={18} />
                  <div>
                    <strong>Readable overlay</strong>
                    <span>Large text that never takes focus or blocks clicks.</span>
                  </div>
                </div>
                <div>
                  <Monitor size={18} />
                  <div>
                    <strong>Save and export</strong>
                    <span>Local sessions with SRT, VTT, and TXT export.</span>
                  </div>
                </div>
              </div>
            </section>
          ) : null}

          {step === 1 ? (
            <section className="onboarding-step">
              <span className="step-kicker">Audio</span>
              <h1>Where should we listen?</h1>
              <p className="onboarding-lede">
                Choose the audio you want captioned. You can switch this later from the Live page.
              </p>
              {audioError ? (
                <div className="callout callout-error">
                  <span>{audioError}</span>
                  <button type="button" className="text-link" onClick={() => void refresh()} disabled={refreshing}>
                    {refreshing ? "Refreshing…" : "Try again"}
                  </button>
                </div>
              ) : null}
              <Segmented<AudioMode>
                ariaLabel="Audio source"
                value={draft.audio.source}
                onChange={(source) => {
                  if (!sourceAvailable(source)) return;
                  setDraft((current) => ({ ...current, audio: { ...current.audio, source } }));
                }}
                options={[
                  {
                    value: "microphone",
                    label: "Microphone",
                    icon: <Mic size={16} />,
                    disabled: !hasMicrophone,
                  },
                  {
                    value: "system",
                    label: "System audio",
                    icon: <Monitor size={16} />,
                    disabled: !hasSystem,
                  },
                  {
                    value: "both",
                    label: "Both",
                    icon: <Layers size={16} />,
                    disabled: !hasMicrophone || !hasSystem,
                  },
                ]}
              />
              <div className="field-grid">
                <InlineSelect
                  id="onboarding-microphone"
                  label="Microphone device"
                  value={draft.audio.microphone}
                  devices={microphones}
                  disabled={!hasMicrophone || draft.audio.source === "system" || !audio}
                  onChange={(value) =>
                    setDraft((current) => ({
                      ...current,
                      audio: { ...current.audio, microphone: value },
                    }))
                  }
                />
                <InlineSelect
                  id="onboarding-system"
                  label="System audio output"
                  value={draft.audio.system_source}
                  devices={systemDevices}
                  disabled={!hasSystem || draft.audio.source === "microphone" || !audio}
                  onChange={(value) =>
                    setDraft((current) => ({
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
                  onClick={() => void refresh()}
                  disabled={refreshing}
                >
                  {refreshing ? "Refreshing devices…" : "Refresh audio devices"}
                </button>
                {!audio && !audioError ? <Spinner label="Looking for audio devices…" /> : null}
              </div>
              {draft.audio.source === "both" ? (
                <p className="hint">
                  Headphones are recommended when capturing both, so the microphone does not hear the same voice twice.
                </p>
              ) : null}
              {!audio && !audioError ? (
                <p className="hint">Looking for your audio server…</p>
              ) : null}
            </section>
          ) : null}

          {step === 2 ? (
            <section className="onboarding-step">
              <span className="step-kicker">Language</span>
              <h1>Which language will you caption?</h1>
              <p className="onboarding-lede">
                The model recognizes one language at a time. You can add more packs later.
              </p>
              <div className="search-box">
                <Search size={16} />
                <input
                  type="search"
                  value={languageSearch}
                  onChange={(event) => setLanguageSearch(event.target.value)}
                  placeholder="Search languages…"
                  aria-label="Search languages"
                  autoFocus
                />
              </div>
              <div className="language-list" role="listbox" aria-label="Languages">
                {!models ? (
                  <Spinner label="Reading available models…" />
                ) : filteredChoices.length === 0 ? (
                  <p className="hint">No language matches “{languageSearch}”.</p>
                ) : (
                  filteredChoices.map((choice) => (
                    <button
                      key={`${choice.packId}-${choice.code}`}
                      type="button"
                      role="option"
                      aria-selected={
                        choice.code === draft.language && choice.packId === draft.model_pack
                      }
                      className={`language-option ${
                        choice.code === draft.language && choice.packId === draft.model_pack
                          ? "is-selected"
                          : ""
                      }`}
                      onClick={() => {
                        setDraft((current) => ({
                          ...current,
                          language: choice.code,
                          model_pack: choice.packId,
                        }));
                      }}
                    >
                      <span className="language-copy">
                        <strong>{choice.name}</strong>
                        <span>{choice.code.toUpperCase()}</span>
                      </span>
                      <span className={`pack-state ${choice.packInstalled ? "is-ready" : ""}`}>
                        {choice.packInstalled ? (
                          <>
                            <Check size={13} /> Installed
                          </>
                        ) : (
                          <>
                            <Download size={13} /> {formatBytes(choice.packSize)}
                          </>
                        )}
                      </span>
                    </button>
                  ))
                )}
              </div>

              {selectedChoice || selectedPack ? (
                <div className="selected-pack-card">
                  <div className="selected-pack-copy">
                    <span className="field-label">Selected pack</span>
                    <strong>{selectedPack ? selectedPack.languages.map(languageName).join(" · ") : languageName(draft.language)}</strong>
                    <span className="hint">
                      {selectedPack ? formatBytes(selectedPack.compressed_size) : "Model pack"}
                      {selectedPack?.installed ? " · ready" : ""}
                    </span>
                  </div>
                  {selectedPack && !selectedPack.installed ? (
                    <div className="selected-pack-action">
                      {selectedProgress ? (
                        <ProgressBar
                          value={selectedProgress.downloaded}
                          max={selectedProgress.total}
                          label="Downloading language pack"
                        />
                      ) : selectedDownloading ? (
                        <Spinner label="Starting download…" />
                      ) : (
                        <Button
                          variant="primary"
                          icon={<Download size={15} />}
                          onClick={() => void beginDownload()}
                          disabled={downloading || selectedDownloading}
                        >
                          Download {formatBytes(selectedPack.compressed_size)}
                        </Button>
                      )}
                    </div>
                  ) : (
                    <span className="ready-badge">
                      <Check size={14} /> Ready
                    </span>
                  )}
                </div>
              ) : null}
            </section>
          ) : null}

          {step === 3 ? (
            <section className="onboarding-step">
              <span className="step-kicker">Appearance</span>
              <h1>How should captions look?</h1>
              <p className="onboarding-lede">
                These are the defaults for the floating caption panel. You can change everything in Settings later.
              </p>
              <div className="style-layout">
                <OverlayPreview settings={draft.overlay} />
                <div className="style-controls">
                  <div className="field">
                    <label htmlFor="onboarding-font">Font size</label>
                    <div className="range-row">
                      <input
                        id="onboarding-font"
                        type="range"
                        min={24}
                        max={72}
                        step={2}
                        value={draft.overlay.font_size}
                        onChange={(event) =>
                          setDraft((current) => ({
                            ...current,
                            overlay: { ...current.overlay, font_size: Number(event.target.value) },
                          }))
                        }
                      />
                      <span className="range-value">{draft.overlay.font_size}px</span>
                    </div>
                  </div>
                  <div className="field">
                    <span className="field-label">Lines</span>
                    <Segmented<string>
                      ariaLabel="Caption lines"
                      value={String(draft.overlay.lines)}
                      onChange={(value) =>
                        setDraft((current) => ({
                          ...current,
                          overlay: { ...current.overlay, lines: Number(value) },
                        }))
                      }
                      options={[
                        { value: "1", label: "1" },
                        { value: "2", label: "2" },
                        { value: "3", label: "3" },
                      ]}
                    />
                  </div>
                  <div className="field">
                    <span className="field-label">Position</span>
                    <Segmented<OverlayAnchor>
                      ariaLabel="Caption position"
                      value={draft.overlay.anchor}
                      onChange={(anchor) =>
                        setDraft((current) => ({
                          ...current,
                          overlay: { ...current.overlay, anchor },
                        }))
                      }
                      options={[
                        { value: "bottom", label: "Bottom" },
                        { value: "top", label: "Top" },
                      ]}
                    />
                  </div>
                  <div className="field">
                    <label htmlFor="onboarding-opacity">Background opacity</label>
                    <div className="range-row">
                      <input
                        id="onboarding-opacity"
                        type="range"
                        min={0.4}
                        max={1}
                        step={0.02}
                        value={draft.overlay.opacity}
                        onChange={(event) =>
                          setDraft((current) => ({
                            ...current,
                            overlay: { ...current.overlay, opacity: Number(event.target.value) },
                          }))
                        }
                      />
                      <span className="range-value">{Math.round(draft.overlay.opacity * 100)}%</span>
                    </div>
                  </div>
                </div>
              </div>
            </section>
          ) : null}

          {step === 4 ? (
            <section className="onboarding-step">
              <span className="step-kicker">You’re ready</span>
              <h1>One shortcut. Captions anywhere.</h1>
              <p className="onboarding-lede">
                Press the shortcut from any application to start captions. Your desktop may ask you to confirm it once.
              </p>
              <div className="setup-summary">
                <div className="summary-row">
                  <span className="summary-icon"><Headphones size={17} /></span>
                  <div>
                    <span className="field-label">Listening to</span>
                    <strong>{sourceLabel}</strong>
                  </div>
                </div>
                <div className="summary-row">
                  <span className="summary-icon"><Languages size={17} /></span>
                  <div>
                    <span className="field-label">Language</span>
                    <strong>{languageName(draft.language)}</strong>
                  </div>
                </div>
                <div className="summary-row">
                  <span className="summary-icon"><Type size={17} /></span>
                  <div>
                    <span className="field-label">Overlay</span>
                    <strong>
                      {draft.overlay.lines} line{draft.overlay.lines === 1 ? "" : "s"} ·{" "}
                      {draft.overlay.anchor === "bottom" ? "Bottom" : "Top"}
                    </strong>
                  </div>
                </div>
                <div className="summary-row">
                  <span className="summary-icon"><Keyboard size={17} /></span>
                  <div>
                    <span className="field-label">Toggle shortcut</span>
                    <strong><kbd>{draft.general.toggle_shortcut}</kbd></strong>
                  </div>
                </div>
              </div>
              <Switch
                checked={draft.general.autostart}
                onChange={(autostart) =>
                  setDraft((current) => ({
                    ...current,
                    general: { ...current.general, autostart },
                  }))
                }
                label="Start Captionr when I sign in"
                description="It will live in the tray and wait for your shortcut."
              />
              <div className="callout callout-info">
                <Layers size={18} />
                <p>
                  Captionr never takes keyboard focus away from your work. The caption window is click-through.
                </p>
              </div>
            </section>
          ) : null}
        </div>

        <footer className="onboarding-footer">
          <div className="onboarding-footer-left">
            {step > 0 ? (
              <Button
                variant="ghost"
                icon={<ChevronLeft size={16} />}
                onClick={() => setStep((value) => Math.max(0, value - 1))}
                disabled={finishing}
              >
                Back
              </Button>
            ) : null}
          </div>
          <span className="onboarding-step-count">
            {step + 1} / {STEPS.length}
          </span>
          <div className="onboarding-footer-right">
            {step === STEPS.length - 1 ? (
              <Button
                variant="primary"
                icon={finishing ? <Spinner /> : <Check size={16} />}
                onClick={() => void finish()}
                disabled={finishing || !languageReady || !audioReady}
              >
                {finishing ? "Finishing…" : "Finish setup"}
              </Button>
            ) : (
              <Button
                variant="primary"
                icon={<ArrowRight size={16} />}
                onClick={() => void next()}
                disabled={!canContinue}
              >
                {step === 0 ? "Get started" : "Continue"}
              </Button>
            )}
          </div>
        </footer>
      </main>
    </div>
  );
}
