# Moon Attack (level 10) — design

## Intent

The last level. After the Orrery falls the pilot crosses to the moon through
its full defence force. The moon itself is the boss: a hollow war-moon whose
batteries, iris and core must be broken. It ends with the whole moon blowing
apart. Same style as the earlier levels, as spectacular as anything before
it, and with as little reuse of earlier enemies and weapons as possible.

## Goals

- Level 10, id `moon`, name **Moon Attack**, biome `Moon`, follows `orbit`
  (`next: Some("moon")`). Moon Attack ends the campaign (Victory).
- Four sections plus boss:
  | t | Section | Look |
  |---|---|---|
  | 0 | Cislunar Drift | home planet shrinks behind, moon grows ahead, the Orrery's wreck drifts past |
  | 60 | Mass Driver Lane | a launch rail on the moon fires glowing cargo capsules across the sky |
  | 120 | Terminator | the moon fills the right of the sky, day/night line across it, base lights on the night side |
  | 180 | Crater Bastion | low over the surface: limb below with craters, domes and towers |
  | 240 | The Hollow Moon | boss |
- Seven new enemy models, none used by an earlier level.
- Four new bullet patterns no earlier level fires. Every armed enemy in the
  level uses only these:
  - **Infall { count, speed, bow }** — a fan bowed out by up to `bow`
    radians each side of the aim line; every shot turns at a constant rate
    so the fan closes again exactly on the pilot's position at the throw,
    then flies straight on.
  - **Comet { tail, speed, spread }** — a head shot aimed at the pilot,
    `tail` slower shots behind it on the same line that peel off to
    alternate sides, opening into a widening V.
  - **Shatter { shards, speed, spread_deg }** — all shards fly as one
    cluster at the pilot; when the cluster passes the pilot (along its
    travel) it splits into two sheaves sweeping up and down, so hiding
    straight above or below it fails. (A ring-bursting mine already exists
    in three levels, so the split is triggered by position and sideways.)
  - **Eclipse { count, radius, speed, gap }** — a ring of shots appears
    around the pilot, hangs as a warning, then closes in through the
    centre. `gap` adjacent slots are left out as the escape.
- Boss **THE HOLLOW MOON** (1500 hp): the moon's limb fills the right edge.
  - Arrival: the moon rolls in from the right (4 s), nothing fires.
  - Phase 1 (100–70 %) **batteries**: three batteries rise in turn from
    craters on the limb, each firing one weapon (Comet, Eclipse, Shatter);
    the raised battery is the hit zone.
  - Phase 2 (≤ 70 %) **iris**: the limb opens like an iris on glowing seams
    and shows a white-blue core, which is hittable while open. Mass-driver
    rails at both poles fire Infall; an Eclipse ring covers the iris closing.
  - Phase 3 (≤ 35 %) **gravity collapse**: the surface cracks and glows,
    the core gently pulls the ship towards it (the pilot steers against
    it), crust tears loose as Shatter shells, Infall alternates poles.
  - Touching the moon's body hurts like any hostile.
  - Finale (10 s): cracks spread with light bursting out, the core goes
    white, a shockwave, the moon breaks into dozens of burning fragments
    that fly out and past the camera, a white flash fills the screen, a
    ring of debris remains with the home planet lit by the blast. Then
    Victory.
  - HUD: `THE HOLLOW MOON`, `MOON / BATTERY`, `MOON / CORE EXPOSED`,
    `MOON / IRIS`, `MOON / GRAVITY COLLAPSE`, `MOON / CRITICAL`.
- Wave counts per minute above Escape Velocity's and at most 6 % higher.

## Enemies

| id | model | role | weapon |
|---|---|---|---|
| mite | regolith_mite | snake chains | none |
| cutter | crescent_cutter | crescent interceptor | Comet |
| carrier | shard_carrier | slow hovering carrier | Shatter |
| buoy | tide_buoy | hovering gravity buoy | Infall |
| eye | eclipse_eye | hovering eye disc | Eclipse |
| freighter | ore_freighter | armoured cargo capsule, drops a weapon | none |
| battery | crater_battery | stands on the surface (Crater Bastion) | Infall |

## Non-goals

- No new bullet kinds (they are re-skinned per biome).
- No ground collision: terrain stays hidden as in Escape Velocity.

## Approaches considered

1. **New biome on the Veyra guardian framework (chosen)** — as Orbit:
   `Biome::Moon`, `veyra/moon.rs` for the boss, `veyra/forms/moon.rs` for
   models, boss parts and fragments, the sky (moon, planet, rail, cracks,
   explosion) in `desert_sky.wesl`. The moon's disc is drawn by the sky
   shader at the gameplay plane's projected position, so the shader moon
   and the 3D batteries, iris and core line up exactly.
2. Separate boss module in `src/boss` (as the sandworm) — more freedom,
   loses the shared HUD, death handling and hand-over.
3. Extend Escape Velocity with more sections — not a level of its own.

## Calls made by the builder

- Moon body: centre (24.5, 0), radius 13 in the play plane; limb at x 11.5.
- The moon is rendered by the shader and projected with the scene camera;
  3D chunk meshes add depth to the explosion, an additive flash mesh sits in
  front of the plane.
- Exact colours, mesh shapes, wave timing and tuning numbers.
