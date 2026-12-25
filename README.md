# opencode-ovoz

OpenCode uchun oflayn ovozli yozish: gapirasiz, matn chiqadi. Ovoz qurilmangizdan tashqariga chiqmaydi, internet faqat modelni bir marta yuklash uchun kerak. O'zbekcha (lotin, kirill, ruscha so'zlar aralash), ruscha, inglizcha va boshqalar: jami 75 til.

*Offline voice typing for OpenCode. [English below](#english).*

> **Holati:** 1-bosqich, yadro (`ovoz` dasturi). Terminal plagini va o'rnatuvchi keyingi bosqichlarda.

## O'rnatish

Rust 1.85+ kerak. Yig'ish uchun internetdan hech narsa yuklanmaydi.

```bash
# Termux
pkg install rust ffmpeg termux-api      # va Termux:API ilovasi, unga mikrofon ruxsati
# Ubuntu / Proot Ubuntu
apt install ffmpeg curl pulseaudio-utils   # Proot'da mikrofon uchun Termux:API ishlatiladi

./install.sh
ovoz setup
```

`ovoz setup` tillarni so'raydi, keyin **avtomatik aniqlash** yoki **qo'lda tanlash**ni. Savolsiz: `ovoz setup --langs uz,ru,en --auto`.

## Buyruqlar

| Buyruq | Nima qiladi |
|---|---|
| `ovoz listen` | Gapirasiz, Enter bosasiz, matn chiqadi |
| `ovoz lang ru` / `ovoz lang auto` | Tilni almashtirish / avtomatik aniqlash |
| `ovoz add tr` / `ovoz remove tr` | Til qo'shish / olib tashlash |
| `ovoz transcribe audio.mp3` | Fayldan matn |
| `ovoz terms add Kubernetes` | Texnik atama qo'shish (birinchi 64 tasi ishlatiladi) |
| `ovoz serve` | OpenCode uchun server |
| `ovoz doctor --mic` | Hammasi joyidaligini tekshirish |

## Bilib qo'ying

- Bitta yozuv bitta tilda taniladi. Avtomatik rejim ikkilansa, birinchi tanlangan tilni oladi.
- Aytilgan matn hech qayerga yozib qolinmaydi, log ham yo'q. Termux yozgan vaqtinchalik fayl darrov o'chiriladi.
- OpenCode Desktop v2 mikrofon tugmasi `ovoz serve` ga ulanadi. [Hex](https://github.com/anomalyco/hex) ishlab turgan bo'lsa, `ovoz serve` ishga tushmaydi: OpenCode ulardan faqat bittasini ko'ra oladi.
- Sozlamalar: `~/.config/opencode-ovoz/config.json` (Windows: `%APPDATA%\opencode-ovoz`).

## English

Speak, get text, entirely on your device; the network is used only to download the models once. 75 languages through [TinyASR](https://github.com/dkaraush/tinyasr), including Uzbek, Russian and English.

Stage 1 is the core program, `ovoz`. It needs Rust 1.85+ and builds without downloading anything: `./install.sh`, then `ovoz setup` to choose languages and either automatic detection or manual switching. `ovoz help` lists the rest.

`ovoz serve` answers the same local API as Hex, so OpenCode Desktop v2's own microphone button can use it. It listens on 127.0.0.1 only, needs a random token for every call, and never displaces a running Hex.

Tests: `cargo test --release`, and `scripts/test_api.py` for the server with fake recorders.

## Litsenziya / License

GPL-3.0-or-later. [Credits](NOTICE.md).
