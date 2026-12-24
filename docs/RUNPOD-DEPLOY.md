# RunPod deployment candidate — not yet ready for paid deployment

Do not create a paid Pod using the current branch until the desktop and seed CI gates succeed. A CPU-verified seed candidate has been published, but no GPU-accepted release or RunPod template exists yet. The [candidate configuration](../deploy/runpod/templates/candidate.json) is a descriptive checklist, not a RunPod API payload.

## Create a custom Pod template after CI
In the [RunPod console](https://www.runpod.io/console), create a custom Pod template. Select the accepted immutable GHCR image digest. For acceptance testing use the successful seed candidate digest (not an assumed tag). The eventual releases use `ghcr.io/trankhacvinh/deas-runpod:latest` and `:stable` only after acceptance. If the package is private, use the platform's authorized registry credential facility; do not put GitHub tokens in code.

| Field | Candidate |
|---|---|
| GPU | 1 × RTX 5090 (32 GB) |
| Host RAM | 64 GB recommended, unmeasured |
| Container disk | 40 GB provisional; adjust to measured image/pull footprint |
| Volume mount | /workspace |
| Expose HTTP | 8080 only |
| TCP / SSH / Jupyter | None |
| Docker command | Leave image entrypoint intact |
| DEAS_PASSWORD | Required private secret, 16–72 bytes |
| DEAS_STORAGE_MODE | persistent or temporary |

### Persistent
Create a 100 GB or larger Network Volume and attach it when deploying. Choose an available GPU in the volume's compatible data center. Set storage mode to persistent. Do not attach the same volume to two running Pods. After exporting any necessary backups, terminate the Pod when finished. The Network Volume remains separately billed and can be reattached. Do not delete it unless intentionally deleting its data.

### Temporary
Do not attach a Network Volume. Choose 100 GB or larger Pod volume disk and set storage mode to temporary. Export outputs, presets and any data you wish to retain before termination. Pod volume data is destroyed on termination. There is no separate retained Network Volume after termination.

## First-use acceptance
Use RunPod's HTTPS port 8080 connection and authenticate as deas. Do not publish direct VNC, ComfyUI or SSH ports. Verify desktop, seed finalization, actual CUDA and backend start. Open the Library H3 profile panel, review the model license and confirm authorized user and data-center location. Review missing model bytes and explicitly confirm the native download queue. Generate video and audio from a small supported test workflow, then export results. Use the authenticated /files/ page on the same HTTPS endpoint to upload media and download completed outputs. File portal smoke and real GPU acceptance are still required.

Record image digest, storage sizes, driver, exact GPU, peak VRAM/RAM, generation timings, and output checks. In persistent mode, terminate and redeploy on a different compatible GPU with the same volume; verify no model re-download and retained data. In temporary mode, verify the loss warning and export path. Never promote stable without these tests.

Official references: [RunPod Pods](https://docs.runpod.io/pods), [Network volumes](https://docs.runpod.io/storage/network-volumes).

## Browser file transfer (candidate)
Open the same HTTPS connection URL with path /files/. Basic authentication is shared with the desktop. Upload media to the default ComfyUI input directory (2 GiB per file, no overwrite, 1 GiB free-space reserve). Download completed media from the default output directory, including nested folders. The service does not access models, arbitrary paths, credentials, or relocated input/output folders, and does not expose an additional port. It does not validate media contents; files remain data, not executable uploads. Listing is bounded to 1000 media files, 5000 visited entries and eight subdirectory levels. Wait until generation has finished before downloading; no snapshot of a file still being written is promised. Interrupting the Pod can leave a hidden incomplete upload; do not delete unrelated files. There is no browser deletion or upload resume in this first version.

For the first authorized live GPU session, use the [acceptance checklist](RUNPOD-ACCEPTANCE.md). Future packaging runs originate from merged `main` to avoid duplicate branch/merge builds. The image digest in a successful workflow summary identifies a candidate, never a stable release.

## Updating an existing volume to the v0.4.30 candidate

A new container image updates the application, not an already provisioned environment.
The startup script deliberately leaves a retained environment and its models/media intact.
Back up the volume and export important results before switching images; retain the
previous immutable image for rollback. Do not attach a single volume to two live Pods.

The v0.4.30 candidate follows the upstream modern NVIDIA Torch 2.15 / CUDA 13.4
profile. The dependency-only seed uses release-time ComfyUI and DaSiWa source
revisions, not a mutable branch. Fresh GPU acceptance is required. An old approved
CUDA 13.0 environment is not silently reinstalled, replaced, or re-approved.
Use the native, explicitly confirmed environment repair/update flow if requested by
DEAS; stop and preserve the volume if compatibility checks fail. A different GPU may
require a newly approved runtime profile. Do not delete the environment to bypass
these checks. A newly built image does not establish compatibility of an older volume.

Pre-merge pull requests run frontend/layout, cloud-native tests and the desktop smoke without publishing a container. Only merged main builds and publishes a seed candidate.
