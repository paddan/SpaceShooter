# Levande atmosfär – genomförandeplan

> **För agenter som genomför planen:** OBLIGATORISK UNDERSKILL: använd superpowers:subagent-driven-development (rekommenderas) eller superpowers:executing-plans för att genomföra planen uppgift för uppgift. Stegen använder kryssrutor (`- [ ]`) för att hålla koll på vad som är klart.

**Mål:** Himlen lever, sandstormen ser ut som en storm med vindbyar och sand yr upp under allt som flyger lågt.

**Arkitektur:**
- En ny modul `render/weather.rs` äger stormens styrka och vindbyarna som resursen `Storm`.
- Himmelsshadern, dimman och sandstormens partikellager läser `Storm`.
- Sanden vid marken bor i en egen modul, `render/ground_dust.rs`. Där får entiteter med markören `KicksUpDust` en partikelkaskad vid terrängens markpunkt under sig.

**Teknik:** Bevy 0.20, bevy_hanabi 0.20, WESL-shader för himlen.

**Spec:** `docs/superpowers/specs/2026-11-25-atmosphere-design.md`

## Globala krav

- Inga spelregler, kollisioner eller svårigheter ändras.
- Ingen volymetrisk dimma och inga nya 3D-modeller.
- Kulor, fiender och spelarskeppet ska vara lika läsbara som i dag.
- Stabila 60 fps i 4K på Mac Studio, även under sandstormen.
- Gränsen för sand vid marken är 3 enheter (`GROUND_DUST_HEIGHT = 3.0`).
- Vindbyarna styr stormens styrka mellan 0,6 och 1,0.
- Dimtätheten blir aldrig lägre än vad sektionen anger.
- Headless-tester får inte krascha. Allt som kräver tillgångar ska degradera tyst, som resten av `vfx.rs`.
- Committa bara när användaren ber om det.

## Granskningsfokus

1. **Paus:** himlen och vindbyarna använder `Time` (virtuell tid), så att de fryser medan spelet är pausat. Test i uppgift 1.
2. **Övergång till och från sandstormen:** partikellagren och vindbyarnas effekt på dimman tonas in och ut med stormens styrka. De slås inte av och på tvärt. Test i uppgift 3.
3. **Grottan:** marken under grottan är grottgolvet. Nära taket blir det ingen sand. Test i uppgift 4.
4. **Spelaren är nere eller borta:** sanden vid marken kraschar inte och lämnar inga hängande effekter när entiteten försvinner. Test i uppgift 4.
5. **Läsbarhet över spelplanet:** det främre lagret är glest, med alfa högst 0,12, och mellanlagret håller sig utanför spelplanets mitt. Test i uppgift 3.

---

### Uppgift 1: Vindbyar och stormens styrka

**Filer:**
- Skapa: `src/render/weather.rs`
- Ändra: `src/render/mod.rs` (registrera modul och plugin), `src/render/scene.rs` (`advance_scene_lighting` multiplicerar dimtätheten med byarna)

**Gränssnitt:**
- Producerar:
  - `pub fn gust(t: f32) -> f32`: jämn, deterministisk, i intervallet [0,6, 1,0]. Summan av två eller tre sinusvågor med olika perioder (till exempel 3,7 s, 6,1 s och 11,3 s) skalas till intervallet.
  - `pub fn storm_intensity(fog_density: f32) -> f32`: samma formel som himlen använder i dag, `((d - 0.01) / 0.04).clamp(0, 1)`.
  - `#[derive(Resource, Default)] pub struct Storm { pub intensity: f32, pub gust: f32, pub wind: f32 }`, där `wind = intensity * gust`.
  - `pub fn gusty_fog_density(base: f32, intensity: f32, gust: f32) -> f32`, som returnerar `base * (1 + 0.6 * intensity * (gust - 0.6) / 0.4)` och aldrig mindre än `base`.
  - Systemet `update_storm` i `Update`, efter `advance_scene_lighting`. Det läser `SceneLighting::current().fog_density` och `Time`.
  - `pub struct WeatherPlugin`.

- [ ] **Steg 1: Skriv tester i `weather.rs`**
  - `gust_stays_in_range`: för t = 0..600 i steg om 0,05 gäller `0.6 <= gust(t) <= 1.0`.
  - `gust_is_smooth`: `|gust(t + 1/60) - gust(t)| < 0.02` för samma t.
  - `fog_never_drops_below_section`: `gusty_fog_density(0.035, i, g) >= 0.035` för i i {0; 0,5; 1} och g i {0,6; 0,8; 1,0}. Dessutom gäller `gusty_fog_density(0.035, 0.0, 1.0) == 0.035`.
  - `storm_pauses_with_virtual_time`: en app med `MinimalPlugins` och `WeatherPlugin` pausar `Time<Virtual>`, kör två uppdateringar och kontrollerar att `Storm::gust` inte ändras.
- [ ] **Steg 2:** `cargo test weather`. Förväntat resultat: kompileringsfel eller FAIL.
- [ ] **Steg 3:** Implementera funktionerna, resursen och pluginet. Byt `fog.falloff`-tätheten i `advance_scene_lighting` mot `gusty_fog_density(state.fog_density, storm.intensity, storm.gust)`, och läs `Option<Res<Storm>>` så att headless-läget fungerar.
- [ ] **Steg 4:** `cargo test`. Förväntat resultat: alla gröna.

### Uppgift 2: Himmel med vind och moln som förändras

**Filer:**
- Ändra: `src/render/desert_sky.rs`, `src/render/desert_sky.wesl`

**Gränssnitt:**
- Konsumerar: `Storm` från uppgift 1.
- Producerar: `fn sky_weather(sun_elevation_deg: f32, storm: &Storm) -> Vec4`. Den returnerar `(elevation, storm.intensity, storm.wind, 0)` och ersätter dagens inline-vektor i `update_sky`.

- [ ] **Steg 1:** Testet `sky_weather_carries_wind` kontrollerar att `sky_weather(20.0, &Storm { intensity: 0.5, gust: 0.8, wind: 0.4 }) == Vec4::new(20.0, 0.5, 0.4, 0.0)`.
- [ ] **Steg 2:** `cargo test sky_weather`. Förväntat resultat: FAIL.
- [ ] **Steg 3:** Implementera `sky_weather`. I shadern:
  - Låt molnen förändras i stället för att bara glida: blanda två brusfält med tidsförskjutna offset och vikten `0.5 + 0.5 * sin(t * 0.05)`.
  - Lägg till ett tredje, lägre och tätare lager som driver med `t * (0.25 + wind * 1.2)`.
  - Multiplicera alla molns driftfart med `1 + wind * 3`.
  - Mörkna himlen med upp till 45 % vid `dust * wind`.
  - Solskivan och dagens färgschema per solhöjd ska vara oförändrade.
- [ ] **Steg 4:** `cargo test`, därefter `SPACESHOOTER_CAPTURE=1 SPACESHOOTER_CAPTURE_TIMES=4,30,190 cargo run`. Granska de två första skärmdumparna (tagna med 26 s mellanrum): molnformerna ska ha både flyttat sig och ändrat form.

### Uppgift 3: Sandstorm i fyra lager med vindbyar

**Filer:**
- Ändra: `src/render/vfx.rs`
  - Ersätt `sandstorm_emitter` med `sandstorm_layers`.
  - Ersätt `sandstorm_effect` med `sandstorm_layer_effect(layer)`.
  - Spawna fyra effekter i `setup_vfx`.
  - Ändra `toggle_sandstorm`.
  - Uppdatera modulens dokumentation, eftersom det främre lagret nu ligger framför planet.

**Gränssnitt:**
- Konsumerar: `Storm` från uppgift 1.
- Producerar: `pub struct SandstormLayer { pub name: &'static str, pub min: Vec3, pub max: Vec3, pub velocity: Vec3, pub spread: Vec3, pub lifetime: f32, pub size: Vec3, pub color: Vec4, pub rate: f32 }` och `pub fn sandstorm_layers() -> [SandstormLayer; 4]` med lagren i ordningen:
  1. `"storm_front"`: z i [1,5; 8], snabba stråk (vx cirka −45), `color.w <= 0.12`.
  2. `"storm_mid"`: z i [−2,5; −1,5]. Spawnvolymen ligger ovanför y = 6 och under y = −6, så att spelplanets mitt hålls fri.
  3. `"storm_back"`: z i [−45; −20], stora tussar (storlek ≥ 3), långsamma.
  4. `"storm_ground"`: y i [−PLAY_HALF_H − 3; −PLAY_HALF_H + 1], z i [−30; 4], låga och långa slöjor.
- Varje effekt får egenskapen (`EffectProperties`) `strength`, som multipliceras in i alfa och hastighet. `update_sandstorm_strength` sätter den varje bildruta till `storm.intensity * storm.gust`. Spawnern är aktiv när `storm.intensity > 0.01`, och partiklarna tonas därför in och ut med stormen.

- [ ] **Steg 1: Skriv tester** som ersätter `sandstorm_particles_behind_plane`.
  - `front_layer_is_sparse`: lagret `storm_front` har `color.w <= 0.12`.
  - `mid_layer_keeps_the_playfield_clear`: lagret `storm_mid` har ingen spawnvolym med y i (−6, 6).
  - `only_the_front_layer_is_in_front`: alla lager utom `storm_front` och `storm_ground` har `max.z < -1.0`.
  - `no_layer_drifts_forward`: `velocity.z + spread.z <= 0` för alla lager.
  - `sandstorm_fades_with_intensity`: med `Storm { intensity: 0.0, .. }` är alla spawners med `SandstormParticles` inaktiva, och med 0,5 är de aktiva. Testet behöver ingen grafik, eftersom spawnerns flagga går att läsa.
- [ ] **Steg 2:** `cargo test sandstorm`. Förväntat resultat: FAIL.
- [ ] **Steg 3:** Implementera lagren, effekterna, egenskapen `strength` och `update_sandstorm_strength`, som ersätter dagens `toggle_sandstorm`. Färgerna är varma ökentoner som i dag (värden över 1,0 för det solbelysta dammet). Mittlagret och bakgrunden använder rök- eller puffsprites (`smoke_puff`), och stråken använder `spark`.
- [ ] **Steg 4:** `cargo test`, därefter `SPACESHOOTER_CAPTURE=1 SPACESHOOTER_CAPTURE_TIMES=185,195,205 cargo run --release`. Granska tre saker: stormen syns i flera djupled, fiendekulor och skepp är fullt läsbara, och skärmdumparna skiljer sig åt i täthet (vindbyar).

### Uppgift 4: Sand yr upp vid marken

**Filer:**
- Skapa: `src/render/ground_dust.rs`
- Ändra: `src/render/mod.rs`. Markören `KicksUpDust` sätts på:
  - spelaren, i `player.rs`, `spawn_player`
  - wingmen, i `mechanics/wingmen.rs`, `spawn_wingman`
  - fiender, i `enemies.rs` där fienden spawnas. Markfiender (`PathDef::Ground`) får `DustMode::Trail`.

**Gränssnitt:**
- Producerar:
  - `#[derive(Component, Clone, Copy)] pub struct KicksUpDust { pub mode: DustMode }` med `pub enum DustMode { Hover, Trail }`.
  - `pub const GROUND_DUST_HEIGHT: f32 = 3.0`.
  - `pub fn dust_amount(height_above_ground: f32, speed: f32) -> f32`. Den returnerar 0 när höjden är `>= GROUND_DUST_HEIGHT` eller negativ (under marken), och annars `(1 - h / GROUND_DUST_HEIGHT)^2 * (0.6 + 0.4 * (speed / 12).min(1))`.
  - Systemet `kick_up_dust`. Det räknar ut höjden över marken på nivåns x-läge (`clock.distance + pos.curr.x`) och skapar en kortlivad sandkaskad vid markpunkten `(pos.x, ground_y)`. Det sker med en takt som skalar med `dust_amount`, högst cirka 20 kaskader per sekund och entitet, med en strypning per entitet i komponenten eller en `Local<HashMap>`.
  - För `Trail` gäller en fast mängd på 0,7 bakom entiteten, oberoende av höjd.
  - En ny effekt, `ground_dust`, i `VfxAssets`: ökenfärgad sand som kastas uppåt och utåt, driver bakåt (−x) i scrollriktningen och sjunker.

- [ ] **Steg 1: Skriv tester i `ground_dust.rs`**
  - `no_dust_above_threshold`: `dust_amount(3.0, 10.0) == 0.0` och `dust_amount(5.0, 10.0) == 0.0`.
  - `more_dust_closer_to_the_ground`: `dust_amount(0.5, 5.0) > dust_amount(2.0, 5.0) > 0.0`.
  - `faster_means_more_dust`: `dust_amount(1.0, 12.0) > dust_amount(1.0, 0.0)`.
  - `no_dust_below_ground`: `dust_amount(-0.5, 5.0) == 0.0`.
  - `near_the_cave_roof_but_high_above_the_floor_gives_no_dust`: med en `TerrainProfile` från `desert.ron` vid grottans mitt (via `ceiling_ranges`), placera en entitet 0,5 under taket och kontrollera att `height_above_ground` är större än `GROUND_DUST_HEIGHT`, och därmed att `dust_amount == 0`.
  - `despawned_flyer_leaves_no_state`: en app med `KicksUpDust` på en entitet kör ett varv, despawnar entiteten, kör ett varv till och kraschar inte. Eventuell `Local`-tabell städas, vilket kontrolleras via en publik räknare eller genom att tabellen är tom.
- [ ] **Steg 2:** `cargo test ground_dust`. Förväntat resultat: FAIL.
- [ ] **Steg 3:** Implementera komponenten, funktionen, systemet och effekten, och sätt markören på spelare, wingmen och fiender.
- [ ] **Steg 4:** `cargo test`, därefter en skärmdumpskörning med `SPACESHOOTER_CAPTURE_TIMES=130,160`, där stridsvagnar kör och spelaren flyger nära marken. Kontrollera att sand syns under och bakom dem.

### Uppgift 5: Helhetskontroll

**Filer:**
- Ändra: `README.md`. Lägg till en mening under spelbeskrivningen om att himlen och sandstormen rör sig och att sand yr när man flyger lågt.

- [ ] **Steg 1:** `cargo test` och `cargo clippy --all-targets`. Förväntat resultat: alla gröna och 0 varningar.
- [ ] **Steg 2:** Kör `cargo run --release` med en FPS-logg (tillfälligt `FrameTimeDiagnosticsPlugin` och `LogDiagnosticsPlugin`) genom sandstormen, t = 175–225. Förväntat resultat: genomsnittlig bildtid ≤ 16,7 ms. Ta bort loggen efteråt.
- [ ] **Steg 3:** Användaren provspelar sandstormen och flyger lågt över marken.
