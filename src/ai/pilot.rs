//! Real-time receding-horizon pilot that follows the model's tactical intent.
//!
//! Port of `tools/pilot.py`. It reads the same snapshot the playtest socket sends,
//! so the model and the pilot see one shared view of the game.
use crate::{core::PLAY_HALF_H, level::terrain::TERRAIN_CRASH_RADIUS, player::PlayerConfig};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{collections::HashMap, f32::consts::PI};

/// Tactics chosen by the model. The pilot keeps flying with the last valid intent.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Intent {
    /// Preferred horizontal line, -1 far back to 1 forward.
    pub x: f32,
    /// Preferred altitude while not hunting, -1 low to 1 high.
    pub y: f32,
    /// 0 holds the altitude, 1 lines up with the nearest enemy.
    pub hunt: f32,
    pub pickups: bool,
    pub fire: bool,
    pub parry: bool,
    /// Loadout to equip, by name from the snapshot's `loadouts`.
    pub loadout: Option<String>,
    /// Owned perk to equip, by name from `perks_owned`.
    pub perk: Option<String>,
    /// Perk badge to take at the next gate; the others in that gate are avoided.
    pub gate: Option<String>,
    /// Enemy to hunt, by id or kind from the snapshot; others are hunted when it is gone.
    pub target: Option<String>,
    /// 0 keeps a wide berth from bullets and enemies, 1 flies close (more graze).
    pub risk: f32,
    /// A field position [x, y] to fly to; replaces the x line and y altitude.
    pub waypoint: Option<[f32; 2]>,
    /// Weapon heat at which firing pauses to cool, 0.2 to 1.
    pub heat_limit: f32,
    /// Pickup kinds worth a detour; none means all.
    pub pickup_kinds: Option<Vec<String>>,
    /// Conditional overrides the pilot checks 40 times a second, in order.
    pub rules: Vec<super::conditions::Rule>,
}

impl Default for Intent {
    fn default() -> Self {
        Self {
            x: 0.,
            y: 0.,
            hunt: 0.8,
            pickups: true,
            fire: true,
            parry: true,
            loadout: None,
            perk: None,
            gate: None,
            target: None,
            risk: 0.5,
            waypoint: None,
            heat_limit: 0.82,
            pickup_kinds: None,
            rules: Vec::new(),
        }
    }
}

impl Intent {
    pub fn is_valid(&self) -> bool {
        self.x.is_finite()
            && self.y.is_finite()
            && self.hunt.is_finite()
            && self.x.abs() <= 1.
            && self.y.abs() <= 1.
            && (0. ..=1.).contains(&self.hunt)
            && (0. ..=1.).contains(&self.risk)
            && (0.2..=1.).contains(&self.heat_limit)
            && self.waypoint.is_none_or(|[x, y]| x.abs() <= 16. && y.abs() <= 9.)
            && self.rules.len() <= super::conditions::MAX_RULES
            && self.pickup_kinds.as_ref().is_none_or(|k| k.len() <= 12)
            && [&self.loadout, &self.perk, &self.gate, &self.target]
                .into_iter()
                .flatten()
                .chain(self.pickup_kinds.iter().flatten())
                .all(|n| !n.is_empty() && n.len() <= 40 && !n.chars().any(char::is_control))
    }

    /// Builds a plan from the known fields of one JSON object, forgiving what
    /// small models get wrong: numbers and booleans written as strings,
    /// "null" names, key case and values just outside their range (clamped).
    /// Rules that cannot be read are dropped, not the plan. `None` if the
    /// object has no known field or one cannot be read.
    pub fn from_fields(fields: serde_json::Map<String, Value>) -> Option<Intent> {
        Self::default().patched(fields, true)
    }

    /// This plan with `fields` laid over it. Rules are only read when `rules`.
    pub fn patched(&self, fields: serde_json::Map<String, Value>, rules: bool) -> Option<Intent> {
        const NUMBERS: [&str; 5] = ["x", "y", "hunt", "risk", "heat_limit"];
        const FLAGS: [&str; 3] = ["pickups", "fire", "parry"];
        const NAMES: [&str; 4] = ["loadout", "perk", "gate", "target"];
        let mut merged = serde_json::to_value(self).ok()?;
        let base = merged.as_object_mut()?;
        let mut known = 0;
        for (key, value) in fields {
            let key = key.trim().to_ascii_lowercase();
            let k = key.as_str();
            let value = match value {
                Value::String(text) if NUMBERS.contains(&k) => serde_json::from_str(text.trim()).ok()?,
                Value::String(text) if FLAGS.contains(&k) => Value::Bool(text.trim().eq_ignore_ascii_case("true")),
                Value::String(text)
                    if (NAMES.contains(&k) || k == "waypoint")
                        && matches!(text.trim().to_ascii_lowercase().as_str(), "" | "null" | "none") =>
                {
                    Value::Null
                }
                Value::String(text) if k == "pickup_kinds" => json!([text]),
                Value::Array(items) if k == "rules" && rules => {
                    Value::Array(items.into_iter().filter(|rule| super::conditions::Rule::check(rule, self)).collect())
                }
                _ if k == "rules" => continue,
                value if NUMBERS.contains(&k) || FLAGS.contains(&k) || NAMES.contains(&k) => value,
                value if matches!(k, "waypoint" | "pickup_kinds") => value,
                _ => continue,
            };
            known += 1;
            base.insert(key, value);
        }
        if known == 0 {
            return None;
        }
        let mut intent: Intent = serde_json::from_value(merged).ok()?;
        intent.x = intent.x.clamp(-1., 1.);
        intent.y = intent.y.clamp(-1., 1.);
        intent.hunt = intent.hunt.clamp(0., 1.);
        intent.risk = intent.risk.clamp(0., 1.);
        intent.heat_limit = intent.heat_limit.clamp(0.2, 1.);
        intent.waypoint = intent.waypoint.map(|[x, y]| [x.clamp(-16., 16.), y.clamp(-9., 9.)]);
        intent.rules.truncate(super::conditions::MAX_RULES);
        intent.is_valid().then_some(intent)
    }
    fn home_x(&self) -> f32 {
        self.waypoint.map_or(-10. + 5. * self.x, |[x, _]| x.clamp(-15., 15.))
    }
    fn altitude(&self) -> f32 {
        self.waypoint.map_or(vertical_limit() * self.y, |[_, y]| y)
    }
    /// Closest distance kept from bullets and beams.
    fn shot_margin(&self) -> f32 {
        0.9 - 0.6 * self.risk
    }
    /// Closest distance kept from enemies.
    fn enemy_margin(&self) -> f32 {
        0.75 - 0.5 * self.risk
    }
}

/// Controls for the next few fixed ticks. Axes are -1 to 1 at full speed.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Command {
    pub x: f32,
    pub y: f32,
    pub fire: bool,
    pub parry: bool,
}

const SPEED: f32 = 11.;
const HORIZON: f32 = 0.6;
/// Seconds before a tracking sight locks when the pilot starts to dodge it.
const LOCK_WARNING: f32 = crate::hunters::SNIPE_LOCK + 0.15;

fn vertical_limit() -> f32 {
    PLAY_HALF_H - PlayerConfig::default().edge_margin
}

/// A terrain row: x, floor, roof and an island (bottom, top) in a tunnel.
type Band = (f32, f32, Option<f32>, Option<(f32, f32)>);

/// `altitude` moved into the free band, or into the nearer lane around an island.
pub(crate) fn lane((_, floor, roof, island): Band, altitude: f32, margin: f32) -> f32 {
    let roof = roof.unwrap_or(vertical_limit() + margin);
    let fit = |lo: f32, hi: f32| {
        if hi - lo < 2. * margin {
            (lo + hi) * 0.5
        } else {
            altitude.clamp(lo + margin, hi - margin)
        }
    };
    let Some((bottom, top)) = island else {
        return fit(floor, roof);
    };
    let low = fit(floor, bottom);
    let high = fit(top, roof);
    if (low - altitude).abs() <= (high - altitude).abs() { low } else { high }
}

/// Distance from point (px, py) to the segment from (ax, ay) to (bx, by).
fn segment_distance(px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
    let (ux, uy) = (bx - ax, by - ay);
    let length = ux * ux + uy * uy;
    let along = if length > 0. {
        (((px - ax) * ux + (py - ay) * uy) / length).clamp(0., 1.)
    } else {
        0.
    };
    (px - ax - ux * along).hypot(py - ay - uy * along)
}

fn num(v: &Value) -> f32 {
    v.as_f64().unwrap_or(0.) as f32
}

fn pair(v: &Value) -> (f32, f32) {
    (num(&v[0]), num(&v[1]))
}

fn radius_or(v: &Value, fallback: f32) -> f32 {
    v["radius"]
        .as_f64()
        .filter(|r| *r > 0.)
        .map_or(fallback, |r| r as f32)
}

/// Minimum distance between two moving centres over a time interval.
pub(crate) fn clearance(dx: f32, dy: f32, vx: f32, vy: f32, duration: f32) -> f32 {
    let t = duration.min((-(dx * vx + dy * vy) / (vx * vx + vy * vy).max(1e-9)).max(0.));
    (dx + vx * t).hypot(dy + vy * t)
}

/// Meet a drifting item near the defensive line, without chasing it offscreen.
/// Returns (value, dx, dy, reach) relative to the ship.
fn reward_target(
    s: &Value,
    x: f32,
    y: f32,
    step: f32,
    intent: &Intent,
) -> Option<(f32, f32, f32, f32)> {
    let gate = intent.gate.as_deref();
    let (lives, graze) = (num(&s["lives"]), num(&s["graze"]));
    let chosen = chosen_gates(s, gate);
    s["pickups"]
        .as_array()?
        .iter()
        .filter_map(|item| {
            let kind = item["kind"].as_str().unwrap_or("");
            let wanted = chosen.contains(&&item["gate"]);
            if wanted && Some(kind) != gate {
                return None;
            }
            if !wanted
                && intent
                    .pickup_kinds
                    .as_ref()
                    .is_some_and(|kinds| !kinds.iter().any(|k| k.eq_ignore_ascii_case(kind)))
            {
                return None;
            }
            if matches!(kind, "ExtraLife" | "REPAIR") && lives >= 5.
                || matches!(kind, "Graze" | "SURGE") && graze >= 95.
            {
                return None;
            }
            let (a, b) = pair(&item["xy"]);
            let drift = num(&item["drift"]);
            // Begin lining up early enough to cross the vertical distance.
            let eta = (a - x) / (-drift).max(0.1);
            // A chosen gate badge is worth lining up for from afar.
            if a < -15. || a < x - 2. || !wanted && eta > 0.85 + (b - y).abs() / 9. {
                return None;
            }
            let value = match kind {
                _ if wanted => 8.,
                "ExtraLife" | "REPAIR" => 5.,
                "Weapon" | "ARSENAL" | "PLATING" => 4.,
                "MAGNET" => 3.,
                "Graze" | "SURGE" => 1.,
                _ => 2.,
            };
            let dx = a + drift * step - x;
            // Let the item approach instead of flying deep into the enemy wave.
            let intercept = dx.min((-9. - x).max(0.));
            Some((
                value - 0.18 * (b - y).abs() - eta.abs() * 0.4,
                intercept,
                b - y,
                num(&item["reach"]),
            ))
        })
        .max_by(|a, b| a.0.total_cmp(&b.0))
}

/// Gate ids that offer the badge the model asked for.
fn chosen_gates<'a>(s: &'a Value, gate: Option<&str>) -> Vec<&'a Value> {
    let Some(gate) = gate else { return Vec::new() };
    s["pickups"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default()
        .iter()
        .filter(|p| !p["gate"].is_null() && p["kind"].as_str() == Some(gate))
        .map(|p| &p["gate"])
        .collect()
}

/// One control decision. `previous` is the prior snapshot, for enemy velocities.
pub(crate) fn choose(s: &Value, previous: Option<&Value>, intent: &Intent) -> Command {
    let ship = &s["ship"];
    if ship.is_null() {
        return Command::default();
    }
    let (x, y) = pair(&ship["xy"]);
    let radius = radius_or(ship, 0.15);
    let old: HashMap<&str, (f32, f32)> = previous
        .and_then(|p| p["enemies"].as_array())
        .map(|list| {
            list.iter()
                .filter_map(|e| Some((e["id"].as_str()?, pair(&e["xy"]))))
                .collect()
        })
        .unwrap_or_default();
    let dt = previous.map_or(1., |p| (num(&s["time_s"]) - num(&p["time_s"])).max(0.01));
    let list = |key: &str| s[key].as_array().map(Vec::as_slice).unwrap_or_default();
    let in_plane = |e: &&Value| e["in_plane"].as_bool().unwrap_or(false);
    // Enemies the model picked to hunt, by id or kind.
    let marked: Vec<bool> = list("enemies")
        .iter()
        .filter(in_plane)
        .map(|e| {
            intent.target.as_deref().is_some_and(|t| {
                e["id"].as_str() == Some(t) || e["kind"].as_str().is_some_and(|k| k.eq_ignore_ascii_case(t))
            })
        })
        .collect();
    let enemies: Vec<[f32; 5]> = list("enemies")
        .iter()
        .filter(in_plane)
        .map(|e| {
            let (a, b) = pair(&e["xy"]);
            let id = e["id"].as_str().unwrap_or("");
            let (px, py) = old.get(id).copied().unwrap_or((a + 4. * dt, b));
            [
                a - x,
                b - y,
                (a - px) / dt,
                (b - py) / dt,
                radius_or(e, 0.6) + radius,
            ]
        })
        .collect();
    let bullets: Vec<[f32; 5]> = list("bullets")
        .iter()
        .map(|b| {
            let (a, c) = pair(&b["xy"]);
            let (u, v) = pair(&b["v"]);
            [a - x, c - y, u, v, radius_or(b, 0.15) + radius]
        })
        .collect();
    // Badges that share a gate with the wanted one must not be touched.
    let chosen = chosen_gates(s, intent.gate.as_deref());
    let badges: Vec<[f32; 5]> = list("pickups")
        .iter()
        .filter(|p| chosen.contains(&&p["gate"]) && p["kind"].as_str() != intent.gate.as_deref())
        .map(|p| {
            let (a, b) = pair(&p["xy"]);
            [
                a - x,
                b - y,
                num(&p["drift"]),
                0.,
                num(&p["reach"]) + radius,
            ]
        })
        .collect();
    // Beams that burn within the horizon, as segments relative to the ship,
    // with the width to keep clear of and when they start to burn. A sight
    // still tracking follows the ship, so it only counts just before it locks.
    let beams: Vec<([f32; 4], f32, f32)> = list("lasers")
        .iter()
        .filter_map(|l| {
            let soon = l["fires_in_s"].as_f64().map(|t| t as f32);
            let start = match l["phase"].as_str()? {
                "Firing" => 0.,
                "Locked" => soon.unwrap_or(0.),
                "Tracking" if soon? <= LOCK_WARNING => soon?,
                _ => return None,
            };
            let (a, b) = pair(&l["from"]);
            let (c, d) = pair(&l["to"]);
            Some(([a - x, b - y, c - x, d - y], num(&l["half_width"]) + radius, start))
        })
        .filter(|beam| beam.2 < HORIZON)
        .collect();
    let beam_gap = |dx: f32, dy: f32, t: f32| {
        beams
            .iter()
            .filter(|beam| t >= beam.2)
            .map(|([a, b, c, d], reach, _)| segment_distance(dx, dy, *a, *b, *c, *d) - reach)
            .fold(99., f32::min)
    };
    let stay = bullets
        .iter()
        .map(|&[a, b, u, v, r]| clearance(a, b, u, v, HORIZON) - r)
        .fold(99., f32::min)
        .min(beam_gap(0., 0., HORIZON));
    let close = enemies.iter().any(|&[a, b, ..]| a.hypot(b) < 4.);
    let step = if stay < intent.shot_margin() + 0.8 || close { 0.15 } else { 0.275 };
    let terrain: Vec<Band> = list("terrain")
        .iter()
        .map(|t| {
            let at = |i: usize| t[i].as_f64().map(|v| v as f32);
            (num(&t[0]), num(&t[1]), at(2), at(3).zip(at(4)))
        })
        .collect();
    let band_at = |level_x: f32| {
        terrain.first().map(|first| {
            let index = ((level_x - first.0) * 2.).round();
            terrain[(index.max(0.) as usize).min(terrain.len() - 1)]
        })
    };
    let ahead_marked = enemies.iter().zip(&marked).any(|(e, m)| *m && e[0] > 0.);
    let targets: Vec<(f32, f32)> = enemies
        .iter()
        .zip(&marked)
        .filter(|(e, m)| e[0] > 0. && (!ahead_marked || **m))
        .map(|(&[a, b, u, v, _], _)| (a, b + v * 0.7f32.min(a / (40. - u).max(15.))))
        .collect();
    let (shot_margin, enemy_margin) = (intent.shot_margin(), intent.enemy_margin());
    // Keep the wanted altitude inside the free band just ahead: in the maze
    // the tunnel bends and splits around islands.
    let scroll = num(&s["scroll_speed"]);
    let ahead = band_at(x + scroll * 0.5);
    let hold = ahead.map_or(intent.altitude(), |band| lane(band, intent.altitude(), 1.)) - y;
    let target = targets
        .iter()
        .min_by(|p, q| (p.0 + p.1.abs() * 1.5).total_cmp(&(q.0 + q.1.abs() * 1.5)));
    let reward = intent
        .pickups
        .then(|| reward_target(s, x, y, step, intent))
        .flatten();
    // Allow a closer approach to the floor or roof when lining up, while
    // retaining the full clearance around islands and the forward terrain check.
    let pursuing = reward.is_some() || (target.is_some() && intent.hunt > 0.);
    let vertical_margin = if pursuing { 0.15 } else { 0.85 };
    let approach = |dy: f32| {
        ahead.map_or(y + dy, |band| lane(band, y + dy, TERRAIN_CRASH_RADIUS + vertical_margin + 0.05)) - y
    };
    let aim = match target {
        // Limit the pull back to cruising altitude so distant targets stay in range.
        Some(&(_, dy)) => {
            intent.hunt * approach(dy) + (1. - intent.hunt).powi(3) * hold * 0.5
        }
        None => hold * 0.25,
    };
    let reward = reward.map(|(value, rx, ry, reach)| (value, rx, approach(ry), reach));
    let home = intent.home_x();

    let evaluate = |vx: f32, vy: f32| {
        // Fly one command, then allow for a stationary ship until replanning.
        let gap = |&[a, b, u, v, r]: &[f32; 5]| {
            clearance(a, b, u - vx, v - vy, step).min(clearance(
                a + (u - vx) * step,
                b + (v - vy) * step,
                u,
                v,
                HORIZON - step,
            )) - r
        };
        let shot = bullets.iter().map(gap).fold(99., f32::min);
        let enemy = enemies.iter().map(gap).fold(99., f32::min);
        let badge = badges.iter().map(gap).fold(99., f32::min);
        let mut hull = 99f32;
        let mut vertical = 99f32;
        let mut beam = 99f32;
        for i in 1..=12 {
            let t = i as f32 * HORIZON / 12.;
            let (dx, dy) = (vx * step.min(t), vy * step.min(t));
            beam = beam.min(beam_gap(dx, dy, t));
            let (_, floor, roof, island) = band_at(x + dx + scroll * t).unwrap_or((0., -99., None, None));
            let altitude = y + dy;
            let island_gap = island.map_or(99., |(bottom, top)| {
                if altitude < bottom {
                    bottom - altitude
                } else if altitude > top {
                    altitude - top
                } else {
                    -(altitude - bottom).min(top - altitude)
                }
            });
            vertical = vertical
                .min(altitude - floor - TERRAIN_CRASH_RADIUS)
                .min(roof.unwrap_or(f32::INFINITY) - altitude - TERRAIN_CRASH_RADIUS);
            hull = hull
                .min(island_gap - TERRAIN_CRASH_RADIUS)
                .min(15.5 - (x + dx).abs());
        }
        // Safety dominates aim. Prefer room to turn and the chosen line.
        let shot = shot.min(beam);
        let room = (hull - 0.85).min(vertical - vertical_margin);
        let risk = 1000. * (shot_margin - shot).max(0.).powi(2)
            + 500. * (-room).max(0.).powi(2)
            + 100. * (enemy_margin - enemy).max(0.).powi(2)
            + 5. * (shot_margin + 0.65 - shot).max(0.).powi(2)
            + 100. * (0.3 - badge).max(0.).powi(2);
        let mut cost = risk
            + (aim - vy * step).abs()
            + 0.6 * (x + vx * step - home).abs()
            + 0.04 * vx.hypot(vy);
        if let Some((_, rx, ry, reach)) = reward
            && (shot - shot_margin).min(room).min(enemy - enemy_margin) >= 0.
        {
            let distance = (rx - vx * step).hypot(ry - vy * step);
            cost -= 3. * (rx.hypot(ry) + 3.5 - (distance - 0.25 * reach).max(0.)).max(0.);
        }
        (cost, shot, hull.min(vertical), enemy)
    };

    let mut choices = vec![(0., 0.), (0., (aim / step).clamp(-SPEED, SPEED))];
    if let Some((_, rx, ry, _)) = reward {
        let scale = step.max(rx.hypot(ry) / SPEED);
        choices.push((rx / scale, ry / scale));
    }
    for speed in [5., SPEED] {
        for i in 0..16 {
            let angle = i as f32 * PI / 8.;
            choices.push((speed * angle.cos(), speed * angle.sin()));
        }
    }
    let mut best = (f32::INFINITY, (0., 0.));
    let limit = vertical_limit();
    for (vx, vy) in choices {
        // The playfield edge stops movement but is not itself a collision.
        let vy = vy.clamp((-limit - y) / step, (limit - y) / step);
        let cost = evaluate(vx, vy).0;
        if cost < best.0 {
            best = (cost, (vx, vy));
        }
    }
    let (vx, vy) = best.1;
    let (_, shot, hull, enemy) = evaluate(vx, vy);
    let fire = intent.fire
        && !targets.is_empty()
        && !s["overheated"].as_bool().unwrap_or(false)
        && num(&s["heat"]) < intent.heat_limit
        && shot.min(hull).min(enemy) > 0.;
    Command {
        x: vx / SPEED,
        y: vy / SPEED,
        fire,
        parry: intent.parry && stay < 0.1 && num(&s["graze"]) >= 50.,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::math::Vec2;
    use serde_json::json;

    /// The pilot alone flies the whole maze at scroll speed without touching
    /// a wall, whatever altitude the model asks for.
    #[test]
    fn flies_the_maze_tunnel_without_crashing() {
        use crate::level::{data::parse_level, terrain::{TERRAIN_CRASH_RADIUS, TerrainProfile}};
        use crate::player::{PlayerConfig, step_player};
        let level = parse_level(include_str!("../../assets/levels/maze.ron")).unwrap();
        let terrain = TerrainProfile::from_level(&level);
        let (cfg, speed, dt) = (PlayerConfig::default(), level.scroll_speed, 1. / 120.);
        for wanted in [-1., 0., 1.] {
            let intent = Intent { y: wanted, hunt: 0., pickups: false, ..Intent::default() };
            let (mut ship, mut command) = (Vec2::new(-10., 0.), Command::default());
            let mut crashes = vec![];
            for tick in 0..(250 * 120) {
                let distance = tick as f32 * dt * speed;
                if tick % 3 == 0 {
                    let rows: Vec<Value> = (-8..=20)
                        .map(|dx| {
                            let x = ship.x + dx as f32 * 0.5;
                            match terrain.band(distance + x) {
                                (f, r, Some((b, t))) => json!([x, f, r, b, t]),
                                (f, r, None) => json!([x, f, r]),
                            }
                        })
                        .collect();
                    let s = json!({"ship":{"xy":[ship.x, ship.y],"radius":0.15,"immune_s":0},
                        "enemies":[],"bullets":[],"pickups":[],"terrain":rows,
                        "scroll_speed":speed,"time_s":tick as f32 * dt,"heat":0,"graze":0});
                    command = choose(&s, None, &intent);
                }
                ship = step_player(ship, Vec2::new(command.x, command.y), false, dt, &cfg);
                if terrain.collides(distance + ship.x, ship.y, TERRAIN_CRASH_RADIUS)
                    && crashes.last().is_none_or(|last: &f32| distance - last > 2.)
                {
                    crashes.push(distance);
                }
            }
            assert!(crashes.is_empty(), "altitude {wanted}: crashed at {crashes:?}");
        }
    }

    #[test]
    fn hunts_the_chosen_target_and_respects_the_heat_limit() {
        let s = json!({"ship":{"xy":[-10,0],"radius":0.15,"immune_s":0},"bullets":[],"pickups":[],
            "terrain":[],"scroll_speed":4,"time_s":1,"heat":0.5,"graze":0,
            "enemies":[{"id":"1","kind":"skitterer","xy":[-2,4],"in_plane":true,"radius":0.5},
                       {"id":"2","kind":"boss","xy":[8,-4],"in_plane":true,"radius":1}]});
        let hunt = Intent { hunt: 1., ..Intent::default() };
        assert!(choose(&s, Some(&s), &hunt).y > 0.3, "the nearest enemy is above");
        let boss = Intent { target: Some("BOSS".into()), ..hunt.clone() };
        let command = choose(&s, Some(&s), &boss);
        assert!(command.y < -0.3 && command.fire, "{command:?}");
        let cool = Intent { heat_limit: 0.4, ..boss };
        assert!(!choose(&s, Some(&s), &cool).fire);
    }

    #[test]
    fn dodges_a_locked_sight_but_not_one_still_tracking_far_from_lock() {
        let mut s = json!({"ship":{"xy":[-10,0],"radius":0.15,"immune_s":0},"enemies":[],"bullets":[],
            "pickups":[],"terrain":[],"scroll_speed":4,"time_s":1,"heat":0,"graze":0,
            "lasers":[{"from":[5,-1],"to":[-40,2],"phase":"Locked","half_width":0.22,"fires_in_s":0.2}]});
        let intent = Intent { y: 0., hunt: 0., pickups: false, ..Intent::default() };
        let line = |y: f32| segment_distance(-10., y, 5., -1., -40., 2.);
        assert!(line(0.) < 0.01, "the beam runs through the ship");
        let command = choose(&s, None, &intent);
        let after = command.y * SPEED * 0.3;
        assert!(line(after) > 0.37 + 0.1, "{command:?} leaves the ship {} from the beam", line(after));
        assert!(!command.fire);

        s["lasers"][0]["phase"] = json!("Tracking");
        s["lasers"][0]["fires_in_s"] = json!(1.2);
        let calm = choose(&s, None, &intent);
        assert!(calm.y.abs() < 0.2, "{calm:?}");
    }

    fn scene() -> Value {
        let terrain: Vec<Value> = (-28..=0)
            .map(|x| json!([x as f32 / 2., -9., null]))
            .collect();
        json!({"ship":{"xy":[-10,0],"radius":0.15,"immune_s":0},"enemies":[],"bullets":[],
            "time_s":1,"scroll_speed":4,"heat":0,"overheated":false,"graze":0,"terrain":terrain})
    }

    fn fly(s: &Value) -> Command {
        choose(s, None, &Intent::default())
    }

    #[test]
    fn lines_up_and_collects_at_both_edges() {
        use crate::player::{PlayerConfig, step_player};

        let cfg = PlayerConfig::default();
        for target in [-8.45, 8.45] {
            for pickup in [false, true] {
                let mut s = scene();
                let mut ship = Vec2::new(-10., 0.);
                let mut reached = false;
                for tick in 0..80 {
                    let x = -4. - 4. * tick as f32 / 40.;
                    s["ship"]["xy"] = json!(ship.to_array());
                    if pickup {
                        s["pickups"] = json!([{"kind":"Weapon","xy":[x,target],"drift":-4,"reach":0.8}]);
                    } else {
                        s["enemies"] = json!([{"id":"a","xy":[5,target],"radius":0.35,"in_plane":true}]);
                    }
                    let cmd = fly(&s);
                    reached = if pickup {
                        ship.distance(Vec2::new(x, target)) < 0.8
                    } else {
                        cmd.fire && (ship.y - target).abs() < 0.35
                    };
                    if reached {
                        break;
                    }
                    for _ in 0..3 {
                        ship = step_player(ship, Vec2::new(cmd.x, cmd.y), false, 1. / 120., &cfg);
                        assert!(ship.y > -8.5);
                    }
                }
                assert!(reached, "pickup={pickup}, target={target}, ship={ship:?}");
            }
        }
    }

    #[test]
    fn crossing_projectile_overrides_aim() {
        let mut s = scene();
        s["enemies"] = json!([{"id":"1","xy":[5,0],"radius":0.5,"in_plane":true}]);
        s["bullets"] = json!([{"xy":[-8,0],"v":[-10,0],"radius":0.2}]);
        let cmd = fly(&s);
        assert!(cmd.y.abs() > 0.4);
        assert!(clearance(2., 0., -10. - 11. * cmd.x, -11. * cmd.y, 0.15) > 0.35);
        s["bullets"][0]["v"] = json!([10, 0]);
        let cmd = fly(&s);
        assert!(cmd.y.abs() < 1e-6);
        assert!(cmd.fire);
    }

    #[test]
    fn rising_floor_and_low_roof() {
        for direction in [1., -1.] {
            let mut s = scene();
            for t in s["terrain"].as_array_mut().unwrap() {
                if num(&t[0]) > -9. {
                    *t = if direction > 0. {
                        json!([t[0], 0, null])
                    } else {
                        json!([t[0], -9, 0])
                    };
                }
            }
            let cmd = fly(&s);
            assert!(cmd.y * direction - cmd.x > 0.);
        }
    }

    #[test]
    fn closing_enemy_and_hot_guns() {
        let mut s = scene();
        s["heat"] = json!(0.95);
        s["enemies"] = json!([{"id":"a","xy":[-8,0],"radius":0.8,"in_plane":true}]);
        let cmd = fly(&s);
        assert!(!cmd.fire);
        assert!(cmd.x.abs() + cmd.y.abs() > 0.);
    }

    #[test]
    fn wait_for_respawn() {
        assert_eq!(fly(&json!({"ship":null})), Command::default());
    }

    #[test]
    fn intercept_weapon_and_avoid_bullet_on_the_way() {
        let mut s = scene();
        s["pickups"] = json!([{"kind":"Weapon","xy":[-8,2],"drift":-4,"reach":0.8}]);
        assert!(fly(&s).y > 0.5);
        s["bullets"] = json!([{"xy":[-8,2],"v":[-10,0],"radius":0.25}]);
        let cmd = fly(&s);
        assert!(clearance(2., 2., -10. - 11. * cmd.x, -11. * cmd.y, 0.275) > 0.4);
    }

    #[test]
    fn skip_redundant_rewards() {
        let mut s = scene();
        s["lives"] = json!(5);
        s["graze"] = json!(100);
        s["pickups"] = json!([
            {"kind":"ExtraLife","xy":[-8,2],"drift":-4,"reach":0.8},
            {"kind":"Graze","xy":[-8,2],"drift":-4,"reach":0.8}
        ]);
        assert_eq!(fly(&s).y, 0.);
    }

    #[test]
    fn intent_moves_the_line_and_holds_fire() {
        let mut s = scene();
        s["enemies"] = json!([{"id":"1","xy":[10,0],"radius":0.5,"in_plane":true}]);
        let forward = Intent {
            x: 1.,
            fire: false,
            ..default_intent()
        };
        let cmd = choose(&s, None, &forward);
        assert!(cmd.x > 0.3);
        assert!(!cmd.fire);
        let high = Intent {
            y: 1.,
            hunt: 0.,
            ..default_intent()
        };
        assert!(choose(&s, None, &high).y > 0.3);
        s["pickups"] = json!([{"kind":"Weapon","xy":[-8,2],"drift":-4,"reach":0.8}]);
        s["enemies"] = json!([]);
        let skip = Intent {
            pickups: false,
            ..default_intent()
        };
        assert!(choose(&s, None, &skip).y.abs() < 0.1);
        assert!(
            !Intent {
                hunt: 2.,
                ..default_intent()
            }
            .is_valid()
        );
        let bad_name = Intent {
            perk: Some("x\n".into()),
            ..default_intent()
        };
        assert!(!bad_name.is_valid());
    }

    #[test]
    fn gate_choice_takes_the_wanted_badge_and_avoids_the_others() {
        let mut s = scene();
        s["pickups"] = json!([
            {"kind":"COOLANT","gate":3,"xy":[-6,4],"drift":-2,"reach":0.9},
            {"kind":"SEEKERS","gate":3,"xy":[-6,0],"drift":-2,"reach":0.9},
            {"kind":"MAGNET","gate":3,"xy":[-6,-4],"drift":-2,"reach":0.9}
        ]);
        for (wanted, sign) in [("COOLANT", 1.), ("MAGNET", -1.)] {
            let intent = Intent {
                gate: Some(wanted.into()),
                ..default_intent()
            };
            let cmd = choose(&s, None, &intent);
            assert!(cmd.y * sign > 0.5, "{wanted} {cmd:?}");
        }
    }

    fn default_intent() -> Intent {
        Intent::default()
    }
}
