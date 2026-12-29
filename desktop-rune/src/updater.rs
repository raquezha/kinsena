//! Ed25519-verified self-updater for Kinsena desktop (Rune).
//! Matches the exact manifest and sidecar signature format produced by
//! `desktop-rune/updates/release.mjs`.

use base64::Engine;
use base64::engine::general_purpose::STANDARD as BASE64;
use ed25519_dalek::{Signature, Verifier, VerifyingKey};
use flate2::read::GzDecoder;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;
use tar::Archive;
use ureq::ResponseExt;

const EXPECTED_APP: &str = "kinsena-desktop-v1";
const MAX_SIG_BYTES: usize = 4096;
const MAX_ARCHIVE_BYTES: u64 = 500 * 1024 * 1024;
const MAX_BINARY_BYTES: u64 = 256 * 1024 * 1024;
const RELEASES_API: &str = "https://api.github.com/repos/raquezha/kinsena/releases";
const ALLOWED_HOSTS: &[&str] = &[
    "api.github.com",
    "github.com",
    "objects.githubusercontent.com",
    "release-assets.githubusercontent.com",
];

/// ASN.1 DER prefix for an Ed25519 SubjectPublicKeyInfo (SPKI) key (12 bytes + 32-byte key).
const ED25519_SPKI_PREFIX: [u8; 12] = [
    0x30, 0x2a, 0x30, 0x05, 0x06, 0x03, 0x2b, 0x65, 0x70, 0x03, 0x21, 0x00,
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReleaseAssets {
    pub tag: String,
    pub version: String,
    pub archive_url: String,
    pub sig_url: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerifiedManifest {
    pub app: String,
    pub version: String,
    pub platform: String,
    pub sha256: String,
}

#[derive(Deserialize)]
struct SigSidecar {
    manifest: String,
    signature: String,
}

#[derive(Deserialize)]
struct RawManifest {
    app: String,
    version: String,
    platform: String,
    sha256: String,
}

#[derive(Deserialize)]
struct GhAsset {
    name: String,
    browser_download_url: String,
}

#[derive(Deserialize)]
struct GhRelease {
    tag_name: String,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    assets: Vec<GhAsset>,
}

/// Returns the release asset platform identifier matching `desktop-rune/updates/release.mjs`.
pub fn current_platform() -> Option<&'static str> {
    if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
        Some("darwin-arm64")
    } else if cfg!(all(target_os = "macos", target_arch = "x86_64")) {
        Some("darwin-x64")
    } else if cfg!(all(target_os = "linux", target_arch = "x86_64")) {
        Some("linux-x64")
    } else if cfg!(all(target_os = "windows", target_arch = "x86_64")) {
        Some("windows-x64")
    } else {
        None
    }
}

/// Returns the configured Ed25519 SPKI PEM public key from compile-time or runtime env.
/// Fails closed (returns `None`) when no key is configured.
pub fn configured_public_key() -> Option<String> {
    if let Ok(runtime) = std::env::var("KINSENA_UPDATE_PUBLIC_KEY") {
        let trimmed = runtime.trim();
        if !trimmed.is_empty() {
            return Some(trimmed.to_string());
        }
    }
    option_env!("KINSENA_UPDATE_PUBLIC_KEY")
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

/// Parses an Ed25519 SPKI PEM public key into a `VerifyingKey`.
pub fn parse_spki_ed25519(pem: &str) -> Result<VerifyingKey, String> {
    let mut b64 = String::new();
    let mut inside = false;
    let mut saw_end = false;
    for line in pem.lines() {
        let trimmed = line.trim();
        if trimmed == "-----BEGIN PUBLIC KEY-----" {
            inside = true;
            continue;
        }
        if trimmed == "-----END PUBLIC KEY-----" {
            if inside {
                saw_end = true;
            }
            break;
        }
        if inside {
            b64.push_str(trimmed);
        }
    }
    if !saw_end || b64.is_empty() {
        return Err("Invalid Ed25519 public key PEM.".into());
    }
    let der = BASE64
        .decode(b64.as_bytes())
        .map_err(|_| "Invalid base64 in Ed25519 public key.".to_string())?;
    if der.len() != ED25519_SPKI_PREFIX.len() + 32 || !der.starts_with(&ED25519_SPKI_PREFIX) {
        return Err("Expected an Ed25519 SPKI public key.".into());
    }
    let mut raw = [0u8; 32];
    raw.copy_from_slice(&der[ED25519_SPKI_PREFIX.len()..]);
    VerifyingKey::from_bytes(&raw).map_err(|_| "Invalid Ed25519 public key bytes.".to_string())
}

#[cfg(test)]
fn sha256_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    let digest = hasher.finalize();
    let mut out = String::with_capacity(digest.len() * 2);
    for b in digest {
        use std::fmt::Write;
        let _ = write!(&mut out, "{b:02x}");
    }
    out
}

fn sha256_file_hex(path: &Path) -> Result<String, String> {
    let mut file = File::open(path).map_err(|e| format!("Could not open downloaded archive: {e}"))?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = file
            .read(&mut buf)
            .map_err(|e| format!("Could not read downloaded archive: {e}"))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    let digest = hasher.finalize();
    let mut out = String::with_capacity(digest.len() * 2);
    for b in digest {
        use std::fmt::Write;
        let _ = write!(&mut out, "{b:02x}");
    }
    Ok(out)
}

fn allowed_https_url(raw: &str) -> Result<(), String> {
    let rest = raw
        .strip_prefix("https://")
        .ok_or_else(|| "Release download URL must use HTTPS.".to_string())?;
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    if authority.is_empty() || authority.contains('@') {
        return Err("Release download URL must not contain credentials.".into());
    }
    let host = authority
        .split(':')
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    if !ALLOWED_HOSTS.contains(&host.as_str()) {
        return Err(format!("Untrusted release host '{host}'."));
    }
    Ok(())
}

fn random_suffix() -> String {
    let mut bytes = [0u8; 8];
    let _ = getrandom::fill(&mut bytes);
    let mut out = String::with_capacity(16);
    for b in bytes {
        use std::fmt::Write;
        let _ = write!(&mut out, "{b:02x}");
    }
    out
}

/// Verifies a signed `.sig` sidecar and SHA-256 checksum against the downloaded archive bytes.
pub fn verify_manifest_and_hash(
    actual_sha256: &str,
    sig_json: &[u8],
    pub_pem: &str,
    expected_platform: &str,
    expected_version: Option<&str>,
) -> Result<VerifiedManifest, String> {
    if sig_json.len() > MAX_SIG_BYTES {
        return Err("Oversized signature file.".into());
    }
    let sidecar: SigSidecar = serde_json::from_slice(sig_json)
        .map_err(|_| "Invalid signature sidecar JSON.".to_string())?;
    let sig_bytes = BASE64
        .decode(sidecar.signature.as_bytes())
        .map_err(|_| "Invalid base64 in signature.".to_string())?;
    let sig_arr: [u8; 64] = sig_bytes
        .try_into()
        .map_err(|_| "Invalid Ed25519 signature length.".to_string())?;
    let signature = Signature::from_bytes(&sig_arr);
    let key = parse_spki_ed25519(pub_pem)?;
    key.verify(sidecar.manifest.as_bytes(), &signature)
        .map_err(|_| "Invalid desktop update signature.".to_string())?;

    let manifest: RawManifest = serde_json::from_str(&sidecar.manifest)
        .map_err(|_| "Invalid signed manifest JSON.".to_string())?;
    if manifest.app != EXPECTED_APP {
        return Err("Update manifest is for a different application.".into());
    }
    if manifest.platform != expected_platform {
        return Err(format!(
            "Update manifest platform '{}' does not match '{expected_platform}'.",
            manifest.platform
        ));
    }
    if crate::api::parse_desktop_version(&format!("desktop-v{}", manifest.version)).is_none() {
        return Err("Update manifest has an invalid version.".into());
    }
    if let Some(want) = expected_version
        && manifest.version != want
    {
        return Err(format!(
            "Update manifest version '{}' does not match expected '{want}'.",
            manifest.version
        ));
    }
    if manifest.sha256 != actual_sha256 {
        return Err("Desktop archive checksum mismatch.".into());
    }

    Ok(VerifiedManifest {
        app: manifest.app,
        version: manifest.version,
        platform: manifest.platform,
        sha256: manifest.sha256,
    })
}

fn update_agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(120)))
        .build()
        .into()
}

/// Fetches the `Kinsena-{platform}.tar.gz` and `.sig` URLs for a given `desktop-vX.Y.Z` tag.
pub fn fetch_release_assets(tag: &str, platform: &str) -> Result<ReleaseAssets, String> {
    let version = tag
        .strip_prefix("desktop-v")
        .ok_or_else(|| "Invalid desktop release tag.".to_string())?;
    let archive_name = format!("Kinsena-{platform}.tar.gz");
    let sig_name = format!("{archive_name}.sig");
    let agent = update_agent();

    for page in 1..=3 {
        let url = format!("{RELEASES_API}?per_page=100&page={page}");
        let mut resp = agent
            .get(&url)
            .header("Accept", "application/vnd.github+json")
            .header("User-Agent", "kinsena-rune-updater")
            .call()
            .map_err(|e| format!("Could not fetch release metadata: {e}"))?;
        let batch: Vec<GhRelease> = resp
            .body_mut()
            .read_json()
            .map_err(|e| format!("Invalid release metadata JSON: {e}"))?;
        let count = batch.len();
        if let Some(r) = batch
            .into_iter()
            .find(|r| !r.draft && !r.prerelease && r.tag_name == tag)
        {
            let archive = r
                .assets
                .iter()
                .find(|a| a.name == archive_name)
                .ok_or_else(|| format!("Missing release asset {archive_name}."))?;
            let sig = r
                .assets
                .iter()
                .find(|a| a.name == sig_name)
                .ok_or_else(|| format!("Missing signature asset {sig_name}."))?;
            allowed_https_url(&archive.browser_download_url)?;
            allowed_https_url(&sig.browser_download_url)?;
            return Ok(ReleaseAssets {
                tag: r.tag_name,
                version: version.to_string(),
                archive_url: archive.browser_download_url.clone(),
                sig_url: sig.browser_download_url.clone(),
            });
        }
        if count < 100 {
            break;
        }
    }
    Err(format!("Release {tag} was not found for {platform}."))
}

/// Downloads the archive and `.sig` file, verifies Ed25519 signature and SHA-256,
/// and returns the path to the verified temporary archive file.
pub fn download_and_verify(
    assets: &ReleaseAssets,
    pub_pem: &str,
    platform: &str,
    on_progress: impl Fn(Option<f32>),
) -> Result<PathBuf, String> {
    allowed_https_url(&assets.archive_url)?;
    allowed_https_url(&assets.sig_url)?;
    let agent = update_agent();

    let tmp_path = std::env::temp_dir().join(format!(
        "kinsena-update-{}-{}-{}.tar.gz",
        assets.version,
        std::process::id(),
        random_suffix()
    ));
    let mut opts = fs::OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    let mut out = opts
        .open(&tmp_path)
        .map_err(|e| format!("Could not create temp update file: {e}"))?;

    let download_result = (|| -> Result<PathBuf, String> {
        let mut resp = agent
            .get(&assets.archive_url)
            .header("User-Agent", "kinsena-rune-updater")
            .call()
            .map_err(|e| format!("Download failed: {e}"))?;
        allowed_https_url(&resp.get_uri().to_string())?;
        let total = resp
            .headers()
            .get("content-length")
            .and_then(|v| v.to_str().ok())
            .and_then(|s| s.parse::<u64>().ok())
            .filter(|&n| n > 0);
        let mut reader = resp.body_mut().as_reader();
        let mut buf = [0u8; 64 * 1024];
        let mut downloaded = 0u64;
        loop {
            let n = reader
                .read(&mut buf)
                .map_err(|e| format!("Download interrupted: {e}"))?;
            if n == 0 {
                break;
            }
            downloaded = downloaded
                .checked_add(n as u64)
                .ok_or_else(|| "Downloaded file exceeds size limit.".to_string())?;
            if downloaded > MAX_ARCHIVE_BYTES {
                return Err("Downloaded file exceeds size limit.".into());
            }
            out.write_all(&buf[..n])
                .map_err(|e| format!("Could not write temp update file: {e}"))?;
            on_progress(total.map(|t| (downloaded as f32 / t as f32).clamp(0.0, 1.0)));
        }
        out.flush()
            .map_err(|e| format!("Could not flush temp update file: {e}"))?;
        drop(out);

        let mut sig_resp = agent
            .get(&assets.sig_url)
            .header("User-Agent", "kinsena-rune-updater")
            .call()
            .map_err(|e| format!("Could not download signature file: {e}"))?;
        allowed_https_url(&sig_resp.get_uri().to_string())?;
        let mut sig_bytes = Vec::new();
        sig_resp
            .body_mut()
            .as_reader()
            .take((MAX_SIG_BYTES + 1) as u64)
            .read_to_end(&mut sig_bytes)
            .map_err(|e| format!("Could not read signature file: {e}"))?;

        let actual_hash = sha256_file_hex(&tmp_path)?;
        verify_manifest_and_hash(
            &actual_hash,
            &sig_bytes,
            pub_pem,
            platform,
            Some(&assets.version),
        )?;
        Ok(tmp_path.clone())
    })();

    if download_result.is_err() {
        let _ = fs::remove_file(&tmp_path);
    }
    download_result
}

/// Extracts `kinsena-rune` from a verified `.tar.gz` archive and atomically swaps it
/// into place at `target_exe`, keeping a `.old` backup until replacement succeeds.
pub fn extract_and_swap(archive_path: &Path, target_exe: &Path) -> Result<(), String> {
    let parent = target_exe
        .parent()
        .ok_or_else(|| "Could not determine executable directory.".to_string())?;
    let file_name = target_exe
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| "Could not determine executable filename.".to_string())?;

    let staged = parent.join(format!(
        ".{file_name}.new-{}-{}",
        std::process::id(),
        random_suffix()
    ));
    let backup = parent.join(format!(".{file_name}.old"));

    let extract_result = (|| -> Result<(), String> {
        let archive_file = File::open(archive_path)
            .map_err(|e| format!("Could not open verified archive: {e}"))?;
        let decoder = GzDecoder::new(archive_file);
        let mut archive = Archive::new(decoder);

        let mut found = false;
        let entries = archive
            .entries()
            .map_err(|e| format!("Could not read archive entries: {e}"))?;
        for entry in entries {
            let entry = entry.map_err(|e| format!("Corrupt archive entry: {e}"))?;
            let entry_path = entry
                .path()
                .map_err(|e| format!("Invalid archive entry path: {e}"))?
                .to_path_buf();
            // Reject absolute paths, drive prefixes, and parent traversal (`..`).
            if entry_path.components().any(|c| {
                matches!(
                    c,
                    std::path::Component::ParentDir
                        | std::path::Component::RootDir
                        | std::path::Component::Prefix(_)
                )
            }) {
                return Err("Archive contains unsafe path traversal entry.".into());
            }
            if entry.header().entry_type().is_dir() {
                continue;
            }
            if !entry.header().entry_type().is_file() {
                return Err("Archive contains unsupported non-file entry.".into());
            }
            let Some(base) = entry_path.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            let expected_bin = if cfg!(target_os = "windows") {
                "kinsena-rune.exe"
            } else {
                "kinsena-rune"
            };
            if base == expected_bin {
                if found {
                    return Err("Archive contains duplicate binary entries.".into());
                }
                if entry_path.components().count() > 2 {
                    return Err("Unexpected nested binary path in archive.".into());
                }
                let mut opts = fs::OpenOptions::new();
                opts.write(true).create_new(true);
                #[cfg(unix)]
                {
                    use std::os::unix::fs::OpenOptionsExt;
                    opts.mode(0o755);
                }
                let mut out = opts
                    .open(&staged)
                    .map_err(|e| format!("Could not stage updated binary: {e}"))?;
                let copied = std::io::copy(&mut entry.take(MAX_BINARY_BYTES + 1), &mut out)
                    .map_err(|e| format!("Could not extract updated binary: {e}"))?;
                if copied > MAX_BINARY_BYTES {
                    return Err("Extracted binary exceeds maximum allowed size.".into());
                }
                out.flush()
                    .map_err(|e| format!("Could not flush staged binary: {e}"))?;
                out.sync_all()
                    .map_err(|e| format!("Could not sync staged binary: {e}"))?;
                found = true;
            }
        }

        if !found {
            return Err("Verified archive did not contain kinsena-rune binary.".into());
        }
        Ok(())
    })();

    if let Err(e) = extract_result {
        let _ = fs::remove_file(&staged);
        return Err(e);
    }

    let _ = fs::remove_file(&backup);
    if target_exe.exists() {
        fs::rename(target_exe, &backup)
            .map_err(|e| format!("Could not back up current binary: {e}"))?;
    }
    if let Err(e) = fs::rename(&staged, target_exe) {
        let _ = fs::rename(&backup, target_exe);
        let _ = fs::remove_file(&staged);
        return Err(format!("Could not replace executable: {e}"));
    }
    let _ = fs::remove_file(&backup);
    Ok(())
}

/// Removes any leftover `.old` backup binary created during a previous self-update
/// (especially on Windows, where a running `.exe` cannot be deleted until exit).
pub fn cleanup_old_binary() {
    let Ok(target_exe) = std::env::current_exe() else {
        return;
    };
    let (Some(parent), Some(file_name)) = (
        target_exe.parent(),
        target_exe.file_name().and_then(|n| n.to_str()),
    ) else {
        return;
    };
    let backup = parent.join(format!(".{file_name}.old"));
    if backup.exists() {
        let _ = fs::remove_file(backup);
    }
}

/// Launches the updated executable as a detached process so the current instance can exit.
pub fn restart_app(target_exe: &Path) -> Result<(), String> {
    std::process::Command::new(target_exe)
        .spawn()
        .map_err(|e| format!("Could not restart updated app: {e}"))?;
    Ok(())
}

/// Helper for tests that need a real SHA-256 hex digest of in-memory bytes.
#[cfg(test)]
pub fn hash_bytes_for_test(bytes: &[u8]) -> String {
    sha256_hex(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::{Signer, SigningKey};
    use flate2::Compression;
    use flate2::write::GzEncoder;

    fn make_spki_pem(key: &VerifyingKey) -> String {
        let mut der = Vec::with_capacity(ED25519_SPKI_PREFIX.len() + 32);
        der.extend_from_slice(&ED25519_SPKI_PREFIX);
        der.extend_from_slice(key.as_bytes());
        format!(
            "-----BEGIN PUBLIC KEY-----\n{}\n-----END PUBLIC KEY-----\n",
            BASE64.encode(der)
        )
    }

    fn sign_manifest(signing: &SigningKey, app: &str, version: &str, platform: &str, sha256: &str) -> Vec<u8> {
        let manifest = format!(
            r#"{{"app":"{app}","version":"{version}","platform":"{platform}","sha256":"{sha256}"}}"#
        );
        let sig = signing.sign(manifest.as_bytes());
        serde_json::to_vec(&serde_json::json!({
            "manifest": manifest,
            "signature": BASE64.encode(sig.to_bytes()),
        }))
        .unwrap()
    }

    #[test]
    fn verifies_valid_ed25519_manifest_and_rejects_tampering() {
        let signing = SigningKey::from_bytes(&[7u8; 32]);
        let pem = make_spki_pem(&signing.verifying_key());
        let archive = b"fake-archive-bytes";
        let hash = hash_bytes_for_test(archive);
        let sig = sign_manifest(&signing, EXPECTED_APP, "0.2.0", "darwin-arm64", &hash);

        let ok = verify_manifest_and_hash(&hash, &sig, &pem, "darwin-arm64", Some("0.2.0"))
            .expect("valid manifest should verify");
        assert_eq!(ok.version, "0.2.0");
        assert_eq!(ok.platform, "darwin-arm64");

        // Wrong checksum
        let bad_hash = hash_bytes_for_test(b"tampered");
        assert!(verify_manifest_and_hash(&bad_hash, &sig, &pem, "darwin-arm64", Some("0.2.0")).is_err());

        // Wrong platform
        assert!(verify_manifest_and_hash(&hash, &sig, &pem, "linux-x64", Some("0.2.0")).is_err());

        // Wrong app id
        let wrong_app = sign_manifest(&signing, "other-app", "0.2.0", "darwin-arm64", &hash);
        assert!(verify_manifest_and_hash(&hash, &wrong_app, &pem, "darwin-arm64", Some("0.2.0")).is_err());

        // Wrong signature
        let other = SigningKey::from_bytes(&[9u8; 32]);
        let other_pem = make_spki_pem(&other.verifying_key());
        assert!(verify_manifest_and_hash(&hash, &sig, &other_pem, "darwin-arm64", Some("0.2.0")).is_err());

        // Oversized sidecar
        let huge = vec![b' '; MAX_SIG_BYTES + 1];
        assert!(verify_manifest_and_hash(&hash, &huge, &pem, "darwin-arm64", None).is_err());

        // Truncated PEM without END marker
        let truncated = pem.replace("-----END PUBLIC KEY-----", "");
        assert!(parse_spki_ed25519(&truncated).is_err());
    }

    #[test]
    fn enforces_https_and_trusted_github_hosts() {
        assert!(allowed_https_url("https://github.com/raquezha/kinsena/releases/download/v1/a.tar.gz").is_ok());
        assert!(allowed_https_url("https://release-assets.githubusercontent.com/file?sig=1").is_ok());
        assert!(allowed_https_url("https://objects.githubusercontent.com/file").is_ok());
        assert!(allowed_https_url("http://github.com/raquezha/kinsena").is_err());
        assert!(allowed_https_url("https://user:pass@github.com/raquezha/kinsena").is_err());
        assert!(allowed_https_url("https://evil.example.com/kinsena.tar.gz").is_err());
        assert!(allowed_https_url("https://github.com.evil.example/kinsena.tar.gz").is_err());
    }

    #[test]
    fn rejects_duplicate_binary_in_archive_and_cleans_staged_file() {
        let dir = std::env::temp_dir().join(format!("kinsena-dup-test-{}", random_suffix()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let archive_path = dir.join("bad.tar.gz");
        let bin_name = if cfg!(target_os = "windows") {
            "kinsena-rune.exe"
        } else {
            "kinsena-rune"
        };
        let target_exe = dir.join(bin_name);
        fs::write(&target_exe, b"original").unwrap();

        {
            let gz = GzEncoder::new(File::create(&archive_path).unwrap(), Compression::default());
            let mut builder = tar::Builder::new(gz);
            for payload in [b"first".as_slice(), b"second".as_slice()] {
                let mut header = tar::Header::new_gnu();
                header.set_size(payload.len() as u64);
                header.set_mode(0o755);
                header.set_cksum();
                builder.append_data(&mut header, bin_name, payload).unwrap();
            }
            builder.into_inner().unwrap().finish().unwrap();
        }

        assert!(extract_and_swap(&archive_path, &target_exe).is_err());
        assert_eq!(fs::read(&target_exe).unwrap(), b"original");
        let leftovers: Vec<_> = fs::read_dir(&dir)
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().contains(".new-"))
            .collect();
        assert!(leftovers.is_empty(), "staged file should be cleaned up");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn extracts_and_swaps_binary_atomically() {
        let dir = std::env::temp_dir().join(format!("kinsena-updater-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        let bin_name = if cfg!(target_os = "windows") {
            "kinsena-rune.exe"
        } else {
            "kinsena-rune"
        };
        let archive_path = dir.join("update.tar.gz");
        let target_exe = dir.join(bin_name);
        fs::write(&target_exe, b"old-binary").unwrap();

        {
            let gz = GzEncoder::new(File::create(&archive_path).unwrap(), Compression::default());
            let mut builder = tar::Builder::new(gz);
            let new_bin = b"new-verified-binary";
            let mut header = tar::Header::new_gnu();
            header.set_size(new_bin.len() as u64);
            header.set_mode(0o755);
            header.set_cksum();
            builder.append_data(&mut header, bin_name, &new_bin[..]).unwrap();
            builder.into_inner().unwrap().finish().unwrap();
        }

        extract_and_swap(&archive_path, &target_exe).expect("swap should succeed");
        assert_eq!(fs::read(&target_exe).unwrap(), b"new-verified-binary");
        assert!(!dir.join(format!(".{bin_name}.old")).exists());

        let _ = fs::remove_dir_all(&dir);
    }
}
