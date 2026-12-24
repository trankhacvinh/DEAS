//! Opt-in headless build/finalize commands for the RunPod image.
//! A seed has no approved plan, GPU identity or install manifest until live verification.
use super::*;

const ROOT: &str = "/workspace/deas/environment";
const SEED: &str = "deas-cloud-seed.json";

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Seed {
    schema: u32,
    torch: torch_profile::Torch,
    prepared: PreparedRuntime,
}

fn pin(value: &str) -> bool {
    value.len() == 40 && value.bytes().all(|b| b.is_ascii_hexdigit())
}

fn plan(comfy_ref: String, hardware: Option<Hardware>) -> Plan {
    Plan {
        id: uuid::Uuid::new_v4().to_string(),
        gguf_ref: Some(GGUF_REVISION.into()),
        preview_ref: Some(KJNODES_REVISION.into()),
        reopen_id: None,
        repair: None,
        request: Request {
            storage_path: ROOT.into(),
            backend: Backend::Nvidia,
            features: ["installer", "director", "forge", "refmods", "continuity"]
                .map(str::to_owned)
                .to_vec(),
            options: Options::default(),
            comfy_ref,
            folders: None,
            takeover: false,
        },
        steps: vec![],
        warnings: vec![],
        unsupported_options: vec![],
        can_execute: hardware.is_some(),
        hardware,
        torch: Some(torch_profile::modern_nvidia()),
    }
}

async fn prepare(comfy_ref: &str, node_ref: &str) -> Result<(), String> {
    if !pin(comfy_ref) || !pin(node_ref) {
        return Err("Both ComfyUI and DaSiWa revisions must be exact Git commit SHAs".into());
    }
    let git = git_path().ok_or("Git is unavailable")?;
    let root = validate_target(ROOT)?;
    create_owned_dir(&root).map_err(|e| e.to_string())?;
    prepare_dirs(&root)?;
    let inner = Arc::new(Mutex::new(Inner::default()));
    let cancel = Arc::new(AtomicBool::new(false));
    let plan = plan(comfy_ref.into(), None);
    eprintln!("DEAS cloud seed: preparing dependency-only runtime");
    let uv = bootstrap(&root, &inner, &cancel).await?;
    run(
        &uv,
        &["python", "install", "--managed-python", "--no-bin", "3.12"],
        &root,
        &root,
        &inner,
        &cancel,
    )
    .await?;
    let comfy = root.join("ComfyUI");
    let revision = checkout(&git, COMFY, comfy_ref, &comfy, &root, &inner, &cancel).await?;
    let prepared = prepare_packages(
        &plan, &git, &root, &uv, &comfy, revision, true, true, node_ref, &inner, &cancel,
    )
    .await?;
    if prepared.revision != comfy_ref || prepared.node_revision.as_deref() != Some(node_ref) {
        return Err("Prepared source revisions do not match the requested pins".into());
    }
    let seed = Seed {
        schema: 1,
        torch: torch_profile::modern_nvidia(),
        prepared,
    };
    write_owned_file(
        &root.join(SEED),
        &serde_json::to_vec_pretty(&seed).map_err(|e| e.to_string())?,
    )?;
    eprintln!("DEAS cloud seed: packages prepared; no GPU or generation verified");
    Ok(())
}

async fn finalize() -> Result<(), String> {
    let root = Path::new(ROOT);
    if root.join("deas-plan.json").symlink_metadata().is_ok()
        || root.join("deas-install.json").symlink_metadata().is_ok()
    {
        return Err("Existing or interrupted installation; refusing to overwrite manifests".into());
    }
    let seed: Seed =
        serde_json::from_slice(&crate::backend::read_owned(&root.join(SEED), 1024 * 1024)?)
            .map_err(|e| e.to_string())?;
    if seed.schema != 1 || seed.torch != torch_profile::modern_nvidia() {
        return Err("Incompatible seed schema or Torch profile".into());
    }
    let gpus = torch_profile::probe_all()?;
    let [gpu] = gpus.as_slice() else {
        return Err("Cloud seed requires exactly one visible NVIDIA GPU".into());
    };
    if torch_profile::select(&gpu.hardware())? != seed.torch {
        return Err("Live GPU requires a different Torch profile".into());
    }
    let git = git_path().ok_or("Git is unavailable")?;
    let inner = Arc::new(Mutex::new(Inner::default()));
    let cancel = Arc::new(AtomicBool::new(false));
    let comfy = root.join("ComfyUI");
    let prepared = seed.prepared;
    let node = prepared
        .node_revision
        .as_deref()
        .ok_or("Missing DaSiWa revision")?;
    if !pin(&prepared.revision) || !pin(node) {
        return Err("Invalid seed source pins".into());
    }
    for (dir, expected) in [
        (comfy.clone(), prepared.revision.as_str()),
        (node_target(&comfy, "ComfyUI-DaSiWa-Nodes")?, node),
        (node_target(&comfy, "ComfyUI-GGUF")?, GGUF_REVISION),
        (
            node_target(&comfy, "ComfyUI-HyperFlow-Flash")?,
            HYPERFLOW_REVISION,
        ),
        (node_target(&comfy, "ComfyUI-Dials")?, DIALS_REVISION),
        (node_target(&comfy, "ComfyUI-KJNodes")?, KJNODES_REVISION),
    ] {
        if head(&git, &dir, root, &inner, &cancel).await? != expected {
            return Err("Prepared checkout revision mismatch".into());
        }
    }
    if prepared.gguf_revision.as_deref() != Some(GGUF_REVISION)
        || prepared.hyperflow_revision.as_deref() != Some(HYPERFLOW_REVISION)
        || prepared.dials_revision.as_deref() != Some(DIALS_REVISION)
        || prepared.preview_revision.as_deref() != Some(KJNODES_REVISION)
    {
        return Err("Prepared pack metadata does not match native pins".into());
    }
    validate_gguf_sources(&comfy.join("custom_nodes/ComfyUI-GGUF"), GGUF_REVISION)?;
    validate_preview_sources(
        &comfy.join("custom_nodes/ComfyUI-KJNodes"),
        KJNODES_REVISION,
    )?;
    let plan = plan(prepared.revision.clone(), Some(gpu.hardware()));
    // Native install semantics: plan first, verified install manifest last. A failure
    // leaves an incomplete environment, not a silently approved or wiped environment.
    write_owned_file(
        &root.join("deas-plan.json"),
        &serde_json::to_vec_pretty(&plan).map_err(|e| e.to_string())?,
    )?;
    verify_prepared(&plan, root, &comfy, prepared, &inner, &cancel).await?;
    crate::backend::Approved::capture(&plan)?;
    eprintln!("DEAS cloud seed: live framework and node checks passed; generation not verified");
    Ok(())
}

/// No IPC or public HTTP endpoint; only exact command-line flags in cloud mode.
pub fn cloud_seed_cli() -> Option<Result<(), String>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let command = args.first()?.as_str();
    if !matches!(command, "--cloud-prepare-seed" | "--cloud-finalize-seed") {
        return None;
    }
    Some((|| {
        if std::env::var("DEAS_RUNPOD_CLOUD").as_deref() != Ok("1") {
            return Err("Cloud seed commands require explicit cloud mode".into());
        }
        if unsafe { libc::geteuid() } != 10001 {
            return Err("Cloud seed commands require the dedicated desktop UID".into());
        }
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .map_err(|e| e.to_string())?;
        match args.as_slice() {
            [flag, comfy, nodes] if flag == "--cloud-prepare-seed" => {
                runtime.block_on(prepare(comfy, nodes))
            }
            [flag] if flag == "--cloud-finalize-seed" => runtime.block_on(finalize()),
            _ => Err("Invalid cloud seed arguments".into()),
        }
    })())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preparation_never_grants_gpu_approval() {
        let plan = plan("a".repeat(40), None);
        assert!(!plan.can_execute);
        assert!(plan.hardware.is_none());
        assert_eq!(plan.torch, Some(torch_profile::modern_nvidia()));
        let live = Hardware {
            vendor: "NVIDIA".into(),
            name: "NVIDIA test GPU".into(),
            uuid: "GPU-fixture".into(),
            driver_version: "615.1".into(),
            compute_capability: "12.0".into(),
        };
        assert_eq!(plan.torch, Some(torch_profile::select(&live).unwrap()));
        assert_eq!(plan.torch.as_ref().unwrap().cuda.as_deref(), Some("13.4"));
        assert!(pin(&plan.request.comfy_ref));
        assert!(!pin("main"));
    }
}
