#!/bin/bash
# SPDX-License-Identifier: GPL-3.0-only
# Copyright (C) 2026 Ozispro
# rusty_v8'in sanal iPhone için hazır kitaplığı bozuk: içindeki anlık görüntü başka ayarla üretilmiş, V8 açılırken durur
# (158.1.0). Gerçek iPhone'un kitaplığı sağlam ve aynı işlemci için: etiketi "sanal" yapılıp denemede o kullanılır.
# Böylece denenen V8, telefona giden V8'in ta kendisidir. Kullanım: v8-sanal.sh klasör; sonra RUSTY_V8_MIRROR=klasör
set -euo pipefail
cd "$(dirname "$0")/../.."
V=$(grep -A1 '^name = "v8"' ios/cekirdek/Cargo.lock | sed -n 's/^version = "\(.*\)"/\1/p')
U=https://github.com/denoland/rusty_v8/releases/download/v$V
mkdir -p "$1"; cd "$1"
curl -fsSL --retry 5 -o src_binding_release_aarch64-apple-ios-sim.rs "$U/src_binding_release_aarch64-apple-ios.rs"
curl -fsSL --retry 5 "$U/librusty_v8_release_aarch64-apple-ios.a.gz" | gunzip > v8.a
python3 - <<'P'
import gzip, re
# LC_BUILD_VERSION (0x32), platform 2 = iOS, 7 = sanal iOS, en düşük sürüm 14.0
d, n = re.subn(rb'(\x32\0\0\0.\0\0\0)\x02(\0\0\0\0\0\x0e\0)', rb'\1' + b'\x07' + rb'\2', open('v8.a', 'rb').read(), flags=re.S)
assert n > 1000, n
with gzip.open('librusty_v8_release_aarch64-apple-ios-sim.a.gz', 'wb', 1) as f: f.write(d)
print('V8 sanal iPhone için hazır:', n, 'dosya')
P
rm v8.a
