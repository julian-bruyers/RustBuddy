mod icon;
use anyhow::{Context, Result, bail, ensure};
use sha2::{Digest, Sha256};
use std::{env, fs, path::Path, process::Command};
const TARGET: &str = "x86_64-pc-windows-msvc";

fn execute(cmd: &mut Command) -> Result<()> {
    let status = cmd
        .status()
        .with_context(|| format!("Could not run {cmd:?}"))?;
    ensure!(status.success(), "{cmd:?} failed ({status})");
    Ok(())
}
fn build() -> Result<()> {
    execute(Command::new("cargo").args([
        "build",
        "--locked",
        "--release",
        "-p",
        "rustbuddy",
        "--target",
        TARGET,
    ]))
}
fn version() -> Result<String> {
    let doc: toml::Table = toml::from_str(&fs::read_to_string("Cargo.toml")?)?;
    let v = doc["package"]["version"]
        .as_str()
        .context("missing version")?;
    let parsed = semver::Version::parse(v)?;
    ensure!(
        parsed.pre.is_empty()
            && parsed.build.is_empty()
            && parsed.major < 256
            && parsed.minor < 256
            && parsed.patch < 65536,
        "Expected MSI-compatible X.Y.Z"
    );
    Ok(v.into())
}
fn msi_path(v: &str) -> String {
    format!("dist/rustbuddy-v{v}-windows-amd64.msi")
}
fn bundle(v: &str) -> Result<()> {
    build()?;
    fs::create_dir_all("dist")?;
    let exe = format!("dist/rustbuddy-v{v}-windows-amd64.exe");
    let msi = msi_path(v);
    fs::copy(format!("target/{TARGET}/release/rustbuddy.exe"), &exe)?;
    execute(Command::new(&exe).arg("--smoke-test"))?;
    execute(Command::new("wix").args([
        "build",
        "resources/windows/RustBuddy.wxs",
        "-arch",
        "x64",
        "-d",
        &format!("Version={v}"),
        "-d",
        &format!("AppFile={exe}"),
        "-d",
        &format!("Maintenance=target/{TARGET}/release/maintenance.exe"),
        "-pdbtype",
        "none",
        "-out",
        &msi,
    ]))?;
    let mut list = Vec::new();
    for path in [exe, msi] {
        let name = Path::new(&path).file_name().unwrap().to_string_lossy();
        let hash = format!("{:x}", Sha256::digest(fs::read(&path)?));
        list.push(serde_json::json!({"name":name,"sha256":hash}));
        println!("{path}  {hash}");
    }
    fs::write("dist/checksum.json", serde_json::to_string_pretty(&list)?)?;
    Ok(())
}
fn main() -> Result<()> {
    env::set_current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap())?;
    let mut args = env::args().skip(1);
    let v = version()?;
    match args.next().as_deref() {
        Some("icon") => icon::build(&args.next().context("Pass path to licensed Rust.ttf")?),
        Some("setup") => {
            execute(Command::new("rustc").arg("--version"))?;
            execute(Command::new("wix").arg("--version"))
                .context("Install WiX Toolset CLI (wix.exe) for MSI packaging")
        }
        Some("check-tag") => {
            ensure!(args.next() == Some(format!("v{v}")), "Tag must be v{v}");
            Ok(())
        }
        Some("build") => build(),
        Some("bundle") => bundle(&v),
        Some("install") => {
            bundle(&v)?;
            execute(Command::new("msiexec.exe").args(["/i", &msi_path(&v)]))
        }
        Some("uninstall") => execute(Command::new("msiexec.exe").args(["/x", &msi_path(&v)])),
        Some("release") => {
            bundle(&v)?;
            println!("Ready for tag v{v}. No tag or push was performed.");
            Ok(())
        }
        _ => bail!("Expected setup, icon, build, bundle, check-tag, install, uninstall or release"),
    }
}
