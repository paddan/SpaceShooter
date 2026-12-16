# Enemy AI (leash mode) — design

## Intent

Let a language model command the enemy ships, the way the AI pilot already
lets one fly the player's ship. The enemies stop being a pure script and
play against the pilot as an opponent, whether a human or the AI pilot is
flying. Two models can be pitted against each other.

This first step is **leash mode**: every enemy keeps the path its level
file gives it as an anchor and may stray a bounded distance from it. A
later step may add **free mode** (see Non-goals) on the same machinery.

## Goals

- A title-screen choice **Enemy AI  <  OFF / profile  >** that cycles
  through OFF and the saved AI profiles (`~/.space_shooter/ai-profiles.json`,
  the same profiles the AI pilot uses). It works with **Start game** (human
  pilot) and with **Start AI run** (AI pilot), so two models can meet.
- The model is the **commander**. About once a second, when no request is
  pending, it gets a snapshot of the fight and returns orders. A local
  steering layer moves the enemies 120 times a second (every fixed tick)
  from the latest orders, so a slow model only updates tactics less often.
- Orders can make enemies press the pilot, flank above or below, pincer,
  hold back, evade player fire or simply follow their script; aim ahead of
  the target; and hold shots to fire together. Up to eight rules, checked
  40 times a second, switch orders the moment the situation changes.
- Fair by construction: enemies never fire more often or faster than the
  level and difficulty allow, never leave the playfield or pass through
  terrain, and never move more than the leash from their path.
- On a failed or timed-out request the enemies fall back to their scripts
  (orders reset to `follow`) and the commander retries after five seconds.
- A HUD line bottom right shows `ENEMY AI  <profile>   /   N orders   /   <status>`.
- Runs against an enemy AI are marked on the leaderboard as
  `<pilot> vs <profile>` and never set the manual high score.

## Non-goals

- **Free mode** (the level only decides who spawns where and when, the AI
  flies the rest). It needs a stay-time rule, a flight model per enemy and
  ground rules, and is a later step. Keep the leash length a single
  constant so free mode can grow from it.
- Bosses, boss parts and guardians stay scripted.
- Scripted set pieces stay scripted: dashers, locust swarms, stooping
  vultures, poachers, leaping ground beasts, every `Ground` and `Submerge`
  path, scattered flock members, and Veyra's `Defence` waves (portcullis
  walls with their marked gap, roots, divers, sentinels and wings).
- No new enemy abilities: no new patterns, no contact damage, no extra
  shots.
- Not available in MCP sessions (as for the AI pilot) or in capture runs
  unless a capture setting asks for it.

## Anti-goals

- Levels must stay recognisable: waves keep their shapes, flocks keep their
  formations. If a wave reads as a blob, the design has failed.
- The enemy AI must never make the game unwinnable or unfair: no shots from
  off screen, no shots faster or more frequent than the script, no enemies
  hidden in terrain.
- No credentials or raw model text in logs or UI (same rule as the pilot).

## Constraints from the code

- Enemy motion is a pure function of age (`path_pos` in `src/enemies.rs`),
  applied in `advance_enemies`, which then clamps to terrain (floor, roof,
  maze corridor lane). The leash offset is added to the path position
  *before* that clamp, so terrain handling stays in one place.
- Flock members are separate enemies, each on its own path offset by its
  formation slot (`src/flock.rs`), with jitter applied after
  `advance_enemies`. Swarm waves share a `SwarmMember` id.
- Firing is in `enemy_fire`: a due time from `start_delay` and `interval`
  scaled by difficulty and level, then `fire_pattern(..., target, ...)`
  aimed at the player.
- The AI pilot's runtime (`src/ui/ai.rs`): a `Flight` resource, a
  background `Job` thread per request, `PLAN_GAP` 1 s, `RETRY_GAP` 5 s,
  30 s timeout, rules via `src/ai/conditions.rs`, history via
  `src/ai/memory.rs`, model I/O via `ai::decide`.
- Plain enemies do not hurt the player on contact; only rams, dashers and
  locusts do. Pressing closer only shortens the flight time of their shots.

## Approaches

1. **Leash (chosen).** Paths stay as anchors; the AI adds a bounded offset
   per group and controls fire timing and aim. Small change, levels stay
   recognisable, fair by construction.
2. **Free.** The AI flies every enemy; the level only spawns them. Most
   opponent-like, but about three times the work: stay-time rule so enemies
   do not pile up, flight model per path type, ground and maze rules,
   per-level balancing. Deferred as a second step.
3. **Built-in enemy brain without a model.** Instant and offline, but not
   what was asked: the request is for "an AI" in the sense the game already
   uses (a model profile).

Patrik picked leash first, free mode possibly later.

## Design

### Who is controlled

An enemy is **controllable** when it is an `Enemy` with `EnemyBehaviour`,
is in the plane (`InPlane`), and is none of the exclusions above. Mark
Veyra's defence waves with a new `Scripted` marker component where
`veyra::release` spawns them; the other exclusions are recognised by their
existing components (`Boss`, `BossPart`, `Dasher`, `Locust`, `Stooper`,
`Poacher`, `Leaper`, `Scattered`) or path (`Ground`, `Submerge`). An enemy
arriving from depth becomes controllable once it is in the plane.

### Groups

Orders and offsets apply per **group** so formations and wave shapes
survive: a flock (flock id) is one group, else a swarm wave (`SwarmMember`
id), else the enemy alone. A group's position is the mean of its
controllable members' path positions. Every member of a group carries the
same offset.

### Orders (the model's answer)

One JSON object; omitted fields keep their defaults:

```json
{"do":"press","aggression":0.7,"target":"ship","lead":0.5,"volley":true,
 "orders":[{"who":"gunship","do":"flank_high"},{"who":"4294967301","do":"hold"}],
 "rules":[{"if":"overheated","then":{"do":"press","aggression":1}},
          {"if":"immune","then":{"volley":true,"lead":0}}]}
```

| Field | Range | Default | Meaning |
|---|---|---|---|
| `do` | order | `follow` | Order for every controllable group not named in `orders` |
| `orders` | up to 12 `{"who","do"}` | `[]` | `who` is an enemy id or kind (`def_id`) from the snapshot; later entries win; a group takes the order of its first named member |
| `aggression` | 0..1 | 0.5 | Share of the leash the offset may use |
| `target` | `ship` / `wingman` | `ship` | What orders steer towards and aimed shots aim at; `wingman` is the nearest wingman, falling back to the ship |
| `lead` | 0..1 | 0 | How far ahead of the target aimed shots go: 0 at its position, 1 at its predicted position when the shot arrives |
| `volley` | bool | false | Hold due shots until the next volley beat so they fire together |
| `rules` | up to 8 | `[]` | `{"if": condition, "then": {fields}}`, same grammar and facts as the pilot's rules; `then` may set any field above except `rules`, and `orders` replaces the list |

Orders (`do`), relative to the group's path position `p`, the target `s`
and leash length `L = LEASH * aggression`:

| Order | Wanted offset |
|---|---|
| `follow` | none (offset eases back to zero) |
| `press` | towards `s`, clamped to length `L` |
| `flank_high` | vertical, to `s.y + 3` |
| `flank_low` | vertical, to `s.y - 3` |
| `pincer` | groups alternate `flank_high` / `flank_low`, by group id parity |
| `hold` | `+L` in x (back, away from the ship), plus `evade` |
| `evade` | sideways away from the nearest player shot predicted to pass within 1.2 units in the next 0.4 s; otherwise none |

Parsing forgives what small models get wrong, as `parse_intent` does:
prose or `<think>` around the JSON, code fences, string numbers and
booleans, key case, values just outside their range (clamped), unknown
orders dropped. The last JSON object that makes a valid plan wins.

### Local steering (every fixed tick)

A new component `Leash { offset: Vec2 }` sits on every controllable enemy
while a commander runs, and is removed when it stops. A steering system in
`GameSet::Movement`, before `advance_enemies`, moves each group's offset
towards its wanted offset at most `LEASH_SPEED` units/s; the offset is never
longer than `LEASH`, and when aggression drops it eases in at `LEASH_SPEED`
until it is within `LEASH * aggression`. `advance_enemies` adds the offset to the path
position before its terrain clamp, and the result is also clamped to the
playfield (`PLAY_HALF_W`, `PLAY_HALF_H` minus the collider radius), so no
order can push an enemy off screen or into rock. In a maze corridor the
existing lane logic picks the lane after the offset.

Constants (tunable, in one place):

| Constant | Value | Why |
|---|---|---|
| `LEASH` | 3.0 units | Far enough to change a fight, short enough that waves keep their place (the field is ±16 by ±9) |
| `LEASH_SPEED` | 6.0 units/s | Slower than the ship (11), so enemies cannot snap onto it |
| `VOLLEY_BEAT` | 1.0 s | Longest a shot may be held |

### Fire control

In `enemy_fire`, for enemies with a `Leash` (and only while a commander
runs):

- **Never earlier.** The due time is computed exactly as today. A shot may
  only be delayed, never brought forward, and the next interval counts from
  when it actually fired, so the rate can only drop.
- **Volley.** With `volley` on, a due shot waits for the next volley beat
  (a shared clock that ticks every `VOLLEY_BEAT`), so every shot due within
  one beat leaves together. No shot waits longer than one beat.
- **Aim.** The aim point is the target's position plus its velocity times
  `lead` times the flight time (distance divided by the pattern's shot
  speed). The target's velocity comes from `PlanePos` (`curr - prev` over
  the tick). Patterns that ignore their target are unaffected.

### The commander runtime

A `Commander` resource mirrors `Flight`: profile, current orders, active
orders with rules applied and which rules fire, latest snapshot, job, time
asked, failure, number of orders, memory. It is inserted when play starts
from the menu with a profile chosen, and removed when the run returns to
the menu (Esc, end screen to title). It survives Continue after game over,
pause, section and level handoffs.

- **Snapshot.** The same snapshot the pilot gets (`playtest::snapshot`),
  plus per enemy `ai` (controllable), `group` and `offset`, plus
  `wingmen` positions and the current `orders`, `rules_firing` and
  `history`. Up to 16 enemies, nearest the ship first, controllable ones
  before others.
- **Model I/O.** Generalise `ai::decide` so the pilot and the commander
  share the HTTP, provider and envelope code, each with its own system
  prompt, list truncation and parser.
- **Prompt.** The commander's goal is the mirror of the pilot's: cost the
  pilot lives and keep its score low. It states the leash, that fire can
  only be delayed and aimed, what each order does, and the same facts list
  for rules. Overheated guns, low lives and the immunity window after a hit
  are named as moments worth exploiting.
- **History.** `Memory` records the commander's orders and how the pilot's
  score, lives, weapon level, graze and multiplier changed under each, so
  the model can learn what works. Generalise `Memory::record` to take any
  serialisable plan.
- **Rules.** Generalise `conditions::Rule` and `resolve` over the plan type
  so pilot intents and commander orders share one condition engine and one
  facts list (both read the same snapshot).
- **Failure.** On an invalid reply or timeout: orders reset to `follow`,
  the status shows the error, retry after `RETRY_GAP`; **R** retries sooner
  (it also retries the pilot when one runs).

### Title screen

A new `MenuChoice::EnemyAi` row below Difficulty: **Enemy AI  <  OFF  >**,
Left/Right or click cycles OFF and every saved profile by name. Profiles
are read when the menu opens; if the file cannot be read, only OFF is
offered. With no saved profiles the row reads
`Enemy AI   <  OFF  >   (create a profile under AI pilot)`. The choice
lasts for the session, like the ship choice. In an MCP session the row is
shown but stays OFF.

### HUD

A label bottom right, styled like the pilot's bottom-left label:
`ENEMY AI  <profile>   /   N orders   /   <do> agg 0.7 lead 0.5 volley  ...`,
or the error and `R retry`.

### Leaderboard and high score

`leaderboard::Entry` gets `enemy_ai: Option<String>` (`#[serde(default)]`,
so older boards still load). Boards show the pilot as `<pilot> vs <profile>`
when it is set. `record_high_score` skips runs with a commander, as it
skips AI pilot runs.

### Capture and demo

`SPACESHOOTER_CAPTURE_ENEMY_AI=<profile name>` (capture builds) starts the
capture run with that commander, so screenshots can show it. Testing uses
loopback fixture servers, as the pilot's tests do.

## Testing

- Steering: offset never exceeds `LEASH` and converges to
  `LEASH * aggression`; moves at most `LEASH_SPEED * dt` per tick, also when
  aggression drops; eases to zero on `follow`; members of one
  flock or wave get the same offset; result stays inside the playfield and
  out of terrain (floor, roof, maze corridor).
- Exclusions: bosses, dashers, locusts, stoopers, poachers, leapers,
  ground and submerged paths, scattered members and Veyra defence waves
  never get a `Leash`.
- Fire: with a commander, no enemy fires before its scripted due time;
  `volley` holds at most `VOLLEY_BEAT` and releases due shots together;
  `lead` aims ahead of a moving target and equals today's aim at 0.
- Parsing: the forgiving cases from the pilot's tests, plus unknown orders
  and over-long `orders` lists.
- Protocol: the commander's request goes out through each provider on a
  loopback fixture, with its own system prompt.
- Runtime: failure resets to `follow` and retries; leaving to the menu
  removes the commander and every `Leash`.
- Menu: the row cycles OFF and saved profiles; MCP keeps it OFF.
- Leaderboard: `vs` entries round-trip; old boards without the field load;
  a commander run does not set the manual high score.
- In the game: a capture run with a local fixture or local model where
  enemies visibly shift with the orders and the level still reads as the
  same level.

## Left to the builder

- Exact prompt wording and the snapshot field names beyond those above.
- Whether steering shares the pilot's snapshot when both run (one snapshot
  per three ticks is enough for rules).
- Where the volley clock lives and how the group id is encoded.
