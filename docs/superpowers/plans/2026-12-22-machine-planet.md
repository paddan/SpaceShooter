# Machine Planet, part 1 (style choice and Desert) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [x]`) syntax for tracking.

**Goal:** Add a MODERN / CLASSIC style choice and rebuild Desert as the machine planet in MODERN.

**Architecture:** `VisualStyle` lives in `GraphicsSettings`; `VisualStyle::replaces(biome)` is the one place that says which levels are converted. A new `src/machines/` module holds the hard-surface builder, procedural metal, enemy units, scenery and traffic. Classic code keeps its data and only gains a visibility check.

**Tech Stack:** Rust, Bevy 0.20, bevy_hanabi, existing WESL shaders.

**Spec:** docs/superpowers/specs/2026-12-22-machine-planet-design.md

## Global Constraints

- CLASSIC renders exactly as v0.1.11. MODERN is the default.
- No gameplay changes: paths, colliders, fire, score and level files stay untouched.
- Red and orange glow is reserved for enemies. Scenery stays at `z <= -1.5`.
- No new dependencies and no purchased assets.
- Launch the game with `SPACESHOOTER_MUTE=1` in every test run.

## Review Focus

- A `graphics.ron` saved before this change has no `style` field: it loads, keeps the other choices and gets MODERN.
- Switching style on the title screen swaps the scene behind the menu at once, both ways.
- Desert hands over to Savanna (not converted): modern pieces stop at the boundary, nothing vanishes on screen.
- A checkpoint restart or a new run rewinds the clock: scenery and traffic are functions of the clock and distance, so they do not jump or double.
- Pausing freezes all scenery movement.

### Task 1: Style choice
**Files:** Modify `src/render/graphics.rs`, `src/ui/menu.rs`, `src/render/capture.rs`
**Produces:** `enum VisualStyle { Modern, Classic }` with `name()`, `moved(i32)`, `replaces(Biome) -> bool`; `GraphicsSettings.style`; `MenuChoice::Style`.
- [x] Tests: `style_cycles_and_is_saved`, `settings_without_a_style_load_as_modern`, `classic_replaces_nothing`, `the_style_button_switches_the_look`
- [x] Implement; `SPACESHOOTER_CAPTURE_GRAPHICS=classic` selects the style in captures

### Task 2: Hard-surface builder and metal
**Files:** Create `src/machines/{mod,hull,skin}.rs`
**Produces:** `Hull::{plate, prism, tube, ring}`, `Hull::mesh() -> Mesh` with positions, normals, UVs, tangents and colours; `Kit` resource with `metal`, `far_metal`, `stone`, `glow`, `beam` materials.
- [x] Tests: every primitive is closed, finite, wound outwards and has unit normals and tangents
- [x] Implement; the panel textures are generated at startup and tile

### Task 3: Desert units and the boss
**Files:** Create `src/machines/units.rs`; modify `src/veyra/forms.rs`, `src/veyra/forms/frontier.rs`
**Produces:** `units::unit(name) -> Option<Unit>` for the eight Desert models; `Sun Eater` head, segment and armour.
- [x] Tests: all Desert models have a unit, each fits within 1.7 collider radii, none in CLASSIC
- [x] Implement; winged units stay level, round ones tumble, engines flicker

### Task 4: Ruins, foundries and data centres
**Files:** Create `src/machines/desert.rs`; modify `src/render/{desert_sky,terrain_blend}.{rs,wesl}`, `models.rs`, `wildlife.rs`, `scene.rs`
- [x] Tests: scenery never crosses the play plane, wraps off screen, hides outside Desert and in CLASSIC
- [x] Implement sky, ground and light behind a style uniform that is 0 in CLASSIC

### Task 5: Traffic and explosions
**Files:** Create `src/machines/traffic.rs`; modify `src/render/vfx.rs`
- [x] Tests: movers stay behind the plane and wrap off screen; CLASSIC keeps its explosion layers
- [x] Implement

### Task 6: Verify
- [x] `cargo test`, `cargo clippy --all-targets`
- [x] Captures of Desert at 9, 24, 70, 130, 185 and the boss in both styles; CLASSIC compared with the pictures taken before the change
- [x] Frame rate in both styles with `SPACESHOOTER_CAPTURE_FPS=1`

## Part 2: the other nine levels

Every level has a file of enemies in `src/machines/units/` and one of scenery in `src/machines/landscape/`. Bosses, hazards and other staged pieces wear a `Costume` from `src/machines/costumes/`; the classic mesh stays underneath. `VisualStyle::replaces` is gone, since every level is converted.

- [x] Tests: every level has a landscape and traffic, every enemy model has a unit, every costume is built, a level that takes over at once leaves nothing standing
- [x] Captures of all levels and bosses in MODERN, level handoffs, pause, style change and restart; all ten levels in CLASSIC compared with the pictures taken before the change
- [x] Frame rate in all ten levels in MODERN
