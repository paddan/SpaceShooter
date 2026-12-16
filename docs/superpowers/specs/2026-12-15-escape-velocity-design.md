# Escape Velocity (level 9) — design

## Intent

After the Worldsmith falls the pilot leaves the planet for its moon. The level
climbs out of the atmosphere, through its defences, and ends against the
orbital defence boss. It must feel as flashy as the earlier levels while
reusing as little as possible of their enemies and weapons.

## Goals

- Level 9, id `orbit`, name **Escape Velocity**, biome `Orbit`, follows
  `caldera` (`next: Some("orbit")`). Crown of Ash no longer ends the campaign.
- Four sections plus boss, as in every level:
  | t | Section | Look |
  |---|---|---|
  | 0 | Upper Air | cloud tops fall away, sky deepens from dawn to indigo |
  | 60 | Aurora Line | green and violet aurora curtains around the ship |
  | 120 | Kármán Line | black sky, stars, curved planet limb below with the caldera glowing |
  | 180 | Orbital Picket | the moon grows ahead, debris drifts past |
  | 240 | The Orrery | boss |
- Seven new enemy models, none used by an earlier level.
- Four new bullet patterns no earlier level fires: **Lance**, **Halo**,
  **Curtain**, **Slingshot**. Every armed enemy in the level uses only these.
- Boss **THE ORRERY**: core plus three concentric node rings.

## Non-goals

- No new ground hazard (the caldera eruptions, maze rails etc. stay where they
  are). Terrain is hidden; there is nothing to crash into.
- No new bullet kinds: `BulletKind`s are re-skinned per biome already.

## Weapons

- **Lance { beads, speed, length }** — `beads` shots spaced along the aim
  line from the muzzle. They hang almost still for 0.8 s (the visible
  warning) and then snap forward at full speed along that line.
- **Halo { count, radius, speed, spin }** — `count` shots on a circle of
  `radius` around the muzzle. The circle travels towards the pilot as one
  body at `speed` while spinning at `spin` rad/s.
- **Curtain { rows, gap, speed, amp }** — a vertical sheet of shots moving
  left with a travelling sine wave along it. Two adjacent rows are left out;
  the opening alternates 2.6 units above and below the pilot's height.
- **Slingshot { count, speed }** — a fan thrown backwards, away from the
  pilot. Each shot is pulled towards the pilot's position at the time of the
  throw for 1.5 s, then flies on in a straight line.

## Enemies

| id | model | role | weapon |
|---|---|---|---|
| skim | ion_skimmer | swarm fodder | none |
| ray | cirrus_ray | weaving glider | Halo (pair) |
| veil | aurora_veil | hovering curtain | Curtain |
| sat | picket_sat | hovering satellite | Halo (large) |
| mirror | mirror_drone | zigzag | Slingshot |
| hulk | debris_hulk | tumbling wreck, splits into skimmers | none |
| lancer | lancer | dashing interceptor | Lance |

Wave counts per minute stay within 6 % above Crown of Ash, matching the
campaign's gentle ramp.

## Boss: The Orrery

- Core lens with petal shutters, three node rings (radii 2.0 / 3.1 / 4.2)
  turning at different rates.
- Each cycle the rings swing into line on a bearing aimed at the pilot. A
  turquoise sightline shows the bearing before a Lance beam of beads fires
  along it. The core opens (hittable) right after the shot.
- Phase 1 (≤ 70 %): two beams on mirrored bearings, plus Halo bursts from
  the outer ring nodes.
- Phase 2 (≤ 35 %): the outer ring detaches and sweeps across the arena as
  a spinning bullet ring with two gaps; the pilot threads a gap.
- HUD: `THE ORRERY`, `ORRERY / ALIGNING`, `ORRERY / FIRE`,
  `ORRERY / THREAD THE RING`.
- Defeat ends the campaign (Victory).

## Approaches considered

1. **New biome on the Veyra guardian framework (chosen)** — like Caldera and
   Abyss: `Biome::Orbit`, `veyra/orbit.rs` for the boss, `veyra/forms/orbit.rs`
   for models and scenery, sky in `desert_sky.wesl`. Proven path, reuses the
   boss HUD, death and hand-over.
2. Separate space renderer and camera — more freedom, far more code and
   risk to the shared projectile and scenery systems.
3. Re-skin Crown of Ash's level with new art — cheap, but violates the
   "reuse as little as possible" requirement.

## Left to the builder

Exact colours, mesh shapes, wave timing and tuning numbers.
