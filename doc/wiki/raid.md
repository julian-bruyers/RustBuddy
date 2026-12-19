# Raid planner data and assumptions

Rust PC, vanilla. Reference snapshot dated 18 December 2026. The reference calculator does not identify an exact game build. These checks cover published values and arithmetic. They do not measure damage on a live server. Modded servers, patches, hit placement, distance and weapon choice can change results.

## Reproducible checks

The [RustExplore raid calculator](https://rustexplore.com/tools/raid-calculator) and its [stone wall](https://rustexplore.com/world/construction/wall-stone) and [garage door](https://rustexplore.com/items/construction/wall-frame-garagedoor) pages supply the baseline. Compare **one** full-health target with a single selected weapon, no inventory and workbench powder. Separate rows in RustBuddy are alternatives. Do not add them together.

| Target | Weapon | Units | Sulfur | Charcoal |
| --- | --- | ---: | ---: | ---: |
| Stone wall | Rocket | 4 | 5,600 | 7,800 |
| Stone wall | C4 | 2 | 4,400 | 6,000 |
| Stone wall | Satchel | 10 | 4,800 | 7,200 |
| Stone wall | Explosive 5.56 | 182 | 4,550 | 5,460 |
| Stone wall | Beancan | 46 | 5,520 | 8,280 |
| Garage door | Rocket | 3 | 4,200 | 5,850 |
| Garage door | Satchel | 9 | 4,320 | 6,480 |

[Independent test fixture](../../resources/raid/rustexplore.txt) records 32 target rows across nine weapons including unavailable combinations. Additional structural shapes reuse the appropriate material and HP profiles in [the catalog](../../src/raid/catalog.rs). Do not assume every shape was independently tested. [Armored hatches](https://rusthelp.com/items/armored-triangle-ladder-hatch) use the 1,000 HP door profile. On game updates check each changed profile and recipe against published values before updating the fixtures. Run `cargo test --locked --bin rustbuddy raid::` offline.

## Damage and search

- Hard side, separate direct hits, no splash shared between targets. Full-health pure variants use published hit thresholds. Partial HP and mixed results are estimates. Where available, [damage per hit](https://www.gameserverkings.com/knowledge-base/rust/rust-raid-chart/) is used if consistent with that threshold. Otherwise the planner interpolates from the full-health threshold. Mixed results cannot account for every weapon or hit location.
- [Explosive ammo](https://rusthelp.com/building/stone-wall) uses the Assault Rifle baseline of 182 shots. The semi-automatic rifle can require 185. [Crafting](https://wiki.facepunch.com/rust/item/ammo.rifle.explosive) produces pairs. One shot on each of two targets shares one batch.
- [Propane bombs](https://rusthelp.com/items/propane-explosive-bomb) share a single stock. Placed and launched bombs take seven and four hits respectively on a stone wall. The test fixture uses launched bombs. [Incendiary rockets](https://rusthelp.com/items/incendiary-rocket) are variable and only contribute to conditional capacity. A dash means no supported value.
- The planner enumerates integer weapon combinations per piece. It scores the combined raid against the original stock. Confirmed plans rank ahead of conditional ones and those with known shortages. Within each group it prefers predictable damage over fire, then lowest sulfur needed to craft, charcoal and weapon count. Raw sulfur already on hand reduces the shortage, not the recipe cost.
- Searches with many combinations or targets have a work limit. A warning marks a feasible result whose optimality is unknown. Inventory rows marked ≈ are best found counts. Each conditional craft needs a reported ingredient to bound its quantity. Unknown co-ingredients are listed for checking.

## Recipes and assets

[Recipes](../../src/raid/crafting.rs) expand remaining demand once per stage. For example, four [rockets](https://rusthelp.com/items/rocket) require eight [pipes](https://rusthelp.com/items/metal-pipe). If none are available, making them uses 16 high quality metal and 160 scrap. The pipe and raw material rows describe the same requirement. [Gunpowder](https://rusthelp.com/items/gun-powder) yields ten units for 20 sulfur and either 30 or 20 charcoal. The mixing table preference changes this step only. A [satchel](https://wiki.facepunch.com/rust/item/explosive.satchel) consumes four beancans even if direct beancan use is disabled. Assume the necessary blueprints, tools and workbench are available.

Steam discovery uses the local Steam path and libraryfolders.vdf. The manual picker accepts a Rust root or its Bundles/items folder for this session. Only the named PNGs in the catalog are read. They remain local to the player's installation. No Facepunch or RustExplore artwork is redistributed. Missing images leave labels and calculations available. The [building atlas](../../resources/raid/buildings.png) is original procedural geometry with generated surface materials. Regenerate it with `python scripts/render-raid.py` using NumPy and Pillow. No image download is required.
