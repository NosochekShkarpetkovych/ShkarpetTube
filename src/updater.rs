//! In-app updates from the project's GitHub releases (pre-releases included).
use crate::api::http;
use crate::i18n::{t, tf};
use crate::store;
use crate::ui::{blocking, toast};
use gpui_kit::*;
use anyhow::{Context as _, Result, anyhow};
use serde_json::Value;
use std::sync::atomic::{AtomicBool, Ordering};

/// ShkarpetTube is a fork with its own release stream. Never install the parent's
/// binary as an app update: that would replace this fork's features and branding.
const REPO: &str = "NosochekShkarpetkovych/ShkarpetTube";
const RELEASE_REPOS: [&str; 1] = [REPO];
/// Reject unexpectedly large release assets before they can consume the user's disk.
const MAX_RELEASE_ASSET_SIZE: u64 = 2 * 1024 * 1024 * 1024;
pub const RELEASES_PAGE: &str = "https://github.com/NosochekShkarpetkovych/ShkarpetTube/releases";

#[derive(Clone, Debug)]
pub struct Release {
    pub tag: String,
    pub name: String,
    pub notes: String,
    pub page: String,
    pub prerelease: bool,
    /// installer (Windows) or archive (Linux) for this platform
    pub asset: Option<Asset>,
}

#[derive(Clone, Debug)]
pub struct Asset {
    pub name: String,
    pub url: String,
    pub size: u64,
    /// SHA-256 that GitHub reports for the file (lowercase hex)
    pub sha256: Option<String>,
}

#[derive(Clone, Debug, Default)]
pub enum Status {
    #[default]
    Idle,
    Checking,
    UpToDate,
    Available(Release),
    Downloading(Release, f32),
    Error(String),
}

#[derive(Default)]
pub struct Updates {
    pub status: Status,
}
impl Global for Updates {}

static BUSY: AtomicBool = AtomicBool::new(false);

pub fn current_version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

/// (major, minor, patch, stage, stage number). A plain release ranks above any
/// alpha / beta / rc of the same number.
fn parse_version(v: &str) -> (u64, u64, u64, u32, u64) {
    let v = v.trim().trim_start_matches(['v', 'V']);
    let (core, pre) = v.split_once('-').unwrap_or((v, ""));
    let mut n = core.split('.').map(|p| p.parse::<u64>().unwrap_or(0));
    let (a, b, c) = (n.next().unwrap_or(0), n.next().unwrap_or(0), n.next().unwrap_or(0));
    let pre = pre.to_ascii_lowercase();
    let stage = if pre.is_empty() {
        9
    } else if pre.starts_with("rc") {
        3
    } else if pre.starts_with("beta") {
        2
    } else if pre.starts_with("alpha") {
        1
    } else {
        0
    };
    let num = pre.chars().filter(|c| c.is_ascii_digit()).collect::<String>().parse().unwrap_or(0);
    (a, b, c, stage, num)
}

pub fn is_newer(tag: &str, current: &str) -> bool {
    parse_version(tag) > parse_version(current)
}

fn pick_asset(assets: &[Value]) -> Option<Asset> {
    let want = |name: &str| {
        let n = name.to_ascii_lowercase();
        if cfg!(windows) {
            n.ends_with(".exe") && n.contains("setup")
        } else {
            n.contains("linux") && (n.ends_with(".tar.gz") || n.ends_with(".appimage"))
        }
    };
    assets.iter().find_map(|a| {
        let name = a.get("name")?.as_str()?;
        if !want(name) {
            return None;
        }
        let url = a.get("browser_download_url")?.as_str()?;
        // only files of this project's releases, saved under a plain file name
        let plain = !name.is_empty() && !name.contains(['/', '\\', ':']) && !name.starts_with('.');
        let ours = RELEASE_REPOS.iter().any(|repo| url.starts_with(&format!("https://github.com/{repo}/releases/download/")));
        if !plain || !ours {
            return None;
        }
        let size = a.get("size").and_then(Value::as_u64)?;
        if size == 0 || size > MAX_RELEASE_ASSET_SIZE {
            return None;
        }
        let sha256 = a
            .get("digest")
            .and_then(Value::as_str)
            .and_then(|d| d.strip_prefix("sha256:"))
            .filter(|h| h.len() == 64 && h.bytes().all(|b| b.is_ascii_hexdigit()))
            .map(str::to_ascii_lowercase)?;
        Some(Asset { name: name.to_string(), url: url.to_string(), size, sha256: Some(sha256) })
    })
}

/// SHA-256 of a file, as lowercase hex.
pub(crate) fn file_sha256(path: &std::path::Path) -> Result<String> {
    use sha2::{Digest, Sha256};
    use std::io::Read;
    let mut f = std::fs::File::open(path)?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 256 * 1024];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(h.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

#[derive(Debug)]
struct NoPublishedReleases;

impl std::fmt::Display for NoPublishedReleases {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("no published ShkarpetTube releases")
    }
}

impl std::error::Error for NoPublishedReleases {}

/// Pick the highest published tag and ignore drafts. Pre-releases remain eligible,
/// matching this project's update policy.
fn newest_release(list: &[Value]) -> Option<(String, &Value)> {
    list.iter()
        .filter(|release| !release.get("draft").and_then(Value::as_bool).unwrap_or(false))
        .filter_map(|release| Some((release.get("tag_name")?.as_str()?.to_string(), release)))
        .max_by(|a, b| parse_version(&a.0).cmp(&parse_version(&b.0)))
}

/// The newest published ShkarpetTube release, if it is newer than this build.
pub fn check() -> Result<Option<Release>> {
    let v = http::get_json(&format!("https://api.github.com/repos/{REPO}/releases?per_page=15"))?;
    let list = v.as_array().ok_or_else(|| anyhow!("unexpected reply from GitHub"))?;
    let Some((tag, r)) = newest_release(list) else {
        return Err(NoPublishedReleases.into());
    };
    if !is_newer(&tag, current_version()) {
        return Ok(None);
    }
    let s = |k: &str| r.get(k).and_then(Value::as_str).unwrap_or_default().to_string();
    Ok(Some(Release {
        name: Some(s("name")).filter(|n| !n.is_empty()).unwrap_or_else(|| tag.clone()),
        tag,
        notes: s("body"),
        page: s("html_url"),
        prerelease: r.get("prerelease").and_then(Value::as_bool).unwrap_or(false),
        asset: r.get("assets").and_then(Value::as_array).and_then(|a| pick_asset(a)),
    }))
}

fn set_status(st: Status, cx: &mut App) {
    cx.default_global::<Updates>().status = st;
    cx.refresh_windows();
}

/// Checks GitHub. `manual` reports "up to date" and errors; the startup check stays
/// quiet unless there is something new (and not skipped).
pub fn check_now(manual: bool, cx: &mut App) {
    if matches!(cx.default_global::<Updates>().status, Status::Downloading(_, _)) || BUSY.swap(true, Ordering::SeqCst) {
        return;
    }
    set_status(Status::Checking, cx);
    cx.spawn(async move |cx| {
        let res = blocking(check).await;
        BUSY.store(false, Ordering::SeqCst);
        let _ = cx.update(|cx| match res {
            Ok(Some(rel)) => {
                let skipped = store::kv_get("update_skip").as_deref() == Some(rel.tag.as_str());
                set_status(Status::Available(rel.clone()), cx);
                if manual || !skipped {
                    show_dialog(cx);
                }
            }
            Ok(None) => {
                set_status(Status::UpToDate, cx);
                if manual {
                    toast(cx, tf!("ShkarpetTube {0} is the latest version", current_version()));
                }
            }
            Err(e) => {
                let no_releases = e.downcast_ref::<NoPublishedReleases>().is_some();
                set_status(if manual && !no_releases { Status::Error(e.to_string()) } else { Status::Idle }, cx);
                if manual {
                    let message = if no_releases {
                        t("No published releases for ShkarpetTube yet").to_string()
                    } else {
                        tf!("Could not check for updates: {0}", e)
                    };
                    toast(cx, message);
                }
            }
        });
    })
    .detach();
}

/// Startup check, a few seconds after launch. Also cleans up any previously
/// downloaded installer if `delete_installer_after_update` is enabled.
pub fn check_on_startup(cx: &mut App) {
    if store::settings_snapshot().delete_installer_after_update {
        let dir = store::data_dir().join("update");
        if dir.exists() {
            std::thread::spawn(move || {
                let _ = std::fs::remove_dir_all(&dir);
            });
        }
    }
    if !store::settings_snapshot().check_updates {
        return;
    }
    cx.spawn(async move |cx| {
        cx.background_executor().timer(std::time::Duration::from_secs(6)).await;
        let _ = cx.update(|cx| check_now(false, cx));
    })
    .detach();
}

fn show_dialog(cx: &mut App) {
    if let Some(w) = cx.active_window().or_else(|| cx.windows().into_iter().next()) {
        let _ = w.update(cx, |_, window, cx| crate::ui::app::open_dialog(crate::ui::app::Dialog::Update, window, cx));
    }
}

pub fn skip(cx: &mut App) {
    if let Status::Available(r) = &cx.default_global::<Updates>().status {
        store::kv_set("update_skip", &r.tag);
    }
}

const MAX_ATTESTATION_API_RESPONSE_BYTES: usize = 1024 * 1024;
const MAX_ATTESTATION_BYTES: usize = 16 * 1024 * 1024;
const SLSA_PROVENANCE_V1: &str = "https://slsa.dev/provenance/v1";
const GITHUB_ACTIONS_ISSUER: &str = "https://token.actions.githubusercontent.com";

fn expected_provenance_identity(tag: &str) -> String {
    format!("https://github.com/{REPO}/.github/workflows/release.yml@refs/tags/{tag}")
}

fn statement_has_expected_subject(statement: &Value, asset_name: &str, sha256: &str) -> bool {
    if statement.get("_type").and_then(Value::as_str)
        != Some("https://in-toto.io/Statement/v1")
        || statement.get("predicateType").and_then(Value::as_str) != Some(SLSA_PROVENANCE_V1)
    {
        return false;
    }
    statement.get("subject").and_then(Value::as_array).is_some_and(|subjects| {
        subjects.iter().any(|subject| {
            let name_matches = subject.get("name").and_then(Value::as_str).is_some_and(|name| {
                name == asset_name || name == format!("dist/{asset_name}")
            });
            let digest_matches = subject
                .pointer("/digest/sha256")
                .and_then(Value::as_str)
                .is_some_and(|digest| digest.eq_ignore_ascii_case(sha256));
            name_matches && digest_matches
        })
    })
}

fn fetch_attestation_bundle(bundle_url: &str) -> Result<sigstore_verify::types::Bundle> {
    let parsed = url::Url::parse(bundle_url).context("invalid GitHub attestation bundle URL")?;
    anyhow::ensure!(
        parsed.scheme() == "https"
            && parsed.username().is_empty()
            && parsed.password().is_none()
            && parsed.fragment().is_none()
            && parsed.host_str().is_some_and(|host| host.ends_with(".blob.core.windows.net"))
            && parsed.path().contains("/attestations/"),
        "GitHub returned an unexpected attestation storage URL"
    );

    // GitHub's public attestation API returns a short-lived, raw-Snappy compressed
    // JSON bundle URL. Never send API cookies or credentials to blob storage.
    let compressed = http::get_bytes_limited_no_redirect(bundle_url, &[], MAX_ATTESTATION_BYTES)?;
    let decoded_len = snap::raw::decompress_len(&compressed)
        .context("invalid compressed GitHub attestation bundle")?;
    anyhow::ensure!(decoded_len <= MAX_ATTESTATION_BYTES, "attestation bundle exceeds size limit");
    let json = snap::raw::Decoder::new()
        .decompress_vec(&compressed)
        .context("could not decompress GitHub attestation bundle")?;
    anyhow::ensure!(json.len() <= MAX_ATTESTATION_BYTES, "attestation bundle exceeds size limit");
    let json = std::str::from_utf8(&json).context("attestation bundle is not UTF-8 JSON")?;
    sigstore_verify::types::Bundle::from_json(json).context("invalid Sigstore attestation bundle")
}

fn verify_release_provenance(path: &std::path::Path, tag: &str, asset_name: &str, sha256: &str) -> Result<()> {
    let api = format!(
        "https://api.github.com/repos/{REPO}/attestations/sha256:{sha256}?predicate_type=provenance&per_page=20"
    );
    let response_bytes = http::get_bytes_limited_no_redirect(
        &api,
        &[
            ("Accept", "application/vnd.github+json"),
            ("X-GitHub-Api-Version", "2026-03-10"),
            ("User-Agent", "ShkarpetTube-Updater"),
        ],
        MAX_ATTESTATION_API_RESPONSE_BYTES,
    )
    .context("could not retrieve GitHub build provenance")?;
    let response: Value = serde_json::from_slice(&response_bytes)
        .context("GitHub returned invalid attestation JSON")?;
    let attestations = response
        .get("attestations")
        .and_then(Value::as_array)
        .ok_or_else(|| anyhow!("GitHub did not return build-provenance attestations"))?;
    anyhow::ensure!(!attestations.is_empty(), "GitHub has no build-provenance attestation for this installer");

    // This repository is public: GitHub signs public-repository attestations
    // in Sigstore's Public Good Instance, including SCT and public Rekor evidence.
    let trusted_root = sigstore_verify::trust_root::TrustedRoot::from_embedded(
        sigstore_verify::trust_root::SigstoreInstance::PublicGood,
    )
    .context("could not load Sigstore's public-good trust root")?;
    let verifier = sigstore_verify::Verifier::new(&trusted_root)
        .context("could not initialize the Sigstore verifier")?;
    let identity = expected_provenance_identity(tag);
    // Do not skip SCT or transparency-log verification: this is a public
    // repository and its attestations must validate against the public Sigstore
    // trust root and public transparency evidence.
    let policy = sigstore_verify::VerificationPolicy::new(&identity, GITHUB_ACTIONS_ISSUER);

    let mut last_error = None;
    for attestation in attestations {
        let Some(bundle_url) = attestation.get("bundle_url").and_then(Value::as_str) else {
            continue;
        };
        let result = (|| -> Result<()> {
            let bundle = fetch_attestation_bundle(bundle_url)?;
            verifier
                .verify_reader(std::fs::File::open(path)?, &bundle, &policy)
                .context("Sigstore signature, certificate or artifact digest did not verify")?;
            let payload = match &bundle.content {
                sigstore_verify::types::SignatureContent::DsseEnvelope(envelope) => envelope.payload.as_bytes(),
                _ => anyhow::bail!("unsupported attestation signature content"),
            };
            let statement: Value = serde_json::from_slice(payload)
                .context("attestation does not contain a valid in-toto statement")?;
            anyhow::ensure!(
                statement_has_expected_subject(&statement, asset_name, sha256),
                "attestation does not name this installer and its SHA-256 digest"
            );
            Ok(())
        })();
        match result {
            Ok(()) => return Ok(()),
            Err(error) => last_error = Some(error),
        }
    }
    Err(last_error.unwrap_or_else(|| anyhow!("GitHub did not provide a usable Sigstore bundle")))
        .context("installer provenance verification failed")
}

/// Downloads the new version and starts installing it. On Windows the installer
/// runs silently, replaces the app and opens it again.
pub fn install(cx: &mut App) {
    let rel = match &cx.default_global::<Updates>().status {
        Status::Available(r) => r.clone(),
        _ => return,
    };
    let Some(Asset { name, url, size, sha256 }) = rel.asset.clone().filter(|_| cfg!(windows)) else {
        // no installer for this platform: the release page has the downloads
        let _ = open::that(&rel.page);
        return;
    };
    set_status(Status::Downloading(rel.clone(), 0.0), cx);
    let progress = std::sync::Arc::new(parking_lot::Mutex::new(0.0f32));
    let p2 = progress.clone();
    let result: std::sync::Arc<parking_lot::Mutex<Option<Result<std::path::PathBuf>>>> = Default::default();
    let r2 = result.clone();
    // Keep the release metadata available to the UI progress task after this worker starts.
    let provenance_tag = rel.tag.clone();
    std::thread::spawn(move || {
        let res = (|| -> Result<std::path::PathBuf> {
            // the app's own folder, not a predictable path in a shared temp folder
            let dir = crate::store::data_dir().join("update");
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir)?;
            let path = dir.join(&name);
            let mut f = std::fs::File::create(&path)?;
            let download = http::download_to(&url, &mut f, |done, total| {
                if done > size || total.is_some_and(|reported| reported != size) {
                    return false;
                }
                *p2.lock() = (done as f32 / size as f32).min(1.0);
                true
            });
            drop(f);
            if let Err(error) = download {
                let _ = std::fs::remove_file(&path);
                return Err(error).context("download failed");
            }
            let downloaded_size = match std::fs::metadata(&path) {
                Ok(metadata) => metadata.len(),
                Err(error) => {
                    let _ = std::fs::remove_file(&path);
                    return Err(error).context("could not inspect the downloaded installer");
                }
            };
            if downloaded_size != size {
                let _ = std::fs::remove_file(&path);
                anyhow::bail!("the download is incomplete");
            }
            // the installer runs only if it is exactly the file GitHub has on the release
            let Some(want) = sha256 else {
                let _ = std::fs::remove_file(&path);
                anyhow::bail!("GitHub gave no checksum for the installer. Download it from the releases page");
            };
            let actual = match file_sha256(&path) {
                Ok(hash) => hash,
                Err(error) => {
                    let _ = std::fs::remove_file(&path);
                    return Err(error).context("could not verify the downloaded installer");
                }
            };
            if actual != want {
                let _ = std::fs::remove_file(&path);
                anyhow::bail!("the download doesn't match the release's checksum");
            }
            if let Err(error) = verify_release_provenance(&path, &provenance_tag, &name, &actual) {
                let _ = std::fs::remove_file(&path);
                return Err(error).context("the installer was not started");
            }
            Ok(path)
        })();
        *r2.lock() = Some(res);
    });
    cx.spawn(async move |cx| {
        let res = loop {
            cx.background_executor().timer(std::time::Duration::from_millis(250)).await;
            if let Some(r) = result.lock().take() {
                break r;
            }
            let p = *progress.lock();
            let rel2 = rel.clone();
            cx.update(|cx| set_status(Status::Downloading(rel2, p), cx));
        };
        cx.update(|cx| match res {
            Ok(path) => run_installer(&path, rel, cx),
            Err(e) => {
                set_status(Status::Available(rel), cx);
                toast(cx, tf!("Update failed: {0}", e));
            }
        });
    })
    .detach();
}

fn installer_command(path: &std::path::Path, executable: Option<&std::path::Path>) -> std::process::Command {
    let mut command = std::process::Command::new(path);
    command.args(["/SP-", "/SILENT", "/SUPPRESSMSGBOXES", "/NORESTART", "/CLOSEAPPLICATIONS", "/RESTARTAPPLICATIONS"]);
    if let Some(dir) = executable.and_then(portable_dir) {
        let mut destination = std::ffi::OsString::from("/DIR=");
        destination.push(&dir);
        command.arg("/PORTABLEUPDATE=1").arg(destination);
    }
    command
}

fn portable_dir(executable: &std::path::Path) -> Option<&std::path::Path> {
    let dir = executable.parent()?;
    let name = executable.file_name()?.to_str()?;
    let portable = dir.join("streamtube.portable").is_file() || dir.join("README.md").is_file();
    (name.eq_ignore_ascii_case("streamtube.exe") && portable && dir.join("libmpv-2.dll").is_file()).then_some(dir)
}

fn run_installer(path: &std::path::Path, rel: Release, cx: &mut App) {
    let executable = std::env::current_exe().ok();
    let mut command = installer_command(path, executable.as_deref());
    match command.spawn() {
        Ok(_) => {
            store::kv_set("update_skip", "");
            crate::flush_watch_history(cx);
            cx.quit();
        }
        Err(e) => {
            set_status(Status::Available(rel), cx);
            toast(cx, tf!("Could not start the installer: {0}", e));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{installer_command, is_newer, newest_release, pick_asset};
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};

    /// Unique, automatically cleaned test directory; never writes into the shared
    /// application test-data directory or leaves fixtures behind.
    struct TestTempDir(PathBuf);

    impl TestTempDir {
        fn new() -> Self {
            static NEXT: AtomicU64 = AtomicU64::new(0);
            loop {
                let path = std::env::temp_dir().join(format!(
                    "shkarpettube-updater-test-{}-{}",
                    std::process::id(),
                    NEXT.fetch_add(1, Ordering::Relaxed)
                ));
                match std::fs::create_dir(&path) {
                    Ok(()) => return Self(path),
                    Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
                    Err(error) => panic!("could not create updater test directory: {error}"),
                }
            }
        }
    }

    impl Drop for TestTempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn portable_update_targets_the_running_copy() {
        let temp = TestTempDir::new();
        let dir = temp.0.join("portable");
        std::fs::create_dir_all(&dir).unwrap();
        let executable = dir.join("streamtube.exe");
        let setup = std::path::Path::new("update-setup.exe");
        std::fs::write(dir.join("libmpv-2.dll"), []).unwrap();
        assert!(!installer_command(setup, Some(&executable)).get_args().any(|arg| arg == "/PORTABLEUPDATE=1"));

        let marker = dir.join("streamtube.portable");
        std::fs::write(&marker, []).unwrap();
        let marked_command = installer_command(setup, Some(&executable));
        assert!(marked_command.get_args().any(|arg| arg == "/PORTABLEUPDATE=1"));

        std::fs::remove_file(&marker).unwrap();
        // ZIPs released before the marker shipped include the README.
        std::fs::write(dir.join("README.md"), []).unwrap();
        let legacy_command = installer_command(setup, Some(&executable));
        let mut destination = std::ffi::OsString::from("/DIR=");
        destination.push(&dir);
        assert!(legacy_command.get_args().any(|arg| arg == "/PORTABLEUPDATE=1"));
        assert!(legacy_command.get_args().any(|arg| arg == destination));
    }
    #[test]
    fn uninstaller_only_removes_an_empty_install_directory() {
        let script = include_str!("../installer/streamtube.iss");
        assert!(script.contains("Uninstallable=not IsPortableUpdate"));
        assert!(script.contains("Type: dirifempty; Name: \"{app}\""));
        assert!(!script.contains("Type: filesandordirs; Name: \"{app}\""));
    }

    #[test]
    fn provenance_policy_is_bound_to_this_repository_workflow_and_tag() {
        assert_eq!(
            super::expected_provenance_identity("v1.2.3"),
            "https://github.com/NosochekShkarpetkovych/ShkarpetTube/.github/workflows/release.yml@refs/tags/v1.2.3"
        );
        assert_ne!(
            super::expected_provenance_identity("v1.2.3"),
            super::expected_provenance_identity("v1.2.4")
        );
    }

    #[test]
    fn provenance_statement_must_match_predicate_filename_and_sha256() {
        let statement = serde_json::json!({
            "_type": "https://in-toto.io/Statement/v1",
            "predicateType": "https://slsa.dev/provenance/v1",
            "subject": [{
                "name": "dist/ShkarpetTube-setup.exe",
                "digest": { "sha256": "ab".repeat(32) }
            }],
            "predicate": {}
        });
        let hash = "ab".repeat(32);
        assert!(super::statement_has_expected_subject(&statement, "ShkarpetTube-setup.exe", &hash));
        assert!(!super::statement_has_expected_subject(&statement, "different-setup.exe", &hash));
        assert!(!super::statement_has_expected_subject(&statement, "ShkarpetTube-setup.exe", &"cd".repeat(32)));
        let mut wrong_predicate = statement.clone();
        wrong_predicate["predicateType"] = serde_json::json!("https://slsa.dev/provenance/v0.2");
        assert!(!super::statement_has_expected_subject(&wrong_predicate, "ShkarpetTube-setup.exe", &hash));
    }

    #[test]
    fn versions() {
        assert!(is_newer("v0.1.0", "0.1.0-alpha"));
        assert!(is_newer("v0.1.0-beta", "0.1.0-alpha"));
        assert!(is_newer("v0.1.0-alpha.2", "0.1.0-alpha"));
        assert!(is_newer("v0.2.0-alpha", "0.1.0"));
        assert!(!is_newer("v0.1.0-alpha", "0.1.0-alpha"));
        assert!(!is_newer("v0.1.0-alpha", "0.1.0"));
    }

    #[test]
    fn assets_are_only_accepted_from_shkarpettube_releases_with_a_checksum() {
        let ext = if cfg!(windows) { "setup.exe" } else { "linux-x86_64.tar.gz" };
        let asset = |name: &str, url: &str| {
            serde_json::json!({ "name": name, "browser_download_url": url, "size": 5, "digest": format!("sha256:{}", "AB".repeat(32)) })
        };
        let good = format!("ShkarpetTube-1.0.0-{ext}");
        assert_eq!(super::REPO, "NosochekShkarpetkovych/ShkarpetTube");
        let own_url = format!("https://github.com/{}/releases/download/v1.0.0/{good}", super::REPO);
        let ok = pick_asset(&[asset(&good, &own_url)]).unwrap();
        assert_eq!(ok.sha256.as_deref(), Some("ab".repeat(32).as_str()));

        let mut no_digest = asset(&good, &own_url);
        no_digest.as_object_mut().unwrap().remove("digest");
        assert!(pick_asset(&[no_digest]).is_none());
        let mut invalid_digest = asset(&good, &own_url);
        invalid_digest["digest"] = serde_json::json!("sha256:short");
        assert!(pick_asset(&[invalid_digest]).is_none());

        // A fork must never replace itself with an upstream or unrelated binary.
        for other_repo in [
            "Avaneesh-Inamdar/Stream-Tube-Desktop",
            "StreamTubeProject/Stream-Tube-Desktop",
            "someone/else",
        ] {
            let url = format!("https://github.com/{other_repo}/releases/download/v1.0.0/{good}");
            assert!(pick_asset(&[asset(&good, &url)]).is_none(), "{other_repo}");
        }
        assert!(pick_asset(&[asset(&format!("..\\{good}"), &own_url)]).is_none());
    }

    #[test]
    fn oversized_or_size_unknown_release_assets_are_rejected() {
        let name = "ShkarpetTube-1.0.0-setup.exe";
        let url = format!("https://github.com/{}/releases/download/v1.0.0/{name}", super::REPO);
        let asset = |size| serde_json::json!({
            "name": name,
            "browser_download_url": url,
            "size": size,
            "digest": format!("sha256:{}", "ab".repeat(32))
        });

        let mut missing = asset(5);
        missing.as_object_mut().unwrap().remove("size");
        assert!(pick_asset(&[missing]).is_none());
        assert!(pick_asset(&[asset(0)]).is_none());
        assert!(pick_asset(&[asset(super::MAX_RELEASE_ASSET_SIZE + 1)]).is_none());
        assert!(pick_asset(&[asset(super::MAX_RELEASE_ASSET_SIZE)]).is_some());
    }

    #[test]
    fn release_feed_ignores_drafts_and_empty_feed_is_not_latest() {
        assert!(newest_release(&[]).is_none());
        let releases = vec![
            serde_json::json!({ "tag_name": "v9.0.0", "draft": true }),
            serde_json::json!({ "tag_name": "v1.0.6", "draft": false }),
            serde_json::json!({ "tag_name": "v1.0.7", "draft": false }),
        ];
        let (tag, _) = newest_release(&releases).unwrap();
        assert_eq!(tag, "v1.0.7");
    }
}
