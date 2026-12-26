import { spawn } from "node:child_process"
import { existsSync } from "node:fs"
import { homedir } from "node:os"
import { delimiter, isAbsolute, join } from "node:path"

/** The ovoz program: OVOZ_BIN, where the installers put it, or PATH. */
export function findOvoz(env = process.env, platform = process.platform) {
  const win = platform === "win32"
  const name = win ? "ovoz.exe" : "ovoz"
  const places = [
    win ? join(env.LOCALAPPDATA || join(homedir(), "AppData", "Local"), "opencode-ovoz", "bin") : join(homedir(), ".local", "bin"),
    ...(env.PATH || env.Path || "").split(win ? ";" : delimiter).filter((d) => isAbsolute(d)),
  ].map((d) => join(d, name))
  return [env.OVOZ_BIN, ...places].find((p) => p && existsSync(p))
}

/**
 * Starts the server and starts it again when it ends (another OpenCode's server may have been serving, and quit).
 * Returns a function that stops it. The server ends by itself when our end of its stdin closes, so it also goes,
 * and cleans up, when OpenCode crashes.
 */
export function keepRunning({ log, bin = findOvoz(), every = 10_000, env = process.env }) {
  if (!bin) {
    log("the ovoz program is not installed: see the README")
    return () => {}
  }
  let child
  let timer
  let stopped = false
  let said = ""
  const start = () => {
    if (stopped) return
    let words = ""
    let done = false
    const again = (why) => {
      if (done) return
      done = true
      child = undefined
      // the same trouble is told once, not every ten seconds
      if (why && why !== said) log((said = why))
      if (!stopped) {
        timer = setTimeout(start, every)
        timer.unref?.()
      }
    }
    child = spawn(bin, ["serve", "--stdin"], { stdio: ["pipe", "ignore", "pipe"], windowsHide: true, env })
    child.stdin.on("error", () => {})
    child.stderr.on("data", (d) => (words = (words + d).slice(-2000)))
    child.on("error", (e) => again(e.message))
    child.on("close", (code) => again(code ? words.trim() || `ovoz ended with ${code}` : ""))
  }
  start()
  return () => {
    stopped = true
    clearTimeout(timer)
    child?.stdin.end()
  }
}

const SHARED = Symbol.for("opencode-ovoz.server")

/** OpenCode sets the plugin up once for every open folder: they share one server, which goes with the last of them. */
export function shareServer(options, start = keepRunning) {
  const shared = (globalThis[SHARED] ??= { users: 0 })
  if (shared.users++ === 0) shared.stop = start(options)
  let left = false
  return () => {
    if (left) return
    left = true
    if (--shared.users === 0) shared.stop()
  }
}
