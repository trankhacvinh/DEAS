# RunPod desktop development preview (Phase 1B)

This is an experimental packaging layer for the native DEAS Linux desktop, not a completed AI workstation. See [the engineering plan](RUNPOD-PLAN.md). No model weights, pre-provisioned Python/PyTorch environment, cloud GPU rebind or browser file transfer are implemented here. Do not rent a paid GPU merely to test this stage.

The image builds the native Debian bundle with npm's lockfile and Cargo's locked dependencies on Ubuntu 24.04, then installs it alongside WebKitGTK, libmpv, GStreamer, Xvfb, Openbox, x11vnc, websockify, Nginx and Supervisor. It preserves upstream Tauri IPC and does not patch application or backend source. Build image tags and Ubuntu packages still need digest/version locking before stable promotion.

## Local developer test (Linux amd64)
From the repository root:
```bash
docker build -f deploy/runpod/Dockerfile -t deas-desktop:dev .
read -rs -p 'Desktop password (16–72 bytes): ' DEAS_PASSWORD; echo
export DEAS_PASSWORD
docker run --rm --name deas-desktop -p 127.0.0.1:8080:8080 \
  --shm-size=512m -e DEAS_PASSWORD -v deas-desktop-data:/workspace deas-desktop:dev
```
Open http://127.0.0.1:8080 and authenticate as user **deas**. The password is required and has no default. Use HTTPS for any remote deployment. For an alternative local port, set DEAS_ALLOWED_ORIGIN to its exact browser origin. Run the smoke script from another terminal with the same password in its environment; inspect Docker health and logs. Never commit real credentials.

## RunPod candidate configuration (not accepted)
Only expose 8080 as HTTP, never as direct public TCP. Set DEAS_PASSWORD through the platform secret facility, mount data at /workspace, and use the HTTPS proxy URL for this Pod. The exact allowed WebSocket origin defaults to the standard RunPod proxy URL when RUNPOD_POD_ID is present; otherwise explicitly set DEAS_ALLOWED_ORIGIN. Do not expose 5900, 6080, SSH or ComfyUI. Persistent storage and permissions must be checked on actual RunPod. No final template or stable image exists yet.

The application runs as UID 10001. It uses private owned directories under /workspace/deas/profile for XDG and HOME. Existing files are never recursively chowned. The environment installer still defaults to a directory next to the installed binary; selecting a writable environment directory is necessary until Phase 1C. Do not install an AI environment for a desktop-only smoke test. Provider credential vault behavior, WebKit sandbox compatibility on RunPod, media playback, reconnect, storage lifecycle and GPU operation require separate acceptance. The application is not run as root and the WebKit sandbox is not explicitly disabled.

## Diagnostic boundaries
Container health checks Supervisor processes, a visible native DEAS window title and unauthenticated HTTP rejection. The CPU smoke script additionally checks correct/wrong credentials, cross-origin rejection and real RFB handshake through Nginx/WebSocket. These checks do not prove every native UI feature, model generation or a real browser reconnect. DEAS's central logs and container process logs are separate; never log credentials. If a process fails, inspect container logs and do not relax isolation or use a privileged container as an automatic workaround.

## Phase 1C foundation (experimental)
The image opts into cloud integration with DEAS_RUNPOD_CLOUD=1. The native installer now recommends /workspace/deas/environment instead of the executable's directory. The standard install/open approval remains intact. After a successful first manual installation, persisted WebKit preferences can restore the environment on subsequent boots. On backend start, an absent recorded GPU can be rebound only when exactly one visible NVIDIA GPU has the same compute capability and exact installed Torch profile, and satisfies the driver floor. The existing native manifest transaction is reused. No automatic reinstall, architecture switch or CPU fallback is introduced by the rebind. Real GPU verification is outstanding.

Set DEAS_STORAGE_MODE to persistent (requires /workspace mount), temporary or preview (default for CPU tests). The operator must select the correct RunPod storage type: both local Pod volume disks and Network Volumes may be mounted at /workspace, so the mount check alone cannot prove durability. A marker refuses accidental mode changes. A nonblocking advisory file lock is held for the supervised session; distributed filesystem lock semantics must be tested on RunPod. The log reports measured filesystem capacity and warns for temporary/preview storage. No fixed disk capacity is imposed. Do not attach the same volume to multiple active Pods.

Prebuilt AI runtime, startup CUDA computation, automatic recovery without saved UI preferences, safe browser file transfer and H3 profiles remain unimplemented. This is still a desktop development image, not a GPU-ready release.

## Experimental prebuilt seed (not accepted)
The native package installation has been split from live verification. The separate
`deploy/runpod/Dockerfile.seed` builds against the desktop image from the same source commit
(use an immutable digest). It pins ComfyUI and DaSiWa Git revisions and uses the same
native package installer and embedded uv checksum. It creates a dependency seed only,
with no GPU identity and no approved install manifest. The seed is archived at build
time; on a fresh Pod it is extracted to the same absolute path under the volume lock.
The native finalizer checks live hardware, source revisions, framework computation and
core/node registration before writing the native manifest. A failed or interrupted
finalization is retained and requires explicit repair; nothing is auto-wiped.

The experimental seed still requires a manual first "Use existing" approval in the UI.
The seed archive and extracted runtime consume storage; measure both before choosing
a smaller container disk or claiming the 100 GB target. The archive approach avoids
network reinstallation but duplicates runtime bytes across image and volume; models
are never duplicated or bundled. Exact Python patch and transitive package versions,
archive size, no-network finalization and real GPU acceptance remain open.
No seed image has been built or published yet.

The first desktop CI build produced an image of 1,197,188,472 bytes and passed missing-password rejection. The native smoke failed before app launch: Supervisor could not open `/dev/stdout` after dropping privileges. Child output now goes to bounded, private runtime log files in `/run/deas/logs`; CI collects those files and healthcheck details. This fix still needs a successful rerun.

## Automatic restore and space checks
In cloud mode only, the local main window receives a fixed-root restore hint when both native manifests are readable. Saved preferences still take precedence; the frontend uses the normal native plan/open path and respects the existing autostart setting. It never installs automatically from the hint. Seed extraction verifies the archive SHA-256 and checks measured uncompressed bytes plus 2 GiB free space. Model downloads in cloud mode check the destination directory descriptor with Linux fstatvfs, subtracting existing resumable partial bytes, with a 1 GiB reserve and periodic streaming checks. Capacity is not reserved atomically; concurrent writes or filesystem quotas can still cause an I/O error. Partial files are retained under the existing download semantics. These changes are code and test fixtures only until CI and live acceptance pass.

The subsequent desktop smoke (commit 2accd37) confirmed all six supervised processes reached RUNNING, but the old healthcheck returned exit 1 without diagnostics. The revised probe runs as the desktop UID, checks each process, X display access, a visible window associated with the native DEAS PID and HTTP 401, and emits a bounded diagnostic window tree on failure. This is not a confirmed smoke pass; the framebuffer/browser handshake remains a separate required check.

## Successful CPU candidate
Workflow 48235736070 at dc34bd0 passed desktop/HTTP/WebSocket smoke, volume lock, dependency-only seed archive and GHCR publication. Desktop image size 1,201,731,328 bytes; seed image size 6,779,196,004 bytes; compressed environment archive approximately 5.2 GiB. The seed digest is sha256:bf2889a2722457db33d2d9e55c28fee3d63540a4404e569e47f53e4ff90dd2f1. This is not GPU acceptance or a stable release. Full DEAS verification remains separate.
