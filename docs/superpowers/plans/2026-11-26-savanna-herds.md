# Savanna part 3: herds and the herd leader – implementation plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Make the savanna playable through to Victory, with herds of animals as enemies (ground herds that charge upwards at low flyers, flying flocks in formation, each with an optional tougher leader) and the herd leader boss, whose third phase charges out towards the camera and crashes back in.

**Architecture:**
- Flocks are ordinary enemies that share one path.
- A new `Flock` timeline event spawns an optional leader and its members at formation offsets.
- A `FlockMember` jitter makes the members move as a loose group.
- When a leader is killed, an observer rewrites the members' paths: flyers scatter and ground beasts stampede wildly.
- Ground beasts may carry a `LeapDef`. They leap at a low player and ram them through a new contact check.
- The herd leader is a second boss in `src/boss/herd_leader.rs`. It is spawned by the existing `Boss` event when the level has a `herd_leader` definition, and it uses the same `BossHealth` HUD, `BossPart` cleanup and `LevelComplete` path as the sandworm.

**Tech Stack:** Bevy 0.20 ECS (FixedUpdate 120 Hz, `GameSet`, Messages, observers), RON level data, headless Blender scripts for the models.

**Spec:** `docs/superpowers/specs/2026-11-26-savanna-design.md`, section "Del 3".

## Global Constraints

- Bevy 0.20 and the project's patterns: level data in RON, a timeline of sections and events, `PlanePos`, FixedUpdate at 120 Hz and `GameSet`.
- Free assets only. Models are built with headless Blender scripts that name their parts. Conventions: nose along −X, +Z up, +Y left, and every moving part's origin at its joint. Everything goes into `assets/CREDITS.md`.
- Never save `art/blender/enemies.blend`.
- Existing desert tests keep passing. The desert's content, pace and difficulty do not change.
- At least 60 fps in an optimized build on the user's Mac, with the largest flocks and the boss herd on screen. This caps the herd: `MAX_BOSS_HERD = 24` live boss-spawned members.
- Anti-goals: a flock must read as a flock you can mow down, enemy shots must stay visible, and the ground must stay fair at the higher speed.
- All work goes on master. Commit at the end of each task. Do not push.

## Review Focus

1. **A flock leader leaves without being killed.** If it flies off screen or is removed by a checkpoint restart, the flock must not scatter. The observer checks `hp <= 0`, like `start_collapse`. Test in Task 1.
2. **Checkpoint restart or Continue mid-boss, including phase 3 while the leader is out of the plane.** The leader, its herd, its landing warning and any pending flock calls are all removed. A fresh leader returns at full health. Test in Task 5.
3. **A ram must hit only once per leap and never while the player is invulnerable.** Test in Task 2.
4. **The boss herd must not grow without bound** over a long fight. Spawns stop at `MAX_BOSS_HERD`. Test in Task 4.
5. **The leader must not be damageable while it is out of the plane in phase 3.** It has no `InPlane`, like the submerged worm. Test in Task 5.

---

### Task 1: Flock event, formations, jitter and scatter

**Files:**
- Create: `src/flock.rs` (registered as `pub mod flock` in `src/lib.rs`; `FlockPlugin` added to `GamePlugin`)
- Modify: `src/level/data.rs` (new `EventKind::Flock` and `Formation`), `src/level/mod.rs` (enqueue the `Flock` event), `src/level/timeline.rs` (`PlannedSpawn` gains `flock: Option<FlockSlot>`), `src/enemies.rs` (`spawn_enemy` unchanged; the jitter system runs after `advance_enemies`, so make `advance_enemies` `pub(crate)`)

**Interfaces:**
- Produces:
  - `#[derive(Deserialize, Clone, Copy, Debug, PartialEq)] pub enum Formation { Line, Vee, Cluster }` in `data.rs`.
  - `EventKind::Flock { leader: Option<String>, member: String, at: Vec2, count: u32, formation: Formation, spacing: Vec2, interval: f32 }`. `count` is the number of members, excluding the leader. `interval` staggers the spawns the way `Spawn` does.
  - `pub fn formation_offset(formation: Formation, index: u32, spacing: Vec2) -> Vec2` in `flock.rs`. Index 0 is the leader's slot, at `Vec2::ZERO`.
  - `pub fn flock_jitter(t: f32, seed: f32) -> Vec2`. Smooth, with `|x|, |y| <= FLOCK_JITTER = 0.3`.
  - `#[derive(Component)] pub struct FlockMember { pub flock: u32, pub seed: f32 }` and `#[derive(Component)] pub struct FlockLeader(pub u32)`.
  - `#[derive(Component)] pub struct Scattered`.
  - `pub fn scatter_velocity(member: Vec2, leader: Vec2) -> Vec2` gives the unit direction from the leader to the member, times `SCATTER_SPEED = 7.0`, plus `(-3.0, 0.0)`. When the two points coincide, the direction falls back to `+Y`.
  - `pub const WILD_SPEED_FACTOR: f32 = 1.7`.
  - `pub(crate) fn scatter_flock(world_commands, flock: u32, at: Vec2, members: impl Iterator<...>)`. The shape is up to the builder. Task 4 calls it when the boss dies, so make it callable from a system with a `Query` over members.
  - `#[derive(Clone, Copy, Debug)] pub struct FlockSlot { pub flock: u32, pub leader: bool, pub seed: f32 }`. It is carried on `PlannedSpawn`, and `spawn_pending` inserts `FlockLeader` or `FlockMember` from it.
  - Flock ids come from a `FlockIds(u32)` resource that `restart_from_section` resets.

- [ ] **Step 1: Write the failing tests** in `src/flock.rs`:
  - `formation_offsets_are_distinct_and_lead_at_origin`:
    - Every formation gives `Vec2::ZERO` at index 0.
    - Indices 0..8 give pairwise distinct points for `spacing (1.2, 0.8)`.
    - `Vee`: index 1 and index 2 mirror each other in y, and both lie behind the leader (`x > 0`).
    - `Line`: `offset(3) == spacing * 3.0`.
  - `jitter_is_small_and_moves`: `flock_jitter` stays within ±0.3 on both axes over t in 0..20 s in 0.05 steps. It differs between t=0 and t=1, and between two seeds.
  - `scatter_points_away_from_leader`:
    - `scatter_velocity((2,1), (0,0))` has a positive dot product with `(2,1)`, and its x part is shifted by −3.
    - Coincident points give a finite velocity.
  - `flock_event_spawns_leader_and_members`:
    - Builds a `GamePlugin + LevelPlugin`-free app like `enemies::tests::test_app`, inserts a minimal `LevelData` with a leader def and a member def, and pushes a `Flock` event at t=0 with `count: 5, interval: 0.0`.
    - Runs `enqueue_level_events` and `spawn_pending` (make both `pub(crate)`).
    - Asserts one `FlockLeader` and five `FlockMember` entities, all sharing one flock id.
    - Asserts the members' spawn points equal `at + formation_offset(...)`.
    - Asserts one swarm is registered with `remaining == 6`.
  - `killed_leader_scatters_flyers_and_maddens_ground_beasts`:
    - Spawns a leader and two members: one with a `Weave` path, one with `Ground { speed: 3.0 }`.
    - Sets the leader's `hp = 0` and despawns it, as the collision code does.
    - After `world.flush()`, both members have `Scattered`.
    - The flyer's `EnemyBehaviour.path` is `Straight` with the scatter velocity, and its `fire` is `None`.
    - The ground beast's path is `Ground { speed: 5.1 }`.
    - Both members have `age == 0` and `spawn ==` their position at the moment of scatter.
  - `leader_leaving_alive_does_not_scatter` (Review Focus 1): the same setup, but the leader is despawned with `hp > 0`. No member gets `Scattered`.
  - `leaderless_flyers_scatter_when_one_is_shot`: the spec says flying flocks break up when hit.
    - A flock of four flyers with no leader. One member is killed (`hp = 0` and despawned).
    - The other three get `Scattered`.
    - A leaderless ground herd keeps running unchanged when one beast is killed.

- [ ] **Step 2: Run them to verify they fail.**
  Run `cargo test flock::`.
  Expected: they fail to compile because `formation_offset`, `Formation` and the other new items are missing.

- [ ] **Step 3: Implement the items.**
  - **Formations:**
    - `Vee` slot k = (i+1)/2 at `(k·spacing.x, ±k·spacing.y)`. Odd indices take +y, even indices −y.
    - `Cluster` uses golden-angle points at radius `spacing.x·√i`.
  - **Jitter:** two sines per axis, with periods of about 1.7 s and 2.3 s offset by `seed`. A system `apply_flock_jitter` in `GameSet::Movement`, `.after(advance_enemies)`, adds `flock_jitter(age, seed)` to `pos.curr`. Ground beasts (path `Ground`) get only the x part. `Scattered` members get no jitter.
  - **Scatter:** an observer `On<Remove<FlockLeader>>` reads the leader's `Health` and `PlanePos` and returns if `hp > 0`. Otherwise it rewrites every `FlockMember` of the same flock:
    - It sets `spawn = pos.curr`, `age = 0`, `next_fire = None` and inserts `Scattered`.
    - A flying member gets `path = Straight { vel: scatter_velocity }` and `fire = None`.
    - A ground member gets `path = Ground { speed: speed · WILD_SPEED_FACTOR }`, keeps its fire, and its `Leaper` (Task 2) is set to wild if present.
  - **Leaderless flyers:** a second observer, `On<Remove<FlockMember>>`, scatters a leaderless flock of flyers in the same way when a member dies with `hp <= 0`. It skips the flock if it has a living `FlockLeader` or if the dead member walked on the ground.
  - **The `Flock` event** registers one swarm of `count + leader` enemies. The reward is the leader def's `drop`, or the member def's drop when there is no leader.

- [ ] **Step 4: Run them to verify they pass.**
  Run `cargo test flock::`, then `cargo test`.
  Expected: everything passes, including the existing 308 tests.

- [ ] **Step 5: Commit.**
  `git add -A && git commit -m "feat: flocks with formations, jitter and scatter"`

### Task 2: Leaping ground beasts that ram the player

**Files:**
- Modify: `src/enemies.rs` (`EnemyDef.leap`, `Leaper` component, leap system), `src/combat/collision.rs` (`rams_hit_player`), `src/flock.rs` (scatter sets `wild`)

**Interfaces:**
- Consumes: `Scattered` from Task 1, `PlayerHit`, `TerrainProfile`, `LevelClock`.
- Produces:
  - `#[derive(Deserialize, Clone, Copy, Debug)] pub struct LeapDef { pub reach: f32, pub height: f32, pub secs: f32, pub cooldown: f32 }`.
  - `EnemyDef.leap: Option<LeapDef>` with `#[serde(default)]`, so every existing RON keeps parsing.
  - `#[derive(Component)] pub struct Leaper { pub def: LeapDef, pub since: Option<f32>, pub cooldown: f32, pub hit: bool, pub wild: bool }`, inserted by `spawn_enemy` when `def.leap` is set.
  - `pub const LEAP_WINDUP: f32 = 0.25`.
  - `pub fn leap_offset(def: &LeapDef, since: f32) -> f32`. It is 0 during the windup, then `height · 4u(1−u)` with `u = (since − LEAP_WINDUP)/secs`, and 0 once `u ≥ 1`.
  - `pub fn wants_to_leap(beast: Vec2, player: Vec2, ground_y: f32, def: &LeapDef) -> bool`. True when `|player.x − beast.x| <= def.reach` and `player.y − ground_y <= def.height + 1.0`.
  - `#[derive(Component)] pub struct Rams` marks an enemy whose body hurts on contact while it is leaping.

- [ ] **Step 1: Write the failing tests.**
  - In `enemies.rs`:
    - `leap_arc_rises_and_lands`: the offset is 0 at `since = 0.1`, about `height` at the middle, and 0 at and after the end.
    - `only_a_low_player_in_reach_triggers_a_leap`: four cases. True low and near. False high. False far ahead. False far behind.
    - `ground_beast_leaps_at_low_player`:
      - Test app with flat terrain at y=0 and `LevelClock`.
      - A player at `(10, 1.5)` and a ground beast with `leap: (reach: 2.5, height: 3.0, secs: 0.9, cooldown: 1.5)` that reaches x≈10.
      - Within the leap, the beast's `PlanePos.y` rises above `radius + 2.0`.
      - After landing, it rides at `radius` again.
    - `wild_beast_leaps_without_a_player`: `wild = true` and no player. A leap starts within `cooldown + 0.1` s.
  - In `collision.rs`:
    - `leaping_ram_hits_player_once`: a `Rams` enemy overlapping the player with `since` inside the arc gives exactly one `PlayerHit` over 20 ticks.
    - `ram_spares_invulnerable_player`: the same setup with `Invulnerable` on the player gives zero hits.
    - `grounded_beast_does_not_ram`: `since: None` and overlapping gives zero hits.

- [ ] **Step 2: Run them to verify they fail.**
  Run `cargo test leap ram`.
  Expected: they fail to compile.

- [ ] **Step 3: Implement.**
  - **The leap system** `leap_beasts` runs in `GameSet::Movement`, `.after(advance_enemies)` and `.before(apply_flock_jitter)`. For each beast:
    - It counts down the cooldown.
    - It starts a leap when the beast is idle, its cooldown is ready and either `wants_to_leap` or `wild` holds. A wild beast's cooldown is drawn from `cooldown · (0.8..1.3)` using its entity index as a seed.
    - It adds `leap_offset` to `pos.curr.y`.
    - When the arc ends, it clears `since` and `hit` and sets `cooldown = def.cooldown`.
  - **`rams_hit_player`** runs in the same set as `enemy_bullets_hit_player`. It looks at `(Rams, Leaper, PlanePos, Collider, InPlane)`. When `since` is past the windup, `!hit`, the bodies overlap (`distance < r1 + r2`) and the player has no `Invulnerable`, it writes `PlayerHit` and sets `hit = true`.
  - **`spawn_enemy`** inserts `Rams` together with `Leaper`.

- [ ] **Step 4: Run them to verify they pass.**
  Run `cargo test`.
  Expected: everything passes.

- [ ] **Step 5: Commit.**
  `git add -A && git commit -m "feat: ground beasts leap at low flyers and ram them"`

### Task 3: Herd, flock and herd-leader models

**Files:**
- Create: `art/blender/build_savanna_herds.py`, `art/blender/savanna_herds.blend`, and the GLBs `assets/models/herd_runner.glb`, `herd_bull.glb`, `flock_flyer.glb`, `flock_matriarch.glb` and `herd_leader.glb`
- Modify: `src/render/models.rs` (`ALL_MODELS` gains the five), `src/render/enemy_motion.rs` (tests), `assets/CREDITS.md`

**Interfaces:**
- Produces these models with named parts. The parts animate through the existing `animate_parts`: legs swing with the gait, wings flap, tails sway and glows pulse.

  | Model | Size (length or span) | Parts |
  |---|---|---|
  | `herd_runner` | ~1.4 long | `Body`, `Leg_L0..2`, `Leg_R0..2`, `Head`, `Tail`, `Glow` |
  | `herd_bull` | ~2.0 long, horned crest | the same, with a bigger `Glow` crest |
  | `flock_flyer` | ~1.2 span | `Body`, `Wing_L`, `Wing_R`, `Tail`, `Glow` |
  | `flock_matriarch` | ~2.2 span | the same parts |
  | `herd_leader` | ~6 long, ~3.5 tall | `Body`, `Leg_L0..2`, `Leg_R0..2`, `Neck`, `Head`, `Tail`, `Glow` (several `Vent_Glow_n` allowed) |

- They are alien beasts in the style of `build_savanna_life.py`: six legs, ochre and dusk-violet hide, and amber glow. The species design is the builder's call within that style.

- [ ] **Step 1: Write the failing test** `savanna_herd_models_have_named_parts` in `enemy_motion.rs`, modelled on `savanna_models_have_named_parts`:
  - Each of the five GLBs exists in `ALL_MODELS`.
  - Its node names, parsed with `part_for_name`, include the parts in the table: `Leg { side: Some(_), .. }` six times for the walkers, and `Wing(L)` and `Wing(R)` for the flyers.

- [ ] **Step 2: Run it to verify it fails.**
  Run `cargo test savanna_herd_models`.
  Expected: it fails because the models are missing.

- [ ] **Step 3: Write `build_savanna_herds.py` and run it headless.** It imports the helpers from `build_alien_life.py`, the same way `build_savanna_life.py` does. Run it with:
  ```bash
  /Applications/Blender.app/Contents/MacOS/Blender -b --factory-startup --python art/blender/build_savanna_herds.py
  ```
  Then add the five names to `ALL_MODELS`, and add the script to `assets/CREDITS.md` as an original model with no external assets.

- [ ] **Step 4: Run the test to verify it passes, and check the look.**
  - Run `cargo test`. Expected: everything passes.
  - Render a side view of each model to the scratchpad and look at it. The heads must point along −X, the legs must reach the ground and the wings must hinge at the body.

- [ ] **Step 5: Commit.**
  `git add -A && git commit -m "feat: herd, flock and herd-leader models"`

### Task 4: The herd leader, phases 1 and 2

**Files:**
- Create: `src/boss/herd_leader.rs`
- Modify: `src/boss/mod.rs` (`pub mod herd_leader`, plus a shared `#[derive(Component)] pub struct Boss` marker), `src/boss/sandworm.rs` (inserts `Boss` on the head), `src/level/data.rs` (`LevelData.herd_leader: Option<HerdLeaderDef>` with `#[serde(default)]`), `src/level/mod.rs` (the `Boss` event spawns the leader when `herd_leader` is set, otherwise the worm; the `bosses` query becomes `With<Boss>`)

**Interfaces:**
- Consumes: `BossHealth`, `BossPart`, `LevelComplete`, `fire_pattern`, `spawn_enemy`, `FlockMember`, `scatter_flock` and `formation_offset` (Task 1), the `herd_leader` model (Task 3), `ScriptedDeath`, `Invulnerable` and `SoundCue::{BossPhase, HeavyImpact}`.
- Produces:
  - **Data types:**
    - `HerdLeaderDef { hp: i32, radius: f32, model: String, phases: Vec<LeaderPhaseDef> }`.
    - `LeaderPhaseDef { hp_below: f32, patterns: Vec<FireDef>, herd: Option<HerdCall>, flock: Option<FlockCall>, charge: bool }`.
    - `HerdCall { enemy: String, interval: f32 }` spawns one beast at `x = PLAY_HALF_W + 1.5` on the ground every `interval`.
    - `FlockCall { member: String, leader: Option<String>, count: u32, formation: Formation, spacing: Vec2, interval: f32 }` spawns one flock every `interval`, at `(PLAY_HALF_W + 1.5, y)`, with y cycling through `[4.5, 2.0, 6.0]`.
  - `#[derive(Component)] pub struct HerdLeader { pub phase: usize, pub t: f32, ... }` on the root. The root also gets `Boss`, `BossPart`, `Hostile`, `ScriptedDeath`, `Health`, `Collider { radius }`, `PlanePos`, `Depth(0)` and `InPlane`. The model child gets `EnemyModel`, so `rig_enemy_model` builds its `EnemyRig`.
  - `#[derive(Component)] pub struct BossHerd` goes on every beast or flyer the leader spawns, together with `BossPart`, so a checkpoint restart removes them.
  - `pub const MAX_BOSS_HERD: usize = 24`.
  - `pub fn leader_home_x(t: f32) -> f32` is the leader's screen x: it strolls between 6 and 12 with a period of about 14 s. Its y is `ground_y + radius`.
  - The leader's own legs swing with `leg_swing(gait, index, side)` in a `animate_leader` PostUpdate system. Its neck bobs with the stride.
  - `pub(crate) fn spawn_herd_leader(commands, def, terrain, clock, models)` inserts `BossHealth { frac: 1.0 }`. The leader enters from the right: it starts at x = 20 and settles onto `leader_home_x` over 2 s.
  - **Phase changes** reuse `phase_for` from `sandworm.rs` (make it `pub`). They add `Invulnerable { secs: 1.5 }`, clear enemy bullets, shake the screen and play `SoundCue::BossPhase`. On entering phase index 1, the leader roars: its head rears via a `roar` timer of 1.2 s, and the flock calls begin.
  - **Death:**
    - The leader collapses: it sinks over 3 s with timed explosions, like the worm.
    - Every `BossHerd` member is scattered through `scatter_flock`.
    - Score +12 000 is added, `BossHealth` is removed and `LevelComplete` is written. On the savanna, which has no `next`, this means Victory.

- [ ] **Step 1: Write the failing tests** in `herd_leader.rs`. Use an `encounter()` helper like the sandworm's: it loads the real `savanna.ron` through `LevelPlugin` (the file gains its boss in Task 6; until then the helper parses an inline def), restarts at the boss section and ticks once.
  - `boss_event_spawns_the_herd_leader_not_the_worm`: exactly one `HerdLeader`, zero `Sandworm` and `BossHealth.frac == 1.0`.
  - `leader_strolls_on_screen`: over 30 s of ticks, `leader_home_x` stays within 6..12, and the leader's `PlanePos.x` after 3 s is within 0.5 of it.
  - `phase_one_herd_stampedes_past`:
    - After 6 s, at least `6 / interval − 1` `BossHerd` entities have spawned.
    - Every one of them has a `Ground` path, and every one spawned at x ≥ 17.
  - `boss_herd_is_capped` (Review Focus 4): with the herd interval set to 0.05 and 10 s of ticks, at most `MAX_BOSS_HERD` `BossHerd` entities are ever alive.
  - `phase_two_roars_and_calls_flocks`:
    - Setting hp to 66 % gives `Invulnerable`, a `BossPhase` sound and `phase == 1`.
    - Within `flock.interval + 0.1` s, `FlockMember` entities with `BossHerd` exist.
  - `herd_leader_death_scatters_herd_and_completes_level`:
    - hp is set to 1 and a player shot lands on the leader.
    - After the 3 s death, the leader is gone, every remaining `BossHerd` has `Scattered`, `BossHealth` is removed and score is ≥ 12 000.
    - After `app.update()` and `StateTransition`, the state is `AppState::Victory`.
  - In `src/level/mod.rs`: `desert_boss_event_still_spawns_the_worm`, a regression guard that the existing `sandworm::tests::encounter` still finds one `Sandworm`. The existing sandworm tests already cover this, so this test is optional when they run green.

- [ ] **Step 2: Run them to verify they fail.**
  Run `cargo test herd_leader`.
  Expected: they fail to compile.

- [ ] **Step 3: Implement.**
  - **Systems:**
    - `move_leader` (Movement) and `fire_leader` (Spawn). Firing is only allowed while the leader is `InPlane` and not `Invulnerable`, with the same `FireClock` logic as the worm. Extract a shared `FireClock` into `boss/mod.rs` if that is cleaner, and record a ruling either way.
    - `call_herd` (Spawn) honours `MAX_BOSS_HERD`.
    - `resolve_leader` (Cleanup, `.before(despawn_offscreen_bullets)`).
  - **Spawning:** herd beasts are spawned through `spawn_enemy` using the level's enemy registry, then tagged with `BossHerd` and `BossPart`. Flocks are spawned with the Task 1 formation and flock-id helpers, and members get `FlockMember`.

- [ ] **Step 4: Run them to verify they pass.**
  Run `cargo test`.
  Expected: everything passes, the sandworm tests included.

- [ ] **Step 5: Commit.**
  `git add -A && git commit -m "feat: the herd leader boss, stampede and flock call"`

### Task 5: Phase 3, the charge towards the camera

**Files:**
- Modify: `src/boss/herd_leader.rs`

**Interfaces:**
- Consumes: Task 4's leader and the `charge: bool` flag on the phase.
- Produces:
  - `pub enum ChargeStep { Run, Leap, Away, Warn, Crash }`.
  - `pub fn charge_step(cycle_t: f32) -> (ChargeStep, f32)` returns the step and its progress from 0 to 1. The cycle is 9 s long: Run 0–4, Leap 4–5, Away 5–6.2, Warn 6.2–7.5 and Crash 7.5–8.1. The remaining 0.9 s is Run again.
  - `pub const CHARGE_DEPTH: f32 = 14.0` is the z towards the camera at the top of the leap. The camera sits on +Z, so a bigger z means closer to it.
  - `pub fn leap_pose(from: Vec2, progress: f32) -> (Vec2, f32)` returns the position and depth. Depth eases out from 0 to `CHARGE_DEPTH`, and y rises by 4 at the middle.
  - `pub fn crash_pose(target_x: f32, ground_y: f32, progress: f32) -> (Vec2, f32)`. Depth eases in from `CHARGE_DEPTH` to 0, and the position ends at `(target_x, ground_y + radius)`.
  - **The warning:**
    - `#[derive(Component)] pub struct LandingWarning { pub x: f32, pub age: f32 }` also carries `BossPart`.
    - It is a flat emissive disc of radius `LANDING_RADIUS = 2.4`, lying on the ground at `x` and pulsing with `warning_pulse(age)`.
    - The mesh and material are only made when `Assets<Mesh>` exists, so headless tests still get the component.
  - **Target choice:** `target_x` is the player's screen x when Warn begins, clamped to −12..12. With no player, it is 0.
  - **Landing:**
    - It puts `InPlane` back and fires a `Ring(count: 14, speed: 5.0)` burst.
    - It shakes the screen and plays `SoundCue::HeavyImpact`.
    - It writes `PlayerHit` if the player is within `LANDING_RADIUS + player radius` horizontally and below `ground_y + 3.0`, and is not `Invulnerable`.
  - **While Leap, Away, Warn and Crash run:** the leader has no `InPlane`, fires nothing and keeps `Visibility::Hidden` during Away and Warn.

- [ ] **Step 1: Write the failing tests.**
  - `charge_cycle_timing`: `charge_step` at `[0.0, 4.5, 5.5, 7.0, 7.8, 8.5, 9.2]` gives `[Run, Leap, Away, Warn, Crash, Run, Run]`.
  - `leap_goes_towards_camera_and_crash_returns`:
    - `leap_pose(.., 1.0).1 == CHARGE_DEPTH`.
    - `crash_pose(.., 1.0) == ((x, g + r), 0.0)`.
    - The depth rises monotonically through the leap.
  - `phase_three_charge_is_untouchable_and_warned` (Review Focus 5):
    - The encounter is put in phase 3 (hp 30 %) and ticked into Away.
    - The leader has no `InPlane`, and a player shot at its last position leaves hp unchanged.
    - During Warn, exactly one `LandingWarning` exists, at the player's x.
    - After the crash, the leader has `InPlane` again, the warning is gone and enemy bullets exist (the ring).
  - `landing_hits_player_under_it`: the player stands under the warning, and the landing gives one `PlayerHit`. With the player 6 units away, it gives none.
  - `checkpoint_mid_charge_resets_the_fight` (Review Focus 2):
    - In phase 3, during Warn, call `restart_from_section(world, boss_section)`.
    - No `HerdLeader`, `BossHerd` or `LandingWarning` is left.
    - After two ticks, one fresh `HerdLeader` exists in phase 0 with `BossHealth.frac == 1.0`.

- [ ] **Step 2: Run them to verify they fail.**
  Run `cargo test herd_leader`.
  Expected: the new tests fail.

- [ ] **Step 3: Implement the charge** inside `move_leader` and `resolve_leader`, driven by a `charge_t` that only advances while the current phase has `charge: true`. The phase-3 herd comes from that phase's own `HerdCall` in the data, a denser wild-beast variant, so no extra code is needed.

- [ ] **Step 4: Run them to verify they pass.**
  Run `cargo test`.
  Expected: everything passes.

- [ ] **Step 5: Commit.**
  `git add -A && git commit -m "feat: herd leader charges towards the camera in phase three"`

### Task 6: The savanna timeline and the campaign end

**Files:**
- Modify: `assets/levels/savanna.ron`, `src/level/campaign.rs` (savanna tests), `src/level/data.rs` (shared wave checks), `README.md`, the `src/level/mod.rs` header

**Interfaces:**
- Consumes: everything above.
- **Content.** Exact values are the builder's call within these limits:
  - **Length:** about 240 s to the `Boss` event, at about t=232. The `End` event is removed.
  - **Sections, five of them, each a checkpoint:**
    1. Plains, from 0.
    2. Grassland, from about 45.
    3. Stampede, from about 100.
    4. Dusk Flocks, from about 160.
    5. Herd Leader, starting at the `Boss` event's t.
  - Section fog and light continue the existing look.
  - **Enemy defs:**
    - `herd_runner`: hp 1, radius 0.6, `Ground` speed about 3, leaps with reach 2.5, height 3, secs 0.9, cooldown 1.6, and has no fire.
    - `herd_runner_wild`: speed about 5, cooldown 1.0, used by the boss's phase 3.
    - `herd_bull`: a leader with hp about 8, radius 0.85, that fires `Aimed` upwards and drops `Weapon` or `Graze`.
    - `flock_flyer`: hp 1, radius 0.5, `Weave` or `Sine` path, a sparse single `Aimed` Orb and a `Graze` drop.
    - `flock_matriarch`: a leader with hp about 7, radius 0.8, firing an `Aimed` spread of Darts and dropping `Weapon`.
    - The existing desert machine copies stay, used less often.
  - **The `herd_leader` def:** hp about 1400 and radius 1.8, with three phases at 1.0, 0.66 and 0.33.
    - Phase 1: salvos over the herd (`Aimed` fans) and a herd of `herd_runner` every 0.9 s.
    - Phase 2: adds a flock call of `flock_flyer` in a Vee of 6, every 6 s, with a `Ring` pattern.
    - Phase 3: `charge: true`, herd `herd_runner_wild` every 0.5 s, flock call every 7 s.
  - **Density** builds from sparse flocks to dense stampedes. Each section spawns more enemies than the last, the boss section excluded.

- [ ] **Step 1: Write the failing tests** in `campaign.rs`, replacing `savanna_parses_and_ends` and `savanna_file_is_linked_and_ends`:
  - `savanna_parses_and_ends_with_the_herd_leader`:
    - The last event is `Boss`, and there is no `End`.
    - `herd_leader` is `Some` and `boss` is `None`.
    - The `Boss` event's t is between 220 and 260.
    - There are 5 sections, and the last one starts at the `Boss` event's t.
  - `savanna_waves_reference_known_enemies_and_reward`: every `Spawn` and `Flock` event, and every `HerdCall` and `FlockCall`, names a known enemy. Every wave has a reward, so its member or leader def has a `drop`.
  - `savanna_spawns_enough_and_builds_up`:
    - At least 45 waves (`Spawn` and `Flock`) and at least 320 enemies in total, counting each flock as `count + leader`.
    - Per-section totals are strictly increasing over the first four sections.
    - At least 12 waves are `Flock` events, and at least 4 of those have a leader.
  - Update `savanna_spawns_off_screen_and_in_bounds`:
    - It covers every point of a `Flock` event's formation (`at + formation_offset`).
    - `Ground`-path enemies are exempt from the in-the-ground check, because they snap to the terrain.
    - It adds a check that no two waves start within 0.6 s of each other at points closer than 1.0.
  - `savanna_boss_death_saves_the_high_score_and_shows_victory`: an app-level test like `herd_leader_death_scatters_herd_and_completes_level`, run through the real `LevelPlugin` and score plugin, with the score set to 50 000 first. It asserts `AppState::Victory` and that the high score `record_high_score` keeps has become ≥ 50 000. It uses the test high-score path that `score.rs` already provides.
  - `continue_on_savanna_restarts_in_the_savanna`: hand over to the savanna, move to section 2, kill the player down to Game Over and press Continue. The level is still `Savanna` and the clock is at section 2's start. If part 1 already has this test, reuse it and note that in the ledger.

- [ ] **Step 2: Run them to verify they fail.**
  Run `cargo test savanna`.
  Expected: they fail on the current 70-second `End` level.

- [ ] **Step 3: Write the new `savanna.ron`.** Then update the README's level list and controls, if anything changed, and the `src/level/mod.rs` header comment.

- [ ] **Step 4: Run the tests and look at the game.**
  - Run `cargo test` and `cargo clippy --all-targets -- -D warnings`. Expected: everything green.
  - Capture screenshots in the debug build:
    ```bash
    SPACESHOOTER_CAPTURE=1 SPACESHOOTER_CAPTURE_HANDOFF=1 SPACESHOOTER_CAPTURE_TIMES=<a flock wave>,<a stampede>,<boss phase 1>,<boss phase 3 warn> SPACESHOOTER_CAPTURE_FPS=1 cargo run
    ```
    Look at each image. Herds and flocks must read as groups, shots must stay visible, the warning must be clear and the frame rate must be at least 60 fps in the stampede and boss shots.

- [ ] **Step 5: Commit.**
  `git add -A && git commit -m "feat: four-minute savanna ending in the herd leader"`

---

**Done when** the savanna plays through from the desert handoff to Victory, all tests and clippy pass, the screenshots look right and the user has playtested the flocks and the boss.
