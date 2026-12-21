# Vapenvariation – design

Datum: 2026-12-21. Konceptbilder (animerade, privat canvas):
https://claude.ai/artifact/P5i1UtxUUJCZBvRNu2734U

## Avsikt

Vapenuppgraderingarna och standardvapnen ser för lika ut och har för lika
karaktär. Målet är mer variation, fantasi och kreativitet: varje vapen ska
ha ett eget **verb** (vad det gör), en egen form och rörelse, en egen träff
och ett eget ljud. Då blir valet i hjulet ett taktiskt val, och en
uppgradering syns i stället för att bara ändra en siffra.

## Vad granskningen fann

1. Modulerna (TRIDENT, FAN, TWIN LANCE, CROSSFIRE, STORM) är skeppets egen
   projektil i andra vinklar: `fleet::emit` ger alla skott
   `ShotStyle::for_ship(ship)` och `player_volley` varierar bara vinkel,
   sidoförskjutning, storlek och skada. LV 6 blir en solfjäder av likadana
   streck. Åtta äldre stilar (`AmberTracer` … `CrimsonNeedle`) och
   `ShotStyle::for_volley` används bara av ett test.
2. Uppgraderingarna I och II (LV 3 och 5) är osynliga sifferbonusar: värme,
   skenfart, eldtakt i Focus, skada och styrning (`Ship::guns`).
3. Alla vapen delar ett ljud (`SoundCue::Shot`) och samma träff (vit
   `HitFlash`). Ingen mynningsblixt per vapen.
4. Varje skott träffar ett mål och försvinner
   (`player_bullets_hit_hostiles`). Inget skott studsar, kedjar, växer, går
   igenom eller lämnar något efter sig. Spelarskott ignorerar terrängen.
5. Wingmännen skjuter generiska bärnstensstreck (`BulletKind::Player`).
   Seekers är en pil med streck. Heavy Rounds syns bara som 20 % större skott.
6. Fiendesidan har nio projektilformer och raketer med kropp och fenor;
   spelarens arsenal är fattigare än fiendens.

Rotorsak: bara fyra axlar varieras (vinkel, färg, storlek, skada). Oanvända
axlar är verb, rörelse, rytm, livslängd, ljud och träff.

## Mål

- Fem nya moduler med egna verb, former och ljud, på samma platser i
  systemet: LV 2–6, tio par, hjulet.
- Fem primärvapen med eget verb, där I och II är synliga förändringar.
- Seekers, wingmen, Overdrive och Heavy Rounds får egna uttryck.
- Varje vapen är bäst någonstans och inget är bäst överallt.
- Spelarens skott går fortfarande lätt att skilja från fiendens hot.

## Icke-mål

- Inget nytt progressionssystem: LV 1–6, paren, värme, vapenpaket,
  Overdrive och vapenstrippen vid ny bana är oförändrade.
- Fiendens skott ändras inte; SINGULARITY påverkar inte fiendeskott.
- Inga nya perks, skepp eller pickups.
- Inga nya crates och ingen ny grafik- eller ljudmotor.

## Anti-mål (misslyckat även om det fungerar)

- Spelarens eld döljer fiendens kulor eller blir ljusare än dem.
- Ett vapen är bäst i alla lägen, så att valet försvinner.
- Bildtiden på LV 6 ökar mer än 1,0 ms mot baslinjen.
- AI-piloterna kan inte längre välja vapen (namn och prompt måste följa med).

## Begränsningar

- Rust, Bevy 0.20.1, bevy_hanabi 0.20, leafwing; inga nya crates.
- Läsbarhetsreglerna i `render/projectiles.rs` gäller alla spelarstilar:
  blått leder aldrig (`c.blue < c.red.max(c.green)`), kärnan är svagare än
  den svagaste fiendekärnan, synlig halvbredd ≤ träffradien. Kravet på
  avlång form (≥ 2:1) gäller alla utom de runda stilarna `StarDisc`,
  `BloomSeed` och `WellCore`, som syns genom sin rörelse.
- Delade handtag per stil; inga assets per skott.
- Ljud syntetiseras ur oscillatorer och filtrerat brus som de befintliga,
  OGG Vorbis 44,1 kHz stereo i Git LFS, krediteras i `assets/CREDITS.md`.
- AI-pilotens systemprompt under 420 ord.
- LV 6 inom +1,0 ms median bildtid mot baslinjen 8,64 ms (Desert, spec
  2026-12-16).
- Tester och spelkörningar med `SPACESHOOTER_MUTE=1`.

## Angreppssätt

- **A. Ny skrud.** Nya meshar, färger och ljud per modul, samma beteende.
  Billigast, men vapnen förblir streck i vinklar: samma karaktär.
- **B. Nya verb i befintlig ram (valt).** Nivåer, par, värme och hjul
  behålls; modulernas innehåll byts mot egna verb och utseenden,
  primärvapnen fördjupas och I/II blir synliga. Tar itu med rotorsaken utan
  att röra progression, pickups eller AI-gränssnittet mer än namnen.
- **C. Nytt vapensystem** med fria platser och kombinationer. Mest
  kreativt utrymme, men river progression, HUD, AI-prompt och balans.

B ger mest variation per ändrad rad och behåller allt spelaren redan lärt
sig om nivåer och par.

## Beslut som ändrar dagens spel

1. Modulerna får egna utseenden och slutar dela skeppets projektil (vänder
   beslutet i kommentaren överst i `combat/fleet.rs`).
2. Modulerna byter namn: TRIDENT → RICOCHET, FAN → ARC, TWIN LANCE →
   BLOOM, CROSSFIRE → SINGULARITY, STORM → AURORA. Laddningsnamnen
   (`"A + B"`), HUD och AI-prompten följer med.
3. En modul skjuter i egen takt inom salvorna, inte nödvändigtvis varje
   salva.
4. Sifferbonusarna för I/II ersätts av synliga mekaniker. Fälten i `Guns`
   blir kvar som balansrattar; deras standardvärden står nedan.
5. Primärvapnens namn behålls. De äldre oanvända stilarna och
   `for_volley` tas bort.

## Arsenalen

Enheter: spelenheter (fältet är 18 högt, `PLAY_HALF_H = 9`) och sekunder.
Värdena är startvärden; balansbänken får flytta dem högst ±30 %, större
ändringar stäms av.

### Gemensamma regler

- `WeaponClock.volleys` räknar salvor; primärvapnet skjuter varje salva. En
  modul med takt `n` på plats `slot` (0 för parets första, 1 för andra)
  skjuter när `(volleys + slot) % n == 0`, så två moduler med samma takt
  alternerar.
- Skada följer dagens väg: dödande träff ger `EnemyKilled`, poäng och drops;
  `ScriptedDeath` sköter sin egen död; `Invulnerable` stoppar skottet utan
  skada.
- Ett skott träffar aldrig samma mål två gånger.
- Sekundära effekter (kedja, pop, vågtopp, korona, splitter, horisont,
  kollaps, stråle) når aldrig mål bakom en `ShotBlocker` eller utanför
  planet (`InPlane`).
- Brunnar, strålar och dragna fiender släpps när vapnet strippas (ny bana),
  när körningen tar slut (GameOver, Victory, titeln) och, för strålen, när
  elden släpps. Paus fryser allt och tystnar strålens ljud.

### Moduler

| LV | Namn | Takt | Verb | Skada | Form och färg | Ljud |
|---|---|---|---|---|---|---|
| 2 | RICOCHET | lätt, var 2:a salva | två skivor ±32°, 30 u/s, radie 0,16; studsar 3 gånger mot terräng och fältkant (y = ±9) genom att vända lodfarten, och mot fiendeskrov genom spegling kring kontaktnormalen | 1 per träff | roterande fyruddig stjärnskiva, brons (3.6, 2.2, 0.6) | metalliskt pling per studs |
| 3 | ARC | lätt, var 2:a salva | blixt rakt fram, 36 u/s, räckvidd 14 u; vid träff hoppar den till närmaste otraffade fiende inom 4,5 u, högst 3 hopp; hoppen syns 0,12 s | 2 första, 1 per hopp | fladdrande sicksack, lime till vitguld (2.4, 3.6, 1.2) | torrt knaster |
| 4 | BLOOM | tung, var 3:e salva | frö 10 u/s som på 1,0 s växer linjärt från radie 0,15 till 0,6 och från 2 till 8 skada; spricker vid första träff i en ring med radie 3 × aktuell radie | 2–8; ringen 2 på övriga | bubbla, fem kronblad, virvlande kärna, korall (3.8, 1.6, 0.9) | mjukt plopp |
| 5 | SINGULARITY | tung, en brunn åt gången | flyger 16 u/s i 0,5 s och står sedan 1,6 s; drar lätta fiender (inte `Boss`, `Scripted`, `ScriptedDeath`, och radie ≤ 0,7) inom 3,5 u mot sig med högst 4 u/s; horisonten 1,2 u ger 1 skada var 0,2 s; kollapsar med 4 skada inom 2,5 u, ring och lätt skakning | se verb | svart kärna, bärnstensring (3.6, 2.2, 0.5), partiklar som spiralerar in | lågt brum när den stannar (1,6 s), duns vid kollaps |
| 6 | AURORA | tung, kontinuerlig | stråle från nosen medan elden hålls och vapnet kan skjuta; 12 u lång, halvbredd 0,14; stannar vid första fiende, blockerare eller terräng | 2 per salva på första målet | böljande band grön → guld → vit, alfa ≤ 0,6 | fräsande ton som loopar medan strålen lever |

Dragna fiender flyttas med en förskjutning (`Displaced`) ovanpå sin bana,
inom fältet, som klingar av med 4 u/s när brunnen är borta.

### Primärvapen

| Skepp | Vapen | Bas | I (LV 3) | II (LV 5) | Behåller |
|---|---|---|---|---|---|
| Phoenix | SOLAR FLARE | två flamplymer (droppformad vitglödande nos och flamtungor, ingen pilform) flätas om varandra (amplitud 0,43, första korsning efter ~6 u, sedan var ~12 u) och lämnar avsmalnande glödsvansar som visar flätningen; träff tänder `Burning`: 1 skada var 0,5 s i 1,5 s, förnyas men staplas inte | återfödelse: en brinnande fiende som dör skickar en gnistfjäder (1 skada, tänder, styr 6 rad/s, räckvidd 12 u) mot närmaste fiende | korona: var 3:e salva flammar korsningen upp, radie 1,0, 1 skada och tänder | 20 % snabbare kylning |
| Peregrine | TWIN RAILS | nålar som växlar pipa, 50 u/s, går igenom ett mål och träffar nästa; ljudring vid mynningen, efterbild | går igenom två mål, +20 % fart | var 4:e skena bryter ljudvallen: +1 skada, går igenom allt, chockkon | 15 % snabbare flykt |
| Manta | TIDAL WAVE | två skumvita halvmånar på motsatta vågor (amplitud 0,88); där de korsas slår en vågtopp upp: radie 0,8, 1 skada | vågtopp radie 1,2 | i Focus pressas vågorna till en rak stråle: amplitud 0,2, +25 % fart | 25 % mer graze-laddning |
| Valkyrie | HEAVY SLUG | glödhet granat med kopparband, mynningsblixt och rök; 2 skada; dödar den målet fortsätter överskottet, med radie × 0,75 | 3 skada och splitter: 3 fragment ±0,45 rad, 1 skada, räckvidd 2,5 u, aldrig mot det träffade målet | 4 skada; lätta fiender knuffas 0,4 u; mikroskakning | 10 % långsammare flykt |
| Dragonfly | FIREFLIES | insekter med fladdrande vingar och pulserande ljus som sicksackar och styr mot mål (3 rad/s); träff märker målet `Lit` i 2 s och svärmen föredrar märkta mål | +1 skada mot märkta | varje eldfluga delar sig i två (±0,25 rad, skala 0,72) efter 0,35 s | 35 % större upplockningsradie |

`Guns` standardvärden efter ändringen: Phoenix värme per salva oförändrad
per tier (ingen −10/−20 %), Peregrine skenfart +20 % från I (ingen +40 %
vid II), Manta ingen extra eldtakt i Focus, Valkyrie skada 2/3/4 som i dag,
Dragonfly styrning 3 rad/s på alla tiers.

### Övrigt

- **SEEKERS:** mikromissil med elfenbenskropp, kopparfenor och varmt
  avgasspår (befintlig `missile_trail`); skjuts ut ±55° och svänger in.
  Skada oförändrad (1 + Heavy Rounds).
- **Wingmen:** Spread skjuter tre skott i skeppets primärstil i skala 0,7
  (bara utseende, ingen effekt). Missile använder Seeker-stilen (skada 3
  som i dag).
- **OVERDRIVE:** skott som avfyras under Overdrive får varmare kärna, som
  fortfarande är svagare än fiendens svagaste kärna, och en efterbild.
- **HEAVY ROUNDS:** varje spelarskott får en mörk volframspets med ljus
  kant (delat barn-mesh). Radien × 1,2 behålls.

## Ljud

Nya ljud, alla syntetiserade av `tools/make_sfx.py` (Python
standardbibliotek + ffmpeg): ett skottljud per skepp (`flare_shot`,
`rail_shot`, `wave_shot`, `slug_shot`, `firefly_shot`), `ricochet_ping`,
`arc_crackle`, `bloom_pop`, `well_hum`, `well_collapse` och loopen `beam_hum`.
`SoundCue::Shot` blir kvar för wingmen.

## Verifiering

- Enhetstester per mekanik, med namn i planen.
- Balansbänk (`src/combat/bench.rs`, `#[ignore]`, körs i release) i fem
  scenarier: DUEL (ett stort mål 12 u fram), SWARM (12 små mål i en klunga
  10–14 u fram), FAR (ett mål 24 u fram), FLANK (mål 6–7 u ovanför och under,
  8–10 u fram), SCATTER (10 små mål utspridda över 12 × 8 u). Nischer:
  RICOCHET → FLANK, ARC → SWARM, BLOOM → FAR, SINGULARITY → SCATTER,
  AURORA → DUEL. En moduls poäng i ett scenario är medelskadan för de fyra
  par den ingår i. Regler: varje modul bland de två bästa i sin nisch; ingen
  modul bäst i fler än två scenarier; varje pars DUEL-skada 0,6–1,5 ×
  medianen av paren; varje skepps LV 1 i DUEL 0,75–1,33 × skeppsmedianen.
- Läsbarhetstesterna täcker alla nya stilar, Overdrive-kärnorna och
  volframspetsen.
- Skärmbilder per modul och skepp med de nya capture-brytarna
  `SPACESHOOTER_CAPTURE_WEAPON` och `SPACESHOOTER_CAPTURE_LOADOUT`.
- Prestandamätning på LV 6 (SINGULARITY + AURORA) i Desert.

## Reservidéer (inte i denna omgång)

BURROWER (gräver längs marken), GLAIVE (bumerang som vänder),
BUCKSHOT (hagel på nära håll), SIPHON (träffar kyler vapnet), CALTROPS
(minor som ligger kvar i banan).

## Kvar åt byggaren

- Exakta meshformer, partikelinställningar och ljudsyntesparametrar inom
  beskrivningarna ovan.
- Hur träffeffekternas `Fx`-assets organiseras.
- Finjustering via bänken inom ±30 %.
