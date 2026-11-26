# Levande atmosfär i ökennivån – design

Del 1 av 3 i arbetet med att göra ökennivån mer levande. Del 2 är levande fiender och del 3 är främmande djur och växter, där vissa blir fiender. Varje del får en egen design.

## Avsikt

Öknen känns statisk och trist. Himlen står still, sandstormen ser ut som ett dis och marken reagerar inte när något flyger nära. Den här delen ska få luften och marken att röra sig utan att spelet ändras.

## Mål

- **Himlen lever.** Molnen driver och förändras långsamt. Det finns minst två lager som rör sig i olika hastighet, och de rör sig snabbare och mörknar när vädret blir värre.
- **Sandstormen ser ut som en storm.** Sanden piskar i sidled i flera djupled, kommer i vindbyar och gör sikten sämre i pulser. Himlen mörknar.
- **Sand yr upp vid marken.** När spelarens skepp, wingmen eller flygande fiender kommer nära marken yr sand upp under dem. Ju lägre de flyger, desto mer sand. Stridsvagnar lämnar ett dammspår när de kör.

## Icke-mål

- Ingen ändring av spelregler, kollisioner eller svårighet.
- Ingen volymetrisk dimma (alternativ B). Den kan läggas till senare om stormen fortfarande känns platt.
- Inga nya 3D-modeller. De hör till del 2 och 3.

## Anti-mål (då har vi misslyckats även om det fungerar)

- Stormen eller sanden gör fiendekulor, fiender eller det egna skeppet svåra att se.
- Bildfrekvensen sjunker märkbart. Målet är stabila 60 fps i 4K på Mac Studio under sandstormen.
- Rörelsen blir så snabb eller ryckig att den stör.

## Alternativ som övervägdes

- **A: bygga vidare på det som finns.** Himmelsshadern får tid som indata, stormen byggs av flera partikellager, dimman får vindbyar och sanden yr i kaskader. Lågt pris i prestanda, passar ihop med det befintliga och går att justera per sektion. **Valt av användaren.**
- **B: volymetrisk dimma för stormen.** Mest verkligt djup och ljus, men dyrt för grafikkortet och svårt att hålla läsbart.
- **C: färdiga CC0-texturer i rörliga lager.** Snabbt, men utseendet begränsas av vad som finns gratis, och lagren blir platta från sidan.

## Design (alternativ A)

### Himmel (`render/desert_sky.rs`, `desert_sky.wesl`)
- Shadern får tid och vindstyrka som indata.
- Molnen ritas i minst två lager: höga, tunna moln som driver långsamt och lägre, tätare moln som driver snabbare. Bruset förändras över tid så att molnen byggs upp och löses upp, i stället för att bara glida.
- Dagens dammvärde, som bestäms av dimtätheten, styr både molnens fart och hur mörk himlen blir i stormen.

### Sandstorm (`render/vfx.rs`, `render/scene.rs`)
- **Vindbyar:** en mjuk, deterministisk vindbyfunktion över tid styr stormens styrka mellan cirka 0,6 och 1,0.
- Vindbyarna påverkar dimtätheten, partiklarnas mängd och vindens fart. Dimtätheten ligger aldrig under det som sektionen anger i dag.
- Fyra partikellager ersätter dagens enda:
  1. **Förgrund:** snabba, avlånga sandstråk framför spelplanet, glesa och genomskinliga.
  2. **Mellanplan:** böljande dammtussar runt spelplanet, med låg täthet just över spelytan.
  3. **Bakgrund:** stora, långsamma dammväggar långt bak som skymmer horisonten.
  4. **Marken:** sandslöjor som drar längs marken.
- Himlen mörknar och får en brunare ton under stormen, med samma övergång in och ut som i dag.
- Fiendekulor och skeppsmodeller påverkas inte av dimma i dag, och det fortsätter så. Det skyddar läsbarheten.

### Sand vid marken (nytt, `render/vfx.rs` eller en egen `render/ground_dust.rs`)
- En markör, till exempel `KicksUpDust`, sätts på spelaren, wingmen och flygande fiender.
- Varje bildruta jämförs deras höjd med terrängens markhöjd på samma ställe.
  - Inom ungefär 3 enheter från marken sprutar sand upp från markpunkten under dem.
  - Mängden ökar ju närmare marken de är och ju snabbare de rör sig.
- Stridsvagnar och andra markfiender sprutar sand kontinuerligt bakom sig när de kör.
- Sanden har ökenfärg, sprids utåt och bakåt i scrollriktningen och sjunker sedan.
- Över grottans golv fungerar det likadant. Mot grottaket sprutar ingen sand.

### Inställningar
- Vindstyrka och stormens parametrar sätts som konstanter i koden. De flyttas till nivåfilen (`desert.ron`) bara om det visar sig behövas vid finjusteringen.

## Verifiering

- Enhetstester för de rena funktionerna:
  - Vindbyfunktionen håller sig inom sina gränser och är jämn.
  - Sandens mängd är 0 ovanför tröskeln och växer mot marken.
  - Ingen sand sprutas under grottaket.
- Visuell kontroll med det automatiska skärmdumpsläget vid öppningen, ravinen, sandstormen och grottan.
- Användaren provspelar sandstormen och flyger lågt över marken.

## Lämnas till den som bygger

- Exakta partikelmängder, färger, storlekar och hastigheter, inom anti-målen ovan.
- Om sanden vid marken bor i `vfx.rs` eller i en egen modul.
