#!/usr/bin/env python3
"""End-to-end test of `ovoz serve` with fake recorders, speaking the API as OpenCode Desktop's hex-client does.
usage: test_api.py <ovoz binary> <folder with .gz models> <speech.wav: 16 kHz mono PCM16, English>
Unix only; needs ffmpeg for the Termux part."""
import http.client, json, os, signal, stat, subprocess, sys, tempfile, threading, time

ovoz, models, speech = map(os.path.abspath, sys.argv[1:4])
tmp = tempfile.mkdtemp(prefix="ovoz-test-")
fake = os.path.join(tmp, "bin")
os.makedirs(fake)

def program(name, text):
    p = os.path.join(fake, name)
    with open(p, "w") as f:
        f.write(text)
    os.chmod(p, 0o755)

# plays the speech at its real speed, then silence for ever
program("parecord", f"""#!{sys.executable} -I
import sys, time
d = open({speech!r}, "rb").read()[78:]
if len(d) % 2: d = d[1:]
open({tmp!r} + "/pid", "w").write(str(__import__("os").getpid()))
i = 0
while True:
    sys.stdout.buffer.write((d[i:i+3200] + bytes(3200))[:3200]); sys.stdout.buffer.flush()
    i += 3200; time.sleep(0.1)
""")
env = {**os.environ, "OVOZ_HOME": tmp + "/home", "OVOZ_MODELS_FROM": models, "HEX_APPLICATION_SUPPORT_DIR": tmp + "/hex", "PATH": fake + ":" + os.environ["PATH"], "LANG": "en"}
endpoint = tmp + "/hex/local-api.json"
failed = 0

def check(what, ok, extra=""):
    global failed
    failed += not ok
    print("ok  " if ok else "FAIL", what, extra)

def run(*a):
    return subprocess.run([ovoz, *a], env=env, capture_output=True, text=True, stdin=subprocess.DEVNULL)

class Server:
    def __init__(self):
        self.p = subprocess.Popen([ovoz, "serve"], env=env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
        self.line = self.p.stdout.readline()
        self.e = json.load(open(endpoint))
        self.c = http.client.HTTPConnection("127.0.0.1", self.e["port"], timeout=130)

    def call(self, method, path, owner=None, body=None, token=None):
        h = {"Authorization": "Bearer " + (token or self.e["token"])}
        if owner:
            h["x-hex-dictation-token"] = owner
        self.c.request(method, path, body=json.dumps(body) if isinstance(body, dict) else body or b"", headers=h)
        r = self.c.getresponse()
        t = r.read()
        return r.status, json.loads(t) if t else None

    def dictate(self, seconds, partials=None):
        s, d = self.call("POST", "/dictations", body={"source": "OpenCode", "partials": True})
        assert s == 200, (s, d)
        if partials is not None:
            threading.Thread(target=self.follow, args=(d, partials), daemon=True).start()
        end = time.time() + seconds
        while time.time() < end:
            time.sleep(min(2.5, max(0, end - time.time())))
            assert self.call("POST", f"/dictations/{d['id']}/heartbeat", d["ownerToken"])[0] == 204
        return d

    def follow(self, d, out):
        c = http.client.HTTPConnection("127.0.0.1", self.e["port"], timeout=60)
        c.request("GET", f"/dictations/{d['id']}/partials", headers={"Authorization": "Bearer " + self.e["token"], "x-hex-dictation-token": d["ownerToken"]})
        for l in c.getresponse():
            if l.startswith(b"data:"):
                out.append(json.loads(l[5:]))
        out.append("closed")

def gone(pid):
    try:
        os.kill(pid, 0)
        return open(f"/proc/{pid}/stat").read().split()[2] == "Z"
    except (OSError, FileNotFoundError):
        return True

check("setup without a terminal", run("setup", "--langs", "uz,ru,en", "--auto").returncode == 0)
s = Server()
check("endpoint is private", stat.S_IMODE(os.stat(endpoint).st_mode) == 0o600)
check("wrong token refused", s.call("GET", "/capabilities", token="x" * 64)[0] == 401)
s.c.close()
check("capabilities", s.call("GET", "/capabilities") == (200, {"serviceCapture": True, "dictationPartials": True}))
check("second server steps back", run("serve").returncode == 0 and json.load(open(endpoint)) == s.e)

seen = []
d = s.dictate(11.5, seen)
pid = int(open(tmp + "/pid").read())
check("busy while recording", s.call("POST", "/dictations", body={})[0] == 409)
check("only the owner finishes", s.call("POST", f"/dictations/{d['id']}/finish", "wrong")[0] == 404)
t = time.time()
st, r = s.call("POST", f"/dictations/{d['id']}/finish", d["ownerToken"])
took = time.time() - t
check("transcript", st == 200 and "what your country can do for you" in r["transcript"] and r["language"] == "en", f"{took:.2f}s {r}")
time.sleep(0.2)
words = [p for p in seen if p != "closed"]
check("live words", len(words) > 5 and "country" in words[-1]["stable"] + words[-1]["tentative"], f"{len(words)} updates")
check("live words end", seen[-1] == "closed")
check("recorder stopped", gone(pid))

d = s.dictate(1)
pid = int(open(tmp + "/pid").read())
check("cancel", s.call("POST", f"/dictations/{d['id']}/cancel", d["ownerToken"])[0] == 204 and gone(pid))
check("finish after cancel", s.call("POST", f"/dictations/{d['id']}/finish", d["ownerToken"])[0] == 404)

d = s.dictate(0.5)
pid = int(open(tmp + "/pid").read())
time.sleep(11.5)
check("a forgotten recording ends", gone(pid) and s.call("POST", f"/dictations/{d['id']}/heartbeat", d["ownerToken"])[0] == 404)

check("switch language", s.call("POST", "/ovoz/language", body={"language": "ru"})[1]["language"] == "ru" and '"auto": false' in open(tmp + "/home/config.json").read())
check("interface language", s.call("GET", "/ovoz/status")[1]["ui"] == "en")
check("bad language", s.call("POST", "/ovoz/language", body={"language": "fr"})[0] == 400)
run("lang", "auto")
check("settings reach the server", s.call("GET", "/ovoz/status")[1]["auto"] is True)
st, r = s.call("POST", "/transcriptions?model=tinyasr", body=open(speech, "rb").read())
check("transcribes a WAV", st == 200 and "country" in r["transcript"])
check("bad WAV", s.call("POST", "/transcriptions", body=b"RIFFxxxxWAVE")[0] == 400)

d = s.dictate(0.5)
pid = int(open(tmp + "/pid").read())
s.p.send_signal(signal.SIGTERM)
check("stops cleanly", s.p.wait(10) == 0 and not os.path.exists(endpoint) and gone(pid))

# a killed server leaves its file; the next one replaces it
s = Server(); s.p.kill(); s.p.wait()
check("stale file replaced", os.path.exists(endpoint) and (s := Server()).call("GET", "/capabilities")[0] == 200)
s.p.terminate(); s.p.wait()

# two that start at the same moment: one stays, and it is the one in the file
two = [subprocess.Popen([ovoz, "serve"], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL) for _ in range(2)]
time.sleep(3)
up = [p for p in two if p.poll() is None]
check("one server of two stays", len(up) == 1 and json.load(open(endpoint))["pid"] == up[0].pid)
for p in two: p.terminate()
for p in two: p.wait()

# a running Hex is left alone
import http.server
hexd = http.server.ThreadingHTTPServer(("127.0.0.1", 0), http.server.BaseHTTPRequestHandler)
hexd.RequestHandlerClass.log_message = lambda *a: None
threading.Thread(target=hexd.serve_forever, daemon=True).start()
other = json.dumps({"port": hexd.server_port, "token": "hex"})
open(endpoint, "w").write(other)
check("Hex is not displaced", run("serve").returncode == 1 and open(endpoint).read() == other)
hexd.shutdown(); os.remove(endpoint)

# recorders that fail
program("parecord", "#!/bin/sh\necho 'Connection refused' >&2; exit 1\n")
s = Server()
st, r = s.call("POST", "/dictations", body={})
check("recorder's error is told", st == 503 and "Connection refused" in r["message"], r["message"])
s.p.terminate(); s.p.wait()

# Termux:API: writes a file, which is whole only after -q
os.remove(fake + "/parecord")
program("termux-microphone-record", f"""#!/bin/bash
if [ "$1" = -q ]; then (sleep 0.3; ffmpeg -v error -y -i {speech!r} -c:a aac -b:a 64k "$(cat {tmp}/out)" </dev/null) & exit 0; fi
echo "$2" > {tmp}/out; : > "$2"; echo "Recording started: $2"
""")
os.makedirs("/sdcard", exist_ok=True) if os.geteuid() == 0 else None
if os.path.isdir("/sdcard"):
    s = Server()
    check("no live words from Termux", s.call("GET", "/capabilities")[1]["dictationPartials"] is False)
    d = s.dictate(1)
    st, r = s.call("POST", f"/dictations/{d['id']}/finish", d["ownerToken"])
    check("Termux recording", st == 200 and "country" in r["transcript"], str(r))
    check("recording removed", not os.path.exists(open(tmp + "/out").read().strip()))
    s.p.terminate(); s.p.wait()
    program("termux-microphone-record", "#!/bin/sh\necho 'Please grant the following permission (use the pop-up): RECORD_AUDIO'\n")
    s = Server()
    st, r = s.call("POST", "/dictations", body={})
    check("Termux permission", st == 503 and "Permissions" in r["message"])
    s.p.terminate(); s.p.wait()

print("\nfailed:", failed)
sys.exit(failed > 0)
