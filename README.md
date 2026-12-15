# SpaceShooter

A horizontally scrolling 2.5D shoot'em'up for macOS, Windows and Linux, written in Rust with [Bevy](https://bevyengine.org/) 0.20. Ready-made builds are on the [releases page](https://github.com/paddan/SpaceShooter/releases).

![Title screen with the level, difficulty and AI pilot choices and the leaderboard](docs/screenshots/title.jpg)

**Desert** opens under a ringed planet. Suspended mineral wheels turn above violet dunes and glowing crystal seams. Sun motes weave between the outcrops, shard nests release their young and glass barges carry captive wingmen. Break the armour of the Sun Eater as it tunnels through the dunes. Its sickles curl back after the first pass, so watch behind you.

![Desert: the ship fires past crystal pyramids while a perk gate drifts in](docs/screenshots/desert.jpg)

**Savanna** begins under an eclipse. Floating lantern colonies breathe above fields of blue buds. Watch for quill swarms rising from the undergrowth and the red sight of a hidden thorn oracle. Break the flying formations by taking out the choir mothers. At night the Chorus calls the herds, sweeps a beam from its luminous tendril and dives towards the marked ground. Its green seeds slow overhead and rain down across the herd. Your weapon returns to Pulse at each level boundary.

![Savanna: lantern colonies float above fields of blue buds](docs/screenshots/savanna.jpg)

Defeating the Chorus takes you directly into **Nightfall**, the suburbs of Veyra. Fly through four minutes of evacuating gardens, shield formations and diving patrols before confronting the Watcher. Rising roots mark an incoming swarm. Fly between the crescent signals or take out the formation leader. The near gardens open red, spinning hearts as they lift off. Destroy a heart to silence its volleys. The largest garden carries three independent hearts. When the train sounds its third note, leave the marked altitude and watch the two trailing needles split to either side. When the Watcher’s amber rings stop, wait for them to pick a bearing before dodging. Hit the Watcher while its eye is open to break through the city gate.

![Nightfall: flying gardens with red hearts over the Veyra suburbs](docs/screenshots/nightfall.jpg)

**Veyra**, the fourth level, takes you inside the rings. Fly from the lantern quays past inverted towers and the orbital train to the atrium. Two turquoise bars mark the opening in an approaching wall of golden drones. Slip through the gap or shoot your own path. Blue chevrons cross in pairs. Red rails come in two beats, with slower shots filling the gaps. Violet comets drift apart for half a second before accelerating along a fixed bearing. Shoot them down or dodge after they turn. The Pulse opens its blades just after each wall launches. Its paired blue waves weave through each other. Cross them where they meet. Fire at its glowing heart, watch for diving reinforcements and keep clear of its final forward rush to break out of Veyra.

![Veyra: inverted towers and orbital rings inside the city](docs/screenshots/veyra.jpg)

**Labyrinth** leads from the last city towers into a four-minute maze. Stay between the green rails and choose a side before each amber divider. Both routes rejoin, but their rewards and defenders differ. Pink crosses bounce off the outer rails. Dividers stop shots from either side. Shoot down the orange drills before they turn towards you. In the final chamber, watch the Cartographer’s crosses turn at right angles, follow the gap and fire into the pink core while the jaws are apart.

![Labyrinth: the maze tunnel with a perk gate and amber dividers](docs/screenshots/labyrinth.jpg)

**Open Sea** throws you into a thunderstorm. Climb above the breaking waves. Submarines surface between patrol cutters and fire two missiles at once. Gold missiles track your ship while fast pink rockets fly straight up. The submarine swaps launch sides after each salvo. Sea serpents breach twice on each pass. Aim for the head and keep clear of the spiked tail. When the Leviathan rises high, look for white spray marking the next eruption. When it stays low, its pearls circle once before shooting outwards. Fire into the golden eye while the shell is open.

![Open Sea with a breaching serpent, submarine and patrol cutter](docs/screenshots/ocean.jpg)

The main mechanics are graze, parry, rescuable wingmen and terrain you can crash into.

- Design: [docs/superpowers/specs/2026-11-20-desert-poc-design.md](docs/superpowers/specs/2026-11-20-desert-poc-design.md)
- Implementation plan and status: [docs/superpowers/plans/2026-11-20-desert-poc.md](docs/superpowers/plans/2026-11-20-desert-poc.md)

## Requirements

- macOS on Apple Silicon, Windows (x64) or Linux (x64)
- Rust 1.99 or later (`rustup update`)
- [Git LFS](https://git-lfs.com/): models, textures and `.blend` files are stored in LFS

```bash
brew install git-lfs
```

On Linux, Bevy also needs the audio, input and windowing headers, e.g. on Debian or Ubuntu:

```bash
sudo apt install libasound2-dev libudev-dev libwayland-dev libxkbcommon-dev pkg-config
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

### Installing

```bash
make install
```

builds a release and installs it. On macOS that is `SpaceShooter.app` in
`/Applications` (`make install APPDIR=~/Applications` for another folder). On
Linux the game goes to `~/.local/share/spaceshooter`, with a `spaceshooter`
command in `~/.local/bin` and a menu entry (`PREFIX=/usr/local` changes the
root). `make uninstall` removes it again; scores and AI profiles in
`~/.space_shooter` are kept.

## Play with a language model

Run `cargo run --release`. Select a level on the title screen, then open
**AI pilot**. **Start game** still starts a manual run. Neither mode needs
the MCP server.

1. Click **+ New profile** or use the arrows to select a saved profile.
2. Click the provider button to cycle through presets. Changing providers
   resets the server, model and key variable. Enter the server base URL and
   the exact model ID, or click **List models** to pick one the server
   offers. The profile name follows as `provider/model` until you type your
   own.
3. Leave **Key variable** empty for a keyless local server. Otherwise enter
   the name of an environment variable available to the game at launch.
   Never paste credentials into the editor. Only use servers you trust with
   the selected key and game state.
4. Click **Test connection** to send a sample position and check that the
   model returns a valid plan. **Save** stores the profile without a request.
   **Start AI run** saves the profile and uses it immediately.

| Provider | Example base URL | Key variable |
|---|---|---|
| Ollama | `http://localhost:11434/v1` | Usually empty |
| oMLX | `http://127.0.0.1:8000/v1` | Usually empty |
| LM Studio | `http://localhost:1234/v1` | Usually empty |
| OpenAI | `https://api.openai.com/v1` | `OPENAI_API_KEY` |
| Custom OpenAI compatible | Your server's API base including any version prefix | As required |
| Anthropic | `https://api.anthropic.com` | `ANTHROPIC_API_KEY` |

The client appends `/chat/completions` for OpenAI-compatible servers and
uses the native Anthropic Messages endpoint for Anthropic. Plain HTTP is
limited to loopback. Redirects are disabled. The game stores profiles in
`~/.space_shooter/ai-profiles.json` and resolves
key variables at request time.

Testing uses one inference. During play the game runs in real time. A local
pilot (a Rust port of `tools/pilot.py`) flies the ship 40 times a second: it
dodges bullets, enemies and terrain, aims, fires and collects pickups. The
model acts as tactician. About once a second, when no request is pending, it
receives a fresh snapshot (ship, coarse terrain, enemies, bullets, pickups,
lasers, score, its rank on the leaderboard and its current plan) and returns
an intent: the horizontal line or a waypoint, a preferred altitude, how hard
to hunt and which enemy, how much risk to take near bullets, the heat limit,
which pickups to detour for, whether to fire or parry, and which loadout, perk
and gate badge to take. Its goal is the top of the leaderboard. The plan can
carry up to eight rules such as
`{"if":"lives <= 1 and bullets_near > 3","then":{"x":-1,"risk":0.1}}`, which
the pilot checks every tick, so the ship reacts at once while the model is
still thinking. A slow model only updates tactics less often.
Remote providers may charge for each request. After an invalid reply or a
30-second timeout the pilot keeps flying on the last plan and retries after
five seconds; press **R** to retry sooner or **Esc** to stop and return to
the menu. A request already in flight may finish after you stop. AI scores
are excluded from manual high scores.

### Leaderboard and saved data

Every run that ends in game over or victory joins one leaderboard, ranked by
score. Manual runs are listed as `Player`, AI runs by profile name and MCP
sessions as `MCP pilot`. The title screen shows the top five, and the end
screen shows the run's rank with the top five. The game keeps the best 100
runs.

Saved data lives in `~/.space_shooter/`: `highscore.ron`, `leaderboard.ron`
and `ai-profiles.json`. On first start the game moves these files from the
old `~/Library/Application Support/SpaceShooter/` folder, unless the new
folder already has them.

For a reproducible local check, start oMLX with an installed model and set
the following values to match your local server. This optional demo runs
the connection test and a bounded flight against loopback with no API key.
It uses a temporary profile and saves a menu screenshot in the system
temporary directory. Leave `SPACESHOOTER_CAPTURE` unset for normal game rules.

```bash
SPACESHOOTER_OMLX_DEMO=gemma-4-31B-it-qat-4bit \
SPACESHOOTER_OMLX_PORT=8000 SPACESHOOTER_AI_STEPS=14 \
cargo run --release --features capture
```

`SPACESHOOTER_AI_STEPS` is the number of tactical plans before the demo
exits. Hardware, model settings and game state affect latency. Run `cargo test --release ai:: -- --test-threads=1` to test against
temporary loopback fixtures without requesting inference from a real model.

## Visible playtesting with Codex and MCP

SpaceShooter includes a local Model Context Protocol (MCP) server in
`tools/spaceshooter_mcp.py`. It lets Codex read game state and send timed
controls to a visible game window. For manual play, run `cargo run --release`
and press Enter. Manual play needs neither Python nor MCP configuration.

### Run the demo

Install [uv](https://docs.astral.sh/uv/) and the Rust prerequisites above.
Run these commands from the repository root. Prebuilding keeps the first tool call
within the launch timeout. The demo uses a real Python MCP client and opens its
own release window. Its default survival run plays Desert for 60 seconds of
level time or until Game Over. Change the limit with `--seconds 90`.

```bash
cargo build --locked --release --features mcp
uv run tools/playtest.py
```

In a verified Desert run the pilot finished 60.26 seconds with 5,080 points
and all three lives. The game reported ten Graze pickups and one weapon
upgrade from Pulse to Trident at 42.18 seconds. Scores and timing vary by run.

The pilot in `tools/pilot.py` compares candidate paths every 150 or 275 ms.
It projects hostile shots from their positions and velocities, estimates enemy
motion from successive snapshots and checks terrain as the level scrolls.
It looks 0.6 seconds ahead, prioritizes clearance over aim and releases fire
when hot. When there is clearance it lines up with approaching upgrades, lives,
graze refills and gate badges. It skips redundant health and charge pickups.
The evasive step count records commands that moved away from a
predicted hit without losing a life. It is an estimate based on linear motion.
Homing shots, new volleys and sudden turns can still catch the ship.

Run the separate restart smoke test with `uv run tools/playtest.py --restart-test`.
Only that test deliberately seeks Game Over if needed to verify checkpoint
continuation. Run controller unit tests with `python3 -m unittest discover -s tools`
and game tests with `cargo test --features mcp -- --test-threads=1`.

### Connect Codex

To register the local stdio server with Codex, run this once and start a fresh
Codex session. Keep Cargo on the server's PATH.

```bash
codex mcp add spaceshooter -- "$(command -v uv)" run "$PWD/tools/spaceshooter_mcp.py"
codex mcp list
```

Try asking Codex to start Desert, fly up while firing for 400 ms, then read the
score and dodge the nearest bullet. To disconnect, use `codex mcp remove spaceshooter`.
For a different MCP client, use `uv run /absolute/path/to/tools/spaceshooter_mcp.py`
as the stdio command. The first tool call starts a separate game. Closing the
stdio connection closes that game. The server never attaches to an existing window.

### Control a session

| MCP tool | Example arguments | Result |
|---|---|---|
| `spaceshooter_status` | `{}` | Read the menu or current game without advancing play |
| `spaceshooter_game` | `{"action":"start"}` | Start the selected level from Menu |
| `spaceshooter_step` | `{"ms":400,"x":0.6,"y":0.8,"fire":true}` | Move and shoot, then return a snapshot |
| `spaceshooter_game` | `{"action":"continue"}` | After GameOver and `end_ready`, restart the section with reset score and lives |

For a quick check, call the first three rows in order. In the restart test,
the 400 ms step moved the ship from `[-10, 0]` to approximately
`[-7.36, 3.52]` with five shots in flight. Calling `spaceshooter_status`
again returned the same level time. Use `continue` only after Game Over.

Use `menu` after GameOver or Victory when `end_ready` is true, or `resume` from
Paused. Playing freezes between calls. Steps hold input for 1–5000 simulation
milliseconds rounded up to 120 Hz ticks. The final render frame can include a
few extra neutral ticks. Set `x` and `y` from −1 to 1 (right and up positive),
`focus` for slow movement, `parry` for a single attempt, and release `fire` to
cool. A step with only `ms` waits, including during respawn.

Every tool returns level time, section, score, lives, ship position, heat,
graze, live player shot count, nearby enemies and incoming bullets. Coordinates
are in playfield units (±16 horizontally, ±9 vertically). Bullet velocities
are units per second. Lists show the nearest 32 of each kind with total counts.
The `pickups` list gives each powerup or badge's ID, kind, position, base
horizontal drift and collection radius. Badges sharing a gate are alternatives.
`collected` reports actual pickup events during the last step. Repeated status
calls retain that result until the next command. Check `weapon_level`,
`loadout`, `surplus`, `overdrive_s`, `perk`, `shield`, `graze` and `lives` for effects.
Terrain rows give x, ground and optional ceiling. Special hazards such as boss
beams and maze dividers are not fully represented.

The optional `mcp` feature activates only when the launcher supplies a private
Unix socket in a temporary directory. No TCP port, screen recording or macOS
input automation is involved. The session keeps a temporary high score,
leaves the cursor free and can play without window focus. Normal
`cargo run --release` retains manual controls and uses your usual high score.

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

**Rockets and mines.** Shoot down homing missiles and unguided rockets for a small score bonus. Their colours and shapes vary by level. In Open Sea, gold missiles track you and pink rockets fly straight up. You can also shoot down mines. They slow to a stop, blink faster and faster and burst into a ring. A parried mine is defused.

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

- **Level data:** each level is one file in `assets/levels/` (`desert.ron`, `savanna.ron`, `suburbs.ron`, `city.ron`, `maze.ron`, `ocean.ron`) holding the timeline, enemy definitions, terrain profile and lighting per section. A level names the one that follows with `next`, and ends when its boss dies or its timeline reaches an `End` event. A `Flock` event spawns an optional leader and its members in a `Line`, `Vee` or `Cluster` formation; ground enemies can carry a `leap`. Enemy paths are `Straight`, `Sine`, `Weave`, `FromDepth`, `Ground`, `Submerge`, `Hold`, `Loop`, `Zigzag` and `Arc`; an enemy can also `dash`, `split` into another enemy, fire mines with a `fuse`, fly as a `locust` in its spawn wave's swarm (`cloud` sets how spread out it arrives, `lurk` hides the swarm in the grass until the ship is that close), `stoop` like a vulture, `snipe` from the grass with a laser like a poacher (`aim`, `beam`), and set its model `scale` and `tint`. A `PerkGate` event opens an upgrade gate, each section can set a `camera` framing (`pitch_deg`, `yaw_deg`, `zoom`), and a `Camera` event reframes it in between. The Sun Eater uses `boss`. The Chorus uses `herd_leader` with `name` for the health bar and a per-phase `trunk_laser` for the tendril beam. In Nightfall each `Defence` event schedules a warning and its attack together. The `Suburbs` biome uses the Watcher for its `Boss` event and `City` uses the Pulse. In `Maze`, the Cartographer guards the exit. The tunnel profile in `src/veyra/maze.rs` controls collision, enemy paths and the moving ribs drawn by `src/veyra/forms/labyrinth.rs`. In a `Portcullis` wave, `height` marks the centre of the gap. The next level is then handed over mid-flight: its clock starts at 0, its ground and `biome` are spliced in on the first terrain chunk boundary at least 96 units ahead, just out of sight. Checkpoints and Continue stay in the current level; the title screen starts a run in the level picked there (the desert by default). **F5** (debug builds only) reloads the current level's file and restarts from the current section, without recompiling. **F6** or **N** (debug builds only) ends the current level at once, to try the handoff; on a Mac keyboard the F-keys need **fn** held.
- **Automated screenshots** (debug builds or `--release --features capture`): `SPACESHOOTER_CAPTURE=1 cargo run` plays through the start of the level, saves three screenshots as `spaceshooter_capture_<n>.png` in the system temp folder, then exits. `SPACESHOOTER_CAPTURE_TIMES=10,45` sets the level times. `SPACESHOOTER_CAPTURE_LEVEL=suburbs` starts directly in Nightfall. Use `SPACESHOOTER_CAPTURE_LEVEL=city` for Veyra, `SPACESHOOTER_CAPTURE_LEVEL=maze` for Labyrinth or `SPACESHOOTER_CAPTURE_LEVEL=ocean` for Open Sea. Alternatively, `SPACESHOOTER_CAPTURE_HANDOFF=20` ends the desert at t=20 so the times count in the savanna, `SPACESHOOTER_CAPTURE_SECTION=4` then jumps to that section of the next level, `SPACESHOOTER_CAPTURE_BOSS_HP=0.3` sets the boss to that share of its health to show later phases, and `SPACESHOOTER_CAPTURE_FPS=1` logs the frame rate. `SPACESHOOTER_CAPTURE_MENU=4` photographs the title screen after four seconds instead of starting a level.
- **Graphics:** the outer rings use procedural models in `src/veyra/forms/frontier.rs`. Nightfall and Veyra use `src/veyra/forms.rs`. For imported models the source files are in `art/blender/` and the exported GLB models in `assets/models/`. A model is replaced by exporting a new `assets/models/<name>.glb`, with no code changes needed. Third-party assets are credited in [assets/CREDITS.md](assets/CREDITS.md).

## Releases

Push a version tag to build and publish a GitHub release for macOS (Apple
Silicon `.dmg`), Windows (`.zip`) and Linux (`.tar.gz`):

```sh
git tag v0.2.0 && git push origin v0.2.0
```

`.github/workflows/release.yml` builds each platform and runs
`packaging/package.sh`, which also works locally after
`cargo build --release` (`packaging/package.sh macos 0.2.0` writes `dist/`).
Running the workflow by hand builds the packages without a release. The macOS
app is only ad-hoc signed: the first time, open it with right-click > Open.

The app icon is drawn by `tools/make_icon.py`, which writes
`packaging/icon.png`, `icon.ico`, `AppIcon.icns` and the window icon
`assets/icon/icon.png`.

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

## License

The code is released under the [MIT License](LICENSE). Third-party assets keep their own licenses, listed in [assets/CREDITS.md](assets/CREDITS.md).
