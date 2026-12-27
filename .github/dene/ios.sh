#!/bin/bash
# SPDX-License-Identifier: GPL-3.0-only
# Copyright (C) 2026 Ozispro
# Sanal iPhone'da her adresi KızılFire ile açar ve ekranın görüntüsünü alır. Kullanım: ios.sh uygulama.app klasör adres...
# Adresin ardına "-goster menu" gibi bir seçenek yazılırsa o ekran da açılır
set -feuo pipefail
APP=$1 CIKTI=$2; shift 2
mkdir -p "$CIKTI"
ID=$(xcrun simctl list devices available -j | python3 -c 'import json,sys; l=[d["udid"] for r in json.load(sys.stdin)["devices"].values() for d in r if d["name"].startswith("iPhone")]; print(l[-1])')
xcrun simctl boot "$ID"
xcrun simctl bootstatus "$ID" -b >/dev/null
xcrun simctl install "$ID" "$APP"
N=0
for U in "$@"; do
  N=$((N+1))
  SIMCTL_CHILD_KIZIL_GUNLUK=1 xcrun simctl launch --terminate-running-process --stderr="$PWD/$CIKTI/$N.txt" "$ID" com.kizil.tarayici -ac $U
  sleep 25
  xcrun simctl io "$ID" screenshot "$CIKTI/$N.png"
  # Görüntü günlüğe de yazılır
  sips -Z 1100 -s format jpeg -s formatOptions 55 "$CIKTI/$N.png" --out "$CIKTI/$N.jpg" >/dev/null
  echo "RESIM $N $(base64 -i "$CIKTI/$N.jpg" | tr -d '\n')"
  grep -E "yüklendi|panic|motor" "$CIKTI/$N.txt" || true
  LISTE=$(xcrun simctl spawn "$ID" launchctl list)
  [[ "$LISTE" == *com.kizil.tarayici* ]] || { echo "::error::Uygulama kapandı: $U"; tail -20 "$CIKTI/$N.txt"; exit 1; }
done
xcrun simctl shutdown "$ID"
