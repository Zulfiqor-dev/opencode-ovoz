import assert from "node:assert/strict"
import { mkdtempSync, writeFileSync } from "node:fs"
import { createServer } from "node:http"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { test } from "node:test"
import { connect, createVoice, endpointFile, events, spaced, tail } from "./voice.js"

/** A server that answers like `ovoz serve`, and a voice that talks to it. */
async function setup(t, { transcript = "salom dunyo", slow = 0, start = 200, beatStatus = 204, beat = 20 } = {}) {
  const calls = []
  const http = createServer(async (q, r) => {
    const what = `${q.method} ${q.url}`
    calls.push(what)
    const say = (status, body) => r.writeHead(status).end(body && JSON.stringify(body))
    if (q.headers.authorization !== "Bearer secret") return say(401, { message: "token" })
    if (what === "GET /capabilities") return say(200, {})
    if (what === "POST /dictations") {
      await new Promise((r) => setTimeout(r, slow))
      return start === 200 ? say(200, { id: 7, ownerToken: "me" }) : say(start, { code: "microphone-unavailable", message: "mikrofon band" })
    }
    if (q.headers["x-hex-dictation-token"] !== "me") return say(404, {})
    if (q.url.endsWith("/partials")) {
      r.writeHead(200, { "content-type": "text/event-stream" })
      r.write('data: {"stable":"salom","tent')
      setTimeout(() => r.write('ative":"dun"}\n\n: \n\n'), 5)
      return
    }
    if (q.url.endsWith("/heartbeat")) return beatStatus === 204 ? say(204) : say(beatStatus, { message: "no such dictation" })
    if (q.url.endsWith("/finish")) return say(200, { transcript })
    if (q.url.endsWith("/cancel")) return say(204)
    say(404, {})
  })
  await new Promise((r) => http.listen(0, "127.0.0.1", r))
  t.after(() => (http.closeAllConnections(), http.close()))
  const file = join(mkdtempSync(join(tmpdir(), "ovoz-")), "local-api.json")
  writeFileSync(file, JSON.stringify({ port: http.address().port, token: "secret" }))
  const seen = { states: [], words: [], texts: [], errors: [] }
  const voice = createVoice({
    api: connect({ file, patience: 300 }),
    beat,
    onState: (s) => seen.states.push(s),
    onWords: (w) => seen.words.push(w),
    onText: (x) => seen.texts.push(x),
    onError: (e) => seen.errors.push(e instanceof Error ? e.message : e),
  })
  t.after(() => voice.cancel())
  return { voice, seen, calls, count: (end) => calls.filter((c) => c.endsWith(end)).length }
}
const wait = async (f) => {
  for (let i = 0; i < 200 && !f(); i++) await new Promise((r) => setTimeout(r, 10))
  assert.ok(f())
}

test("records, shows the words, writes the text", async (t) => {
  const { voice, seen, count } = await setup(t)
  await voice.toggle()
  assert.equal(voice.state(), "recording")
  await wait(() => seen.words.length && count("/heartbeat") > 1)
  assert.equal(seen.words[0], "salom dun")
  await voice.toggle()
  assert.deepEqual([seen.texts, seen.errors], [["salom dunyo"], []])
  assert.deepEqual(seen.states, ["starting", "recording", "writing", "idle"])
  const beats = count("/heartbeat")
  await new Promise((r) => setTimeout(r, 80))
  assert.equal(count("/heartbeat"), beats)
})

test("cancelling writes nothing", async (t) => {
  const { voice, seen, count } = await setup(t)
  await voice.toggle()
  await voice.cancel()
  assert.deepEqual([seen.texts, seen.errors, voice.state(), count("/cancel"), count("/finish")], [[], [], "idle", 1, 0])
})

test("cancelled or stopped while the microphone opens", async (t) => {
  const a = await setup(t, { slow: 60 })
  const going = a.voice.toggle()
  await wait(() => a.count("/dictations") === 1)
  a.voice.cancel()
  await going
  assert.deepEqual([a.count("/cancel"), a.voice.state(), a.seen.texts], [1, "idle", []])

  const b = await setup(t, { slow: 60 })
  const other = b.voice.toggle()
  await wait(() => b.count("/dictations") === 1)
  b.voice.toggle()
  await other
  assert.deepEqual([b.seen.texts, b.voice.state()], [["salom dunyo"], "idle"])
})

test("troubles are told and leave it ready", async (t) => {
  const busy = await setup(t, { start: 503 })
  await busy.voice.toggle()
  assert.deepEqual([busy.seen.errors, busy.voice.state()], [["mikrofon band"], "idle"])

  const silent = await setup(t, { transcript: " " })
  await silent.voice.toggle()
  await silent.voice.toggle()
  assert.deepEqual([silent.seen.texts, silent.seen.errors], [[], ["silence"]])

  const lost = await setup(t, { beatStatus: 404 })
  await lost.voice.toggle()
  await wait(() => lost.voice.state() === "idle")
  assert.deepEqual(lost.seen.errors, ["no such dictation"])
})

test("asks for a server once when none answers", async () => {
  let asked = 0
  const errors = []
  const api = connect({ file: join(tmpdir(), "ovoz-none", "local-api.json"), patience: 250, ensure: () => asked++ })
  await createVoice({ api, onState() {}, onWords() {}, onText() {}, onError: (e) => errors.push(e) }).toggle()
  assert.deepEqual([asked, errors], [1, ["no-server"]])
})

test("letters split between chunks survive", async () => {
  const bytes = new TextEncoder().encode('data: {"stable":"ўзбек"}\n\n')
  const got = []
  for await (const e of events((async function* () { for (const b of bytes) yield Uint8Array.of(b) })())) got.push(e.stable)
  assert.deepEqual(got, ["ўзбек"])
})

test("spaces around the inserted words", () => {
  assert.equal(spaced("b", "", ""), "b")
  assert.equal(spaced("b", "a", "c"), " b ")
  assert.equal(spaced("b", "a ", " c"), "b")
  assert.equal(spaced("b", "(", ")"), "b")
  assert.equal(spaced("b", "a", ", c"), " b")
})

test("the newest words on one line", () => {
  assert.equal(tail("a b", 5), "a b")
  assert.equal(tail("bir ikki\nuch", 5), "… uch")
})

test("the endpoint file", () => {
  assert.equal(endpointFile({ HEX_APPLICATION_SUPPORT_DIR: "x" }, "linux", "h"), join("x", "local-api.json"))
  assert.equal(endpointFile({ APPDATA: "r" }, "win32", "h"), join("r", "hex", "local-api.json"))
  assert.equal(endpointFile({}, "linux", "h"), join("h", ".local", "share", "hex", "local-api.json"))
})
