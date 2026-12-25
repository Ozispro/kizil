#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-only
# Copyright (C) 2026 Ozispro
# UCUNCU-TARAF-LISANSLARI.txt içindeki Rust listesini ve lisans metinlerini Cargo.lock'a göre yeniler.
# Parça ekleyip çıkardıktan sonra çalıştırılır: python3 lisanslar.py
import collections, gzip, json, pathlib, re, subprocess

BURASI = pathlib.Path(__file__).resolve().parent
HEDEFLER = ['x86_64-pc-windows-msvc', 'x86_64-pc-windows-gnu', 'x86_64-apple-darwin', 'aarch64-apple-darwin', 'x86_64-unknown-linux-gnu']
CIZGI = '-' * 78

parcalar = {}
for hedef in HEDEFLER:
    m = json.loads(subprocess.check_output(['cargo', 'metadata', '--format-version', '1', '--locked', '--filter-platform', hedef], cwd=BURASI))
    paket = {p['id']: p for p in m['packages']}
    dugum = {n['id']: n for n in m['resolve']['nodes']}
    # Programın içine giren parçalar: derleme ve deneme araçları sayılmaz
    yigin, gorulen = [m['resolve']['root']], set()
    while yigin:
        i = yigin.pop()
        if i in gorulen: continue
        gorulen.add(i)
        yigin += [d['pkg'] for d in dugum[i]['deps'] if any(k['kind'] is None for k in d['dep_kinds'])]
    for i in gorulen:
        p = paket[i]
        if p['name'] not in ('kizil-motor', 'ates', 'kutu', 'ara'): parcalar[(p['name'], p['version'])] = p

metinler, eksik = collections.OrderedDict(), []
for ad, p in sorted(parcalar.items()):
    kok = pathlib.Path(p['manifest_path']).parent
    dosyalar = sorted(f for f in [*kok.iterdir(), *kok.glob('LICENSES/*'), *kok.glob('upstream/*')] if f.is_file() and re.match(r'(?i)(un)?licen[sc]e|copying|copyright|notice', f.name))
    for f in dosyalar:
        t = f.read_text(encoding='utf-8', errors='replace').replace('\r\n', '\n').strip()
        if t: metinler.setdefault(re.sub(r'\s+', ' ', t), (t, []))[1].append(' '.join(ad))
    if not dosyalar: eksik.append(' '.join(ad))

cikti = ['=' * 78, 'RUST KÜTÜPHANELERİ', '=' * 78, 'Adı ve sürümü | Lisansı | Kaynağı', '']
cikti += [f"{a} {v}  |  {p['license'] or 'lisans dosyasına bakın'}  |  {p['repository'] or 'https://crates.io/crates/' + a}" for (a, v), p in sorted(parcalar.items())]
if eksik: cikti += ['', 'Paketinde ayrı lisans dosyası olmayanlar (yukarıda adı yazan lisansın aşağıdaki metni geçerlidir):', ', '.join(eksik)]
for t, adlar in metinler.values():
    cikti += ['', CIZGI, ', '.join(dict.fromkeys(adlar)), CIZGI, t]

yol = BURASI / 'UCUNCU-TARAF-LISANSLARI.txt'
eski = yol.read_text(encoding='utf-8')
yeni = eski[:eski.index('=' * 78 + '\nRUST KÜTÜPHANELERİ')] + '\n'.join(cikti) + '\n'
yol.write_text(yeni, encoding='utf-8')
(BURASI / 'assets/lisanslar.gz').write_bytes(gzip.compress(yeni.encode(), 9, mtime=0))
print(len(parcalar), 'parça,', len(metinler), 'metin, lisans dosyası olmayan', len(eksik))
