//! RunPod-only pinned H3 review. Transfers use the normal confirmed download queue.
use super::*;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Review {
    plans: Vec<DownloadPlan>,
    verified_files: Vec<String>,
    missing_bytes: u64,
    available_bytes: u64,
}

#[cfg(target_os = "linux")]
mod linux {
    use super::*;
    use std::io::Read;
    use std::os::fd::{AsRawFd, FromRawFd};
    use std::os::unix::fs::MetadataExt;

    const ROOT: &str = "/workspace/deas/environment";
    const LICENSE: &str = "MiniMax H3 Community License Agreement";
    const DATA: &str = include_str!("../../../deploy/runpod/models/h3-profiles.json");

    #[derive(Deserialize)]
    struct Manifest {
        schema: u32,
        models: Vec<Model>,
        profiles: Vec<Profile>,
    }
    #[derive(Clone, Deserialize)]
    struct Model {
        id: String,
        repo: String,
        revision: String,
        path: String,
        directory: String,
        bytes: u64,
        sha256: String,
    }
    #[derive(Deserialize)]
    struct Profile {
        id: String,
        files: Vec<String>,
    }

    impl Model {
        fn name(&self) -> Result<&str, String> {
            let name = self.path.rsplit('/').next().ok_or("Missing filename")?;
            safe_name(name)?;
            Ok(name)
        }

        fn url(&self, action: &str) -> String {
            format!(
                "https://huggingface.co/{}/{}/{}/{}",
                self.repo, action, self.revision, self.path
            )
        }

        fn validate(&self) -> Result<(), String> {
            if !matches!(
                self.repo.as_str(),
                "VideoRebirthAI/hyperflow-h3-flash" | "Comfy-Org/MiniMax-H3"
            ) || !matches!(
                self.directory.as_str(),
                "diffusion_models" | "text_encoders" | "vae"
            ) || self.revision.len() != 40
                || !self.revision.bytes().all(|b| b.is_ascii_hexdigit())
                || self.bytes == 0
            {
                return Err("Invalid bundled H3 model identity".into());
            }
            for segment in self.path.split('/') {
                safe_name(segment)?;
            }
            validate_metadata(Some(&self.sha256), Some(LICENSE), Some(self.bytes))?;
            Ok(())
        }

        fn resource(&self) -> Result<Resource, String> {
            let name = self.name()?.to_string();
            Ok(Resource {
                id: format!("cloud-h3:{}", self.id),
                label: name.clone(),
                kind: "model".into(),
                url: Some(self.url("resolve")),
                size: Some(self.bytes),
                sha256: Some(self.sha256.clone()),
                downloadable: true,
                locator: Some(name),
                license: Some(LICENSE.into()),
                preview: None,
                category: Some(self.directory.clone()),
                auth: false,
                nsfw: false,
                base: Some("MiniMax H3".into()),
                published_at: None,
                version: Some(self.revision.clone()),
                variant: None,
            })
        }
    }

    fn select(id: &str) -> Result<Vec<Model>, String> {
        let manifest: Manifest = serde_json::from_str(DATA).map_err(|e| e.to_string())?;
        if manifest.schema != 1 {
            return Err("Unsupported H3 profile schema".into());
        }
        let profile = manifest
            .profiles
            .iter()
            .find(|p| p.id == id)
            .ok_or("Unknown H3 profile")?;
        if profile.files.len() != 4 {
            return Err("Unexpected H3 profile size".into());
        }
        let mut seen = HashSet::new();
        profile
            .files
            .iter()
            .map(|id| {
                if !seen.insert(id) {
                    return Err("Duplicate H3 resource".into());
                }
                let model = manifest
                    .models
                    .iter()
                    .find(|m| &m.id == id)
                    .ok_or("Missing H3 model")?;
                model.validate()?;
                Ok(model.clone())
            })
            .collect()
    }

    // Never follow links or trust a matching filename. A wrong existing file is an
    // explicit conflict; the profile cannot replace it. Run hashing off the UI thread.
    fn existing(anchor: &fs::Anchor, model: &Model) -> Result<bool, String> {
        let name = model.name()?;
        if anchor.absent(name).is_ok() {
            return Ok(false);
        }
        let name_c = std::ffi::CString::new(name).map_err(|_| "Invalid filename")?;
        let fd = unsafe {
            libc::openat(
                anchor.0.as_raw_fd(),
                name_c.as_ptr(),
                libc::O_RDONLY | libc::O_NOFOLLOW | libc::O_NONBLOCK | libc::O_CLOEXEC,
            )
        };
        if fd < 0 {
            return Err(format!("Existing H3 file cannot be safely opened: {name}"));
        }
        let mut file = unsafe { std::fs::File::from_raw_fd(fd) };
        let before = file.metadata().map_err(|e| e.to_string())?;
        if !before.is_file()
            || before.uid() != unsafe { libc::geteuid() }
            || before.mode() & 0o022 != 0
            || before.nlink() != 1
            || before.len() != model.bytes
        {
            return Err(format!("Existing H3 file conflicts with profile: {name}"));
        }
        let mut hash = Sha256::new();
        let mut buffer = vec![0; 8 * 1024 * 1024];
        let mut count = 0u64;
        loop {
            let n = file.read(&mut buffer).map_err(|e| e.to_string())?;
            if n == 0 {
                break;
            }
            count += n as u64;
            if count > model.bytes {
                return Err(format!("Existing H3 file changed: {name}"));
            }
            hash.update(&buffer[..n]);
        }
        let after = file.metadata().map_err(|e| e.to_string())?;
        if count != model.bytes
            || !format!("{:x}", hash.finalize()).eq_ignore_ascii_case(&model.sha256)
            || before.modified().ok() != after.modified().ok()
        {
            return Err(format!("Existing H3 file SHA-256 mismatch: {name}"));
        }
        Ok(true)
    }

    fn pointer_matches(text: &str, model: &Model) -> bool {
        let mut lines = text.lines();
        lines.next() == Some("version https://git-lfs.github.com/spec/v1")
            && text
                .lines()
                .any(|l| l == format!("oid sha256:{}", model.sha256))
            && text.lines().any(|l| l == format!("size {}", model.bytes))
    }

    async fn check_pointer(
        client: &reqwest::Client,
        provider: &Provider,
        model: &Model,
        header: Option<HeaderValue>,
    ) -> Result<(), String> {
        let cancel = AtomicBool::new(false);
        // raw, not resolve: verify only the small Git LFS pointer. No model bytes
        // may be downloaded as part of review.
        let mut response =
            fetch(client, provider, &model.url("raw"), header, &cancel, None).await?;
        let mut bytes = Vec::new();
        while let Some(chunk) = response.chunk().await.map_err(|_| network_error())? {
            if bytes.len().saturating_add(chunk.len()) > 4096 {
                return Err("H3 source did not return a bounded Git LFS pointer".into());
            }
            bytes.extend_from_slice(&chunk);
        }
        if !std::str::from_utf8(&bytes).is_ok_and(|s| pointer_matches(s, model)) {
            return Err(format!(
                "H3 immutable source pointer does not match: {}",
                model.id
            ));
        }
        Ok(())
    }

    pub(super) async fn review(
        engine: &DownloadEngine,
        install: &crate::install::Engine,
        auth: &AuthState,
        profile: String,
        license_accepted: bool,
        authenticated: bool,
    ) -> Result<Review, String> {
        if std::env::var("DEAS_RUNPOD_CLOUD").as_deref() != Ok("1") || !license_accepted {
            return Err(
                "Cloud mode and explicit model license/territory acceptance required".into(),
            );
        }
        let approved = install
            .approved_plan()
            .ok_or("Open the checked cloud environment first")?;
        if approved.request.storage_path != ROOT {
            return Err("H3 profiles require the checked dedicated cloud environment".into());
        }
        let models_root = Path::new(ROOT).join("ComfyUI/models");
        if crate::settings::read(Path::new(ROOT))?
            .models
            .is_some_and(|p| Path::new(&p) != models_root)
        {
            return Err("H3 profile requires the default managed model folder; custom folders are not modified".into());
        }
        let models = select(&profile)?;
        let provider = engine.catalog()?.provider("huggingface")?.clone();
        let header = credential(auth, &provider, authenticated)?;
        let client = client_for(false, Some(Duration::from_secs(30)))?;
        // Check the immutable metadata even if the candidate is already present.
        for model in &models {
            check_pointer(&client, &provider, model, header.clone()).await?;
        }
        let (missing, verified_files, available_bytes) =
            tauri::async_runtime::spawn_blocking(move || {
                let root = fs::Anchor::open(&models_root)?;
                root.writable()?;
                let available = root.available_bytes()?;
                let mut missing = Vec::new();
                let mut verified = Vec::new();
                let mut total = 0u64;
                for model in models {
                    let target = models_root.join(&model.directory);
                    let anchor = fs::Anchor::open(&target)?;
                    anchor.writable()?;
                    if anchor.0.metadata().map_err(|e| e.to_string())?.dev()
                        != root.0.metadata().map_err(|e| e.to_string())?.dev()
                    {
                        return Err("H3 profile requires a single model filesystem".into());
                    }
                    if existing(&anchor, &model)? {
                        verified.push(model.name()?.to_owned());
                    } else {
                        total = total.saturating_add(model.bytes);
                        missing.push((target, model));
                    }
                }
                cloud_capacity(root.available_bytes()?, total)?;
                Ok::<_, String>((missing, verified, available))
            })
            .await
            .map_err(|e| e.to_string())??;

        let mut groups: std::collections::BTreeMap<PathBuf, Vec<Resource>> = Default::default();
        let mut missing_bytes = 0u64;
        for (target, model) in missing {
            missing_bytes += model.bytes;
            groups.entry(target).or_default().push(model.resource()?);
        }
        {
            let mut i = engine
                .inner
                .lock()
                .map_err(|_| "Download state unavailable")?;
            if i.worker
                || i.jobs.iter().any(|job| {
                    job.state != "succeeded"
                        && job
                            .resources
                            .iter()
                            .any(|res| res.id.starts_with("cloud-h3:"))
                })
            {
                return Err("Resume or clear the previous H3 queue in Library before reviewing a new profile".into());
            }
            // Register only bundled, pointer-verified data with the existing planner.
            for resources in groups.values() {
                for resource in resources {
                    validate_resource(&provider, resource)?;
                    i.known.insert(
                        (provider.id.clone(), resource.id.clone()),
                        (resource.clone(), providers::filename(resource)?),
                    );
                }
            }
        }
        let mut plans = Vec::new();
        for (target, resources) in groups {
            plans.push(engine.plan(PlanRequest {
                provider_id: provider.id.clone(),
                resources,
                parent_path: target.to_string_lossy().into_owned(),
                folder_name: String::new(),
                authenticated,
            })?);
        }
        Ok(Review {
            plans,
            verified_files,
            missing_bytes,
            available_bytes,
        })
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn profile_requires_immutable_pointer_identity() {
            let models = select("h3-balanced").unwrap();
            assert_eq!(models.len(), 4);
            let model = &models[0];
            let pointer = format!(
                "version https://git-lfs.github.com/spec/v1\noid sha256:{}\nsize {}\n",
                model.sha256, model.bytes
            );
            assert!(pointer_matches(&pointer, model));
            assert!(!pointer_matches(&pointer.replace("size ", "other "), model));
            assert!(select("arbitrary").is_err());
            assert!(model.url("resolve").contains(&model.revision));
        }
    }
}

#[tauri::command]
pub async fn native_download_cloud_h3_plan(
    engine: tauri::State<'_, DownloadEngine>,
    install: tauri::State<'_, crate::install::Engine>,
    auth: tauri::State<'_, AuthState>,
    profile: String,
    license_accepted: bool,
    authenticated: bool,
) -> Result<Review, String> {
    #[cfg(target_os = "linux")]
    {
        linux::review(
            &engine,
            &install,
            &auth,
            profile,
            license_accepted,
            authenticated,
        )
        .await
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (
            engine,
            install,
            auth,
            profile,
            license_accepted,
            authenticated,
        );
        Err("H3 cloud profiles require Linux RunPod mode".into())
    }
}
