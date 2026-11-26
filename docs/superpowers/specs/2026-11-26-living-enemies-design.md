# Levande fiender – design

Del 2 av 3 i arbetet med att göra ökennivån mer levande. Del 1 (atmosfär) är klar och del 3 är främmande djur och växter.

## Avsikt

Fienderna är stela modeller som glider längs sina banor. De ska kännas som levande varelser och maskiner: kroppen svarar på rörelsen, delarna rör sig, skador syns och döden blir en kort händelse i stället för att fienden bara försvinner. Spelreglerna ändras inte.

## Mål

- **Kroppsspråk.** Alla flygande fiender lutar sig in i svängarna, nosar upp och ner efter banan och gungar lätt när de svävar.
- **Rörliga delar per fiende:**
  - **Drönaren** (skalbaggen): täckvingarna fladdrar och lyfts när den svänger, benen sprattlar och käkarna knäpper när den skjuter.
  - **Stridsvagnen** (vandraren): sex ben går i en gångcykel som följer farten, tornet och pipan riktas mot spelaren och pipan rekylerar vid skott.
  - **Gunshipen:** fenorna vibrerar, kanonerna rekylerar vid skott och det bakre skenet pulserar.
  - **Bäraren:** klorna öppnas och stängs långsamt, kupolen och ventilerna pulserar, och när den skjuter blixtrar ventilerna.
- **Motorsken.** Flygande fiender får ett motorsken och små flammor från sina befintliga lysdelar (till exempel `RearGlow`, `VentGlow`). Inga nya modeller krävs.
- **Skada syns.** Under 50 % hälsa ryker fienden, och under 25 % slår gnistor ur den, mer ju svårare skadan är. Den vita träffblinken finns kvar.
- **Död som händelse.** En fiende som dör spelar en kort kollaps på högst 0,4 s innan den exploderar: flygande fiender tumlar och dyker, stridsvagnen sjunker ihop på benen. Poäng, drops och kollisioner avgörs i samma ögonblick som i dag. Kollapsen är bara grafik.

## Icke-mål

- Inga ändringar i banor, eldgivning, hälsa, poäng eller träffytor.
- Sandmasken (bossen) ingår inte. Den har redan segmentrörelse och tas eventuellt i en egen omgång.
- Inga skelettanimationer gjorda i Blender (alternativ C).

## Anti-mål

- Rörelsen får inte göra fienderna svårare att träffa eller läsa. Modellen får inte svänga ut synligt utanför träffytan, och lutning och gungning hålls små.
- Kollapsen får inte se ut som att fienden lever vidare och kan skada dig. Den ska vara tydligt död.
- Bildfrekvensen får inte sjunka märkbart med många fiender på skärmen.

## Alternativ som övervägdes

- **A. Rörelse på hela modellen.** Billigast, men ben och torn står still.
- **B. Rörliga delar som styrs av koden.** Modellerna delas upp i namngivna delar i Blender och koden rör dem. Rörelsen reagerar på fart, skada och var spelaren är. **Användaren valde B.**
- **C. Skelettanimationer gjorda i Blender.** Mest levande på nära håll, men mest arbete, och animationerna reagerar inte på spelet.

## Design

### Modeller (Blender, `art/blender/enemies.blend`)

I dag exporteras varje fiende som en sammanslagen mesh (samlingarna `*_final`). De sammanslagna objekten fortsätter att skapas, men grupperade i namngivna delar som får egna noder i GLB-filen. Delarna placeras i en hierarki med ledpunkten (origo) där delen ska rotera:

- **`enemy_drone`:** `Body` (kropp, huvud, skal), `Elytron_L`, `Elytron_R`, `Mandible_L`, `Mandible_R`, `Leg_0` … `Leg_3` (lår, skenben och knä tillsammans, med led vid höften).
- **`ground_tank`:** `Body`, `Turret` (torn och glöd, med led vid tornfästet), `Barrel` (pipa, hylsa och mynning, barn till `Turret`, med led vid tornet), `Leg_L0` … `Leg_L2` och `Leg_R0` … `Leg_R2` (med led vid höften), `Mandible_L`, `Mandible_R`, `RearGlow`.
- **`enemy_gunship`:** `Body`, `Fin_Top`, `Fin_Bottom`, `Fin_L`, `Fin_R`, `Cannon_L`, `Cannon_R`, `RearGlow`.
- **`enemy_carrier`:** `Body` (skrov, plåtar och kupol), `Dome_Glow`, `Claw_0L` … `Claw_2R` (med led vid fästet), `Vent_Glow_0` … `Vent_Glow_2`.

Delarnas utseende ändras inte. Exporten sker som i dag till `assets/models/<namn>.glb`. Exportskriptet sparas i repot så att exporten kan göras om.

### Kod

- En ny modul `render/enemy_motion.rs` äger all fiendernas rörelse. Den hittar delarna efter nodnamn när modellens scen har laddats (samma mönster som `disable_scene_fog` i `models.rs`) och sparar dem i en komponent på fienden.
- **Kroppsspråk:** lutningen räknas ut från banans hastighet och acceleration (`PlanePos` prev/curr) och dämpas mjukt. Gungningen är en långsam sinusvåg med slumpad fas per fiende.
- **Delarnas rörelser** drivs av:
  - fiendens fart
  - tiden
  - spelarens position (tornet)
  - skott (`Enemy::shots` ökar → rekyl och käkknäpp)
  - hälsa (`Health`)

  Varje rörelse är en ren funktion av sina indata så att den går att testa.
- **Motorsken och skaderök:** effekterna från del 1 och befintlig `vfx` återanvänds, med beständiga emittrar som barn till fienden, på samma sätt som spelarens motorflamma.
- **Dödskollaps:**
  - När `EnemyKilled` kommer stannar spelentiteten som i dag.
  - En ren grafisk kopia av modellen spelar kollapsen och skapar sedan explosionen.
  - Kopian har ingen kollision, ingen `Hostile`-markör och syns inte i spellogiken.

### Inställningar

Vinklar, frekvenser och tider sätts som konstanter i `enemy_motion.rs`.

## Verifiering

- Enhetstester för de rena funktionerna:
  - Lutningen följer svängriktningen och har ett tak.
  - Gångcykeln står still vid fart 0.
  - Tornet pekar mot spelaren.
  - Rekylen återgår.
  - Rök och gnistor startar vid 50 % och 25 % hälsa.
  - Kollapsen tar slut inom 0,4 s och skapar explosionen.
- Ett test som visar att en död fiende avgör poäng och drops direkt och att kollapskopian saknar `Hostile` och `Collider`.
- Ett test som visar att modeller utan namngivna delar (till exempel platshållare) inte kraschar.
- Visuell kontroll med det automatiska skärmdumpsläget för varje fiendetyp, och användaren provspelar.

## Lämnas till den som bygger

- Exakta vinklar, frekvenser och färger, inom anti-målen.
- Hur exportskriptet organiseras.
