# Savannen del 2 – utseende och fridfullt djurliv – Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Savannen ska se levande och tydligt annorlunda ut än öknen:
- riktig gräsmark;
- främmande paraplyträd, kupstackar och gräsruggar som vajar;
- betande hjordar längre bak som flyr vid explosioner;
- fåglar som lyfter när skeppet flyger lågt.

**Architecture:**
- **Mark.** Terrängen får ett eget material: `StandardMaterial` utökas med en andra textur (`ExtendedMaterial`). Shadern blandar sand och gräs efter savannandelen, som lagras i vertexfärgens alfakanal. Den ersätter gräsens färgton från del 1.
- **Biom per kuliss och djur.** Varje kuliss och varje djur får en komponent med sitt biom, `PropBiome`. Den gemensamma synlighetsregeln visar öknens saker där marken är öken och savannens där marken är savann. Båda uppsättningarna återanvänds i samma 1200-enhetersband som i dag.
- **Modeller.** Nya modeller byggs av skriptet `art/blender/build_savanna_life.py`, i samma stil och med samma namnregler för delar som `build_alien_life.py`.

**Tech Stack:** Rust, Bevy 0.20 (`ExtendedMaterial`, WESL), Blender 4.x headless, Poly Haven CC0.

**Spec:** `docs/superpowers/specs/2026-11-26-savanna-design.md` (del 2)

## Global Constraints

- Bara gratis tillgångar.
  - **Gräsmarkstexturen** är Poly Havens *Grass Ground* av Charlotte Baglioni (CC0), i 2K jpg: diff 3,8 MB, nor_gl 6,0 MB och arm 3,9 MB. Den laddas ner till `assets/textures/savanna/` och förs in i `assets/CREDITS.md`.
  - **Allt annat** modelleras med skript i Blender (headless, `--factory-startup`).
- Modellkonventioner: nosen pekar längs −X, +Z är upp och +Y är vänster. Rörliga delar har sitt origo i leden och namn som `part_for_name` känner igen, eller nya namn som läggs till där.
- Savannen ska inte bara vara öknen med grön färg. Mark, siluett, djurliv och rörelse ska skilja sig tydligt.
- Inget får synligt dyka upp eller försvinna i bild. Synligheten följer biomkartan, och kartan ändras bara utanför bild.
- Minst 60 bilder/s i release-build. Allt tillsammans får ha högst cirka 250 nya entiteter med rörliga delar.
- Öknens utseende ändras inte.
- Commita inte. Användaren committar själv på `master` när hen ber om det.
- Testkommando för varje task: `cargo test` och sedan `cargo clippy --all-targets -- -D warnings`.

## Review Focus

1. **Gränsen mellan öken och savann:** ingen kuliss eller inget djur får vara synligt halvvägs i fel biom. Det ska finnas exakt ett gemensamt tröskelvärde på 0,5 (Task 2, `prop_visibility_by_biome`).
2. **Ny runda efter savannen:** savannens kulisser och djur ska vara dolda i öknen, och öknens ska synas igen (Task 2, `savanna_props_hidden_after_reset`).
3. **Hjordar som flyr:** de ska aldrig springa in i spelplanet (z = 0) eller ut ur sitt djupband (Task 5, `grazers_stay_in_their_depth_band`).
4. **Fåglar som lyfter:** en fågel som har flugit iväg ska komma tillbaka utanför bild och inte dyka upp synligt (Task 5, `birds_return_off_screen`).
5. **Terrängmaterialet utan biomkarta och i tester utan rendering:** inga krascher, och öknen ser ut exakt som förut med savannandelen 0 överallt (Task 1, `terrain_alpha_carries_savanna_amount`).

---

### Task 1: Gräsmark – texturer och blandshader för terrängen

**Files:**
- Download: `assets/textures/savanna/grass_ground_{diff,nor_gl,arm}_2k.jpg`
- Create: `src/render/terrain_blend.wesl`
- Modify: `src/render/terrain_mesh.rs` (`TerrainMaterials`, `ground_colors`, materialuppsättningen), `src/render/scene.rs` (`MaterialPlugin`), `assets/CREDITS.md`

**Interfaces:**
- Produces:
  - `pub type TerrainMaterial = ExtendedMaterial<StandardMaterial, TerrainBlend>`.
  - `#[derive(Asset, AsBindGroup, TypePath, Clone)] pub struct TerrainBlend`, med gräsets diffuse-, normal- och arm-textur och en `uv_scale`.
  - `TerrainMaterials.sand` blir `Handle<TerrainMaterial>`. `cliff` och `crystals` förblir `StandardMaterial`.
  - Vertexfärgen är `[r, g, b, savanna]`. RGB är grottskuggningen och alfa är savannandelen.
  - `SAVANNA_TINT` tas bort.

- [ ] **Step 1: Skriv tester som fallerar**

```rust
#[test] fn terrain_alpha_carries_savanna_amount() {
    // ground_colors med BiomeMap{1000: Savanna}: alfa ≈ 0 vid x < 1000, ≈ 1 vid x = 1300;
    // RGB är densamma som cave_shading, alltså 1.0 utanför grottan; med BiomeMap::empty() är alfa 0 överallt
}
```

- [ ] **Step 2: Kör testet och se det fallera.** `cargo test terrain_alpha` → FAIL, eftersom alfa i dag är 1 och RGB är tonad.

- [ ] **Step 3: Implementera**

- **Ladda ner texturerna.** Använd URL:erna från `https://api.polyhaven.com/files/grass_ground` (`2k`, `jpg`).
- **Shadern** följer Bevys mönster för extended material: `pbr_input_from_standard_material` med egen fragment.
  - Ytfärgen blir `mix(sand_diffuse, grass_diffuse, in.color.a)`, multiplicerad med `in.color.rgb`.
  - Normal och arm blandas på samma sätt.
  - Gräset samplas med samma UV.
- **Rendering i tester.** `TerrainMaterial` registreras bara när `RenderApp` finns, på samma sätt som `DesertSkyPlugin`. I tester utan rendering förblir handtaget standardvärdet, och strömningen hoppar över som i dag.

- [ ] **Step 4: Kör hela sviten och kontrollera med en skärmdump**

- Run: `cargo test && cargo clippy --all-targets -- -D warnings`
  Expected: alla tester gröna och 0 varningar.
- Ta en skärmdump i skärmdumpsläget med `SPACESHOOTER_CAPTURE_HANDOFF=20 SPACESHOOTER_CAPTURE_TIMES=10,45`.
  Expected: gräsmark med strån och jordfläckar vid t = 45, och öknen oförändrad vid t = 10.

---

### Task 2: Biom per kuliss och djur

**Files:**
- Modify: `src/render/models.rs` (`PropBiome`, `prop_visibility`, `hide_props_by_biome`), `src/render/wildlife.rs` (glidarna)

**Interfaces:**
- Produces:
  - `#[derive(Component, Clone, Copy, PartialEq, Eq, Debug, Default)] pub struct PropBiome(pub Biome)`. Saknas komponenten räknas kulissen som `Desert`.
  - `pub fn prop_visibility(biome: &BiomeMap, level_x: f32, home: Biome) -> Visibility`. Savannens saker syns där `savanna_amount > 0.5`, och öknens där andelen är `<= 0.5`.
  - **Glidarna** har inget `level_x` i nivån. De döljs när andelen under kameran är större än 0,5 (`sky`-regeln, samma tröskel).

- [ ] **Step 1: Skriv tester som fallerar**

```rust
#[test] fn prop_visibility_by_biome() {
    // map{1000: Savanna}: Desert vid 1040 Inherited, vid 1060 Hidden; Savanna vid 1040 Hidden, vid 1060 Inherited;
    // med tom karta är Savanna Hidden överallt
}
#[test] fn savanna_props_hidden_after_reset() {
    // app med hide_props_by_biome: en savannkuliss vid level_x 300 och BiomeMap{0: Savanna} är synlig;
    // efter att BiomeMap::default() sätts in och en update körs är den Hidden
}
#[test] fn desert_gliders_hide_over_savanna() { /* glider_visibility(map, camera_x) som ovan */ }
```

- [ ] **Step 2: Kör testerna och se dem fallera.** `cargo test prop_visibility_by_biome savanna_props_hidden desert_gliders_hide` → kompileringsfel.

- [ ] **Step 3: Implementera.** Det befintliga testet `desert_props_hide_when_recycled_into_savanna` uppdateras till den nya signaturen.

- [ ] **Step 4: Kör hela sviten.**
  Run: `cargo test && cargo clippy --all-targets -- -D warnings`
  Expected: alla tester gröna och 0 varningar.

---

### Task 3: Modeller för savannens liv (Blender-skript)

**Files:**
- Create: `art/blender/build_savanna_life.py`, `art/blender/savanna_life.blend`
- Create: `assets/models/{canopy_tree,hive_spire,grass_tuft,grazer,grass_bird}.glb`
- Modify: `src/render/models.rs` (`ALL_MODELS`, nu 36), `src/render/enemy_motion.rs` (`part_for_name`: `Neck`, `Head`, `Canopy`, `Blade_<n>`), `assets/CREDITS.md`

**Interfaces:**
- Produces: modeller och delnamn.

  | Modell | Utseende | Delar | Storlek |
  |---|---|---|---|
  | `canopy_tree` | Främmande paraplyträd: vriden, smal stam och en platt, något skålad krona i olivgrönt och rostrött. Under kronan hänger tre lysande frökapslar i bärnsten. | `Body` (stam), `Canopy` (led i stamtoppen), `Glow` (kapslarna, barn till `Canopy`) | cirka 9 hög och 8 bred |
  | `hive_spire` | Kupstack: hög, knölig och spiralvriden kägla i rödbrun lera med små runda hål som lyser svagt i turkos. | `Body`, `Glow` | cirka 6 hög |
  | `grass_tuft` | Gräsrugg: 7 avsmalnande strån i olivgult med violetta toppar. | `Blade_0` … `Blade_6`, med led vid roten | cirka 1,2 hög |
  | `grazer` | Betare: sexbent, långhalsad gräsätare med grå-ockra hud och ryggplåtar. | `Body`, `Neck` (led vid bogen), `Head` (barn till `Neck`), `Leg_L0` … `Leg_R2` | cirka 3 lång |
  | `grass_bird` | Gräsfågel: liten, kort kropp och två spetsiga vingar i turkos. | `Body`, `Wing_L`, `Wing_R` | cirka 0,6 spännvidd |

- [ ] **Step 1: Skriv tester som fallerar**

```rust
#[test] fn savanna_models_have_named_parts() {
    // läs varje GLB med serde_json (som enemy_motion:s nodnamnstest): canopy_tree har Body, Canopy, Glow;
    // grazer har Neck, Head och sex Leg_*; grass_tuft har Blade_0..Blade_6; grass_bird har Wing_L och Wing_R; hive_spire har Glow
}
#[test] fn part_names_for_savanna_life() {
    // part_for_name: "Neck" → Part::Neck, "Head" → Part::Head, "Canopy" → Part::Canopy, "Blade_3" → Part::Blade(3)
}
```

- [ ] **Step 2: Kör testerna och se dem fallera.** Fel, eftersom filerna och varianterna saknas.

- [ ] **Step 3: Skriv skriptet och kör det headless**

```bash
/Applications/Blender.app/Contents/MacOS/Blender -b --factory-startup --python art/blender/build_savanna_life.py
```

  - Lägg till de nya `Part`-varianterna och modellerna i `ALL_MODELS`.
  - Rendera en snabb förhandsbild per modell till scratchpad och titta på den.

- [ ] **Step 4: Kör hela sviten.**
  Run: `cargo test && cargo clippy --all-targets -- -D warnings`
  Expected: alla tester gröna och 0 varningar.

---

### Task 4: Savannens kulisser och gräs som vajar

**Files:**
- Modify: `src/render/models.rs` (`savanna_layout`, `spawn_scenery`), `src/render/wildlife.rs` (`sway_savanna`)

**Interfaces:**
- Consumes: `PropBiome` (Task 2) och modellerna (Task 3).
- Produces:
  - `pub fn savanna_layout() -> Vec<ScenerySpec>`, deterministisk:
    - **Paraplyträd:** cirka 14 på z −18 till −60, glest. Två grupper med 2–3 träd tillsammans.
    - **Kupstackar:** cirka 8 på z −10 till −45.
    - **Stenblock:** 6 av de befintliga `rock_*`-modellerna.
    - **Gräsruggar:** cirka 90 på z −1,5 till −14, i grupper om 3–6.
  - Allt får `PropBiome(Savanna)`.
  - `pub fn canopy_sway(t: f32, phase: f32, wind: f32) -> f32`, en liten vinkel: högst 0,06 rad i stiltje och 0,12 i vind.
  - `pub fn blade_bend(t: f32, phase: f32, index: u8, wind: f32) -> f32`: varje strå har sin egen fas.
  - Gräsruggar under ett lågt skepp böjs undan med samma regel som svajrören (`reed_push`).

- [ ] **Step 1: Skriv tester som fallerar**

```rust
#[test] fn savanna_layout_is_deterministic_and_sized() {
    // två anrop ger samma lista; antal per modell inom ±20 % av värdena ovan; alla z < -1; alla namn finns i ALL_MODELS
}
#[test] fn trees_do_not_overlap() { /* paraplyträd med |dz| < 6 har |dx| ≥ 7 */ }
#[test] fn canopy_sway_is_small_and_grows_with_wind() { /* |sway| ≤ 0.06 i stiltje och ≤ 0.12 i vind, max i vind > max i stiltje */ }
#[test] fn blades_do_not_move_in_lockstep() { /* blade_bend för index 0 och 3 skiljer sig vid samma t */ }
```

- [ ] **Step 2: Kör testerna och se dem fallera.** Kompileringsfel.

- [ ] **Step 3: Implementera**

- `spawn_scenery` skapar både öknens och savannens uppsättning.
- `sway_savanna` roterar `Canopy` och `Blade_*` utifrån `Storm.wind`, på samma sätt som svajrören.

- [ ] **Step 4: Kör hela sviten.**
  Run: `cargo test && cargo clippy --all-targets -- -D warnings`
  Expected: alla tester gröna och 0 varningar.

---

### Task 5: Betande hjordar och gräsfåglar

**Files:**
- Modify: `src/render/wildlife.rs` (`Wild::Grazer`, `Wild::Bird`, layout, system)

**Interfaces:**
- Consumes: `PropBiome` (Task 2) och `scatter_velocity`/`project_to_depth` (som finns i dag).
- Produces:
  - **Hjordar:** 5 hjordar med 4–7 betare var på z −16 till −40, utspridda över bandet.
    - De vandrar långsamt åt −x, med hastighet 0,6 i nivån. Halsen och huvudet sänks för att beta och lyfts igen med slumpad fas.
    - En explosion inom 18 enheter, projicerad till deras djup, får hela hjorden att springa bort i x-led med hastighet 7. Flykten varar i 2,5 s och tonar sedan av.
    - `pub fn grazer_flee(grazer: Vec2, blast: Vec2) -> f32` ger 0 eller ±1.
    - z hålls inom bandet [−42, −14].
  - **Fåglar:** flockar med 6–9 gräsfåglar som sitter i gräset på z −3 till −8.
    - De lyfter när skeppet är inom 6 enheter i x och lägre än 4 över marken (`pub fn bird_takeoff(bird_x, ground_y, ship) -> bool`).
    - De flyger iväg snett uppåt bakåt i 3 s och placeras sedan om på marken utanför bild till höger. I level_x betyder det mer än `distance + 40`.
  - Allt får `PropBiome(Savanna)` och följer återanvändningen via `SceneryProp`.

- [ ] **Step 1: Skriv tester som fallerar**

```rust
#[test] fn grazers_flee_from_near_blasts_only() { /* 10 enheter bort → ±1 bort från smällen; 25 bort → 0 */ }
#[test] fn grazers_stay_in_their_depth_band() { /* layout: alla z i [-42, -14] */ }
#[test] fn birds_take_off_from_a_low_close_ship() { /* nära och lågt → true; högt eller långt bort → false */ }
#[test] fn birds_return_off_screen() {
    // app: en fågel som har flugit klart får ett nytt level_x > distance + 40, sitter på marken och flyger inte
}
```

- [ ] **Step 2: Kör testerna och se dem fallera.** Kompileringsfel.

- [ ] **Step 3: Implementera**

- Gången använder `leg_swing`.
- Vingarna på fåglarna använder `wing_rotation`.
- Flykten läser `EnemyKilled` på samma sätt som glidarna.

- [ ] **Step 4: Kör hela sviten.**
  Run: `cargo test && cargo clippy --all-targets -- -D warnings`
  Expected: alla tester gröna och 0 varningar.

---

### Task 6: Visuell kontroll, prestanda och dokumentation

**Files:**
- Modify: `README.md`, `assets/CREDITS.md`, `src/level/mod.rs` (sidhuvudet, uppskjutet M8 från del 1)

- [ ] **Step 1: Ta skärmdumpar.** Använd skärmdumpsläget med `SPACESHOOTER_CAPTURE_HANDOFF=20` och tiderna `20,35,55`.
  Expected:
  - träd, kupstackar och gräs syns över savannen men inte över öknen;
  - hjordar syns långt bak;
  - inga ökenkulisser finns över savannen;
  - det finns ingen synlig söm.
- [ ] **Step 2: Mät prestanda.** Kör en release-build och läs bildfrekvensen i loggen under savannen, med `LogDiagnosticsPlugin` eller motsvarande tillfälligt.
  Expected: minst 60 bilder/s.
- [ ] **Step 3: Uppdatera dokumentationen.**
  - README: savannens liv.
  - CREDITS: texturen och modellerna.
  - Sidhuvudet i `level/mod.rs`: nivåer läses vid start, F5, överlämning och ny runda.
- [ ] **Step 4: Kör hela sviten.**
  Run: `cargo test && cargo clippy --all-targets -- -D warnings`
  Expected: alla tester gröna och 0 varningar.
