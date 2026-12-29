import { listen } from "@tauri-apps/api/event";
import React, { useEffect, useMemo, useRef, useState } from "react";
import ReactDOM from "react-dom/client";
import { api } from "./api";
import { formatDuration, languageDisplay, sourceLabel } from "./format";
import type { AppConfig, LiveSnapshot } from "./types";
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

function CaptionOverlay() {
  const [config, setConfig] = useState<AppConfig | null>(null);
  const [live, setLive] = useState<LiveSnapshot>(EMPTY_LIVE);
  const [collapsed, setCollapsed] = useState(false);
  const [now, setNow] = useState(Date.now());
  const scrollRef = useRef<HTMLDivElement | null>(null);

  useEffect(() => {
    let disposed = false;
    void Promise.all([api.getConfig(), api.getLiveState()]).then(([loadedConfig, loadedLive]) => {
      if (disposed) return;
      setConfig(loadedConfig);
      setLive(loadedLive);
    });
    return () => {
      disposed = true;
    };
  }, []);

  useEffect(() => {
    let disposeState: (() => void) | undefined;
    let disposeConfig: (() => void) | undefined;
    listen<LiveSnapshot>("caption-state", (event) => setLive(event.payload)).then((unlisten) => {
      disposeState = unlisten;
    });
    listen<AppConfig>("config-changed", (event) => setConfig(event.payload)).then((unlisten) => {
      disposeConfig = unlisten;
    });
    return () => {
      disposeState?.();
      disposeConfig?.();
    };
  }, []);

  useEffect(() => {
    if (!live.started_at_ms || !["starting", "captioning", "stopping"].includes(live.phase)) return;
    const timer = window.setInterval(() => setNow(Date.now()), 1000);
    return () => window.clearInterval(timer);
  }, [live.started_at_ms, live.phase]);

  useEffect(() => {
    const element = scrollRef.current;
    if (element) element.scrollTop = element.scrollHeight;
  }, [live.display_text]);

  const collapseAfter = config?.overlay.collapse_after_secs ?? 20;
  useEffect(() => {
    setCollapsed(false);
    if (live.phase !== "captioning" || collapseAfter <= 0) return;
    const timer = window.setTimeout(() => setCollapsed(true), collapseAfter * 1000);
    return () => window.clearTimeout(timer);
  }, [live.display_text, live.phase, collapseAfter]);

  useEffect(() => {
    if (live.phase !== "idle" && live.phase !== "error") return;
    const delay = live.phase === "idle" ? 1800 : 7000;
    const timer = window.setTimeout(() => {
      void api.overlayHide().catch(() => undefined);
    }, delay);
    return () => window.clearTimeout(timer);
  }, [live.phase]);

  const overlay = config?.overlay;
  const rootStyle = useMemo(() => {
    if (!overlay) return undefined;
    return {
      "--caption-font-size": `${overlay.font_size}px`,
      "--caption-lines": overlay.lines,
      "--caption-width": `${overlay.max_width}px`,
      "--caption-opacity": overlay.opacity,
      "--caption-margin": `${overlay.margin}px`,
    } as React.CSSProperties;
  }, [overlay]);

  if (!config || !overlay) return null;

  const elapsed = live.started_at_ms
    ? formatDuration(now - live.started_at_ms)
    : "0:00";
  const source = live.source;
  const language = live.language;
  const hasText = live.display_text.trim().length > 0;
  const isActive = live.phase === "starting" || live.phase === "captioning" || live.phase === "stopping";
  const metaText =
    live.phase === "idle"
      ? "Captions saved"
      : live.phase === "stopping"
        ? "Finishing captions"
        : live.phase === "error"
          ? "Captions stopped"
          : "Captions on";

  const showCompact =
    !isActive ||
    collapsed ||
    (!hasText && live.phase === "captioning");
  const compactText = (() => {
    if (live.phase === "starting") return "Starting captions…";
    if (live.phase === "stopping") return "Finishing captions…";
    if (live.phase === "captioning" && !hasText) return "Listening…";
    if (live.phase === "error") return live.error ?? "Captions stopped";
    return "Captions on";
  })();

  return (
    <div
      className={`overlay-root phase-${live.phase} ${overlay.anchor === "top" ? "anchor-top" : "anchor-bottom"} ${
        overlay.high_contrast ? "is-contrast" : ""
      } ${overlay.reduced_motion ? "reduce-motion" : ""}`}
      style={rootStyle}
      data-phase={live.phase}
    >
      <div className="overlay-stage">
        {showCompact ? (
          <div className={`caption-pill compact-pill ${live.phase === "error" ? "is-error" : ""}`}>
            <span className={`live-dot ${live.phase === "captioning" || live.phase === "starting" ? "is-live" : ""}`} />
            <span className="compact-label">{compactText}</span>
            {live.phase === "captioning" ? (
              <>
                {source ? <span className="compact-sep">·</span> : null}
                {source ? <span>{sourceLabel(source)}</span> : null}
                {language ? <span className="compact-sep">·</span> : null}
                {language ? <span>{languageDisplay(language)}</span> : null}
              </>
            ) : null}
          </div>
        ) : (
          <div className="caption-pill">
            {overlay.show_metadata ? (
              <div className="caption-meta">
                <span className={`live-dot ${live.phase === "captioning" || live.phase === "starting" ? "is-live" : ""}`} />
                <span>{metaText}</span>
                {source ? <span className="caption-dot">·</span> : null}
                {source ? <span>{sourceLabel(source)}</span> : null}
                {language ? <span className="caption-dot">·</span> : null}
                {language ? <span>{languageDisplay(language)}</span> : null}
                {isActive ? <span className="caption-timer">{elapsed}</span> : null}
              </div>
            ) : null}
            <div className="caption-text-scroll" ref={scrollRef}>
              <div className="caption-text" dir="auto">
                {live.display_text}
              </div>
            </div>
          </div>
        )}
      </div>
    </div>
  );
}

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <CaptionOverlay />
  </React.StrictMode>,
);
