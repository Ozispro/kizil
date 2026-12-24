#!/bin/bash
# SPDX-License-Identifier: GPL-3.0-only
# Copyright (C) 2026 Ozispro
# Siteleri pencere açmadan yükler, sonra yokla.js ile neyin boş kaldığını sorar:
#   yokla.sh "a.com b.com"
# Çıktıda yalnız öğe adları, ölçüler, hatalar ve bellek vardır, sitenin yazıları yoktur
set -u
export DEBIAN_FRONTEND=noninteractive
sudo apt-get update -q >/dev/null
sudo apt-get install -y -q --no-install-recommends libasound2-dev libgtk-3-dev libwebkit2gtk-4.1-dev fonts-dejavu-core fonts-liberation >/dev/null
sudo sysctl -qw kernel.apparmor_restrict_unprivileged_userns=0 2>/dev/null
Y=$(cd "$(dirname "$0")" && pwd)/yokla.js
cd "$(dirname "$0")/../../motor" || exit 1
cargo build --profile dene --features cek 2>&1 | tail -2
one() {
  local s=$1 d; d=$(mktemp -d)
  KIZIL_GUNLUK=3 KIZIL_DATA=$d/v BEKLE=${BEKLE:-9000} TIKLA="?$Y" timeout -s INT 75 target/dene/kizil-motor --cek "https://$s/" "$d/p.png" 1240 786 >"$d/p.txt" 2>&1
  { echo "### $s"; grep -aE '^(konsol: \?|konsol: eksik|konsol: yakalanan|iz: |adres|aç|uzun iş|ağır betik|betik|modül|okunamadı|bellek|yüklendi|bütün işler|öneri|TAM MOTOR|hata|sayfa kutusu|kutu:|alınamadı)' "$d/p.txt" | sed 's/^konsol: //' | cut -c1-520 | awk '!s[$0]++' | head -120; } >"$d/o.txt"; cat "$d/o.txt"
}
export -f one; export Y
printf '%s\n' $1 | xargs -P 3 -I{} bash -c 'one {}'
