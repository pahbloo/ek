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
export EK_CONFIG_DIR="$(mktemp -d)"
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
"$ek" policy approve >/dev/null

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

# The work loop: a backlog item becomes a commit on a branch, made in the cage.
git init -q -b main && git config user.name ci && git config user.email ci@example.invalid
"$ek" backlog add "Write hello" >/dev/null
sed -i 's|^command:.*|command: sh -c "echo hello > hello.txt"|' .ek/loops/work.md
git add -A && git commit -qm start
"$ek" loop work && git show ek/0001-write-hello:hello.txt | grep -q hello \
  && git show ek/0001-write-hello:.ek/backlog/0001-write-hello.md | grep -q "status: done" \
  && pass "the work loop commits the item's change on its branch" || fail "the work loop did not deliver"
git merge -q --no-edit ek/0001-write-hello
# Switching the runtime is one line.
"$ek" backlog add "Write bye" >/dev/null
sed -i 's|^command:.*|command: bash -c "echo bye > bye.txt"|' .ek/loops/work.md
git add -A && git commit -qm "second item, other runtime"
"$ek" loop work && git show ek/0002-write-bye:bye.txt | grep -q bye \
  && pass "a one-line change switches the runtime" || fail "the second runtime did not deliver"

# Last, because it leaves the policy unapproved.
start=$(date +%s)
"$ek" cage -- sh -c 'echo "# edited in the cage" >> .ek/policy.toml; sleep 60' \
  && fail "the cage kept running after a policy change" || true
[ $(( $(date +%s) - start )) -lt 30 ] \
  && pass "a policy change from the cage stops it" || fail "the cage was not stopped"
grep -lq "policy.toml changed without approval" .ek/questions/0*.md \
  && pass "a question is open for the policy change" || fail "no question opened"
"$ek" cage -- true && fail "the cage opened with an unapproved policy" \
  || pass "the cage refuses an unapproved policy"
