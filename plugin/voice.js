// One dictation at a time through the local server (`ovoz serve`, or Hex: they answer the same calls).
import { readFileSync } from "node:fs"
import { homedir } from "node:os"
import { join } from "node:path"

/** Where the server says how to reach it. The same places as in core/src/paths.rs. */
export function endpointFile(env = process.env, platform = process.platform, home = homedir()) {
  const dir =
    env.HEX_APPLICATION_SUPPORT_DIR ||
    (platform === "win32"
      ? join(env.APPDATA || join(home, "AppData", "Roaming"), "hex")
      : platform === "darwin"
        ? join(home, "Library", "Application Support", "hex")
        : join(env.XDG_DATA_HOME || join(home, ".local", "share"), "hex"))
  return join(dir, "local-api.json")
}

const sleep = (ms) => new Promise((r) => setTimeout(r, ms))

export class VoiceError extends Error {}

/** Calls to the server. `ensure` is asked to start one when none answers. */
export function connect({ file = endpointFile(), ensure = () => {}, patience = 10_000 } = {}) {
  const request = async (e, method, path, { owner, body, signal } = {}) => {
    const headers = { authorization: `Bearer ${e.token}` }
    if (owner) headers["x-hex-dictation-token"] = owner
    if (body) headers["content-type"] = "application/json"
    return fetch(`http://127.0.0.1:${e.port}${path}`, { method, headers, body: body && JSON.stringify(body), signal })
  }
  const live = async () => {
    try {
      const e = JSON.parse(readFileSync(file, "utf8"))
      if (!Number.isInteger(e.port) || typeof e.token !== "string") return
      const r = await request(e, "GET", "/capabilities", { signal: AbortSignal.timeout(3000) })
      await r.arrayBuffer()
      return r.ok ? e : undefined
    } catch {
      return
    }
  }
  /** The server that answers now; undefined when there is none and none could be started in time. */
  const server = async () => {
    const until = Date.now() + patience
    let e = await live()
    if (!e) ensure()
    while (!e && Date.now() < until) {
      await sleep(200)
      e = await live()
    }
    return e
  }
  const call = async (e, method, path, options) => {
    const r = await request(e, method, path, options)
    const text = await r.text()
    const said = text ? JSON.parse(text) : undefined
    if (!r.ok) throw Object.assign(new VoiceError(said?.message || `HTTP ${r.status}`), { status: r.status, code: said?.code })
    return said
  }
  return { server, call, request }
}

/** The `data:` objects of a server-sent event stream. */
export async function* events(stream) {
  const decoder = new TextDecoder()
  let rest = ""
  for await (const chunk of stream) {
    rest += decoder.decode(chunk, { stream: true })
    let at
    while ((at = rest.indexOf("\n")) >= 0) {
      const line = rest.slice(0, at)
      rest = rest.slice(at + 1)
      if (line.startsWith("data:")) yield JSON.parse(line.slice(5))
    }
  }
}

/**
 * The recording switch. `onState` gets "idle", "starting", "recording" or "writing"; `onWords` the words so far;
 * `onText` the finished text; `onError` an Error, or "no-server" / "silence".
 * A server that stops hearing from us throws the recording away by itself, so the microphone never stays on.
 */
export function createVoice({ api = connect(), onState, onWords, onText, onError, beat = 2500 }) {
  let state = "idle"
  let now // { e, id, owner, quit, timer }
  let wish // "stop" or "cancel", asked for while the microphone was still opening
  let settled = Promise.resolve()
  const set = (s) => onState((state = s))

  const end = () => {
    clearInterval(now?.timer)
    now?.quit.abort()
    now = undefined
    wish = undefined
    set("idle")
  }
  const path = (d, what) => `/dictations/${d.id}/${what}`

  const follow = async (d) => {
    try {
      const r = await api.request(d.e, "GET", path(d, "partials"), { owner: d.owner, signal: d.quit.signal })
      if (!r.ok || !r.body) return
      for await (const p of events(r.body)) if (now === d) onWords(`${p.stable} ${p.tentative}`.trim())
    } catch {
      // the words so far are a nicety: the text itself comes from finish
    }
  }

  const start = async () => {
    set("starting")
    try {
      const e = await api.server()
      if (!e) {
        end()
        return onError("no-server")
      }
      if (wish) return end()
      const d = await api.call(e, "POST", "/dictations", { body: { source: "OpenCode", partials: true } })
      const mine = (now = { e, id: d.id, owner: d.ownerToken, quit: new AbortController() })
      mine.timer = setInterval(() => {
        api.call(e, "POST", path(mine, "heartbeat"), { owner: mine.owner }).catch((error) => {
          if (now !== mine || state !== "recording") return
          end()
          onError(error)
        })
      }, beat)
      if (wish === "cancel") return await drop()
      set("recording")
      void follow(mine)
      if (wish === "stop") await finish()
    } catch (error) {
      end()
      onError(error)
    }
  }

  const finish = async () => {
    const d = now
    set("writing")
    try {
      const said = await api.call(d.e, "POST", path(d, "finish"), { owner: d.owner })
      if (now !== d) return
      end()
      const text = said.transcript.trim()
      if (text) onText(text)
      else onError("silence")
    } catch (error) {
      if (now !== d) return
      end()
      onError(error)
    }
  }

  const drop = async () => {
    const d = now
    end()
    await api.call(d.e, "POST", path(d, "cancel"), { owner: d.owner }).catch(() => {})
  }

  return {
    state: () => state,
    /** Starts, or stops and writes what was said. */
    toggle() {
      if (state === "idle") return (settled = start())
      if (state === "starting") wish ??= "stop"
      if (state === "recording") return (settled = finish())
      return settled
    },
    /** Throws the recording away. */
    cancel() {
      if (state === "starting") wish = "cancel"
      if (now) return (settled = drop())
      return settled
    },
  }
}

/** What to insert so that the words don't stick to the text around the cursor. */
export function spaced(text, before, after) {
  const left = before && !/[\s([{"'«“‘/@#-]$/.test(before) ? " " : ""
  const right = after && !/^[\s.,!?;:)\]}"'»”’]/.test(after) ? " " : ""
  return left + text + right
}

/** The end of the words so far, for one line. */
export function tail(words, width) {
  const chars = [...words.replace(/\s+/g, " ")]
  return chars.length <= width ? chars.join("") : "…" + chars.slice(chars.length - Math.max(0, width - 1)).join("")
}
