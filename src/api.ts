import { invoke } from "@tauri-apps/api/core";
import type {
  AppConfig,
  AppInfo,
  AudioInventory,
  CaptionFormat,
  HotkeyStatus,
  LiveSnapshot,
  ModelsView,
  SessionDetail,
  SessionSummary,
  UpdateInfo,
} from "./types";

export const api = {
  getConfig: () => invoke<AppConfig>("get_config"),
  saveConfig: (config: AppConfig) => invoke<AppConfig>("save_config", { config }),
  getLiveState: () => invoke<LiveSnapshot>("get_live_state"),
  getHotkeyStatus: () => invoke<HotkeyStatus>("get_hotkey_status"),
  getAudioInventory: () => invoke<AudioInventory>("get_audio_inventory"),
  getModelsState: () => invoke<ModelsView>("get_models_state"),
  downloadModel: (packId: string) => invoke<void>("download_model", { packId }),
  removeModel: (packId: string) => invoke<void>("remove_model", { packId }),
  warmActiveModel: () => invoke<void>("warm_active_model"),
  startCaptions: () => invoke<void>("start_captions"),
  stopCaptions: () => invoke<void>("stop_captions"),
  toggleCaptions: () => invoke<void>("toggle_captions"),
  overlayHide: () => invoke<void>("overlay_hide"),
  listSessions: (search: string | null) => invoke<SessionSummary[]>("list_sessions", { search }),
  getSession: (sessionId: string) => invoke<SessionDetail>("get_session", { sessionId }),
  renameSession: (sessionId: string, title: string) =>
    invoke<void>("rename_session", { sessionId, title }),
  deleteSession: (sessionId: string) => invoke<void>("delete_session", { sessionId }),
  clearHistory: () => invoke<void>("clear_history"),
  exportSession: (sessionId: string, format: CaptionFormat, offsetMs: number) =>
    invoke<string | null>("export_session", { sessionId, format, offsetMs }),
  getAppInfo: () => invoke<AppInfo>("get_app_info"),
  copyText: (text: string) => invoke<void>("copy_text", { text }),
  openUrl: (url: string) => invoke<void>("open_url", { url }),
  openPath: (path: string) => invoke<void>("open_path", { path }),
  checkForUpdates: () => invoke<UpdateInfo>("check_for_updates"),
  registerHotkey: () => invoke<void>("register_hotkey"),
  openHotkeySettings: () => invoke<void>("open_hotkey_settings"),
};
