#!/usr/bin/env bash
set -euo pipefail
supervisorctl -c /opt/deas-runpod/supervisord.conf status >/dev/null
timeout 5 xdotool search --onlyvisible --name 'Dark Engine AI Studio' >/dev/null
code="$(curl -sS --max-time 2 -o /dev/null -w '%{http_code}' http://127.0.0.1:8080/vnc.html)"
[[ "$code" == 401 ]]
