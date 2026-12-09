#!/usr/bin/env bash
set -Eeuo pipefail
umask 077
fail() { printf 'DEAS desktop: %s\n' "$*" >&2; exit 1; }
[[ "$(id -u)" == 0 ]] || fail "entrypoint requires root for initial directory setup"
# The password is never written to the volume or passed to child environments.
[[ -n "${DEAS_PASSWORD:-}" ]] || fail "set DEAS_PASSWORD via a deployment secret (no default)"
# bcrypt truncates passwords after 72 bytes; reject ambiguous credentials.
export LC_ALL=C
[[ ${#DEAS_PASSWORD} -ge 16 && ${#DEAS_PASSWORD} -le 72 && "$DEAS_PASSWORD" != *$'\n'* && "$DEAS_PASSWORD" != *$'\r'* ]] \
    || fail "DEAS_PASSWORD must contain 16–72 bytes without line breaks"
origin="${DEAS_ALLOWED_ORIGIN:-}"
if [[ -z "$origin" ]]; then
    if [[ -n "${RUNPOD_POD_ID:-}" ]]; then
        [[ "$RUNPOD_POD_ID" =~ ^[a-zA-Z0-9-]+$ ]] || fail "invalid RUNPOD_POD_ID"
        origin="https://${RUNPOD_POD_ID}-8080.proxy.runpod.net"
    else
        origin="http://127.0.0.1:8080"
    fi
fi
# No arbitrary nginx syntax may enter the generated map.
[[ "$origin" =~ ^https://[a-zA-Z0-9.-]+(:[0-9]+)?$ || "$origin" =~ ^http://(127\.0\.0\.1|localhost)(:[0-9]+)?$ ]] \
    || fail "DEAS_ALLOWED_ORIGIN must be one HTTPS origin or local HTTP origin, without a path"
[[ -d /workspace && ! -L /workspace ]] || fail "workspace must be a real directory"
# Existing volume data is never recursively chowned or overwritten.
owned_dir() {
    local p="$1" mode
    [[ ! -L "$p" ]] || fail "refusing symlink: $p"
    if [[ ! -e "$p" ]]; then
        mkdir -- "$p"
        chown 10001:10001 "$p"
        chmod 0700 "$p"
    fi
    [[ -d "$p" && "$(stat -c %u "$p")" == 10001 ]] || fail "directory must belong to UID 10001: $p"
    mode="$(stat -c %a "$p")"
    (( (8#$mode & 0022) == 0 )) || fail "directory must not be group/world writable: $p"
}
case "${DEAS_STORAGE_MODE:-preview}" in
    preview|temporary) ;;
    persistent)
        mountpoint -q /workspace || fail "persistent mode requires a mounted /workspace; refusing container-disk fallback"
        ;;
    *) fail "DEAS_STORAGE_MODE must be preview, temporary or persistent" ;;
esac
owned_dir /workspace/deas
owned_dir /workspace/deas/profile
for p in home config data cache; do owned_dir "/workspace/deas/profile/$p"; done
# Runtime-only directory is not under the user's data mount.
install -d -m 0700 -o 10001 -g 10001 /run/deas
for p in xdg tmp client_body proxy fastcgi uwsgi scgi logs; do owned_dir "/run/deas/$p"; done
printf '%s\n' "$DEAS_PASSWORD" | htpasswd -i -B -C 10 -c /run/deas/htpasswd deas >/dev/null
chown 10001:10001 /run/deas/htpasswd
chmod 0600 /run/deas/htpasswd
unset DEAS_PASSWORD
printf 'map $http_origin $deas_origin_ok { default 0; "%s" 1; }\n' "$origin" > /run/deas/origin.conf
chown 10001:10001 /run/deas/origin.conf
install -d -m 1777 -o root -g root /tmp/.X11-unix
# X11 uses a private cookie and never listens on a TCP port.
gosu deas sh -c 'touch "$XAUTHORITY"; chmod 600 "$XAUTHORITY"; xauth add "$DISPLAY" MIT-MAGIC-COOKIE-1 "$(mcookie)"'
gosu deas nginx -t -c /opt/deas-runpod/nginx.conf -p /run/deas/
printf 'DEAS desktop: starting authenticated browser desktop on port 8080\n'
# Hold the lock in flock's parent process for the whole supervised session; the
# child does not inherit the lock FD. Unsupported locking fails closed.
[[ ! -L /workspace/deas/.pod-lock ]] || fail "refusing symlink lock file"
exec gosu deas flock --exclusive --nonblock --close /workspace/deas/.pod-lock \
    /opt/deas-runpod/storage-check.sh
