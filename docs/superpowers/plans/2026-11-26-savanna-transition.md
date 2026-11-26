# Savannen del 1 – flera nivåer och sömlös övergång – Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** När sandmasken dör flyger spelaren utan avbrott vidare in i en ny nivå, `savanna.ron`, med låg böljande gräsmark, ny himmel, nytt ljus och högre fart. Savannen slutar med Victory.

**Architecture:**
- Nivåfiler länkas med `next`. Kampanjens tillstånd ligger i resursen `CurrentLevel` (id och `origin`, alltså scrollsträckan när nivåns klocka var 0).
- När en nivå tar slut (`LevelComplete`, från bossens död eller ett `End`-event) laddar `advance_campaign` nästa fil och nollställer klockan. Sträckan fortsätter. Terrängen förlängs genom att den nya nivåns mark läggs till i den befintliga profilen vid `origin`.
- Terrängbitarna strömmas i ett fönster runt kameran i stället för att alla byggs i förväg.
- Biomet är rumsligt: `BiomeMap` ger savannandelen vid varje x. Mark, damm, kulisser och djurliv läser den vid sitt x, och himlen läser den vid kamerans x.

**Avvikelse från designen:** biomet anges per nivåfil (`biome: Savanna`) och tonas efter läget i x, inte per sektion. Marken byggs efter x, och en sektionsbaserad ton skulle få mark som redan syns att byta färg medan man tittar. Ljus och dimma tonas som förut per sektion.

**Tech Stack:** Rust, Bevy 0.20, RON, WESL, bevy_hanabi.

**Spec:** `docs/superpowers/specs/2026-11-26-savanna-design.md` (del 1)

## Global Constraints

- Bevy 0.20 och projektets mönster: nivådata i RON, FixedUpdate 120 Hz, GameSet, `PlanePos`, `MessageReader`/`MessageWriter`.
- Övergången får inte se ut som laddning: inget hack, ingen svart bild, inget hopp i marken, inga kulisser som plötsligt dyker upp i synfältet.
- Öknens innehåll, tempo och svårighet ändras inte. Bara att masken avslutar spelet ändras.
- Öknens tester ska fortsätta gå igenom. Undantaget är `boss_death_leads_to_victory`, som skrivs om (se Task 4).
- Poäng, liv, vapennivå och wingmen följer med vid överlämningen. Menyn startar alltid i öknens början.
- Minst 60 bilder/s i release-build.
- Bara gratis tillgångar. `art/blender/enemies.blend` sparas aldrig.
- Commita inte. Användaren committar själv på `master` när hen ber om det.
- Testkommando för varje task: `cargo test` och sedan `cargo clippy --all-targets -- -D warnings`.

## Review Focus

1. Bosstriden pågår länge: scrollsträckan passerar 1200, som är dagens slut på terrängen. Marken ska ändå finnas (Task 2, `chunks_cover_window_far_past_old_terrain_end`).
2. Spelaren dör på savannen och väljer Continue. Hen ska fortsätta på savannens sektion, på rätt sträcka och med savannens mark kvar, inte öknens början (Task 4, `continue_on_savanna_stays_on_savanna`).
3. Spelaren går till menyn från savannen. Ny runda ska starta i öknen med öknens mark och biom 0 (Task 4, `menu_after_savanna_restarts_desert`).
4. Övergångens mark: höjden ska vara densamma på båda sidor om `origin`, och de terrängbitar som redan syns ska inte byggas om (Task 2, `append_is_continuous_at_origin`, och Task 5, `savanna_starts_flat_for_handoff_lead`).
5. Fiender och skott som finns kvar vid överlämningen ska leva vidare och inte hoppa. Hastighetsberoende kod (markvägar, powerups) ska följa den aktuella farten (Task 1, `ground_path_uses_current_scroll_speed`).

---

### Task 1: Nivåformat, fart och nivåkoordinater

**Files:**
- Modify: `src/level/data.rs` (`LevelData`, `EventKind`)
- Modify: `src/level/timeline.rs` (`LevelClock`, `advance_clock`, `restart_from_section`)
- Modify: `src/level/mod.rs` (laddning efter id, F5)
- Modify: `src/render/enemy_motion.rs:358-365`, `src/mechanics/powerups.rs:196-199` (läs `clock.speed`)

**Interfaces:**
- Produces:
  - `LevelData.next: Option<String>` (`#[serde(default)]`).
  - `LevelData.speed_ramp: Option<SpeedRamp>` med `SpeedRamp { from: f32, secs: f32 }` (`#[serde(default)]`).
  - `EventKind::End`.
  - `pub const FIRST_LEVEL: &str = "desert"`, `pub fn level_file_for(id: &str) -> PathBuf` (`assets/levels/<id>.ron` under asset-roten). `level_file()` tas bort och `LEVEL_PATH` ersätts.
  - `#[derive(Resource)] pub struct CurrentLevel { pub id: String, pub origin: f32 }`, med `Default` = `{ id: FIRST_LEVEL, origin: 0.0 }`.
  - `pub fn scroll_speed_at(level: &LevelData, t: f32) -> f32` och `pub fn travelled(level: &LevelData, t: f32) -> f32`, som ger sträckan från t = 0, med rampen exakt integrerad.
  - `LevelClock.speed: f32`, den aktuella farten som `advance_clock` sätter.

- [ ] **Step 1: Skriv tester som fallerar**

```rust
// data.rs
#[test] fn level_parses_next_ramp_and_end() {
    let data = parse_level(r#"(name:"S", scroll_speed:5.4, next:Some("x"),
        speed_ramp:Some((from:4.0, secs:8.0)), sections:[], events:[(t:60.0, kind:End)],
        terrain:(), enemies:{})"#).unwrap();
    assert_eq!(data.next.as_deref(), Some("x"));
    assert!(matches!(data.events[0].kind, EventKind::End));
}
// timeline.rs
#[test] fn speed_ramps_linearly_then_holds() {
    let l = level_with(5.4, Some(SpeedRamp { from: 4.0, secs: 8.0 }));
    assert!((scroll_speed_at(&l, 0.0) - 4.0).abs() < 1e-5);
    assert!((scroll_speed_at(&l, 4.0) - 4.7).abs() < 1e-5);
    assert!((scroll_speed_at(&l, 20.0) - 5.4).abs() < 1e-5);
}
#[test] fn travelled_integrates_ramp() {
    let l = level_with(5.4, Some(SpeedRamp { from: 4.0, secs: 8.0 }));
    assert!((travelled(&l, 8.0) - 37.6).abs() < 1e-3);           // (4.0+5.4)/2*8
    assert!((travelled(&l, 10.0) - (37.6 + 10.8)).abs() < 1e-3);
    assert!((travelled(&level_with(4.0, None), 5.0) - 20.0).abs() < 1e-4);
}
#[test] fn restart_uses_level_origin() {
    // CurrentLevel { origin: 900.0 }, level 5.4 utan ramp, sektion start 10.0
    // efter restart_from_section(world, 1): clock.t == 10.0, clock.distance == 954.0
}
// enemy_motion.rs
#[test] fn ground_path_uses_current_scroll_speed() {
    // LevelClock.speed = 5.4 medan LevelData.scroll_speed = 4.0: en Ground-fiende med speed 5.4
    // räknas som stillastående mot marken (gångcykeln står still), inte en med 4.0
}
```

- [ ] **Step 2: Kör testerna och se dem fallera**

Run: `cargo test speed_ramps travelled restart_uses_level_origin level_parses_next ground_path_uses_current`
Expected: kompileringsfel, eftersom `SpeedRamp`, `scroll_speed_at`, `travelled`, `CurrentLevel` och `End` saknas.

- [ ] **Step 3: Implementera**

- `advance_clock`:
  - `clock.speed = scroll_speed_at(&level, clock.t)`
  - `distance += speed * dt`
- `restart_from_section`:
  - `distance = origin + travelled(level, start)`, där `origin` tas från `CurrentLevel` (0 om resursen saknas).
- `enqueue_level_events` ignorerar `End` i Task 1. Task 4 kopplar in det.
- Laddning och F5 använder `level_file_for(&current.id)`.
- `load_level_on_enter` sätter in `CurrentLevel::default()`.
- Testet `level_file_found_outside_working_directory` byts mot `level_file_for(FIRST_LEVEL).exists()`.

- [ ] **Step 4: Kör hela sviten**

Run: `cargo test && cargo clippy --all-targets -- -D warnings`
Expected: alla tester gröna och 0 varningar.

---

### Task 2: Strömmad terräng och förlängd profil

**Files:**
- Modify: `src/level/terrain.rs` (`TerrainProfile::append`)
- Modify: `src/render/terrain_mesh.rs` (`spawn_terrain_chunks` → `stream_terrain_chunks`, `TERRAIN_LENGTH` tas bort)
- Modify: `src/render/scene.rs:626` (schemaläggning)

**Interfaces:**
- Consumes: `LevelClock.distance`.
- Produces:
  - `TerrainProfile::append(&mut self, def: &TerrainDef, origin: f32)`.
    - Tar bort markpunkter med x ≥ `origin`.
    - Lägger till `def.ground` förskjuten med `origin` i x och med `dy = self.ground_y(origin) - def.ground[0].1` i y.
    - Förskjuter taken likadant.
    - Gör ingenting om `def.ground` är tom.
  - `#[derive(Message)] pub struct TerrainRebuild;`: alla bitar byggs om.
  - `pub const TERRAIN_BEHIND: f32 = 160.0`, `pub const TERRAIN_AHEAD: f32 = 192.0`: bitarna täcker `[distance - TERRAIN_BEHIND, distance + TERRAIN_AHEAD]`.
  - `pub const HANDOFF_LEAD: f32 = 256.0` (≥ `TERRAIN_AHEAD + CHUNK_WIDTH`): så långt fram från `origin` som savannen måste börja platt.

- [ ] **Step 1: Skriv tester som fallerar**

```rust
// terrain.rs
#[test] fn append_is_continuous_at_origin() {
    let mut p = TerrainProfile::from_def(&def(&[(0.0, -5.0), (100.0, -4.0)]));
    p.append(&def(&[(0.0, -2.0), (300.0, -2.0), (400.0, -3.0)]), 150.0);
    assert!((p.ground_y(150.0) - (-4.0)).abs() < 1e-4);
    assert!((p.ground_y(450.0) - (-4.0)).abs() < 1e-4);   // platt start förskjuten med -2
    assert!((p.ground_y(550.0) - (-5.0)).abs() < 1e-4);
    assert!((p.ground_y(50.0) - TerrainProfile::from_def(&def(&[(0.0,-5.0),(100.0,-4.0)])).ground_y(50.0)).abs() < 1e-5);
}
#[test] fn append_empty_def_is_noop() { /* ground_y oförändrad överallt */ }
// terrain_mesh.rs
#[test] fn chunks_cover_window_far_past_old_terrain_end() {
    // app med profil och LevelClock.distance = 5000.0: efter en update finns bitar vars
    // start_x täcker [5000-TERRAIN_BEHIND, 5000+TERRAIN_AHEAD] utan luckor och inga utanför
}
#[test] fn streaming_keeps_existing_chunks_when_profile_appended() {
    // spawna, notera entity-id för bitar i fönstret, kör append + update: samma id finns kvar
}
#[test] fn rebuild_message_replaces_chunks() { /* TerrainRebuild → nya entity-id */ }
```

- [ ] **Step 2: Kör testerna och se dem fallera**

Run: `cargo test append_ chunks_cover streaming_keeps rebuild_message`
Expected: kompileringsfel eller FAIL, eftersom `append` och strömningen saknas.

- [ ] **Step 3: Implementera**

- `stream_terrain_chunks` körs varje bildruta. Den gör tre saker:
  - tar bort bitar som ligger helt utanför fönstret;
  - skapar saknade bitar, med `start_x` på multiplar av `CHUNK_WIDTH` från `TERRAIN_START`;
  - bygger om allt vid `TerrainRebuild`, eller när `TerrainProfile` läggs till.
- Ändringar av profilen bygger inte om något i sig.
- Grottbitar skapas när takets spann skär fönstret och tas bort när det lämnar fönstret. De hålls isär från markbitarna med en markör.
- Laddning och F5 i `level/mod.rs` skickar `TerrainRebuild`.
- Uppdatera modulens dokumentationskommentar.

- [ ] **Step 4: Kör hela sviten**

Run: `cargo test && cargo clippy --all-targets -- -D warnings`
Expected: alla tester gröna och 0 varningar.

---

### Task 3: Biomkarta och biomets påverkan på mark, damm, kulisser och djurliv

**Files:**
- Create: `src/level/biome.rs`
- Modify: `src/level/mod.rs` (mod, resurs), `src/level/data.rs` (`LevelData.biome`)
- Modify: `src/render/terrain_mesh.rs` (tint och dynhöjd per vertex), `src/render/ground_dust.rs`, `src/render/models.rs` (återanvändning av kulisser), `src/render/wildlife.rs` (svajrör och sandlöpare)

**Interfaces:**
- Produces:
  - `#[derive(Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)] pub enum Biome { #[default] Desert, Savanna }`, `LevelData.biome: Biome` (`#[serde(default)]`).
  - `#[derive(Resource, Default)] pub struct BiomeMap { boundaries: Vec<(f32, Biome)> }`, med:
    - `pub fn push(&mut self, start_x: f32, biome: Biome)`
    - `pub fn savanna_amount(&self, x: f32) -> f32`, som tonar mjukt (smoothstep) över `BIOME_BLEND_LEN = 160.0` från varje gräns och ger 0 före första savanngränsen.
  - Konstanter i `terrain_mesh.rs`:
    - `SAVANNA_TINT: Color = srgb(0.86, 0.80, 0.42)`, som multipliceras in i vertexfärgen;
    - `SAVANNA_DUNE_SCALE = 0.3`, så att dynamplituden blir `DUNE_AMPLITUDE * lerp(1, 0.3, s)`.

- [ ] **Step 1: Skriv tester som fallerar**

```rust
// biome.rs
#[test] fn savanna_amount_blends_after_boundary() {
    let mut m = BiomeMap::default(); m.push(1000.0, Biome::Savanna);
    assert_eq!(m.savanna_amount(999.0), 0.0);
    assert!((m.savanna_amount(1080.0) - 0.5).abs() < 1e-4);
    assert_eq!(m.savanna_amount(1160.0), 1.0);
    assert_eq!(BiomeMap::default().savanna_amount(5000.0), 0.0);
}
// terrain_mesh.rs
#[test] fn savanna_flattens_dunes_and_tints_ground() {
    // samma profil, med och utan BiomeMap{1000: Savanna}: bakre radens amplitud vid x=1300
    // ≤ 0.35 × ökenvärdet och vertexfärgen vid x=1300 ≈ SAVANNA_TINT; gameplay-raderna (|z|≤1) == ground_y
}
// ground_dust.rs
#[test] fn no_dust_over_savanna() { /* dust_amount × (1 - s): 0 när s = 1 */ }
// models.rs / wildlife.rs
#[test] fn desert_props_hide_when_recycled_into_savanna() {
    // en kulisspost som återanvänds till ett x med savanna_amount > 0.5 får Visibility::Hidden, annars Inherited
}
```

- [ ] **Step 2: Kör testerna och se dem fallera**

Run: `cargo test savanna_amount savanna_flattens no_dust_over desert_props_hide`
Expected: kompileringsfel, eftersom `biome` saknas.

- [ ] **Step 3: Implementera**

- `terrain_vertices` och vertexfärgerna läser `BiomeMap` (som argument eller tillval). Färgen multipliceras in i `cave_shading`.
- Svajrör och sandlöpare döljs över savannen på samma sätt som kulisserna. Glidarflockarna lämnas som de är.
- Sandstänk i `vfx.rs` (`near_ground`) skalas med `1 - s`.

- [ ] **Step 4: Kör hela sviten**

Run: `cargo test && cargo clippy --all-targets -- -D warnings`
Expected: alla tester gröna och 0 varningar.

---

### Task 4: Kampanjflödet – överlämning, End, checkpoints och meny

**Files:**
- Create: `src/level/campaign.rs`
- Modify: `src/boss/sandworm.rs:390-397` (`LevelComplete` i stället för `Victory`) och testet `boss_death_leads_to_victory`
- Modify: `src/level/mod.rs` (`End` → `LevelComplete`, plugin)
- Modify: `src/mechanics/lives.rs` (`reset_run`)

**Interfaces:**
- Consumes:
  - Task 1: `CurrentLevel`, `level_file_for`, `travelled`, `EventKind::End`.
  - Task 2: `TerrainProfile::append`, `TerrainRebuild`.
  - Task 3: `BiomeMap::push`, `LevelData.biome`.
- Produces:
  - `#[derive(Message)] pub struct LevelComplete;`.
  - `pub fn advance_campaign(world: &mut World)` (exklusiv, körs i Update medan Playing). Vid `LevelComplete`, om `next` finns:
    1. Ladda `level_file_for(next)`.
    2. `origin = clock.distance`.
    3. `terrain.append(&next.terrain, origin)`.
    4. `biome.push(origin + HANDOFF_LEAD, next.biome)`, om biomet skiljer sig.
    5. Sätt in den nya `LevelData`.
    6. Sätt `CurrentLevel { id, origin }`.
    7. Sätt `clock.t = prev_t = 0` (sträckan oförändrad).
    8. Sätt `CurrentSection(0)` och skicka `SectionChanged(0)`.
    9. Töm `PendingSpawns`.

    Spelare, wingmen, fiender, skott och effekter lämnas orörda. Utan `next`, eller om laddningen misslyckas (`error!`), blir det `AppState::Victory`.
  - Debugtangenten `F6` skickar `LevelComplete` (bara i debug-build, som F5).

- [ ] **Step 1: Skriv tester som fallerar**

```rust
// campaign.rs (riktiga desert.ron och savanna.ron; savanna.ron skapas minimalt här, fylls i Task 5)
#[test] fn desert_complete_hands_off_to_savanna() {
    // clock.distance = 1100, t = 260; skicka LevelComplete, kör en update:
    // LevelData.name == "Savanna", clock.t == 0, clock.distance == 1100, CurrentLevel.origin == 1100,
    // state är fortfarande Playing, Score och Lives oförändrade, ground_y kontinuerlig vid 1100
}
#[test] fn last_level_complete_shows_victory() { /* LevelData utan next → AppState::Victory */ }
#[test] fn end_event_completes_level() { /* tidslinje med End vid 1.0 → LevelComplete efter t passerar 1.0 */ }
#[test] fn continue_on_savanna_stays_on_savanna() {
    // efter överlämning, CurrentSection(0), kör continue_game: LevelData är fortfarande savannen,
    // clock.distance == origin + travelled(savanna, 0.0) == origin
}
#[test] fn menu_after_savanna_restarts_desert() {
    // efter överlämning, kör reset_run: LevelData.name == "Desert", CurrentLevel == default,
    // BiomeMap tom, clock.distance == 0, TerrainProfile == öknens från fil
}
// sandworm.rs – skrivs om
#[test] fn boss_death_completes_level() { /* maskens död → LevelComplete, inte Victory */ }
```

- [ ] **Step 2: Kör testerna och se dem fallera**

Run: `cargo test desert_complete last_level_complete end_event_completes continue_on_savanna menu_after_savanna boss_death_completes`
Expected: kompileringsfel, eftersom `campaign` och `LevelComplete` saknas.

- [ ] **Step 3: Implementera**

- `reset_run` gör så här när `CurrentLevel.id != FIRST_LEVEL`:
  1. Laddar om öknen.
  2. Sätter `TerrainProfile::from_def`.
  3. Skickar `TerrainRebuild`.
  4. Tömmer `BiomeMap`.
  5. Sätter `CurrentLevel::default()`.
  6. Kör `restart_from_section(0)` som i dag.

  Annars ändras ingenting, så att de befintliga testerna utan filer håller.
- Sätt `next: Some("savanna")` i `desert.ron`.

- [ ] **Step 4: Kör hela sviten**

Run: `cargo test && cargo clippy --all-targets -- -D warnings`
Expected: alla tester gröna och 0 varningar.

---

### Task 5: Nivåfilen `savanna.ron`

**Files:**
- Create/fill: `assets/levels/savanna.ron`
- Test: `src/level/campaign.rs` (eller `level/mod.rs`, i samma stil som öknens nivåtester)

**Interfaces:**
- Consumes: formatet från Task 1 och Task 3, och `HANDOFF_LEAD` från Task 2.
- Values:
  - `name: "Savanna"`, `biome: Savanna`, `scroll_speed: 5.4`, `speed_ramp: Some((from: 4.0, secs: 8.0))`, `next: None`.
  - **Mark:** platt på y = −5,0 från x = 0 till x = `HANDOFF_LEAD`. Därefter låga, mjuka kullar mellan −5,6 och −4,4 med ungefär 100 enheters våglängd, fram till x ≈ 1600.
  - **Tak:** inga.
  - **Sektioner:**

    | Sektion | Start | Sol | Solfärg | Dimma |
    |---|---|---|---|---|
    | Plains | 0 | 30° | (1.0, 0.90, 0.72) | 0,004 |
    | Grassland | 25 | 38° | (1.0, 0.94, 0.80) | 0,003 |
    | Dusk | 55 | 18° | (1.0, 0.74, 0.50) | 0,005 |

    Ingen sektion har sandstorm.
  - **Vågor:** cirka 8 vågor av öknens drönare och gunships, med definitioner kopierade från `desert.ron`, mellan t = 12 och t = 60.
  - **Slut:** ett `End`-event vid t = 70.

- [ ] **Step 1: Skriv tester som fallerar**

```rust
#[test] fn savanna_parses_and_ends() { /* parse ok, biome Savanna, sista eventet är End, inga Boss-event */ }
#[test] fn savanna_starts_flat_for_handoff_lead() {
    // TerrainProfile::from_def(&savanna.terrain).ground_y(x) == ground_y(0) för x i 0..=HANDOFF_LEAD (steg 1)
}
#[test] fn savanna_is_open() { /* terrain.ceiling är tomt */ }
#[test] fn savanna_spawns_off_screen_and_in_bounds() { /* samma kontroll som öknens vågtester */ }
#[test] fn desert_links_to_savanna() { /* desert.next == Some("savanna") och level_file_for("savanna").exists() */ }
```

- [ ] **Step 2: Kör testerna och se dem fallera**

Run: `cargo test savanna_ desert_links`
Expected: FAIL mot den minimala filen från Task 4.

- [ ] **Step 3: Fyll i `savanna.ron` med värdena ovan**

- [ ] **Step 4: Kör hela sviten**

Run: `cargo test && cargo clippy --all-targets -- -D warnings`
Expected: alla tester gröna och 0 varningar.

---

### Task 6: Himmel och dimma för savannen, dokumentation och visuell kontroll

**Files:**
- Modify: `src/render/desert_sky.rs`, `src/render/desert_sky.wesl` (ny uniform `palette: Vec4`, där x = savannandelen vid kamerans x)
- Modify: `src/level/data.rs` (`SectionDef.fog_color: Option<[f32; 3]>`), `src/render/scene.rs:169-180` (`from_section` använder den)
- Modify: `README.md`, `assets/levels/savanna.ron` (dimfärg)

**Interfaces:**
- Consumes: `BiomeMap::savanna_amount`, `render_distance`.
- Produces: `fn sky_palette(savanna: f32) -> Vec4`.
- **Savannens himmel:**
  - klarare och blåare zenit, `srgb(0.32, 0.55, 0.86)`;
  - horisont `srgb(0.93, 0.86, 0.68)`;
  - glesare dammdis, med shaderns damm × (1 − 0,8·s);
  - molnen behålls.
- **Savannens dimfärg:** `(0.78, 0.80, 0.74)`.

- [ ] **Step 1: Skriv tester som fallerar**

```rust
#[test] fn sky_palette_carries_savanna_amount() { assert_eq!(sky_palette(0.4).x, 0.4); }
#[test] fn section_fog_color_overrides_default() {
    // SectionDef med fog_color Some([0.78,0.80,0.74]) → LightingState.fog_color den färgen; None → fog_color()
}
#[test] fn sky_follows_camera_biome() {
    // app med BiomeMap{1000: Savanna}, clock.distance 1300 → SkyMaterial.palette.x ≈ 1.0
}
```

- [ ] **Step 2: Kör testerna och se dem fallera**

Run: `cargo test sky_palette section_fog_color sky_follows_camera`
Expected: kompileringsfel.

- [ ] **Step 3: Implementera**

- Shadern blandar sin ökenpalett mot savannens med `palette.x`.
- Lägg till `fog_color` i savannens sektioner.
- README: beskriv kampanjen (öknen och sedan savannen), `next`, `End` och F6.

- [ ] **Step 4: Kör hela sviten och kontrollera visuellt**

- Run: `cargo test && cargo clippy --all-targets -- -D warnings`
  Expected: alla tester gröna och 0 varningar.
- Kontrollera i spelet:
  1. Kör en debug-build och tryck F6 under öknen.
  2. Ta skärmdumpar med skärmdumpsläget (`render/capture.rs`) vid överlämningen, cirka 10 s in och cirka 40 s in på savannen.

  Expected: marken är kontinuerlig utan hopp, gräston och flack mark syns från ungefär `HANDOFF_LEAD` framåt, himlen är klarare, inga ökenkulisser syns över savannen, och Victory visas efter t = 70.
