# Using RustBuddy

## Tray and hotkeys

The crosshair starts disabled on new profiles. Existing profiles keep their saved setting. With Rust in focus, press **F9** to toggle the crosshair or **F10** to toggle gamma. **Ctrl + F10** restores the original gamma even outside Rust. Profiles that still use either previous default layout switch automatically. Custom layouts stay unchanged.

Click **RB** in the notification area or start the application again. The window opens on **Gamma** at startup. Closing the window leaves the tray active. Select **Quit** from the tray menu to exit.

Find **Hotkeys** and **General** at the bottom of the sidebar. If a global hotkey is in use, pick another under **Hotkeys**. Click the binding and press the desired key with optional Ctrl, Shift or Alt. Esc cancels capture. The two side buttons are labeled Mouse 4 and Mouse 5. Rust may also receive the same input.

## Crosshair

Choose one of six shapes or import a vector SVG up to 128 KiB. Use paths and basic shapes with numeric stroke widths. Convert text to paths. External files, embedded images, filters, scripts, masks, patterns and symbol references are unsupported. The line-width factor changes numeric strokes. Filled paths have no editable line width. Choose original colors or use a swatch, six-digit hex or the round color picker. Set the outline to zero to disable it.

Adjustments update the current sight immediately. The preview zoom only affects the preview. Type a name and choose **Save As** to store a snapshot. **Save** overwrites the selected preset. Selecting another preset replaces the current draft. Use the tray or assign previous and next hotkeys to switch during play.

**Gameplay only** is on by default and replaces **Hide in menus** using the same saved preference. RustBuddy waits for a focused Rust window, a hidden pointer locked near the center and the six-slot hotbar. It hides the sight on the map and when a filled white interaction dot appears. Manual off always wins. Turn this option off to use the hotkey alone while Rust is focused.

Automatic detection reads one region at a time. At 1080p it checks an 18 × 18 square at the center, a 112 × 440 strip on the right and an 800 × 168 strip at the bottom. Once gameplay is confirmed, the low-priority worker spaces reads 80–125 ms apart depending on capture cost. It checks the center every other turn, the map twice and the belt once per six turns. A change in the HUD can take several tenths of a second to register.

Loss of focus or mouse lock hides the sight without waiting for an image. While the map is detected or the belt is missing, only the blocking region is checked every 200 ms. The worker stops sampling when the sight is disabled or Rust loses focus or mouse lock. Images stay in memory and are never saved or uploaded. Rust keeps control of the mouse.

This is visual detection. Hidden HUDs, custom UI scales or unavailable screen pixels may leave the sight hidden. A large opaque custom sight can cover the interaction dot. Try a sight with an open center if detection misses interactions.

## Gamma and night mode

Open **Gamma**, choose a preset, return to Rust and press **F10**. The correction affects the entire SDR monitor displaying Rust while the game has focus. Opening another window restores the original calibration. Returning to Rust resumes the requested setting. **Reset gamma** clears the request even when paused.

| Preset | Starting point |
| --- | --- |
| Default | The original 140% gamma adjustment with all other controls neutral |
| Night Vision | Moderate shadow lift and slightly less blue |
| Deep Night | Strong separation just above black with reduced blue and protected highlights |
| Cave | A broader lift for dark interiors with neutral RGB balance |

**Gamma factor** controls the overall curve. At 100% with all other controls neutral the original curve is unchanged. Increase **Shadow boost** to lift dark tones. Raise **Shadow focus** to concentrate that lift closer to black. **Shadow contrast** increases the separation between levels 4 and 8. **Black level** lifts the floor just above zero. Pure black stays black. With **Highlight protection** at 100%, the sliders leave levels 192 through 255 unchanged. Red, green and blue adjust each channel separately. Identical pixel values always remain identical.

In the **Curve editor**, drag a point vertically or use the arrows to select it and **−** and **+** to adjust one output level at a time. Both axes expand the dark range. The readout shows input → output. **RGB** edits all three channels together. **R**, **G** and **B** add independent adjustments. Points cannot cross their neighbours. Manual points can also change protected highlights. **Reset channel** clears only the selected curve edits. **Reload preset** discards all changes to the current draft.

Changes update the graph immediately and persist as a draft marked with an asterisk. Enter a name and choose **Save As** to keep a separate snapshot. **Save** updates a personal preset. Switching presets replaces the draft. Assign **Next gamma preset** and **Previous gamma preset** under **Hotkeys** to cycle during play. Both are initially unbound. Switching while gamma is off only selects the profile.

Each adjustment starts from the monitor's original calibration. Night mode adds no frame capture or per-frame filter. The display ramp is written on activation, changes to the active correction and restoration. Driver support varies.

If the process ends unexpectedly, restart RustBuddy to process the pending recovery file. Reconnect a disconnected display first. The backup is specific to the physical monitor and cannot be transferred. A conflict with another calibration tool pauses gamma. Review that tool and the current screen state before retrying Reset. Keep the backup until recovery is confirmed.

## Raid planner

Open **Raid planner** in settings. Start in **Simple**. There is no raid overlay. Use **Add** in either panel, search by local or English name and press Enter to select the first match. Tab and Shift+Tab move between fields. Escape closes the picker.

- **Targets only** gives the craft cost from scratch. Click a suggested target or search for a different one. Type a quantity, use the plus and minus buttons or remove a row with ×.
- **Inventory only** gives alternative targets. Seven rockets can break one stone wall **or** two garage doors. Each row starts with the entire inventory. Compare ready explosives, confirmed crafting and conditional results. Expand the last column to check unreported amounts. Select the target to plan it.
- **Both** shows the raid loadout, remaining crafts and ingredients. Blank means unreported. Enter 0 to confirm an empty stock. Pipes can be supplied directly or made from the listed ingredients. Recipe details show these stages separately.

Switch to **Advanced** to compare every allowed explosive and a mixed plan. Right-click an explosive to use only that type. Left-click to add or remove other types. Click HP to separate one damaged piece. Material tags only affect display. **Clear plan** clears targets and stock. Only the workbench or mixing table preference is saved across sessions. Switching views keeps the current plan.

For one stone wall and one garage door with two rockets in stock, select rockets alone. Five more rockets cost 7,000 sulfur and 9,750 charcoal at the workbench or 6,500 charcoal at the mixing table, plus other ingredients. Entering gunpowder or explosives reduces the remaining craft costs. See [Raid data and assumptions](raid.md) for estimates, exceptions and artwork.

## General

Select **Language** to change the interface, tray menu and in-game notices. The default is English (UK). Arabic mirrors the layout. Preset names stay as entered. Windows controls the language of native file and colour pickers, system error details and key names. Release notes use the publisher’s original text.

Enable Windows startup or in-game status notifications, and export or import a TOML file containing presets and embedded SVGs. Recovery data, logs and the Windows startup registration stay local.

## Updates and removal

The in-app check requires a public GitHub release. While the repository is private, sign in to [GitHub Releases](https://github.com/julian-bruyers/RustBuddy/releases) in a browser to access available packages.

RustBuddy checks [julian-bruyers/RustBuddy](https://github.com/julian-bruyers/RustBuddy/releases/latest) for stable releases once a day while it is running. The installed app downloads the Windows x64 MSI, verifies its SHA-256 checksum and waits until Rust is closed. RustBuddy then closes, upgrades and starts again. Settings and the Windows startup preference are preserved.

Turn off **Automatic updates** under **General** to use manual downloads. **Check now** also works with automatic updates disabled. Portable copies always use manual downloads.

Uninstall RustBuddy from Windows Settings. The installer closes the app and removes its Windows startup entry. Your settings stay in `%LOCALAPPDATA%\RustBuddy`.
