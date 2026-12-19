use crate::config;
use crate::i18n::t;
use anyhow::{Context, Result, ensure};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
    fs::File, io::Read, os::windows::fs::OpenOptionsExt, path::PathBuf, process::Command,
    sync::Arc, time::Duration,
};
use windows_sys::Win32::Storage::FileSystem::FILE_SHARE_READ;

const SOURCE: &str = "julian-bruyers/RustBuddy";
const MAX_MSI: u64 = 64 * 1024 * 1024;

#[derive(Clone, Debug, Deserialize)]
struct Asset {
    name: String,
    digest: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Release {
    pub tag_name: String,
    #[serde(default)]
    pub body: Option<String>,
    pub draft: bool,
    pub prerelease: bool,
    #[serde(default)]
    assets: Vec<Asset>,
}

#[derive(Debug, Clone)]
pub enum Outcome {
    Current,
    Available(Release),
    Ready(Arc<Installer>),
}

#[derive(Debug)]
pub struct Installer {
    pub tag: String,
    path: PathBuf,
    // Keep the verified package read-only until Windows Installer closes the app.
    _lock: File,
}

impl Installer {
    #[cfg(test)]
    pub fn fixture() -> Result<Self> {
        Ok(Self {
            tag: "v2.0.0".into(),
            path: PathBuf::new(),
            _lock: File::open("Cargo.toml")?,
        })
    }

    pub fn launch(&self) -> Result<std::process::Child> {
        let system = std::env::var_os("SystemRoot").context("SystemRoot")?;
        Ok(
            Command::new(PathBuf::from(system).join(r"System32\msiexec.exe"))
                .arg("/i")
                .arg(&self.path)
                .args(["/qn", "/norestart", "RB_RESTART=1"])
                .spawn()?,
        )
    }
}

fn package(r: &Release) -> Result<&Asset> {
    let tag = &r.tag_name;
    let version = semver::Version::parse(tag.strip_prefix('v').context(t().bad_version)?)?;
    ensure!(
        newer(r)?
            && version.build.is_empty()
            && version.major <= 255
            && version.minor <= 255
            && version.patch <= 65535,
        t().bad_version
    );
    let name = format!("rustbuddy-{tag}-windows-amd64.msi");
    r.assets
        .iter()
        .find(|a| a.name == name)
        .context(t().missing_msi)
}

fn verify(asset: &Asset, data: &[u8]) -> Result<()> {
    let hash = format!("sha256:{:x}", Sha256::digest(data));
    ensure!(
        !data.is_empty() && asset.digest.as_deref() == Some(&hash),
        t().bad_hash
    );
    Ok(())
}

fn download(r: &Release) -> Result<Installer> {
    let asset = package(r)?;
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .https_only(true)
        .timeout_global(Some(Duration::from_secs(120)))
        .build()
        .into();
    let bytes = agent
        .get(format!(
            "https://github.com/{SOURCE}/releases/download/{}/{}",
            r.tag_name, asset.name
        ))
        .header("User-Agent", "RustBuddy")
        .call()?
        .body_mut()
        .with_config()
        .limit(MAX_MSI)
        .read_to_vec()?;
    verify(asset, &bytes)?;
    let path = config::root().join("update.msi");
    config::atomic_write(&path, &bytes)?;
    let file = File::options()
        .read(true)
        .share_mode(FILE_SHARE_READ)
        .open(&path)?;
    let mut stored = Vec::new();
    (&file).take(MAX_MSI + 1).read_to_end(&mut stored)?;
    ensure!(stored == bytes, t().msi_changed);
    Ok(Installer {
        tag: r.tag_name.clone(),
        path,
        _lock: file,
    })
}
pub fn due() -> bool {
    let last = std::fs::read_to_string(config::root().join("last-check"))
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    config::now().saturating_sub(last) >= 86400
}
fn newer(r: &Release) -> Result<bool> {
    let v = semver::Version::parse(r.tag_name.trim_start_matches('v'))?;
    Ok(!r.draft
        && !r.prerelease
        && v.pre.is_empty()
        && v > semver::Version::parse(env!("CARGO_PKG_VERSION"))?)
}
pub fn check(automatic: bool, skipped: &str) -> Result<Outcome> {
    let _ = config::atomic_write(
        &config::root().join("last-check"),
        config::now().to_string().as_bytes(),
    );
    let opt = ureq::Agent::config_builder()
        .https_only(true)
        .max_redirects(0)
        .timeout_global(Some(Duration::from_secs(10)))
        .build();
    let agent: ureq::Agent = opt.into();
    let r: Release = serde_json::from_str(
        &agent
            .get(format!(
                "https://api.github.com/repos/{SOURCE}/releases/latest"
            ))
            .header("User-Agent", "RustBuddy")
            .call()
            .map_err(|e| match e {
                ureq::Error::StatusCode(404) => anyhow::anyhow!(t().no_release),
                other => other.into(),
            })?
            .body_mut()
            .with_config()
            .limit(1024 * 1024)
            .read_to_string()?,
    )?;
    if !newer(&r)? {
        return Ok(Outcome::Current);
    }
    if automatic && r.tag_name != skipped && crate::platform::installed() {
        return Ok(Outcome::Ready(Arc::new(download(&r)?)));
    }
    Ok(Outcome::Available(r))
}
pub fn open(tag: &str) {
    if semver::Version::parse(tag.trim_start_matches('v')).is_ok() {
        let url = crate::platform::wide(&format!("https://github.com/{SOURCE}/releases/tag/{tag}"));
        unsafe {
            windows_sys::Win32::UI::Shell::ShellExecuteW(
                std::ptr::null_mut(),
                windows_sys::core::w!("open"),
                url.as_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                1,
            );
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stable_only() {
        let current = semver::Version::parse(env!("CARGO_PKG_VERSION")).unwrap();
        let next = format!("v{}.0.0", current.major + 1);
        let mut release = Release {
            tag_name: next.clone(),
            draft: false,
            prerelease: false,
            body: None,
            assets: vec![],
        };
        assert!(newer(&release).unwrap());
        release.draft = true;
        assert!(!newer(&release).unwrap());
        release.draft = false;
        release.prerelease = true;
        assert!(!newer(&release).unwrap());
        release.prerelease = false;
        release.tag_name = format!("v{}", env!("CARGO_PKG_VERSION"));
        assert!(!newer(&release).unwrap());
        release.tag_name = format!("{next}-beta.1");
        assert!(!newer(&release).unwrap());
    }

    #[test]
    fn only_accept_matching_msi_with_github_digest() -> Result<()> {
        let mut r: Release = serde_json::from_str(
            r#"{
            "tag_name":"v10.1.0","draft":false,"prerelease":false,
            "assets":[
                {"name":"rustbuddy-v10.1.0-windows-amd64.exe"},
                {"name":"rustbuddy-v10.1.0-windows-amd64.msi",
                 "digest":"sha256:ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"}
            ]
        }"#,
        )?;
        verify(package(&r)?, b"abc")?;
        assert!(verify(package(&r)?, b"corrupt").is_err());
        r.assets[1].digest = None;
        assert!(verify(package(&r)?, b"abc").is_err());
        r.assets.pop();
        assert!(package(&r).is_err());
        Ok(())
    }
}
