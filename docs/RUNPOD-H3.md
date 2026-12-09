# MiniMax H3 minimal profile candidates

Status: pinned metadata only. Neither profile has passed GPU inference or download acceptance. No weights are included in the image and no weight download starts automatically. The installer UI integration is not implemented yet.

The source-of-truth metadata is [h3-profiles.json](../deploy/runpod/models/h3-profiles.json). Each file has a publisher repository, commit SHA, path, target ComfyUI subdirectory, exact LFS byte count and SHA-256. Metadata was read from the publisher's [HyperFlow H3 Flash repository](https://huggingface.co/VideoRebirthAI/hyperflow-h3-flash) and [Comfy-Org MiniMax-H3 repository](https://huggingface.co/Comfy-Org/MiniMax-H3). The file pages identify the commit introducing each file; exact revision raw pointer access was confirmed for encoder and video VAE, while three other raw revision URLs could not be retrieved during review. The next implementation must confirm every exact revision and pointer before enabling download.

| Profile | Checkpoint | Weight bytes |
| --- | --- | ---: |
| H3 Balanced | FL2VA Q4_K_M | 28156919023 |
| H3 Quality candidate | FL2VA Q8_0 | 34033152239 |

Both share the NVFP4 AWQ text encoder, INT8 video VAE and FP32 audio VAE. They target text-to-video and image-to-video only. Reference-to-video needs a separate REF2VA checkpoint; no additional weights, LoRAs or upscalers are selected by default. Use the existing HyperFlow family, 6 steps, CFG 1, euler; the Q8 label is a proposed fidelity trade-off, not a measured quality claim.

## License and deployment gate

The publisher identifies the MiniMax H3 Community License Agreement and warns that EU, UK, South Korea and US use requires separate MiniMax authorization. Review the current complete license, user eligibility, acceptable use and the actual RunPod data-center territory before downloading or running the model. A valid RunPod account or API availability does not establish a model license. A future installer must show the terms and obtain explicit acceptance before starting. Do not use a region or access workaround to bypass restrictions. Source: [publisher model card](https://huggingface.co/VideoRebirthAI/hyperflow-h3-flash).

## Acceptance

Use the native downloader with exact sizes and SHA-256, not an unrestricted shell download. Show aggregate missing bytes (shared companion files only once), real available filesystem space and safety reserve before confirmation. Keep resumable partials; never overwrite unrelated files. Check both video and audio output on an authorized RTX 5090 deployment. Measure runtime extraction, peak VRAM/RAM, model load, wall time, scratch/output space and restart recovery. The 100 GB volume is a target, not a certified capacity. Do not promote to stable based on metadata or desktop CI alone.

## Experimental native profile review
The Library exposes a Cloud-only H3 profile panel after the dedicated environment has been opened. The user confirms license/territory eligibility, chooses Q4 or Q8, then requests review. Native code checks each exact raw Git LFS pointer (bounded to 4 KiB), verifies existing complete files by size and SHA-256, checks actual model-filesystem capacity with a 1 GiB reserve, and registers missing resources in the standard downloader. The user must separately confirm the queue. Resume, cancellation and persistence use the native Library queue. No automatically accepted license, model download on boot, or overwrite of existing files is introduced. The profile requires existing default managed category folders, one filesystem, and an open checked cloud environment. Partial files are resumed via the existing queue; a fresh review conservatively budgets the full missing files. Native compilation, pointer access, real downloads and inference remain acceptance gates.
