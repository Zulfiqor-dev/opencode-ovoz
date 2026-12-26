# Credits

opencode-ovoz is licensed under GPL-3.0-or-later (see LICENSE).

- **[tinyasr](https://github.com/dkaraush/tinyasr)** by dkaraush, GPL-3.0-or-later. `vendor/tinyasr` is an unmodified copy of commit `39021c5372df3d311c9968583c60331e03ab097b`. The models are not part of this repository or its packages: `ovoz setup` downloads them from the same commit, under the same license. They were trained primarily on [YODAS v3](https://huggingface.co/datasets/espnet/yodas3) (ESPnet, [CC BY 3.0](https://creativecommons.org/licenses/by/3.0/)); the Uzbek model was trained in collaboration with [kotib.ai](https://kotib.ai/).
- **[Silero VAD](https://github.com/snakers4/silero-vad)**, MIT: the speech detector model, downloaded with the others.
- **[opencode-voice-input](https://github.com/timoncool/opencode-voice-input)** by timoncool, GPL-3.0-or-later: showed that a TinyASR server can speak Hex's capture API to OpenCode Desktop. The server here is written anew against the same API.
- **[opencode-vox](https://github.com/kennardy/opencode-vox)** by kennardy, GPL-3.0: the idea of a developer's word list passed to TinyASR.
- **[OpenCode](https://github.com/anomalyco/opencode)**, MIT: its `hex-client` crate defines the calls the server answers.

This project is not made or endorsed by OpenCode, Hex or Telegram.
