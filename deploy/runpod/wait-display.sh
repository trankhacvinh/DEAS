#!/usr/bin/env bash
set -euo pipefail
for ((i=0; i<60; i++)); do
    if xdpyinfo -display "$DISPLAY" >/dev/null 2>&1; then exec "$@"; fi
    sleep 1
done
echo "DEAS desktop: X display unavailable" >&2
exit 1
