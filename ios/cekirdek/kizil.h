// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Ozispro
// KızılFire'ın Swift'e açılan arayüzü. Açıklamaları: src/kapi.rs
#ifndef KIZIL_H
#define KIZIL_H
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

typedef struct Sekme Sekme;

Sekme *_Nullable kizil_yeni(bool gizli, void (*_Nonnull haber)(void *_Nullable), void *_Nullable kim);
void kizil_birak(Sekme *_Nullable);
char *_Nullable kizil_olaylar(Sekme *_Nullable);
void kizil_yazi_birak(char *_Nullable);

bool kizil_git(Sekme *_Nullable, const char *_Nonnull adres);
void kizil_yenile(Sekme *_Nullable);
void kizil_dur(Sekme *_Nullable);
void kizil_gunluk(bool acik);
void kizil_anlat(Sekme *_Nullable, const char *_Nonnull neden);
void kizil_atla(Sekme *_Nullable, int32_t kac);
bool kizil_atlar(Sekme *_Nullable, int32_t kac);

void kizil_boyut(Sekme *_Nullable, float en, float boy, float k);
void kizil_goster(Sekme *_Nullable, bool on);
void kizil_kaydir(Sekme *_Nullable, float y);
const uint32_t *_Nullable kizil_ciz(Sekme *_Nullable, size_t en, size_t boy, float x, float y, float k);
void kizil_cizildi(Sekme *_Nullable);

void kizil_dokun(Sekme *_Nullable, float x, float y, float sx);
char *_Nullable kizil_baglanti(Sekme *_Nullable, float x, float y, float sx);
void kizil_parmak(Sekme *_Nullable, uint8_t is, uint32_t no, float x, float y, float sx);
int64_t kizil_alan(Sekme *_Nullable, float x, float y, float sx, float dx, float dy);
void kizil_alan_kaydir(Sekme *_Nullable, int64_t alan, float dx, float dy);
void kizil_yaz(Sekme *_Nullable, const char *_Nonnull metin);
void kizil_tus(Sekme *_Nullable, uint8_t tus);
void kizil_sec(Sekme *_Nullable, int64_t oge, const char *_Nonnull deger);

void kizil_engelleyici(bool on);
void kizil_unut(bool hepsi);
void kizil_site_unut(const char *_Nonnull site);
char *_Nullable kizil_kok(const char *_Nonnull adres);
char *_Nullable kizil_akis(void);
void kizil_sakla(void);
void kizil_dns(bool sifreli);
void kizil_video(uint32_t fps, bool kalite, bool istatistik);
bool kizil_agir(const char *_Nonnull adres);
char *_Nullable kizil_site(const char *_Nonnull adres);
#endif
