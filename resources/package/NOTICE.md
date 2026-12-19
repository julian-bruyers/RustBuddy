# RustBuddy credits

RustBuddy is an independent fan project. It is not affiliated with or endorsed by Facepunch Studios or Easy Anti-Cheat. Rust is a game by Facepunch Studios.

## Logo

The rasterized RB lettering uses **Rust** by **KohanTheBarbarian** (Ben Kohan, 2014).
[FontStruct project](https://fontstruct.com/fontstructions/show/951672) · [DaFont archive](https://www.dafont.com/rust.font) · [FontMeme reference](https://fontmeme.com/fonts/rust-font/).

The archive includes the FontStruct Non-Commercial Software End User License Agreement 1.0.
The downloadable font is not redistributed. The artwork is intended for non-commercial use.
For a commercial release, obtain written permission or replace the icon artwork first.
Run `cargo xtask icon C:\path\to\Rust.ttf` to regenerate the raster sizes from a separately obtained copy.

## Components

RustBuddy includes a locally patched copy of iced_tiny_skia 0.14.1 from Iced. Copyright 2019 Héctor Ramón, Iced contributors. See the [MIT license](../../vendor/iced_tiny_skia/LICENSE) and [renderer changes](../../vendor/iced_tiny_skia/README.md).

The build uses Iced, resvg, tiny-skia, windows-sys, serde, TOML, ureq, rfd, semver and other open-source Rust crates. See Cargo.lock for exact versions and the respective crate packages for copyright and license texts. WiX and Task are build tools.
