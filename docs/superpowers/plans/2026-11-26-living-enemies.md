# Levande fiender – genomförandeplan

> **För agenter som genomför planen:** OBLIGATORISK UNDERSKILL: använd superpowers:subagent-driven-development (rekommenderas) eller superpowers:executing-plans för att genomföra planen uppgift för uppgift. Stegen använder kryssrutor (`- [ ]`) för att hålla koll på vad som är klart.

**Mål:** Fienderna lutar sig och gungar, deras delar rör sig och reagerar på spelet, skador syns och döden blir en kort kollaps.

**Arkitektur:** Fiendemodellerna exporteras på nytt från Blender med namngivna delar, som får egna noder i GLB-filen. En ny modul, `render/enemy_motion.rs`, letar upp delarna efter `Name` när scenen har laddats och sparar dem i komponenten `EnemyRig`. Rena funktioner räknar ut lutning, gungning och delarnas rörelser, och system skriver resultaten till delarnas `Transform`. Kollapsen vid död är en grafisk kopia av modellen. Den skapas av en observer på `Remove<Enemy>`.

**Teknik:** Bevy 0.20 (glTF-scener, observers), bevy_hanabi 0.20 och Blender 5 i bakgrundsläge för exporten.

**Spec:** `docs/superpowers/specs/2026-11-26-living-enemies-design.md`

## Globala krav

- Banor, eldgivning, hälsa, poäng och träffytor ändras inte.
- Sandmasken ingår inte.
- Delarnas utseende ändras inte. Bara grupperingen och ledpunkterna ändras.
- Lutning högst 0,35 rad. Gungning högst 0,08 enheter. Modellen får inte svänga ut synligt utanför träffytan.
- Dödskollapsen tar högst 0,4 s. Poäng och drops avgörs i samma tick som i dag.
- Rök under 50 % hälsa, gnistor under 25 %.
- Headless-tester får inte krascha. Modeller och effekter saknas där.
- Committa bara när användaren ber om det.

## Granskningsfokus

1. **Fiender som lämnar skärmen eller städas bort** (omstart, checkpoint) får ingen kollaps eller explosion. Bara fiender som dog gör det. Test i uppgift 6.
2. **Platshållarmodeller och modeller utan namngivna delar** ger en tom rigg utan krasch. Test i uppgift 2.
3. **Flera fiender av samma typ** delar material. Pulserande sken görs därför med skala per del och aldrig genom att ändra materialet, så att de inte pulserar i takt. Test i uppgift 4.
4. **Fiender som skjuter innan modellen har laddats** (riggen finns inte än) kraschar inte, och rekylen tappas bara. Test i uppgift 4.
5. **Spelaren är nere** (ingen `Player`): tornet behåller sin senaste vinkel. Test i uppgift 4.

---

### Uppgift 1: Modeller med namngivna delar

**Filer:**
- Skapa: `art/blender/export_enemy_parts.py`, ett skript som körs med `Blender -b art/blender/enemies.blend --python art/blender/export_enemy_parts.py`.
- Ändra: `assets/models/enemy_drone.glb`, `ground_tank.glb`, `enemy_gunship.glb`, `enemy_carrier.glb`.
- Test: `src/render/enemy_motion.rs`, testet `enemy_models_have_named_parts`.

**Gränssnitt:**
- Producerar GLB-noder med exakt de här namnen. Varje del har sitt origo i leden där den ska rotera.
  - `enemy_drone`:
    - `Body`
    - `Elytron_L`, `Elytron_R` (led vid skalets framkant)
    - `Mandible_L`, `Mandible_R`
    - `Leg_0`, `Leg_1`, `Leg_2`, `Leg_3` (led vid höften)
  - `ground_tank`:
    - `Body`
    - `Turret` (led vid tornfästet)
    - `Barrel`, barn till `Turret` (led vid tornet)
    - `Leg_L0`, `Leg_L1`, `Leg_L2`, `Leg_R0`, `Leg_R1`, `Leg_R2`
    - `Mandible_L`, `Mandible_R`
    - `RearGlow`
  - `enemy_gunship`:
    - `Body`
    - `Fin_Top`, `Fin_Bottom`, `Fin_L`, `Fin_R`
    - `Cannon_L`, `Cannon_R`
    - `RearGlow`
  - `enemy_carrier`:
    - `Body`
    - `Dome_Glow`
    - `Claw_0L`, `Claw_0R`, `Claw_1L`, `Claw_1R`, `Claw_2L`, `Claw_2R`
    - `Vent_Glow_0`, `Vent_Glow_1`, `Vent_Glow_2`
- **Mappning från källobjekten** i samlingarna `enemy_drone`, `ground_tank`, `enemy_gunship` och `enemy_carrier`:
  - Objekten slås ihop efter namnprefix:
    - Femur/Tibia/Knee/Claw med samma index blir ett ben.
    - Elytron/Rim per sida blir en täckvinge.
    - Turret och TurretGlow blir tornet. Barrel, BarrelSleeve och Muzzle blir pipan.
    - Plate/Rim/Spike/Seam/Hull/Head/Eye/Prong/Pylon/Beak och liknande hamnar i `Body`.
  - Allt som inte är en namngiven del hamnar i `Body`.
  - Skriptet skriver ut varje del med antal sammanslagna objekt.
  - Samma glTF-inställningar som de befintliga filerna: Y upp, materialen kvar och skalan oförändrad.

- [ ] **Steg 1:** Testet `enemy_models_have_named_parts` läser JSON-delen av varje GLB-fil (rubrik på 12 byte, chunk-längd och JSON) och kontrollerar att alla namn ovan finns bland `nodes[].name`.
- [ ] **Steg 2:** `cargo test enemy_models_have_named_parts`. Förväntat resultat: FAIL (i dag finns bara en nod).
- [ ] **Steg 3:** Skriv exportskriptet och kör det. Kontrollera med `look` i Blender eller med en skärmdump att modellerna ser ut som förut.
- [ ] **Steg 4:** `cargo test`. Förväntat resultat: alla gröna. Kör `SPACESHOOTER_CAPTURE=1 SPACESHOOTER_CAPTURE_TIMES=10,150 cargo run` och kontrollera att fienderna ser ut som förut och sitter rätt.

### Uppgift 2: Hitta delarna (`EnemyRig`)

**Filer:**
- Skapa: `src/render/enemy_motion.rs` (registreras i `render/mod.rs` med `EnemyMotionPlugin` i `ScenePlugin`).
- Ändra: `src/enemies.rs`, `attach_enemy_visuals`, så att modellbarnet får markören `EnemyModel`.

**Gränssnitt:**
- Producerar:
  - `#[derive(Component)] pub struct EnemyModel;`, satt på modellroten (barnet).
  - `#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)] pub enum Part { Body, Elytron(Side), Mandible(Side), Leg { side: Option<Side>, index: u8 }, Turret, Barrel, Fin(FinSlot), Cannon(Side), Claw { index: u8, side: Side }, Glow }` med `enum Side { L, R }` och `enum FinSlot { Top, Bottom, L, R }`.
  - `pub fn part_for_name(name: &str) -> Option<Part>`, som mappar nodnamnen från uppgift 1, till exempel `"Leg_R2"` till `Leg { side: Some(R), index: 2 }`. `RearGlow`, `Dome_Glow` och `Vent_Glow_*` blir `Glow`.
  - `#[derive(Component, Default)] pub struct EnemyRig { pub parts: Vec<(Part, Entity, Transform)> }`. Transformen är delens viloställning.
  - `#[derive(Component)] pub struct RigOf(pub Entity)`, som kopplar modellbarnet till fiendens rot.
  - En observer på `WorldInstanceReady` för rötter med `EnemyModel`. Den går igenom ättlingarna med `Name`, samlar `EnemyRig` och sätter den på fiendens rot (förälder till `EnemyModel`).

- [ ] **Steg 1: Skriv tester**
  - `part_names_map_to_parts`: `part_for_name("Leg_R2") == Some(Leg { side: Some(R), index: 2 })`, `part_for_name("Leg_1") == Some(Leg { side: None, index: 1 })`, `"Turret"` blir `Turret`, `"Vent_Glow_0"` blir `Glow`, `"Body"` blir `Body` och `"Plate0_1"` blir `None`.
  - `rig_collects_named_descendants`: bygg en hierarki för hand (fiende, `EnemyModel`, barn med `Name` `"Turret"` och `"Leg_L0"`), utlös `WorldInstanceReady` på modellroten och kontrollera att fienden får `EnemyRig` med två delar.
  - `placeholder_model_gives_empty_rig_without_panic`: samma sak utan namngivna barn. Fienden får en `EnemyRig` med noll delar.
- [ ] **Steg 2:** `cargo test enemy_motion`. Förväntat resultat: FAIL.
- [ ] **Steg 3:** Implementera.
- [ ] **Steg 4:** `cargo test`. Förväntat resultat: alla gröna.

### Uppgift 3: Kroppsspråk

**Filer:**
- Ändra: `src/render/enemy_motion.rs`

**Gränssnitt:**
- Konsumerar: `EnemyModel` och `RigOf` från uppgift 2.
- Producerar:
  - `pub const MAX_BANK: f32 = 0.35; pub const MAX_PITCH: f32 = 0.25; pub const BOB_AMPLITUDE: f32 = 0.06;`
  - `pub fn bank_angle(vertical_velocity: f32, vertical_accel: f32) -> f32`: rollar mot svängen, ökar med den vertikala accelerationen och klipps till ±`MAX_BANK`.
  - `pub fn pitch_angle(velocity: Vec2) -> f32`: nosen följer banans lutning och klipps till ±`MAX_PITCH`. Fienderna flyger mot −x.
  - `pub fn bob(t: f32, phase: f32) -> f32`: amplitud `BOB_AMPLITUDE` och period cirka 1,6 s.
  - `#[derive(Component)] pub struct BodyMotion { phase: f32, bank: f32, last_vel: Vec2 }` på fienden. Fasen slumpas från entitetens index.
  - Systemet `animate_bodies`, i `Update` efter `interpolate_transforms`. Det sätter modellbarnets rotation och y-offset. Roten rörs inte. Lutningen dämpas mot målet med en hastighet på cirka 6/s. Markfiender (`PathDef::Ground`) får ingen lutning eller gungning.

- [ ] **Steg 1: Skriv tester**
  - `bank_leans_into_the_turn`: `bank_angle(0.0, 5.0) > 0.0`, `bank_angle(0.0, -5.0) < 0.0` och `bank_angle(0.0, 0.0) == 0.0`.
  - `bank_is_capped`: `bank_angle(50.0, 500.0).abs() <= MAX_BANK`.
  - `pitch_follows_the_path`: `pitch_angle(Vec2::new(-5.0, 2.0))` och `pitch_angle(Vec2::new(-5.0, -2.0))` har motsatt tecken, och båda har absolutvärde högst `MAX_PITCH`.
  - `bob_stays_small`: `bob(t, p).abs() <= BOB_AMPLITUDE` för ett rutnät av t och p.
- [ ] **Steg 2:** Kör testerna. Förväntat resultat: FAIL.
- [ ] **Steg 3:** Implementera funktionerna, komponenten och systemet.
- [ ] **Steg 4:** `cargo test`. Förväntat resultat: alla gröna.

### Uppgift 4: Delarnas rörelser

**Filer:**
- Ändra: `src/render/enemy_motion.rs`

**Gränssnitt:**
- Konsumerar: `EnemyRig` och `Part` från uppgift 2.
- Producerar rena funktioner (vinklar i radianer):
  - `pub fn gait_phase(phase: f32, distance_moved: f32) -> f32`: fasen ökar med 2π per 1,8 enheter tillryggalagd sträcka.
  - `pub fn leg_swing(gait_phase: f32, leg_index: u8, side: Side) -> f32`: tripodgång där ben 0 och 2 på vänster sida och ben 1 på höger sida är i fas och de andra i motfas. Amplitud 0,45.
  - `pub fn flutter(t: f32, turning: f32) -> f32`: skalets eller vingens fladder. Basvinkeln 0,15, plus upp till 0,5 i en sväng.
  - `pub fn twitch(t: f32, seed: f32) -> f32`: drönarbenens sprattel, amplitud 0,3 och frekvens cirka 9 Hz.
  - `pub fn recoil(since_shot: f32) -> f32`: 1 vid 0 som klingar av till 0 vid 0,25 s. Används för pipan (förflyttning bakåt) och kanonerna.
  - `pub fn mandible_snap(since_shot: f32) -> f32`: öppningsvinkel, 0,4 rad vid 0 som stänger till 0 vid 0,2 s.
  - `pub fn claw_open(t: f32, phase: f32) -> f32`: långsam, period cirka 3 s, mellan 0 och 0,6 rad.
  - `pub fn glow_pulse(t: f32, phase: f32, flash: f32) -> f32`: skalfaktor mellan 0,9 och 1,15, plus 0,3 × `flash`.
  - `pub fn turret_aim(turret: Vec2, target: Vec2) -> f32`: vinkel i planet. Barrel klipps till [−0,9; 0,9] rad kring −x.
- `#[derive(Component)] pub struct PartMotion { gait: f32, last_shots: u32, since_shot: f32, aim: f32, seed: f32 }` på fienden.
- Systemet `animate_parts` sätter varje dels `Transform` som viloställning × rörelse. Skott upptäcks när `Enemy::shots` ändras. Saknas riggen hoppar systemet över fienden. Saknas spelaren behålls `aim`.

- [ ] **Steg 1: Skriv tester**
  - `legs_stand_still_without_motion`: `gait_phase(p, 0.0) == p`.
  - `tripod_gait_alternates`: `leg_swing(φ, 0, L)` och `leg_swing(φ, 0, R)` har motsatt tecken när φ = π/2.
  - `recoil_returns`: `recoil(0.0) == 1.0` och `recoil(0.25) == 0.0`. `mandible_snap(0.2) == 0.0`.
  - `turret_points_at_the_player`: `turret_aim(Vec2::ZERO, Vec2::new(-10.0, 0.0))` är cirka 0. Ett mål snett ovanför ger positiv vinkel, och ett mål rakt bakom klipps till ±0,9.
  - `glow_pulse_differs_per_phase`: `glow_pulse(1.0, 0.0, 0.0) != glow_pulse(1.0, 1.7, 0.0)`. Båda ligger i [0,9; 1,15].
  - `shooting_before_the_rig_loads_does_not_panic`: en app med `GamePlugin` spawnar en fiende utan `EnemyRig`, ökar `Enemy::shots` och kör två uppdateringar.
  - `turret_keeps_its_aim_while_the_player_is_down`: en fiende med en rigg som har en `Turret`-del sätter `PartMotion::aim = 0.4`, kör en uppdatering utan spelare och kontrollerar att `aim` fortfarande är 0,4.
- [ ] **Steg 2:** Kör testerna. Förväntat resultat: FAIL.
- [ ] **Steg 3:** Implementera funktionerna, komponenten och systemet.
- [ ] **Steg 4:** `cargo test`, därefter `SPACESHOOTER_CAPTURE=1 SPACESHOOTER_CAPTURE_TIMES=10,90,150 cargo run`. Kontrollera att ben, torn och vingar syns i olika lägen och att ingen del flyger loss.

### Uppgift 5: Motorsken och synlig skada

**Filer:**
- Ändra: `src/render/vfx.rs` (två nya kontinuerliga effekter) och `src/render/enemy_motion.rs`.

**Gränssnitt:**
- Konsumerar: `EnemyRig` (`Part::Glow`).
- Producerar:
  - `pub fn damage_stage(hp: i32, max: i32) -> u8`: 0 över 50 %, 1 från 50 % (rök) och 2 från 25 % (rök och gnistor).
  - I `VfxAssets`: `pub damage_smoke: Option<Fx>` (mörk rök som stiger och driver bakåt) och `pub damage_sparks: Option<Fx>` (sporadiska gnistor).
  - Systemet `update_damage_effects`, som spawnar rök- och gnisteffekterna som barn till fienden första gången fienden når steg 1 respektive 2.
  - Systemet `attach_enemy_engines`: för `enemy_gunship` och `enemy_carrier` får varje `Glow`-del en motorflamma (`engine_flame`, skalad till 0,6) som barn.

- [ ] **Steg 1: Skriv tester**
  - `damage_stages`: `damage_stage(10, 10) == 0`, `damage_stage(5, 10) == 1`, `damage_stage(3, 10) == 1`, `damage_stage(2, 10) == 2` och `damage_stage(0, 10) == 2`.
  - `damage_effects_spawn_once`: med `GamePlugin` och en fiende på hälsa 4 av 10 spawnas efter två uppdateringar exakt ett rökbarn (markören `DamageSmoke`), även headless där barnet spawnas utan `Fx`.
- [ ] **Steg 2:** Kör testerna. Förväntat resultat: FAIL.
- [ ] **Steg 3:** Implementera.
- [ ] **Steg 4:** `cargo test`. Förväntat resultat: alla gröna.

### Uppgift 6: Dödskollaps

**Filer:**
- Ändra: `src/render/enemy_motion.rs`, och `src/render/vfx.rs` (`spawn_event_effects` hoppar över explosionen för fiender som kollapsar).

**Gränssnitt:**
- Producerar:
  - `pub const COLLAPSE_SECS: f32 = 0.4;`
  - `#[derive(Resource, Default)] pub struct CollapsingEnemies(pub HashSet<Entity>)`
  - `#[derive(Component)] pub struct Collapse { pub age: f32, pub style: CollapseStyle, pub velocity: Vec2, pub spin: f32, pub radius: f32 }` med `enum CollapseStyle { Tumble, Sink }`.
  - `pub fn collapse_offset(style: CollapseStyle, age: f32, velocity: Vec2) -> (Vec2, f32)`: förflyttning och rotation. `Tumble` dyker nedåt med gravitationen 12 och fortsätter i farten, `Sink` sjunker 0,6 enheter.
  - En observer på `On<Remove, Enemy>`. Om fiendens `Health.hp <= 0` och `EnemyBehaviour.model` är en känd modell spawnar den med `spawn_model` en kopia av modellen med fiendens `Transform`, `Collapse` (stilen `Sink` för `PathDef::Ground`, annars `Tumble`) och inga spelkomponenter. Den lägger också fiendens id i `CollapsingEnemies`.
  - Systemet `tick_collapses`. När `age >= COLLAPSE_SECS` anropar det `spawn_explosion(.., radius >= LARGE_EXPLOSION_RADIUS)` och despawnar kopian.
  - `spawn_event_effects` hoppar över explosionen för `kill.entity` som finns i `CollapsingEnemies`. Skakning, sandstänk och ljud ligger kvar vid själva dödsögonblicket.

- [ ] **Steg 1: Skriv tester**
  - `collapse_ends_within_limit`: med `GamePlugin` dödas en fiende (hälsa 1, en spelarkula precis framför). Efter ticket finns `Score` redan uppdaterad, och det finns en entitet med `Collapse` som saknar `Hostile` och `Collider`. Efter 0,4 s virtuell tid och fler uppdateringar finns ingen entitet med `Collapse`, och fiendens id har tagits bort ur `CollapsingEnemies`.
  - `cleanup_does_not_collapse`: en fiende med full hälsa despawnas (som i `restart_from_section`). Ingen entitet med `Collapse` skapas.
  - `tumble_falls_and_sink_sinks`: `collapse_offset(Tumble, 0.4, Vec2::new(-3.0, 0.0)).0.y < 0.0` och `collapse_offset(Sink, 0.4, Vec2::ZERO).0.y` ligger i [−0,6; 0).
- [ ] **Steg 2:** Kör testerna. Förväntat resultat: FAIL.
- [ ] **Steg 3:** Implementera.
- [ ] **Steg 4:** `cargo test`. Förväntat resultat: alla gröna.

### Uppgift 7: Helhetskontroll

**Filer:**
- Ändra: `README.md`. Lägg till en mening om att fienderna rör sig levande, syns skadade och kollapsar när de dör.

- [ ] **Steg 1:** `cargo test` och `cargo clippy --all-targets`. Förväntat resultat: alla gröna och 0 varningar.
- [ ] **Steg 2:** Kör skärmdumpsläget vid t = 10, 60, 120, 150 och 200, och granska varje fiendetyp. Mät bildtiden genom vågen kring t = 150 (många fiender) med den tillfälliga diagnostiken. Förväntat resultat: medel ≤ 16,7 ms. Ta bort diagnostiken efteråt.
- [ ] **Steg 3:** Användaren provspelar.
