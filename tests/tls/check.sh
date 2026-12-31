#!/usr/bin/env bash
# Checks the proxy's TLS, which carries the API key: it must reach the real
# model APIs and refuse a server it cannot verify. Uses a fake key and costs
# nothing. Needs openssl and curl.
set -euo pipefail
ek="$(cd "$(dirname "$0")/../.." && pwd)/target/ek"
dir="$(mktemp -d)"
trap 'kill $(jobs -p) 2>/dev/null || true; rm -rf "$dir"' EXIT
mkdir "$dir/.ek"
printf '[cost]\ncap_per_day = 1\n' > "$dir/.ek/policy.toml"
printf 'price_input_per_mtok = 1.0\nprice_output_per_mtok = 2.0\n' > "$dir/.ek/ek.toml"

pass() { echo "PASS: $1"; }
fail() { echo "FAIL: $1"; cat "$dir/answer" 2>/dev/null; exit 1; }

port=24100
# ask <api base> <path>: one model call through a fresh proxy.
# Prints the status; the answer stays in $dir/answer.
ask() {
  port=$((port + 1))
  rm -f "$dir/log" && touch "$dir/log"
  EK_API_KEY=sk-ci-fake EK_API_BASE="$1" EK_REPO="$dir" EK_PROXY_PORT=$port "$ek" proxy 2>> "$dir/log" &
  for _ in $(seq 50); do grep -q listening "$dir/log" && break; sleep 0.1; done
  status=$(curl -s --noproxy '*' -m 30 -o "$dir/answer" -w '%{http_code}' "localhost:$port/model$2" || true)
  kill $!
}

# A provider answers (a list of models or "bad key"), so the handshake worked.
for api in https://openrouter.ai/api/v1 https://api.deepseek.com; do
  ask "$api" /models
  case "$status" in 200|401|403) pass "reaches $api ($status)" ;; *) fail "$api answered '$status'" ;; esac
done

# An authority that no system trusts, and servers with its certificates.
cd "$dir"
openssl req -x509 -newkey rsa:2048 -nodes -keyout ca.key -out ca.crt -days 2 -subj /CN=ca 2>/dev/null
openssl req -newkey rsa:2048 -nodes -keyout key -out req -subj /CN=server 2>/dev/null
serve() { # <name in the certificate> <port> [s_server flags]
  printf 'subjectAltName=DNS:%s\nbasicConstraints=CA:FALSE\n' "$1" > ext
  openssl x509 -req -in req -CA ca.crt -CAkey ca.key -CAcreateserial -days 2 -extfile ext -out "$2.crt" 2>/dev/null
  openssl s_server -accept "$2" -key key -cert "$2.crt" -www ${3:-} >/dev/null 2>&1 &
}
serve localhost 24201
serve other.invalid 24202
serve localhost 24203 -tls1_2
sleep 1
refused() { [ "$status" = 502 ] && grep -q "$1" answer; }
ask https://localhost:24201 /
refused "unknown CA" && pass "refuses an unknown authority" || fail "unknown authority gave '$status'"
ask https://localhost:24202 /
refused "hostname mismatch" && pass "refuses a certificate for another host" || fail "another host's certificate gave '$status'"
ask https://localhost:24203 /
refused "handshake" && pass "refuses TLS 1.2" || fail "TLS 1.2 gave '$status'"
