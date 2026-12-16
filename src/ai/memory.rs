//! Short rolling game context: the model's recent plans and what happened after each.
use serde::Serialize;
use serde_json::{Map, Value, json};
use std::collections::VecDeque;

/// Plans kept. Each adds roughly 30 tokens to a request.
const KEEP: usize = 5;

/// Counters compared before and after a plan.
const TRACKED: [(&str, &str); 5] = [
    ("score", "score"),
    ("lives", "lives"),
    ("weapon", "weapon_level"),
    ("graze", "graze"),
    ("multiplier", "multiplier"),
];

#[derive(Default)]
pub(crate) struct Memory {
    turns: VecDeque<(Value, Value)>,
}

fn summary(s: &Value) -> Value {
    let mut out = Map::new();
    out.insert("t".into(), s["time_s"].clone());
    for (name, key) in TRACKED {
        out.insert(name.into(), s[key].clone());
    }
    out.insert(
        "perks".into(),
        json!(s["perks_owned"].as_array().map_or(0, Vec::len)),
    );
    Value::Object(out)
}

fn round(v: f64) -> Value {
    json!((v * 10.).round() / 10.)
}

impl Memory {
    /// Remembers a plan that takes effect at snapshot `now`.
    pub fn record(&mut self, plan: &impl Serialize, now: &Value) {
        let mut plan = serde_json::to_value(plan).unwrap_or_default();
        if let Some(fields) = plan.as_object_mut() {
            fields.retain(|_, v| !v.is_null());
            // The current rules are in the request already; count them here.
            let rules = fields.remove("rules").and_then(|r| r.as_array().map(Vec::len)).unwrap_or(0);
            if rules > 0 {
                fields.insert("rules".into(), json!(rules));
            }
        }
        self.turns.push_back((plan, summary(now)));
        while self.turns.len() > KEEP {
            self.turns.pop_front();
        }
    }

    /// Oldest first: each plan, how long it ran and the changes it saw. Zero changes are left out.
    pub fn history(&self, now: &Value) -> Value {
        let now = summary(now);
        let ends = self.turns.iter().skip(1).map(|t| &t.1).chain([&now]);
        let turns = self.turns.iter().zip(ends).map(|((plan, start), end)| {
            let delta =
                |key: &str| end[key].as_f64().unwrap_or(0.) - start[key].as_f64().unwrap_or(0.);
            let mut entry = Map::new();
            entry.insert("plan".into(), plan.clone());
            entry.insert("for_s".into(), round(delta("t")));
            for key in TRACKED.iter().map(|t| t.0).chain(["perks"]) {
                let change = delta(key);
                if change.abs() >= 0.05 {
                    entry.insert(key.into(), round(change));
                }
            }
            Value::Object(entry)
        });
        Value::Array(turns.collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::Intent;

    fn state(t: f64, score: u64, lives: u8) -> Value {
        json!({"time_s":t,"score":score,"lives":lives,"weapon_level":2,"graze":10.0,
            "multiplier":1.5,"perks_owned":["COOLANT"]})
    }

    #[test]
    fn history_reports_what_each_plan_led_to() {
        let mut memory = Memory::default();
        assert_eq!(memory.history(&state(0., 0, 3)), json!([]));
        let forward = Intent {
            x: 1.,
            gate: Some("SEEKERS".into()),
            ..Intent::default()
        };
        memory.record(&forward, &state(1., 100, 3));
        memory.record(&Intent::default(), &state(2.5, 400, 2));
        let history = memory.history(&state(3.0, 450, 2));
        assert_eq!(history[0]["plan"]["x"], 1.0);
        assert_eq!(history[0]["plan"]["gate"], "SEEKERS");
        assert!(history[0]["plan"].get("loadout").is_none());
        assert_eq!(history[0]["for_s"], 1.5);
        assert_eq!(history[0]["score"], 300.0);
        assert_eq!(history[0]["lives"], -1.0);
        assert!(history[0].get("weapon").is_none());
        assert_eq!(history[1]["score"], 50.0);
        assert!(history[1].get("lives").is_none());
        for i in 0..10 {
            memory.record(&Intent::default(), &state(4. + i as f64, 500, 2));
        }
        assert_eq!(
            memory
                .history(&state(20., 500, 2))
                .as_array()
                .unwrap()
                .len(),
            KEEP
        );
    }
}
