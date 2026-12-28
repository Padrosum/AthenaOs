#!/usr/bin/env bash
# AppImage'ı sanal ekranda açar, penceresini bekler, görüntüsünü alır: pencere_dene.sh <AppImage> <png>
set -euo pipefail
export APPIMAGE_EXTRACT_AND_RUN=1 GSK_RENDERER=cairo GDK_BACKEND=x11 LIBGL_ALWAYS_SOFTWARE=1 GTK_A11Y=none
export GSETTINGS_BACKEND=memory
"$1" yardim | grep -q "USB kurulum aracı"
"$1" & p=$!
trap 'kill $p 2>/dev/null || true' EXIT
for _ in $(seq 40); do
  kill -0 $p || { echo "araç kapandı" >&2; exit 1; }
  pencere=$(xdotool search --name '^KatharsisOS USB$' 2>/dev/null | head -1) && [ -n "$pencere" ] && break
  sleep 0.5
done
[ -n "${pencere:-}" ] || { echo "pencere açılmadı" >&2; exit 1; }
sleep 6 # sürüm sorgusu bitsin
kill -0 $p
import -window root "$2"
