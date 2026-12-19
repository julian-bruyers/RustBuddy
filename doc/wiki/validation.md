# Windows acceptance tests

Record the build, Rust version, GPU driver, output, scaling, observed result and any exceptions. The following require an interactive machine and are separate from CI.

After `task bundle`, close Rust and RustBuddy and run `./scripts/test-tray.ps1 -Maintenance target/x86_64-pc-windows-msvc/release/maintenance.exe`. The test uses a fresh profile in the Windows temporary directory. It checks first run, subsequent background startup, single-instance activation and shutdown by the MSI helper with settings open and closed. Run `cargo test --locked windows_shell_roundtrip -- --ignored` for the native tray and off-screen overlay checks. Neither test changes the monitor curve.

- [ ] Switch through all seven languages under General. Check the tray menu, in-game messages, numerals, placeholders, glyphs and Arabic reading order. Restart and reimport a profile with a custom SVG and a Unicode preset name. Check existing settings without a language field start in English.
- [ ] Resize the window from 960 × 660 to full screen. Check that the crosshair stays centered and the preview shows more of the landscape at the same scale. Hotkeys and General should stay at the bottom of the sidebar.
- [ ] Launch twice, close settings, reopen from tray, enable and disable autostart, then exit. Verify one tray icon and one instance.
- [ ] Right-click the tray icon in Windows light and dark modes. Check the dark menu, highlight, check marks and preset submenu at different monitor scales. Select a preset with the arrow keys and Enter, then reopen and dismiss with Esc. With a Windows contrast theme enabled, verify that the system menu colours take precedence.
- [ ] Use a supported SDR monitor on NVIDIA with a second display. Capture the initial RGB curves. Toggle the correction, Alt+Tab repeatedly, minimize and exit both normally and after moving Rust. Verify original curves and an unchanged second monitor.
- [ ] Reset while paused, return to Rust and confirm no automatic reactivation. Check disconnection, recovery after a controlled process termination and an external calibration conflict. Use a disposable test profile.
- [ ] Try HDR and a mirrored display. Gamma must stay disabled. Verify that the independent crosshair remains usable.
- [ ] Cycle the four gamma presets and a custom curve using both shortcuts. Verify cycling with gamma off leaves the monitor alone. Compare the same preset before and after cycling to check for cumulative brightening. Test reset during a pause and recovery after an interrupted switch.
- [ ] Drag a point in RGB and one in Blue. Check the step buttons, channel reset, reload, Save As, restart and export/import. Run `cargo test --locked --release --bin rustbuddy night_cost -- --ignored --nocapture` to time CPU work separately from display driver calls. Compare in-game frame times with the same crosshair and HUD settings.
- [ ] Test windowed and borderless modes at different DPI values. Compare SVG preview with the client center. Confirm click-through and no focus loss during notifications.
- [ ] Run `cargo test --locked --bin rustbuddy windows_notice_slide -- --ignored` to check the native notification window off-screen. In Rust, switch between short and long preset names. Check that the 340 × 40 px box stays flush with the top and right edges of the game while sliding in and out. Trigger another message during exit and check that the slide reverses smoothly.
- [ ] With **Gameplay only** enabled, check the main menu, server browser, inventory, loot, crafting, map, death screen and Escape menu. Check the map with the hotbar visible. Aim at a door and away again. Compare the default sight and Classic at 20 px. Manual off must survive each transition.
- [ ] Compare frame times with **Gameplay only** enabled and disabled under the same conditions. Verify that focus loss and releasing the cursor hide the sight, and that switching monitors and changing resolution discard old results.
- [ ] Verify keyboard, modified keys, Mouse 4 and Mouse 5. Hold each toggle and check for a single transition.
- [ ] Save green, change to red, restart, reload green, save a red copy and export. Import on a second profile with the original SVG unavailable. Confirm invalid imports leave the selection intact.
- [ ] Check the update flow with an offline connection, an equal version, a draft, a prerelease, a skipped release and a newer stable release. Confirm there is no foreground interruption.
- [ ] Enable startup in an older MSI installation. With Rust running, check for a newer public release. Confirm that RustBuddy upgrades and restarts only after Rust exits. Check that presets, startup and the desktop shortcut are preserved.
- [ ] Uninstall while RustBuddy is running. Confirm the tray icon and startup entry disappear and settings remain. Repeat with a startup entry pointing to a portable copy and confirm that entry survives.

## Raid planner

Run `task check` for offline regression tests. Run `cargo test --locked --bin rustbuddy raid_preview -- --ignored` for offscreen German and Arabic screenshots under `target/`. With Rust installed, `cargo test --locked --bin rustbuddy check_game_icons -- --ignored` checks the Steam path and every item thumbnail. Run `task build`, `task bundle` and `./scripts/test-package.ps1` for the portable build, smoke test and package checksums. Reserve the MSI installation cycle for an isolated CI runner.

- [ ] At 960 × 660 and larger, switch all five tabs. Add a door by search, press Enter, edit numbers with Tab, remove it and reset. Verify all seven languages and Arabic reading order.
- [ ] Try seven rockets alone. Compare one stone wall with two garage doors. Add a wall and a garage door together and verify zero further crafts. Remove five rockets and compare both recipes against [the reference cases](raid.md).
- [ ] Split a pair of garage doors into 600 and 120 HP. Check four rockets in total. Try an empty quantity and invalid HP. Older results must disappear. Switch to Simple and back, then change the material filter. Counts must stay unchanged.
- [ ] Test all nine explosives, a single tag, both propane modes, an unsupported fire target and a large search. Compare unknown and zero stock. Restart with an old profile and verify the recipe default, then change it and restart again.
- [ ] Try the portable EXE and installed MSI offline with and without Rust. Test a missing PNG, a damaged PNG, manual choice of the Rust directory and a non-default Steam library. Existing HUD, shortcuts, gamma and tray tests still apply.

## HUD reference images

Use `cargo test --locked --release --bin rustbuddy classifier_cost -- --ignored --nocapture` to time the three pattern checks in memory. This excludes Windows screen reads, GPU synchronization and game frame time. Test those separately during play.

To replay the two reference scenes locally, set `RB_DOOR_PNG` and `RB_MAP_PNG` to 1920 × 1080 PNGs of the door interaction and map with the standard HUD scale. Run `cargo test --locked --bin rustbuddy reference_scenes -- --ignored`. Both images must include the hotbar and have the RustBuddy sight disabled. The test composites two sight presets in memory.
