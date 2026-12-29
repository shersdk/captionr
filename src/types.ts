export type AudioMode = "microphone" | "system" | "both";
export type OverlayAnchor = "bottom" | "top";
export type CaptionMode = "streaming" | "sentence_blocks";
export type CaptionFormat = "srt" | "vtt" | "txt";

export interface AudioSettings {
  source: AudioMode;
  microphone: string | null;
  system_source: string | null;
}

export interface OverlaySettings {
  font_size: number;
  lines: number;
  max_width: number;
  opacity: number;
  anchor: OverlayAnchor;
  margin: number;
  offset_x: number;
  caption_mode: CaptionMode;
  show_metadata: boolean;
  collapse_after_secs: number;
  monitor: string | null;
  high_contrast: boolean;
  reduced_motion: boolean;
}

export interface StorageSettings {
  save_sessions: boolean;
}

export interface GeneralSettings {
  autostart: boolean;
  check_updates: boolean;
  toggle_shortcut: string;
}

export interface AppConfig {
  version: number;
  onboarding_complete: boolean;
  audio: AudioSettings;
  language: string;
  model_pack: string;
  overlay: OverlaySettings;
  storage: StorageSettings;
  general: GeneralSettings;
}

export type CaptionPhase =
  | "idle"
  | "starting"
  | "captioning"
  | "stopping"
  | "error";

export interface LiveSnapshot {
  phase: CaptionPhase;
  session_id: string | null;
  started_at_ms: number | null;
  source: AudioMode | null;
  language: string | null;
  model_pack: string | null;
  display_text: string;
  overlay_text: string;
  error: string | null;
  model_ready: boolean;
  model_languages: string[];
  model_pack_loaded: string | null;
}

export interface HotkeyStatus {
  backend: string;
  ok: boolean;
  message: string;
  shortcut: string | null;
}

export type DeviceKind = "microphone" | "system_audio";

export interface AudioDevice {
  id: string;
  label: string;
  kind: DeviceKind;
  is_default: boolean;
  sample_rate: number;
  channels: number;
}

export interface AudioInventory {
  devices: AudioDevice[];
  default_microphone: string | null;
  default_system: string | null;
}

export interface ModelPackView {
  id: string;
  languages: string[];
  file_name: string;
  compressed_size: number;
  installed: boolean;
  active: boolean;
}

export interface ModelsView {
  packs: ModelPackView[];
  active_pack: string;
  vad_installed: boolean;
  installed_bytes: number;
  downloading: string[];
  revision: string;
}

export interface DownloadProgress {
  pack_id: string;
  file_name: string;
  downloaded: number;
  total: number;
}

export interface DownloadFinished {
  pack_id: string;
  ok: boolean;
  error: string | null;
}

export interface CaptionWord {
  text: string;
  start: number;
  end: number;
  join: boolean;
}

export interface SessionSummary {
  id: string;
  title: string;
  started_at: string;
  ended_at: string | null;
  duration_ms: number;
  source: AudioMode | string;
  language: string;
  model_pack: string;
  status: "active" | "completed" | "interrupted" | string;
  preview: string;
}

export interface SessionDetail {
  session: SessionSummary;
  words: CaptionWord[];
}

export interface AppInfo {
  version: string;
  identifier: string;
  model_revision: string;
  config_file: string;
  database_file: string;
  models_dir: string;
  license: string;
  source_url: string;
}

export type ToastKind = "info" | "success" | "error";

export interface ToastMessage {
  id: number;
  kind: ToastKind;
  message: string;
}

export type Notify = (message: string, kind?: ToastKind) => void;

export type Page = "live" | "sessions" | "models" | "settings" | "about";

export interface UpdateInfo {
  current_version: string;
  latest_version: string;
  available: boolean;
  url: string;
  name: string;
  notes: string;
}

export interface MonitorInfo {
  index: number;
  name: string;
  width: number;
  height: number;
  is_primary: boolean;
}
