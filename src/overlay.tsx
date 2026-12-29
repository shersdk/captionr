import React from "react";
import ReactDOM from "react-dom/client";
import "./styles.css";

function Overlay() {
  return (
    <div className="overlay-stage">
      <div className="caption-pill">
        <div className="caption-meta">
          <span className="recording-dot" aria-hidden="true" />
          <span>Captions on</span>
          <span className="caption-dot">·</span>
          <span>System audio</span>
          <span className="caption-dot">·</span>
          <span>English</span>
          <span className="caption-timer">0:00</span>
        </div>
        <div className="caption-text" dir="auto">
          Captions will appear here in real time.
        </div>
      </div>
    </div>
  );
}

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <Overlay />
  </React.StrictMode>,
);
