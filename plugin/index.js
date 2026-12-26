// The server part: keeps `ovoz serve` running while OpenCode does. OpenCode Desktop's own microphone button finds it.
import { Plugin } from "@opencode/plugin"
import { keepRunning } from "./daemon.js"

export default Plugin.define({
  id: "opencode-ovoz",
  setup() {
    return keepRunning({ log: (message) => console.error(`[opencode-ovoz] ${message}`) })
  },
})
