#!/usr/bin/env python3
"""A sign-in pop-up's flow, again and again, with Trek's ad blocker and an extension on (macOS),
against isolated Trek (browser.md, "Popups, sign-in and asks"). Run from the checkout after
`trek-dev start` and `trek-dev open tool:browser`:

    python3 crates/trek-app/src/panels/browser/fixtures/popup_flow_check.py [rounds] [port]

The owner's GitHub → "Continue with Google" sign-in stopped the whole app (WebKit's
`WebProcess::CreateWebPage` refused by the kernel): on each page Trek's blocker put back a copy of
every extension script on the view, so they doubled until WebKit could no longer send them to a
new web process. This installs `content-ext/` (content scripts of 16 KB and more, in the page's
world and the extension's, as an ad blocker's are), turns the blocker on, and runs signin.html's
`signInHopping()` each round: a pop-up that crosses sites twice (localhost, 127.0.0.1, localhost)
and posts its form back to the opener. Every view's scripts must stay as many as in the first
round, and the credential must come back each time. Then the guard: with the budget set below what
a view holds (`browser port-budget`), a load is stopped with Trek's page rather than the app.

Ends "Browser pop-up flow: all N checks passed." or what failed (exit 1).
"""

import json
import os
import subprocess
import sys
import threading
import time

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = subprocess.run(
    ["git", "-C", HERE, "rev-parse", "--show-toplevel"], capture_output=True, text=True, check=True
).stdout.strip()
DEV = [os.path.join(ROOT, ".agents/skills/verify-trek/scripts/trek-dev")]
ROUNDS = int(sys.argv[1]) if len(sys.argv) > 1 else 10
PORT = int(sys.argv[2]) if len(sys.argv) > 2 else 47616
SITE = f"http://127.0.0.1:{PORT}"
EXTENSION = "Trek content script check"

results = []


def dev(*args):
    out = subprocess.run([*DEV, *args], capture_output=True, text=True, cwd=ROOT)
    if out.returncode != 0:
        raise RuntimeError(f"trek-dev {' '.join(args)}: {out.stdout.strip()} {out.stderr.strip()}")
    return out.stdout


SHOT = os.path.join(json.loads(dev("status"))["runtime_dir"], "shot")


def control(*args):
    dev("control", "--timeout", "240", "browser", *args)


def state():
    control("state")
    with open(os.path.join(SHOT, "browser.json")) as f:
        return json.load(f)


def js(expr):
    control("eval", expr)
    with open(os.path.join(SHOT, "browser-eval.json")) as f:
        return json.load(f)


def wait_for(pred, secs=30):
    end = time.time() + secs
    while time.time() < end:
        try:
            got = pred()
            if got:
                return got
        except Exception:
            pass
        time.sleep(0.5)
    return None


def check(name, ok, detail=""):
    results.append((name, bool(ok), detail))
    print(("ok   " if ok else "FAIL ") + name + (f": {detail}" if detail and not ok else ""), flush=True)


def counts(st):
    """Each view's user scripts by content world (popups included)."""
    return {t["id"]: t["content"]["worlds"] for t in st["all_tabs"]}


def serve():
    sys.path.insert(0, HERE)
    import serve as server  # noqa: E402

    httpd = server.ThreadingHTTPServer(("127.0.0.1", PORT), server.Handler)
    threading.Thread(target=httpd.serve_forever, daemon=True).start()


def main():
    serve()
    control("ext-install", os.path.join(HERE, "content-ext"))
    control("blocker", "on")
    control("go", f"{SITE}/signin.html")
    wait_for(lambda: not state()["loading"])
    opener = state()["active"]
    first = None
    for n in range(1, ROUNDS + 1):
        control("go", f"{SITE}/signin.html")
        wait_for(lambda: "signin.html" in (state()["url"] or "") and not state()["loading"])
        js("signInHopping()")
        at_idp = wait_for(lambda: "idp.html" in (state()["url"] or ""), 40)
        check(f"round {n}: the pop-up crossed sites to the identity provider", at_idp)
        st = state()
        popup = [t for t in st["all_tabs"] if t.get("opener") == opener]
        ext = [w for t in st["all_tabs"] for k, w in t["content"]["worlds"].items() if k.startswith("WebExtension-")]
        check(f"round {n}: the extension's scripts are on the pop-up's view", popup and ext, json.dumps(counts(st)))
        js("setTimeout(() => document.getElementById('f').submit(), 0), true")
        back = wait_for(lambda: (lambda c: c if c.get("credential") and c.get("closed") else None)(js("window.__check")), 40)
        check(f"round {n}: the form's credential came back and the pop-up closed", back, json.dumps(back))
        now = counts(state())[opener]
        if first is None:
            first = now
        check(f"round {n}: the opener's scripts are as many as in round 1", now == first, f"{now} vs {first}")
    # The guard: a view holding more than the budget has its loads stopped, the app stays.
    control("port-budget", "1")
    control("reload")
    stopped = wait_for(lambda: (lambda s: s if s.get("failed") else None)(state()), 30)
    check("over the budget, the load stops on Trek's page", stopped and "new one" in (stopped.get("why") or ""), json.dumps(stopped and stopped.get("why")))
    control("port-budget", "off")
    control("go", f"{SITE}/signin.html")
    check("under it again, the page loads", wait_for(lambda: (lambda s: not s["failed"] and not s["loading"])(state()), 30))
    control("ext-remove", EXTENSION)
    failed = [r for r in results if not r[1]]
    if failed:
        print(f"Browser pop-up flow: {len(failed)} of {len(results)} checks failed.")
        sys.exit(1)
    print(f"Browser pop-up flow: all {len(results)} checks passed.")


if __name__ == "__main__":
    main()
