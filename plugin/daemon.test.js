import assert from "node:assert/strict"
import { chmodSync, mkdirSync, mkdtempSync, writeFileSync, readFileSync, existsSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { test } from "node:test"
import { findOvoz, keepRunning, shareServer } from "./daemon.js"

const wait = async (f) => {
  for (let i = 0; i < 200 && !f(); i++) await new Promise((r) => setTimeout(r, 25))
  assert.ok(f())
}
const dir = () => mkdtempSync(join(tmpdir(), "ovoz-"))
const fake = (d, text) => {
  const p = join(d, "ovoz")
  writeFileSync(p, `#!/bin/sh\n${text}\n`)
  chmodSync(p, 0o755)
  return p
}
const lines = (f) => (existsSync(f) ? readFileSync(f, "utf8").trim().split("\n").length : 0)

test("finds the program", () => {
  const d = dir()
  const p = fake(d, "")
  assert.equal(findOvoz({ OVOZ_BIN: p }), p)
  assert.equal(findOvoz({ PATH: d }, "linux"), p)
  mkdirSync(join(d, "opencode-ovoz", "bin"), { recursive: true })
  const exe = join(d, "opencode-ovoz", "bin", "ovoz.exe")
  writeFileSync(exe, "")
  assert.equal(findOvoz({ LOCALAPPDATA: d }, "win32"), exe)
})

test("a missing program is told, not thrown", () => {
  const said = []
  keepRunning({ log: (m) => said.push(m), bin: undefined, env: {} })()
  assert.equal(said.length <= 1, true)
})

test("several folders share one server", () => {
  const did = []
  const start = () => (did.push("start"), () => did.push("stop"))
  const [a, b] = [shareServer({}, start), shareServer({}, start)]
  a()
  a()
  assert.deepEqual(did, ["start"])
  b()
  assert.deepEqual(did, ["start", "stop"])
  shareServer({}, start)()
  assert.equal(did.length, 4)
})

const unix = { skip: process.platform === "win32" }

test("closing stdin ends the server", unix, async () => {
  const d = dir()
  const stop = keepRunning({ log: () => {}, bin: fake(d, `echo x >> ${d}/up; cat >/dev/null; echo x >> ${d}/down`), every: 20 })
  await wait(() => lines(`${d}/up`) === 1)
  stop()
  await wait(() => lines(`${d}/down`) === 1)
  await new Promise((r) => setTimeout(r, 100))
  assert.equal(lines(`${d}/up`), 1)
})

test("starts again, and tells the same trouble once", unix, async () => {
  const d = dir()
  const said = []
  const stop = keepRunning({ log: (m) => said.push(m), bin: fake(d, `echo x >> ${d}/up; echo Hex >&2; exit 1`), every: 20 })
  await wait(() => lines(`${d}/up`) >= 3)
  stop()
  assert.deepEqual(said, ["Hex"])
})
