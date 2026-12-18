#!/usr/bin/env bash
# End-to-end check of the cage with a real container runtime.
# Usage: tests/cage/check.sh <runtime>   (docker or podman)
set -euo pipefail
rt="$1"
here="$(cd "$(dirname "$0")/../.." && pwd)"
ek="$here/target/release/ek"

"$rt" build -t ek-proxy:ci "$here"
export EK_RUNTIME="$rt" EK_PROXY_IMAGE=ek-proxy:ci
export EK_API_KEY=sk-ci-very-secret EK_API_BASE=https://api.invalid

repo="$(mktemp -d)"
cd "$repo"
"$ek" init >/dev/null
cat > .ek/policy.toml <<'POLICY'
[cost]
cap_per_day = 1
[network]
allow = ["index.crates.io"]
POLICY
cat >> .ek/ek.toml <<'CONFIG'
price_input_per_mtok = 1.0
price_output_per_mtok = 2.0
cage_image = "buildpack-deps:stable-curl"
CONFIG

pass() { echo "PASS: $1"; }
fail() { echo "FAIL: $1"; exit 1; }

"$ek" cage -- true && pass "the cage opens" || fail "the cage does not open"

"$ek" cage -- sh -c 'env | grep -q sk-ci-very-secret && exit 1; exit 0' \
  && pass "the key is not visible in the cage" || fail "the key leaked into the cage"

"$ek" cage -- curl -sf -m 20 -o /dev/null https://index.crates.io/config.json \
  && pass "allowed host reachable through the proxy" || fail "allowed host not reachable"

"$ek" cage -- curl -sf -m 20 -o /dev/null https://example.com \
  && fail "a host outside the policy was reachable" || pass "host outside the policy refused"

"$ek" cage -- curl -sf -m 10 --noproxy '*' -o /dev/null https://index.crates.io/config.json \
  && fail "the cage reached the internet without the proxy" || pass "no direct internet from the cage"

"$ek" cage -- sh -c 'curl -s -m 20 -X POST "$OPENAI_BASE_URL/chat/completions" -d "{}" | grep -q ek_proxy' \
  && pass "model path answered by the proxy" || fail "model path not answered by the proxy"
