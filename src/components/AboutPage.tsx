import {
  CheckCircle2,
  ExternalLink,
  FileText,
  FolderOpen,
  LockKeyhole,
  RotateCw,
  ShieldCheck,
  Sparkles,
} from "lucide-react";
import { useState } from "react";
import { api } from "../api";
import type { AppInfo, Notify, UpdateInfo } from "../types";
import { Button, Spinner } from "./ui";

export function AboutPage({
  appInfo,
  notify,
  updateInfo,
  checkingUpdates,
  onCheckUpdates,
}: {
  appInfo: AppInfo | null;
  notify: Notify;
  updateInfo: UpdateInfo | null;
  checkingUpdates: boolean;
  onCheckUpdates: () => Promise<void>;
}) {
  const [opening, setOpening] = useState(false);

  async function open(url: string) {
    try {
      setOpening(true);
      await api.openUrl(url);
    } catch (error) {
      notify(String(error), "error");
    } finally {
      setOpening(false);
    }
  }

  function folderOf(path: string): string {
    const index = path.lastIndexOf("/");
    return index > 0 ? path.slice(0, index) : path;
  }

  return (
    <div className="page">
      <header className="page-header">
        <div>
          <p className="eyebrow">About</p>
          <h1>Captionr</h1>
          <p className="page-subtitle">
            Real-time, on-device captions for the Linux desktop. Built around TinyASR.
          </p>
        </div>
        {appInfo ? <span className="version-chip">v{appInfo.version}</span> : null}
      </header>

      <div className="about-grid">
        <section className="about-card about-card-primary">
          <div className="about-mark" aria-hidden="true">
            <span />
            <span />
            <span />
          </div>
          <div>
            <h2>Captions that stay on your computer.</h2>
            <p>
              Captionr runs speech recognition locally on your CPU. Microphone and system audio are processed in memory, caption timings and text are saved locally when you allow history, and no telemetry is collected.
            </p>
            <div className="about-pills">
              <span>
                <LockKeyhole size={14} /> On-device
              </span>
              <span>
                <ShieldCheck size={14} /> No account
              </span>
              <span>
                <CheckCircle2 size={14} /> No audio storage
              </span>
            </div>
          </div>
        </section>

        <section className="about-card">
          <h3>Privacy</h3>
          <p>
            Audio is captured only while captions are active. The app has no analytics, accounts, or remote logging. Network access is limited to explicit language-model downloads and update checks.
          </p>
          <p className="about-small">
            Caption text is stored in a local SQLite database if “Save caption sessions” is enabled. Clear it any time in Settings.
          </p>
        </section>

        <section className="about-card">
          <h3>License &amp; attribution</h3>
          <p>
            Captionr is free software under GPL-3.0-or-later. The speech runtime and language packs are TinyASR, also GPL-3.0-or-later with an app-store exception. Models were trained primarily on YODAS v3 (CC BY 3.0). Silero VAD is MIT.
          </p>
          <div className="about-links">
            <Button
              variant="ghost"
              icon={<ExternalLink size={15} />}
              disabled={opening}
              onClick={() => void open("https://github.com/shersdk/captionr")}
            >
              Captionr source
            </Button>
            <Button
              variant="ghost"
              icon={<FileText size={15} />}
              disabled={opening}
              onClick={() => void open("https://github.com/dkaraush/tinyasr")}
            >
              TinyASR
            </Button>
            <Button
              variant="ghost"
              icon={<FileText size={15} />}
              disabled={opening}
              onClick={() => void open("https://github.com/shersdk/captionr/blob/main/LICENSE")}
            >
              License
            </Button>
            <Button
              variant="ghost"
              icon={<FileText size={15} />}
              disabled={opening}
              onClick={() => void open("https://github.com/shersdk/captionr/blob/main/THIRD_PARTY_NOTICES.md")}
            >
              Third-party notices
            </Button>
          </div>
        </section>

        <section className="about-card">
          <h3>Software updates</h3>
          <p>
            Captionr checks GitHub Releases for a newer version and links to the release notes. It never downloads or runs an update without your action.
          </p>
          <p className={updateInfo?.available ? "update-available" : "about-small"}>
            {updateInfo
              ? updateInfo.available
                ? `Version ${updateInfo.latest_version} is available. You have ${updateInfo.current_version}.`
                : `You’re running the latest version (${updateInfo.current_version}).`
              : "Automatic checks run at launch when enabled in Settings."}
          </p>
          <div className="about-links">
            <Button
              variant="ghost"
              icon={<RotateCw size={15} className={checkingUpdates ? "spin" : ""} />}
              onClick={() => void onCheckUpdates()}
              disabled={checkingUpdates}
            >
              {checkingUpdates ? "Checking…" : "Check for updates"}
            </Button>
            {updateInfo?.available && updateInfo.url ? (
              <Button
                variant="ghost"
                icon={<ExternalLink size={15} />}
                disabled={opening}
                onClick={() => void open(updateInfo.url)}
              >
                Release notes
              </Button>
            ) : null}
          </div>
        </section>

        <section className="about-card">
          <h3>Diagnostics</h3>
          {appInfo ? (
            <>
              <dl className="diagnostics-list">
                <div>
                  <dt>App identifier</dt>
                  <dd><code>{appInfo.identifier}</code></dd>
                </div>
                <div>
                  <dt>Model revision</dt>
                  <dd><code>{appInfo.model_revision.slice(0, 16)}</code></dd>
                </div>
                <div>
                  <dt>Config</dt>
                  <dd><code>{appInfo.config_file}</code></dd>
                </div>
                <div>
                  <dt>History</dt>
                  <dd><code>{appInfo.database_file}</code></dd>
                </div>
                <div>
                  <dt>Models</dt>
                  <dd><code>{appInfo.models_dir}</code></dd>
                </div>
              </dl>
              <div className="about-links">
                <Button
                  variant="ghost"
                  icon={<FolderOpen size={15} />}
                  onClick={() =>
                    void api
                      .openPath(folderOf(appInfo.config_file))
                      .catch((error) => notify(String(error), "error"))
                  }
                >
                  Open config folder
                </Button>
                <Button
                  variant="ghost"
                  icon={<FolderOpen size={15} />}
                  onClick={() =>
                    void api
                      .openPath(folderOf(appInfo.database_file))
                      .catch((error) => notify(String(error), "error"))
                  }
                >
                  Open data folder
                </Button>
              </div>
            </>
          ) : (
            <Spinner label="Reading build information…" />
          )}
        </section>

        <section className="about-card about-card-credits">
          <div className="about-credit-row">
            <Sparkles size={16} />
            <p>
              TinyASR brings an INT4 multilingual speech model to about 34 MiB. Captionr adds a native Linux overlay, session history, and caption export.
            </p>
          </div>
          <div className="about-credit-row">
            <RotateCw size={16} />
            <p>
              This app is a local tool, not a cloud service. If a model gives you trouble, check the Models page or the logs in your system’s application log directory.
            </p>
          </div>
        </section>
      </div>
    </div>
  );
}
