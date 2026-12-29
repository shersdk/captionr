#!/usr/bin/env bash
# Download the default Captionr language pack (English/Spanish/Italian/Portuguese)
# and the Silero VAD shared asset from the pinned TinyASR revision.
set -euo pipefail
cd "$(dirname "$0")/.."
REVISION="fd84d0d9d53869464859e521b7e783ddae89f056"
BASE="https://huggingface.co/TelegramMessenger/TinyASR/resolve/${REVISION}/models"
mkdir -p models
for file in en-es-it-pt.tzf.gz silero_vad.onnx.gz; do
  if [ ! -f "models/${file}" ]; then
    echo "Downloading ${file}…"
    curl -fL --retry 3 -C - -o "models/${file}.part" "${BASE}/${file}"
    mv "models/${file}.part" "models/${file}"
  else
    echo "Already present: models/${file}"
  fi
done
echo "Models ready in $(pwd)/models"
