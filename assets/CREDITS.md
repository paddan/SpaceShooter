# Credits

All third-party assets are listed here. Only CC0 or attribution licenses are allowed (see the design doc).

## Audio
- The sound effects in `assets/audio/` were synthesized for SpaceShooter from oscillators and filtered noise.
- `audio/flare_shot.ogg`: synthesized in-repo by tools/make_sfx.py, CC0
- `audio/rail_shot.ogg`: synthesized in-repo by tools/make_sfx.py, CC0
- `audio/wave_shot.ogg`: synthesized in-repo by tools/make_sfx.py, CC0
- `audio/slug_shot.ogg`: synthesized in-repo by tools/make_sfx.py, CC0
- `audio/firefly_shot.ogg`: synthesized in-repo by tools/make_sfx.py, CC0
- `audio/ricochet_ping.ogg`: synthesized in-repo by tools/make_sfx.py, CC0
- `audio/arc_crackle.ogg`: synthesized in-repo by tools/make_sfx.py, CC0
- `audio/bloom_pop.ogg`: synthesized in-repo by tools/make_sfx.py, CC0
- `audio/well_hum.ogg`: synthesized in-repo by tools/make_sfx.py, CC0
- `audio/well_collapse.ogg`: synthesized in-repo by tools/make_sfx.py, CC0
- `audio/beam_hum.ogg`: synthesized in-repo by tools/make_sfx.py, CC0

## Models
- `assets/models/alien_reed.glb`, `alien_glider.glb`, `alien_skitterer.glb`, `spore_pod.glb` and `stinger_glider.glb`: modelled for the project in Blender by `art/blender/build_alien_life.py` from primitives. No third-party geometry or textures.
- `assets/models/canopy_tree.glb`, `hive_spire.glb`, `grass_tuft.glb`, `grazer.glb` and `grass_bird.glb`: modelled for the project in Blender by `art/blender/build_savanna_life.py` from primitives. No third-party geometry or textures.
- `assets/models/herd_runner.glb`, `herd_bull.glb`, `flock_flyer.glb`, `flock_matriarch.glb` and `herd_leader.glb`: modelled for the project in Blender by `art/blender/build_savanna_herds.py` from primitives. No third-party geometry or textures.
- `assets/fleet/*.png` contains original AI-generated spacecraft illustrations created for SpaceShooter from the five fleet concepts.
- `assets/models/player_ship.glb` (Talon): modelled for the project in Blender. No third-party geometry or textures.


## Enemies and boss
- `enemy_drone`, `enemy_gunship`, `enemy_carrier`, `ground_tank`, `sandworm_head`, `sandworm_segment`, `sandworm_armor` (`assets/models/*.glb`): modelled for the project in Blender (scripted, procedural materials baked to 2K). No third-party geometry or textures. The captive ship inside `enemy_carrier` is a scaled-down copy of the project's own Talon model.

## Desert environment: Poly Haven (CC0, https://polyhaven.com/license)
All of the following are CC0 (public domain). Credit is given voluntarily.

**Textures** (`assets/textures/desert/`, 2K jpg: diff, nor_gl, rough, disp, arm)
- Dense Sand by Dimitrios Savva: https://polyhaven.com/a/dense_sand
- Cliff Side by Dario Barresi, James Ray Cock, Jenelle van Heerden: https://polyhaven.com/a/cliff_side

**HDRIs** (`assets/sky/`, 4K .hdr)
- Klippad Sunrise 2 by Greg Zaal (dawn): https://polyhaven.com/a/klippad_sunrise_2
- Goegap by Greg Zaal (midday, also sandstorm): https://polyhaven.com/a/goegap
- Rogland Sunset by Greg Zaal (sunset/boss): https://polyhaven.com/a/rogland_sunset

**Scanned rocks** (decimated to ~6k triangles, 1K textures, `assets/models/rock_*.glb`; sources in `art/source/polyhaven/`)
- `rock_boulders_flat`: Namaqualand Boulder 02 by Greg Zaal, Rico Cilliers: https://polyhaven.com/a/namaqualand_boulder_02
- `rock_boulder_large`: Namaqualand Boulder 03 by Dario Barresi, Jenelle van Heerden: https://polyhaven.com/a/namaqualand_boulder_03
- `rock_boulder_round`: Namaqualand Boulder 04 by Jenelle van Heerden: https://polyhaven.com/a/namaqualand_boulder_04
- `rock_slab`: Namaqualand Boulder 05 by Dario Barresi, Jenelle van Heerden: https://polyhaven.com/a/namaqualand_boulder_05
- `rock_boulder_small`: Namaqualand Boulder 06 by Greg Zaal, Jenelle van Heerden: https://polyhaven.com/a/namaqualand_boulder_06
- `rock_cluster`: Namaqualand Boulders 01 by Greg Zaal, Jenelle van Heerden: https://polyhaven.com/a/namaqualand_boulders_01
- (downloaded but not used: Boulder 01 by Rico Cilliers, https://polyhaven.com/a/boulder_01, because it could not be decimated cleanly)

**Scanned cliffs** (decimated to 15k triangles, `assets/models/cliff_scan_*.glb`)
- `cliff_scan_a`: Namaqualand Cliff 01 by Jenelle van Heerden, Rico Cilliers: https://polyhaven.com/a/namaqualand_cliff_01
- `cliff_scan_b`: Namaqualand Cliff 02 by Dario Barresi, Rico Cilliers: https://polyhaven.com/a/namaqualand_cliff_02

## Desert environment: modelled for the project
- `cliff_wall_a/b/c`, `cliff_ceiling`, `mesa_a/b/c`, `mesa_arch`: scripted in Blender, using the Cliff Side texture above.
- `wreck_talon_a/b`: built from the project's own Talon model, with a newly baked base colour (soot and sand).

## Savanna ground: Poly Haven (CC0, https://polyhaven.com/license)

- `assets/textures/savanna/grass_ground_diff_2k.jpg`: [Grass Ground](https://polyhaven.com/a/grass_ground) by Charlotte Baglioni, 2K diffuse only. Blended over the desert sand by `src/render/terrain_blend.wesl`.

## Nightfall

The habitats, train, skyline, city rings and Watcher are original procedural meshes in `src/veyra/forms.rs`. The five `audio/veyra_*.ogg` cues were synthesized for this level. All seven defenders and the houses’ defensive hearts have original animated meshes built in the same module.
