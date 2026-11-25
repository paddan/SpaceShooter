# SpaceShooter Desert POC – Implementationsplan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Mål:** En spelbar 2.5D-shmup med en bana (öken, 4–5 min) i Rust/Bevy för macOS. Kärnmekanikerna är graze, parry, räddningsbara wingmen, powerups, en dödlig terräng och en mekanisk sandmask som boss.

**Arkitektur:** All spellogik körs i `FixedUpdate` (120 Hz) på 2D-komponenter (`PlanePos`, `Collider`) i spelplanet z=0. Renderingen är 3D (PBR, atmosfär, dimma, bloom) och interpolerar fram `Transform` från `PlanePos`. Regler och matematik är rena funktioner med enhetstester, och Bevy-systemen är tunna lager som anropar dem. Banan (tidslinje, fiender, terrängprofil, ljus och väder) är data i `assets/levels/desert.ron`.

**Teknik:** Rust 1.99, `bevy = "0.20.1"`, `leafwing-input-manager = "0.22"`, `bevy_hanabi = "0.20"`, `noise = "0.9"`, `serde = "1"` (derive), `ron = "0.12"`. Ljud via Bevys inbyggda `bevy_audio`.

**Spec:** `docs/superpowers/specs/2026-11-20-desert-poc-design.md`. Läs den före varje uppgift. Planen argumenterar utifrån den.

## Globala begränsningar

- Plattform: macOS på Apple Silicon. Målmaskin: Mac Studio M5 Max med skärmen 7680×3240.
- Bildfrekvens: stabila 60 fps som minimum, helst skärmens uppdateringsfrekvens. Hundratals samtidiga kulor utan att frekvensen sjunker.
- Spelplanet är z=0. Synlig spelyta är 32×18 världsenheter (`PLAY_HALF_W = 16.0`, `PLAY_HALF_H = 9.0`), med x åt höger och y uppåt. Skeppet flyger åt höger och världen scrollar från höger till vänster.
- Skeppet har ingen acceleration och ingen tröghet. Det stannar så fort man släpper.
- Bara entiteter med `InPlane` kan skjuta, träffas eller kollidera.
- Dimma påverkar aldrig kulor, spelaren, wingmen eller fiender i spelplanet (`fog_enabled: false` på deras material).
- Fiendekulor är självlysande i kalla, starka färger som inte finns i ökenpaletten: magenta `#FF2BD6` och cyan `#29E6FF`, med vit kärna.
- Grafik laddas från `assets/models/<namn>.glb` om filen finns, annars används en procedurell platshållare. Kodändringar ska inte behövas för att byta in köpta modeller.
- Banor, fiendetyper, kulmönster och vapen ligger som data i RON och laddas om med F5 i debug-byggen.
- Alla nedladdade tredjepartsfiler måste vara CC0 och listas i `assets/CREDITS.md`. **Fråga användaren innan varje nedladdning.** Bygget måste fungera även utan nedladdade filer, med procedurella reservalternativ.
- Kodidentifierare på engelska. Text i spelet på engelska. *Byggarens beslut, enligt specen.*

## Granskningsfokus

1. **Ultrabred skärm och fönsterstorlek.** På skärmen 7680×3240 (bildförhållande 2,37) eller i ett smalt fönster ska hela spelytan på 32×18 alltid synas utan att sträckas ut. Kulor och fiender rensas vid spelytans kant, inte vid fönsterkanten. Det testas i Task 1 (`camera_fit_*`).
2. **Hack och fokusförlust.** Om fönstret tappar fokus eller en frame tar lång tid ska spelet pausa, inte "teleportera" spelaren genom kulor. Det testas i Task 2 (`focus_lost_pauses`) och Task 1 (`max_substeps_clamped`).
3. **Gamepad kopplas ur mitt i spelet.** Spelet ska pausa. Det testas i Task 2 (`gamepad_disconnect_pauses`).
4. **Återuppståndelse i ravinen.** Spelaren får aldrig återuppstå inuti terräng eller direkt i kulregn. Det testas i Task 6 (`safe_spawn_inside_ravine`) och Task 7 (`respawn_clears_bullets_and_is_safe`).
5. **Parry och träff i samma tick, och parry med för lite energi.** En parry som trycks i samma tick som en träff ska vinna, och med under 50 % i mätaren händer ingenting och ingen energi dras. Det testas i Task 9 (`parry_same_tick_beats_hit`, `parry_rejected_below_cost`).

---

## Filstruktur

```
Cargo.toml
src/main.rs                 App: DefaultPlugins + GamePlugin, fönsterinställningar
src/lib.rs                  GamePlugin, moduldeklarationer
src/core/mod.rs             Konstanter, GameSet, PlanePos/Depth/InPlane/Collider, interpolering
src/core/geom.rs            Rena kollisionsfunktioner
src/core/camera_fit.rs      Kameraavstånd för en spelyta som alltid syns hela
src/state.rs                AppState, paus, fokusförlust
src/input.rs                Action + leafwing-mappning, gamepadfrånkoppling
src/player.rs               Spelarrörelse, fokusläge, spawn
src/combat/mod.rs           Faction, Bullet, Health, meddelanden
src/combat/weapons.rs       Spelarens vapennivåer 1–3
src/combat/patterns.rs      Kulmönster → BulletSpawn
src/combat/collision.rs     Träffsystem
src/enemies.rs              EnemyDef-instansiering, banor (paths), skjutande
src/level/data.rs           RON-strukturer för LevelData
src/level/timeline.rs       LevelClock, händelser, checkpoints, F5-omladdning
src/level/terrain.rs        TerrainProfile (spline), kollision, säker spawn
src/mechanics/lives.rs      Liv, odödlighet, återuppståndelse, game over/fortsätt
src/mechanics/score.rs      Poäng, multiplikator, high score på disk
src/mechanics/graze.rs      Graze-mätare
src/mechanics/parry.rs      Parry-tillstånd och reflektion
src/mechanics/powerups.rs   Powerups
src/mechanics/wingmen.rs    Fångade piloter, formation, förmågor, förlust, parry-puls
src/boss/sandworm.rs        Sandmasken: faser, segment, mönster
src/render/models.rs        ModelLibrary: glb eller procedurell platshållare
src/render/scene.rs         Kamera, sol, atmosfär, bloom, dimma per sektion
src/render/terrain_mesh.rs  Terrängmesh i chunkar från TerrainProfile
src/render/materials.rs     Delade material (kulor, fog-undantag)
src/render/vfx.rs           Hanabi-effekter, parry-chockvåg
src/render/heat_haze.rs     Post-process för värmedallring (bara bakom spelplanet)
src/audio.rs                Ljudeffekter och musik
src/ui/{mod,menu,hud,screens}.rs
assets/levels/desert.ron
assets/CREDITS.md
```

Tester ligger i `#[cfg(test)] mod tests` i samma fil. Testkommandot är `cargo test --lib <modul>::tests::<namn>`. Bevy-integrationstester använder `App::new().add_plugins((MinimalPlugins, StatesPlugin))` och anropar `app.update()`.

---

### Task 1: Projektskelett, kärntyper, geometri, kamerapassning

**Filer:**
- Skapa: `Cargo.toml`, `src/main.rs`, `src/lib.rs`, `src/core/mod.rs`, `src/core/geom.rs`, `src/core/camera_fit.rs`, `src/state.rs`

**Gränssnitt:**
- Producerar:
  - `pub const PLAY_HALF_W: f32 = 16.0; pub const PLAY_HALF_H: f32 = 9.0; pub const FIXED_HZ: f64 = 120.0; pub const MAX_FRAME_DELTA_SECS: f32 = 0.05;`
  - `#[derive(SystemSet)] pub enum GameSet { Input, Movement, Spawn, Collision, Resolve, Cleanup }`: kedjad i `FixedUpdate`, körs bara i `AppState::Playing`.
  - `#[derive(Component)] pub struct PlanePos { pub curr: Vec2, pub prev: Vec2 }` med `PlanePos::new(p: Vec2)` och `set(&mut self, p: Vec2)` (sätter prev=curr, curr=p). `pub struct Depth(pub f32)` (0 = i planet). `pub struct InPlane` (markör). `pub struct Collider { pub radius: f32 }`.
  - System `interpolate_transforms` (PostUpdate): `Transform.translation = prev.lerp(curr, overstep_fraction).extend(depth)`.
  - `geom::circles_overlap(a: Vec2, ra: f32, b: Vec2, rb: f32) -> bool`, `geom::swept_hit(p0: Vec2, p1: Vec2, r_moving: f32, center: Vec2, r: f32) -> bool` (segmentet p0→p1 mot en cirkel, mot tunnling), `geom::in_playfield(p: Vec2, margin: f32) -> bool`.
  - `camera_fit::camera_distance(fov_y_rad: f32, aspect: f32) -> f32`: avståndet där spelytan 32×18 syns helt.
  - `#[derive(States)] pub enum AppState { #[default] Loading, Menu, Playing, Paused, GameOver, Victory }`.
  - `GamePlugin`, som senare uppgifter lägger sina plugins i.

- [ ] **Steg 1: `cargo init --lib --name space_shooter`, lägg till beroenden från Teknik, `[profile.dev] opt-level = 1`, `[profile.dev.package."*"] opt-level = 3`.**
- [ ] **Steg 2: Skriv tester som ska misslyckas**

```rust
// geom.rs
#[test] fn circles_overlap_touching() { assert!(circles_overlap(Vec2::ZERO, 1.0, Vec2::new(2.0,0.0), 1.0)); }
#[test] fn circles_apart() { assert!(!circles_overlap(Vec2::ZERO, 1.0, Vec2::new(2.01,0.0), 1.0)); }
#[test] fn swept_hit_catches_tunneling() {
    // kulan hoppar från x=-2 till x=2 i ett tick, en cirkel med r=0.15 i origo
    assert!(swept_hit(Vec2::new(-2.0,0.0), Vec2::new(2.0,0.0), 0.1, Vec2::ZERO, 0.15));
    assert!(!swept_hit(Vec2::new(-2.0,1.0), Vec2::new(2.0,1.0), 0.1, Vec2::ZERO, 0.15));
}
// camera_fit.rs
#[test] fn camera_fit_ultrawide_height_bound() {
    let fov = 30f32.to_radians(); let d = camera_distance(fov, 7680.0/3240.0);
    let half_h = d * (fov/2.0).tan(); assert!((half_h - 9.0).abs() < 1e-3);
}
#[test] fn camera_fit_narrow_width_bound() {
    let fov = 30f32.to_radians(); let a = 1.2; let d = camera_distance(fov, a);
    let half_w = d * (fov/2.0).tan() * a; assert!((half_w - 16.0).abs() < 1e-3);
}
// core/mod.rs (App-test)
#[test] fn max_substeps_clamped() { /* Time<Virtual>.max_delta == Duration::from_secs_f32(MAX_FRAME_DELTA_SECS) efter att GamePlugin lagts till */ }
#[test] fn plane_pos_set_shifts_prev() { let mut p = PlanePos::new(Vec2::X); p.set(Vec2::Y); assert_eq!((p.prev,p.curr),(Vec2::X,Vec2::Y)); }
```

- [ ] **Steg 3: Kör `cargo test --lib`.** Förväntat: kompileringsfel eller FAIL.
- [ ] **Steg 4: Implementera.** `GamePlugin` sätter `Time::<Fixed>::from_hz(FIXED_HZ)` och `Time<Virtual>::set_max_delta`. `main.rs` öppnar fönstret "SpaceShooter" i 1920×1080 och växlar helskärm med `Cmd+F`. I `Loading` går man direkt till `Menu`, tills Task 5 lägger in laddning.
- [ ] **Steg 5: Kör `cargo test --lib` (PASS) och `cargo run`.** Förväntat: ett tomt fönster öppnas utan panik.
- [ ] **Steg 6: Commit** `feat: project skeleton, core types, geometry, camera fit`

### Task 2: Input, paus och spelarrörelse

**Filer:** Skapa `src/input.rs`, `src/player.rs`. Ändra `src/state.rs`.

**Gränssnitt:**
- Konsumerar: `PlanePos`, `Collider`, `InPlane`, `GameSet`, `AppState`.
- Producerar:
  - `#[derive(Actionlike)] pub enum Action { #[actionlike(DualAxis)] Move, Fire, Parry, Focus, Pause }`. Mappning enligt specens tabell: WASD/pilar, Space/J, K/ShiftRight, ShiftLeft, Esc, och på gamepad vänster spak/D-pad, South, East/RB, LB/LT, Start.
  - `#[derive(Component)] pub struct Player;` `#[derive(Resource)] pub struct PlayerConfig { pub speed: f32 /*11.0*/, pub focus_speed: f32 /*5.0*/, pub hitbox_radius: f32 /*0.15*/, pub edge_margin: f32 /*0.5*/ }`.
  - `pub fn step_player(pos: Vec2, input: Vec2, focus: bool, dt: f32, cfg: &PlayerConfig) -> Vec2`: input med längd > 1 normaliseras, och positionen kläms inom spelytan minus marginalen.
  - `spawn_player(commands, pos: Vec2) -> Entity` (Player, PlanePos, Collider{0.15}, InPlane, ActionState).
  - `pub struct FocusActive(pub bool)` (Resource, används av HUD och render för att visa träffytan).
  - **Mus (tillägg efter speltest):** när musen har rört sig tydligt (minst 40 px) och ingen tangentbords- eller gamepadriktning hålls, styr skeppet mot pekaren med vanlig fart (fokusfart med Fokus). Det teleporterar aldrig. Musstyrningen är aktiv i 2 s efter senaste rörelsen, och en hållen riktning på tangentbord eller gamepad tar alltid över. Pekaren projiceras från kameran till z=0 och kläms till spelytan. Vänster musknapp är också `Action::Fire`. Musstyrningen är inaktiv för tangentbords- och gamepadspelare.

- [ ] **Steg 1: Skriv tester som ska misslyckas**

```rust
#[test] fn moves_instantly_full_speed() { let c=PlayerConfig::default(); assert_eq!(step_player(Vec2::ZERO, Vec2::X, false, 0.5, &c), Vec2::new(5.5,0.0)); }
#[test] fn stops_instantly() { let c=PlayerConfig::default(); assert_eq!(step_player(Vec2::ONE, Vec2::ZERO, false, 0.1, &c), Vec2::ONE); }
#[test] fn focus_is_slower() { let c=PlayerConfig::default(); assert_eq!(step_player(Vec2::ZERO, Vec2::X, true, 1.0, &c).x, 5.0); }
#[test] fn diagonal_normalized() { let c=PlayerConfig::default(); assert!((step_player(Vec2::ZERO, Vec2::ONE, false, 0.5, &c).length()-5.5).abs()<1e-4); } // 0,5 s: en hel sekund diagonalt kläms vid y = 8,5 och döljer normaliseringen
#[test] fn clamped_to_playfield() { let c=PlayerConfig::default(); assert_eq!(step_player(Vec2::new(15.4,0.0), Vec2::X, false, 1.0, &c).x, 15.5); }
// state.rs, App-tester
#[test] fn focus_lost_pauses() { /* i Playing: skriv WindowFocused{focused:false}, app.update() ×2 → AppState::Paused */ }
#[test] fn gamepad_disconnect_pauses() { /* i Playing: skriv GamepadConnectionEvent med Disconnected → Paused */ }
#[test] fn pause_action_toggles() { /* Playing → Pause tryckt → Paused → Pause tryckt → Playing */ }
```

- [ ] **Steg 2: Kör `cargo test --lib player:: state::`.** Förväntat: FAIL.
- [ ] **Steg 3: Implementera.** Rörelsen körs i `GameSet::Movement`. Spelaren renderas tillfälligt som en kapsel, tills Task 12 lägger in modeller.
- [ ] **Steg 4: `cargo test --lib` (PASS). Starta med `cargo run` och provflyg med tangentbord och gamepad.** Förväntat: direkt och exakt rörelse.
- [ ] **Steg 5: Commit** `feat: input mapping, pause handling, direct player movement`

### Task 3: Kulor, spelarens vapen, hälsa och träffar

**Filer:** Skapa `src/combat/{mod,weapons,collision}.rs`.

**Gränssnitt:**
- Producerar:
  - `pub enum Faction { Player, Enemy }`. `#[derive(Component)] pub struct Bullet { pub faction: Faction, pub vel: Vec2, pub damage: i32 }` (med `Collider` och `PlanePos`). `pub struct Grazed;` (markör, används i Task 8). `BulletKind { Player, Orb, Dart, Missile, Shell }` styr projektilens radie, skada, fartfaktor, orientering och (för `Missile`) homing; `BulletVisual(pub BulletKind)` bär sorten för rendering. `BulletSpawn` har `pub kind: BulletKind`.
  - `pub struct BulletSpawn { pub pos: Vec2, pub vel: Vec2, pub radius: f32, pub damage: i32, pub faction: Faction }` och `spawn_bullet(commands, &BulletSpawn, &BulletAssets) -> Entity`.
  - `#[derive(Component)] pub struct Health { pub hp: i32, pub max: i32 }`. `pub struct Invulnerable { pub secs: f32 }`. `pub struct Hostile;` (markör för det som spelarkulor kan skada: fiender och bossens huvud). `#[derive(Component)] pub struct ScoreValue(pub u32)` (poängen som `EnemyKilled` rapporterar; Task 4 sätter den från `EnemyDef.score`).
  - Meddelanden: `EnemyKilled { entity: Entity, pos: Vec2, score: u32, drop: Option<PowerupKind>, captive: Option<WingmanKind> }`, `PlayerHit { pos: Vec2 }`, `Damaged { entity: Entity, amount: i32 }`. `drop` och `captive` fylls från komponenterna `DropKind`/`CaptiveKind`, som `spawn_enemy` sätter från `EnemyDef`; annars kan Task 10/11 inte läsa dem efter att entiteten despawnats.
  - `weapons::player_volley(level: u8, origin: Vec2) -> Vec<BulletSpawn>`: nivå 1 ger ett skott, nivå 2 tre skott (0°, ±5°), nivå 3 fem skott (0°, ±5°, ±12°). Hastighet 40 u/s, damage 1, radie 0.12, eldintervall `FIRE_INTERVAL = 0.08` s. `pub struct WeaponLevel(pub u8)` (Resource, 1..=3).
  - Kollision (`GameSet::Collision`): spelarkulor mot `Health` med `Hostile`, fiendekulor mot `Player` (bara om spelaren saknar `Invulnerable`). Båda använder `swept_hit(prev, curr, ...)` och kräver `InPlane`. Kulor utanför `in_playfield(p, 2.0)` despawnas i `Cleanup`.

- [ ] **Steg 1: Tester**

```rust
#[test] fn volley_counts() { assert_eq!([1,2,3].map(|l| player_volley(l, Vec2::ZERO).len()), [1,3,5]); }
#[test] fn volley_level3_angles() { let v=player_volley(3,Vec2::ZERO); let mut a:Vec<i32>=v.iter().map(|b| b.vel.to_angle().to_degrees().round() as i32).collect(); a.sort(); assert_eq!(a, vec![-12,-5,0,5,12]); }
#[test] fn player_bullet_damages_enemy_and_kills() { /* App: fiende Health{2,2} InPlane vid (5,0); två kulor → EnemyKilled skickas en gång, fienden despawnad */ }
#[test] fn bullet_out_of_plane_target_ignored() { /* fiende utan InPlane tar ingen skada */ }
#[test] fn enemy_bullet_ignored_while_invulnerable() { /* spelare med Invulnerable → inget PlayerHit */ }
#[test] fn offscreen_bullet_despawned() { /* kula vid x=19 → borta efter update */ }
```

- [ ] **Steg 2: Kör testerna, de ska ge FAIL.**
- [ ] **Steg 3: Implementera.** `BulletAssets` (Resource) har en delad mesh och delade material per faktion, eftersom hundratals entiteter ska dela handles. Avfyrning med `Action::Fire` nedhållen sker i `GameSet::Spawn`.
- [ ] **Steg 4: Kör testerna, de ska ge PASS. Kör `cargo run`: skeppet ska skjuta.**
- [ ] **Steg 5: Commit** `feat: bullets, player weapon levels, hit detection`

### Task 4: Kulmönster och fiender

**Filer:** Skapa `src/combat/patterns.rs`, `src/enemies.rs`, `src/mechanics/mod.rs`, `src/mechanics/powerups.rs` och `src/mechanics/wingmen.rs`. De två sista innehåller här bara sina enums.

**Gränssnitt:**
- Konsumerar: `BulletSpawn`, `Faction`, `Health`, `InPlane`, `Depth`.
- Producerar:
  - `#[derive(Deserialize, Clone)] pub enum Pattern { Aimed { count: u32, spread_deg: f32, speed: f32 }, Ring { count: u32, speed: f32, rotation_deg: f32 }, Spiral { arms: u32, step_deg: f32, speed: f32 }, Wall { rows: u32, gap: f32, speed: f32, hole_at: Option<u32> } }`
  - `pub fn emit(p: &Pattern, origin: Vec2, target: Vec2, shot_index: u32) -> Vec<BulletSpawn>` (fiendekulor har radie 0.25 och damage 1). `Spiral` roterar `step_deg * shot_index`. `Wall` är en vertikal rad som rör sig åt vänster, och `hole_at` lämnar en lucka.
  - `#[derive(Deserialize, Clone)] pub enum PathDef { Straight { vel: Vec2 }, Sine { vel: Vec2, amp: f32, freq: f32 }, FromDepth { start_z: f32, arrive_secs: f32, then: Box<PathDef> }, Ground { speed: f32 } }`
  - `pub fn path_pos(path: &PathDef, spawn: Vec2, t: f32) -> (Vec2, f32 /*z*/)`: `FromDepth` interpolerar z från start_z till 0 med easeOutCubic under `arrive_secs`, och följer därefter `then` med t − arrive_secs. `Ground` följer marken, så y sätts av systemet från `TerrainProfile` (Task 6).
  - `#[derive(Deserialize, Clone)] pub struct FireDef { pub pattern: Pattern, pub interval: f32, pub start_delay: f32, #[serde(default)] pub bullet: BulletKind }` (`bullet` defaultar till `Orb`; `enemy_fire` applicerar sortens radie/skada/fartfaktor och lägger `Homing` på missiler).
  - `#[derive(Deserialize, Clone)] pub struct EnemyDef { pub hp: i32, pub radius: f32, pub score: u32, pub path: PathDef, pub fire: Option<FireDef>, pub drop: Option<PowerupKind>, pub model: String, pub captive: Option<WingmanKind> }` Här definieras även `#[derive(Deserialize, Clone, Copy, Component)] pub enum PowerupKind { Weapon, Graze, ExtraLife }` i `mechanics/powerups.rs` och `#[derive(Deserialize, Clone, Copy)] pub enum WingmanKind { Spread, Missile }` i `mechanics/wingmen.rs`. Task 10 och 11 lägger till logiken.
  - Varje fiende spawnas med `Hostile`.
  - `#[derive(Component)] pub struct Enemy { pub def_id: String, pub age: f32, pub spawn: Vec2, pub shots: u32 }` plus `EnemyBehaviour { path, fire }` på entiteten (ingen nivåregistrering finns ännu; Task 5 kan behålla komponenten). `pub fn spawn_enemy(commands, id: &str, def: &EnemyDef, at: Vec2) -> Entity`. Placeholder-mesh via `EnemyAssets` (headless-säker, Task 12 ersätter).
  - System: `InPlane` läggs till när `|z| < 0.05` och tas bort annars. Fiender skjuter bara med `InPlane`, och despawnas när x < −PLAY_HALF_W − 3.

- [ ] **Steg 1: Tester**

```rust
#[test] fn aimed_center_points_at_target() { let b=emit(&Pattern::Aimed{count:1,spread_deg:0.0,speed:5.0}, Vec2::ZERO, Vec2::new(-1.0,0.0),0); assert!((b[0].vel - Vec2::new(-5.0,0.0)).length()<1e-4); }
#[test] fn ring_evenly_spaced() { let b=emit(&Pattern::Ring{count:8,speed:1.0,rotation_deg:0.0},Vec2::ZERO,Vec2::ZERO,0); assert_eq!(b.len(),8); assert!((b[0].vel.angle_to(b[1].vel).to_degrees()-45.0).abs()<1e-3); }
#[test] fn spiral_rotates_per_shot() { /* skott 0 och skott 1 skiljer sig med step_deg i första armens vinkel */ }
#[test] fn wall_has_hole() { let b=emit(&Pattern::Wall{rows:9,gap:2.0,speed:4.0,hole_at:Some(4)},Vec2::new(16.0,0.0),Vec2::ZERO,0); assert_eq!(b.len(),8); assert!(b.iter().all(|s| s.vel==Vec2::new(-4.0,0.0))); }
#[test] fn from_depth_arrives_in_plane() { let p=PathDef::FromDepth{start_z:-40.0,arrive_secs:2.0,then:Box::new(PathDef::Straight{vel:Vec2::new(-3.0,0.0)})}; assert_eq!(path_pos(&p,Vec2::ZERO,0.0).1,-40.0); assert_eq!(path_pos(&p,Vec2::ZERO,2.0).1,0.0); assert_eq!(path_pos(&p,Vec2::ZERO,3.0).0,Vec2::new(-3.0,0.0)); }
#[test] fn in_plane_marker_follows_depth() { /* App: fiende FromDepth → saknar InPlane vid t=0, har InPlane efter arrive_secs */ }
#[test] fn out_of_plane_enemy_does_not_fire() { /* fiende med fire men z=-10 → inga Bullet-entiteter */ }
```

- [ ] **Steg 2: FAIL. Steg 3: Implementera. Steg 4: PASS.**
- [ ] **Steg 5: Commit** `feat: bullet patterns and data-driven enemies`

### Task 5: Bandata, tidslinje och checkpoints

**Filer:** Skapa `src/level/{mod,data,timeline}.rs`, `assets/levels/desert.ron` (skelett med alla fem sektioner, ett par vågor per sektion och preliminär terräng).

**Gränssnitt:**
- Konsumerar: `EnemyDef`, `spawn_enemy`.
- Producerar:
  - `#[derive(Deserialize, Resource, Clone)] pub struct LevelData { pub name: String, pub scroll_speed: f32 /*4.0*/, pub sections: Vec<SectionDef>, pub events: Vec<LevelEvent>, pub terrain: TerrainDef, pub enemies: HashMap<String, EnemyDef> }`. Task 14 lägger till `#[serde(default)] pub boss: Option<BossDef>` och själva `BossDef`-typen (i `src/level/data.rs` respektive `src/boss/sandworm.rs`), så att `desert.ron` kan innehålla en `boss:`-nyckel utan att Task 5 känner till bossen.
  - `pub struct SectionDef { pub name: String, pub start: f32, pub sun_elevation_deg: f32, pub sun_color: [f32;3], pub fog_density: f32, pub sandstorm: bool }`. Desert-tider: Approach 0, Ravine 55, Convoy 115, Sandstorm 175, Boss 225.
  - `pub struct LevelEvent { pub t: f32, pub kind: EventKind }`, `pub enum EventKind { Spawn { enemy: String, at: Vec2, count: u32, spacing: Vec2, interval: f32 }, Boss, Powerup { kind: PowerupKind, at: Vec2 } }`. Varje `Spawn`-händelse är en svärm: medlemmarna får `SwarmMember(id)`, och `SwarmRegistry` håller reda på återstående antal och svärmens belöning (`EnemyDef.drop`) så att powerupen kommer först när hela svärmen är utslagen.
  - `#[derive(Resource)] pub struct LevelClock { pub t: f32, pub distance: f32, pub prev_t: f32 }`. `distance` ökar med scroll_speed·dt, och nivåns x för en skärmposition är `distance + screen_x`. `prev_t` gör att en checkpoint kan spola tillbaka tiden utan att händelser spelats upp igen.
  - `pub fn due_events(events: &[LevelEvent], prev_t: f32, t: f32) -> impl Iterator<Item=&LevelEvent>` (halvöppet intervall `(prev_t, t]`, och t=0 räknas vid start).
  - `pub fn section_at(sections: &[SectionDef], t: f32) -> usize`. `pub struct CurrentSection(pub usize)` (Resource) och meddelandet `SectionChanged(usize)`.
  - `pub fn restart_from_section(world, idx)`: despawnar fiender, kulor och powerups, och sätter `t = sections[idx].start` och `distance = t * scroll_speed`.
  - Laddning: i `AppState::Loading` läses RON in synkront med `std::fs` + `ron::from_str` (en fil, en gång; enklare och testbarare än `AssetServer` + egen loader) och därefter byts state till `Menu`. `LevelPlugin` registreras i `main.rs`, inte i `GamePlugin`, så att andra systems enhetstester inte läser bandata eller spawnar tidslinjeinnehåll. F5 i debug laddar om filen och tillämpar den från nuvarande sektion. `Powerup(pub PowerupKind)`-komponenten definieras redan här så att checkpoints kan rensa powerups.

- [ ] **Steg 1: Tester**

```rust
#[test] fn desert_ron_parses() { let d: LevelData = ron::from_str(include_str!("../../assets/levels/desert.ron")).unwrap(); assert_eq!(d.sections.len(),5); assert!(d.enemies.values().any(|e| e.captive.is_some())); }
#[test] fn desert_events_reference_known_enemies() { /* alla Spawn.enemy finns i d.enemies */ }
#[test] fn due_events_half_open() { /* händelser vid 1.0 och 2.0; (0.5,1.0] → [1.0]; (1.0,2.0] → [2.0] */ }
#[test] fn section_at_boundaries() { /* t=54.9 → 0, t=55.0 → 1, t=300 → 4 */ }
#[test] fn restart_from_section_resets_clock_and_clears() { /* App med 3 fiender och 10 kulor, restart_from_section(2) → 0 kvar, t=115 */ }
#[test] fn exactly_two_captive_spawns_in_desert() { /* summan av count för Spawn-händelser vars fiende har captive == 2 */ }
```

- [ ] **Steg 2: FAIL. Steg 3: Implementera. Steg 4: PASS. Kör `cargo run`: fiendevågor från tidslinjen ska dyka upp.**
- [ ] **Steg 5: Commit** `feat: level data, timeline and section checkpoints`

### Task 6: Terrängprofil, krasch och säker spawn

**Filer:** Skapa `src/level/terrain.rs`. Ändra `src/level/mod.rs` (bygg `TerrainProfile` vid laddning och F5) och `src/enemies.rs` (Ground-banor).

**Gränssnitt:**
- Konsumerar: `LevelClock`, `LevelData.terrain`, `Player`, `PlayerHit`.
- Producerar:
  - `#[derive(Deserialize, Clone)] pub struct TerrainProfile` byggs från `TerrainDef` (definierad i `level/data.rs` i Task 5): `ground_y(x: f32) -> f32` och `ceiling_y(x: f32) -> Option<f32>`, båda centripetal Catmull-Rom genom punkterna. **Samma funktioner används för kollision och mesh (Task 12).** Dessutom `collides(x: f32, y: f32, r: f32) -> bool` och `safe_spawn_y(x: f32) -> f32`, som ger mitten av det fria intervallet mellan mark och tak (eller spelytans tak), kläms in i spelytan.
  - Kraschsystem (`GameSet::Collision`): spelaren vid nivå-x `distance + pos.x` som `collides` med sin träffyta skickar `PlayerHit`, även om spelaren har `Invulnerable` (terrängen dödar alltid).
  - `Ground`-fiender får `y = ground_y(x) + radius`.

- [ ] **Steg 1: Tester**

```rust
#[test] fn spline_passes_through_points() { let p=TerrainProfile::from_def(&def(&[(0.,-7.),(10.,-5.),(20.,-7.)],&[])); assert!((p.ground_y(10.0)+5.0).abs()<1e-4); }
#[test] fn below_ground_collides() { /* ground_y(5) = g, collides(5, g+0.1, 0.15) == true; collides(5, g+0.2, 0.15) == false */ }
#[test] fn ceiling_only_in_span() { /* tak definierat för x i 50..80 → ceiling_y(40) None, ceiling_y(60) Some */ }
#[test] fn safe_spawn_inside_ravine() { /* för varje x i 55*4..115*4 (steg 1.0) i desert.ron: !collides(x, safe_spawn_y(x), 1.0) */ }
#[test] fn desert_slopes_fair() { /* |ground_y(x+0.5)-ground_y(x)|/0.5 ≤ 1.0 för hela banan; fritt gap (tak − mark) ≥ 6.0 överallt */ }
#[test] fn crash_kills_even_when_invulnerable() { /* App: spelare med Invulnerable under marken → PlayerHit */ }
```

- [ ] **Steg 2: FAIL. Steg 3: Implementera och justera `desert.ron` tills testerna med riktig data går igenom. Steg 4: PASS.**
- [ ] **Steg 5: Commit** `feat: terrain profile, ground crash, safe spawn`

### Task 7: Liv, återuppståndelse, game over och poäng

**Filer:** Skapa `src/mechanics/{mod,lives,score}.rs`.

**Gränssnitt:**
- Konsumerar: `PlayerHit`, `EnemyKilled`, `WeaponLevel`, `TerrainProfile::safe_spawn_y`, `restart_from_section`, `CurrentSection`.
- Producerar:
  - `#[derive(Resource)] pub struct Lives(pub u8)`, med 3 vid start och högst 5. Konstanterna `RESPAWN_INVULN_SECS = 2.0`, `HIT_CLEAR_RADIUS = 6.0` och `RESPAWN_DELAY_SECS = 0.8`. Nedskjutningsfönstret hålls som `RespawnState { remaining: Option<f32> }`, eftersom spelarentiteten despawnas medan den väntar; `Some` undertrycker också flera träffar i samma tick.
  - Vid `PlayerHit`: liv −1, `WeaponLevel` −1 (minst 1), `GrazeMeter` = 0 och multiplikatorn = 1. Den här tasken skapar `src/mechanics/graze.rs` med `#[derive(Resource, Default)] pub struct GrazeMeter { pub value: f32 }`, och Task 8 lägger till logiken. Fiendekulor inom 6.0 tas bort. Efter fördröjningen återuppstår spelaren vid `(-10.0, safe_spawn_y(..))` med `Invulnerable{2.0}`. Wingmen påverkas inte. Med 0 liv blir det `AppState::GameOver`.
  - `pub fn continue_game(world)`: Lives=3, Score=0, `restart_from_section(CurrentSection)`, och tillbaka till Playing.
  - `#[derive(Resource)] pub struct Score { pub points: u64, pub multiplier: f32 }`, och `pub fn add_score(score: &mut Score, base: u32)` (points += base·multiplier, avrundat). Ett system i `GameSet::Resolve` läser `EnemyKilled` och lägger till `score` via `add_score`.
  - `pub fn high_score_path() -> PathBuf` (`~/Library/Application Support/SpaceShooter/highscore.ron`), `load_high_score(path) -> u64` (0 om filen saknas eller är trasig) och `save_high_score(path, u64) -> io::Result<()>` (skapar katalogen). Dessutom `#[derive(Resource)] pub struct HighScore(pub u64)` och `#[derive(Resource)] pub struct HighScorePath(pub PathBuf)` (default `high_score_path()`), som laddas vid start och används av Task 16; testet kan byta `HighScorePath` mot en tempdir.

- [ ] **Steg 1: Tester**

```rust
#[test] fn hit_costs_life_and_weapon_level() { /* Lives 3, WeaponLevel 3, PlayerHit → 2 och 2 */ }
#[test] fn weapon_level_floor_is_one() { /* nivå 1 och träff → 1 */ }
#[test] fn respawn_clears_bullets_and_is_safe() { /* 5 fiendekulor inom 6.0 och 1 vid 8.0 → 1 kvar; spelaren återuppstår efter 0.8 s med Invulnerable, och !collides */ }
#[test] fn last_life_game_over() { /* Lives 1, PlayerHit → AppState::GameOver */ }
#[test] fn continue_resets_to_section() { /* GameOver i sektion 3 → continue_game → Playing, Lives 3, Score 0, t == 175 */ }
#[test] fn score_uses_multiplier() { let mut s=Score{points:0,multiplier:2.5}; add_score(&mut s,100); assert_eq!(s.points,250); }
#[test] fn high_score_roundtrip_and_corrupt_file() { /* tempdir: save 1234 → load 1234; skriv skräp → load 0 */ }
```

- [ ] **Steg 2: FAIL. Steg 3: Implementera. Steg 4: PASS.**
- [ ] **Steg 5: Commit** `feat: lives, respawn, game over/continue, score and high score`

### Task 8: Graze

**Filer:** Ändra `src/mechanics/graze.rs` (filen skapas i Task 7 med `GrazeMeter`).

**Gränssnitt:**
- Konsumerar: `Bullet`, `Grazed`, `Player`, `PlayerConfig.hitbox_radius`, `Invulnerable`, `Score`.
- Producerar:
  - `GrazeMeter` (från Task 7) håller värden i 0..=100. Konstanterna `GRAZE_RADIUS = 1.0`, `GRAZE_GAIN = 4.0`, `MULT_PER_GRAZE = 0.05` och `MULT_MAX = 8.0`.
  - `pub fn is_graze(player: Vec2, hitbox_r: f32, bullet: Vec2, bullet_r: f32) -> bool`: avståndet ≤ GRAZE_RADIUS + bullet_r och ingen träff.
  - Systemet (`GameSet::Collision`, efter träffarna) räknar varje fiendekula utan `Grazed` en gång: kulan får `Grazed`, mätaren ökar med 4 (högst 100), `Score.multiplier` ökar med 0.05 (högst 8.0), och meddelandet `GrazeEvent { pos: Vec2, combo: u32 }` skickas. `combo` räknar graze inom 0.5 s och används för ljudets tonhöjd. **Ingen graze räknas medan spelaren har `Invulnerable`.**

- [ ] **Steg 1: Tester**

```rust
#[test] fn graze_ring() { assert!(is_graze(Vec2::ZERO,0.15,Vec2::new(0.9,0.0),0.25)); assert!(!is_graze(Vec2::ZERO,0.15,Vec2::new(0.3,0.0),0.25)); assert!(!is_graze(Vec2::ZERO,0.15,Vec2::new(1.3,0.0),0.25)); }
#[test] fn bullet_grazes_once() { /* kulan ligger kvar i ringen i 10 ticks → mätaren 4.0 */ }
#[test] fn meter_caps_at_100() { /* 30 kulor → 100.0 */ }
#[test] fn multiplier_caps() { /* 200 graze → 8.0 */ }
#[test] fn no_graze_while_invulnerable() { /* Invulnerable → mätaren 0 */ }
```

- [ ] **Steg 2: FAIL. Steg 3: Implementera. Steg 4: PASS.**
- [ ] **Steg 5: Commit** `feat: graze meter and score multiplier`

### Task 9: Parry-puls

**Filer:** Skapa `src/mechanics/parry.rs`.

**Gränssnitt:**
- Konsumerar: `GrazeMeter`, `Action::Parry`, `Bullet`, `Faction`, `Enemy` med `InPlane`, `Invulnerable`.
- Producerar:
  - Konstanterna `PARRY_COST = 50.0`, `PARRY_RADIUS = 3.0`, `PARRY_ACTIVE_SECS = 0.3`, `PARRY_COOLDOWN_SECS = 0.6`, `REFLECT_SPEED_MULT = 1.5` och `REFLECT_DAMAGE = 2`.
  - `#[derive(Resource, Default)] pub struct ParryState { pub active: f32, pub cooldown: f32 }`.
  - `pub fn try_parry(meter: &mut GrazeMeter, st: &mut ParryState) -> bool`: nekas om `meter.value < 50` eller `cooldown > 0`, och då dras ingenting. Vid lyckad parry dras 50, `active = 0.3` och `cooldown = 0.3 + 0.6`.
  - `pub fn reflect(bullet_pos: Vec2, vel: Vec2, nearest_enemy: Option<Vec2>) -> Vec2`: riktas mot närmaste fiende om det finns en, annars blir det `-vel`. Farten blir |vel|·1.5.
  - `pub fn reflect_bullets_in_radius(center: Vec2, radius: f32, ...)` gör fiendekulor till `Faction::Player` med damage 2 och tar bort `Grazed`. Den återanvänds av wingmen i Task 11.
  - Meddelandet `ParryFired { pos: Vec2 }`. När parry lyckas får spelaren `Invulnerable{0.3}` (eller behåller sin längre).
  - **Ordning:** parry körs i `GameSet::Input`, alltså före `Collision`.

- [ ] **Steg 1: Tester**

```rust
#[test] fn parry_rejected_below_cost() { let mut m=GrazeMeter{value:49.9}; let mut s=ParryState::default(); assert!(!try_parry(&mut m,&mut s)); assert_eq!(m.value,49.9); }
#[test] fn parry_spends_and_cools_down() { let mut m=GrazeMeter{value:100.0}; let mut s=ParryState::default(); assert!(try_parry(&mut m,&mut s)); assert!(!try_parry(&mut m,&mut s)); assert_eq!(m.value,50.0); }
#[test] fn two_charges_stored() { /* 100 → två parry med cooldown emellan lyckas, den tredje nekas */ }
#[test] fn reflect_aims_at_enemy() { let v=reflect(Vec2::ZERO,Vec2::new(-4.0,0.0),Some(Vec2::new(0.0,10.0))); assert!((v - Vec2::new(0.0,6.0)).length()<1e-4); }
#[test] fn reflects_only_inside_radius() { /* kulor vid 2.9 och 3.5 → bara den första blir Faction::Player */ }
#[test] fn parry_same_tick_beats_hit() { /* App: fiendekula som träffar spelaren i nästa tick, Parry trycks i samma update → inget PlayerHit */ }
```

- [ ] **Steg 2: FAIL. Steg 3: Implementera. Steg 4: PASS.**
- [ ] **Steg 5: Commit** `feat: parry pulse with bullet reflection`

### Task 10: Powerups

**Filer:** Ändra `src/mechanics/powerups.rs`.

**Gränssnitt:**
- Producerar:
  - `#[derive(Component)] pub struct Powerup(pub PowerupKind)`. `PowerupKind` kommer från Task 4.
  - Powerups släpps när sista medlemmen i en svärm dödas (belöningen är svärmens `EnemyDef.drop`; enstaka fiender utan svärm droppar fortfarande vid kill), eller från `EventKind::Powerup`. De driver åt vänster med `scroll_speed` och har en upplockningsradie på 0.8 mot spelarens position (inte träffytan).
  - `pub fn apply_powerup(kind, &mut WeaponLevel, &mut GrazeMeter, &mut Lives, &mut Score)`: Weapon ger +1 (högst 3), och på nivå 3 ger den i stället `add_score(1000)`. Graze ger +25 (högst 100). ExtraLife ger +1 (högst 5). Meddelandet `PowerupCollected(PowerupKind)`.

- [ ] **Steg 1: Tester** `weapon_powerup_levels_up_and_caps_with_score`, `graze_powerup_caps_at_100`, `extra_life_caps_at_5`, `drop_spawns_on_kill` (App), `pickup_uses_ship_radius_not_hitbox` (powerup 0.7 bort plockas upp).
- [ ] **Steg 2: FAIL. Steg 3: Implementera. Steg 4: PASS.**
- [ ] **Steg 5: Commit** `feat: powerups`

### Task 11: Wingmen – räddade kamrater

**Filer:** Ändra `src/mechanics/wingmen.rs`.

**Gränssnitt:**
- Konsumerar: `EnemyKilled`, `Enemy`/`EnemyDef.captive`, `ParryFired`, `reflect_bullets_in_radius`, `Action::Fire`, `TerrainProfile`, `Bullet`.
- Producerar:
  - `#[derive(Component)] pub struct Wingman { pub kind: WingmanKind, pub slot: u8, pub fire_timer: f32 }` med `Health{3,3}`, `Collider{0.4}`, `InPlane` och `PlanePos`.
  - `pub const SLOT_OFFSETS: [Vec2; 2] = [Vec2::new(-1.6, 1.8), Vec2::new(-1.6, -1.8)]`. Den första lediga platsen tilldelas.
  - `pub fn follow(curr: Vec2, target: Vec2, dt: f32) -> Vec2`: exponentiell utjämning, `curr + (target-curr)*(1-exp(-10·dt))`. Dessutom en gungning i y med `0.15·sin(2t + slot·π)`. Positionen kläms till över `ground_y + 0.6` och under `ceiling_y − 0.6`. **Wingmen kraschar aldrig i terrängen, de förloras bara genom kulor.** *Mitt beslut, så att förlusten blir ett medvetet val kring skydd.*
  - Skjuter bara när spelaren skjuter. Spread: 3 kulor (0°, ±10°) var 0.3:e sekund, damage 1. Missile: en målsökande kula var 1.0:e sekund, damage 3, fart 18, svängning 4 rad/s. `Homing { turn_rate }` och `steer(...)` bor i `combat` (delas med fiendemissilerna); `combat::steer_homing` styr spelarkulor mot närmaste fiende och fiendekulor mot spelaren.
  - Fiendekulor skadar wingmen med `swept_hit`. Vid hp 0 despawnas wingman och `WingmanLost { kind, pos }` skickas. Vid `EnemyKilled` på en fiende med captive skapas en wingman vid fiendens position och `WingmanRescued { kind }` skickas. Med 2 wingmen ger en räddning i stället 5000 poäng.
  - Vid `ParryFired` anropas `reflect_bullets_in_radius(wingman_pos, 2.0)` för varje wingman.

- [ ] **Steg 1: Tester**

```rust
#[test] fn rescue_spawns_wingman_in_first_free_slot() { /* App: döda en captive-fiende → Wingman slot 0; döda en till → slot 1 */ }
#[test] fn follow_converges_without_overshoot() { let mut p=Vec2::ZERO; for _ in 0..240 { p=follow(p,Vec2::X,1.0/120.0); assert!(p.x<=1.0); } assert!((p.x-1.0).abs()<1e-3); }
#[test] fn wingman_never_below_ground() { /* spelaren nära marken, slot 1 skulle hamna under → y ≥ ground_y + 0.6 */ }
#[test] fn wingman_lost_after_three_hits() { /* 3 fiendekulor → WingmanLost, entiteten borta, platsen ledig */ }
#[test] fn steer_respects_turn_rate() { let v=steer(Vec2::X*18.0,Vec2::ZERO,Vec2::new(0.0,10.0),4.0,0.1); assert!((v.to_angle()-0.4).abs()<1e-3); assert!((v.length()-18.0).abs()<1e-3); }
#[test] fn wingmen_pulse_on_parry() { /* fiendekula 1.5 från wingman och 6 från spelaren; ParryFired → kulan blir Faction::Player */ }
#[test] fn wingmen_hold_fire_when_player_not_firing() {}
```

- [ ] **Steg 2: FAIL. Steg 3: Implementera. Steg 4: PASS. Kör `cargo run` och spela igenom konvoj-sektionen med F5 eller ett debug-hopp till sektion 3.**
- [ ] **Steg 5: Commit** `feat: rescuable wingmen with abilities and parry pulse`

> **Kontrollpunkt (efter Task 11):** Hela kärnloopen går att spela med enkla former. Visa användaren (`cargo run --release`) och be om en reaktion på styrning och känsla innan grafikarbetet börjar. Justera värdena i RON och konstanterna efter vad hen tycker.

### Task 12: Scen, ljus, modeller, terrängmesh, läsbarhet

**Filer:** Skapa `src/render/{mod,models,scene,terrain_mesh,materials}.rs`, `assets/CREDITS.md`.

**Gränssnitt:**
- Konsumerar: `camera_distance`, `TerrainProfile`, `LevelClock`, `SectionChanged`, `SectionDef`, `FocusActive`.
- Producerar:
  - `pub fn spawn_model(commands, lib: &ModelLibrary, name: &str) -> Entity`. Om `assets/models/{name}.glb` finns används `SceneRoot`, annars en procedurell platshållare av Bevy-primitiver med PBR-material (metallic och roughness). Namn som redan finns i `assets/models/`: `player_ship` (Talon), `enemy_drone`, `enemy_gunship`, `enemy_carrier`, `ground_tank`, `sandworm_head`, `sandworm_segment`, `sandworm_armor`, `rock_boulder_large`, `rock_boulder_round`, `rock_boulder_small`, `rock_boulders_flat`, `rock_cluster`, `rock_slab`, `cliff_scan_a`, `cliff_scan_b`, `cliff_wall_a/b/c`, `cliff_ceiling`, `mesa_a/b/c`, `mesa_arch`, `wreck_talon_a`, `wreck_talon_b`. Wingmen har ingen egen glb: använd en skalad kopia av `player_ship` med egen färg, med den procedurella platshållaren som reserv. Platshållarna ska ha tydliga silhuetter (vingar, cockpit, motorer) och lysande motordetaljer. `enemy_carrier` får en synlig glaskupol med en pilot inuti.
  - `materials::GameplayMaterials`: alla material i spelplanet får `fog_enabled: false`. Fiendekulor är `unlit` med emissive ≥ 8.0 i magenta och cyan, med vit kärna (två lager i samma mesh). Träffytan visas som en vit lysande punkt på 0.15 när `FocusActive`.
  - Kamera: `Camera3d` med HDR, `Tonemapping::TonyMcMapface`, `Bloom::NATURAL`, `DistanceFog` (density per sektion), Bevys `Atmosphere` och atmosfärens miljöljus som himmel och IBL. FOV 30°, avståndet `camera_distance` och uppdateras vid `WindowResized`. Kameran tittar mot origo längs −z. Lutning i dramatiska ögonblick sker genom `CameraTilt { target_pitch_deg }` (Resource), högst 1.5°, och utjämnas. Den används vid bossens entré och i sandstormens början. Lutningen får aldrig flytta spelytan utanför bild, och testas med `tilt_keeps_playfield_visible`.
  - Ljus: `DirectionalLight` med skuggor, där höjd och färg kommer från `SectionDef`. Mellan sektioner interpoleras det under 3 s.
  - Terrängmesh: chunkar på 32 enheter i x och 0..−80 i z. Höjd i raden z ∈ [−1, 1] = `ground_y(x)` exakt, och för z < −1 läggs dyn-brus från `noise::Fbm` ovanpå, med en amplitud som växer med djupet. Ravinens tak blir en hängande klippmesh från `ceiling_y`. Chunkar flyttas med `-distance` och återanvänds.
  - Texturer: Poly Haven CC0, sand och sten i 2K (diffuse/normal/roughness) finns redan i `assets/textures/desert/` (`dense_sand_*`, `cliff_side_*`), och HDRIs i `assets/sky/` (`klippad_sunrise_2_4k` gryning, `goegap_4k` middag/sandstorm, `rogland_sunset_4k` boss). Ingen ny nedladdning behövs. Om filerna saknas används procedurella brustexturer som genereras vid start.
- Det här är främst en visuell uppgift. Tester skrivs bara för det som går att avgöra med kod.

- [ ] **Steg 1: Tester**

```rust
#[test] fn terrain_mesh_matches_profile_in_plane() { /* för vertexar med |z| ≤ 1: |y - ground_y(x)| < 1e-4 */ }
#[test] fn gameplay_materials_ignore_fog() { /* alla handles i GameplayMaterials har fog_enabled == false */ }
#[test] fn tilt_keeps_playfield_visible() { /* pitch 1.5°: alla fyra hörn i spelytan projiceras inom NDC [-1,1] */ }
#[test] fn model_fallback_when_glb_missing() { /* ModelLibrary med en tom katalog → platshållare utan panik */ }
```

- [ ] **Steg 2: FAIL. Steg 3: Implementera. Steg 4: PASS.**
- [ ] **Steg 5: Visuell kontroll.** Kör `cargo run --release` och ta skärmdumpar av inflygningen och ravinen. Kriterium: kulorna syns tydligt mot både sand och himmel, och skeppen läses tydligt i silhuett. Visa dem för användaren.
- [ ] **Steg 6: Commit** `feat: 2.5D scene, lighting, models, terrain mesh`

### Task 13: Atmosfär och effekter

**Filer:** Skapa `src/render/{vfx,heat_haze}.rs`. Ändra `scene.rs`.

**Gränssnitt:**
- Konsumerar: `GrazeEvent`, `ParryFired`, `EnemyKilled`, `PlayerHit`, `WingmanRescued`, `WingmanLost`, `SectionDef.sandstorm`, `Damaged`.
- Producerar:
  - Hanabi-effekter: graze-gnistor, explosioner (eld, rök och skräp, där stora fiender ger större), sandstänk när något träffar marken, motorlåga för spelare och wingmen, och sandstormspartiklar **bara för z < −1**, så att inget hamnar framför spelplanet.
  - En parry-chockvåg som en expanderande emissiv torus på 0,3 s med radien 0 → PARRY_RADIUS. Skärmskakning på 0,15 s vid PlayerHit och 0,25 s vid bossens fasbyte, med en amplitud på högst 0.15 enheter.
  - En kort vit träffblixt på fienden vid `Damaged`.
  - Värmedallring: en post-process-nod som använder depth-prepass och förskjuter UV med scrollande brus **bara för pixlar bakom spelplanet** (depth > planets depth), med styrkan 0.002. Den är av under sandstorm.
  - Sandstorm: densiteten i `DistanceFog` ökar från sektionens värde till 0.05 under 4 s, med partiklar och orangebrun dimfärg. Fiender med `FromDepth` dyker upp ur dimman.

- [ ] **Steg 1: Test** `sandstorm_particles_behind_plane` (spawn-volymen i effekten har max z < −1). Kör, FAIL, implementera, PASS.
- [ ] **Steg 2: Visuell kontroll** av sektionerna 1, 2 och 4 i `--release`. Kriterium: värmedallring syns i fjärran men inte på kulorna, och i sandstormen syns kulorna lika tydligt som i sektion 1. Visa skärmdumpar för användaren.
- [ ] **Steg 3: Commit** `feat: particles, parry shockwave, heat haze, sandstorm`

### Task 14: Bossen – mekanisk sandmask

**Status:** Bossen startar vid 225 s. Stridens tre faser, pansarplåtarna, livsmätaren och vinstsekvensen är implementerade. Bossens checkpoint, träfflogik, fasbyten och vinstläge är testade. Entrén och fasbytena har kontrollerats visuellt i ett releasebygge.

**Filer:** Skapa `src/boss/{mod,sandworm}.rs`. Ändra `src/level/data.rs` (`LevelData.boss: Option<BossDef>`) och lägg till bossens data (HP, mönster) i `desert.ron` under en ny nyckel `boss: BossDef`.

**Gränssnitt:**
- Konsumerar: `EventKind::Boss`, `Pattern`/`emit`, `Health`, `Damaged`, `TerrainProfile`, `spawn_model`, `AppState::Victory`.
- Producerar:
  - `#[derive(Deserialize, Clone)] pub struct BossDef { pub hp: i32 /*1000*/, pub segments: u32 /*12*/, pub spacing: f32 /*1.2*/, pub phases: Vec<PhaseDef> }`, `pub struct PhaseDef { pub hp_below: f32 /*1.0, 0.66, 0.33*/, pub patterns: Vec<FireDef>, pub speed: f32 }`.
  - `#[derive(Component)] pub struct Sandworm { pub phase: usize, pub history: VecDeque<Vec2>, pub t: f32 }`. Huvudet följer en skriptad bana: det bryter upp ur sanden till höger, gör en åtta inom x ∈ [2, 14] och dyker ner och upp igen var 12:e sekund med sandstänk. Segmenten placeras med `pub fn trail_sample(history: &VecDeque<Vec2>, spacing: f32, index: u32) -> Vec2` (avstånd längs historiken).
  - Huvudet är den enda träffbara ytan, alltid. *Mitt beslut.* Segment med pansar blockerar spelarkulor. Under dykningen är bossen utan `InPlane`.
  - `pub fn phase_for(hp_frac: f32, phases: &[PhaseDef]) -> usize`. Vid fasbyte: 1,5 s odödlighet, pansarplåtar lossnar som fysikfria fallande entiteter, skärmskakning, och fiendekulor på skärmen tas bort.
  - Mönster: fas 1 `Aimed{5, 30°, 9}` var 1.2:e sekund. Fas 2 är **parry-fasen**, med `Wall{rows:12, gap:1.4, speed:4.5, hole_at:None}` var 2.5:e sekund och `Ring{16, 5}`: täta, långsamma volymer. Fas 3 `Spiral{3, 12°, 7}` var 0.15:e sekund och `Aimed{3, 15°, 11}` var 1.5:e sekund.
  - Vid död: explosionssekvens på 3 s längs segmenten och därefter `AppState::Victory`. `BossHealth { frac: f32 }` (Resource) används av HUD:en.

- [ ] **Steg 1: Tester**

```rust
#[test] fn trail_sample_spacing() { /* historik längs x-axeln var 0.1 → index 3 med spacing 1.2 ligger 3.6 bakom huvudet */ }
#[test] fn phase_thresholds() { /* 1.0→0, 0.66→1, 0.5→1, 0.33→2, 0.01→2 */ }
#[test] fn phase_change_grants_invuln_and_clears_bullets() {}
#[test] fn only_head_takes_damage() { /* kula på ett segment → ingen skada; på huvudet → Damaged */ }
#[test] fn submerged_boss_not_in_plane() {}
#[test] fn boss_death_leads_to_victory() { /* hp 0 → efter 3 s AppState::Victory */ }
#[test] fn phase2_wall_is_parryable() { /* en Wall från fas 2 mot spelaren: utan parry → PlayerHit; med 100 i mätaren och parry 1 s innan träff → inget PlayerHit */ }
```

- [ ] **Steg 2: FAIL. Steg 3: Implementera. Steg 4: PASS.**
- [ ] **Steg 5: Visuell kontroll** av bossens entré och fasbyten i `--release`. Visa för användaren.
- [ ] **Steg 6: Commit** `feat: mechanical sandworm boss`

### Task 15: Ljud

**Filer:** Skapa `src/audio.rs` och lägg till `assets/audio/`.

**Gränssnitt:**
- Konsumerar alla spelmeddelanden ovan, plus `SectionChanged` och `AppState`.
- Producerar ljudeffekter för: spelarskott (lågmält, med strypning till högst 1 uppspelning per 0,08 s), graze-tick (tonhöjd `1.0 + 0.04·min(combo,15)`), parry (kraftigt "whoosh" och klang), reflekterad kula som träffar, explosion liten och stor, spelarträff, wingman räddad, wingman förlorad, powerup, bossens vrål och fasbyte, samt menyval. Dessutom bakgrundsmusik för banan och bossen med en crossfade på 2 s.
- Källor är CC0 (Kenney Sci-Fi Sounds och Impact Sounds, samt CC0-musik från t.ex. OpenGameArt). **Fråga användaren innan nedladdning.** Det är den enda återstående externa nedladdningen: modeller, texturer och HDRIs finns redan i `assets/`. Lista alla filer i `assets/CREDITS.md`. Om filerna saknas loggas en varning och spelet fortsätter tyst.
- [ ] **Steg 1: Test** `graze_pitch_scales_and_caps` (en ren funktion `graze_pitch(combo: u32) -> f32`: 0→1.0, 15→1.6, 40→1.6). Kör, FAIL, implementera, PASS.
- [ ] **Steg 2: Commit** `feat: sound effects and music`

### Task 16: Menyer och HUD

**Filer:** Skapa `src/ui/{mod,menu,hud,screens}.rs`.

**Gränssnitt:**
- Konsumerar: `Score`, `HighScore`, `Lives`, `WeaponLevel`, `GrazeMeter`, `Wingman`, `BossHealth`, `AppState`, `continue_game`.
- Producerar `bevy_ui`-skärmar i stilren, återhållsam stil (tunn sans-serif, halvgenomskinliga paneler, accentfärg varm sand `#E8B46A`):
  - **Meny:** titel "SPACESHOOTER", Start, Quit och high score. Navigeras med tangentbord och gamepad.
  - **HUD:** poäng, multiplikator (x1.00), liv, vapennivå, graze-mätare med en markering vid 50 % och en tydlig "PARRY READY"-indikator, ikoner för wingmen, och bossens livsmätare (bara under bossen).
  - **Paus:** Resume och Quit to menu.
  - **Game over:** poäng, "Continue from <sektion>" och Menu.
  - **Vinst:** poäng, multiplikatortopp, "NEW HIGH SCORE" om rekordet slagits (sparas med `save_high_score`) och Menu.
- [ ] **Steg 1: Tester (App)** `menu_start_enters_playing`, `victory_saves_new_high_score` (tempdir via en `HighScorePath`-resurs), `parry_ready_indicator_at_50`.
- [ ] **Steg 2: FAIL. Steg 3: Implementera. Steg 4: PASS.**
- [ ] **Steg 5: Commit** `feat: menus, HUD and end screens`

### Task 17: Banans fulla innehåll, balansering och prestanda

**Filer:** Ändra `assets/levels/desert.ron`. Lägg till en debug-meny för att hoppa till en sektion (F1–F5, bara i debug-byggen).

- [ ] **Steg 1: Skriv hela banan** enligt specens sektioner: inflygning (lära sig skjuta), ravin (tak och golv, mönster som lär ut graze och parry), konvoj (Ground-fordon och två carriers med `Spread` och `Missile`), sandstorm (FromDepth-fiender ur dimman), och boss vid t=225. Total längd 4–5 min. Kör alla tester (`cargo test`), även testerna för terrängens rättvisa och captive-antalet.
- [ ] **Steg 2: Stresstest av prestanda.** Ett debug-kommando (F9) skapar 500 fiendekulor. Kör `cargo run --release` med `FpsOverlayPlugin` i helskärm på målskärmen. Kriterium: ≥ 60 fps, och helst ≥ 120. Ligger den under 120 i nativ upplösning ska en `render_scale` läggas till (rendera kameran till en bild i 0.5–1.0 av fönstrets storlek och skala upp). Standardvärdet sätts så att kriteriet uppfylls.
- [ ] **Steg 3: Speltest av hela banan** med användaren. Justera graze- och parry-värden, fiendernas HP och mönstertätheten efter vad hen tycker, i `desert.ron` och konstanterna.
- [ ] **Steg 4: Kör `cargo test` och `cargo clippy -- -D warnings`.** Förväntat: grönt.
- [ ] **Steg 5: Commit** `feat: full desert level, balancing and performance pass`
