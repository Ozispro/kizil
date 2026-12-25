#!/bin/bash
# SPDX-License-Identifier: GPL-3.0-only
# Copyright (C) 2026 Ozispro
# Siteleri pencere açmadan yükler ve motorun zamanı hangi işlevlerde harcadığını ölçer:
#   profil.sh "a.com b.com"
# Çıktıda yalnız motorun kendi işlev adları vardır, sitenin içeriği yoktur
set -u
export DEBIAN_FRONTEND=noninteractive
sudo apt-get update -q >/dev/null
sudo apt-get install -y -q --no-install-recommends libasound2-dev libgtk-3-dev libwebkit2gtk-4.1-dev fonts-dejavu-core fonts-liberation linux-tools-common >/dev/null
sudo apt-get install -y -q --no-install-recommends "linux-tools-$(uname -r)" >/dev/null || sudo apt-get install -y -q --no-install-recommends linux-tools-azure >/dev/null
sudo sysctl -qw kernel.perf_event_paranoid=-1 kernel.kptr_restrict=0
P=$(command -v perf); "$P" --version || P=$(ls /usr/lib/linux-tools*/*/perf 2>/dev/null | tail -1)
cd "$(dirname "$0")/../../motor" || exit 1
RUSTFLAGS="-C force-frame-pointers=yes" cargo build --profile dene --features cek 2>&1 | tail -3
short() { sed -E 's/::h[0-9a-f]{16}//; s/<([^<>]{80})[^<>]*>/<\1…>/g' | cut -c1-190; }
for s in $1; do
  echo "### profil $s"
  KIZIL_GUNLUK=1 KIZIL_DATA=/tmp/v BEKLE=15000 timeout -s INT 70 "$P" record -q -F 400 -e cpu-clock --call-graph fp -o /tmp/p.data target/dene/kizil-motor --cek "https://$s/" /tmp/p.png 1240 786 >/tmp/p.txt 2>&1
  grep -aE '^(uzun iş|ağır betik|bütün işler|betik|modül|okunamadı|bellek)' /tmp/p.txt | cut -c1-500 | sort | uniq -c | sort -rn | head -30
  echo "--- kendi süresi"
  timeout 200 "$P" report --no-inline -i /tmp/p.data --no-children --stdio -g none --percent-limit 0.5 2>/dev/null | grep -aE '^ +[0-9]' | short | head -80
  echo "--- çağırdıklarıyla"
  timeout 200 "$P" report --no-inline -i /tmp/p.data --children --stdio -g none --percent-limit 1.5 2>/dev/null | grep -aE '^ +[0-9]' | short | head -120
done
