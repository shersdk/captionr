#!/usr/bin/env bash
# Download the default Captionr language pack (English/Spanish/Italian/Portuguese)
# and the Silero VAD shared asset from the pinned TinyASR revision.
set -euo pipefail
cd "$(dirname "$0")/.."
REVISION="fd84d0d9d53869464859e521b7e783ddae89f056"
BASE="https://huggingface.co/TelegramMessenger/TinyASR/resolve/${REVISION}/models"
mkdir -p models

fetch_verified() {
  local file="$1"
  local expected="$2"
  if [ ! -f "models/${file}" ]; then
    echo "Downloading ${file}…"
    curl -fL --retry 3 -C - -o "models/${file}.part" "${BASE}/${file}"
    echo "${expected}  models/${file}.part" | sha256sum -c -
    mv "models/${file}.part" "models/${file}"
  fi
  echo "${expected}  models/${file}" | sha256sum -c -
}

fetch_verified en-es-it-pt.tzf.gz 7f2dcfcf16abd076769291aff538afa48ae08697c1ec69b90c7b9896f28b2e20
fetch_verified silero_vad.onnx.gz 4f4fd094f7d05a852d037c5c190c91fd2c0b87047f4f788da63ad7322e7fbc13

echo "Models ready in $(pwd)/models"
