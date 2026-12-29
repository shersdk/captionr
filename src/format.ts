import { languageName } from "./languages";
import type { AudioMode, CaptionWord } from "./types";

export function assembleWords(words: CaptionWord[]): string {
  const parts: string[] = [];
  words.forEach((word, index) => {
    if (index > 0 && !word.join) parts.push(" ");
    parts.push(word.text);
  });
  return parts.join("");
}

export function formatDuration(ms: number): string {
  if (!Number.isFinite(ms) || ms <= 0) return "0:00";
  const totalSeconds = Math.floor(ms / 1000);
  const hours = Math.floor(totalSeconds / 3600);
  const minutes = Math.floor((totalSeconds % 3600) / 60);
  const seconds = totalSeconds % 60;
  if (hours > 0) return `${hours}:${String(minutes).padStart(2, "0")}:${String(seconds).padStart(2, "0")}`;
  return `${minutes}:${String(seconds).padStart(2, "0")}`;
}

export function formatElapsed(startedAtMs: number | null, now = Date.now()): string {
  if (!startedAtMs) return "0:00";
  return formatDuration(now - startedAtMs);
}

export function languageDisplay(code: string): string {
  return languageName(code);
}

export function formatTimestamp(value: string): string {
  const date = new Date(value);
  if (Number.isNaN(date.getTime())) return value;
  return new Intl.DateTimeFormat(undefined, {
    month: "short",
    day: "numeric",
    hour: "2-digit",
    minute: "2-digit",
  }).format(date);
}

export function formatDateLong(value: string): string {
  const date = new Date(value);
  if (Number.isNaN(date.getTime())) return value;
  return new Intl.DateTimeFormat(undefined, {
    weekday: "short",
    month: "short",
    day: "numeric",
    year: "numeric",
    hour: "2-digit",
    minute: "2-digit",
  }).format(date);
}

export function sourceLabel(source: AudioMode | string | null | undefined): string {
  switch (source) {
    case "microphone":
      return "Microphone";
    case "system":
      return "System audio";
    case "both":
      return "Mic + system audio";
    default:
      return "Source";
  }
}

export function statusLabel(status: string): string {
  switch (status) {
    case "active":
      return "Recording";
    case "completed":
      return "Completed";
    case "interrupted":
      return "Interrupted";
    default:
      return status;
  }
}
