import type { ModelPackView } from "./types";

export const LANGUAGE_NAMES: Record<string, string> = {
  af: "Afrikaans",
  am: "Amharic",
  ar: "Arabic",
  as: "Assamese",
  az: "Azerbaijani",
  ba: "Bashkir",
  be: "Belarusian",
  bg: "Bulgarian",
  bn: "Bengali",
  bs: "Bosnian",
  cs: "Czech",
  da: "Danish",
  de: "German",
  el: "Greek",
  en: "English",
  es: "Spanish",
  et: "Estonian",
  fa: "Persian",
  fi: "Finnish",
  fr: "French",
  gu: "Gujarati",
  he: "Hebrew",
  hi: "Hindi",
  hr: "Croatian",
  hu: "Hungarian",
  hy: "Armenian",
  id: "Indonesian",
  is: "Icelandic",
  it: "Italian",
  ja: "Japanese",
  ka: "Georgian",
  kk: "Kazakh",
  km: "Khmer",
  kn: "Kannada",
  ko: "Korean",
  ku: "Kurdish",
  ky: "Kyrgyz",
  lo: "Lao",
  lt: "Lithuanian",
  lv: "Latvian",
  mk: "Macedonian",
  ml: "Malayalam",
  mn: "Mongolian",
  mr: "Marathi",
  ms: "Malay",
  my: "Burmese",
  nl: "Dutch",
  no: "Norwegian",
  or: "Odia",
  pa: "Punjabi",
  pl: "Polish",
  pt: "Portuguese",
  ro: "Romanian",
  ru: "Russian",
  si: "Sinhala",
  sk: "Slovak",
  sl: "Slovenian",
  sq: "Albanian",
  sr: "Serbian",
  sv: "Swedish",
  ta: "Tamil",
  te: "Telugu",
  tg: "Tajik",
  th: "Thai",
  tk: "Turkmen",
  tr: "Turkish",
  tt: "Tatar",
  uk: "Ukrainian",
  ur: "Urdu",
  uz: "Uzbek",
  vi: "Vietnamese",
  yue: "Cantonese",
  zh: "Chinese",
};

const SCRIPT_NAMES: Record<string, string> = {
  Latn: "Latin",
  Cyrl: "Cyrillic",
  Arab: "Arabic",
  Deva: "Devanagari",
  Beng: "Bengali",
  Grek: "Greek",
  Heb: "Hebrew",
  Jpan: "Japanese",
  Kore: "Korean",
  Thai: "Thai",
  Hans: "Simplified",
  Hant: "Traditional",
};

const NAMED_VARIANTS: Record<string, string> = {
  "ku-Sorani": "Kurdish (Sorani)",
  "ku-Kurmanji": "Kurdish (Kurmanji)",
  "no-Bokmål": "Norwegian (Bokmål)",
  "no-Nynorsk": "Norwegian (Nynorsk)",
  "uz-Latin-Russian": "Uzbek (Latin + Russian)",
};

export function languageName(code: string): string {
  if (NAMED_VARIANTS[code]) return NAMED_VARIANTS[code];
  const [base, ...rest] = code.split("-");
  const baseName = LANGUAGE_NAMES[base] ?? code;
  if (rest.length === 0) return baseName;
  const suffix = rest.map((part) => SCRIPT_NAMES[part] ?? part).join(" / ");
  return `${baseName} (${suffix})`;
}

export function languageCodeLabel(code: string): string {
  return code.toUpperCase();
}

export function packLabel(pack: Pick<ModelPackView, "languages">): string {
  return pack.languages.map(languageName).join(" · ");
}

export interface LanguageChoice {
  code: string;
  name: string;
  packId: string;
  packInstalled: boolean;
  packSize: number;
}

/** Every selectable language, preferring the active/installed pack when a
 * language appears in more than one pack. */
export function languageChoices(packs: ModelPackView[], activePack: string): LanguageChoice[] {
  const byCode = new Map<string, LanguageChoice>();
  const ordered = [...packs].sort((left, right) => {
    const leftScore = (left.active ? 4 : 0) + (left.installed ? 2 : 0) + (left.id === activePack ? 1 : 0);
    const rightScore = (right.active ? 4 : 0) + (right.installed ? 2 : 0) + (right.id === activePack ? 1 : 0);
    return rightScore - leftScore || left.id.localeCompare(right.id);
  });
  for (const pack of ordered) {
    for (const code of pack.languages) {
      if (!byCode.has(code)) {
        byCode.set(code, {
          code,
          name: languageName(code),
          packId: pack.id,
          packInstalled: pack.installed,
          packSize: pack.compressed_size,
        });
      }
    }
  }
  return [...byCode.values()].sort((left, right) => {
    if ((left.code === "en") !== (right.code === "en")) return left.code === "en" ? -1 : 1;
    return left.name.localeCompare(right.name);
  });
}

export function formatBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes <= 0) return "0 MB";
  const mib = bytes / (1024 * 1024);
  if (mib >= 1024) return `${(mib / 1024).toFixed(1)} GB`;
  return `${mib.toFixed(mib >= 100 ? 0 : 1)} MB`;
}
