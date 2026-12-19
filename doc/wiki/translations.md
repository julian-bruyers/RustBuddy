# Translating RustBuddy

The UTF-8 TOML files in [resources/locales](../../resources/locales) are embedded in both distributions. English (UK) is the default for new and existing profiles without a language field.

| File | Language |
| --- | --- |
| en-GB.toml | English |
| de-DE.toml | Deutsch |
| zh-CN.toml | 简体中文 |
| hi-IN.toml | हिन्दी |
| es-ES.toml | Español |
| fr-FR.toml | Français |
| ar-SA.toml | العربية |

Edit values only. Keep keys, the `{}` preset name placeholder and product names intact. Use short labels for hotkeys and in-game notices. Run `task check` to validate the catalogs. The build rejects missing, extra or empty entries, NUL characters and mismatched placeholder counts.

To add a language, register its code in `build.rs` and add a matching variant, display name, catalog and entry in `Language::ALL` in [src/i18n.rs](../../src/i18n.rs). Check text direction and font coverage on Windows.

## Preview

The preview uses temporary in-memory settings. The following PowerShell commands render Arabic without changing your language preference.

```powershell
$env:RUSTBUDDY_PREVIEW_LANGUAGE = 'ar-SA'
cargo run --locked -- --preview
```

Append `--screenshots` to write the five pages as `screen-0.png` through `screen-4.png` in the working directory. Use a separate directory for each language. The third image (`screen-2.png`) shows the raid planner. Its item artwork depends on the local Steam installation. Make sure Windows has fonts for the selected script. The application uses system fonts with advanced text shaping and fallback.
