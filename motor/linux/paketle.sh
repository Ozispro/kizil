#!/bin/bash
# SPDX-License-Identifier: GPL-3.0-only
# Copyright (C) 2026 Ozispro
# Pardus, Debian ve Ubuntu paketi. Önce: cargo build --release
# Pardus TYPHOON: cargo build --release --features typhoon, sonra paketle.sh typhoon (önceki çıktıların yanına eklenir)
# Gerekenler: dpkg-dev, imagemagick. Çıktı: cikti/*.deb ve cikti/*.tar.gz
set -euo pipefail
cd "$(dirname "$0")/.."
V=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
L=$([ -f LICENSE ] && echo LICENSE || echo ../LICENSE)
AD=kizil BASLIK=Kızıl SIMGE=icon-1024.png LOGO=logo.svg EK=
[ "${1:-}" = typhoon ] && { AD=kizil-typhoon BASLIK="Kızıl TYPHOON" SIMGE=icon-typhoon-1024.png LOGO=logo-typhoon.svg EK=-TYPHOON; }
K=target/paket
rm -rf $K
[ $AD = kizil ] && rm -rf cikti
D=$K/deb
mkdir -p cikti $D/DEBIAN $D/usr/bin $D/usr/share/applications $D/usr/share/doc/$AD $D/usr/share/icons/hicolor/scalable/apps
install -m755 target/release/kizil-motor $D/usr/bin/$AD
sed -E "s/^(Name=).*/\1$BASLIK/; s/^(Exec|Icon|StartupWMClass)=kizil/\1=$AD/" linux/kizil.desktop > $D/usr/share/applications/$AD.desktop
install -m644 assets/$LOGO $D/usr/share/icons/hicolor/scalable/apps/$AD.svg
for s in 32 48 64 128 256; do
  mkdir -p $D/usr/share/icons/hicolor/${s}x$s/apps
  convert assets/$SIMGE -resize ${s}x$s -strip $D/usr/share/icons/hicolor/${s}x$s/apps/$AD.png
done
{
  printf 'Format: https://www.debian.org/doc/packaging-manuals/copyright-format/1.0/\nUpstream-Name: Kizil\nSource: https://github.com/Ozispro/kizil\n\n'
  printf 'Files: *\nCopyright: 2026 Ozispro\nLicense: GPL-3.0-only\n GPL-3.0 metni: /usr/share/common-licenses/GPL-3\n Kullanılan parçaların lisansları: /usr/share/doc/%s/UCUNCU-TARAF-LISANSLARI.txt.gz\n' $AD
} > $D/usr/share/doc/$AD/copyright
gzip -9nc UCUNCU-TARAF-LISANSLARI.txt > $D/usr/share/doc/$AD/UCUNCU-TARAF-LISANSLARI.txt.gz

# Bağlanan kütüphaneler ikili dosyadan okunur; winit'in çalışırken açtıkları elle eklenir
mkdir -p $K/debian && printf 'Source: %s\n\nPackage: %s\nArchitecture: amd64\n' $AD $AD > $K/debian/control
B=$(cd $K && dpkg-shlibdeps -O deb/usr/bin/$AD 2>/dev/null | sed -n 's/^shlibs:Depends=//p')
[ -n "$B" ]
cat > $D/DEBIAN/control <<C
Package: $AD
Version: $V
Architecture: amd64
Maintainer: Ozispro <99733885+Ozispro@users.noreply.github.com>
Installed-Size: $(du -sk $D/usr | cut -f1)
Depends: $B, libx11-6, libx11-xcb1, libxcursor1, libxi6, libxkbcommon0, libxkbcommon-x11-0, libxcb1, gstreamer1.0-plugins-good, gstreamer1.0-libav, gstreamer1.0-alsa, gstreamer1.0-pulseaudio | gstreamer1.0-pipewire, libasound2-plugins | pipewire-alsa
Recommends: bubblewrap, ca-certificates, fonts-dejavu-core, xdg-utils, xwayland
Provides: www-browser
Section: web
Priority: optional
Homepage: https://github.com/Ozispro/kizil
Description: $BASLIK: kendi motoru olan hafif tarayıcı
 Basit sayfalar Rust ile yazılan KızılFire motoruyla, ağır siteler
 sistemin WebKit motoruyla aynı pencerede açılır. Reklam engelleyici
 ve şifreli DNS içindedir.
C
chmod -R u=rwX,go=rX $D
dpkg-deb --root-owner-group -Zxz --build $D "cikti/Kizil-V.$V-Pardus$EK.deb" >/dev/null

# Paket kullanmayanlar için klasör
T="$K/Kizil${EK/-/ } V.$V"
mkdir -p "$T"
cp $D/usr/bin/$AD "$T/kizil"
cp $D/usr/share/icons/hicolor/256x256/apps/$AD.png $D/usr/share/applications/$AD.desktop UCUNCU-TARAF-LISANSLARI.txt "$T/"
cp "$L" "$T/LICENSE.txt"
printf 'Kizil%s V.%s\nCopyright (C) 2026 Ozispro\nLisans: GPL-3.0 (LICENSE.txt)\nKaynak kod: https://github.com/Ozispro/kizil (etiket: v%s)\n\nPardus, Debian ve Ubuntu için .deb dosyası daha kolaydır.\nBu klasör için gerekenler: webkit2gtk-4.1 ve gtk3. Çalıştırmak için: ./kizil\n' "${EK/-/ }" "$V" "$V" > "$T/OKU.txt"
tar -C $K --owner=0 --group=0 -czf "cikti/Kizil-V.$V-Linux$EK.tar.gz" "Kizil${EK/-/ } V.$V"
ls -la cikti
