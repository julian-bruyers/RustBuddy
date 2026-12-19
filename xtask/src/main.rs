mod icon;
use anyhow::{Context, Result, bail, ensure};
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
fn main() -> Result<()> {
    env::set_current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap())?;
    let mut args = env::args().skip(1);
    match args.next().as_deref() {
        Some("icon") => icon::build(&args.next().context("Pass path to licensed Rust.ttf")?),
        Some("build") => build(),
        _ => bail!("Expected icon or build"),
    }
}
