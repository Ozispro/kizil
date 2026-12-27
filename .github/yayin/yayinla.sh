#!/bin/bash
# Derlenen dosyaları sürüme koyar. Kaynak, sürümün etiketinde durur.
# yayinla.sh: sürümü açar. yayinla.sh ekle: açılmış sürüme sonradan gelen dosyaları ekler.
set -euo pipefail
: "${GH_TOKEN:?GH_TOKEN eksik}" "${GH_REPO:?}"
V=$(sed -n 's/^version = "\(.*\)"/\1/p' motor/Cargo.toml | head -1)
shopt -s nullglob
F=(hazir/*)
if [ ${#F[@]} -eq 0 ]; then echo "V.$V için dosya yok"; [ "${1:-}" = ekle ]; exit; fi
for f in "${F[@]}"; do
  case ${f#hazir/} in
    "Kizil-V.$V-Windows.exe" | "Kizil-V.$V-Windows.zip" | "Kizil-V.$V-Pardus.deb" | "Kizil-V.$V-Linux.tar.gz" | "Kizil-V.$V-Mac.zip" | "Kizil-V.$V-iOS.ipa") ;;
    *) echo "::error::Bu dosya herkese açık yere konmaz: $f"; exit 1 ;;
  esac
done
# YDKOS'un kapalı modeli kaynakta yoktur: yalnızca depoyu yönetenlerin gördüğü "ydkos-model" taslağında bekler ve sürüme
# ayrı dosya olarak konur. Program onu sürüm 0.5.0'dan indirir (motor/src/model.rs); yoksa açık modelle çalışır
if [ "${1:-}" != ekle ] && grep -q "/v$V/YDKOS.model" motor/src/model.rs; then
  SHA=$(sed -n 's/^const SHA: &str = "\(.*\)";/\1/p' motor/src/model.rs)
  if gh release download ydkos-model -p YDKOS.model -D . --clobber && echo "$SHA  YDKOS.model" | sha256sum -c -; then F+=(YDKOS.model)
  else echo "::warning::YDKOS.model eklenemedi, bu sürüm açık modelle çalışır"; fi
fi
if [ "${1:-}" != ekle ]; then
  awk -v b="## Kizil V.$V" '$0==b{y=1;next} /^## /{y=0} y' CHANGELOG.md > not.md
  if ! grep -q '[^[:space:]]' not.md; then echo "::error::CHANGELOG.md içinde Kizil V.$V başlığı yok"; exit 1; fi
  if gh release view "v$V" > /dev/null 2>&1; then
    if [ "${YAZ:-}" != true ]; then echo "::error::V.$V zaten var. Sürüm numarasını yükselt ya da uzerine_yaz seç"; exit 1; fi
    gh release edit "v$V" --notes-file not.md
  else
    # Taslak olarak açılır: dosyaların hepsi yüklenmeden kimseye görünmez
    gh release create "v$V" --draft --target "${GITHUB_SHA:?}" --title "Kizil V.$V" --notes-file not.md
  fi
fi
gh release upload "v$V" "${F[@]}" --clobber
if [ "${1:-}" != ekle ]; then gh release edit "v$V" --draft=false --latest; fi
# Güncelleme, GitHub'ın istek sınırı dolunca buna bakar
gh api "repos/$GH_REPO/releases/tags/v$V" --jq '{tag_name,draft,prerelease,assets:[.assets[]|{name,state,size,digest}]}' > guncelleme.json
gh release upload "v$V" guncelleme.json --clobber
