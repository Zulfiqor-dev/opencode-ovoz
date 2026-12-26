# opencode-ovoz

Offline voice typing for OpenCode: speak, and the text is written into the prompt. Your voice never leaves the device; the network is used only to download the models once. Uzbek, Russian, English and more: 75 languages.

**[O'zbekcha](README.uz.md)** · **[Download](https://github.com/Zulfiqor-dev/opencode-ovoz/releases)** · Status: beta

| Where | Status |
|---|---|
| Windows 11: OpenCode Desktop and terminal | tested |
| Android: Proot Ubuntu inside Termux | tested |
| Linux: terminal | automatic tests pass, not tried with a real microphone |
| Android: Termux itself (no Ubuntu) | builds, untested |

OpenCode **v2.6 or later** is needed (`opencode --version`).

## Installing with an AI agent

Copy this to OpenCode, Claude Code or another agent that can run commands on your computer:

```text
Install opencode-ovoz (offline voice typing for OpenCode) on this computer.
Read https://raw.githubusercontent.com/Zulfiqor-dev/opencode-ovoz/main/INSTALL-AI.md and follow it step by step.
Ask me which languages I speak. Back up my OpenCode settings before changing them,
and ask before anything that needs administrator rights.
```

It follows [INSTALL-AI.md](INSTALL-AI.md). To do it yourself, read on.

## Installing

### Windows

1. Download `opencode-ovoz-windows-x64.zip` and extract it to a permanent place, such as `C:\opencode-ovoz`. Keep the folder: OpenCode loads the plugin from it.
2. Double-click `install.cmd`. It asks for your languages and downloads their models (30-38 MB for each set of languages). The program is not signed, so Windows may warn about it.
3. Add the `"plugins"` line it prints to the [OpenCode settings](#connecting-to-opencode).

### Linux

Ubuntu 22.04 or later (glibc 2.34+):

```bash
sudo apt install ffmpeg curl pulseaudio-utils
tar xzf opencode-ovoz-linux-x64.tar.gz -C ~
~/opencode-ovoz/install.sh
~/.local/bin/ovoz setup
```

### Android: Termux + Proot Ubuntu

1. Install the **Termux** and **Termux:API** apps from F-Droid. Allow Termux:API to use the microphone and lift its battery restriction.
2. In Termux: `pkg install termux-api`, then `termux-setup-storage`.
3. Download `opencode-ovoz-linux-arm64.tar.gz` to the phone's Download folder. Enter Ubuntu with `proot-distro login ubuntu`, then:

```bash
apt install ffmpeg curl
tar xzf /sdcard/Download/opencode-ovoz-linux-arm64.tar.gz -C ~
~/opencode-ovoz/install.sh
~/.local/bin/ovoz setup
```

The microphone takes longer to open here: speak after **SPEAK NOW** appears. The text comes after you stop, not live. Keep the screen on while recording.

## Connecting to OpenCode

In `~/.config/opencode/opencode.jsonc` (Windows: `C:\Users\NAME\.config\opencode\opencode.jsonc`) write the full path of the folder, with `/` on Windows too:

```jsonc
{ "plugins": ["C:/opencode-ovoz"] }
```

If that file or an `opencode.json` is already there, don't create another: add only the `"plugins"` line to it. Then run `opencode service restart`, or restart the computer.

## Using it

**Desktop:** the microphone button in the message field, or `Ctrl+Shift+M`.

**Terminal:**

| Key | What it does |
|---|---|
| `/voice`, or `Ctrl+X` then `V` | Starts recording |
| `Enter` | Finishes and writes the text at the cursor |
| `Esc` | Cancels |
| `/voice-lang` | Switches the language |

The text is never sent by itself. For another key, in `~/.config/opencode/cli.json`: `{ "plugins": [{ "package": "C:/opencode-ovoz", "options": { "key": "f9" } }] }`.

## Commands

If `ovoz` is not found: `~/.local/bin/ovoz` on Linux, `%LOCALAPPDATA%\opencode-ovoz\bin\ovoz.exe` on Windows.

| Command | What it does |
|---|---|
| `ovoz doctor --mic` | Checks that everything is in place |
| `ovoz listen` | Try it without OpenCode: speak, press Enter, get the text |
| `ovoz setup` | Choose the languages again |
| `ovoz lang ru` / `ovoz lang auto` | Switch the language / detect it |
| `ovoz add tr` / `ovoz remove tr` | Add / remove a language |
| `ovoz transcribe audio.mp3` | Text from a file |
| `ovoz terms add Kubernetes` | Add a technical term (the first 64 are used) |
| `ovoz fix "open kod" OpenCode` | Correct a word that always comes out wrong. `ovoz fix "open kod" ""` undoes it |

## Good to know

- **Privacy:** neither the text nor the sound is kept, and there is no log. On Android the recording goes to a temporary file, which is deleted once the text is ready. The server listens on this device only (127.0.0.1) and needs a random token.
- The microphone is on only while recording. The server stays ready with OpenCode's background service, even with the window closed.
- One recording is recognized in one language. When detection is unsure, the first language you chose is used.
- A recording can last 5 minutes. To change that: `max_seconds` in `~/.config/opencode-ovoz/config.json` (Windows: `%APPDATA%\opencode-ovoz`).
- While [Hex](https://github.com/anomalyco/hex) is running the `ovoz` server doesn't start: OpenCode can see only one of them.

## Removing it

Take the path out of `"plugins"` in the OpenCode settings, run `opencode service restart`, then delete the extracted folder and these: `~/.local/bin/ovoz`, `~/.local/share/opencode-ovoz`, `~/.config/opencode-ovoz` on Linux; `%LOCALAPPDATA%\opencode-ovoz`, `%APPDATA%\opencode-ovoz` on Windows.

## Building

Rust 1.85+ is needed, and nothing is downloaded: `./install.sh`. Tests: `cargo test --release`, `node --test plugin/daemon.test.js plugin/voice.test.js`, `scripts/test_api.py` (Linux).

## License

GPL-3.0-or-later. Speech recognition: [TinyASR](https://github.com/dkaraush/tinyasr). [Credits](NOTICE.md). Not made or endorsed by OpenCode, Hex or Telegram.
