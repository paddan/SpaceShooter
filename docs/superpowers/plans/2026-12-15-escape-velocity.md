# Escape Velocity Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Add level 9 "Escape Velocity" after Crown of Ash, with seven new enemies, four new bullet patterns and the boss The Orrery.

**Architecture:** A new `Biome::Orbit` on the Veyra guardian framework, as Caldera and Abyss. Patterns live in `combat/patterns.rs` with their in-flight motion in `combat/trajectories.rs`; the boss in `veyra/orbit.rs`; models, scenery and boss meshes in `veyra/forms/orbit.rs`; the sky in `render/desert_sky.wesl`.

**Tech Stack:** Rust, Bevy 0.20, WGSL/WESL, RON level files.

**Spec:** docs/superpowers/specs/2026-12-15-escape-velocity-design.md

## Global Constraints

- Level id `orbit`, name `Escape Velocity`, boss HUD name `THE ORRERY`.
- Armed enemies in `orbit.ron` use only `Lance`, `Halo`, `Curtain`, `Slingshot`.
- Seven enemy models, none used in an earlier level.
- Per-minute spawn counts: above Crown of Ash, at most 6 % above.
- `cargo test --release` stays green.

## Review Focus

- A pilot hugging a screen edge: Halo/Slingshot/Lance shots must still leave the playfield (no immortal bullets) — test in Task 2.
- Curtain opening must always lie inside the playfield, even with the pilot at the top or bottom edge — test in Task 2.
- Continuing from the boss section (restart_from_section 4) must spawn The Orrery — campaign test in Task 5.
- Hand-over from the Worldsmith must hide the lava lake and terrain — visual check in Task 6.
- Parry of the new shots: reflected Lance beads must not keep their hang/flight motion — covered by `fly` removing `Flight` for non-enemy shots (existing), checked in Task 2.

---

### Task 1: Biome plumbing and level file

**Files:** `src/level/biome.rs`, `src/level/mod.rs`, `src/level/campaign.rs`, `src/combat/mod.rs`, `src/render/projectiles/threats.rs`, `src/render/terrain_mesh.rs`, `src/veyra/mod.rs`, `src/veyra/forms/ocean.rs`, `src/ui/menu.rs`, `assets/levels/caldera.ron`, create `assets/levels/orbit.ron`.

- [ ] Add `Biome::Orbit`; add it beside every `Biome::Caldera` match (bullet bake list, `threat_speed` ≈ 1.3–1.43, threat palette + glyph, dune scale, hand-over terrain replace + `TerrainRebuild::ALL`, boss spawn branch, `contact`).
- [ ] `LEVELS` gets `("orbit", "Escape Velocity")`; caldera gets `next: Some("orbit")`.
- [ ] Generate `orbit.ron` (script in scratchpad) with sections at 0/60/120/180/240, `Boss` at 240, ground at `-60`.
- [ ] Tests: menu cycles to "Escape Velocity"; distinct speed/palette tests include Orbit.

### Task 2: Four patterns

**Files:** `src/combat/patterns.rs`, `src/combat/trajectories.rs`, `src/enemies.rs`.

**Produces:** `Pattern::{Lance{beads,speed,length}, Halo{count,radius,speed,spin}, Curtain{rows,gap,speed,amp}, Slingshot{count,speed}}`, `Motion::{Lance, Halo{drift,radius,phase,spin}, Curtain{phase,amp}, Slingshot{anchor}}`, `pub(crate) fn motion_for(pattern, origin, target, shot) -> Option<Motion>` used by `fire_pattern` and the boss.

- [ ] Tests: lance beads lie on the aim line and hang < 1 u/s before 0.8 s, then move at `speed`; halo shots stay at `radius` from a centre moving at `speed`; curtain opening is 2.6 above/below the pilot (clamped inside ±8) and alternates; slingshot shots start moving away and end closer to the anchor; every pattern's shots leave a ±2-margin playfield within 6 s for a pilot at each corner.

### Task 3: Seven models and the level's enemies

**Files:** create `src/veyra/forms/orbit.rs`, modify `src/veyra/forms.rs`, `assets/levels/orbit.ron`.

- [ ] `NAMES`: `ion_skimmer, cirrus_ray, aurora_veil, picket_sat, mirror_drone, debris_hulk, lancer`; `creature(name) -> (Form, Form)`.
- [ ] Test (in `veyra/orbit.rs`): seven unseen models, only the four new patterns, per-minute counts within 6 % above caldera.

### Task 4: Sky and scenery

**Files:** `src/render/desert_sky.rs`, `src/render/desert_sky.wesl`, `src/veyra/forms/orbit.rs`.

- [ ] `clock.y` = 1 caldera, 2 orbit; `orbit_sky(q, t, age)`: atmosphere → aurora → black + stars + planet limb with caldera glow → growing moon.
- [ ] Scenery pieces: rising cloud wisps/speed streaks (fading with altitude), background debris (t ≥ 150); terrain hidden.

### Task 5: The Orrery

**Files:** create `src/veyra/orbit.rs`, modify `src/veyra/mod.rs` (Guardian field `rig`, spawn name/hp 1340, `guard` branch, HUD), `src/veyra/forms/orbit.rs` (boss meshes), `src/level/campaign.rs` test.

- [ ] Pure geometry: `ring_angle(k, cycle, bearing) -> f32` meets `bearing` exactly at align time; test it.
- [ ] Cycle: align 0–1.6, sightline 0.6–1.9, lance at 1.9, core open 1.9–3.9; phase 1 adds mirrored lance and halo bursts; phase 2 adds the sweeping ring with two gaps.
- [ ] Campaign test runs caldera → orbit → kill ORRERY → Victory.

### Task 6: Verify and document

- [ ] `cargo test --release`; capture screenshots at 10/70/130/200 and the boss phases with `SPACESHOOTER_CAPTURE_LEVEL=orbit`; tune.
- [ ] README campaign paragraph and screenshot.
