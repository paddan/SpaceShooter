# SpaceShooter

A horizontally scrolling 2.5D shoot'em'up for macOS, written in Rust with [Bevy](https://bevyengine.org/) 0.20. The proof of concept is one level (the desert), and the main mechanics are graze, parry, rescuable wingmen and terrain you can crash into.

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
| Start the game from the menu | Enter | – | – |
| Fullscreen | Cmd+F | – | – |

The game pauses automatically when the window loses focus or a gamepad is disconnected.
The pointer is captured during play. Escape pauses and releases it, and pressing Escape again resumes and captures it. Victory and game over also release the pointer.

**Graze and parry.** Fly close to an enemy bullet to earn graze charge. Focus shows the white hitbox and the cyan graze ring. At 50% charge, wait until enemy bullets are near the ship and press Parry to send them back. A lightning pickup adds 25% charge.

**Pickups.** The double chevrons upgrade the weapon, the lightning bolt charges graze, and the plus sign grants an extra life. The six weapons are Pulse, Trident, Fan, Twin Lance, Crossfire and Storm.

## Development

```bash
cargo test
```

```bash
cargo clippy --all-targets
```

- **Level data:** `assets/levels/desert.ron` holds the timeline, enemy definitions, terrain profile and lighting per section. **F5** (debug builds only) reloads the file and restarts from the current section, without recompiling.
- **Automated screenshots** (debug builds only): `SPACESHOOTER_CAPTURE=1 cargo run` plays through the start of the level, saves three screenshots as `spaceshooter_capture_<n>.png` in the system temp folder, then exits.
- **Graphics:** the source files are in `art/blender/` and the exported GLB models in `assets/models/`. A model is replaced by exporting a new `assets/models/<name>.glb`, with no code changes needed. Third-party assets are credited in [assets/CREDITS.md](assets/CREDITS.md).

## Structure

| Folder | Contents |
|---|---|
| `src/core` | Shared types (`PlanePos`, `Collider`), geometry, camera fit |
| `src/combat` | Bullets, weapons, bullet patterns, hit detection |
| `src/mechanics` | Lives, score, graze, parry, powerups, wingmen |
| `src/level` | Level data, timeline and checkpoints, terrain profile |
| `src/render` | Scene, lighting, models, terrain mesh |
| `src/ui` | Temporary HUD and menus (replaced in Task 16) |
| `assets/` | Level data, GLB models, textures, skies |
| `art/` | Blender files and preview images |
| `docs/` | Design and implementation plan |
