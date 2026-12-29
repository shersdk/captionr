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
  overlay_text: "",
  error: null,
  model_ready: false,
  model_languages: [],
  model_pack_loaded: null,
};

const MIN_OVERLAY_WIDTH = 360;
const MAX_OVERLAY_WIDTH = 2400;
const MAX_MARGIN = 2400;
const MAX_OFFSET_X = 4000;

interface EditorRect {
  x: number;
  y: number;
  width: number;
}

interface DragState {
  mode: "move" | "resize";
  pointerId: number;
  startX: number;
  startY: number;
  rect: EditorRect;
}

function clamp(value: number, min: number, max: number) {
  return Math.min(max, Math.max(min, value));
}

function CaptionOverlay() {
  const [config, setConfig] = useState<AppConfig | null>(null);
  const [live, setLive] = useState<LiveSnapshot>(EMPTY_LIVE);
  const [collapsed, setCollapsed] = useState(false);
  const [now, setNow] = useState(Date.now());
  const [editing, setEditing] = useState(false);
  const [editorRect, setEditorRect] = useState<EditorRect | null>(null);
  const [editBusy, setEditBusy] = useState(false);
  const [editError, setEditError] = useState<string | null>(null);
  const scrollRef = useRef<HTMLDivElement | null>(null);
  const panelRef = useRef<HTMLDivElement | null>(null);
  const dragRef = useRef<DragState | null>(null);

  useEffect(() => {
    let disposed = false;
    void Promise.all([api.getConfig(), api.getLiveState(), api.overlayEditState()]).then(
      ([loadedConfig, loadedLive, loadedEditing]) => {
        if (disposed) return;
        setConfig(loadedConfig);
        setLive(loadedLive);
        setEditing(loadedEditing);
      },
    );
    return () => {
      disposed = true;
    };
  }, []);

  useEffect(() => {
    let disposeState: (() => void) | undefined;
    let disposeConfig: (() => void) | undefined;
    let disposeEdit: (() => void) | undefined;
    listen<LiveSnapshot>("caption-state", (event) => setLive(event.payload)).then((unlisten) => {
      disposeState = unlisten;
    });
    listen<AppConfig>("config-changed", (event) => setConfig(event.payload)).then((unlisten) => {
      disposeConfig = unlisten;
    });
    listen<boolean>("overlay-edit-mode", (event) => {
      setEditing(event.payload);
      setEditorRect(null);
      setEditError(null);
      dragRef.current = null;
    }).then((unlisten) => {
      disposeEdit = unlisten;
    });
    return () => {
      disposeState?.();
      disposeConfig?.();
      disposeEdit?.();
    };
  }, []);

  useEffect(() => {
    if (!live.started_at_ms || !["starting", "captioning", "stopping"].includes(live.phase)) return;
    const timer = window.setInterval(() => setNow(Date.now()), 1000);
    return () => window.clearInterval(timer);
  }, [live.started_at_ms, live.phase]);

  useEffect(() => {
    if (config?.overlay.caption_mode === "sentence_blocks") return;
    const element = scrollRef.current;
    if (element) element.scrollTop = element.scrollHeight;
  }, [live.display_text, config?.overlay.caption_mode]);

  const collapseAfter = config?.overlay.collapse_after_secs ?? 20;
  useEffect(() => {
    setCollapsed(false);
    if (live.phase !== "captioning" || collapseAfter <= 0) return;
    const timer = window.setTimeout(() => setCollapsed(true), collapseAfter * 1000);
    return () => window.clearTimeout(timer);
  }, [live.display_text, live.phase, collapseAfter]);

  useEffect(() => {
    if (editing) return;
    if (live.phase !== "idle" && live.phase !== "error") return;
    const delay = live.phase === "idle" ? 1800 : 7000;
    const timer = window.setTimeout(() => {
      void api.overlayHide().catch(() => undefined);
    }, delay);
    return () => window.clearTimeout(timer);
  }, [live.phase, editing]);

  const overlay = config?.overlay;
  const rootStyle = useMemo(() => {
    if (!overlay) return undefined;
    return {
      "--caption-font-size": `${overlay.font_size}px`,
      "--caption-lines": overlay.lines,
      "--caption-width": `${overlay.max_width}px`,
      "--caption-opacity": overlay.opacity,
      "--caption-margin": `${overlay.margin}px`,
      "--caption-offset-x": `${overlay.offset_x}px`,
    } as React.CSSProperties;
  }, [overlay]);

  const initialWidth = overlay
    ? clamp(
        Math.min(overlay.max_width, window.innerWidth - 32),
        MIN_OVERLAY_WIDTH,
        MAX_OVERLAY_WIDTH,
      )
    : MIN_OVERLAY_WIDTH;

  // Render the panel off-screen for one frame so we can measure its height
  // before choosing the initial Y position for a bottom-anchored layout.
  useEffect(() => {
    if (!editing || editorRect || !overlay) return;
    const panel = panelRef.current;
    if (!panel) return;
    const measured = panel.getBoundingClientRect();
    const width = initialWidth;
    const height = measured.height;
    const viewportWidth = window.innerWidth;
    const viewportHeight = window.innerHeight;
    const x = clamp(
      (viewportWidth - width) / 2 + overlay.offset_x,
      0,
      Math.max(0, viewportWidth - width),
    );
    const y =
      overlay.anchor === "top"
        ? clamp(overlay.margin, 0, Math.max(0, viewportHeight - height))
        : clamp(
            viewportHeight - overlay.margin - height,
            0,
            Math.max(0, viewportHeight - height),
          );
    setEditorRect({ x, y, width });
  }, [editing, editorRect, overlay, initialWidth]);

  async function finishEdit() {
    if (!overlay || !editorRect || editBusy) return;
    const panel = panelRef.current;
    if (!panel) return;
    const rect = panel.getBoundingClientRect();
    const viewportWidth = window.innerWidth;
    const viewportHeight = window.innerHeight;
    const width = Math.round(clamp(rect.width, MIN_OVERLAY_WIDTH, MAX_OVERLAY_WIDTH));
    const anchor = rect.top + rect.height / 2 <= viewportHeight / 2 ? "top" : "bottom";
    const margin =
      anchor === "top" ? rect.top : viewportHeight - (rect.top + rect.height);
    const offsetX = rect.left - (viewportWidth - rect.width) / 2;
    setEditBusy(true);
    setEditError(null);
    try {
      await api.finishOverlayEdit({
        ...overlay,
        anchor,
        margin: Math.round(clamp(margin, 0, MAX_MARGIN)),
        offset_x: Math.round(clamp(offsetX, -MAX_OFFSET_X, MAX_OFFSET_X)),
        max_width: width,
      });
      setEditing(false);
      setEditorRect(null);
    } catch (error) {
      setEditError(String(error));
    } finally {
      setEditBusy(false);
    }
  }

  async function cancelEdit() {
    if (editBusy) return;
    setEditBusy(true);
    setEditError(null);
    try {
      await api.cancelOverlayEdit();
      setEditing(false);
      setEditorRect(null);
    } catch (error) {
      setEditError(String(error));
    } finally {
      setEditBusy(false);
    }
  }

  useEffect(() => {
    if (!editing) return;
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        event.preventDefault();
        void cancelEdit();
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  });

  function startMove(event: React.PointerEvent<HTMLDivElement>) {
    if (event.button !== 0 || !editorRect) return;
    if ((event.target as HTMLElement).closest(".overlay-edit-resize")) return;
    event.preventDefault();
    panelRef.current?.setPointerCapture(event.pointerId);
    dragRef.current = {
      mode: "move",
      pointerId: event.pointerId,
      startX: event.clientX,
      startY: event.clientY,
      rect: editorRect,
    };
  }

  function startResize(event: React.PointerEvent<HTMLDivElement>) {
    if (event.button !== 0 || !editorRect) return;
    event.preventDefault();
    event.stopPropagation();
    panelRef.current?.setPointerCapture(event.pointerId);
    dragRef.current = {
      mode: "resize",
      pointerId: event.pointerId,
      startX: event.clientX,
      startY: event.clientY,
      rect: editorRect,
    };
  }

  function movePointer(event: React.PointerEvent<HTMLDivElement>) {
    const drag = dragRef.current;
    if (!drag || drag.pointerId !== event.pointerId) return;
    const viewportWidth = window.innerWidth;
    const viewportHeight = window.innerHeight;
    if (drag.mode === "move") {
      const height = panelRef.current?.getBoundingClientRect().height ?? 0;
      const x = clamp(
        drag.rect.x + (event.clientX - drag.startX),
        0,
        Math.max(0, viewportWidth - drag.rect.width),
      );
      const y = clamp(
        drag.rect.y + (event.clientY - drag.startY),
        0,
        Math.max(0, viewportHeight - height),
      );
      setEditorRect({ ...drag.rect, x, y });
    } else {
      const width = clamp(
        drag.rect.width + (event.clientX - drag.startX),
        MIN_OVERLAY_WIDTH,
        Math.min(MAX_OVERLAY_WIDTH, viewportWidth - 32),
      );
      setEditorRect({ ...drag.rect, width });
    }
  }

  function endPointer(event: React.PointerEvent<HTMLDivElement>) {
    if (dragRef.current?.pointerId !== event.pointerId) return;
    if (panelRef.current?.hasPointerCapture(event.pointerId)) {
      panelRef.current.releasePointerCapture(event.pointerId);
    }
    dragRef.current = null;
  }

  if (!config || !overlay) return null;

  const sentenceBlocks = overlay.caption_mode === "sentence_blocks";
  const liveText = sentenceBlocks ? live.overlay_text : live.display_text;
  const showMeta = overlay.show_metadata && !sentenceBlocks;

  if (editing) {
    const previewText =
      liveText.trim() ||
      "Captions stay readable over anything you are watching.";
    const panelStyle: React.CSSProperties = editorRect
      ? { left: editorRect.x, top: editorRect.y, width: editorRect.width }
      : { left: -10000, top: 0, width: initialWidth, visibility: "hidden" };

    return (
      <div
        className={`overlay-root is-editing ${overlay.high_contrast ? "is-contrast" : ""}`}
        style={rootStyle}
      >
        <div className="overlay-edit-bar">
          <div className="overlay-edit-copy">
            <strong>Move caption overlay</strong>
            <span>Drag the panel to move it. Drag the right edge to resize. Esc cancels.</span>
          </div>
          {editError ? <span className="overlay-edit-error">{editError}</span> : null}
          <div className="overlay-edit-actions">
            <button
              type="button"
              className="overlay-edit-button"
              disabled={editBusy}
              onClick={() => void cancelEdit()}
            >
              Cancel
            </button>
            <button
              type="button"
              className="overlay-edit-button is-primary"
              disabled={editBusy || !editorRect}
              onClick={() => void finishEdit()}
            >
              {editBusy ? "Saving…" : "Done"}
            </button>
          </div>
        </div>
        <div
          ref={panelRef}
          className="caption-pill overlay-edit-pill"
          style={panelStyle}
          onPointerDown={startMove}
          onPointerMove={movePointer}
          onPointerUp={endPointer}
          onPointerCancel={endPointer}
        >
          {showMeta ? (
            <div className="caption-meta">
              <span className="live-dot is-live" />
              <span>Captions on</span>
              <span className="caption-dot">·</span>
              <span>Preview</span>
            </div>
          ) : null}
          <div className="caption-text-scroll">
            <div
              className={`caption-text ${sentenceBlocks ? "is-blocks" : ""}`}
              dir="auto"
            >
              {previewText}
            </div>
          </div>
          <div
            className="overlay-edit-resize"
            role="separator"
            aria-label="Resize overlay"
            title="Drag to resize"
            onPointerDown={startResize}
          />
        </div>
      </div>
    );
  }

  const elapsed = live.started_at_ms
    ? formatDuration(now - live.started_at_ms)
    : "0:00";
  const source = live.source;
  const language = live.language;
  const hasText = liveText.trim().length > 0;
  const isActive = live.phase === "starting" || live.phase === "captioning" || live.phase === "stopping";
  const metaText =
    live.phase === "idle"
      ? "Captions saved"
      : live.phase === "stopping"
        ? "Finishing captions"
        : live.phase === "error"
          ? "Captions stopped"
          : "Captions on";

  const showCompact = !isActive || collapsed || !hasText;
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
            {showMeta ? (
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
            <div
              className={`caption-text-scroll ${sentenceBlocks ? "is-blocks" : ""}`}
              ref={scrollRef}
            >
              <div
                key={sentenceBlocks ? live.overlay_text : "streaming"}
                className={`caption-text ${sentenceBlocks ? "is-blocks" : ""}`}
                dir="auto"
              >
                {liveText}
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
