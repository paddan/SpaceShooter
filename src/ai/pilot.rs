//! Real-time receding-horizon pilot that follows the model's tactical intent.
//!
//! Port of `tools/pilot.py`. It reads the same snapshot the playtest socket sends,
//! so the model and the pilot see one shared view of the game.
use serde::{Deserialize, Serialize};
use serde_json::Value;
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
            && [&self.loadout, &self.perk, &self.gate]
                .into_iter()
                .flatten()
                .all(|n| !n.is_empty() && n.len() <= 40 && !n.chars().any(char::is_control))
    }
    fn home_x(&self) -> f32 {
        -10. + 5. * self.x
    }
    fn altitude(&self) -> f32 {
        7. * self.y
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
    gate: Option<&str>,
) -> Option<(f32, f32, f32, f32)> {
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
    let enemies: Vec<[f32; 5]> = list("enemies")
        .iter()
        .filter(|e| e["in_plane"].as_bool().unwrap_or(false))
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
    let step = if stay < 1.4 || close { 0.15 } else { 0.275 };
    let terrain: Vec<(f32, f32, Option<f32>)> = list("terrain")
        .iter()
        .map(|t| (num(&t[0]), num(&t[1]), t[2].as_f64().map(|v| v as f32)))
        .collect();
    let targets: Vec<(f32, f32)> = enemies
        .iter()
        .filter(|e| e[0] > 0.)
        .map(|&[a, b, u, v, _]| (a, b + v * 0.7f32.min(a / (40. - u).max(15.))))
        .collect();
    let hold = intent.altitude() - y;
    let aim = match targets
        .iter()
        .min_by(|p, q| (p.0 + p.1.abs() * 1.5).total_cmp(&(q.0 + q.1.abs() * 1.5)))
    {
        Some(&(_, dy)) => intent.hunt * dy + (1. - intent.hunt) * hold * 0.5,
        None => hold * 0.25,
    };
    let reward = intent
        .pickups
        .then(|| reward_target(s, x, y, step, intent.gate.as_deref()))
        .flatten();
    let scroll = num(&s["scroll_speed"]);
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
        let mut beam = 99f32;
        for i in 1..=12 {
            let t = i as f32 * HORIZON / 12.;
            let (dx, dy) = (vx * step.min(t), vy * step.min(t));
            beam = beam.min(beam_gap(dx, dy, t));
            let (floor, roof) = terrain.first().map_or((-99., None), |first| {
                let index = ((x + dx + scroll * t - first.0) * 2.).round();
                let sample = terrain[(index.max(0.) as usize).min(terrain.len() - 1)];
                (sample.1, sample.2)
            });
            let altitude = y + dy;
            hull = hull
                .min(altitude - floor - 0.5)
                .min(roof.unwrap_or(9.) - altitude - 0.5)
                .min(15.5 - (x + dx).abs())
                .min(8.5 - altitude.abs());
        }
        // Safety dominates aim. Prefer room to turn and the chosen line.
        let shot = shot.min(beam);
        let risk = 1000. * (0.6 - shot).max(0.).powi(2)
            + 500. * (0.85 - hull).max(0.).powi(2)
            + 100. * (0.5 - enemy).max(0.).powi(2)
            + 5. * (1.25 - shot).max(0.).powi(2)
            + 100. * (0.3 - badge).max(0.).powi(2);
        let mut cost = risk
            + (aim - vy * step).abs()
            + 0.6 * (x + vx * step - home).abs()
            + 0.04 * vx.hypot(vy);
        if let Some((_, rx, ry, reach)) = reward
            && (shot - 0.6).min(hull - 0.85).min(enemy - 0.5) >= 0.
        {
            let distance = (rx - vx * step).hypot(ry - vy * step);
            cost -= 3. * (rx.hypot(ry) + 3.5 - (distance - 0.25 * reach).max(0.)).max(0.);
        }
        (cost, shot, hull, enemy)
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
    for (vx, vy) in choices {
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
        && num(&s["heat"]) < 0.82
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
    use serde_json::json;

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
