/** @jsxImportSource @opentui/solid */
// The terminal part: /voice (ctrl+x v) records, enter stops and writes at the cursor, /voice-lang switches the language.
// The text is only written into the prompt, never sent.
import { Plugin } from "@opencode/plugin/tui"
import { InputRenderable, type EditBufferRenderable } from "@opentui/core"
import { createSignal, Show } from "solid-js"
import { keepRunning } from "./daemon.js"
import { connect, createVoice, spaced, tail } from "./voice.js"

const WORDS = {
  uz: {
    voice: "Ovoz bilan yozish: boshlash / to'xtatish",
    lang: "Ovozli yozish tili",
    cancel: "Ovozli yozuvni bekor qilish",
    starting: "mikrofon ochilmoqda…",
    wait: "Kuting, mikrofon ochilmoqda…",
    speak: "GAPIRING",
    writing: "matn yozilmoqda…",
    stop: "Yozuvni to'xtatib, matnni yozish",
    hint: "tugatish: enter, bekor: esc",
    silence: "Nutq eshitilmadi",
    noServer: "ovoz serveri ishga tushmadi. Terminalda tekshiring: ovoz doctor",
    noEditor: "Matn tayyor. Xabar maydoniga o'ting, u o'sha yerga yoziladi",
    notOurs: "Tilni faqat ovoz serverida almashtirish mumkin, hozir Hex ishlayapti",
    auto: "Avtomatik aniqlash",
    now: "Til",
  },
  en: {
    voice: "Voice typing: start / stop",
    lang: "Voice typing language",
    cancel: "Cancel the voice recording",
    starting: "opening the microphone…",
    wait: "Wait, the microphone is opening…",
    speak: "SPEAK NOW",
    writing: "writing…",
    stop: "Stop recording and write the text",
    hint: "done: enter, cancel: esc",
    silence: "No speech heard",
    noServer: "The ovoz server didn't start. Check in a terminal: ovoz doctor",
    noEditor: "The text is ready. Go to the message field and it will be written there",
    notOurs: "Only the ovoz server can switch languages, and Hex is running now",
    auto: "Detect automatically",
    now: "Language",
  },
}

// The key with V on it: consoles report the letter of the layout in use, here Russian or Uzbek Cyrillic.
const LEADER_V = "<leader>v,<leader>м"
// Below this many columns (a phone) the line under the prompt has little or no room for us.
const NARROW = 80
// Opening the microphone takes this long through Termux:API, and what is said meanwhile is lost.
const SLOW = 700

type Status = { ui?: string; auto: boolean; language: string; languages: { code: string; name: string }[] }

export default Plugin.define({
  id: "opencode-ovoz.tui",
  setup(context) {
    const [ui, setUi] = createSignal<"uz" | "en">("en")
    const [state, setState] = createSignal("idle")
    const [words, setWords] = createSignal("")
    const [seconds, setSeconds] = createSignal(0)
    const t = () => WORDS[ui()]
    // OpenCode's own "keybinds" setting takes only its own commands, so the key is an option of the plugin
    const key = typeof context.options.key === "string" && context.options.key ? context.options.key : LEADER_V
    const toast = (message: string, variant: "info" | "warning" | "error" = "warning", duration = 5000) =>
      context.ui.toast.show({ message, variant, duration })

    // The server part of the plugin keeps the server running where OpenCode's own server is. When that is another
    // computer, or it isn't up yet, one is started here, on the first use.
    let stopServer: (() => void) | undefined
    const api = connect({ ensure: () => (stopServer ??= keepRunning({ log: () => {} })) })

    const readUi = async () => {
      const e = await api.server()
      if (!e) return
      const s: Status | undefined = await api.call(e, "GET", "/ovoz/status").catch(() => undefined)
      if (s) setUi(s.ui === "uz" ? "uz" : "en")
      return s && { e, s }
    }

    // --- writing at the cursor
    let was: EditBufferRenderable | undefined
    let waiting: ReturnType<typeof setInterval> | undefined
    /** The message field with the cursor in it. A dialog's search line is not one. */
    const focused = () => {
      const editor = context.renderer.currentFocusedEditor
      return editor && !editor.isDestroyed && !(editor instanceof InputRenderable) ? editor : undefined
    }
    const put = (editor: EditBufferRenderable, text: string) => {
      const all = editor.plainText
      const at = editor.editBuffer.cellOffsetToStringIndex(editor.cursorOffset)
      editor.insertText(editor.hasSelection() ? text : spaced(text, all.slice(0, at), all.slice(at)))
    }
    const write = (text: string) => {
      clearInterval(waiting)
      const editor = focused() ?? (was && !was.isDestroyed ? was : undefined)
      if (editor) return put(editor, text)
      toast(t().noEditor, "info")
      waiting = setInterval(() => {
        const editor = focused()
        if (!editor) return
        clearInterval(waiting)
        put(editor, text)
      }, 150)
    }

    // --- recording
    let clock: ReturnType<typeof setInterval> | undefined
    let asked = 0
    let told = false // "speak now" was shown: it must not stay up while the next microphone is opening
    const narrow = () => context.renderer.width < NARROW
    const voice = createVoice({
      api,
      onState(s: string) {
        clearInterval(clock)
        setState(s)
        if (s === "starting") {
          asked = Date.now()
          if (narrow() || told) toast(t().wait, "info")
        }
        if (s === "writing" && told) toast(t().writing, "info", 1500)
        if (s !== "recording") return
        told = narrow() || Date.now() - asked > SLOW
        if (told) toast(`● ${t().speak}  (${t().hint})`, "info", 3000)
        setWords("")
        setSeconds(0)
        const since = Date.now()
        clock = setInterval(() => setSeconds(Math.floor((Date.now() - since) / 1000)), 250)
      },
      onWords: setWords,
      onText: write,
      onError(e: unknown) {
        if (e === "silence") return toast(t().silence)
        if (e === "no-server") return toast(t().noServer, "error")
        toast(e instanceof Error ? e.message : String(e), "error")
      },
    })
    const toggle = () => {
      if (voice.state() === "idle") {
        was = focused()
        void readUi()
      }
      void voice.toggle()
    }

    const chooseLanguage = async () => {
      const got = await readUi()
      if (!got) return toast((await api.server()) ? t().notOurs : t().noServer, "error")
      const { e, s } = got
      const options = [
        ...(s.languages.length > 1 ? [{ title: t().auto, value: "auto" }] : []),
        ...s.languages.map((l) => ({ title: l.name, value: l.code, description: l.code })),
      ]
      const language = await context.ui.dialog.select({ title: t().lang, options, current: s.auto ? "auto" : s.language })
      if (language === undefined) return
      try {
        await api.call(e, "POST", "/ovoz/language", { body: { language } })
        toast(`${t().now}: ${options.find((o) => o.value === language)?.title}`, "info")
      } catch (error) {
        toast(error instanceof Error ? error.message : String(error), "error")
      }
    }

    context.keymap.layer(() => ({
      mode: "global",
      commands: [
        { id: "ovoz.voice", title: t().voice, group: "Voice", bind: key, palette: true, slash: { name: "voice" }, run: () => toggle() },
        { id: "ovoz.language", title: t().lang, group: "Voice", palette: true, slash: { name: "voice-lang" }, run: () => void chooseLanguage() },
      ],
    }))
    /** Enter also picks from the lists that "/" and "@" open: those keep it. */
    const picking = () => {
      const editor = focused()
      if (!editor) return false
      const before = editor.plainText.slice(0, editor.editBuffer.cellOffsetToStringIndex(editor.cursorOffset))
      return /(^\/|(^|\s)@)\S*$/.test(before)
    }
    // while recording, enter and escape are ours, before they send the prompt or interrupt the model
    context.keymap.layer(() => ({
      priority: 50,
      enabled: () => state() === "starting" || state() === "recording",
      commands: [
        { bind: "return", title: t().stop, group: "Voice", run: () => (picking() ? false : void voice.toggle()) },
        { bind: "escape", title: t().cancel, group: "Voice", run: () => void voice.cancel() },
      ],
    }))

    const time = () => `${Math.floor(seconds() / 60)}:${String(seconds() % 60).padStart(2, "0")}`
    const line = () => {
      if (state() === "starting") return t().starting
      if (state() === "writing") return t().writing
      if (narrow() && !words()) return `${t().speak} ${time()}`
      return `${time()} ${words() ? tail(words(), Math.max(10, Math.min(60, Math.floor(context.renderer.width / 3)))) : `${t().speak} (${t().hint})`}`
    }
    context.ui.slot({
      append: "prompt.footer.status",
      render: () => (
        <Show when={state() !== "idle"}>
          <box flexDirection="row" gap={1} flexShrink={0}>
            <text fg={state() === "recording" ? context.theme.text.feedback.error.base : context.theme.text.muted}>●</text>
            <text fg={context.theme.text.muted} wrapMode="none">
              {line()}
            </text>
          </box>
        </Show>
      ),
    })

    return async () => {
      clearInterval(clock)
      clearInterval(waiting)
      await voice.cancel()
      stopServer?.()
    }
  },
})
