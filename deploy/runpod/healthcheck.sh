#!/usr/bin/env bash
set -euo pipefail
# Use the same UID and Xauthority as the actual desktop session.
if [[ "$(id -u)" == 0 ]]; then
    exec gosu deas "$0" "$@"
fi
fail() { printf 'DEAS health: %s\n' "$*" >&2; exit 1; }
status="$(supervisorctl -c /opt/deas-runpod/supervisord.conf status)" || fail "Supervisor status unavailable: $status"
if [[ "$(grep -c ' RUNNING ' <<< "$status")" != 7 ]]; then
    fail "not all seven desktop processes are RUNNING: $status"
fi
timeout 5 xdpyinfo >/dev/null 2>&1 || fail "X display unavailable"
# Title may be localized or changed by the frontend; check visible windows
# against the exact native process rather than a translated title.
pid="$(pgrep -u "$(id -u)" -x deas | head -n 1)" || fail "native DEAS process unavailable"
ids="$(timeout 5 xdotool search --onlyvisible --pid "$pid" 2>/dev/null)" || {
    echo "DEAS health: no visible native window for pid $pid" >&2
    timeout 5 xwininfo -root -tree | head -n 50 || true
    exit 1
}
[[ -n "$ids" ]] || fail "native window search was empty"
code="$(curl -sS --max-time 2 -o /dev/null -w '%{http_code}' http://127.0.0.1:8080/vnc.html)" || fail "HTTP unavailable"
[[ "$code" == 401 ]] || fail "unauthenticated HTTP returned $code instead of 401"

code="$(curl -sS --max-time 2 -o /dev/null -w '%{http_code}' http://127.0.0.1:6081/files/)" || fail "file portal unavailable"
[[ "$code" == 200 ]] || fail "file portal returned $code"
