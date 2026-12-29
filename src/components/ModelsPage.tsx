import {
  Check,
  Download,
  HardDriveDownload,
  Layers,
  Search,
  Trash2,
} from "lucide-react";
import { useMemo, useState } from "react";
import { formatBytes, languageName } from "../languages";
import type {
  DownloadProgress,
  LiveSnapshot,
  ModelPackView,
  ModelsView,
  Notify,
} from "../types";
import { Button, ConfirmDialog, EmptyState, ProgressBar, Spinner } from "./ui";

export function ModelsPage({
  live,
  models,
  downloads,
  onDownload,
  onRemove,
  onUsePack,
  notify,
}: {
  live: LiveSnapshot;
  models: ModelsView | null;
  downloads: Record<string, DownloadProgress>;
  onDownload: (packId: string) => Promise<void>;
  onRemove: (packId: string) => Promise<void>;
  onUsePack: (pack: ModelPackView) => Promise<void>;
  notify: Notify;
}) {
  const [search, setSearch] = useState("");
  const [removeTarget, setRemoveTarget] = useState<ModelPackView | null>(null);
  const [removing, setRemoving] = useState(false);
  const [downloadingStart, setDownloadingStart] = useState<Record<string, boolean>>({});

  const active = live.phase === "starting" || live.phase === "captioning" || live.phase === "stopping";
  const query = search.trim().toLowerCase();

  const packs = useMemo(() => {
    if (!models) return [];
    return models.packs.filter((pack) => {
      if (!query) return true;
      return (
        pack.id.toLowerCase().includes(query) ||
        pack.languages.some(
          (code) =>
            code.toLowerCase().includes(query) ||
            languageName(code).toLowerCase().includes(query),
        )
      );
    });
  }, [models, query]);

  const installed = packs.filter((pack) => pack.installed);
  const available = packs.filter((pack) => !pack.installed);

  async function startDownload(pack: ModelPackView) {
    setDownloadingStart((current) => ({ ...current, [pack.id]: true }));
    try {
      await onDownload(pack.id);
    } catch (error) {
      notify(String(error), "error");
    } finally {
      setDownloadingStart((current) => ({ ...current, [pack.id]: false }));
    }
  }

  async function confirmRemove() {
    if (!removeTarget) return;
    setRemoving(true);
    try {
      await onRemove(removeTarget.id);
      notify("Model removed.", "success");
      setRemoveTarget(null);
    } catch (error) {
      notify(String(error), "error");
    } finally {
      setRemoving(false);
    }
  }

  async function usePack(pack: ModelPackView) {
    try {
      await onUsePack(pack);
      notify(
        `Using ${pack.languages.map(languageName).join(" · ")}.`,
        "success",
      );
    } catch (error) {
      notify(String(error), "error");
    }
  }

  function renderPack(pack: ModelPackView) {
    const progress = downloads[pack.id];
    const isDownloading =
      Boolean(progress) || Boolean(models?.downloading.includes(pack.id));
    const starting = downloadingStart[pack.id];

    return (
      <article key={pack.id} className={`model-card ${pack.active ? "is-active" : ""}`}>
        <div className="model-card-main">
          <div className="model-card-title">
            <div className="model-icon">
              <Layers size={18} />
            </div>
            <div>
              <h3>{pack.languages.map(languageName).join(" · ")}</h3>
              <p className="model-meta">
                {pack.languages.length} {pack.languages.length === 1 ? "language" : "languages"} ·{" "}
                {formatBytes(pack.compressed_size)}
                {pack.installed ? " installed" : ""}
              </p>
            </div>
          </div>
          <div className="model-chips">
            {pack.languages.map((code) => (
              <span className="chip" key={code}>
                {languageName(code)}
              </span>
            ))}
          </div>
          {isDownloading ? (
            <div className="model-download">
              {progress ? (
                <>
                  <ProgressBar
                    value={progress.downloaded}
                    max={progress.total}
                    label={`Downloading ${pack.file_name}`}
                  />
                  <span className="model-download-note">{progress.file_name}</span>
                </>
              ) : (
                <Spinner label="Starting download…" />
              )}
            </div>
          ) : null}
        </div>
        <div className="model-card-actions">
          {pack.active ? (
            <span className="active-badge">
              <Check size={14} /> Active
            </span>
          ) : pack.installed ? (
            <Button
              variant="primary"
              disabled={active}
              title={
                active
                  ? "Stop captions before changing the active model."
                  : `Use ${pack.languages.map(languageName).join(", ")}`
              }
              onClick={() => void usePack(pack)}
            >
              Use
            </Button>
          ) : (
            <Button
              variant="primary"
              icon={<Download size={15} />}
              disabled={isDownloading || Boolean(starting)}
              onClick={() => void startDownload(pack)}
            >
              {isDownloading ? "Downloading" : "Download"}
            </Button>
          )}
          {pack.installed && !pack.active ? (
            <button
              type="button"
              className="danger-link"
              title="Remove this model"
              onClick={() => setRemoveTarget(pack)}
            >
              <Trash2 size={15} /> Remove
            </button>
          ) : null}
        </div>
      </article>
    );
  }

  return (
    <div className="page">
      <header className="page-header">
        <div>
          <p className="eyebrow">Language models</p>
          <h1>Small models. Wide coverage.</h1>
          <p className="page-subtitle">
            Each pack is about 30–38 MB and works completely offline. The active pack determines the languages available on Live.
          </p>
        </div>
        {models ? (
          <div className="metric-card">
            <HardDriveDownload size={18} />
            <div>
              <span className="metric-label">On disk</span>
              <strong>{formatBytes(models.installed_bytes)}</strong>
            </div>
          </div>
        ) : null}
      </header>

      {!models ? (
        <div className="card loading-card">
          <Spinner label="Reading installed models…" />
        </div>
      ) : (
        <>
          {!models.vad_installed ? (
            <div className="callout callout-info">
              <Layers size={18} />
              <p>
                The shared speech detector is not installed yet. It is downloaded automatically with your first model.
              </p>
            </div>
          ) : null}

          <div className="toolbar">
            <div className="search-box">
              <Search size={16} />
              <input
                type="search"
                placeholder="Search languages or packs…"
                value={search}
                onChange={(event) => setSearch(event.target.value)}
                aria-label="Search models"
              />
            </div>
            <span className="toolbar-note">Revision {models.revision.slice(0, 8)}</span>
          </div>

          <section className="section-block">
            <header className="section-header">
              <h2>Installed</h2>
              <span>{installed.length}</span>
            </header>
            {installed.length > 0 ? (
              <div className="model-grid">{installed.map(renderPack)}</div>
            ) : (
              <EmptyState icon={<Search size={22} />} title="No models installed">
                <p>Download a language pack below to get started.</p>
              </EmptyState>
            )}
          </section>

          <section className="section-block">
            <header className="section-header">
              <h2>Available</h2>
              <span>{available.length}</span>
            </header>
            {available.length > 0 ? (
              <div className="model-grid">{available.map(renderPack)}</div>
            ) : (
              <EmptyState icon={<Check size={22} />} title="Everything is ready">
                <p>All packs that match your search are installed.</p>
              </EmptyState>
            )}
          </section>
        </>
      )}

      {removeTarget ? (
        <ConfirmDialog
          title="Remove this model?"
          message={`${removeTarget.languages.map(languageName).join(", ")} will be removed from disk. You can download it again later.`}
          confirmLabel={removing ? "Removing…" : "Remove model"}
          danger
          busy={removing}
          onConfirm={() => void confirmRemove()}
          onCancel={() => {
            if (!removing) setRemoveTarget(null);
          }}
        />
      ) : null}
    </div>
  );
}
