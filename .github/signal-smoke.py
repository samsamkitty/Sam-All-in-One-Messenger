"""Start sam-signal on an empty profile, ask for a link QR and check Signal answers.

The provisioning link is never printed: anyone holding it could link an account to this runner.
"""
import json
import secrets
import string
import subprocess
import sys
import tempfile
import threading

TIMEOUT = 90

worker = sys.argv[1]
profile = tempfile.mkdtemp()
key = "".join(secrets.choice(string.ascii_letters + string.digits) for _ in range(32))
proc = subprocess.Popen(
    [worker, profile],
    stdin=subprocess.PIPE,
    stdout=subprocess.PIPE,
    stderr=subprocess.PIPE,
    text=True,
)
proc.stdin.write(key + json.dumps({"op": "signin", "seq": 1}) + "\n")
proc.stdin.flush()

result = {"ok": False}
events = []


def read():
    for line in proc.stdout:
        if not line.startswith("SAM8:"):
            continue
        packet = json.loads(line[5:])
        event, data = packet["event"], packet["data"]
        events.append(event)
        if event == "qr" and isinstance(data, dict):
            events[-1] += ":" + str(data.get("state"))
            if data.get("state") == "waiting" and str(data.get("uri", "")).startswith("sgnl://linkdevice"):
                result["ok"] = True
                return
            if data.get("state") in ("error", "expired"):
                return
        if event == "failed":
            return


log = []
threading.Thread(target=lambda: log.extend(proc.stderr), daemon=True).start()
reader = threading.Thread(target=read, daemon=True)
reader.start()
reader.join(TIMEOUT)
proc.kill()
proc.wait()

print("events:", ", ".join(events) or "none")
if not result["ok"]:
    print("worker log:\n" + "".join(log))
    sys.exit("no link QR from Signal within %ds" % TIMEOUT)
print("Signal issued a link QR")
