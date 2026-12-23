# Robotplaneten – en modern stil bredvid den klassiska

Datum: 2026-12-22

## Syfte

Spelet känns cartoonish och platserna tomma. Fienderna är byggda av mjuka ovaler med
målat ljus och stora ögon, bakgrunderna upprepar några få former och nästan inget rör
sig utom fienderna. Spelet ska kännas modernt, rymdlikt, främmande och teknologiskt,
och ha liv som inte är fientligt.

## Ramberättelsen

Invånarna på planeten Veyra byggde en AI som till slut förgiftade dem. Långt senare
driver den planeten ensam. Fabriker, försvar och datacenter står ovanpå ruinerna av
den civilisation som skapade den. Invånarna hade sex fingrar (det finns redan i
Nightfall), och deras stenhänder sticker fortfarande upp ur sanden.

| Nivå | Vad AI:n har gjort av platsen |
|---|---|
| Desert | Gruvor och gjuterier ovanpå begravda tempel |
| Savanna | Förgiftade odlingar som sköts av vilsna jordbruksrobotar |
| Nightfall | Förorten: tomma hem, löpande band och evakuering som aldrig slutade |
| Veyra | Staden omgjord till datacenter |
| Labyrinth | Kylschakten i AI:ns inre |
| Open Sea | Obemannad flotta och borrplattformar |
| The Undertow | Havskylda serverhallar över den sjunkna staden |
| Crown of Ash | Stålverket i kalderan |
| Escape Velocity | Rymdhissar, satelliter och skrot |
| Moon Attack | AI:ns kärna, gömd i den ihåliga månen |

## Mål

- **Två stilar.** `Style < MACHINE WORLD / LIVING WORLD >` i startmenyn, sparad i
  `graphics.ron`. I koden och den här texten heter de Modern och Classic.
  Modern är förval. Classic ser ut exakt som i 0.1.11.
- **Samma spel.** Banor, träffytor, skott, poäng och topplista är lika i båda stilarna.
- **Riktigt material.** Skarpa skrov som ljussätts på riktigt, med fina panelskarvar
  och smala ljuslinjer.
- **Moderna och farliga, inte "robotlika".** Fienderna, deras skepp och stridsfordon är
  låga, vassa stealthmaskiner i mattsvart komposit: tunna sensorslitsar, dolda motorer,
  railguns och knivskarpa vingar. Inga ansikten, inga klumpiga lådor, nitar,
  varningsränder eller synliga kugghjul.
- **Vågräta skepp.** Fiender som liknar spelarens skepp (nos och vingar) glider upp och ner i sina
  banor men lutar aldrig nosen. Runda och udda maskiner får snurra, tippa och dyka.
- **Ofarligt liv.** Fraktskepp, drönare, tåg, vandrare, kranar, strålkastare, rök och
  hologram. Allt ligger bakom spelplanet, är dämpat av dis och har aldrig fiendernas
  röda sensorljus.
- **Läsbarhet.** Rött och orange ljus betyder fiende. Kallt vitt och cyan är AI:ns
  infrastruktur. Giftgrönt är föroreningen. Blek sten är ruinerna.

## Inte mål

Nya banor, nya fiendebeteenden, nya vapen. Spelarens skepp, vapen, uppgraderingar och
HUD behåller sitt utseende. Inga köpta tillgångar.

## Tillvägagångssätt

1. **Modeller i kod med ett nytt kantigt byggset (valt).** Fasade plattor, extruderade
   profiler och rör med riktigt metallmaterial. Rörliga delar är enkla, inga nya filer.
2. **Modeller i Blender.** Mer detalj per modell, men 73 fiender och tio miljöer som
   binärfiler, och en långsam väg från idé till bild.
3. **Bara nya färger och material på dagens former.** Billigast, men ovalerna blir kvar.

## Ordning

Desert först, så att stilen kunde provspelas, sedan de andra nio nivåerna i spelets ordning.
Alla tio är klara.

## Hur nivåerna byter av varandra

I Desert till Labyrinth rullar den nya marken in från höger, och bebyggelsen följer sin mark.
I Open Sea, The Undertow, Crown of Ash, Escape Velocity och Moon Attack byts hela scenen på en
gång, precis som i Classic, och luftens färg hinner ikapp på någon sekund.
