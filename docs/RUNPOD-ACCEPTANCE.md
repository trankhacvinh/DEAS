# RunPod Phase 1 acceptance gates

This checklist is for a human-authorized GPU session, not a promise of GPU compatibility.
Do not rent a Pod until an operator has reviewed cost, region and MiniMax H3 license eligibility.
No model download or paid allocation is triggered by this document or the CI workflow.

## Candidate identity
Record the exact main commit, immutable GHCR seed digest, successful workflow URL, and Pod template settings.
Use the candidate digest from the workflow summary, not a mutable tag. A CPU pass is not a GPU pass.

## Required observations

| Gate | Procedure | Evidence | Result |
|---|---|---|---|
| A1 | CI builds native desktop and seed; authentication/WS and file portal pass | Workflow URL | Pending |
| A2 | CPU-only seed rejects GPU approval with no install/plan manifest | CI log, uncompressed runtime bytes | Pending |
| A3 | Deploy one RTX 5090, 32 GB VRAM, explicit storage mode and private password | GPU name/driver, container and volume sizes | Pending |
| A4 | Open HTTPS 8080; DEAS opens its verified environment automatically | Screenshot of native Backend status, startup duration | Pending |
| A5 | Check actual CUDA and ComfyUI health; no CPU fallback | Native verification and backend status | Pending |
| A6 | Review H3 license and territory, choose Balanced Q4, review missing bytes and confirm | Profile review and download job completion | Pending |
| A7 | Select H3 FL2VA HyperFlow Flash in Generate/Director; run small supported T2V and I2V with video and audio | Exact settings, output playable, elapsed time, VRAM/RAM peak if available | Pending |
| A8 | Upload a non-sensitive reference through /files/; download completed output, verify playback locally | Browser file transfer, local file size | Pending |
| A9 | Terminate the Pod while retaining Network Volume; redeploy in compatible region on another GPU if available | Retained models/output/settings, successful backend start, UUID rebind when GPU changes | Pending |
| A10 | Repeat in temporary mode only if separately authorized; export first, verify storage is not retained after termination | Loss warning, exported files, no retained volume | Pending |

If a gate fails, retain diagnostics and stop the GPU session when further testing is not useful. Do not delete persistent storage automatically.
Record failed or skipped gates explicitly; inability to obtain a different GPU is not a passed UUID-rebind test.
Use the native DEAS logs and RunPod console logs, without publishing tokens, passwords or personal paths. No SSH is required by this checklist.
A 100 GB volume is a provisional target: record actual free space after runtime extraction, model download, and generation.
Record evidence in a private location first and redact before sharing.

## Release decision
Only after required gates pass should an operator promote the exact tested image digest to latest/stable. A new rebuild is a new candidate and must not silently inherit GPU acceptance. No automatic release promotion is configured.
