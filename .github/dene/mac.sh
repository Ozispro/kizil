#!/bin/bash
# SPDX-License-Identifier: GPL-3.0-only
# Copyright (C) 2026 Ozispro
# Derlenen programı macOS'ta gerçekten açar: pencere ve gerçek bir PhET simülasyonu. mac.sh PROGRAM
export KIZIL_GUNLUK=1; bad=0
try() {
  "$1" ${4:+"$4"} >"$2.txt" 2>&1 & local p=$!
  sleep "$3"
  local on=hayır; kill -0 $p 2>/dev/null && on=evet || bad=1
  echo "### $2: açık $on, bellek $(($(ps -o rss= -p $p || echo 0) / 1024)) MB"
  screencapture -x "$2.png" && sips -Z 960 -s format jpeg -s formatOptions 50 "$2.png" --out "$2.jpg" >/dev/null && echo "RESIM $2 $(base64 -i "$2.jpg" | tr -d '\n')"
  kill $p 2>/dev/null; sleep 2; head -16 "$2.txt"
}
echo "### boyut: $(($(stat -f %z "$1") / 1048576)) MB"
try "$1" ilk 12
try "$1" phet 30 "https://phet.colorado.edu/sims/html/forces-and-motion-basics/latest/forces-and-motion-basics_all.html?locale=tr"
try "$1" kutu 18 "https://www.bbc.com/turkce"
exit $bad
