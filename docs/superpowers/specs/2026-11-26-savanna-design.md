# Savannen – design

Nästa nivå efter öknen. När sandmasken är besegrad flyger spelaren vidare utan avbrott, och öknen går över i en främmande savann. Arbetet delas i tre delar, på samma sätt som öknen gjordes levande:

1. **Flera nivåer och sömlös övergång.** En savann med bara mark och ljus.
2. **Savannens utseende och fridfulla djurliv.**
3. **Djurflockar som fiender och hjordledaren som boss.**

Varje del får en egen plan och blir spelbar för sig.

## Avsikt

Spelet har en enda nivå. Savannen ska bli en fortsättning på resan och inte en ny start. Den ska kännas **mer öppen och snabbare** än öknen, med **flockar av djur som fiender** och en boss som är **ledaren för en jättehjord**. Den ligger på samma främmande planet, så växter och djur är utomjordiska i samma stil som svajrören och glidarna.

## Mål

- **Sömlös övergång (användarens val, A).** När masken dör kommer ingen skärmväxling. Dynerna planar ut, sanden övergår i torrt främmande gräs, träd och klippor dyker upp långt bak, och himlen och ljuset blir varmare och klarare. Övergången tar några sekunder av flygning och sker medan spelaren har kontroll.
- **Öppet.** Inga grottor eller klipptak. Marken är låg och böljande, så himlen tar större plats.
- **Snabbare.** Scrollfarten är ungefär 30–40 % högre än öknens 4,0. Farten ökar mjukt under övergången. Tempot kommer från farten och från tätare vågor, inte från trängre utrymme.
- **Djurflockar som fiender:**
  - **Markhjordar** stormar fram över marken och skjuter eller stångar uppåt när spelaren flyger lågt.
  - **Flygande flockar** sveper in i formation och sprids när de träffas.
  - En flock består av många svaga djur och ibland en ledare som tål mer.
  - Öknens maskiner (drönare, gunships, stridsvagnar) finns kvar i mindre antal.
- **Fridfullt djurliv.** Som i öknen är inte allt levande fiender. Savannen har egna ofarliga växter och djur som reagerar på spelaren.
- **Boss: hjordledaren.** En jättelik ledare springer fram över savannen i spetsen för en hjord som aldrig tar slut. Bossen har tre faser:
  1. Hjorden stormar förbi och ledaren skjuter salvor över den.
  2. Efter en viss skada vrålar ledaren och kallar in flygande flockar.
  3. Ledaren rusar ut ur spelplanet mot kameran och dyker in igen, på samma sätt som masken dyker (användarens val). Ett varningsområde visar var den kommer in igen, och den går inte att träffa medan den är ute. Samtidigt blir hjorden tätare och vildare.

  Den ska kontrastera mot masken, som dyker upp på en plats.
- **Längd.** Ungefär som öknen: runt fyra minuter fram till bossen, i högre tempo.
- **Kampanjens flöde.** Övergången räknas som en checkpoint. Den som dör på savannen fortsätter där, inte från öknens början. Poäng, liv, vapennivå och wingmen följer med från öknen. Victory visas först när hjordledaren är död, och high score sparas då som i dag. Om man dör kommer Game Over och Continue som i dag.

## Icke-mål

- Inga ändringar i öknens innehåll, tempo eller svårighet. Det enda som ändras i öknen är att masken inte längre avslutar spelet.
- Ingen nivåväljare eller karta i menyn.
- Inga nya spelmekaniker för spelarens skepp, som nya vapen eller parry-varianter.
- Ingen musik eller nya ljudsystem utöver de ljudsignaler som nya fiender behöver.

## Anti-mål

- Övergången får inte se ut som ett laddningsögonblick. Det får inte bli något hack, ingen svart bild, inget hopp i marken och inga kulisser som plötsligt dyker upp i synfältet.
- Savannen får inte bli bara öknen med grön färg. Mark, siluett, himmel, djurliv och fiendebeteende ska skilja sig tydligt.
- Flockarna får inte bli kaos som inte går att läsa. Svaga djur ska kännas som en flock man kan klippa ner, och fiendernas skott ska fortfarande synas.
- Högre fart får inte göra marken orättvis. Den som flyger lågt ska hinna se kullar.
- Bildfrekvensen får inte sjunka märkbart med stora flockar.

## Begränsningar

- Bevy 0.20 och projektets befintliga mönster: nivådata i RON, tidslinje med sektioner och händelser, `PlanePos`, FixedUpdate 120 Hz och GameSet.
- Bara gratis tillgångar. Modeller byggs med skript i Blender (headless, som `build_alien_life.py`), med namngivna delar så att koden kan röra dem. Texturer från Poly Haven (CC0). Allt förs in i `assets/CREDITS.md`.
- `art/blender/enemies.blend` sparas aldrig.
- Öknens befintliga tester ska fortsätta gå igenom. Undantaget är `boss_death_leads_to_victory` i `boss/sandworm.rs`, som skrivs om så att den förväntar sig överlämning till savannen. Ett nytt test behåller kravet att Victory kommer på en nivå utan `next`. *(Min bedömning.)*
- **Prestanda:** minst 60 bilder/s i en release-build på användarens Mac med de största flockarna och bossens hjord på skärmen. Det sätter ett tak på antalet djur. *(Min bedömning.)*

## Alternativ som övervägdes

Nivån styrs av en klocka. Sektioner och vågor ligger på fasta tider från start, men bosstriden pågår olika länge. Savannens tidslinje kan därför inte fortsätta på fasta tider efter masken.

- **A. Allt i en lång nivåfil.** Savannen läggs efter bossen i `desert.ron`, och klockan måste vänta under bosstriden. Det kräver minst nytt, men filen blir mycket lång och fler nivåer hamnar i samma fil.
- **B. Länkade nivåfiler.** `savanna.ron` blir en egen fil och `desert.ron` pekar vidare med `next: "savanna"`. När masken dör startar savannens klocka från 0 medan scrollningen fortsätter oavbrutet. **Användaren valde B.** Varje nivå kan justeras och provspelas för sig, och nästa nivå kopplas på på samma sätt.
- *Övervägt och förkastat:* kort mellanspel med ny nivå (användaren valde sömlöst) och att rendera båda världarna samtidigt och tona mellan dem (för dyrt).

## Design

### Del 1 – Flera nivåer och sömlös övergång

**Nivådata.**
- `LevelData` får ett valfritt fält `next` med nästa nivås id.
- Sektionerna får ett biom att tona mot, `biome: Desert | Savanna`, och hur långt övergången har kommit.
- `savanna.ron` har egen tidslinje, terräng, fiender och boss.
- Nivåfilen pekas inte längre ut av en hårdkodad konstant (`LEVEL_PATH`). Kampanjen börjar i öknen och följer `next`.
- F5 laddar om den nivå man befinner sig i.

**Överlämning.**
- En nivå tar slut när bossen dör eller när tidslinjen når en ny händelse, `End`. Då går spelet vidare till nästa nivå, om det finns en. Annars kommer Victory. I dag gäller det bara `AppState::Victory` i `boss/sandworm.rs`. Med `End` kan en nivå sluta utan boss, och det blir en del av nivåformatet med egna tester. Savannen i del 1 slutar så, och del 3 byter ut det mot hjordledaren. *(Min bedömning.)*
- Klockan för den nya nivån startar på 0.
- Scrollsträckan fortsätter, och nivåns koordinater får en startpunkt på det avstånd där överlämningen skedde. Det finns i dag ett antagande om att `distance = start * scroll_speed`, och det måste hanteras.
- Farten tonar från den gamla nivåns till den nya.
- Det som redan finns på skärmen får leva klart: spelare, wingmen, kvarvarande skott och effekter.

**Terräng.**
- Mitt förslag: den nya nivåns mark börjar på samma höjd som den gamla slutade på, så att inget hopp syns.
- Den gamla terrängen och kulisserna bakom skeppet får rulla ut ur bild i stället för att försvinna.

**Biom-tonen.** En gemensam blandning från 0 till 1 mellan öken och savann styr:
- markens material (sand → gräsmark), dynernas höjd (som planar ut) och fältet längre bak;
- himlens färger och moln, solen och dimman;
- vilka kulisser och vilket djurliv som skapas framåt, så att öknens ting fasas ut och savannens fasas in utanför bild.

Sandstorm och sanddamm finns bara i öknen. Savannen kan i stället få gräs och pollen som yr.

**Checkpoints och fortsättning.**
- Varje nivå har sina sektioner.
- `CurrentSection` måste ange både nivå och sektion, så att Continue och omstart vid död hamnar rätt, till exempel på savannens första sektion.
- Menyn (`reset_run`) startar alltid i öknens början.
- Poäng, liv och övrigt följer med vid överlämningen och nollställs bara som i dag.

**Del 1 är klar när** man kan flyga från öknens början och förbi masken in i en savann med låg böljande gräsmark och ändrat ljus och himmel, men ännu utan egna kulisser eller fiender. Övergången ska ske utan hack, Continue på savannen ska fungera, och Victory ska komma när savannen tar slut.

### Del 2 – Savannens utseende och fridfulla djurliv

- **Mark:** gräsmark med låga, mjuka kullar och texturer från Poly Haven (CC0). Gräsmattan längre bak får gärna gräs som vajar i vinden.
- **Kulisser:** främmande träd (paraplyformade, svampliknande eller liknande), stenblock och termitstackar eller motsvarande. De placeras på samma sätt som `scenery_layout` med återanvändning, men per biom.
- **Himmel:** ökenhimlens shader återanvänds med savannens färger och moln. Det kan bli en mer generell himmel som tar emot ett biom i stället för en ny shader.
- **Fridfullt djurliv:** samma mönster som `wildlife.rs`. Till exempel betande hjordar långt bak som springer vid explosioner, och fåglar som lyfter. Allt är utomjordiskt och byggs i Blender med namngivna delar.

**Del 2 är klar när** savannen ser levande och tydligt annorlunda ut än öknen och skärmdumpar bekräftar det.

### Del 3 – Djurflockar som fiender och hjordledaren

- **Nya fiender:** minst en markhjord och en flygande flock, båda med en starkare ledare. De följer fiendesystemet från del 2 i öknen: nivådata i RON, `enemy_motion` med namngivna delar, skada som syns och dödskollaps.
- **Flockbeteende:** flocken rör sig som en grupp med små individuella avvikelser. När ledaren dör sprids flocken eller blir vild (byggarens val, bara det läses tydligt).
- **Hjordledaren:** en ny boss i `boss/` med de tre faserna ovan. Den är rejält större än vanliga fiender och har en tydlig träffyta. Hjorden runt den består av vanliga fiender som bossen skapar.
- **Tidslinje:** cirka fyra minuter med sektioner som bygger upp från glesa flockar till täta stormningar och sedan bossen.

**Del 3 är klar när** savannen går att spela igenom till Victory, och flockarna och bossen är provspelade av användaren.

## Verifiering

- Enhetstester för de rena funktionerna: biom-tonen, fartövergången, nivåkoordinaterna efter överlämningen, checkpointens nivå och sektion samt flockrörelsen.
- Ett test där bossen dör i öknen. Då ska savannen laddas, klockan börja på 0, sträckan fortsätta och Victory inte visas.
- Ett test där savannens boss dör. Då ska Victory visas och high score sparas.
- Ett test där spelaren dör på savannen och väljer Continue. Då ska spelet fortsätta på savannen.
- Savannens nivåfil ska läsas in, och vågorna ska skapas utanför bild och inte ovanpå varandra, med samma kontroller som öknen har.
- Visuell kontroll med det automatiska skärmdumpsläget, och användaren provspelar varje del.

## Lämnas till den som bygger

- Exakta farter, färger, tider och antal, inom målen och anti-målen.
- Namn och form på de främmande arterna och bossen.
- Hur himmel och mark generaliseras för flera biom.
- Hur länge övergången tar och exakt var den börjar och slutar.
