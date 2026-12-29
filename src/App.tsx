import { listen } from "@tauri-apps/api/event";
import {
  BookOpen,
  Captions,
  Layers,
  List,
  Mic,
  Settings,
  ShieldCheck,
} from "lucide-react";
import { useCallback, useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { api } from "./api";
import { AboutPage } from "./components/AboutPage";
import { LivePage } from "./components/LivePage";
import { ModelsPage } from "./components/ModelsPage";
import { Onboarding } from "./components/Onboarding";
import { SessionsPage } from "./components/SessionsPage";
import { SettingsPage } from "./components/SettingsPage";
import { EmptyState, Spinner, ToastStack, useNotify } from "./components/ui";
import type {
  AppConfig,
  AppInfo,
  AudioInventory,
  DownloadFinished,
  DownloadProgress,
  HotkeyStatus,
  LiveSnapshot,
  ModelPackView,
  ModelsView,
  Page,
  ToastMessage,
  UpdateInfo,
} from "./types";
import "./styles.css";

const EMPTY_LIVE: LiveSnapshot = {
  phase: "idle",
  session_id: null,
  started_at_ms: null,
  source: null,
  language: null,
  model_pack: null,
  display_text: "",
  error: null,
  model_ready: false,
  model_languages: [],
  model_pack_loaded: null,
};

const EMPTY_HOTKEY: HotkeyStatus = {
  backend: "",
  ok: false,
  message: "Checking shortcut…",
  shortcut: null,
};

const NAV: { page: Page; label: string; icon: ReactNode }[] = [
  { page: "live", label: "Live", icon: <Mic size={18} /> },
  { page: "sessions", label: "Sessions", icon: <List size={18} /> },
  { page: "models", label: "Models", icon: <Layers size={18} /> },
  { page: "settings", label: "Settings", icon: <Settings size={18} /> },
  { page: "about", label: "About", icon: <BookOpen size={18} /> },
];

function App() {
  const [config, setConfig] = useState<AppConfig | null>(null);
  const [live, setLive] = useState<LiveSnapshot>(EMPTY_LIVE);
  const [hotkey, setHotkey] = useState<HotkeyStatus>(EMPTY_HOTKEY);
  const [models, setModels] = useState<ModelsView | null>(null);
  const [audio, setAudio] = useState<AudioInventory | null>(null);
  const [audioError, setAudioError] = useState<string | null>(null);
  const [appInfo, setAppInfo] = useState<AppInfo | null>(null);
  const [page, setPage] = useState<Page>("live");
  const [loading, setLoading] = useState(true);
  const [fatal, setFatal] = useState<string | null>(null);
  const [toasts, setToasts] = useState<ToastMessage[]>([]);
  const [downloads, setDownloads] = useState<Record<string, DownloadProgress>>({});
  const [updateInfo, setUpdateInfo] = useState<UpdateInfo | null>(null);
  const [checkingUpdates, setCheckingUpdates] = useState(false);
  const autoChecked = useRef(false);
  const notify = useNotify(setToasts);

  const refreshModels = useCallback(async () => {
    try {
      setModels(await api.getModelsState());
    } catch (error) {
      notify(String(error), "error");
    }
  }, [notify]);

  const refreshAudio = useCallback(async () => {
    try {
      setAudio(await api.getAudioInventory());
      setAudioError(null);
    } catch (error) {
      setAudioError(String(error));
      throw error;
    }
  }, []);

  useEffect(() => {
    let cancelled = false;
    async function load() {
      try {
        const [loadedConfig, loadedLive, loadedHotkey, loadedModels, loadedInfo] =
          await Promise.all([
            api.getConfig(),
            api.getLiveState(),
            api.getHotkeyStatus(),
            api.getModelsState(),
            api.getAppInfo(),
          ]);
        if (cancelled) return;
        setConfig(loadedConfig);
        setLive(loadedLive);
        setHotkey(loadedHotkey);
        setModels(loadedModels);
        setAppInfo(loadedInfo);
        try {
          setAudio(await api.getAudioInventory());
        } catch (error) {
          setAudioError(String(error));
        }
        setLoading(false);
      } catch (error) {
        if (cancelled) return;
        setFatal(String(error));
        setLoading(false);
      }
    }
    void load();
    return () => {
      cancelled = true;
    };
  }, []);

  useEffect(() => {
    let disposed = false;
    const unlisteners: Array<() => void> = [];
    const register = async () => {
      const offState = await listen<LiveSnapshot>("caption-state", (event) => {
        setLive(event.payload);
      });
      const offConfig = await listen<AppConfig>("config-changed", (event) => {
        setConfig(event.payload);
        void refreshModels();
      });
      const offHotkey = await listen<HotkeyStatus>("hotkey-status", (event) => {
        setHotkey(event.payload);
      });
      const offModels = await listen("models-changed", () => {
        void refreshModels();
      });
      const offProgress = await listen<DownloadProgress>(
        "model-download-progress",
        (event) => {
          setDownloads((current) => ({
            ...current,
            [event.payload.pack_id]: event.payload,
          }));
        },
      );
      const offFinished = await listen<DownloadFinished>(
        "model-download-finished",
        (event) => {
          setDownloads((current) => {
            const next = { ...current };
            delete next[event.payload.pack_id];
            return next;
          });
          if (event.payload.ok) {
            notify("Language pack downloaded.", "success");
          } else {
            notify(event.payload.error ?? "Model download failed.", "error");
          }
          void refreshModels();
        },
      );
      const listeners = [offState, offConfig, offHotkey, offModels, offProgress, offFinished];
      if (disposed) {
        listeners.forEach((unlisten) => unlisten());
      } else {
        unlisteners.push(...listeners);
      }
    };
    void register();
    return () => {
      disposed = true;
      unlisteners.forEach((unlisten) => unlisten());
    };
  }, [notify, refreshModels]);

  useEffect(() => {
    if (autoChecked.current) return;
    if (!config?.onboarding_complete || !config.general.check_updates) return;
    autoChecked.current = true;
    let cancelled = false;
    void api
      .checkForUpdates()
      .then((info) => {
        if (cancelled) return;
        setUpdateInfo(info);
        if (info.available) {
          notify(`Captionr ${info.latest_version} is available. See Settings or About.`);
        }
      })
      .catch(() => undefined);
    return () => {
      cancelled = true;
    };
  }, [config?.onboarding_complete, config?.general.check_updates, notify]);

  const checkUpdates = useCallback(async () => {
    setCheckingUpdates(true);
    try {
      const info = await api.checkForUpdates();
      setUpdateInfo(info);
      notify(
        info.available
          ? `Captionr ${info.latest_version} is available.`
          : "Captionr is up to date.",
        info.available ? "info" : "success",
      );
    } catch (error) {
      notify(String(error), "error");
    } finally {
      setCheckingUpdates(false);
    }
  }, [notify]);

  const onSaveConfig = useCallback(
    async (next: AppConfig) => {
      const saved = await api.saveConfig(next);
      setConfig(saved);
      void refreshModels();
      return saved;
    },
    [refreshModels],
  );

  const onDownload = useCallback(async (packId: string) => {
    await api.downloadModel(packId);
  }, []);

  const onRemove = useCallback(
    async (packId: string) => {
      await api.removeModel(packId);
      await refreshModels();
    },
    [refreshModels],
  );

  const onUsePack = useCallback(
    async (pack: ModelPackView) => {
      if (!config) throw new Error("Configuration is not ready.");
      const language = pack.languages.includes(config.language)
        ? config.language
        : pack.languages[0];
      await onSaveConfig({ ...config, model_pack: pack.id, language });
    },
    [config, onSaveConfig],
  );

  const onStart = useCallback(async () => {
    await api.startCaptions();
  }, []);

  const onStop = useCallback(async () => {
    await api.stopCaptions();
  }, []);

  const pageTitle = useMemo(() => {
    return NAV.find((item) => item.page === page)?.label ?? "";
  }, [page]);

  if (loading) {
    return (
      <div className="app-loading">
        <span className="brand-icon brand-icon-large">
          <Captions size={26} />
        </span>
        <h1>Captionr</h1>
        <Spinner label="Opening your captions…" />
      </div>
    );
  }

  if (fatal || !config) {
    return (
      <div className="app-loading">
        <span className="brand-icon brand-icon-large">
          <Captions size={26} />
        </span>
        <h1>Captionr</h1>
        <div className="callout callout-error">
          <span>{fatal ?? "The application could not load its configuration."}</span>
        </div>
        <button
          className="button button-primary"
          onClick={() => window.location.reload()}
        >
          Try again
        </button>
      </div>
    );
  }

  if (!config.onboarding_complete) {
    return (
      <>
        <Onboarding
          config={config}
          models={models}
          audio={audio}
          audioError={audioError}
          downloads={downloads}
          onSaveConfig={onSaveConfig}
          onDownload={onDownload}
          refreshAudio={refreshAudio}
          notify={notify}
        />
        <ToastStack
          toasts={toasts}
          dismiss={(id) => setToasts((current) => current.filter((toast) => toast.id !== id))}
        />
      </>
    );
  }

  return (
    <div className="app-layout">
      <aside className="sidebar">
        <div className="brand">
          <span className="brand-icon">
            <Captions size={18} />
          </span>
          <span className="brand-name">Captionr</span>
        </div>

        <nav className="sidebar-nav" aria-label="Main navigation">
          {NAV.map((item) => (
            <button
              key={item.page}
              type="button"
              className={`nav-item ${page === item.page ? "is-active" : ""}`}
              aria-current={page === item.page ? "page" : undefined}
              onClick={() => setPage(item.page)}
            >
              {item.icon}
              <span>{item.label}</span>
              {item.page === "live" &&
              (live.phase === "captioning" || live.phase === "starting") ? (
                <span className="nav-live-dot" aria-label="Captions are recording" />
              ) : null}
            </button>
          ))}
        </nav>

        <div className="sidebar-footer">
          <div className="sidebar-privacy">
            <ShieldCheck size={16} />
            <span>On-device. No accounts.</span>
          </div>
          <button
            type="button"
            className="sidebar-version"
            onClick={() => setPage("about")}
            title="About Captionr"
          >
            v{appInfo?.version ?? "0.1.0"} · GPL-3.0+
          </button>
        </div>
      </aside>

      <main className="main-content" aria-label={pageTitle}>
        {page === "live" ? (
          <LivePage
            config={config}
            live={live}
            hotkey={hotkey}
            models={models}
            audio={audio}
            audioError={audioError}
            onSaveConfig={onSaveConfig}
            onStart={onStart}
            onStop={onStop}
            notify={notify}
            onNavigate={setPage}
          />
        ) : null}
        {page === "sessions" ? <SessionsPage notify={notify} /> : null}
        {page === "models" ? (
          <ModelsPage
            live={live}
            models={models}
            downloads={downloads}
            onDownload={onDownload}
            onRemove={onRemove}
            onUsePack={onUsePack}
            notify={notify}
          />
        ) : null}
        {page === "settings" ? (
          <SettingsPage
            config={config}
            live={live}
            audio={audio}
            audioError={audioError}
            hotkey={hotkey}
            appInfo={appInfo}
            onSaveConfig={onSaveConfig}
            refreshAudio={refreshAudio}
            notify={notify}
            updateInfo={updateInfo}
            checkingUpdates={checkingUpdates}
            onCheckUpdates={checkUpdates}
          />
        ) : null}
        {page === "about" ? (
          <AboutPage
            appInfo={appInfo}
            notify={notify}
            updateInfo={updateInfo}
            checkingUpdates={checkingUpdates}
            onCheckUpdates={checkUpdates}
          />
        ) : null}
        {!NAV.some((item) => item.page === page) ? (
          <EmptyState icon={<Captions size={22} />} title="Page not found" />
        ) : null}
      </main>

      <ToastStack
        toasts={toasts}
        dismiss={(id) => setToasts((current) => current.filter((toast) => toast.id !== id))}
      />
    </div>
  );
}

export default App;
