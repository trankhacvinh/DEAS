# DEAS RunPod — Phase 1 engineering plan

Historical baseline (December 9): planning only; no container build or GPU acceptance. Baseline: 3e9c9e49565fa7780db0b4e1d40dda737f022420 (DEAS 0.4.1). Keep main unchanged. Phase 2 native web is out of scope until Phase 1 acceptance.

## Source findings
- React 19, TypeScript 5.9, Vite 7, Tauri 2 and native Rust. Build via npm ci, npm run build, cargo build --locked (build-linux.sh); Linux CI uses Ubuntu 24.04 and WebKitGTK 4.1.
- Managed installer owns uv, Python 3.12, venv, ComfyUI and selected DaSiWa/node dependencies. At that baseline, the modern NVIDIA profile was torch 2.14.1, torchvision 0.29.1, torchaudio 2.11.0, cu130, driver floor R580. See src-tauri/src/install{,_torch,_defaults}.rs and backend.rs.
- Existing backend requires verified manifests and exact GPU UUID. Reuse backend_set_gpu and existing approval/ownership checks for an explicit cloud-only, single-visible-compatible-GPU rebind before backend start. Never bypass manifests, path or ownership guards. Default environment path is beside executable; introduce opt-in cloud paths. Persist native app data and WebKit preferences, not only models.
- Downloads already implement queue restoration, partial resume conditional on trusted size/hash, model deletion and size metadata; add actual filesystem free-space checks and bounded cache cleanup. Source caps 128 GiB/file, 256 GiB/job and 3600 s transfer; documentation contains older limits. These are transfer guards, not volume-size caps.
- Agent API is optional, loopback-only, not a full native web replacement. Keep disabled in Phase 1.

## Implementation gates
1. Add deploy/runpod/ Dockerfile (multi-stage amd64), entrypoint, process supervision, non-root Xvfb/Openbox/x11vnc/noVNC, authenticated HTTP/WebSocket reverse proxy, private backend ports, bounded health/status and logs. Test WebKitGTK/GStreamer rendering, file transfer, authentication and clean shutdown. Require a secret; fail closed. No default password, SSH or exposed ComfyUI.
2. Build reproducible GPU-independent runtime in CI with pinned dependencies, no weights; reuse native installer/provisioning contracts. Investigate safe pre-provisioned runtime import/initialization and path ownership before implementation; do not create fake install manifests. No package installation or app compilation per Pod. Check actual wheel resolution, node commit revisions, runtime footprint and clean boot.
3. Cloud-only persistence and GPU rebinding. Use configurable mount root (default /workspace), explicit persistent/temporary mode, detect mount/write/free space and fail closed on missing expected persistent mount. Same absolute paths across Pods; protect concurrent writers. Keep models, input/output, LoRA, presets, native settings, download queue and WebKit state. Avoid copying large environments, symlink workarounds or implicit destructive upgrades. Check real CUDA operation, compatible wheel profile and node readiness before starting; reject incompatible GPU rather than fallback to CPU. Test interrupted initialization, changed UUID/driver, invalid manifests and restart.
4. Minimal H3 preset: candidate HyperFlow FL2VA Q4_K_M (~9.05 GB), NVFP4 AWQ encoder (~15.7 GB), INT8 video VAE (~2.81 GB), FP32 audio VAE (~0.605 GB); ~28.17 GB weights. Q8_0 and REF2VA optional; original H3 and additional components on demand. Validate recipe, exact revision, checksum, license and compatibility; INT8 ComfyUI-specific weights are a separate candidate, not assumed supported. Reuse Library and existing model catalog. No bulk download or model baked into image. A 100 GB target is plausible, not measured.
5. GH Actions build and CPU smoke tests; publish immutable commit tags and candidate latest to GHCR. Promote the tested digest to stable only after real GPU acceptance. Keep existing upstream workflows. Check fork Actions permissions, registry visibility, redistribution/licenses, runner disk and build cache.
6. RunPod template (8080 HTTP only; workspace mount; 100 GB data default, configurable; container disk sized by measurement; one GPU). Provide persistent Network Volume and temporary Pod Volume Disk options; explicit warning on termination and authenticated browser upload/download. Network Volume is region-bound and may have slower I/O. Do not infer mode solely from mount path.
7. Acceptance: clean deploy and browser access; real CUDA and H3 T2V/I2V output playback; peak RAM/VRAM/disk and cold/warm timing; interrupted download resume; delete/cache safety; terminate/redeploy with same Network Volume and changed UUID without reinstall; temporary data-loss warning; authentication including WebSocket, path confinement, logs and failure handling. Validate 100 GB and larger volumes. No paid GPU allocation without explicit authorization. Document evidence separately for source, build, CPU smoke and GPU runtime.

## Sources
- [RunPod storage](https://docs.runpod.io/pods/storage/types)
- [NVIDIA compute capability](https://developer.nvidia.com/cuda/gpus)
- [PyTorch versions](https://pytorch.org/get-started/previous-versions/)
- [HyperFlow H3 Flash](https://huggingface.co/VideoRebirthAI/hyperflow-h3-flash)
- [H3 encoders](https://huggingface.co/Comfy-Org/MiniMax-H3/tree/main/text_encoders)
- [H3 VAEs](https://huggingface.co/Comfy-Org/MiniMax-H3/tree/main/vae)

Initial repository tree inventory and targeted source/document review only; full file-by-file review, dependency resolution, build, RunPod template creation and hardware tests are still open. Follow AGENTS.md and project rules; avoid unrelated changes.

For the v0.4.30 candidate, see [the deployment upgrade notes](RUNPOD-DEPLOY.md#updating-an-existing-volume-to-the-v0430-candidate). The historical profile is not the current seed profile.
