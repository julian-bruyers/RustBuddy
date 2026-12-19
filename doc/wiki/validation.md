# Windows acceptance tests

Record the build, Rust version, GPU driver, output, scaling, observed result and any exceptions. The following require an interactive machine and are separate from CI.

- [ ] With **Gameplay only** enabled, check the main menu, server browser, inventory, loot, crafting, map, death screen and Escape menu. Check the map with the hotbar visible. Aim at a door and away again. Compare the default sight and Classic at 20 px. Manual off must survive each transition.
- [ ] Compare frame times with **Gameplay only** enabled and disabled under the same conditions. Verify that focus loss and releasing the cursor hide the sight, and that switching monitors and changing resolution discard old results.

## HUD reference images

Use `cargo test --locked --release --bin rustbuddy classifier_cost -- --ignored --nocapture` to time the three pattern checks in memory. This excludes Windows screen reads, GPU synchronization and game frame time. Test those separately during play.

To replay the two reference scenes locally, set `RB_DOOR_PNG` and `RB_MAP_PNG` to 1920 × 1080 PNGs of the door interaction and map with the standard HUD scale. Run `cargo test --locked --bin rustbuddy reference_scenes -- --ignored`. Both images must include the hotbar and have the RustBuddy sight disabled. The test composites two sight presets in memory.
