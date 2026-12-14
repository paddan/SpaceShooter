# SpaceShooter

A horizontally scrolling 2.5D shoot'em'up for macOS, written in Rust with [Bevy](https://bevyengine.org/) 0.20.

**Desert** opens under a ringed planet. Suspended mineral wheels turn above violet dunes and glowing crystal seams. Sun motes weave between the outcrops, shard nests release their young and glass barges carry captive wingmen. Break the armour of the Sun Eater as it tunnels through the dunes.

**Savanna** begins under an eclipse. Floating lantern colonies breathe above fields of blue buds. Watch for quill swarms rising from the undergrowth and the red sight of a hidden thorn oracle. Break the flying formations by taking out the choir mothers. At night the Chorus calls the herds, sweeps a beam from its luminous tendril and dives towards the marked ground. Your weapon returns to Pulse at each level boundary.

Defeating the Chorus takes you directly into **Nightfall**, the suburbs of Veyra. Fly through four minutes of evacuating gardens, shield formations and diving patrols before confronting the Watcher. Rising roots mark an incoming swarm. Fly between the crescent signals or take out the formation leader. The near gardens open red, spinning hearts as they lift off. Destroy a heart to silence its volleys. The largest garden carries three independent hearts. When the train sounds its third note, leave the marked altitude and watch the two trailing needles split to either side. Hit the Watcher while its eye is open to break through the city gate.

**Veyra**, the fourth level, takes you inside the rings. Fly from the lantern quays past inverted towers and the orbital train to the atrium. Two turquoise bars mark the opening in an approaching wall of golden drones. Slip through the gap or shoot your own path. Blue chevrons cross in pairs. Red rails come in two beats, with slower shots filling the gaps. Violet comets drift apart for half a second before accelerating along a fixed bearing. Shoot them down or dodge after they turn. The Pulse opens its blades just after each wall launches. Fire at its glowing heart, watch for diving reinforcements and keep clear of its final forward rush to break out of Veyra.

**Labyrinth** leads from the last city towers into a four-minute maze. Stay between the green rails and choose a side before each amber divider. Both routes rejoin, but their rewards and defenders differ. Pink crosses bounce off the outer rails. Dividers stop shots from either side. Shoot down the orange drills before they turn towards you. In the final chamber, follow the gap in the Cartographer’s volleys and fire into the pink core while the jaws are apart.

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
| Previous / next weapon pair | Q / E | – | Wheel down / up |
| Previous / next gate perk | Z / X | – | Ctrl + wheel down / up |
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

**Weapon sets.** Pulse always fires down the centre. Double chevrons unlock five modules in order. Trident adds a narrow spread, Fan a wider spread, Twin Lance two parallel heavy shots, Crossfire crossing shots and Storm wide heavy shots. Two modules can fire at once. Each unlock equips the two newest modules. Use the wheel to cycle through all unlocked pairs, up to ten. Heavy modules slow the fire rate. Changing the pair keeps your heat and firing cooldown.

**Pickups.** At maximum level a weapon pickup refreshes two seconds of faster, heat-free fire and protects against one module loss. Extra pickups cannot stack damage or duration. An unprotected hit removes the most recently unlocked module. Each new level starts at Pulse. A lightning bolt charges graze and a plus sign grants an extra life.

**Upgrade gates.** Three times a level, three hexagonal badges drift in, top, middle and bottom, and the HUD lists what each one gives. Fly into one to keep it for the rest of the run; the other two dissolve. One lasting perk is active at a time. New perks equip immediately. Ctrl + wheel cycles through collected perks across levels. The shield only recharges while equipped. The upgrades are Coolant (guns heat 40% slower), Magnet (powerups are pulled in), Overcharge (parry costs 35%), Graze Amp (graze charges 50% faster), Plating (a shield that absorbs one hit and recharges in 20 s), Seekers (homing missiles every fourth volley fired with Seekers equipped) and Heavy Rounds (+1 damage per shot). Once all are taken, gates offer an extra life, a weapon level or a full graze meter instead.

**Enemy tactics.** Besides weaving and diving in from the background, enemies park and fire, loop the loop, zigzag, swoop down through the playfield, shudder and then dash straight at you, lay mines, or burst into a brood when killed. Variants of one model wear their own colours.

The camera reframes each section, looking down on the landscape, swinging behind the ship to look ahead along the flight or pulling back, while always keeping the whole playfield in view.

The sky drifts and changes with the wind, the sandstorm blows in gusts across several layers of dust, and sand whirls up under anything that flies low or drives over the dunes.

Enemies bank into their turns, walk, flutter and aim; they smoke and spark as they take damage and tumble or collapse before they explode.

Alien life fills the desert: glowing reeds sway in the wind and lean away from a low pass, sand runners bolt from your shadow and glider flocks scatter from explosions. Rooted ember cysts spray slow fans of spores while amber sails swoop in from above.

The title screen shows your best score; a run counts when it ends in victory or game over, and continuing after a game over starts a new score from the checkpoint. Sound effects mark firing, grazing, parrying, pickups, impacts and boss phase changes.

## Development

```bash
cargo test
```

```bash
cargo clippy --all-targets
```

- **Level data:** each level is one file in `assets/levels/` (`desert.ron`, `savanna.ron`, `suburbs.ron`, `city.ron`, `maze.ron`) holding the timeline, enemy definitions, terrain profile and lighting per section. A level names the one that follows with `next`, and ends when its boss dies or its timeline reaches an `End` event. A `Flock` event spawns an optional leader and its members in a `Line`, `Vee` or `Cluster` formation; ground enemies can carry a `leap`. Enemy paths are `Straight`, `Sine`, `Weave`, `FromDepth`, `Ground`, `Hold`, `Loop`, `Zigzag` and `Arc`; an enemy can also `dash`, `split` into another enemy, fire mines with a `fuse`, fly as a `locust` in its spawn wave's swarm (`cloud` sets how spread out it arrives, `lurk` hides the swarm in the grass until the ship is that close), `stoop` like a vulture, `snipe` from the grass with a laser like a poacher (`aim`, `beam`), and set its model `scale` and `tint`. A `PerkGate` event opens an upgrade gate, each section can set a `camera` framing (`pitch_deg`, `yaw_deg`, `zoom`), and a `Camera` event reframes it in between. The Sun Eater uses `boss`. The Chorus uses `herd_leader` with `name` for the health bar and a per-phase `trunk_laser` for the tendril beam. In Nightfall each `Defence` event schedules a warning and its attack together. The `Suburbs` biome uses the Watcher for its `Boss` event and `City` uses the Pulse. In `Maze`, the Cartographer guards the exit. The tunnel profile in `src/veyra/maze.rs` controls collision, enemy paths and the moving ribs drawn by `src/veyra/forms/labyrinth.rs`. In a `Portcullis` wave, `height` marks the centre of the gap. The next level is then handed over mid-flight: its clock starts at 0, its ground and `biome` are spliced in on the first terrain chunk boundary at least 96 units ahead, just out of sight. Checkpoints and Continue stay in the current level; the title screen starts a run in the level picked there (the desert by default). **F5** (debug builds only) reloads the current level's file and restarts from the current section, without recompiling. **F6** or **N** (debug builds only) ends the current level at once, to try the handoff; on a Mac keyboard the F-keys need **fn** held.
- **Automated screenshots** (debug builds or `--release --features capture`): `SPACESHOOTER_CAPTURE=1 cargo run` plays through the start of the level, saves three screenshots as `spaceshooter_capture_<n>.png` in the system temp folder, then exits. `SPACESHOOTER_CAPTURE_TIMES=10,45` sets the level times. `SPACESHOOTER_CAPTURE_LEVEL=suburbs` starts directly in Nightfall. Use `SPACESHOOTER_CAPTURE_LEVEL=city` for Veyra or `SPACESHOOTER_CAPTURE_LEVEL=maze` for Labyrinth. Alternatively, `SPACESHOOTER_CAPTURE_HANDOFF=20` ends the desert at t=20 so the times count in the savanna, `SPACESHOOTER_CAPTURE_SECTION=4` then jumps to that section of the next level, `SPACESHOOTER_CAPTURE_BOSS_HP=0.3` sets the boss to that share of its health to show later phases, and `SPACESHOOTER_CAPTURE_FPS=1` logs the frame rate.
- **Graphics:** the outer rings use procedural models in `src/veyra/forms/frontier.rs`. Nightfall and Veyra use `src/veyra/forms.rs`. For imported models the source files are in `art/blender/` and the exported GLB models in `assets/models/`. A model is replaced by exporting a new `assets/models/<name>.glb`, with no code changes needed. Third-party assets are credited in [assets/CREDITS.md](assets/CREDITS.md).

## Structure

| Folder | Contents |
|---|---|
| `src/core` | Shared types (`PlanePos`, `Collider`), geometry, camera fit |
| `src/combat` | Bullets, weapons, bullet patterns, hit detection |
| `src/mechanics` | Lives, score, graze, parry, powerups, upgrade gates and perks, wingmen |
| `src/enemies.rs`, `src/flock.rs` | Enemy paths, firing and leaping; flocks, formations and break-up |
| `src/tactics.rs` | Enemy tactics: dashing, splitting and mines |
| `src/boss` | The Sun Eater, the Chorus and its tendril beam |
| `src/level` | Level data, timeline and checkpoints, terrain profile, biome map, campaign handoff |
| `src/render` | Scene, camera framing, lighting, models and liveries, projectiles, terrain mesh |
| `src/audio.rs` | Sound effects triggered by gameplay events |
| `src/ui` | Title screen (`menu.rs`) and the temporary HUD and overlays (`temp.rs`, replaced in Task 16) |
| `assets/` | Level data, GLB models, textures, skies |
| `art/` | Blender files and preview images |
| `docs/` | Design and implementation plan |
