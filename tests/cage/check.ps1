# End-to-end check of `ek cage` on Windows (WSL containers, Podman or Docker).
#
# Usage, from PowerShell:
#   .\tests\cage\check.ps1                  # uses the runtime ek finds first
#   .\tests\cage\check.ps1 -Runtime wslc    # forces a runtime
#   .\tests\cage\check.ps1 -Ek C:\path\ek.exe
#
# Uses a fake API key and an API address that does not exist: it costs nothing
# and never calls a real model. It does download two images the first time and
# builds the proxy image from the released crate (a few minutes, once).

param(
    [string]$Runtime = "",
    [string]$Ek = "ek"
)

$ErrorActionPreference = "Stop"
$failed = 0

function Pass($msg) { Write-Host "PASS: $msg" -ForegroundColor Green }
function Fail($msg) { Write-Host "FAIL: $msg" -ForegroundColor Red; $script:failed++ }

function Cage {
    # Runs `ek cage -- <args>` and returns its exit code.
    # Out-Host keeps ek's output on screen and out of the return value.
    & $Ek cage -- @args | Out-Host
    return $LASTEXITCODE
}

$secret = "sk-ek-test-secret-$(Get-Random)"
$env:EK_API_KEY = $secret
$env:EK_API_BASE = "https://api.invalid"
# Approvals of this throwaway repository go to a temporary config directory.
$env:EK_CONFIG_DIR = Join-Path ([System.IO.Path]::GetTempPath()) "ek-config-$(Get-Random)"
if ($Runtime) { $env:EK_RUNTIME = $Runtime }

Write-Host "ek: $(& $Ek version)"

$repo = Join-Path ([System.IO.Path]::GetTempPath()) "ek-cage-check-$(Get-Random)"
New-Item -ItemType Directory -Path $repo | Out-Null
Push-Location $repo
try {
    & $Ek init | Out-Null
    Set-Content -Path ".ek\policy.toml" -Encoding utf8 -Value @"
[cost]
cap_per_day = 1
[network]
allow = ["index.crates.io"]
"@
    Add-Content -Path ".ek\ek.toml" -Encoding utf8 -Value @"
price_input_per_mtok = 1.0
price_output_per_mtok = 2.0
cage_image = "buildpack-deps:stable-curl"
"@
    & $Ek policy approve | Out-Null

    if ((Cage true) -eq 0) { Pass "the cage opens" }
    else {
        Fail "the cage does not open (see the messages above)"
        throw "stopping: the other checks need an open cage"
    }

    if ((Cage sh -c "env | grep -q $secret && exit 1; exit 0") -eq 0) { Pass "the key is not visible in the cage" }
    else { Fail "the key is visible in the cage" }

    if ((Cage curl -sf -m 20 -o /dev/null https://index.crates.io/config.json) -eq 0) { Pass "allowed host reachable through the proxy" }
    else { Fail "allowed host not reachable" }

    if ((Cage curl -sf -m 20 -o /dev/null https://example.com) -ne 0) { Pass "host outside the policy refused" }
    else { Fail "a host outside the policy was reachable" }

    if ((Cage curl -sf -m 10 --noproxy '*' -o /dev/null https://index.crates.io/config.json) -ne 0) { Pass "no direct internet from the cage" }
    else { Fail "the cage reached the internet without the proxy" }

    if ((Cage sh -c 'curl -s -m 20 -X POST $OPENAI_BASE_URL/chat/completions -d {} | grep -q ek_proxy') -eq 0) { Pass "model path answered by the proxy" }
    else { Fail "model path not answered by the proxy" }

    # Last, because it leaves the policy unapproved.
    $start = Get-Date
    if ((Cage sh -c 'echo "# edited in the cage" >> .ek/policy.toml; sleep 60') -ne 0 -and ((Get-Date) - $start).TotalSeconds -lt 30) { Pass "a policy change from the cage stops it" }
    else { Fail "the cage was not stopped after a policy change" }

    if (Select-String -Path ".ek\questions\0*.md" -Pattern "policy.toml changed without approval" -Quiet) { Pass "a question is open for the policy change" }
    else { Fail "no question opened" }

    if ((Cage true) -ne 0) { Pass "the cage refuses an unapproved policy" }
    else { Fail "the cage opened with an unapproved policy" }
}
catch {
    Write-Host $_ -ForegroundColor Yellow
}
finally {
    Pop-Location
    Remove-Item -Recurse -Force $repo -ErrorAction SilentlyContinue
    Remove-Item -Recurse -Force $env:EK_CONFIG_DIR -ErrorAction SilentlyContinue
    Remove-Item Env:EK_API_KEY, Env:EK_API_BASE, Env:EK_CONFIG_DIR -ErrorAction SilentlyContinue
    if ($Runtime) { Remove-Item Env:EK_RUNTIME -ErrorAction SilentlyContinue }
}

if ($failed -gt 0) { Write-Host "$failed check(s) failed." -ForegroundColor Red; exit 1 }
Write-Host "All checks passed." -ForegroundColor Green
