# Installing opencode-ovoz: instructions for an AI agent

You are installing [opencode-ovoz](https://github.com/Zulfiqor-dev/opencode-ovoz), offline voice typing for OpenCode, on the user's computer. Follow the steps in order. Talk to the user in their language.

## Rules

- Ask before anything that needs administrator rights or `sudo`, and before replacing a file or folder you didn't create.
- Never overwrite the OpenCode settings: back them up, then change only `plugins`. They may hold API keys, so don't show their contents.
- Don't install or upgrade OpenCode itself without asking.
- If a step fails, show the error and stop. Don't work around antivirus or system warnings.

## 1. Check and ask

- `opencode --version` must be **2.6 or later**. If it is older or missing, tell the user and ask what to do. On Windows, OpenCode Desktop may be installed without the `opencode` command, or next to an older separate copy of it: ask which one the user uses, and its version.
- Ask which languages the user speaks, for example `uz,ru,en`. The first is the main one. Each set of models is a 30-38 MB download.

Pick the package:

| System | Package |
|---|---|
| Windows x64 | `opencode-ovoz-windows-x64.zip` |
| Linux x86_64, glibc 2.34+ | `opencode-ovoz-linux-x64.tar.gz` |
| Linux aarch64, also Proot Ubuntu inside Termux | `opencode-ovoz-linux-arm64.tar.gz` |
| Termux itself, no Ubuntu (untested) | `opencode-ovoz-termux-arm64.tar.gz` |

macOS has no package yet: tell the user and stop.

## 2. Download and verify

The releases are betas, so `releases/latest` does not work. Take the first entry of `https://api.github.com/repos/Zulfiqor-dev/opencode-ovoz/releases`, and download the package and `SHA256SUMS` from its `assets` into a new temporary folder. The package's SHA-256 must equal its line in `SHA256SUMS`. If it doesn't, stop.

## 3. Install

The archive holds one folder, `opencode-ovoz`. OpenCode loads the plugin from it, so it must stay where you extract it: use the user's home folder. If `opencode-ovoz` is already there, look inside: when it is an earlier copy of this program, extract over it; otherwise ask.

In `setup`, give `--auto` only when there are several languages. Add `--ui uz` for messages in Uzbek, `--ui en` for English.

**Windows** (PowerShell, `$zip` is the downloaded file):

```powershell
Expand-Archive -LiteralPath $zip -DestinationPath $HOME -Force
cmd /c "`"$HOME\opencode-ovoz\install.cmd`" < nul"
& "$env:LOCALAPPDATA\opencode-ovoz\bin\ovoz.exe" setup --langs uz,ru,en --auto --ui en
& "$env:LOCALAPPDATA\opencode-ovoz\bin\ovoz.exe" doctor
```

`install.cmd` asks for the languages when it can; without a keyboard it goes on and shows `FAIL` for the languages and models. That is expected: the next line sets them.

**Linux** needs `curl`, `ffmpeg` and a recorder (`parecord`, `pw-record` or `arecord`). On Ubuntu: `sudo apt install curl ffmpeg pulseaudio-utils`.

```bash
tar xzf "$package" -C ~
~/opencode-ovoz/install.sh
~/.local/bin/ovoz setup --langs uz,ru,en --auto --ui en
~/.local/bin/ovoz doctor
```

**Proot Ubuntu inside Termux:** the same, with `apt install curl ffmpeg` and no other recorder. The microphone works through Termux:API. If `/data/data/com.termux/files/usr/bin/termux-microphone-record` is missing, the user has to install the **Termux:API** app from F-Droid, allow it the microphone in the Android settings, and run `pkg install termux-api` in Termux, outside Ubuntu.

**Termux itself:** `pkg install ffmpeg termux-api` and the same app. The program is then `ovoz`, without `~/.local/bin/`.

`doctor` may say that the server isn't running: OpenCode starts it later. After `setup`, a line marked `FAIL` has to be fixed before you go on.

## 4. Connect to OpenCode

The settings are in `~/.config/opencode/`, on Windows `%USERPROFILE%\.config\opencode\`. Use the file that is there, `opencode.jsonc` or `opencode.json`. Create `opencode.jsonc` only when there is neither.

1. Copy the file to a backup next to it.
2. Add the full path of the extracted folder to the top-level `plugins` array, with `/` on Windows too, for example `"C:/Users/NAME/opencode-ovoz"`. Keep the other plugins, settings and comments. Don't add it twice.
3. Check that the file still parses.

A new file is just:

```jsonc
{ "plugins": ["/home/NAME/opencode-ovoz"] }
```

## 5. Finish

OpenCode has to be restarted. If you are running inside OpenCode, don't do it yourself, as it would end this session: ask the user to run `opencode service restart` and open OpenCode again, or to restart the computer.

Then tell the user:

- **Terminal:** `/voice` or `Ctrl+X` then `V` starts, `Enter` finishes, `Esc` cancels, `/voice-lang` switches the language.
- **Desktop:** the microphone button, or `Ctrl+Shift+M`.
- The text is written into the prompt and never sent by itself. On Android, speak only after **SPEAK NOW** (**GAPIRING**) appears.
- To test the microphone: `ovoz doctor --mic`. Ask before running it yourself, as it records for a moment.

Say plainly what you did, where the backup is, and what you couldn't check.
