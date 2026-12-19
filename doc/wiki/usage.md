# Using RustBuddy

## Tray and hotkeys

With Rust in focus, press **F9** to toggle the crosshair or **F10** to toggle gamma. **Ctrl + F10** restores the original gamma even outside Rust. Profiles that still use either previous default layout switch automatically. Custom layouts stay unchanged.

Click **RB** in the notification area or start the application again. Closing settings leaves the tray active. Select **Quit** to exit. If a global hotkey is in use, pick another under **Hotkeys**. Click the binding and press the desired key with optional Ctrl, Shift or Alt. Esc cancels capture. The two side buttons are labeled Mouse 4 and Mouse 5. Rust may also receive the same input.

## Crosshair

Choose one of six shapes or import a vector SVG up to 128 KiB. Use paths and basic shapes with numeric stroke widths. Convert text to paths. External files, embedded images, filters, scripts, masks, patterns and symbol references are unsupported. The line-width factor changes numeric strokes. Filled paths have no editable line width. Choose original colors or use a swatch, six-digit hex or the round color picker. Set the outline to zero to disable it.

Adjustments update the current sight immediately. The preview zoom only affects the preview. Type a name and choose **Save As** to store a snapshot. **Save** overwrites the selected preset. Selecting another preset replaces the current draft. Use the tray or assign previous and next hotkeys to switch during play.

**Gameplay only** is on by default and replaces **Hide in menus** using the same saved preference. RustBuddy waits for a focused Rust window, a hidden pointer locked near the center and the six-slot hotbar. It hides the sight on the map and when a filled white interaction dot appears. Manual off always wins. Turn this option off to use the hotkey alone while Rust is focused.

Automatic detection reads one region at a time. At 1080p it checks an 18 × 18 square at the center, a 112 × 440 strip on the right and an 800 × 168 strip at the bottom. Once gameplay is confirmed, the low-priority worker spaces reads 80–125 ms apart depending on capture cost. It checks the center every other turn, the map twice and the belt once per six turns. A change in the HUD can take several tenths of a second to register.

Loss of focus or mouse lock hides the sight without waiting for an image. While the map is detected or the belt is missing, only the blocking region is checked every 200 ms. The worker stops sampling when the sight is disabled or Rust loses focus or mouse lock. Images stay in memory and are never saved or uploaded. Rust keeps control of the mouse.

This is visual detection. Hidden HUDs, custom UI scales or unavailable screen pixels may leave the sight hidden. A large opaque custom sight can cover the interaction dot. Try a sight with an open center if detection misses interactions.

## General

Select **Language** to change the interface, tray menu and in-game notices. The default is English (UK). Arabic mirrors the layout. Preset names stay as entered. Windows controls the language of native file and colour pickers, system error details and key names. Release notes use the publisher’s original text.

Enable Windows startup or in-game status notifications, and export or import a TOML file containing presets and embedded SVGs. Recovery data, logs and the Windows startup registration stay local.
