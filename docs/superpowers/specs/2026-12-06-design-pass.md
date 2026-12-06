# Designgenomgång – mer spännande vyer, uppgraderingar och fiender

Datum: 2026-12-06

## Vad genomgången hittade

- **Fienderna gör nästan samma sak.** Fem banor (rak, sinus, vävande, från djupet, mark) och fyra skottmönster. Alla flyger in från höger, skjuter och flyger ut. Inget hot tvingar spelaren att byta position på ett nytt sätt, förutom markdjuren som hoppar.
- **Savannen upprepar sig.** Tidslinjen växlar i stort sett mellan `flock_flyer` och `herd_runner` var tredje sekund i fyra minuter.
- **Uppgraderingarna är platta.** Vapennivå, graze-påfyllning och extraliv, och de kommer automatiskt. Spelaren väljer aldrig något, och två spelomgångar blir likadana.
- **Kameran står still.** Spelplanen ses rakt från sidan hela spelet. Den enda rörelsen är 1,5° lutning i sandstormen. 3D-världen syns därför nästan inte som 3D.

## Vad som ändrades

### 1. Nya fiendetaktiker (`src/tactics.rs`, `PathDef::Hold`)

Taktikerna är data i nivåfilen, så alla fiender kan använda dem.

- **`Hold`-bana:** fienden flyger in, parkerar vid `stop_x` med en lätt gungning och flyger sedan iväg. Banan används av torn och minfällare som ska stå kvar och pressa spelaren.
- **`dash`, störtdykare:** fienden darrar på stället (en tydlig varning som växer) och störtar sedan rakt mot där spelaren var. Den skadar vid kontakt och förstörs. Spelaren måste väja i sidled, vilket inget annat hot kräver.
- **`fuse`, minor:** skotten bromsar in, blinkar allt snabbare och spricker i en ring. Minorna är raketer och kan skjutas ner innan de spricker, så spelaren väljer mellan att desarmera dem och att undvika dem.
- **`split`, delning:** fienden släpper en kull mindre fiender när den dödas, men inte när den bara lämnar skärmen.
- **`scale`:** modellen kan skalas, så befintliga modeller räcker för nya roller.

Nya fiender (befintliga modeller, ny roll):

| Nivå | Fiende | Roll |
|---|---|---|
| Öken | `lancer` | störtdykare |
| Öken | `minelayer` | parkerar och lägger minor |
| Öken | `brood_pod` → `spore_mite` | markkapsel som spricker i en svärm |
| Öken | `sentinel` | minibosser i konvojen, en tät spiral gjord för parry |
| Savann | `hawk_diver` | störtdykande hök |
| Savann | `seed_matriarch` | fröminor från luften |
| Savann | `herd_mother` → `herd_runner_wild` | jättedjur som släpper vilda kalvar |

Savannens nio mest upprepade vågor är utbytta mot dessa.

### 2. Uppgraderingsportar (`src/mechanics/perks.rs`)

Händelsen `PerkGate` i tidslinjen skickar in tre sexkantiga märken, uppe, i mitten och nere, som driver långsammare än världen. Spelaren tar ett genom att flyga in i det, och då försvinner de andra. Valet görs alltså med skeppet, utan paus och utan att bryta den sömlösa flygningen. HUD:en visar vad varje märke ger medan porten syns.

| Perk | Effekt |
|---|---|
| COOLANT | vapnen värms 40 % långsammare |
| MAGNET | powerups dras till skeppet och tas från längre håll |
| OVERCHARGE | parry kostar 35 % i stället för 50 % |
| GRAZE AMP | graze fyller mätaren och multiplikatorn 50 % snabbare |
| PLATING | en sköld tar en träff och laddas om på 20 s |
| SEEKERS | var fjärde salva skickar två målsökande missiler |
| HEAVY ROUNDS | +1 skada per skott |
| REPAIR / ARSENAL / SURGE | direktval (+1 liv, +1 vapennivå, full graze) när de bestående perkerna tar slut |

Erbjudandet blandas per spelomgång och per port, så två omgångar blir olika. Perkerna följer med över nivåövergången och nollställs vid ny omgång. Portarna placeras inom den trängsta luckan mellan mark och ravintak som märkena kommer att passera.

Portar: öknen vid 53,5 s, 113 s och 171,5 s. Savannen vid 2,5 s (som belöning för masken), 98 s och 157 s.

### 3. Kamerainramning (`Framing`, `CameraFraming` i `render/scene.rs`)

- Varje sektion kan ange `camera: Some((pitch_deg, yaw_deg, zoom))`. Kameran glider dit på 4 s.
  - `pitch` lyfter kameran så att den ser ner på landskapet.
  - `yaw` svänger den bakom skeppet så att den ser framåt längs flygriktningen, och djupet och parallaxen syns.
  - `zoom` drar ut bilden.
- Händelsen `Camera(...)` i tidslinjen gör tillfälliga vinklar för dramatiska ögonblick, till exempel när sentinel anländer.
- Avståndet kompenseras för pitch, yaw och zoom. Ett test bevisar att spelplanens fyra hörn syns i alla tillåtna kombinationer och bildformat, från 0,6 till 7680×3240, så läsbarheten och rättvisan är kvar.
- Gränser: pitch ±10°, yaw ±9°, zoom 1,0–1,3. Negativ pitch används inte i nivåerna, eftersom förgrundsterrängen då kan skymma.

Vinklar per sektion:
- **Öken:** låg gryning som ser framåt, ravinen nästan rakt från sidan, konvojen sedd ovanifrån, sandstormen svept framåt och bossen sedd bakåt mot masken.
- **Savann:** vid och öppen, stampeden ovanifrån, skymningsflockarna lågt mot himlen och hjordledaren utdraget.

## Verifiering

- Enhetstester finns för `Hold`-banan, störtdykets riktning, darrningen, delningens punkter, minans puls, perk-erbjudandet, perk-effekterna, sköldens omladdning, portens höjder, kamerans gränser och att yaw ser framåt.
- Apptester visar fyra saker:
  - Delaren släpper sin kull när den dödas, men inte när den flyger ut.
  - Minan bromsar in och spricker i rätt antal kulor.
  - Störtdykaren skadar spelaren och försvinner.
  - Skölden tar en träff och nästa träff kostar ett liv. Ett märke tas när man flyger in i det och syskonen försvinner.
- Nivåtestet kontrollerar att båda nivåerna har minst tre portar, kamera i varje sektion och giltiga delningsmål.

## Lämnat till speltest

- Balans: störtdykarnas fart, minornas stubin, sentinelns hälsa och hur starka perkerna är.
- Om kameravinklarna ska vara större eller mindre.
- Egna modeller för de nya rollerna i stället för skalade befintliga.
