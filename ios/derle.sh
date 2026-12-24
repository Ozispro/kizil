#!/bin/bash
# SPDX-License-Identifier: GPL-3.0-only
# Copyright (C) 2026 Ozispro
# macOS, Xcode 16 ve Rust gerekir. Çıktı: Kizil.ipa (imzasız; AltStore, Sideloadly gibi araçlar kurarken imzalar)
# "bash derle.sh sanal" sanal iPhone için derler. Çıktı: Payload/Kizil.app
set -euo pipefail
cd "$(dirname "$0")"
MIN=12.2
SDK=iphoneos HEDEF=arm64-apple-ios$MIN RUST=aarch64-apple-ios
if [ "${1:-}" = sanal ]; then SDK=iphonesimulator HEDEF=arm64-apple-ios14.0-simulator RUST=aarch64-apple-ios-sim MIN=14.0; fi
# Sürüm numarası masaüstüyle birlikte yürür; yayın dosyayı buna göre doğru sürüme ekler
V=$(sed -n 's/^version = "\(.*\)"/\1/p' ../motor/Cargo.toml | head -1)
grep -q "^version = \"$V\"" cekirdek/Cargo.toml || { echo "cekirdek/Cargo.toml sürümü $V olmalı"; exit 1; }
A=Payload/Kizil.app
rm -rf Payload Kizil.ipa
mkdir -p "$A"
rustup target add $RUST
IPHONEOS_DEPLOYMENT_TARGET=$MIN cargo build --release --manifest-path cekirdek/Cargo.toml --target $RUST
# AVFAudio iOS 14.5'te ayrı bir parça oldu; zayıf bağlanmazsa uygulama eskisinde hiç açılmaz
xcrun --sdk $SDK swiftc -swift-version 5 -O -whole-module-optimization -target $HEDEF -import-objc-header cekirdek/kizil.h \
  cekirdek/target/$RUST/release/libkizil.a -lc++ -framework AudioToolbox -framework AVFoundation -framework Security -Xlinker -weak_framework -Xlinker AVFAudio \
  -Xlinker -dead_strip -o "$A/Kizil" Kaynak/*.swift
xcrun --sdk $SDK ibtool --compile "$A/LaunchScreen.storyboardc" --minimum-deployment-target $MIN --target-device iphone --target-device ipad LaunchScreen.storyboard
cp ../LICENSE UCUNCU-TARAF-LISANSLARI.txt Info.plist kurallar.json onarim.js Simgeler/*.png "$A/"
cp ../motor/UCUNCU-TARAF-LISANSLARI.txt "$A/KIZILFIRE-UCUNCU-TARAF-LISANSLARI.txt"
plutil -replace CFBundleShortVersionString -string "$V" "$A/Info.plist"
/usr/libexec/PlistBuddy -c "Add :DTPlatformName string $SDK" -c "Add :DTSDKName string $SDK$(xcrun --sdk $SDK --show-sdk-version)" "$A/Info.plist"
if [ $SDK = iphonesimulator ]; then
  plutil -replace CFBundleSupportedPlatforms -json '["iPhoneSimulator"]' "$A/Info.plist"
  plutil -replace MinimumOSVersion -string $MIN "$A/Info.plist"
  codesign --force --sign - "$A"
  exit 0
fi
plutil -convert binary1 "$A/Info.plist"
printf 'APPL????' > "$A/PkgInfo"
# Uygulamanın gerçekten hedeflenen en düşük sürüm için derlendiğini doğrula
xcrun vtool -show-build "$A/Kizil" | grep -E 'minos|version'
if otool -L "$A/Kizil" | grep AVFAudio | grep -v weak; then echo "AVFAudio zayıf bağlanmamış"; exit 1; fi
zip -qry Kizil.ipa Payload
rm -rf Payload
ls -la Kizil.ipa
