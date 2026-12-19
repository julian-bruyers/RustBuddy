# Windows AMD64 build

## Install the tools

On Windows x64, install the following tools and make sure their command-line programs are on `PATH`.

- [Git for Windows](https://git-scm.com/install/windows) — choose the x64 installer.
- [Visual Studio 2022 Build Tools](https://visualstudio.microsoft.com/vs/older-downloads/) — select **Build Tools for Visual Studio 2022**. In the installer, choose **Desktop development with C++** and include the MSVC v143 x64/x86 build tools and the [Windows SDK](https://learn.microsoft.com/en-us/windows/apps/windows-sdk/). The SDK includes the resource compiler (`rc.exe`).
- [Rustup](https://rustup.rs/) — use the default x64 MSVC toolchain. Rustup reads [rust-toolchain.toml](../rust-toolchain.toml) to select the project's Rust version.
- [Task v3](https://taskfile.dev/docs/installation) — install the `task` command to run the build tasks.
- [CMake](https://cmake.org/download/) — choose the Windows x64 installer and enable the option to add CMake to `PATH`.
- [.NET SDK](https://dotnet.microsoft.com/en-us/download) — install the Windows x64 SDK to get the `dotnet` command.
- [WiX CLI 5.0.2](https://www.nuget.org/packages/wix/5.0.2) — run `dotnet tool install --global wix --version 5.0.2` in PowerShell to match the release workflow.

## Build and package

1. Open a new Developer PowerShell for VS 2022 in the project root.
2. Run `task setup` to prepare the toolchain, fetch locked dependencies and check for WiX. It then runs `task check` automatically to verify formatting, run Clippy and run the tests.
3. Run `task dev` for the optimized settings window or `task debug` for an unoptimized build with debug symbols. `cargo run --locked --release --target x86_64-pc-windows-msvc -- --preview` opens an isolated preview without tray processing, autostart changes, saved settings or monitor correction.
4. Run `task bundle` to build and package the app, then `./scripts/test-package.ps1` to verify the checksums. The portable EXE, installer and SHA-256 manifest are in `dist/`.

Use `task check` to repeat the checks without setup, `task test` to run just the tests or `task build` to build the release executable without packaging it.

## Publish a release

The [release workflow](../.github/workflows/release.yml) runs only when you push a new version tag in the form `vX.Y.Z`. Branch pushes, pull requests, manual runs and tag updates do not build packages.

1. Install Python 3.11 or newer and configure Git signing for commits and tags. Check out the branch you want to publish, update `CHANGELOG.md` and commit all outstanding changes.
2. Run `task release` and enter a newer stable version such as `v1.2.3` or `1.2.3`. Press Enter on an empty line to cancel. Entering a version authorizes the push without another prompt.
3. The task updates RustBuddy in `Cargo.toml` and `Cargo.lock`, runs the workspace checks, verifies the tag and builds the EXE and MSI. It signs the version commit and tag, then atomically pushes the current branch and that tag to `origin`. This includes earlier unpushed commits on the branch.

Use `task bundle` for local packaging only. If validation fails before the commit, the task restores the two version files unless they have been edited in the meantime. If signing the tag or pushing fails after the commit, the task keeps the release commit locally. Check the local and remote refs before retrying the push.

GitHub Actions checks the tag against the Cargo version, runs the workspace checks and tests the Windows x64 package. It uploads the portable EXE, MSI and `checksum.json` to a draft with generated notes. The workflow verifies all three SHA-256 digests and the tagged commit before publishing.

If publication fails, rerun the failed job to reuse the original build artifacts. The job resumes its draft and retries incomplete or mismatched uploads. For an already published release it only verifies the files. A mismatch fails the job and leaves the public release unchanged.

## Preview GIF

To regenerate [the English README preview](resource/showcase.gif) locally, install Python 3.14 with pip and run the following in the project root.

```powershell
python -m pip install Pillow==12.2.0
task showcase
```

To keep the README in English and render a separate German GIF, run `task showcase -- --language de-DE --output dist/preview.gif`. Use `python scripts/render-showcase.py --help` for the available languages. Windows needs fonts for the selected script.

The [recorder](../src/app/showcase.rs) renders the actual settings pages offscreen with an in-memory profile. It runs without a game, tray icon or monitor changes. The [encoder](../scripts/render-showcase.py) replaces the destination only after verifying the animation.
