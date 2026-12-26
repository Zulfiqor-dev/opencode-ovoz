# opencode-ovoz

OpenCode uchun oflayn ovozli yozish: gapirasiz, matn xabar maydoniga yoziladi. Ovoz qurilmangizdan tashqariga chiqmaydi, internet faqat modellarni bir marta yuklash uchun kerak. O'zbekcha, ruscha, inglizcha va boshqalar: jami 75 til.

**[English](README.md)** · **[Yuklab olish](https://github.com/Zulfiqor-dev/opencode-ovoz/releases)** · Holati: beta

| Qayerda | Holati |
|---|---|
| Windows 11: OpenCode Desktop va terminal | sinalgan |
| Android: Termux ichida Proot Ubuntu | sinalgan |
| Linux: terminal | avtomatik testlar o'tadi, haqiqiy mikrofonda sinalmagan |
| Android: Termux'ning o'zi (Ubuntu'siz) | yig'iladi, sinalmagan |

OpenCode **v2.6 yoki yangirog'i** kerak (`opencode --version`).

## AI yordamida o'rnatish

Shuni nusxalab, OpenCode, Claude Code yoki kompyuteringizda buyruq bajara oladigan boshqa AI'ga yuboring:

```text
Shu kompyuterga opencode-ovoz ni o'rnat (OpenCode uchun oflayn ovozli yozish).
https://raw.githubusercontent.com/Zulfiqor-dev/opencode-ovoz/main/INSTALL-AI.md ni o'qi va qadamma-qadam bajar.
Qaysi tillarda gapirishimni so'ra. OpenCode sozlamalarini o'zgartirishdan oldin nusxa ol,
administrator ruxsati kerak bo'lgan ishdan oldin mendan so'ra. Men bilan o'zbekcha gaplash.
```

AI [INSTALL-AI.md](INSTALL-AI.md) bo'yicha ishlaydi. O'zingiz o'rnatmoqchi bo'lsangiz, davomini o'qing.

## O'rnatish

### Windows

1. `opencode-ovoz-windows-x64.zip` ni yuklab oling va doimiy turadigan joyga oching, masalan `C:\opencode-ovoz`. Papkani keyin o'chirmang: OpenCode plaginni o'sha yerdan oladi.
2. `install.cmd` ni ikki marta bosing. Tillarni so'raydi va modellarni yuklaydi (har til to'plami 30-38 MB). Dastur imzolanmagan, shuning uchun Windows ogohlantirishi mumkin.
3. Oxirida chiqqan `"plugins"` qatorini [OpenCode sozlamasiga](#opencodega-ulash) qo'shing.

### Linux

Ubuntu 22.04 yoki yangirog'i (glibc 2.34+):

```bash
sudo apt install ffmpeg curl pulseaudio-utils
tar xzf opencode-ovoz-linux-x64.tar.gz -C ~
~/opencode-ovoz/install.sh
~/.local/bin/ovoz setup
```

### Android: Termux + Proot Ubuntu

1. F-Droid'dan **Termux** va **Termux:API** ilovalarini o'rnating. Termux:API'ga mikrofon ruxsatini bering, batareya cheklovini olib tashlang.
2. Termux'da: `pkg install termux-api`, keyin `termux-setup-storage`.
3. `opencode-ovoz-linux-arm64.tar.gz` ni telefonning Download papkasiga yuklab oling. `proot-distro login ubuntu` bilan Ubuntu'ga kirib:

```bash
apt install ffmpeg curl
tar xzf /sdcard/Download/opencode-ovoz-linux-arm64.tar.gz -C ~
~/opencode-ovoz/install.sh
~/.local/bin/ovoz setup
```

Mikrofon sekinroq ochiladi: **GAPIRING** chiqqandan keyin gapiring. Matn gapirayotganda emas, to'xtatgandan keyin chiqadi. Yozayotganda ekranni o'chirmang.

## OpenCode'ga ulash

`~/.config/opencode/opencode.jsonc` faylida (Windows: `C:\Users\ISM\.config\opencode\opencode.jsonc`) papkaning to'liq manzilini yozing, Windows'da ham `/` bilan:

```jsonc
{ "plugins": ["C:/opencode-ovoz"] }
```

Fayl yoki `opencode.json` avvaldan bo'lsa, yangisini yaratmang: shu faylga faqat `"plugins"` qatorini qo'shing. Keyin `opencode service restart` yozing yoki kompyuterni qayta yoqing.

## Ishlatish

**Desktop:** xabar maydonidagi mikrofon tugmasi yoki `Ctrl+Shift+M`.

**Terminal:**

| Tugma | Nima qiladi |
|---|---|
| `/voice` yoki `Ctrl+X`, keyin `V` | Yozishni boshlaydi |
| `Enter` | Tugatadi, matn kursor turgan joyga yoziladi |
| `Esc` | Bekor qiladi |
| `/voice-lang` | Tilni almashtiradi |

Matn o'zi yuborilmaydi. Boshqa tugma kerak bo'lsa, `~/.config/opencode/cli.json` da: `{ "plugins": [{ "package": "C:/opencode-ovoz", "options": { "key": "f9" } }] }`.

## Buyruqlar

`ovoz` topilmasa: Linux'da `~/.local/bin/ovoz`, Windows'da `%LOCALAPPDATA%\opencode-ovoz\bin\ovoz.exe`.

| Buyruq | Nima qiladi |
|---|---|
| `ovoz doctor --mic` | Hammasi joyidaligini tekshiradi |
| `ovoz listen` | OpenCode'siz sinash: gapirasiz, Enter bosasiz, matn chiqadi |
| `ovoz setup` | Tillarni qayta tanlash |
| `ovoz lang ru` / `ovoz lang auto` | Tilni almashtirish / avtomatik aniqlash |
| `ovoz add tr` / `ovoz remove tr` | Til qo'shish / olib tashlash |
| `ovoz transcribe audio.mp3` | Fayldan matn |
| `ovoz terms add Kubernetes` | Texnik atama qo'shish (birinchi 64 tasi ishlatiladi) |
| `ovoz fix "open kod" OpenCode` | Doim noto'g'ri chiqadigan so'zni to'g'rilash. `ovoz fix "open kod" ""` bekor qiladi |

## Bilib qo'ying

- **Maxfiylik:** aytilgan matn va ovoz saqlanmaydi, log yo'q. Android'da yozuv vaqtinchalik faylga tushadi va matn chiqqach o'chiriladi. Server faqat shu qurilmada (127.0.0.1) va tasodifiy kalit bilan ishlaydi.
- Mikrofon faqat yozish paytida yoqiladi. Server esa OpenCode'ning fon xizmati bilan birga, oyna yopilganda ham tayyor turadi.
- Bitta yozuv bitta tilda taniladi: o'zbekcha gap ichidagi ruscha jumla lotin harflarida chiqadi. Avtomatik rejim ikkilansa, birinchi tanlangan tilni oladi.
- Bir yozuv 5 daqiqagacha. O'zgartirish: `~/.config/opencode-ovoz/config.json` (Windows: `%APPDATA%\opencode-ovoz`), `max_seconds`.
- [Hex](https://github.com/anomalyco/hex) ishlab turgan bo'lsa, `ovoz` server ishga tushmaydi: OpenCode ulardan faqat bittasini ko'ra oladi.

## O'chirish

OpenCode sozlamasidan `"plugins"` dagi manzilni olib tashlang, `opencode service restart` yozing, keyin ochilgan papkani va shularni o'chiring: Linux'da `~/.local/bin/ovoz`, `~/.local/share/opencode-ovoz`, `~/.config/opencode-ovoz`; Windows'da `%LOCALAPPDATA%\opencode-ovoz`, `%APPDATA%\opencode-ovoz`.

## Koddan yig'ish

Rust 1.85+ kerak, yig'ish uchun internetdan hech narsa yuklanmaydi: `./install.sh`. Testlar: `cargo test --release`, `node --test plugin/daemon.test.js plugin/voice.test.js`, `scripts/test_api.py` (Linux).

## Litsenziya

GPL-3.0-or-later. Nutqni tanish: [TinyASR](https://github.com/dkaraush/tinyasr). [Kimlarning ishidan foydalanilgan](NOTICE.md). Bu loyiha OpenCode, Hex yoki Telegram'niki emas.
