# RustBuddy software renderer

This is [iced_tiny_skia 0.14.1](https://crates.io/crates/iced_tiny_skia/0.14.1), copied from the version used by Cargo, with the upstream [MIT license](LICENSE). The source revision is [0ecf606](https://github.com/iced-rs/iced/tree/0ecf60664df7b8ac7d7aef5f7279d5323027f693/tiny_skia). The workspace Cargo.toml selects this copy for Iced and the offscreen tests. No changes to the machine's Cargo registry are needed.

## Local changes

- `src/lib.rs` combines dense sets of dirty rectangles before visiting the renderer's layers. When every row moves at once, redrawing overlapping rectangles separately repeats clipping, text and image work. Clear whole physical pixels with a one-pixel margin to cover antialiased edges and skip empty layers.
- `src/engine.rs` fills rectangular clipping masks and visible opaque, square-cornered panels using scanlines. Rounded corners, shadows, borders, gradients and translucent surfaces use the original path renderer.
- `src/text.rs` initializes the font rasterizer only on a cache miss and remembers zero-area glyphs such as spaces.

## Updating

On an Iced update, compare with upstream before carrying these changes forward. To measure a replacement, run the following in a release build on the same machine and display settings.

```powershell
cargo test --locked --release --target x86_64-pc-windows-msvc --bin rustbuddy -- raid_scroll_benchmark preset_tabs_repaint --ignored --nocapture --test-threads=1
```

The scrolling test exercises the actual widgets and software renderer at 150% scaling on a reused surface. The timing includes creating and laying out the view, event handling, drawing commands, damage calculation and painting. It excludes window presentation, input latency, PNG loading and raid solver initialization. It also runs with blank icon slots. The pixel test compares the preset area after tab switches to a full redraw at several display scales. Run `check_game_icons` separately to time loading from a local Steam installation.
