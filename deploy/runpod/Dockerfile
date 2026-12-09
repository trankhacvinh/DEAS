# syntax=docker/dockerfile:1
# Phase 1B: native desktop only. No model weights or AI environment.
FROM node:22-bookworm-slim AS node
FROM rust:1-bookworm AS rust
FROM ubuntu:24.04 AS build
ENV DEBIAN_FRONTEND=noninteractive CARGO_HOME=/usr/local/cargo RUSTUP_HOME=/usr/local/rustup
ENV PATH=/usr/local/cargo/bin:$PATH
RUN apt-get update && apt-get install -y --no-install-recommends \
    ca-certificates build-essential pkg-config git curl wget file libxdo-dev libssl-dev \
    libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev patchelf \
    && rm -rf /var/lib/apt/lists/*
COPY --from=node /usr/local/bin/node /usr/local/bin/node
COPY --from=node /usr/local/lib/node_modules /usr/local/lib/node_modules
RUN ln -s ../lib/node_modules/npm/bin/npm-cli.js /usr/local/bin/npm \
    && ln -s ../lib/node_modules/npm/bin/npx-cli.js /usr/local/bin/npx
COPY --from=rust /usr/local/cargo /usr/local/cargo
COPY --from=rust /usr/local/rustup /usr/local/rustup
WORKDIR /build
COPY . .
ENV CARGO_TARGET_DIR=/build/src-tauri/target
RUN npm ci && npx tauri build --bundles deb -- --locked \
    && mkdir /packages \
    && set -- /build/src-tauri/target/release/bundle/deb/*.deb \
    && test "$#" = 1 && test -f "$1" && cp "$1" /packages/deas.deb

FROM ubuntu:24.04 AS runtime
ENV DEBIAN_FRONTEND=noninteractive
COPY --from=build /packages/deas.deb /tmp/deas.deb
RUN apt-get update && apt-get install -y --no-install-recommends \
    /tmp/deas.deb ca-certificates git curl python3 tini gosu supervisor util-linux procps \
    nginx apache2-utils xvfb xauth x11-utils xdotool openbox x11vnc novnc websockify \
    dbus-x11 dbus-daemon xdg-utils fonts-dejavu-core libmpv2 ffmpeg \
    gstreamer1.0-plugins-base gstreamer1.0-plugins-good gstreamer1.0-libav \
    libgl1-mesa-dri libegl-mesa0 bubblewrap xdg-dbus-proxy \
    && rm -rf /var/lib/apt/lists/* /tmp/deas.deb \
    && useradd --uid 10001 --no-create-home --home-dir /workspace/deas/profile/home --shell /bin/bash deas \
    && mkdir -p /workspace /opt/deas-runpod \
    && test -f /usr/share/novnc/vnc.html \
    && command -v deas
COPY deploy/runpod/entrypoint.sh deploy/runpod/wait-display.sh deploy/runpod/healthcheck.sh \
     deploy/runpod/storage-check.sh deploy/runpod/supervisord.conf deploy/runpod/nginx.conf \
     deploy/runpod/file_portal.py deploy/runpod/file_portal.html deploy/runpod/file_portal.js /opt/deas-runpod/
RUN chmod 755 /opt/deas-runpod/*.sh
ENV DISPLAY=:99 XAUTHORITY=/run/deas/Xauthority \
    HOME=/workspace/deas/profile/home \
    XDG_CONFIG_HOME=/workspace/deas/profile/config \
    XDG_DATA_HOME=/workspace/deas/profile/data \
    XDG_CACHE_HOME=/workspace/deas/profile/cache \
    XDG_RUNTIME_DIR=/run/deas/xdg TMPDIR=/run/deas/tmp \
    GDK_BACKEND=x11 WEBKIT_DISABLE_DMABUF_RENDERER=1 \
    NVIDIA_DRIVER_CAPABILITIES=compute,utility \
    DEAS_RUNPOD_CLOUD=1 DEAS_STORAGE_MODE=preview
EXPOSE 8080
STOPSIGNAL SIGTERM
HEALTHCHECK --interval=15s --timeout=10s --start-period=90s --retries=3 CMD ["/opt/deas-runpod/healthcheck.sh"]
ENTRYPOINT ["/usr/bin/tini","-g","--","/opt/deas-runpod/entrypoint.sh"]
