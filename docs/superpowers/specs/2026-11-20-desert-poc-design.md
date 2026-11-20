# SpaceShooter – Design för POC (Bana 1: Öken)

Datum: 2026-11-20

## Syfte och varför

Ett horisontellt sidscrollande shoot'em'up för Mac. Spelaren styr ett skepp, skjuter ner anfallande aliens, plockar powerups och möter en boss i slutet av banan. Känslan ska vara **klassisk** (klassiska shmups med vågor, kulmönster och boss) men med **moderna, nya grepp**.

POC:n är en enda spelbar bana, öknen. Den ska bevisa tre saker:
1. **Kul att spela**: kärnloopen med graze, parry och wingmen ska vara rolig i sig.
2. **Bra styrning**: skeppet ska vara exakt, responsivt och förutsägbart.
3. **Fin grafik**: nästan realistiska miljöer och skepp, där det ska kännas att man flyger över ett riktigt ökenlandskap.

Spelet ska senare få fler banor över olika landskap (djungel, savann, is m.m.), så POC:n ska byggas så att en ny bana blir mest nytt innehåll, inte ny kod.

## Mål

- En komplett bana på cirka 4–5 minuter, från start till boss, med meny, game over och vinstskärm.
- Kärnmekanikerna graze, parry, räddningsbara wingmen och powerups.
- 2.5D-presentation: 3D-värld med realistiskt ljus, där spelet styrs i 2D sett från sidan.
- Stabil bildfrekvens på Apple Silicon-Mac.

## Icke-mål (inte i POC:n)

- Fler banor än öknen.
- Windows-, Linux-, webb- eller mobilversion. Bevy gör det möjligt senare, men vi testar bara på macOS.
- Vapenfusion (moduler som kombineras) och musiksynkade fiendevågor. Båda diskuterades och sparas till senare.
- Online-funktioner, topplistor, sparfiler utöver ett lokalt high score, story eller mellansekvenser.
- Slutgiltig, köpt grafik. POC:n använder gratis CC0-material och platshållarmodeller (se Grafik).

## Anti-mål (då har POC:n misslyckats, även om allt tekniskt fungerar)

- **Seg eller flytande styrning.** Har skeppet tröghet eller input-fördröjning, eller känns träffytan orättvis, så har POC:n misslyckats.
- **Kulor som inte går att läsa mot den realistiska bakgrunden.** Det är den största risken med realistisk grafik. Spelobjekt och framför allt fiendekulor ska alltid synas tydligt.
- **Ojämn bildfrekvens** när det är mycket på skärmen.
- Grafik som ser ut som enkel programmerarkonst och inte bevisar att den realistiska riktningen fungerar.

## Begränsningar

- Språk: **Rust**. Motor: **Bevy**, senaste stabila version vid projektstart.
- Plattform: **macOS på Apple Silicon** (Metal via wgpu). Målmaskin: användarens **Mac Studio M5 Max** (40-kärnig GPU, 64 GB) med en bildskärm på 7680×3240. Det finns mycket prestanda för effekter, men den höga upplösningen gör att renderupplösningen bör kunna skalas (se Teknik).
- Inmatning: tangentbord och gamepad.
- Grafiken måste gå att byta ut. Skepp, fiender och miljöobjekt laddas från filer (glTF/GLB), så att köpta modeller kan ersätta platshållare utan kodändring.

## Alternativ som övervägdes

### Motor/ramverk
| Alternativ | Avvägning | Beslut |
|---|---|---|
| **GPUI** (användarens ursprungliga förslag) | Snabb GPU-rendering, men byggt för appar. Saknar ljud, gamepad, shaders och spelloop. | Avvisat |
| **Macroquad** | Snabbast till en prototyp, men blir rörigt när spelet växer, och 3D-stödet är begränsat | Avvisat |
| **Bevy** | En komplett motor med ECS, PBR-ljus, bloom, dimma, ljud och gamepad. Tar längre tid att lära sig. | **Valt av användaren** |

### Grafisk riktning
Användaren valde bort neon-vektor, pixelgrafik och pixel med modernt ljus till förmån för **nästan realistiska miljöer och skepp**.
| Alternativ | Avvägning | Beslut |
|---|---|---|
| **A. 2.5D (3D-värld, 2D-spel)** | Snyggast, med djup och dynamiskt ljus. Ett nytt landskap kräver mest nya texturer och modeller. Mer arbete och tyngre att köra. | **Valt av användaren** |
| B. Målade 2D-lager och sprites | Lättare att köra, men varje landskap och fiende kräver egna bilder, och ljuseffekterna blir sämre | Avvisat |

### Nya grepp
Förslagen var graze-energi, parry-puls, vapenfusion och musiksynk. Användaren valde **graze och parry** och lade själv till **wingmen**. Bland tre wingman-modeller valde användaren **C: räddade kamrater**.

## Spelupplägg

### Styrning (bra styrning är ett av tre mål)
- Rörelse med piltangenter/WASD eller vänster spak/D-pad. Skeppet rör sig **direkt**, utan acceleration eller tröghet, och stannar så fort man släpper.
- **Fokusläge:** håll en knapp för långsammare och mer exakt rörelse. Träffytan visas då som en lysande punkt. Det är en klassisk shmup-konvention och behövs för graze.
- **Skjuta:** håll ned för autoeld.
- **Parry:** en egen knapp (se nedan).
- **Träffytan är mycket mindre än skeppsmodellen**, så som genren brukar fungera. Skeppet lutar och krängar visuellt i rörelse, men det påverkar inte träffytan.
- Standardknappar:

| Funktion | Tangentbord | Gamepad |
|---|---|---|
| Rörelse | Piltangenter / WASD | Vänster spak, D-pad |
| Skjuta | Space / J | A / Kryss |
| Parry | K / Shift-höger | B / Ring eller RB |
| Fokus | Shift-vänster | LB eller LT |
| Paus | Esc | Start |

  *Byggarens beslut:* exakta tangenter får justeras. Ombindning ingår inte i POC:n.

  *Tillägg efter speltest:* Skeppet kan också styras med musen. När musen rörs följer skeppet pekaren, och vänster musknapp skjuter. Muspekaren döljs under spel och visas igen i meny/paus. Musstyrningen påverkar inte tangentbords- och gamepadspelare.

### Graze-energi
- När en fiendekula passerar nära spelarens träffyta utan att träffa räknas det som graze. Varje kula kan bara ge graze en gång.
- Graze laddar **graze-mätaren** (0–100 %) och höjer **poängmultiplikatorn**.
- Graze ska synas och höras direkt: gnistor vid skeppet och ett kort ljud. Det ska kännas belönande att flyga nära kulorna.

### Parry-puls
- Kostar en del av graze-mätaren. *Förslag:* 50 %, så att man kan ha två laddningar sparade.
- Utlöser en kort puls runt skeppet. Fiendekulor inom radien **studsas tillbaka som spelarens kulor** och skadar fiender.
- Kort odödlighet under pulsen, och en kort cooldown efteråt så att man inte kan spamma den.
- Bossens kulmönster ska vara gjorda så att parry är ett tydligt och belönande verktyg (se Boss).

### Wingmen: räddade kamrater
- I banan finns **två fångade piloter**, inuti speciella fångstskepp som är tydligt markerade.
- Skjuter man ner fångstskeppet frigörs piloten och ansluter till spelaren.
- Wingmen flyger i en **lös formation** runt spelaren. De följer med en liten fördröjning och rör sig levande, men de har inga egna mål eller egen navigation.
- Varje wingman har en **egen förmåga**. *Förslag:* den ena skjuter ett spridningsskott och den andra målsökande missiler.
- **Wingmen kan gå förlorade.** De har liten tålighet och skjuts ner om de träffas tillräckligt. En förlorad wingman kommer inte tillbaka under banan.
- **När spelaren gör en parry pulsar alla wingmen samtidigt** och studsar tillbaka kulor runt sig själva.
- Spelaren kan välja att flyga så att wingmen skyddas. Det ska vara ett medvetet val.

### Powerups
- Huvudvapnet har nivåerna **1–3**: kraftigare och bredare skott per nivå. Powerups släpps när en hel svärm är utslagen (samt från vissa tidslinjehändelser); enstaka fiender i en svärm droppar inget. *Ändrat efter speltest.*
- Andra powerups kan ge extra graze-energi och, sällan, ett extraliv.
- Den som dör tappar en vapennivå.

### Liv, poäng och svårighet
- **3 liv.** Efter en träff blir man kort odödlig och kulor nära skeppet tas bort.
- *Mitt beslut:* när man förlorar ett liv återuppstår man direkt på plats och banan fortsätter. Graze-mätaren nollställs, men wingmen som lever stannar kvar.
- *Mitt beslut:* vid game over kan man fortsätta från början av den sektion man dog i (checkpoint per sektion), men poängen nollställs. Det gör det snabbare att speltesta bossen.
- Poängen multipliceras av graze. Ett lokalt high score sparas.
- En svårighetsnivå i POC:n, kalibrerad till "utmanande men rättvis" för en van spelare.

## Bana 1: Öken (4–5 minuter)

Skeppet flyger åt höger och världen scrollar automatiskt förbi från höger till vänster, som i genren. Varje sektion lär ut eller prövar något:

1. **Inflygning:** lågt över dyner i gryningsljus. Enkla fiendevågor där man lär sig skjuta och röra sig.
2. **Ravin:** banan smalnar mellan klippväggar och kulmönstren blir tätare. Här lär man sig graze och parry, och mönstren är byggda för det.
3. **Konvoj:** markfordon på sanden och fiender i luften. Här finns **de två fångstskeppen med wingmen**.
4. **Sandstorm:** sikten minskar och fiender dyker upp ur dammet. Det ska visa att 3D-miljön och atmosfären tillför något till spelet, inte bara till utseendet.
5. **Boss** (se nedan).

Banan beskrivs som **data** (en tidslinje med fiendevågor, miljöhändelser och ljus- och vädervariation), inte hårdkodad, så att framtida banor mest är ny data.

**Svårighetskurva:** Approach är en mjuk introduktion med få, långsamma drönare. Därefter ökar svärmstorlek, antal samtidiga vågor och fiendevarianter: Ravine inför ambushers, Convoy inför tanks och de två fångstskeppen, Sandstorm använder elitsvärmar med snabbare projektiler. Bossen är klimax.

## Boss

*Mitt förslag (kan rättas):* en **mekanisk sandmask** av segment som bryter upp ur sanden. Den fungerar som ett riktmärke för grafiken, eftersom sand som sprutar, ett stort segmenterat objekt och ljus mot mässing och metall prövar hela renderingen.
- **2–3 faser** med tydliga visuella förändringar, till exempel pansar som faller av eller segment som exploderar.
- Varje fas har minst ett kulmönster som är **gjort för att parryas** (täta, långsamma kulvolymer), så att graze och parry blir avgörande.
- En livsmätare syns.
- Vinstsekvens med explosion, poängsummering och vinstskärm.

## Grafik och presentation

### Teknisk inriktning
- **2.5D:** all spellogik sker i ett 2D-plan. Kameran ser planet från sidan, med perspektiv för djupkänsla. Den följer banan och kan luta lätt i dramatiska ögonblick. Det får aldrig påverka hur lätt kulorna är att läsa.
- Bevys **PBR-rendering**: lågt stående solljus (gryning), skuggor, en himmel/HDRI, dis och dimma för djup, **bloom** för skott och explosioner.
- **Terräng:** sanddynerna genereras procedurellt i kod och scrollar under spelaren. Ravinens klippväggar och stenar är modeller eller genererade. Texturer för sand och sten är CC0-material från Poly Haven.
- **Atmosfär:** värmedallring, sand som blåser, sandstorm med tätare dimma och partiklar.

### Terräng i spelet
- **Marken är farlig:** flyger man ner i marken kraschar man och förlorar ett liv (användarens beslut).
- *Mitt beslut, som följer av det:* ravinens klippväggar är också solida, så ravinen gör spelytan trängre både uppifrån och nedifrån.
- Terrängens profil i spelplanet, alltså markens höjd och ravinens tak, är **en del av bandatan** och styr både kollisionen och den genererade 3D-terrängen, så att det man ser och det man kraschar i alltid stämmer överens exakt. Dyner bortom spelplanet (i djupet) är bara kuliss.
- Banans terräng ska vara utformad så att den känns rättvis: inga skarpa höjdändringar som inte går att se komma, och tillräckligt med utrymme för att graze ska fungera.

### Djup i spelet
- *Mitt beslut:* fiender kan flyga in från bakgrunden längs djupaxeln och markfordon kan köra i förgrunden eller bakgrunden. Det är en del av skådespelet, men **bara objekt i spelplanet kan skjuta, träffas eller kollidera**. Inflygningen från djupet ska vara tydligt telegraferad.
- *Mitt beslut:* sandstormens dimma får dölja miljön och fiender som ännu inte nått spelplanet. **Kulor, spelaren, wingmen och fiender i spelplanet påverkas aldrig av dimman.**

### Läsbarhet (anti-mål nr 2)
- Fiendekulor är **självlysande** i få, tydliga färger som inte förekommer i öknens palett (öknen går i varma toner, kulorna i kalla och starka färger).
- Olika fiender skjuter **olika projektiltyper** — runda orber, snabba dart, stora långsamma granater och målsökande missiler — så att hotet går att läsa på formen, inte bara på färgen. Alla håller sig inom den kalla magenta/cyan-paletten.
- Bakgrunden har lägre kontrast och mer dis ju längre bort den ligger. Spelplanet har alltid högst kontrast.
- Spelarens träffyta syns tydligt i fokusläget.

### Grafikens ursprung
- **Miljö:** procedurella dyner och CC0-material, himmel och HDRI från Poly Haven.
- **Skepp och fiender:** genomarbetade platshållarmodeller, enkla men med riktiga material och ljus. Skeppen ska läsas tydligt i silhuett. De laddas som glTF så att de kan ersättas med köpta realistiska modeller, t.ex. från Fab eller Sketchfab, utan kodändring.
- *Byggarens beslut:* hur platshållarna tas fram, om de byggs i kod, i Blender eller hämtas från CC0-paket.

### Ljud
- Ljudeffekter för skott, graze, parry, explosioner, träff och räddad wingman, samt bakgrundsmusik. CC0-källor (t.ex. Kenney, Freesound CC0) eller enkla genererade ljud.
- Ljudet räknas in i "kul att spela", eftersom graze och parry måste kännas i örat.

## Teknik (beslut och riktlinjer)

- **Fast tidssteg** för spellogik (rörelse, kollisioner, kulor), skilt från renderingen, så att styrningen är exakt oavsett bildfrekvens.
- **Mål för bildfrekvens:** stabila 60 fps som minimum, och helst skärmens uppdateringsfrekvens, på målmaskinen. Fönsterläge och helskärm, med en skalbar renderupplösning eftersom målskärmen är 7680×3240.
- Kollisioner i 2D (cirklar/kapslar) i spelplanet. Ingen fysikmotor behövs för spelet.
- Många samtidiga kulor (hundratals) utan att bildfrekvensen sjunker.
- Banor, fiendetyper, kulmönster och vapen beskrivs som data som kan justeras utan omkompilering, åtminstone i utvecklingsläge.
- Spelets tillstånd: meny → spel → paus → game over / vinst.

## Lämnat åt byggaren

- Exakt Bevy-version och val av hjälpbibliotek, t.ex. för input, partiklar och ljud.
- Projektstruktur, modulindelning och dataformat för banor (t.ex. RON).
- Exakta värden för balans: graze-radie, parry-kostnad och radie, cooldowns, fienders HP, vapenstyrka. Ska justeras genom speltest.
- Hur platshållarmodellerna tas fram.
- Exakt tangentlayout inom ramarna ovan.
- Menyns och HUD:ens utseende, men stilrent och i linje med den realistiska känslan.

## Framgångskriterier för POC:n

1. Användaren tycker att det är **kul** att spela banan från början till slut, och att graze, parry och wingmen tillför något.
2. Styrningen känns **direkt och exakt**, och dödsfallen känns rättvisa.
3. Grafiken bevisar att **den realistiska 2.5D-riktningen** fungerar och ser bra ut, samtidigt som kulorna förblir lätta att läsa.
4. Stabil bildfrekvens på användarens Mac.
