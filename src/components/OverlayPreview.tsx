import type { CSSProperties } from "react";
import type { OverlaySettings } from "../types";

const SAMPLE_TEXT = "Captions stay readable over anything you are watching.";

export function OverlayPreview({
  settings,
  compact = false,
}: {
  settings: OverlaySettings;
  compact?: boolean;
}) {
  const sentenceBlocks = settings.caption_mode === "sentence_blocks";
  const previewStyle = {
    "--preview-font-size": `${compact ? Math.max(14, Math.min(22, settings.font_size * 0.4)) : Math.max(18, Math.min(30, settings.font_size * 0.55))}px`,
    "--preview-width": compact
      ? "100%"
      : `${Math.min(560, Math.max(340, settings.max_width * 0.56))}px`,
    "--preview-opacity": settings.opacity,
  } as CSSProperties;
  return (
    <div
      className={`overlay-preview ${settings.high_contrast ? "is-contrast" : ""} ${
        settings.anchor === "top" ? "anchor-top" : ""
      } ${compact ? "is-compact" : ""}`}
    >
      <div className="overlay-preview-pill" style={previewStyle}>
        {settings.show_metadata && !sentenceBlocks ? (
          <div className="preview-meta">
            <span className="preview-dot" /> Captions on · System audio · English
          </div>
        ) : null}
        <div className="preview-text" dir="auto">
          {SAMPLE_TEXT}
        </div>
      </div>
    </div>
  );
}
