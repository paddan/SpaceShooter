# Vapenvariation – implementationsplan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Varje modul och varje primärvapen får ett eget verb, en egen form, träff och ett eget ljud, inom dagens nivåer, par och värme.

**Architecture:** En gemensam skadeväg (`combat/damage.rs`, `Harm`) och en modell för skottens öde (`combat/hits.rs`: `OnHit`, `fate`, `ShotHit`) låter skott gå igenom, fortsätta, studsa och utlösa effekter. Modulerna blir egna system i `combat/modules/` som lyssnar på `Volley`-meddelanden från `player_fire`; primärvapnens mekaniker ligger i `combat/fleet.rs` med statusar i `combat/status.rs`. Utseendet ligger i `render/projectiles.rs` (stilar), `render/weapon_fx.rs` (mynning och träff) och `render/aurora_beam.rs`; ljuden syntetiseras av `tools/make_sfx.py`.

**Tech Stack:** Rust, Bevy 0.20.1, bevy_hanabi 0.20, leafwing_input_manager; Python 3 (bara standardbiblioteket) och ffmpeg för ljud.

**Spec:** `docs/superpowers/specs/2026-12-21-weapon-variety-design.md` (bilder: https://claude.ai/artifact/P5i1UtxUUJCZBvRNu2734U)

## Global Constraints

- Alla siffror kommer från specens tabeller "Moduler" och "Primärvapen". Varje vapens värden står som `pub const` överst i dess fil så att bänken kan justera dem; högst ±30 % utan avstämning.
- Läsbarhet för varje spelarstil: `c.blue < c.red.max(c.green)`; kärnan svagare än den svagaste fiendekärnan (Orb, Dart, Missile, Shell); synlig halvbredd ≤ träffradien; avlång ≥ 2:1 utom `ShotStyle::ROUND = [StarDisc, BloomSeed, WellCore]`.
- Delade handtag per stil i `BulletAssets`; inga meshar eller material per skott. Strålen har ett enda delat mesh som skrivs om.
- Inga nya crates. Ljud: OGG Vorbis 44,1 kHz stereo från `tools/make_sfx.py` i `assets/audio/` (Git LFS), en rad per fil i `assets/CREDITS.md`.
- Kör `git lfs pull` en gång i worktreen innan spelet startas eller ljudfiler läses.
- Modulnamn exakt `RICOCHET`, `ARC`, `BLOOM`, `SINGULARITY`, `AURORA` på id 2–6; laddningsnamn `"A + B"` och `"PULSE"` som i dag. AI-prompten (`ai::rules::rules()`) under 420 ord.
- Brunnar, strålar och `Displaced` städas på `WeaponStripped`, `OnEnter(AppState::GameOver)`, `OnEnter(AppState::Victory)` och `OnEnter(AppState::Menu)`. Aldrig på `OnExit(AppState::Playing)`: paus lämnar också `Playing`.
- LV 6 (SINGULARITY + AURORA) i Desert: median bildtid högst 9,64 ms (baslinje 8,64 ms + 1,0).
- Alla tester och spelkörningar med `SPACESHOOTER_MUTE=1`. Conventional commits på grenen; ingen PR.

## Review Focus

1. **Vapenstrip eller slut på körningen mitt i en brunn eller stråle:** brunnen och strålen försvinner, humljudet tystnar och dragna fiender glider tillbaka till sin bana. Tester i Task 11 och 12.
2. **Paus med AURORA igång:** ingen skada under pausen, humljudet pausas och fortsätter efteråt, strålen finns kvar. Tester i Task 4 och 12.
3. **Bossar och skriptade fiender:** dras och knuffas aldrig; `Invulnerable` stoppar skott utan skada; en `ScriptedDeath`-fiende som når 0 hp via kedja, pop, horisont eller brand ger ingen `EnemyKilled` och despawnas inte. Tester i Task 2, 11 och 18.
4. **Sekundära effekter genom blockerare eller utanför planet:** kedja, pop, vågtopp, korona, splitter, horisont, kollaps och stråle når aldrig mål bakom en `ShotBlocker` eller utan `InPlane`. Tester i Task 2, 9, 10, 11, 12, 15 och 17.
5. **Parerade fiendekulor och wingman-skott** (spelarskott utan `ShotLook` och `OnHit`) träffar en gång och försvinner, som i dag. Test i Task 3.

## Filer

| Fil | Ansvar |
|---|---|
| `src/combat/damage.rs` (ny) | `Harm`: skada, kill, blockerartest, levande mål |
| `src/combat/hits.rs` (ny) | `ShotLook`, `OnHit`, `HitMemory`, `fate`, `ShotHit`, `ShotFired`, `Bounced`, `Range` |
| `src/combat/testkit.rs` (ny, `cfg(test)`) | testapp, mål, skott, skadesummor |
| `src/combat/modules/{mod,ricochet,arc,bloom,singularity,aurora}.rs` (nya) | `ModuleId`, `WeaponClock`, `Volley`, en fil per modul |
| `src/combat/status.rs` (ny) | `Burning`, `Lit`, `Smoldered` |
| `src/combat/bench.rs` (ny, `cfg(test)`) | balansbänken |
| `src/combat/{mod,collision,fleet,weapons}.rs` | avfyrning, kollision med öde, primärvapnen, namn |
| `src/enemies.rs` | `Displaced` ovanpå banan |
| `src/render/projectiles.rs` | nya stilar, `ROUND`, läsbarhetstester |
| `src/render/weapon_fx.rs`, `src/render/aurora_beam.rs` (nya) | mynning, träff, stråle |
| `src/audio.rs`, `tools/make_sfx.py` (ny), `assets/audio/*.ogg`, `assets/CREDITS.md` | ljud |
| `src/render/capture.rs` | capture-brytare |
| `src/fleet.rs`, `src/ai/rules.rs`, `src/mechanics/wingmen.rs`, `README.md` | texter, guns, wingmen |

---

### Task 1: Capture-brytare för vapen

**Files:** Modify `src/combat/weapons.rs`, `src/render/capture.rs`

**Interfaces:**
- Produces: `pub fn WeaponLevel::from_capture(level: Option<&str>, loadout: Option<&str>) -> Option<WeaponLevel>`: nivå `1..=6`, annars `None`; `loadout` är ett 0-baserat parindex eller ett laddningsnamn ur `loadouts()` (skiftlägesokänsligt); saknad eller ogiltig laddning ger `WeaponLevel::new(level)` (nyaste paret, som i dag).
- `prepare_player` i capture.rs sätter `WeaponLevel` från `SPACESHOOTER_CAPTURE_WEAPON` och `SPACESHOOTER_CAPTURE_LOADOUT` när spelaren finns (efter `start_level`, som strippar vapnet).

- [ ] **Step 1: Skriv de fallerande testerna** i `weapons.rs`:

```rust
#[test]
fn capture_picks_level_and_loadout() {
    assert_eq!(WeaponLevel::from_capture(Some("6"), Some("9")).unwrap().pair_number(), 10);
    let name = WeaponLevel::new(6).loadouts()[3].to_lowercase();
    assert_eq!(WeaponLevel::from_capture(Some("6"), Some(&name)).unwrap().pair_number(), 4);
    assert_eq!(WeaponLevel::from_capture(Some("6"), Some("nonsense")).unwrap(), WeaponLevel::new(6));
    assert!(WeaponLevel::from_capture(Some("7"), None).is_none());
    assert!(WeaponLevel::from_capture(None, Some("1")).is_none());
}
```

- [ ] **Step 2:** `SPACESHOOTER_MUTE=1 cargo test --lib capture_picks_level_and_loadout` → FAIL (`from_capture` saknas).
- [ ] **Step 3:** Implementera `from_capture` och läs brytarna i `prepare_player`; dokumentera dem i modulkommentaren i capture.rs bredvid `SPACESHOOTER_CAPTURE_SHIP`.
- [ ] **Step 4:** Samma kommando → PASS.
- [ ] **Step 5:** `git commit -m "feat(capture): start capture runs at a chosen weapon level and loadout"`

---

### Task 2: `Harm`, en gemensam skadeväg

**Files:** Create `src/combat/damage.rs`, `src/combat/testkit.rs`; Modify `src/combat/mod.rs`, `src/combat/collision.rs`

**Interfaces:**
- Produces in `damage.rs`:
  - `#[derive(Debug, Clone, Copy, PartialEq, Eq)] pub enum Dealt { Ignored, Shielded, Wounded { left: i32 }, Killed { overkill: i32 } }` – `Ignored`: målet saknas, är utanför planet, inte `Hostile` eller redan på ≤ 0 hp; `Shielded`: `Invulnerable`.
  - `#[derive(SystemParam)] pub struct Harm<'w, 's>` med `pub fn deal(&mut self, target: Entity, amount: i32) -> Dealt` (skriver `Damaged`; vid kill `EnemyKilled` och despawn exakt som `player_bullets_hit_hostiles` i dag, men inte för `ScriptedDeath`), `pub fn targets(&self) -> Vec<Target>` (levande `Hostile` + `InPlane`) och `pub fn blocked(&self, from: Vec2, to: Vec2) -> bool` (sträckan skär en `ShotBlocker` i planet).
  - `#[derive(Debug, Clone, Copy)] pub struct Target { pub entity: Entity, pub pos: Vec2, pub radius: f32, pub light: bool }` där `light` = radie ≤ 0,7 och varken `Boss`, `Scripted` eller `ScriptedDeath`.
- Produces in `testkit.rs` (`#[cfg(test)] pub(crate)`): `app() -> App` (som `collision::tests::test_app`), `step(app, ticks: u32)` (1/120 s per tick), `hostile(app, pos: Vec2, hp: i32, radius: f32) -> Entity`, `harm(app, target: Entity, amount: i32) -> Dealt` (kör ett engångssystem med `Harm`), `damage(app) -> i32` (tömmer `Damaged` och summerar), `kills(app) -> Vec<EnemyKilled>`, `blocker(app, pos: Vec2, radius: f32) -> Entity`.
- `player_bullets_hit_hostiles` använder `Harm` och beter sig som i dag.

- [ ] **Step 1: Skriv de fallerande testerna** i `damage.rs`:

```rust
#[test]
fn harm_wounds_kills_once_and_reports_overkill() {
    let mut app = testkit::app();
    let a = testkit::hostile(&mut app, Vec2::new(5., 0.), 3, 0.5);
    assert_eq!(testkit::harm(&mut app, a, 2), Dealt::Wounded { left: 1 });
    assert_eq!(testkit::harm(&mut app, a, 4), Dealt::Killed { overkill: 3 });
    assert_eq!(testkit::harm(&mut app, a, 1), Dealt::Ignored);
    assert_eq!(testkit::kills(&mut app).len(), 1);
}

#[test]
fn harm_respects_shields_scripted_deaths_and_the_plane() {
    let mut app = testkit::app();
    let shielded = testkit::hostile(&mut app, Vec2::ZERO, 3, 0.5);
    app.world_mut().entity_mut(shielded).insert(Invulnerable { secs: 1. });
    assert_eq!(testkit::harm(&mut app, shielded, 1), Dealt::Shielded);
    let scripted = testkit::hostile(&mut app, Vec2::X, 1, 0.5);
    app.world_mut().entity_mut(scripted).insert(ScriptedDeath);
    assert_eq!(testkit::harm(&mut app, scripted, 5), Dealt::Killed { overkill: 4 });
    assert!(testkit::kills(&mut app).is_empty());
    assert!(app.world().get_entity(scripted).is_ok());
    let away = testkit::hostile(&mut app, Vec2::Y, 3, 0.5);
    app.world_mut().entity_mut(away).remove::<InPlane>();
    assert_eq!(testkit::harm(&mut app, away, 1), Dealt::Ignored);
}

#[test]
fn harm_sees_blockers_between_two_points() {
    let mut app = testkit::app();
    testkit::blocker(&mut app, Vec2::new(3., 0.), 0.5);
    let blocked = |app: &mut App, a, b| app.world_mut()
        .run_system_once_with(|In((a, b)): In<(Vec2, Vec2)>, harm: Harm| harm.blocked(a, b), (a, b)).unwrap();
    assert!(blocked(&mut app, Vec2::ZERO, Vec2::new(6., 0.)));
    assert!(!blocked(&mut app, Vec2::new(0., 2.), Vec2::new(6., 2.)));
}
```

- [ ] **Step 2:** `SPACESHOOTER_MUTE=1 cargo test --lib combat::damage` → FAIL (modulen saknas).
- [ ] **Step 3:** Implementera `damage.rs` och `testkit.rs`; flytta kill-logiken i `player_bullets_hit_hostiles` till `Harm::deal`.
- [ ] **Step 4:** `SPACESHOOTER_MUTE=1 cargo test --lib combat::` → PASS (även alla befintliga kollisionstester).
- [ ] **Step 5:** `git commit -m "refactor(combat): route player damage through a shared Harm param"`

---

### Task 3: Skottens öde – genomslag, överskott, studs

**Files:** Create `src/combat/hits.rs`; Modify `src/combat/collision.rs`, `src/combat/mod.rs`, `src/combat/testkit.rs`

**Interfaces:**
- Consumes: `Harm`, `Dealt`, `Target` (Task 2).
- Produces in `hits.rs`:
  - `#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)] pub struct ShotLook(pub ShotStyle);`
  - `#[derive(Component, Debug, Clone, Copy, Default, PartialEq)] pub struct OnHit { pub pierce: u8, pub carry: bool, pub bounces: u8, pub chain: u8, pub pop: bool, pub ignite: bool, pub mark: bool, pub shrapnel: bool, pub stagger: bool, pub lit_bonus: i32 }`
  - `#[derive(Component, Debug, Default)] pub struct HitMemory(pub Vec<Entity>);`
  - `#[derive(Debug, Clone, Copy, PartialEq, Eq)] pub enum Fate { Despawn, Continue, Reflect }` och `pub fn fate(on_hit: &mut OnHit, dealt: Dealt, damage: &mut i32) -> Fate`: `Ignored` → `Continue`; `Shielded` → `Reflect` om `bounces > 0` (minska), annars `Despawn`; `Killed { overkill > 0 }` med `carry` → `Continue` och `*damage = overkill`; annars `pierce > 0` → `Continue` (minska); annars `bounces > 0` → `Reflect` (minska); annars `Despawn`.
  - `#[derive(Message, Debug, Clone, Copy)] pub struct ShotHit { pub pos: Vec2, pub dir: Vec2, pub target: Entity, pub style: Option<ShotStyle>, pub dealt: Dealt, pub damage: i32, pub on_hit: OnHit, pub radius: f32 }`
  - `#[derive(Message, Debug, Clone, Copy)] pub struct ShotFired { pub style: ShotStyle, pub pos: Vec2, pub dir: Vec2, pub strong: bool }`
  - `#[derive(Message, Debug, Clone, Copy)] pub struct Bounced { pub pos: Vec2, pub normal: Vec2, pub style: ShotStyle }`
  - `#[derive(Component, Debug, Clone, Copy)] pub struct Range { pub left: f32 }`, minskas med flugen sträcka av `expire_ranges` (i `GameSet::Movement` efter `move_bullets`), despawn vid ≤ 0.
  - `pub fn spawn_styled_shot(commands: &mut Commands, spawn: &BulletSpawn, assets: &BulletAssets, style: ShotStyle, on_hit: OnHit) -> Entity` = `spawn_player_shot` + `ShotLook`, `on_hit`, `HitMemory::default()`.
- `player_bullets_hit_hostiles`: för varje spelarskott, ta kontakterna (`geom::swept_contact`) med levande mål som inte finns i `HitMemory` och med första blockeraren, sortera på kontakttid och behandla i ordning: blockerare → `Despawn` (eller `Reflect` om `bounces > 0`); mål → `Harm::deal`, skriv `ShotHit`, lägg målet i `HitMemory`, följ `fate`. `Reflect` speglar `Bullet::vel` kring normalen `(skottpos − målpos).normalize()` och avslutar tickens behandling. Skott utan `OnHit` räknas som `OnHit::default()`. `testkit` får `shot(app, pos: Vec2, vel: Vec2, damage: i32, on_hit: OnHit) -> Entity` och `hits(app) -> Vec<ShotHit>`.

- [ ] **Step 1: Skriv de fallerande testerna** i `hits.rs`:

```rust
#[test]
fn fate_follows_carry_then_pierce_then_bounce() {
    let (mut on, mut d) = (OnHit { pierce: 1, ..default() }, 1);
    assert_eq!(fate(&mut on, Dealt::Wounded { left: 2 }, &mut d), Fate::Continue);
    assert_eq!(fate(&mut on, Dealt::Wounded { left: 2 }, &mut d), Fate::Despawn);
    let (mut on, mut d) = (OnHit { carry: true, ..default() }, 4);
    assert_eq!(fate(&mut on, Dealt::Killed { overkill: 3 }, &mut d), Fate::Continue);
    assert_eq!(d, 3);
    assert_eq!(fate(&mut on, Dealt::Killed { overkill: 0 }, &mut d), Fate::Despawn);
    let (mut on, mut d) = (OnHit { bounces: 1, ..default() }, 1);
    assert_eq!(fate(&mut on, Dealt::Shielded, &mut d), Fate::Reflect);
    assert_eq!(fate(&mut OnHit::default(), Dealt::Ignored, &mut d), Fate::Continue);
}

#[test]
fn piercing_shot_hits_targets_in_path_order_and_never_twice() {
    let mut app = testkit::app();
    let far = testkit::hostile(&mut app, Vec2::new(4., 0.), 5, 0.5);
    let near = testkit::hostile(&mut app, Vec2::new(2., 0.), 5, 0.5);
    testkit::shot(&mut app, Vec2::ZERO, Vec2::new(600., 0.), 1, OnHit { pierce: 3, ..default() });
    testkit::step(&mut app, 2);
    let hits: Vec<_> = testkit::hits(&mut app).iter().map(|h| h.target).collect();
    assert_eq!(hits, vec![near, far]);
}

#[test]
fn reflected_shot_turns_away_from_the_hull() {
    let mut app = testkit::app();
    testkit::hostile(&mut app, Vec2::new(2., 0.), 5, 0.5);
    let s = testkit::shot(&mut app, Vec2::new(1.2, 0.), Vec2::new(40., 0.), 1, OnHit { bounces: 1, ..default() });
    testkit::step(&mut app, 3);
    assert!(app.world().get::<Bullet>(s).unwrap().vel.x < 0.);
}

#[test]
fn shots_without_on_hit_still_hit_once() {
    let mut app = testkit::app();
    testkit::hostile(&mut app, Vec2::new(2., 0.), 5, 0.5);
    testkit::hostile(&mut app, Vec2::new(3., 0.), 5, 0.5);
    let id = testkit::shot(&mut app, Vec2::ZERO, Vec2::new(600., 0.), 1, OnHit::default());
    app.world_mut().entity_mut(id).remove::<(OnHit, HitMemory, ShotLook)>();
    testkit::step(&mut app, 2);
    assert_eq!(testkit::damage(&mut app), 1);
    assert!(app.world().get_entity(id).is_err());
}

#[test]
fn range_runs_out() {
    let mut app = testkit::app();
    let id = testkit::shot(&mut app, Vec2::new(-8., 5.), Vec2::new(40., 0.), 1, OnHit::default());
    app.world_mut().entity_mut(id).insert(Range { left: 1.0 });
    testkit::step(&mut app, 4);
    assert!(app.world().get_entity(id).is_err());
}
```

- [ ] **Step 2:** `SPACESHOOTER_MUTE=1 cargo test --lib combat::hits` → FAIL.
- [ ] **Step 3:** Implementera enligt Interfaces; registrera meddelandena och `expire_ranges` i `CombatPlugin`. `player_fire` skriver `ShotFired { style: ShotStyle::for_ship(ship), pos: origin, dir: Vec2::X, strong: false }` en gång per salva.
- [ ] **Step 4:** `SPACESHOOTER_MUTE=1 cargo test --lib combat::` → PASS.
- [ ] **Step 5:** `git commit -m "feat(combat): let player shots pierce, carry overkill and reflect"`

---

### Task 4: Ljuden

**Files:** Create `tools/make_sfx.py`, `assets/audio/{flare_shot,rail_shot,wave_shot,slug_shot,firefly_shot,ricochet_ping,arc_crackle,bloom_pop,well_hum,well_collapse,beam_hum}.ogg`; Modify `src/audio.rs`, `assets/CREDITS.md`

**Interfaces:**
- Produces: `SoundCue::{FlareShot, RailShot, WaveShot, SlugShot, FireflyShot, RicochetPing, ArcCrackle, BloomPop, WellHum, WellCollapse}` (läggs sist i `ALL`); skeppsljuden rate-limitas 0,08 s som `Shot`, `RicochetPing` 0,05 s. `#[derive(Component)] pub struct Loop(pub LoopSound);` med `pub enum LoopSound { BeamHum }`: en entitet med `Loop` får `AudioPlayer` + `PlaybackSettings::LOOP` (inte när ljudet är avstängt); dess `AudioSink` pausas på `OnEnter(AppState::Paused)` och återupptas på `OnExit(AppState::Paused)`, och samtidigt sätts och tas markören `#[derive(Component)] pub struct LoopPaused;` bort; despawn tystar. `pub fn SoundCue::for_ship(ship: Ship) -> SoundCue`.
- `make_sfx.py [namn ...]` skriver WAV i en temporär katalog och kodar med `ffmpeg -c:a libvorbis -ar 44100 -ac 2`; fast slumpfrö så att körningen är reproducerbar. `beam_hum` är en sömlös loop (heltal perioder, 2,0 s); `well_hum` 1,6 s.

- [ ] **Step 1: Skriv de fallerande testerna** i `audio.rs`:

```rust
#[test]
fn every_weapon_cue_has_a_file_and_a_sane_volume() {
    for cue in SoundCue::ALL {
        let (stem, volume) = cue.settings();
        assert!(std::path::Path::new("assets/audio").join(format!("{stem}.ogg")).exists(), "{stem}");
        assert!(volume > 0. && volume <= 1.);
    }
    assert_eq!(SoundCue::for_ship(Ship::Valkyrie), SoundCue::SlugShot);
}

#[test]
fn loops_pause_with_the_game() {
    // Loop-entiteter markeras `LoopPaused` på OnEnter(Paused) och avmarkeras på OnExit(Paused).
}
```

`loops_pause_with_the_game` skrivs fullt ut med `testkit::app()`, en `Loop`-entitet och tillståndsbyten `Playing → Paused → Playing`, och kontrollerar en `LoopPaused`-markör som pausrutinen sätter och tar bort (själva `AudioSink` finns inte i testappen).

- [ ] **Step 2:** `SPACESHOOTER_MUTE=1 cargo test --lib audio::` → FAIL.
- [ ] **Step 3:** Skriv `make_sfx.py`, generera filerna (`python3 tools/make_sfx.py`), lyssna igenom dem, lägg en rad per fil i `CREDITS.md` ("synthesized in-repo by tools/make_sfx.py, CC0") och implementera cues, `Loop` och pausrutinerna. `player_fire` byter `SoundCue::Shot` mot `SoundCue::for_ship(ship)`.
- [ ] **Step 4:** `SPACESHOOTER_MUTE=1 cargo test --lib audio::` → PASS. Kontrollera formatet: `ffprobe assets/audio/beam_hum.ogg` visar vorbis, 44100 Hz, 2 kanaler.
- [ ] **Step 5:** `git add tools/make_sfx.py assets/audio/*.ogg assets/CREDITS.md src/audio.rs src/combat/mod.rs && git commit -m "feat(audio): synthesized weapon sounds and looping cues"`

---

### Task 5: Mynning och träff per vapen

**Files:** Create `src/render/weapon_fx.rs`; Modify `src/render/mod.rs`, `src/render/vfx.rs`

**Interfaces:**
- Consumes: `ShotFired`, `ShotHit`, `Bounced` (Task 3).
- Produces: `pub enum ImpactKind { Sparks, Crackle, Petals, Embers, Foam, Shrapnel, Glints, Pulse }`, `pub fn impact_kind(style: ShotStyle) -> ImpactKind`, `pub const MAX_IMPACTS_PER_FRAME: usize = 16`, `WeaponFxPlugin`. Varje `ImpactKind` får en `Fx` i en ny resurs `WeaponFxAssets` (byggd som `sparks_small` i vfx.rs, med stilens färg); mynningen är en kort blixt per stil, högst en per stil var 0,05 s; träffar och studsar spawnar en `WeaponImpact`-markör (med `VfxLifetime`) och partikeleffekten när `Fx` finns, högst 16 per bildruta.

- [ ] **Step 1: Skriv de fallerande testerna** i `weapon_fx.rs`:

```rust
#[test]
fn ship_styles_have_distinct_impacts() {
    use std::collections::HashSet;
    let kinds: HashSet<_> = crate::fleet::Ship::ALL.map(ShotStyle::for_ship).map(impact_kind).into_iter().collect();
    assert_eq!(kinds.len(), 5);
}

#[test]
fn impacts_are_capped_per_frame() {
    let mut app = testkit::app();
    app.add_plugins(WeaponFxPlugin);
    let hit = ShotHit { /* stil Feather, Dealt::Wounded { left: 1 } */ };
    for _ in 0..40 { app.world_mut().write_message(hit); }
    app.update();
    let n = app.world_mut().query::<&WeaponImpact>().iter(app.world()).count();
    assert_eq!(n, MAX_IMPACTS_PER_FRAME);
}
```

- [ ] **Step 2:** `SPACESHOOTER_MUTE=1 cargo test --lib render::weapon_fx` → FAIL.
- [ ] **Step 3:** Implementera; för stilar som kommer i senare tasks (modulerna) räcker en rad i `impact_kind`.
- [ ] **Step 4:** Samma kommando → PASS.
- [ ] **Step 5:** `git commit -m "feat(vfx): muzzle flashes and impacts per weapon style"`

---

### Task 6: Balansbänken

**Files:** Create `src/combat/bench.rs`; Modify `src/combat/mod.rs`

**Interfaces:**
- Consumes: `testkit` (Task 2), `WeaponLevel::select`, `Ship`.
- Produces (`#[cfg(test)] pub(crate)`): `enum Scenario { Duel, Swarm, Far, Flank, Scatter }` med `ALL`; `struct Loadout { ship: Ship, level: u8, pair: usize }`; `struct Score { damage: i32, kills: u32 }`; `fn measure(loadout: Loadout, scenario: Scenario, secs: f32) -> Score`. Scenarierna enligt specen (DUEL: ett mål hp 100 000, radie 1,2, 12 u fram; SWARM: 12 mål hp 2, radie 0,4, inom x 10–14 och y ±2,5; FAR: ett mål hp 100 000 24 u fram; FLANK: sex mål hp 3, radie 0,5, på y = ±6,5 och x 8–10; SCATTER: 10 mål hp 2, radie 0,4, utspridda i x 6–18 och y ±4). Målen står still (ingen `Enemy`-bana), döda mål ersätts på samma plats efter 1,0 s, elden hålls hela tiden och skeppet står på `(-12, 0)`. `fn table(secs: f32) -> String` skriver en tabell: rader = 10 par på LV 6 (Phoenix) plus fem skepp på LV 1, kolumner = scenarier.

- [ ] **Step 1: Skriv det fallerande testet:**

```rust
#[test]
fn bench_counts_damage_from_the_primary() {
    let s = measure(Loadout { ship: Ship::Phoenix, level: 1, pair: 0 }, Scenario::Duel, 1.0);
    assert!(s.damage > 0);
    assert_eq!(s.kills, 0);
}

#[test]
#[ignore]
fn print_bench_table() {
    println!("{}", table(6.0));
}
```

- [ ] **Step 2:** `SPACESHOOTER_MUTE=1 cargo test --lib combat::bench` → FAIL.
- [ ] **Step 3:** Implementera.
- [ ] **Step 4:** Samma kommando → PASS; `SPACESHOOTER_MUTE=1 cargo test --release --lib print_bench_table -- --ignored --nocapture` skriver tabellen (baslinje för dagens vapen, klistra in den i commit-meddelandet).
- [ ] **Step 5:** `git commit -m "test(combat): weapon balance bench with five scenarios"`

---

### Task 7: Modulramverket och de nya namnen

**Files:** Create `src/combat/modules/{mod,ricochet,arc,bloom,singularity,aurora}.rs`; Modify `src/combat/weapons.rs`, `src/combat/fleet.rs`, `src/combat/mod.rs`, `src/render/projectiles.rs`, `src/ai/rules.rs`

**Interfaces:**
- Produces in `modules/mod.rs`:
  - `#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] pub enum ModuleId { Ricochet, Arc, Bloom, Singularity, Aurora }` med `ALL`, `from_id(u8) -> Option<Self>` (2–6), `id(self) -> u8`, `name(self) -> &'static str`, `note(self) -> &'static str`, `heavy(self) -> bool` (Bloom, Singularity, Aurora), `cadence(self) -> u32` (2, 2, 3, 1, 1), `style(self) -> ShotStyle`.
  - `pub fn fires_on(module: ModuleId, volley: u32, slot: u32) -> bool` = `(volley + slot) % cadence == 0`.
  - `#[derive(Resource, Default)] pub struct WeaponClock { pub volleys: u32 }`, nollställs på `WeaponStripped`.
  - `#[derive(Message, Debug, Clone, Copy)] pub struct Volley { pub number: u32, pub origin: Vec2, pub modules: [Option<ModuleId>; 2], pub bonus: i32, pub ship: Ship, pub overdrive: bool }` med `pub fn fires(&self, module: ModuleId) -> bool`.
  - `ModulesPlugin`; varje modulfil har `pub(super) fn fire(...)`, ett system som läser `Volley` och nu spawnar ett enkelt skott i modulens stil (rakt fram, lätt 1 skada, tung 2) via `spawn_styled_shot`. Tasks 8–12 ersätter innehållet.
- `WeaponLevel::module_ids(&self) -> [Option<ModuleId>; 2]` (publik); `name`, `loadout_name` och `module_notes` använder `ModuleId`; `module_name` tas bort. `player_volley` ersätts av `pub fn primary_shot(origin: Vec2) -> BulletSpawn`; `fleet::emit` skjuter bara primärvapnet; `player_fire` räknar upp `WeaponClock` och skriver `Volley` efter primärvapnet.
- `ShotStyle`: nya `StarDisc`, `ArcBolt`, `BloomSeed`, `WellCore`, `AuroraRibbon` med färger ur specen; `pub const ROUND: [ShotStyle; 3] = [StarDisc, BloomSeed, WellCore]`; de oanvända stilarna `AmberTracer` … `CrimsonNeedle`, `for_volley` och testet `legacy_volley_styles_distinguish_weapon_levels` tas bort.

- [ ] **Step 1: Skriv de fallerande testerna:**

```rust
// modules/mod.rs
#[test]
fn modules_keep_their_slots_under_new_names() {
    assert_eq!(ModuleId::ALL.map(ModuleId::id), [2, 3, 4, 5, 6]);
    assert_eq!(ModuleId::ALL.map(ModuleId::name), ["RICOCHET", "ARC", "BLOOM", "SINGULARITY", "AURORA"]);
    assert_eq!(WeaponLevel::new(6).loadouts()[9], "SINGULARITY + AURORA");
    assert_eq!(WeaponLevel::new(1).loadout_name(), "PULSE");
    assert_eq!(WeaponLevel::new(2).loadout_name(), "RICOCHET");
}

#[test]
fn cadence_alternates_modules_with_the_same_rhythm() {
    let on = |m, slot| (0..6).map(|v| fires_on(m, v, slot)).collect::<Vec<_>>();
    assert_eq!(on(ModuleId::Ricochet, 0), [true, false, true, false, true, false]);
    assert_eq!(on(ModuleId::Arc, 1), [false, true, false, true, false, true]);
    assert_eq!(on(ModuleId::Bloom, 0), [true, false, false, true, false, false]);
}

#[test]
fn heavy_modules_still_slow_the_guns() {
    let mut level = WeaponLevel::new(6);
    level.select(9);
    assert!((level.fire_interval() - (FIRE_INTERVAL + 0.032)).abs() < 1e-6);
}

// combat/mod.rs, i stil med holding_fire_overheats_and_releasing_cools
#[test]
fn each_volley_reports_its_modules() {
    // WeaponLevel::new(6) med select(0) (RICOCHET + ARC), håll eld tills två salvor gått:
    // två `Volley` med number 1 och 2 och modules == [Some(Ricochet), Some(Arc)].
}
```

Uppdatera `rules_name_every_perk_and_module` till orden `"RICOCHET"`, `"SINGULARITY"`, `"AURORA"` i stället för `"STORM"`, `"CROSSFIRE"`, och `player_styles_stay_out_of_the_threat_palette_and_dimmer_than_threats` så att kravet på avlång form hoppar över `ShotStyle::ROUND`.

- [ ] **Step 2:** `SPACESHOOTER_MUTE=1 cargo test --lib` → FAIL på de nya testerna.
- [ ] **Step 3:** Implementera; skriv om modulraderna i `rules()` med `ModuleId::note` (en kort fras per modul).
- [ ] **Step 4:** `SPACESHOOTER_MUTE=1 cargo test --lib` → PASS.
- [ ] **Step 5:** `git commit -m "feat(weapons): module framework with new names and per-module cadence"`

---

### Task 8: RICOCHET

**Files:** Modify `src/combat/modules/ricochet.rs`, `src/render/projectiles.rs`, `src/combat/mod.rs`

**Interfaces:**
- Consumes: `Volley`, `fires_on`, `spawn_styled_shot`, `OnHit`, `Bounced` (Tasks 3, 7); `TerrainProfile::collides(level_x, y, r)` och `LevelClock::distance` (level x = `distance + pos.x`).
- Produces: `pub const RICOCHET_ANGLE_DEG: f32 = 32.; RICOCHET_SPEED: f32 = 30.; RICOCHET_RADIUS: f32 = 0.16; RICOCHET_BOUNCES: u8 = 3;` `fire` spawnar två skivor (±32°) med `OnHit { bounces: 3, ..default() }`. `bounce_off_world` (i `GameSet::Collision`, före `player_bullets_hit_hostiles`) vänder `vel.y` när en skiva med studsar kvar rör terräng eller `|y| > PLAY_HALF_H - radie`, minskar `bounces`, flyttar ut skivan ur kontakten och skriver `Bounced` + `SoundCue::RicochetPing`; utan studsar kvar despawnas den. `#[derive(Component)] pub struct Spin(pub f32)` roterar `StarDisc` runt z efter `orient_shots`.

- [ ] **Step 1: Skriv de fallerande testerna** (en terräng med tak på y = 3 byggs med `TerrainProfile::from_def` som i `enemies.rs`):

```rust
#[test]
fn ricochet_fires_two_discs_at_32_degrees_every_second_volley() { /* två skott med |vinkel| = 32°, inga på udda salvor */ }

#[test]
fn ricochet_bounces_off_the_field_edge_three_times_then_dies() {
    // skiva på (0, 8.5), vel (0, 30): efter studs är vel.y < 0 och bounces == 2;
    // fjärde kanttouchen despawnar den.
}

#[test]
fn ricochet_bounces_off_terrain() { /* tak på y = 3: vel.y vänder vid y ≈ 3 - 0.16 */ }

#[test]
fn ricochet_glances_off_a_hull_into_a_second_target() {
    // mål A (hp 5) i skivans väg, mål B där den speglade banan går: båda tar 1 skada.
}
```

- [ ] **Step 2:** `SPACESHOOTER_MUTE=1 cargo test --lib combat::modules::ricochet` → FAIL.
- [ ] **Step 3:** Implementera; `StarDisc`-meshen är en platt fyruddig stjärna med mörkt nav, halvbredd ≤ 1 radie.
- [ ] **Step 4:** Samma kommando → PASS.
- [ ] **Step 5:** `git commit -m "feat(weapons): RICOCHET discs bounce off terrain, edges and hulls"`

---

### Task 9: ARC

**Files:** Modify `src/combat/modules/arc.rs`, `src/render/projectiles.rs`, `src/render/weapon_fx.rs`

**Interfaces:**
- Consumes: `Harm::{targets, deal, blocked}`, `ShotHit`, `Range`.
- Produces: `pub const ARC_SPEED: f32 = 36.; ARC_RANGE: f32 = 14.; ARC_DAMAGE: i32 = 2; ARC_JUMPS: u8 = 3; ARC_REACH: f32 = 4.5; ARC_LINK_SECS: f32 = 0.12;` `fire` spawnar en blixt rakt fram med `OnHit { chain: 3, ..default() }` och `Range { left: 14. }`. `chain_arcs` läser `ShotHit` med `on_hit.chain > 0` och `Wounded`/`Killed`: från målets position, upp till `chain` gånger, välj närmaste levande mål inom 4,5 u som inte redan träffats av kedjan och inte är `blocked`, ge 1 skada, spawn en `ArcLink { from, to, secs: 0.12 }` och skriv `SoundCue::ArcCrackle` en gång per kedja. `ArcLink` ritas som sicksack med `render::laser::arc_pose`.

- [ ] **Step 1: Skriv de fallerande testerna:**

```rust
#[test]
fn arc_jumps_to_the_three_nearest_unhit_hostiles_within_reach() {
    // första mål (6, 0), övriga (8, 1), (9, -1), (10, 0) och (15, 0), alla hp 9:
    // skada 2, 1, 1, 1, 0.
}

#[test]
fn arc_never_jumps_through_a_blocker_or_out_of_plane() { /* blockerare mellan mål 1 och 2, mål 3 utan InPlane: 0 hopp */ }

#[test]
fn arc_bolt_fizzles_after_fourteen_units() { /* inget mål: borta efter 14 / 36 s + en tick */ }
```

- [ ] **Step 2:** `SPACESHOOTER_MUTE=1 cargo test --lib combat::modules::arc` → FAIL.
- [ ] **Step 3:** Implementera.
- [ ] **Step 4:** Samma kommando → PASS.
- [ ] **Step 5:** `git commit -m "feat(weapons): ARC bolts chain to nearby enemies"`

---

### Task 10: BLOOM

**Files:** Modify `src/combat/modules/bloom.rs`, `src/render/projectiles.rs`

**Interfaces:**
- Consumes: `Harm`, `ShotHit`, `Volley`.
- Produces: `pub const BLOOM_SPEED: f32 = 10.; BLOOM_GROW_SECS: f32 = 1.0; BLOOM_RADIUS: (f32, f32) = (0.15, 0.6); BLOOM_DAMAGE: (i32, i32) = (2, 8); BLOOM_RING: f32 = 3.; BLOOM_RING_DAMAGE: i32 = 2;` `fire` spawnar ett frö med `OnHit { pop: true, ..default() }` och `#[derive(Component)] pub struct Growth { pub age: f32 }`. `grow_seeds` (Movement) sätter `k = (age / 1.0).min(1)`, radie = lerp(0,15; 0,6; k) på `Collider` och `Transform::scale`, skada = `round(lerp(2, 8, k)) + bonus`. `pop_blooms` läser `ShotHit` med `pop`: ring med radie 3 × träffradien kring träffpunkten, 2 skada på andra levande mål inom ringen som inte är `blocked`; skriv `SoundCue::BloomPop`.

- [ ] **Step 1: Skriv de fallerande testerna:**

```rust
#[test]
fn bloom_seed_grows_from_two_to_eight_damage_in_one_second() {
    // efter 0 s: radie 0.15 och skada 2; efter 0,5 s: 0.375 och 5; efter 1,2 s: 0.6 och 8.
}

#[test]
fn bloom_pops_on_first_hit_and_hurts_neighbours_in_the_ring() {
    // A (hp 20) 10,5 u fram, B (hp 5) 1,2 u från A, C (hp 5) 2,5 u från A:
    // A tar 8, B tar 2, C tar 0; fröet är borta.
}

#[test]
fn bloom_ring_stops_at_blockers() { /* blockerare mellan A och B: B tar 0 */ }

#[test]
fn bloom_fires_every_third_volley() { /* salvor 0..6 ger frön på 0 och 3 (slot 0) */ }
```

- [ ] **Step 2:** `SPACESHOOTER_MUTE=1 cargo test --lib combat::modules::bloom` → FAIL.
- [ ] **Step 3:** Implementera; `BloomSeed`-meshen är bubbla + fem kronblad, halvbredd ≤ 1 radie.
- [ ] **Step 4:** Samma kommando → PASS.
- [ ] **Step 5:** `git commit -m "feat(weapons): BLOOM seeds grow in flight and pop"`

---

### Task 11: SINGULARITY

**Files:** Modify `src/combat/modules/singularity.rs`, `src/enemies.rs`, `src/render/projectiles.rs`

**Interfaces:**
- Consumes: `Harm::{targets, deal, blocked}`, `Target::light`, `Volley`, `render::vfx::{Shockwave, ScreenShake}`.
- Produces: `pub const WELL_SPEED: f32 = 16.; WELL_TRAVEL_SECS: f32 = 0.5; WELL_HOLD_SECS: f32 = 1.6; WELL_PULL_RADIUS: f32 = 3.5; WELL_PULL_SPEED: f32 = 4.; WELL_HORIZON: f32 = 1.2; WELL_TICK_SECS: f32 = 0.2; WELL_COLLAPSE_RADIUS: f32 = 2.5; WELL_COLLAPSE_DAMAGE: i32 = 4;`
  - `#[derive(Component)] pub struct Well { pub age: f32, pub tick: f32 }` med `PlanePos`, `InPlane`, `ShotLook(WellCore)`; ingen `Bullet` (brunnen kolliderar inte som ett skott). `fire` spawnar en brunn bara när ingen finns. `run_wells`: färd 0,5 s, sedan stillastående 1,6 s med drag, horisontskada var 0,2 s och `SoundCue::WellHum` när den stannar; därefter kollaps (4 skada inom 2,5 u som inte är `blocked`, `Shockwave` som vid parering, `ScreenShake::trigger(0.12, 0.08)`, `SoundCue::WellCollapse`) och despawn.
  - I `enemies.rs`: `#[derive(Component, Default)] pub struct Displaced { pub offset: Vec2 }`, läggs på i `move_enemies` som `Leash` (`keep_in_field`). Brunnen flyttar `offset` mot sig för lätta mål inom 3,5 u med högst 4 u/s; utan brunn klingar `offset` av med 4 u/s och komponenten tas bort vid noll.
  - Städning: brunnar despawnas på `WeaponStripped` och vid `OnEnter` av `GameOver`, `Victory` och `Menu`.

- [ ] **Step 1: Skriv de fallerande testerna:**

```rust
#[test]
fn only_one_well_at_a_time() { /* LV 6, select(9), håll eld 1 s: exakt en Well hela tiden; nästa först efter kollapsen (2,1 s) */ }

#[test]
fn well_travels_eight_units_then_holds() { /* efter 0,5 s: x = origin.x + 8 (±0,1), sedan still */ }

#[test]
fn well_pulls_light_hostiles_but_never_bosses_or_scripted() {
    // lätt mål 3 u bort närmar sig högst 4 u/s; Boss, Scripted, ScriptedDeath och radie 0,8 står kvar.
}

#[test]
fn horizon_ticks_and_collapse_deals_four() {
    // mål (hp 99) 1,0 u från stillastående brunn: 8 skada under 1,6 s, sedan 4 vid kollaps = 12.
}

#[test]
fn scripted_death_hostile_is_not_killed_by_the_horizon() { /* ingen EnemyKilled, entiteten finns kvar */ }

#[test]
fn collapse_never_reaches_past_a_blocker() { /* mål 2 u från brunnen bakom en blockerare: 0 skada vid kollapsen */ }

#[test]
fn wells_and_pulls_clear_on_strip_and_run_end() {
    // WeaponStripped: brunnen borta; Displaced klingar av till noll och tas bort.
}
```

- [ ] **Step 2:** `SPACESHOOTER_MUTE=1 cargo test --lib combat::modules::singularity` → FAIL.
- [ ] **Step 3:** Implementera; `WellCore`-meshen är en svart oupplyst kärna med bärnstensring (glöd), partiklarna en hanabi-effekt som spiralerar in.
- [ ] **Step 4:** `SPACESHOOTER_MUTE=1 cargo test --lib combat:: enemies::` → PASS.
- [ ] **Step 5:** `git commit -m "feat(weapons): SINGULARITY wells pull light enemies and collapse"`

---

### Task 12: AURORA

**Files:** Modify `src/combat/modules/aurora.rs`; Create `src/render/aurora_beam.rs`; Modify `src/render/mod.rs`

**Interfaces:**
- Consumes: `Harm`, `Volley`, `Loop(LoopSound::BeamHum)` (Task 4), `TerrainProfile`, `LevelClock`.
- Produces: `pub const BEAM_LENGTH: f32 = 12.; BEAM_HALF_WIDTH: f32 = 0.14; BEAM_DAMAGE: i32 = 2;`
  - `pub fn beam_reach(origin: Vec2, targets: &[Target], blockers: &[(Vec2, f32)], terrain: impl Fn(Vec2) -> bool) -> (f32, Option<Entity>)`: längd till första kontakt längs +x med halvbredd 0,14 (mål eller blockerare), terräng provas var 0,25 u, högst 12.
  - `#[derive(Component)] pub struct AuroraBeam { pub reach: f32, pub idle: f32 }`, en enda entitet med `Loop(LoopSound::BeamHum)`. `fire` (på `Volley` som innehåller Aurora) skapar strålen om den saknas, nollställer `idle` och ger 2 skada till `beam_reach`s mål. `track_beam` (Movement) flyttar strålen till nosen och räknar om `reach`; strålen despawnas när `idle` överstiger 1,5 × aktuellt skjutintervall, på `WeaponStripped` och vid `OnEnter` av `GameOver`, `Victory` och `Menu`.
  - `aurora_beam.rs`: ett band av 48 segment med vertexfärg grön → guld → vit och alfa ≤ 0,6, böljande i tiden, kapat vid `reach`; ett delat mesh som skrivs om varje bildruta.

- [ ] **Step 1: Skriv de fallerande testerna:**

```rust
#[test]
fn beam_reach_stops_at_the_first_hostile_blocker_or_terrain() {
    // mål på x = 6 (radie 0,5) ger reach ≈ 5,5 och målet; blockerare på 4 ger ≈ 3,5 och inget mål;
    // terräng från x = 2 ger ≈ 2; inget alls ger 12.
}

#[test]
fn beam_deals_two_per_volley_to_the_first_target_only() { /* A på x = 5 och B på x = 8 i linje: efter n salvor har A tagit 2n och B 0 */ }

#[test]
fn beam_ends_on_release_strip_and_run_end() { /* finns medan elden hålls; borta 1,5 × skjutintervallet efter släpp, direkt på WeaponStripped och på OnEnter(GameOver) */ }

#[test]
fn beam_deals_nothing_while_paused() { /* Paused i 1 s: ingen Damaged; strålen finns kvar och har LoopPaused */ }
```

- [ ] **Step 2:** `SPACESHOOTER_MUTE=1 cargo test --lib combat::modules::aurora` → FAIL.
- [ ] **Step 3:** Implementera.
- [ ] **Step 4:** Samma kommando → PASS.
- [ ] **Step 5:** `git commit -m "feat(weapons): AURORA ribbon beam burns the first enemy in line"`

---

### Task 13: Modulbalans, texter och bilder

**Files:** Modify `src/combat/bench.rs`, modulfilernas konstanter, `src/ai/rules.rs`, `README.md`

**Interfaces:**
- Consumes: `bench::{measure, table, Scenario, Loadout}`.
- Produces: `#[ignore]`-testerna `modules_each_win_their_niche`, `no_module_wins_everywhere`, `pairs_stay_within_band_in_duel` enligt specens regler (modulpoäng = medelskadan för de fyra par modulen ingår i, Phoenix LV 6, 6 s per mätning).

- [ ] **Step 1:** Skriv de tre testerna.
- [ ] **Step 2:** `SPACESHOOTER_MUTE=1 cargo test --release --lib combat::bench -- --ignored --nocapture` → troligen FAIL; notera tabellen.
- [ ] **Step 3:** Justera modulkonstanterna inom ±30 % tills reglerna håller; stäm av innan du går längre om någon regel kräver mer. Uppdatera README:s vapenavsnitt (tabell med modul, verb, nisch) och AI-reglernas modulfraser.
- [ ] **Step 4:** Bänken PASS; `SPACESHOOTER_MUTE=1 cargo test --lib` PASS. Ta en skärmbild per modul: `SPACESHOOTER_MUTE=1 SPACESHOOTER_CAPTURE=1 SPACESHOOTER_CAPTURE_LEVEL=desert SPACESHOOTER_CAPTURE_WEAPON=6 SPACESHOOTER_CAPTURE_LOADOUT=<par> SPACESHOOTER_CAPTURE_TIMES=8 cargo run --release` och granska att varje modul syns och att fiendens kulor fortfarande syns tydligast.
- [ ] **Step 5:** `git commit -m "balance(weapons): tune modules on the bench; document the new modules"`

---

### Task 14: Statusar – `Burning` och `Lit`

**Files:** Create `src/combat/status.rs`; Modify `src/combat/damage.rs`, `src/combat/mod.rs`

**Interfaces:**
- Consumes: `ShotHit` (`on_hit.ignite`, `on_hit.mark`), `Harm`.
- Produces: `pub const BURN_SECS: f32 = 1.5; BURN_TICK: f32 = 0.5; LIT_SECS: f32 = 2.0;` `#[derive(Component)] pub struct Burning { pub left: f32, pub tick: f32 }` (ny träff förnyar `left`, behåller `tick`, staplas inte), `#[derive(Component)] pub struct Lit { pub left: f32 }`, `#[derive(Message, Debug, Clone, Copy)] pub struct Smoldered { pub pos: Vec2 }` som `Harm::deal` skriver när den dödar ett mål med `Burning`. Brand ritas som små lågor på målet (barn-effekt), `Lit` som en grön streckad ring.

- [ ] **Step 1: Skriv de fallerande testerna:**

```rust
#[test]
fn burning_deals_one_every_half_second_for_one_and_a_half() { /* 3 skada på 1,5 s; ny träff efter 1 s ger totalt 5 */ }

#[test]
fn lit_fades_after_two_seconds() { /* Lit finns efter 1,9 s och är borta efter 2,1 s */ }

#[test]
fn burning_kill_smolders() { /* mål med Burning och hp 1: en Smoldered på dess position */ }
```

- [ ] **Step 2:** `SPACESHOOTER_MUTE=1 cargo test --lib combat::status` → FAIL.
- [ ] **Step 3:** Implementera.
- [ ] **Step 4:** Samma kommando → PASS.
- [ ] **Step 5:** `git commit -m "feat(combat): burning and lit statuses"`

---

### Task 15: SOLAR FLARE (Phoenix)

**Files:** Modify `src/combat/fleet.rs`, `src/render/projectiles.rs`

**Interfaces:**
- Consumes: `Burning`, `Smoldered` (Task 14), `ShotStyle::Feather`, `Ship::tier`.
- Produces: `Wave` blir `pub(super) struct Wave { phase: f32, side: f32, amp: f32, rate: f32 }`; Manta 0,88/16 som i dag, Phoenix `FLARE_AMP = 0.43`, `FLARE_RATE = 10.5`, startfas π/2 (fjädrarna börjar på ±0,43 och korsas först efter ~6 u). Phoenix-skotten har `OnHit { ignite: true, ..default() }`. `Ship::guns` för Phoenix tappar värmerabatten per tier (`heat` 1,0 på alla tiers; kylningen 1,2 blir kvar). I: `rebirth` läser `Smoldered` och spawnar en gnistfjäder (Feather, radie 0,09, 1 skada, `OnHit { ignite: true }`, `Homing { turn_rate: 6. }`, `Range { left: 12. }`). II: var 3:e salva får fjäderparet `Corona`; när paret korsas (`sin(phase)` byter tecken för sidan +1) ger `corona` 1 skada och tänder alla mål inom `CORONA_RADIUS = 1.0` som inte är `blocked`, och skriver `ShotFired { strong: true }` för flamman.

- [ ] **Step 1: Skriv de fallerande testerna:**

```rust
#[test]
fn flare_feathers_braid_and_first_cross_after_about_six_units() { /* övre fjäderns y byter tecken mellan x = 5 och 7 från origin */ }

#[test]
fn flare_hit_ignites() { /* en fjäder träffar ett mål med hp 9: målet får Burning { left: 1.5, .. } */ }

#[test]
fn rebirth_spark_rises_from_a_burning_kill_at_tier_one() { /* inte vid tier 0 */ }

#[test]
fn corona_flares_every_third_volley_at_tier_two() { /* LV 5: salva 3, 6 och 9 bär Corona; LV 3: ingen; mål 0,8 u från korsningen tar 1 och brinner */ }

#[test]
fn corona_never_reaches_past_a_blocker() { /* samma mål bakom en blockerare: 0 skada, ingen Burning */ }
```

- [ ] **Step 2:** `SPACESHOOTER_MUTE=1 cargo test --lib combat::fleet` → FAIL.
- [ ] **Step 3:** Implementera. Feather-meshen blir en droppformad flamplym med vitglödande nos och två flamtungor bakåt (≥ 2:1, inga pilspetsar eller hullingar; pilformen föll bort efter feedback på konceptbilderna). Varje fjäder lämnar en avsmalnande glödsvans i världskoordinater (delad hanabi-effekt), så att flätningen syns som ett tvinnat flamrep; under Overdrive blir svansen längre och varmare men fortfarande svagare än fiendens skott.
- [ ] **Step 4:** Samma kommando → PASS.
- [ ] **Step 5:** `git commit -m "feat(fleet): SOLAR FLARE braids, ignites, rebirths and flares"`

---

### Task 16: TWIN RAILS (Peregrine)

**Files:** Modify `src/combat/fleet.rs`, `src/fleet.rs`, `src/render/weapon_fx.rs`

**Interfaces:**
- Produces: Peregrine-skotten har `OnHit { pierce: 1 }` (I: 2); skenfart × 1,25, × 1,2 till från I (`Guns::speed`, ingen +40 % vid II). II: när `WeaponClock.volleys % 4 == 0` får skenan `OnHit { pierce: u8::MAX }`, +1 skada och markören `Crack`; `ShotFired { strong: true }` ger chockkonen och ljudringen blir större. Efterbilden är en avlång glödsvans bakom nålen.

- [ ] **Step 1: Skriv de fallerande testerna:**

```rust
#[test]
fn rail_pierces_one_target_at_base() { /* tre mål i rad: de två första tar 1 */ }

#[test]
fn rail_pierces_two_and_flies_faster_at_tier_one() { /* LV 3: tre mål i rad tar 1, ett fjärde 0; farten är 40 × 1,25 × 1,2 = 60 u/s, även på LV 5 */ }

#[test]
fn every_fourth_rail_cracks_through_everything_at_tier_two() { /* fem mål i rad tar 2 vardera */ }
```

- [ ] **Step 2:** `SPACESHOOTER_MUTE=1 cargo test --lib combat::fleet` → FAIL.
- [ ] **Step 3:** Implementera.
- [ ] **Step 4:** Samma kommando → PASS.
- [ ] **Step 5:** `git commit -m "feat(fleet): TWIN RAILS pierce and crack the sound barrier"`

---

### Task 17: TIDAL WAVE (Manta)

**Files:** Modify `src/combat/fleet.rs`, `src/fleet.rs`

**Interfaces:**
- Consumes: `Wave` (Task 15), `Harm`.
- Produces: `CREST_RADIUS: f32 = 0.8` (I: `1.2`), `CREST_DAMAGE: i32 = 1`; `oscillate` skriver `Crested { pos }` när sidan +1 byter tecken, och `crests` ger skadan till mål inom radien som inte är `blocked` (skumring och stänk i weapon_fx). II: `emit` får `focused: bool`; i Focus är amplituden `0.2` och farten × 1,25. `Guns` för Manta tappar eldtaktsbonusen i Focus.

- [ ] **Step 1: Skriv de fallerande testerna:**

```rust
#[test]
fn waves_raise_a_crest_where_they_cross() { /* mål (hp 9) 0,5 u från första korsningen, utanför halvmånarnas bana: tar 1 */ }

#[test]
fn crest_grows_at_tier_one() { /* mål 1,0 u från korsningen: 0 skada på LV 1, 1 på LV 3 */ }

#[test]
fn focus_tightens_waves_into_a_jet_at_tier_two() { /* max |y − origin.y| ≤ 0,2 och fart 1,25 × */ }

#[test]
fn crest_never_reaches_past_a_blocker() { /* målet från första testet bakom en blockerare: 0 */ }
```

- [ ] **Step 2:** `SPACESHOOTER_MUTE=1 cargo test --lib combat::fleet` → FAIL.
- [ ] **Step 3:** Implementera; Crescent-meshen blir en halvmåne med skumkant.
- [ ] **Step 4:** Samma kommando → PASS.
- [ ] **Step 5:** `git commit -m "feat(fleet): TIDAL WAVE crests where the waves cross"`

---

### Task 18: HEAVY SLUG (Valkyrie)

**Files:** Modify `src/combat/fleet.rs`, `src/render/projectiles.rs`, `src/render/weapon_fx.rs`

**Interfaces:**
- Consumes: `OnHit::{carry, shrapnel, stagger}`, `Displaced` (Task 11), `Target::light`, `ScreenShake`.
- Produces: granaten har `OnHit { carry: true, shrapnel: tier >= 1, stagger: tier >= 2 }`; vid `Fate::Continue` genom överskott blir radien × 0,75 (i `player_bullets_hit_hostiles`). Ny stil `ShotStyle::Shrapnel`. `shrapnel` läser `ShotHit` och spawnar 3 fragment (±0,45 rad kring `dir`, radie 0,06, 30 u/s, 1 skada, `Range { left: 2.5 }`, `HitMemory` förifylld med det träffade målet). `stagger` ger lätta mål `Displaced` 0,4 u längs `dir` och `ScreenShake::trigger(0.08, 0.05)`. Mynningsblixt och rökpuff via `ShotFired`.

- [ ] **Step 1: Skriv de fallerande testerna:**

```rust
#[test]
fn slug_carries_overkill_into_the_next_target() { /* mål hp 1 och hp 5 i rad, skada 2: andra tar 1 */ }

#[test]
fn shrapnel_at_tier_one_spares_the_struck_target() { /* LV 3: tre fragment med målet i HitMemory; mål 2 u bakom tar 1, mål 3 u bakom tar 0 */ }

#[test]
fn slug_staggers_light_enemies_at_tier_two_but_not_bosses() { /* LV 5: lätt mål får Displaced med |offset| = 0,4 längs dir; mål med Boss får ingen; ScreenShake är aktiv */ }
```

- [ ] **Step 2:** `SPACESHOOTER_MUTE=1 cargo test --lib combat::fleet` → FAIL.
- [ ] **Step 3:** Implementera; Slug-meshen får kopparband (delat barn-mesh) och glödande nos.
- [ ] **Step 4:** Samma kommando → PASS.
- [ ] **Step 5:** `git commit -m "feat(fleet): HEAVY SLUG punches through, splinters and staggers"`

---

### Task 19: FIREFLIES (Dragonfly)

**Files:** Modify `src/combat/fleet.rs`, `src/combat/mod.rs`, `src/fleet.rs`, `src/render/projectiles.rs`

**Interfaces:**
- Consumes: `Lit` (Task 14), `Homing`, `steer_homing`.
- Produces: skotten har `OnHit { mark: true, lit_bonus: (tier >= 1) as i32 }` och `#[derive(Component)] pub struct Flit { phase: f32 }` (sidledes sicksack ±0,35 rad med 23 rad/s ovanpå styrningen). `steer_homing` väljer för spelarskott med `Flit` närmaste mål med `Lit` om ett sådant finns, annars närmaste mål. `lit_bonus` läggs på skadan när målet har `Lit` (i kollisionen). II: `Brood { at: 0.35 }` – efter 0,35 s ersätts eldflugan av två (±0,25 rad, radie × 0,72, samma skada, ingen `Brood`). Styrningen är 3 rad/s på alla tiers.

- [ ] **Step 1: Skriv de fallerande testerna:**

```rust
#[test]
fn firefly_marks_its_target_and_the_swarm_prefers_it() { /* träffat mål får Lit { left: 2.0 }; nästa eldfluga styr mot det fast ett omärkt mål är närmare */ }

#[test]
fn lit_targets_take_one_more_at_tier_one() { /* LV 3: märkt mål tar 2, omärkt 1; LV 1: båda 1 */ }

#[test]
fn fireflies_split_in_two_at_tier_two() { /* LV 5: efter 0,36 s två skott, radie 0,72 × förälderns, ±0,25 rad från dess riktning; LV 3: ett */ }
```

- [ ] **Step 2:** `SPACESHOOTER_MUTE=1 cargo test --lib combat::` → FAIL.
- [ ] **Step 3:** Implementera; Firefly-meshen får två vingpar (glöd som pulserar via en delad materialanimation).
- [ ] **Step 4:** Samma kommando → PASS.
- [ ] **Step 5:** `git commit -m "feat(fleet): FIREFLIES flit, mark targets and split"`

---

### Task 20: Skeppsbalans och texter

**Files:** Modify `src/fleet.rs`, `src/combat/bench.rs`, `README.md`, `src/ai/rules.rs`

**Interfaces:**
- Produces: `#[ignore]`-testet `ships_stay_within_band_at_level_one` (varje skepps LV 1 i DUEL 0,75–1,33 × skeppsmedianen) och `Ship::description()` med nya rader, t.ex. Phoenix `("Braided flame feathers  /  20% faster cooling", "Rebirth sparks  /  Corona flares")`, en per skepp i samma form.

- [ ] **Step 1:** Skriv testet och uppdatera `description()`.
- [ ] **Step 2:** `SPACESHOOTER_MUTE=1 cargo test --release --lib combat::bench -- --ignored --nocapture` → notera tabellen.
- [ ] **Step 3:** Justera skeppskonstanterna inom ±30 % tills alla bänkregler håller (även Task 13:s). Uppdatera README:s skeppsavsnitt och AI-reglerna om skeppen nämns där.
- [ ] **Step 4:** Bänken och `SPACESHOOTER_MUTE=1 cargo test --lib` → PASS. Skärmbild per skepp på LV 1, 3 och 5 med `SPACESHOOTER_CAPTURE_SHIP` och `SPACESHOOTER_CAPTURE_WEAPON`.
- [ ] **Step 5:** `git commit -m "balance(fleet): tune primaries on the bench; describe them in the hangar"`

---

### Task 21: Overdrive och Heavy Rounds syns

**Files:** Modify `src/combat/mod.rs`, `src/combat/fleet.rs`, `src/render/projectiles.rs`

**Interfaces:**
- Produces: `ProjectileHandles::overdrive_material: Handle<StandardMaterial>` per stil (`ShotStyle::overdrive_core_material()`, kärnan × 1,25 men fortfarande under den svagaste fiendekärnan) och en svagare efterbild (andra glödbarnet bakom); skott som avfyras under Overdrive får det materialet. `BulletAssets::tungsten_tip: (Handle<Mesh>, Handle<StandardMaterial>)`, ett mörkt spetsmesh med ljus kant som barn vid nosen på varje spelarskott när `bonus > 0`; radien × 1,2 behålls.

- [ ] **Step 1: Skriv de fallerande testerna:**

```rust
#[test]
fn overdrive_cores_stay_dimmer_than_threats() { /* för varje ShotStyle i ALL */ }

#[test]
fn heavy_rounds_shots_carry_a_tungsten_tip() { /* skott från player_fire med Heavy Rounds har ett barn med tip-meshen */ }
```

- [ ] **Step 2:** `SPACESHOOTER_MUTE=1 cargo test --lib` → FAIL.
- [ ] **Step 3:** Implementera.
- [ ] **Step 4:** Samma kommando → PASS.
- [ ] **Step 5:** `git commit -m "feat(vfx): overdrive shots run hotter and heavy rounds get a tungsten tip"`

---

### Task 22: Seekers och wingmen

**Files:** Modify `src/render/projectiles.rs`, `src/combat/mod.rs`, `src/mechanics/wingmen.rs`

**Interfaces:**
- Produces: `ShotStyle::Seeker` får kropp (elfenben), fenor (koppar) och avgasspår (befintliga `missile_trail`) via `ProjectileHandles::{body_mesh, accent_mesh}`; skadan oförändrad. `wingman_fire`: Spread skjuter i `ShotStyle::for_ship(ship)` med radie × 0,7 (bara utseende, ingen `OnHit`), Missile i Seeker-stilen med skada 3 som i dag.

- [ ] **Step 1: Skriv de fallerande testerna:**

```rust
#[test]
fn seeker_style_has_a_body_and_fins() { /* BulletAssets::style(Seeker) har body_mesh och accent_mesh; kärnan klarar läsbarhetstestet */ }

#[test]
fn wingman_spread_wears_the_ship_style() { /* Ship::Manta: tre skott med ShotLook(Crescent) och radie 0,7 × BULLET_RADIUS, ingen OnHit-effekt */ }

#[test]
fn wingman_missile_wears_the_seeker_style() { /* ShotLook(Seeker) och skada 3 */ }
```

- [ ] **Step 2:** `SPACESHOOTER_MUTE=1 cargo test --lib` → FAIL.
- [ ] **Step 3:** Implementera.
- [ ] **Step 4:** Samma kommando → PASS.
- [ ] **Step 5:** `git commit -m "feat(vfx): seekers become missiles and wingmen wear the ship's style"`

---

### Task 23: Verifiera i spelet

**Files:** Modify `README.md` (skärmbilder), inga andra.

- [ ] **Step 1:** `SPACESHOOTER_MUTE=1 cargo test` och `cargo clippy --all-targets -- -D warnings` → PASS, inga varningar.
- [ ] **Step 2:** Bänken: `SPACESHOOTER_MUTE=1 cargo test --release --lib combat::bench -- --ignored` → PASS.
- [ ] **Step 3:** Prestanda: kör Desert på LV 6 med SINGULARITY + AURORA (`SPACESHOOTER_CAPTURE_WEAPON=6`, `SPACESHOOTER_CAPTURE_LOADOUT=9`, `SPACESHOOTER_CAPTURE_FPS=1` som i prestandaspecen) → median ≤ 9,64 ms.
- [ ] **Step 4:** Spela en runda per skepp med `SPACESHOOTER_MUTE=1 cargo run --release`: byt par med hjulet, pausa med AURORA igång, dö mitt i en brunn, ta dig till nästa bana. Inget ligger kvar, fiendens kulor syns tydligast.
- [ ] **Step 5:** Skärmbilder till README (en per skepp och en per modul), `git commit -m "docs: screenshots of the new arsenal"`.
