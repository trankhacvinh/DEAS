#!/usr/bin/env bash
# Executed as the desktop user under the exclusive volume lock.
set -euo pipefail
umask 077
root=/workspace/deas
mode="${DEAS_STORAGE_MODE:-preview}"
marker="$root/.storage-mode"
if [[ -L "$marker" || ( -e "$marker" && ! -f "$marker" ) ]]; then
    echo "DEAS storage: invalid mode marker" >&2; exit 1
fi
if [[ -f "$marker" ]]; then
    saved="$(cat "$marker")"
    if [[ "$saved" != "$mode" ]]; then
        echo "DEAS storage: mode mismatch ($saved vs $mode); refusing implicit conversion" >&2
        exit 1
    fi
else
    (set -o noclobber; printf '%s\n' "$mode" > "$marker")
fi
printf 'DEAS storage: mode=%s; filesystem capacity (bytes):\n' "$mode"
df -B1 --output=size,used,avail,target "$root"
case "$mode" in
    persistent)
        echo "DEAS storage: persistent mode declared by operator; confirm actual Network Volume in RunPod"
        ;;
    *)
        echo "WARNING: temporary/preview data may be lost when the Pod is terminated; export results before termination"
        ;;
esac
if [[ "${DEAS_USE_PREBUILT_SEED:-0}" == 1 ]]; then
    envroot="$root/environment"
    if [[ -L "$envroot" ]]; then
        echo "DEAS seed: refusing symlink environment" >&2; exit 1
    fi
    if [[ ! -e "$envroot" ]]; then
        # Trusted, image-owned archive; restore at the identical absolute path.
        # No weight files and no package downloads on the Pod.
        required="$(cat /opt/deas-runpod/environment.bytes)"
        available="$(df -B1 --output=avail "$root" | tail -n 1 | tr -d ' ')"
        [[ "$required" =~ ^[0-9]{1,15}$ && "$available" =~ ^[0-9]{1,15}$ ]] || {
            echo "DEAS seed: cannot measure storage capacity" >&2; exit 1;
        }
        # Allow 2 GiB for directory blocks, verification and initial configuration.
        if (( 10#$available < 10#$required + 2147483648 )); then
            echo "DEAS seed: insufficient volume space; need $required bytes plus 2 GiB, available $available bytes" >&2
            exit 1
        fi
        (cd /opt/deas-runpod && sha256sum --check environment.sha256)
        tar --no-same-owner -xzf /opt/deas-runpod/environment.tar.gz -C "$root"
    fi
    if [[ ! -f "$envroot/deas-install.json" ]]; then
        /usr/bin/deas --cloud-finalize-seed
    fi
fi
exec /usr/bin/supervisord -n -c /opt/deas-runpod/supervisord.conf
