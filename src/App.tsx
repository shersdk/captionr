import { invoke } from "@tauri-apps/api/core";
import "./styles.css";

function App() {
  return (
    <main className="app-shell">
      <header className="app-header">
        <div>
          <p className="eyebrow">On-device captions</p>
          <h1>Captionr</h1>
        </div>
        <span className="status-badge">Setting up</span>
      </header>
      <section className="hero-card">
        <h2>Captions that stay on your computer.</h2>
        <p>
          Real-time captions for your microphone and system audio, with local
          history and SRT/VTT export.
        </p>
        <div className="button-row">
          <button className="button primary" onClick={() => invoke("overlay_show")}>
            Preview overlay
          </button>
          <button className="button secondary" onClick={() => invoke("overlay_hide")}>
            Hide overlay
          </button>
        </div>
      </section>
      <section className="info-grid">
        <article className="info-card">
          <h3>Private by design</h3>
          <p>Audio and captions are processed and stored on this device.</p>
        </article>
        <article className="info-card">
          <h3>Make it yours</h3>
          <p>Choose your source, language, text size, position and opacity.</p>
        </article>
      </section>
      <p className="build-note">First-run setup is coming in the next build.</p>
    </main>
  );
}

export default App;
