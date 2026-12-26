# opencode-ovoz

OpenCode uchun oflayn ovozli yozish: gapirasiz, matn chiqadi. Ovoz qurilmangizdan tashqariga chiqmaydi, internet faqat modelni bir marta yuklash uchun kerak. O'zbekcha (lotin, kirill, ruscha so'zlar aralash), ruscha, inglizcha va boshqalar: jami 75 til.

*Offline voice typing for OpenCode. [English below](#english).*

> **Holati:** yadro (`ovoz` dasturi), OpenCode v2 uchun plagin: Desktop va terminal.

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

Windows 11: `ovoz.exe` ni `install.cmd` yoniga qo'ying (yoki `dist` ichida qoldiring) va `install.cmd` ni ikki marta bosing. Keyin `%LOCALAPPDATA%\opencode-ovoz\bin\ovoz.exe setup`.

`ovoz setup` tillarni so'raydi, keyin **avtomatik aniqlash** yoki **qo'lda tanlash**ni. Savolsiz: `ovoz setup --langs uz,ru,en --auto`.

## OpenCode'ga ulash

OpenCode **v2.6+** kerak. `~/.config/opencode/opencode.jsonc` ga shu papkaning to'liq manzilini qo'shing (Windows'da ham `/` bilan):

```jsonc
{ "plugins": ["C:/Users/ISM/proyektlar/opencode-ovoz"] }
```

**Desktop:** xabar maydonida mikrofon tugmasi chiqadi (`Ctrl+Shift+M`).

**Terminal:** `/voice` yoki `Ctrl+X`, keyin `V` yozishni boshlaydi. `Enter` tugatadi, `Esc` bekor qiladi, `/voice-lang` tilni almashtiradi. Matn kursor turgan joyga yoziladi, o'zi yuborilmaydi. Telefonda mikrofon sekinroq ochiladi: `GAPIRING` chiqqandan keyin gapiring. Boshqa tugma kerak bo'lsa, `~/.config/opencode/cli.json` da: `{ "plugins": [{ "package": "C:/.../opencode-ovoz", "options": { "key": "f9" } }] }`.

Server OpenCode'ning fon xizmati bilan birga ishlaydi, oyna yopilganda ham tayyor turadi. Mikrofon faqat yozish paytida yoqiladi.

## Buyruqlar

| Buyruq | Nima qiladi |
|---|---|
| `ovoz listen` | Gapirasiz, Enter (yoki Ctrl+C) bosasiz, matn chiqadi |
| `ovoz lang ru` / `ovoz lang auto` | Tilni almashtirish / avtomatik aniqlash |
| `ovoz add tr` / `ovoz remove tr` | Til qo'shish / olib tashlash |
| `ovoz transcribe audio.mp3` | Fayldan matn |
| `ovoz terms add Kubernetes` | Texnik atama qo'shish (birinchi 64 tasi ishlatiladi) |
| `ovoz fix "open kod" OpenCode` | Doim noto'g'ri chiqadigan so'zni to'g'rilash, qo'shimchalari bilan. `ovoz fix "open kod" ""` bekor qiladi |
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

The plugin (this folder in `plugins` of `opencode.jsonc`, OpenCode v2.6+) keeps `ovoz serve` running while OpenCode's background server does. It answers the same local API as Hex, so OpenCode Desktop v2's own microphone button can use it. In the terminal, `/voice` or `Ctrl+X V` starts, `Enter` finishes, `Esc` cancels, `/voice-lang` switches the language; the text is written at the cursor and never sent. It listens on 127.0.0.1 only, needs a random token for every call, and never displaces a running Hex.

Tests: `cargo test --release`, `node --test plugin/daemon.test.js plugin/voice.test.js`, and `scripts/test_api.py` for the server with fake recorders.

## Litsenziya / License

GPL-3.0-or-later. [Credits](NOTICE.md).
