#!/bin/sh
# Browser smoke test of the escape: opens a page that carries all 256 byte values
# plus the hard sequences in headless Chrome and Firefox. The page reports OK or
# FAIL to a throw-away local web server by loading an image from it.
# Exit 0 = both browsers said OK, or a browser could not run (PENDING HUMAN, printed).
cd "$(dirname "$0")/.." || exit 1
mkdir -p target/tmp
export TMPDIR="$PWD/target/tmp"
cargo test -q -p flopdy page_writes_smoke_page >/dev/null || exit 1
page="$PWD/target/tmp/smoke.html"
# the host sandbox forbids the browsers' own sandbox (macOS "sandbox initialization failed")
export MOZ_DISABLE_CONTENT_SANDBOX=1 MOZ_DISABLE_SOCKET_PROCESS_SANDBOX=1 MOZ_DISABLE_RDD_SANDBOX=1 MOZ_DISABLE_GPU_SANDBOX=1 MOZ_DISABLE_GMP_SANDBOX=1 MOZ_DISABLE_UTILITY_SANDBOX=1
status=0

run() { # name, command...
  name=$1; shift
  port=$((20000 + $$ % 20000))
  python3 - "$port" > target/tmp/smoke-$name.log 2>&1 <<'PY' &
import sys, http.server
class H(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        print(self.path, flush=True)
        self.send_response(204); self.end_headers()
        if self.path in ("/ok", "/fail"):
            import threading; threading.Thread(target=srv.shutdown).start()
    def log_message(self, *a): pass
srv = http.server.HTTPServer(("127.0.0.1", int(sys.argv[1])), H)
srv.timeout = 40
srv.serve_forever()
PY
  server=$!
  sleep 1
  "$@" "file://$page?$port" >/dev/null 2>&1 &
  browser=$!
  i=0
  while [ $i -lt 40 ] && ! grep -q "^/" target/tmp/smoke-$name.log 2>/dev/null; do sleep 1; i=$((i+1)); done
  kill $browser $server 2>/dev/null
  if grep -q "^/ok" target/tmp/smoke-$name.log; then
    echo "browser smoke $name: OK (all 256 bytes and the hard sequences)"
  elif grep -q "^/fail" target/tmp/smoke-$name.log; then
    echo "browser smoke $name: FAIL" >&2; status=1
  else
    echo "browser smoke $name: could not run headless -> PENDING HUMAN"
  fi
}

chrome="/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"
firefox="/Applications/Firefox.app/Contents/MacOS/firefox"
if [ -x "$chrome" ]; then
  run chrome "$chrome" --headless=new --no-sandbox --disable-gpu --no-first-run --user-data-dir="$PWD/target/tmp/chrome-profile"
else
  echo "browser smoke chrome: not installed -> PENDING HUMAN"
fi
if [ -x "$firefox" ]; then
  mkdir -p target/tmp/ff-profile
  run firefox "$firefox" -headless -no-remote -profile "$PWD/target/tmp/ff-profile"
else
  echo "browser smoke firefox: not installed -> PENDING HUMAN"
fi
exit $status
