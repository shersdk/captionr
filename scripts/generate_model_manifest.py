#!/usr/bin/env python3
"""Build the pinned model manifest from a Hugging Face repository revision."""
import json
import sys
import urllib.request

REPO = "TelegramMessenger/TinyASR"
REVISION = "fd84d0d9d53869464859e521b7e783ddae89f056"

LANG = {
    "am": ["am"], "ar": ["ar"], "be": ["be"],
    "bg-sr-hr-bs-sl-mk": ["bg", "sr", "hr", "bs", "sl", "mk"],
    "bn": ["bn"], "el": ["el"],
    "en-es-it-pt": ["en", "es", "it", "pt"],
    "en-fa": ["en", "fa"], "en-km": ["en", "km"], "en-ru-uk": ["en", "ru", "uk"],
    "fa": ["fa"], "fr-de": ["fr", "de"],
    "gu-bn-pa-si-or-as": ["gu", "bn", "pa", "si", "or", "as"],
    "he": ["he"], "hi-mr-ur": ["hi", "mr", "ur"], "hu-fi-et": ["hu", "fi", "et"],
    "id-ms": ["id", "ms"], "ja": ["ja"], "ka-hy": ["ka", "hy"], "kk-ky": ["kk", "ky"],
    "ko": ["ko"], "ku": ["ku"], "lt-lv": ["lt", "lv"], "mn": ["mn"], "my": ["my"],
    "nl-sv-no-da-is-af": ["nl", "sv", "no", "da", "is", "af"],
    "pl-cs-sk": ["pl", "cs", "sk"], "ro-sq": ["ro", "sq"],
    "ta-te-kn-ml": ["ta", "te", "kn", "ml"], "tg": ["tg"], "th-lo": ["th", "lo"],
    "tk": ["tk"], "tr-az": ["tr", "az"], "tt-ba": ["tt", "ba"], "uz": ["uz"],
    "vi": ["vi"], "yue": ["yue"], "zh": ["zh"],
}


def main() -> int:
    with urllib.request.urlopen(
        f"https://huggingface.co/api/models/{REPO}/tree/main/models?recursive=1"
    ) as response:
        tree = json.load(response)
    packs = []
    shared = []
    for entry in tree:
        if entry.get("type") != "file" or not entry["path"].startswith("models/"):
            continue
        name = entry["path"].split("/", 1)[1]
        if name.endswith(".tzf.gz"):
            pack_id = name[:-len(".tzf.gz")]
            if pack_id not in LANG:
                print(f"warning: no language mapping for {pack_id}", file=sys.stderr)
            packs.append(
                {
                    "id": pack_id,
                    "languages": LANG.get(pack_id, [pack_id]),
                    "file_name": name,
                    "compressed_size": entry["size"],
                    "sha256": entry["lfs"]["oid"],
                    "url": f"https://huggingface.co/{REPO}/resolve/{REVISION}/models/{name}",
                }
            )
        elif name == "silero_vad.onnx.gz":
            shared.append(
                {
                    "id": "vad",
                    "file_name": name,
                    "installed_name": "silero_vad.onnx",
                    "compressed_size": entry["size"],
                    "sha256": entry["lfs"]["oid"],
                    "url": f"https://huggingface.co/{REPO}/resolve/{REVISION}/models/{name}",
                }
            )
    manifest = {
        "repository": REPO,
        "revision": REVISION,
        "packs": sorted(packs, key=lambda p: p["id"]),
        "shared": shared,
    }
    with open("crates/caption-core/assets/model_manifest.json", "w") as f:
        json.dump(manifest, f, indent=2)
        f.write("\n")
    print(f"wrote {len(packs)} packs, {len(shared)} shared assets")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
