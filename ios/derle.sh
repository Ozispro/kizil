#!/bin/bash
# SPDX-License-Identifier: GPL-3.0-only
# Copyright (C) 2026 Ozispro
# macOS ve Xcode 16 gerekir. Çıktı: Kizil.ipa (imzasız; AltStore, Sideloadly gibi araçlar kurarken imzalar)
set -euo pipefail
cd "$(dirname "$0")"
MIN=12.2
A=Payload/Kizil.app
rm -rf Payload Kizil.ipa
mkdir -p "$A"
xcrun --sdk iphoneos swiftc -swift-version 5 -O -whole-module-optimization -target arm64-apple-ios$MIN -o "$A/Kizil" Kaynak/*.swift
xcrun --sdk iphoneos ibtool --compile "$A/LaunchScreen.storyboardc" --minimum-deployment-target $MIN --target-device iphone --target-device ipad LaunchScreen.storyboard
cp ../LICENSE UCUNCU-TARAF-LISANSLARI.txt Info.plist kurallar.json onarim.js Simgeler/*.png "$A/"
/usr/libexec/PlistBuddy -c "Add :DTPlatformName string iphoneos" -c "Add :DTSDKName string iphoneos$(xcrun --sdk iphoneos --show-sdk-version)" "$A/Info.plist"
plutil -convert binary1 "$A/Info.plist"
printf 'APPL????' > "$A/PkgInfo"
# Uygulamanın gerçekten hedeflenen en düşük sürüm için derlendiğini doğrula
xcrun vtool -show-build "$A/Kizil" | grep -E 'minos|version'
zip -qry Kizil.ipa Payload
rm -rf Payload
ls -la Kizil.ipa
