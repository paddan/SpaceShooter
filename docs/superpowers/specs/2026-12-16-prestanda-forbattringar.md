# Föreslagna förbättringar: minne, CPU och GPU

Datum: 2026-12-16 (reviderad samma dag efter verifiering mot koden)
Utgångspunkt: statisk kodgranskning (fynd 1–12), därefter kontrollerad mot koden. Förslag som redan var gjorda eller gav försumbar vinst är flyttade till [Strukna förslag](#strukna-förslag). Inga körmätningar är gjorda; VRAM-siffror är teoretiska uppskattningar för okomprimerad RGBA8.

Prioritet: **P0** = störst effekt, låg risk · **P1** = tydlig effekt, kräver beslut · **P2** = mindre, gör efter mätning.

## Steg 0: Mät först

Inga siffror finns ännu. Ta en baslinje innan P0-arbetet så att varje åtgärd kan verifieras mot den.

- Bygg release med Bevys `trace_tracy` och spela in en runda på Desert och en på Savanna: frame-tid och systemtider för `follow_scenery`, `hide_props_by_biome`, `sway_tall_grass`, `move_grazers`, `move_birds`, `animate_parts` och transformpropageringen.
- Lägg `FrameTimeDiagnosticsPlugin` och `EntityCountDiagnosticsPlugin` i `capture`-läget.
- Mät VRAM vid start med Xcode Metal-verktygen eller RenderDoc.
- Spara baslinjen i detta dokument.

### Baslinje (2026-12-16)

Mätt med det befintliga `capture`-läget (release, `SPACESHOOTER_CAPTURE_FPS=1`, vsync av, ljud av via `SPACESHOOTER_MUTE=1`), 45 s nivåtid och de första 5 s borträknade. Värdena är `LogDiagnosticsPlugin`s sekundvisa frame-tider från en körning per nivå. Grafikinställningarna var de sparade.

```bash
SPACESHOOTER_MUTE=1 BEVY_ASSET_ROOT=$PWD SPACESHOOTER_CAPTURE=1 SPACESHOOTER_CAPTURE_FPS=1 SPACESHOOTER_CAPTURE_LEVEL=savanna SPACESHOOTER_CAPTURE_TIMES=45 ./target/release/space_shooter
```

| Nivå | Median | p90 | Max |
|---|---|---|---|
| Desert | 8,81 ms | 10,79 ms | 20,12 ms |
| Savanna | 9,11 ms | 9,46 ms | 14,90 ms |

`terrain_height` i release: 4,08 µs per anrop, alltså 18,2 ms för gräsets 4 472 anrop.

Systemtider och VRAM är inte mätta än. Medianen påverkades inte av CPU-åtgärderna i P0 #1 (se nedan), så frame-tiden styrs troligen av GPU:n. Ta en spårning med `trace_tracy` eller `trace_chrome` innan P0 #3 för att se var CPU-tiden går.

## P0

### 1. Cacha terrängbruset
**Status:** Klar 2026-12-16. `DUNE_NOISE` och `CAVE_NOISE` är nu `LazyLock`-statics i `terrain_mesh.rs`. `terrain_height` sjönk från 4,08 till 0,05 µs per anrop med identisk kontrollsumma, och gräsets 4 472 anrop från 18,2 till 0,21 ms. Frame-tiden efteråt (en körning per nivå):

| Nivå | Median | p90 | Max |
|---|---|---|---|
| Desert | 8,64 ms (8,81) | 9,17 ms (10,79) | 14,18 ms (20,12) |
| Savanna | 9,17 ms (9,11) | 9,38 ms (9,46) | 9,48 ms (14,90) |

Medianen ligger inom bruset. Toppen på Savanna sjönk, vilket stämmer med att spawnen inte längre kostar 18 ms, men det behöver bekräftas med fler körningar.

**Motivation:** `terrain_height` (`src/render/terrain_mesh.rs:101`) skapar en ny `Fbm::<Perlin>::new(TERRAIN_SEED)` (sex permutationstabeller) vid varje anrop. Den anropas:
- ~4 500 gånger när gräset spawnas (`spawn_tall_grass`);
- för alla props i `reground_props` (`src/render/models.rs:650`) när terrängen ändras vid nivåskarven, vilket ger ett hack mitt i spelet;
- per djur och frame i `move_grazers`, `move_birds` och `move_skitterers` (34 grazers och 40 fåglar på savannen).

Samma mönster finns i `terrain_vertices` (rad 139) och `cave_vertices` (rad 163, seed 19), där det sker en gång per chunk.

**Åtgärd:** Lägg bruset i `static`-variabler med `LazyLock<Fbm<Perlin>>` (en för `TERRAIN_SEED`, en för grottornas seed) och låt alla anrop låna dem. Beteendet ändras inte.

**Verifiering:**
- Befintliga terrängtester är gröna och höjderna bitidentiska.
- Spawn-tiden för gräset och hacket vid nivåskarven, före och efter.

### 2. Frys världen vid paus
**Status:** Klar 2026-12-16. `state::freeze_time` och `state::thaw_time` körs på `OnEnter`/`OnExit(Paused)`, och `playtest::finish` släpper inte längre tiden i `Paused`. Testerna `pausing_freezes_virtual_time_until_play_resumes`, `quitting_from_the_pause_unfreezes_time` och `a_session_leaves_the_pause_frozen` täcker det. Inte visuellt kontrollerat i spelet än.

**Motivation:** `Time<Virtual>` pausas aldrig i `Paused`. Djur, gräs, VFX, fiendeanimation och scenljus fortsätter röra sig under pausen. Det är en synlig bugg, inte bara onödigt arbete. `weather` och `desert_sky` gatar redan med `not(in_state(Paused))`, men övriga system gör det inte.

**Åtgärd:**
- `OnEnter(Paused)`: `Time<Virtual>::pause()`. `OnExit(Paused)`: `unpause()`.
- Samordna med playtest: `playtest::finish` (`src/playtest.rs:225–237`) anropar `unpause()` i alla states utom `Playing` och skulle häva pausen i mcp-läget. Låt playtest bara styra tiden i `Playing`, eller inför en gemensam pausorsak som båda läser.
- Kontrollera att pausoverlayn inte behöver virtuell tid. HUD-systemen kör bara i `Playing` och ljudet använder redan `Time<Real>`.

**Verifiering:**
- Ett test går till `Paused`, kör flera frames och bekräftar att `Time<Virtual>::elapsed` och transformerna för gräs och djur är oförändrade.
- Ett test bekräftar att playtestets `Resume` fortfarande fungerar.

### 3. Gräs bara där det behövs
**Motivation:** `spawn_tall_grass` (`src/render/tall_grass.rs:207`) kollar aldrig biom. Den lägger ut 4 472 patchar över hela `SCENERY_RECYCLE` (1 200 enheter), även på rena ökennivåer där alla är dolda. Varje frame skriver `follow_scenery` `Transform` för alla patchar, `hide_props_by_biome` går igenom dem och transformpropageringen räknar om dem.

Ritningen är inte problemet: patcharna delar fyra mesh-varianter och ett material, och Bevy batchar dem redan automatiskt. Kostnaden är CPU-arbete per entitet.

**Åtgärd:**
1. Strömma gräset per chunk med samma `window_indices`-logik som terrängen (`TERRAIN_BEHIND` + `TERRAIN_AHEAD` = 352 enheter), och spawna bara patchar där savann dominerar. Ökennivåer får då inget gräs alls och savannen ungefär en tredjedel av dagens antal.
2. Valfritt senare: flytta svajningen till vertex-shadern. Då kan gräset slås ihop till en mesh per chunk utan att svajningen försvinner.

**Verifiering:**
- Inga `TallGrass`-entiteter på Desert.
- På Savanna följer antalet streamfönstret och är inte konstant 4 472.
- Frame-tid på Savanna jämförd med baslinjen.

### 4. Komprimera texturer och ladda modeller per nivå
**Motivation:** Alla 42 `.glb` (78 inbäddade bilder: 58×2048², 20×1024²) laddas vid start av `ModelLibrary::new` (`src/render/models.rs:109`), liksom alla 7 terrängtexturer i 2K (`setup_terrain_materials`). Det blir uppskattningsvis ~1,0–1,3 GiB VRAM för modellerna och ~110–150 MiB för terrängen, beroende på mipmaps. Modellerna laddas redan med `RENDER_WORLD`, så ingen kopia ligger kvar i RAM.

**Åtgärd** (i denna ordning):
1. Konvertera texturerna till GPU-komprimerad KTX2 (BC7/ASTC via Basis Universal eller `toktx`) med förgenererade mipmaps. Det ger ungefär fyra gånger mindre VRAM oavsett laddningsstrategi och kräver Bevys `ktx2`- och `zstd`-features. Kontrollera först om Bevys glTF-laddare i 0.20 stöder `KHR_texture_basisu`. Om inte, extrahera texturerna till separata KTX2-filer.
2. Överväg 1K-texturer för små och avlägsna props.
3. Ladda modeller per nivå utifrån ett manifest som härleds ur nivådatan. Kampanjen flyger vidare in i nästa nivå utan laddningsskärm, så nästa nivås modeller måste förladdas i god tid före skarven. Föregående nivås handtag släpps först när skarven är passerad.
4. Terrängtexturer per biom har låg prioritet: sand och klippa används i alla nivåer, och bara grästexturen (~16–21 MiB) hör till savannen.

**Verifiering:**
- Uppmätt VRAM vid start på Desert och Savanna, före och efter.
- Ett inventeringsskript listar laddade bilder och deras dimensioner per nivå.
- Ingen pop-in vid nivåskarven (visuell kontroll i `capture`-läget).

## P1

### 5. Gata världssystem per state
**Motivation:** Render- och världssystemen (wildlife, tall grass, scen, VFX, `enemy_motion`) har bara `resource_exists`-villkor. `LevelData`, `TerrainProfile` och `LevelClock` finns kvar efter `Loading` (`src/level/mod.rs:87–91`), så villkoren är alltid sanna och systemen kör även i Menu, Paused, GameOver och Victory. Pausfixen (P0 #2) fryser rörelsen, men systemen kör fortfarande.

**Åtgärd:**
- Samla världssystemen i en `SystemSet` (t.ex. `WorldSim`) och gata den med `not(in_state(AppState::Paused))`.
- **Beslut krävs för Menu:** den levande 3D-världen syns bakom menyn (gradienten i `src/ui/menu.rs:171` är nästan genomskinlig till höger). Antingen får världen leva i Menu som i dag, eller så fryses den för mindre CPU-arbete i menyn. Förslag: låt den leva.
- **Beslut krävs för GameOver och Victory:** samma fråga, eftersom overlayerna visar världen bakom sig.
- Städa **inte** levelresurserna vid `OnExit(Playing)`. Menyns nivåval (`apply_chosen_level`) och GameOver→Continue behöver dem.

**Verifiering:** Ett test bekräftar att `WorldSim`-system inte kör i `Paused`, t.ex. med en räknare eller `Changed<Transform>` på gräs och djur.

## P2

### 6. Grottkristaller: färre ljus
**Motivation:** `hang_crystals` (`src/render/terrain_mesh.rs:246`) ger varje kristallkluster en egen `PointLight`, ungefär 35 i en `CaveChunk`. De 84 skärvorna delar mesh och material och batchas redan, så det är ljusen som kostar.

**Åtgärd:** Baka in skenet i emissiva material och behåll ett fåtal ljus, t.ex. vid grottmynningarna. Jämför visuellt med dagens utseende.

### 7. Krymp sandstormens partikelkapacitet
**Motivation:** Det finns fyra Hanabi-effekter med plats för 16 384 partiklar var (`src/render/vfx.rs:834`). Spawnern stängs redan av i lugnt väder (`update_sandstorm_strength`, `vfx.rs:1373`), så kostnaden är bara buffertarna, några MiB VRAM.

**Åtgärd:**
- Sätt kapaciteten per lager till `rate × lifetime` med marginal.
- Skriv inte till `spawner.settings` när värdet är oförändrat, så att change detection inte triggas varje frame.

### 8. Tidig retur i terrängstreamingen
**Motivation:** `stream_terrain_chunks` (`src/render/terrain_mesh.rs:542`) går igenom alla chunkar och anropar `ceiling_ranges()` två gånger (rad 572 och 601) varje frame. Allokeringarna i sig är försumbara.

**Åtgärd:** Returnera tidigt när fönstrets index är oförändrat och inget `TerrainRebuild`-meddelande har kommit, och beräkna `ceiling_ranges()` en gång.

**Verifiering:** Befintliga tester i `terrain_mesh.rs` är gröna.

### 9. Kollision: bara vid uppmätt behov
**Motivation:** `player_bullets_hit_hostiles` är O(kulor × (blockers + fiender)) i 120 Hz FixedUpdate. Med realistiska antal blir det några tusen billiga svepta tester per tick. `destroyed` i `player_bullets_hit_missiles` innehåller bara en handfull poster, så `Vec::contains` är snabbare än en `HashSet`, och loopen avbryts redan vid första träff (`src/combat/collision.rs:178`).

**Åtgärd:** Ingen nu. Om profileringen visar kollisionen i toppen: sortera kulor och mål på x (sweep-and-prune) och beräkna blockers en gång per tick.

**Verifiering:** Befintliga kollisionstester är gröna, och ett belastningstest (200 kulor × 100 fiender) visar linjär eller bättre skalning.

## Strukna förslag

- **HUD- och AI-allokeringar (tidigare #7):** `Text` skrivs redan bara när innehållet ändras (`src/ui/temp.rs:155` m.fl., `set_if_neq` i `fly` i `src/ui/ai.rs`). AI-tråden startas en gång per LLM-anrop, som tar sekunder, så trådstarten är försumbar.
- **Pool för HitFlash (del av tidigare #6):** `flash_on_damage` återanvänder redan en befintlig flash per mål. Den linjära sökningen går över ett fåtal aktiva flashar.
- **Sandstorm på begäran (del av tidigare #6):** spawnern stängs redan av i lugnt väder. Det som återstår är kapaciteten, se P2 #7.
- **Tint- och emissive-cacher (tidigare #9):** nycklarna kommer från nivådatans `TintDef`, en ändlig mängd, så cacherna kan inte växa obegränsat. Dokumentera antagandet i doc-kommentaren till `TintedMaterials`.
- **Mikrooptimeringar i animeringen (del av tidigare #5):** en förberäknad `Shin`-flagga och en `Local`-buffert för `blasts` sparar nästan inget, eftersom `collect()` på en tom iterator inte allokerar. Animerade riggdelar ändras faktiskt varje frame. Brusdelen av förslaget finns kvar i P0 #1.
- **Städa levelresurser vid `OnExit(Playing)` (del av tidigare #1):** menyns nivåval och Continue behöver dem, se P1 #5.

## Ordning och uppföljning

1. ~~Steg 0: baslinje~~ (frame-tid klar; systemtider och VRAM återstår).
2. ~~P0 #1 (brus) och P0 #2 (paus)~~ klara.
3. Spårning av systemtider, därefter P0 #3 (gräs).
4. Ny mätning, därefter P0 #4 (texturer) och P1 #5 (efter beslut om Menu, GameOver och Victory).
5. P2 efter behov enligt mätningen.

Regressionstester att lägga till:
- ~~Pausen fryser `Time<Virtual>`.~~ Finns.
- Inga `TallGrass`-entiteter på Desert.
- Antalet gräspatchar följer streamfönstret.
