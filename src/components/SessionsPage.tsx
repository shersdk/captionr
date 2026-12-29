import {
  AudioLines,
  Clock,
  Copy,
  FileText,
  Pencil,
  Search,
  Trash2,
} from "lucide-react";
import { listen } from "@tauri-apps/api/event";
import { useCallback, useEffect, useState } from "react";
import { api } from "../api";
import {
  assembleWords,
  formatDateLong,
  formatDuration,
  formatTimestamp,
  sourceLabel,
  statusLabel,
} from "../format";
import { languageName } from "../languages";
import type {
  CaptionFormat,
  Notify,
  SessionDetail,
  SessionSummary,
} from "../types";
import {
  Button,
  ConfirmDialog,
  EmptyState,
  IconButton,
  Spinner,
} from "./ui";

export function SessionsPage({ notify }: { notify: Notify }) {
  const [sessions, setSessions] = useState<SessionSummary[]>([]);
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [detail, setDetail] = useState<SessionDetail | null>(null);
  const [search, setSearch] = useState("");
  const [loading, setLoading] = useState(true);
  const [detailLoading, setDetailLoading] = useState(false);
  const [refreshToken, setRefreshToken] = useState(0);
  const [renaming, setRenaming] = useState(false);
  const [renameDraft, setRenameDraft] = useState("");
  const [deleteTarget, setDeleteTarget] = useState<SessionSummary | null>(null);
  const [busy, setBusy] = useState(false);
  const [exporting, setExporting] = useState<CaptionFormat | null>(null);

  useEffect(() => {
    let dispose: (() => void) | undefined;
    listen("sessions-changed", () => setRefreshToken((value) => value + 1)).then(
      (unlisten) => {
        dispose = unlisten;
      },
    );
    return () => dispose?.();
  }, []);

  useEffect(() => {
    const timer = window.setTimeout(async () => {
      setLoading(true);
      try {
        const rows = await api.listSessions(search.trim() || null);
        setSessions(rows);
        setSelectedId((current) => {
          if (current && rows.some((session) => session.id === current)) return current;
          return rows[0]?.id ?? null;
        });
      } catch (error) {
        notify(String(error), "error");
      } finally {
        setLoading(false);
      }
    }, 180);
    return () => window.clearTimeout(timer);
  }, [search, refreshToken, notify]);

  const loadDetail = useCallback(async (id: string) => {
    setDetailLoading(true);
    try {
      setDetail(await api.getSession(id));
    } catch (error) {
      notify(String(error), "error");
      setDetail(null);
    } finally {
      setDetailLoading(false);
    }
  }, [notify]);

  useEffect(() => {
    if (!selectedId) {
      setDetail(null);
      return;
    }
    void loadDetail(selectedId);
  }, [selectedId, refreshToken, loadDetail]);

  const transcript = detail ? assembleWords(detail.words) : "";

  async function saveRename() {
    if (!detail) return;
    const title = renameDraft.trim();
    if (!title || title === detail.session.title) {
      setRenaming(false);
      return;
    }
    setBusy(true);
    try {
      await api.renameSession(detail.session.id, title);
      setRenaming(false);
      setRefreshToken((value) => value + 1);
      notify("Session renamed.", "success");
    } catch (error) {
      notify(String(error), "error");
    } finally {
      setBusy(false);
    }
  }

  async function confirmDelete() {
    if (!deleteTarget) return;
    setBusy(true);
    try {
      await api.deleteSession(deleteTarget.id);
      setDeleteTarget(null);
      setSelectedId(null);
      setDetail(null);
      setRefreshToken((value) => value + 1);
      notify("Session deleted.", "success");
    } catch (error) {
      notify(String(error), "error");
    } finally {
      setBusy(false);
    }
  }

  async function handleCopy() {
    if (!transcript) return;
    try {
      await api.copyText(transcript);
      notify("Transcript copied.", "success");
    } catch (error) {
      notify(String(error), "error");
    }
  }

  async function handleExport(format: CaptionFormat) {
    if (!detail) return;
    setExporting(format);
    try {
      const path = await api.exportSession(detail.session.id, format, 0);
      if (path) notify(`Exported to ${path}`, "success");
    } catch (error) {
      notify(String(error), "error");
    } finally {
      setExporting(null);
    }
  }

  return (
    <div className="page">
      <header className="page-header">
        <div>
          <p className="eyebrow">Local history</p>
          <h1>Every session, kept here.</h1>
          <p className="page-subtitle">
            Caption text and timings are saved on this computer. Audio is never stored.
          </p>
        </div>
        <div className="search-box search-box-wide">
          <Search size={16} />
          <input
            type="search"
            value={search}
            onChange={(event) => setSearch(event.target.value)}
            placeholder="Search titles and transcripts…"
            aria-label="Search sessions"
          />
        </div>
      </header>

      <div className="sessions-layout">
        <aside className="session-list" aria-label="Captions sessions">
          {loading && sessions.length === 0 ? (
            <div className="session-list-loading">
              <Spinner label="Loading sessions…" />
            </div>
          ) : sessions.length === 0 ? (
            <EmptyState icon={<FileText size={22} />} title="No sessions yet">
              <p>Start captions and your sessions will appear here.</p>
            </EmptyState>
          ) : (
            sessions.map((session) => (
              <button
                key={session.id}
                type="button"
                className={`session-list-item ${session.id === selectedId ? "is-selected" : ""}`}
                onClick={() => {
                  setSelectedId(session.id);
                  setRenaming(false);
                }}
              >
                <span className="session-list-title">
                  {session.title}
                  {session.status === "active" ? (
                    <span className="session-active-dot" aria-label="Recording" />
                  ) : null}
                </span>
                <span className="session-list-meta">
                  {formatTimestamp(session.started_at)} · {formatDuration(session.duration_ms)}
                </span>
                <span className="session-list-preview">
                  {session.preview || "No speech captured."}
                </span>
              </button>
            ))
          )}
        </aside>

        <section className="session-detail">
          {!selectedId ? (
            <EmptyState icon={<AudioLines size={24} />} title="Pick a session">
              <p>Select a session on the left to read it, copy it, or export captions.</p>
            </EmptyState>
          ) : detailLoading || !detail ? (
            <div className="session-detail-loading">
              <Spinner label="Opening session…" />
            </div>
          ) : (
            <>
              <header className="session-detail-header">
                <div className="session-title-row">
                  {renaming ? (
                    <div className="rename-row">
                      <input
                        type="text"
                        value={renameDraft}
                        onChange={(event) => setRenameDraft(event.target.value)}
                        onKeyDown={(event) => {
                          if (event.key === "Enter") void saveRename();
                          if (event.key === "Escape") setRenaming(false);
                        }}
                        autoFocus
                        aria-label="Session title"
                      />
                      <Button variant="primary" onClick={() => void saveRename()} disabled={busy}>
                        Save
                      </Button>
                      <Button variant="ghost" onClick={() => setRenaming(false)} disabled={busy}>
                        Cancel
                      </Button>
                    </div>
                  ) : (
                    <>
                      <h2>{detail.session.title}</h2>
                      <IconButton
                        label="Rename session"
                        icon={<Pencil size={15} />}
                        onClick={() => {
                          setRenameDraft(detail.session.title);
                          setRenaming(true);
                        }}
                      />
                    </>
                  )}
                </div>
                <div className="session-detail-actions">
                  <Button
                    variant="secondary"
                    icon={<Copy size={15} />}
                    onClick={() => void handleCopy()}
                    disabled={!transcript}
                  >
                    Copy
                  </Button>
                  <Button
                    variant="ghost"
                    icon={<FileText size={15} />}
                    onClick={() => void handleExport("srt")}
                    disabled={!transcript || exporting !== null}
                  >
                    {exporting === "srt" ? "Exporting…" : "SRT"}
                  </Button>
                  <Button
                    variant="ghost"
                    onClick={() => void handleExport("vtt")}
                    disabled={!transcript || exporting !== null}
                  >
                    {exporting === "vtt" ? "Exporting…" : "VTT"}
                  </Button>
                  <Button
                    variant="ghost"
                    onClick={() => void handleExport("txt")}
                    disabled={!transcript || exporting !== null}
                  >
                    {exporting === "txt" ? "Exporting…" : "TXT"}
                  </Button>
                  <IconButton
                    label="Delete session"
                    icon={<Trash2 size={15} />}
                    onClick={() => setDeleteTarget(detail.session)}
                  />
                </div>
              </header>

              <div className="session-facts">
                <span>
                  <Clock size={14} /> {formatDateLong(detail.session.started_at)}
                </span>
                <span>{formatDuration(detail.session.duration_ms)}</span>
                <span>{sourceLabel(detail.session.source)}</span>
                <span>{languageName(detail.session.language)}</span>
                <span className={`status-chip status-${detail.session.status}`}>
                  {statusLabel(detail.session.status)}
                </span>
              </div>

              <div className="session-transcript" dir="auto">
                {transcript ? (
                  <p>{transcript}</p>
                ) : (
                  <EmptyState icon={<AudioLines size={22} />} title="No caption text">
                    <p>This session ended before any speech was recognized.</p>
                  </EmptyState>
                )}
              </div>
            </>
          )}
        </section>
      </div>

      {deleteTarget ? (
        <ConfirmDialog
          title="Delete this session?"
          message={`“${deleteTarget.title}” will be removed from this device. This cannot be undone.`}
          confirmLabel={busy ? "Deleting…" : "Delete session"}
          danger
          busy={busy}
          onConfirm={() => void confirmDelete()}
          onCancel={() => {
            if (!busy) setDeleteTarget(null);
          }}
        />
      ) : null}
    </div>
  );
}
