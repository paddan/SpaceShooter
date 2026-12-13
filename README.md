# SpaceShooter

A horizontally scrolling 2.5D shoot'em'up for macOS, written in Rust with [Bevy](https://bevyengine.org/) 0.20. The campaign flies through the desert and, once the sandworm is beaten, straight on into the savanna without a loading break: an alien grassland of tall, swaying grass with umbrella trees, hive spires, grazing herds that bolt from explosions and birds that take off when you fly low. The weapon is stripped back to Pulse on the way in, so the savanna is fought up from the bottom again. There the enemies are animals and hunters: ground herds that leap up at you when you fly low, flocks of flyers in formation that break up when their leader falls, locust swarms that lurk in the grass until you come near, then pour out of it as one big unruly cloud, drift after the ship and sting on contact, vultures that shudder at the top of the screen and stoop down through where you were, poachers that creep through the grass out of reach and rise to burn a laser beam across the screen once a red sight line has locked on, and the war elephant, an armoured giant boss that runs at the head of an endless stampede, raises its trunk to fire a sweeping laser and, in its last phase, charges out towards the camera and crashes back in where a glowing curtain warns. Night falls as the war elephant arrives.

Its defeat takes you directly into **Nightfall**, the suburbs of Veyra. Fly through four minutes of evacuating gardens, shield formations and diving patrols before confronting the Watcher. Rising roots mark an incoming swarm. Fly between the crescent signals or take out the formation leader. The near gardens open red, spinning hearts as they lift off. Destroy a heart to silence its volleys. The largest garden carries three independent hearts. When the train sounds its third note, leave the marked altitude and watch the two trailing needles split to either side. Hit the Watcher while its eye is open to break through the city gate and win the campaign.

The main mechanics are graze, parry, rescuable wingmen and terrain you can crash into.

- Design: [docs/superpowers/specs/2026-11-20-desert-poc-design.md](docs/superpowers/specs/2026-11-20-desert-poc-design.md)
- Implementation plan and status: [docs/superpowers/plans/2026-11-20-desert-poc.md](docs/superpowers/plans/2026-11-20-desert-poc.md)

## Requirements

- macOS on Apple Silicon
- Rust 1.99 or later (`rustup update`)
- [Git LFS](https://git-lfs.com/): models, textures and `.blend` files are stored in LFS

```bash
brew install git-lfs
```

```bash
git lfs install
```

```bash
git clone git@github.com:paddan/SpaceShooter.git
```

## Running

```bash
cargo run --release
```

`cargo run` (debug) also works and starts faster, but runs slower.

The game finds `assets/` through `BEVY_ASSET_ROOT`, then `CARGO_MANIFEST_DIR` (set by `cargo run`), then the executable's folder or `../Resources` in a `.app` bundle. So it does not need to be started from the repository root, as long as `assets/` sits next to the binary.

## Controls

| Action | Keyboard | Gamepad | Mouse |
|---|---|---|---|
| Move | WASD / arrow keys | Left stick, D-pad | The ship flies towards the cursor at normal speed once the mouse has clearly moved. A held direction on the keyboard or gamepad always takes over. |
| Fire | Space / J | South (A / Cross) | Left button |
| Parry (costs 50 % of the graze meter) | K / Right Shift | East (B / Circle), RB | Right button |
| Focus (slower, shows the hitbox and graze ring) | Left Shift | LB / LT | – |
| Pause | Esc | Start | – |
| Start the game from the menu | Enter | South (A / Cross) | Click Start game |
| Game over: continue / title screen | Enter / Esc | South / East | – |
| Victory: back to the title screen | Enter | South | – |
| Fullscreen | Cmd+F | – | – |

The game pauses automatically when the window loses focus or a gamepad is disconnected.
The pointer is captured during play. Escape pauses and releases it, and pressing Escape again resumes and captures it. Victory and game over also release the pointer.

**Graze and parry.** Fly close to an enemy bullet to earn graze charge. Focus shows the white hitbox and the cyan graze ring. At 50% charge (35% with the Overcharge upgrade), wait until enemy bullets are near the ship and press Parry to send them back. The pulse reaches 7 units around the ship and keeps reflecting every enemy shot that enters it for three seconds, shown by the cyan ring around the ship. A lightning pickup adds 25% charge.

**Gun heat.** Every volley heats the guns, and the hotter they get the more slowly they fire. At full heat they overheat and stay silent until they have cooled to 30 %. Heat only drains while you release fire, so pause between bursts. The HEAT bar in the HUD shows the level.

**Rockets and mines.** Enemy rockets, both the red homing missiles and the yellow-tipped tank rockets, can be shot down for a small score bonus. So can mines: rockets that slow to a stop, blink faster and faster and burst into a ring. A parried mine is defused.

**Pickups.** The double chevrons upgrade the weapon, the lightning bolt charges graze, and the plus sign grants an extra life. The six weapons are Pulse, Trident, Fan, Twin Lance, Crossfire and Storm, and each fires shots of its own colour and shape. A weapon upgrade at Storm still counts: it starts six seconds of overdrive (no heat, faster fire, up to 15 s banked) and adds a surplus stack, up to three. Each stack gives the heavy shots +1 damage, and a hit spends all stacks instead of a weapon level; the HUD shows them as `STORM 6 +2`. A weapon level from an upgrade gate works the same way.

**Upgrade gates.** Three times a level, three hexagonal badges drift in, top, middle and bottom, and the HUD lists what each one gives. Fly into one to keep it for the rest of the run; the other two dissolve. The upgrades are Coolant (guns heat 40% slower), Magnet (powerups are pulled in), Overcharge (parry costs 35%), Graze Amp (graze charges 50% faster), Plating (a shield that absorbs one hit and recharges in 20 s), Seekers (homing missiles every fourth volley) and Heavy Rounds (+1 damage per shot). Once all are taken, gates offer an extra life, a weapon level or a full graze meter instead.

**Enemy tactics.** Besides weaving and diving in from the background, enemies park and fire, loop the loop, zigzag, swoop down through the playfield, shudder and then dash straight at you, lay mines, or burst into a brood when killed. Variants of one model wear their own colours.

The camera reframes each section, looking down on the landscape, swinging behind the ship to look ahead along the flight or pulling back, while always keeping the whole playfield in view.

The sky drifts and changes with the wind, the sandstorm blows in gusts across several layers of dust, and sand whirls up under anything that flies low or drives over the dunes.

Enemies bank into their turns, walk, flutter and aim; they smoke and spark as they take damage and tumble or collapse before they explode.

Alien life fills the desert: glowing reeds sway in the wind and lean away from a low pass, sand runners bolt from your shadow and glider flocks scatter from explosions. Two creatures fight back: rooted spore pods that open to spray slow fans of spores, and stinger gliders that sweep in on membrane wings.

The title screen shows your best score; a run counts when it ends in victory or game over, and continuing after a game over starts a new score from the checkpoint. Sound effects mark firing, grazing, parrying, pickups, impacts and boss phase changes.

## Development

```bash
cargo test
```

```bash
cargo clippy --all-targets
```

- **Level data:** each level is one file in `assets/levels/` (`desert.ron`, `savanna.ron`, `suburbs.ron`) holding the timeline, enemy definitions, terrain profile and lighting per section. A level names the one that follows with `next`, and ends when its boss dies or its timeline reaches an `End` event. A `Flock` event spawns an optional leader and its members in a `Line`, `Vee` or `Cluster` formation; ground enemies can carry a `leap`. Enemy paths are `Straight`, `Sine`, `Weave`, `FromDepth`, `Ground`, `Hold`, `Loop`, `Zigzag` and `Arc`; an enemy can also `dash`, `split` into another enemy, fire mines with a `fuse`, fly as a `locust` in its spawn wave's swarm (`cloud` sets how spread out it arrives, `lurk` hides the swarm in the grass until the ship is that close), `stoop` like a vulture, `snipe` from the grass with a laser like a poacher (`aim`, `beam`), and set its model `scale` and `tint`. A `PerkGate` event opens an upgrade gate, each section can set a `camera` framing (`pitch_deg`, `yaw_deg`, `zoom`), and a `Camera` event reframes it in between. The desert's boss is `boss` (the sandworm), the savanna's `herd_leader` (shown as the war elephant: `name` sets the health bar's title, and each phase can fire a `trunk_laser` with `interval`, `aim`, `beam` and `sweep_deg`). In Nightfall each `Defence` event schedules a warning and its attack together. The `Suburbs` biome uses the Watcher for its `Boss` event. The next level is then handed over mid-flight: its clock starts at 0, its ground and `biome` are spliced in on the first terrain chunk boundary at least 96 units ahead, just out of sight. Checkpoints and Continue stay in the current level; the title screen starts a run in the level picked there (the desert by default). **F5** (debug builds only) reloads the current level's file and restarts from the current section, without recompiling. **F6** or **N** (debug builds only) ends the current level at once, to try the handoff; on a Mac keyboard the F-keys need **fn** held.
- **Automated screenshots** (debug builds or `--release --features capture`): `SPACESHOOTER_CAPTURE=1 cargo run` plays through the start of the level, saves three screenshots as `spaceshooter_capture_<n>.png` in the system temp folder, then exits. `SPACESHOOTER_CAPTURE_TIMES=10,45` sets the level times. `SPACESHOOTER_CAPTURE_LEVEL=suburbs` starts directly in Nightfall. Alternatively, `SPACESHOOTER_CAPTURE_HANDOFF=20` ends the desert at t=20 so the times count in the savanna, `SPACESHOOTER_CAPTURE_SECTION=4` then jumps to that section of the next level, `SPACESHOOTER_CAPTURE_BOSS_HP=0.3` sets the boss to that share of its health to show later phases, and `SPACESHOOTER_CAPTURE_FPS=1` logs the frame rate.
- **Graphics:** the source files are in `art/blender/` and the exported GLB models in `assets/models/`. A model is replaced by exporting a new `assets/models/<name>.glb`, with no code changes needed. Third-party assets are credited in [assets/CREDITS.md](assets/CREDITS.md).

## Structure

| Folder | Contents |
|---|---|
| `src/core` | Shared types (`PlanePos`, `Collider`), geometry, camera fit |
| `src/combat` | Bullets, weapons, bullet patterns, hit detection |
| `src/mechanics` | Lives, score, graze, parry, powerups, upgrade gates and perks, wingmen |
| `src/enemies.rs`, `src/flock.rs` | Enemy paths, firing and leaping; flocks, formations and break-up |
| `src/tactics.rs` | Enemy tactics: dashing, splitting and mines |
| `src/boss` | The sandworm, the herd leader and the war elephant's trunk laser |
| `src/level` | Level data, timeline and checkpoints, terrain profile, biome map, campaign handoff |
| `src/render` | Scene, camera framing, lighting, models and liveries, projectiles, terrain mesh |
| `src/audio.rs` | Sound effects triggered by gameplay events |
| `src/ui` | Title screen (`menu.rs`) and the temporary HUD and overlays (`temp.rs`, replaced in Task 16) |
| `assets/` | Level data, GLB models, textures, skies |
| `art/` | Blender files and preview images |
| `docs/` | Design and implementation plan |
