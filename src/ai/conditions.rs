//! Conditional rules the model attaches to a plan, checked by the pilot every
//! tick so the ship reacts at once, long before the model answers again.
//!
//! A rule is `{"if": "lives <= 1 and bullets_near > 4", "then": {"x": -1}}`:
//! when the condition holds, `then` is laid over the plan. Rules apply in
//! order, so a later one wins. A condition is clauses joined by `and` and
//! `or` (`and` binds tighter); a clause is `name op value` with op one of
//! `< <= > >= == !=`, or a bare `name` / `not name` for yes-or-no facts.
use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use super::Intent;

/// Most rules a plan may carry.
pub const MAX_RULES: usize = 8;

/// Fixed ticks between rule checks, for the pilot and the commander alike
/// (40 a second at 120 Hz).
pub(crate) const RULE_TICKS: u32 = 3;

/// Distance from the ship within which a bullet counts as near.
const NEAR: f32 = 4.;

/// Facts a condition can test, with what each means, for the prompt.
pub const FACTS: [(&str, &str); 22] = [
    ("lives", "lives left"),
    ("score", "score"),
    ("multiplier", "score multiplier"),
    ("weapon_level", "weapon level 1-6"),
    ("heat", "weapon heat 0-1"),
    ("overheated", "guns locked to cool"),
    ("graze", "graze meter 0-100"),
    ("shield", "PLATING shield up"),
    ("immune", "immune after a hit"),
    ("time_s", "level time"),
    ("section", "level section"),
    ("level", "level id"),
    ("ship_x", "ship x"),
    ("ship_y", "ship y"),
    ("enemies", "enemies in play"),
    ("bullets", "enemy bullets"),
    ("bullets_near", "enemy bullets within 4"),
    ("boss", "a boss is in play"),
    ("boss_hp", "boss health 0-1"),
    ("laser", "worst laser: none, tracking, locked or firing"),
    ("gate", "perk gate badges on screen"),
    ("loadout", "equipped loadout"),
];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Rule {
    #[serde(rename = "if")]
    pub when: String,
    pub then: serde_json::Map<String, Value>,
}

/// A plan the model returns, with rules laid over it while they hold. The
/// pilot's `Intent` and the commander's `Orders` share one rule engine.
pub(crate) trait Plan: Clone + Serialize {
    /// This plan with `fields` laid over it. Rules are only read when `rules`.
    fn patched(&self, fields: Map<String, Value>, rules: bool) -> Option<Self>;
    fn rules(&self) -> &[Rule];
    fn with_rules(self, rules: Vec<Rule>) -> Self;
}

impl Plan for Intent {
    fn patched(&self, fields: Map<String, Value>, rules: bool) -> Option<Self> {
        Intent::patched(self, fields, rules)
    }
    fn rules(&self) -> &[Rule] {
        &self.rules
    }
    fn with_rules(mut self, rules: Vec<Rule>) -> Self {
        self.rules = rules;
        self
    }
}

impl Rule {
    /// Whether `rule` is a rule that can go on top of `base`: its
    /// condition reads and its overrides make a valid plan.
    pub fn check<P: Plan>(rule: &Value, base: &P) -> bool {
        Self::read(rule, base).is_some()
    }

    /// The rule in `rule` when it passes [`Rule::check`].
    pub fn read<P: Plan>(rule: &Value, base: &P) -> Option<Rule> {
        let rule = serde_json::from_value::<Rule>(normalise(rule.clone())).ok()?;
        (rule.when.len() <= 200 && parse(&rule.when).is_some() && base.patched(rule.then.clone(), false).is_some())
            .then_some(rule)
    }
}

/// Lets `"If"` and `"Then"` through as `if` and `then`.
fn normalise(rule: Value) -> Value {
    match rule {
        Value::Object(fields) => {
            Value::Object(fields.into_iter().map(|(k, v)| (k.trim().to_ascii_lowercase(), v)).collect())
        }
        other => other,
    }
}

#[derive(Clone, Debug, PartialEq)]
enum Fact {
    Num(f32),
    Text(String),
    Missing,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Op {
    Lt,
    Le,
    Gt,
    Ge,
    Eq,
    Ne,
}

#[derive(Clone, Debug, PartialEq)]
struct Clause {
    fact: String,
    op: Op,
    value: Fact,
}

/// Alternatives of clauses that must all hold.
type Condition = Vec<Vec<Clause>>;

fn parse(text: &str) -> Option<Condition> {
    let text = text.replace("&&", " and ").replace("||", " or ");
    let mut any = vec![];
    for alternative in split_words(&text, "or") {
        let mut all = vec![];
        for clause in split_words(&alternative, "and") {
            all.push(parse_clause(clause.trim())?);
        }
        any.push(all);
    }
    (!any.is_empty()).then_some(any)
}

/// Splits on `word` standing alone, ignoring case.
fn split_words(text: &str, word: &str) -> Vec<String> {
    let mut parts = vec![String::new()];
    for token in text.split_whitespace() {
        if token.eq_ignore_ascii_case(word) {
            parts.push(String::new());
        } else {
            let last = parts.last_mut().unwrap();
            if !last.is_empty() {
                last.push(' ');
            }
            last.push_str(token);
        }
    }
    parts
}

fn parse_clause(text: &str) -> Option<Clause> {
    const OPS: [(&str, Op); 7] = [
        ("<=", Op::Le),
        (">=", Op::Ge),
        ("==", Op::Eq),
        ("!=", Op::Ne),
        ("<", Op::Lt),
        (">", Op::Gt),
        ("=", Op::Eq),
    ];
    let known = |name: &str| {
        let name = name.trim().to_ascii_lowercase();
        FACTS.iter().any(|(fact, _)| *fact == name).then_some(name)
    };
    for (symbol, op) in OPS {
        if let Some((left, right)) = text.split_once(symbol) {
            let right = right.trim().trim_matches(|c| c == '"' || c == '\'');
            let value = match right.parse::<f32>() {
                Ok(n) if n.is_finite() => Fact::Num(n),
                _ if !right.is_empty() && right.len() <= 40 => Fact::Text(right.to_ascii_lowercase()),
                _ => return None,
            };
            return Some(Clause { fact: known(left)?, op, value });
        }
    }
    // A bare fact is true when it is a non-zero number; `not` flips it.
    let (negated, name) = match text.split_once(char::is_whitespace) {
        Some((not, name)) if not.eq_ignore_ascii_case("not") => (true, name),
        _ => (false, text),
    };
    Some(Clause { fact: known(name)?, op: if negated { Op::Eq } else { Op::Ne }, value: Fact::Num(0.) })
}

/// What the conditions can see in one snapshot.
pub(crate) struct Facts(HashMap<&'static str, Fact>);

impl Facts {
    pub fn read(s: &Value) -> Self {
        let num = |v: &Value| v.as_f64().map_or(Fact::Missing, |n| Fact::Num(n as f32));
        let flag = |b: bool| Fact::Num(if b { 1. } else { 0. });
        let text = |v: &Value| v.as_str().map_or(Fact::Missing, |t| Fact::Text(t.to_ascii_lowercase()));
        let list = |key: &str| s[key].as_array().map(Vec::as_slice).unwrap_or_default();
        let ship = s["ship"]["xy"].as_array();
        let at = |i: usize| ship.and_then(|xy| xy.get(i)).and_then(Value::as_f64).unwrap_or(0.) as f32;
        let near = list("bullets")
            .iter()
            .filter(|b| {
                let xy = &b["xy"];
                let (x, y) = (xy[0].as_f64().unwrap_or(99.) as f32, xy[1].as_f64().unwrap_or(99.) as f32);
                (x - at(0)).hypot(y - at(1)) < NEAR
            })
            .count();
        let laser = list("lasers")
            .iter()
            .filter_map(|l| match l["phase"].as_str()? {
                "Firing" => Some(3),
                "Locked" => Some(2),
                "Tracking" => Some(1),
                _ => None,
            })
            .max()
            .map_or("none", |worst| ["none", "tracking", "locked", "firing"][worst]);
        let boss = !s["boss_hp_fraction"].is_null() || list("enemies").iter().any(|e| e["kind"] == "boss");
        let facts = [
            ("lives", num(&s["lives"])),
            ("score", num(&s["score"])),
            ("multiplier", num(&s["multiplier"])),
            ("weapon_level", num(&s["weapon_level"])),
            ("heat", num(&s["heat"])),
            ("overheated", flag(s["overheated"].as_bool().unwrap_or(false))),
            ("graze", num(&s["graze"])),
            ("shield", flag(s["shield"].as_bool().unwrap_or(false))),
            ("immune", flag(s["ship"]["immune_s"].as_f64().unwrap_or(0.) > 0.)),
            ("time_s", num(&s["time_s"])),
            ("section", num(&s["section"])),
            ("level", text(&s["level"])),
            ("ship_x", if ship.is_some() { Fact::Num(at(0)) } else { Fact::Missing }),
            ("ship_y", if ship.is_some() { Fact::Num(at(1)) } else { Fact::Missing }),
            ("enemies", Fact::Num(list("enemies").iter().filter(|e| e["in_plane"] == true).count() as f32)),
            ("bullets", Fact::Num(list("bullets").len() as f32)),
            ("bullets_near", Fact::Num(near as f32)),
            ("boss", flag(boss)),
            ("boss_hp", num(&s["boss_hp_fraction"])),
            ("laser", Fact::Text(laser.into())),
            ("gate", flag(list("pickups").iter().any(|p| !p["gate"].is_null()))),
            ("loadout", text(&s["loadout"])),
        ];
        Self(facts.into_iter().collect())
    }

    fn holds(&self, clause: &Clause) -> bool {
        let Some(fact) = self.0.get(clause.fact.as_str()) else {
            return false;
        };
        match (fact, &clause.value) {
            (Fact::Num(a), Fact::Num(b)) => match clause.op {
                Op::Lt => a < b,
                Op::Le => a <= b,
                Op::Gt => a > b,
                Op::Ge => a >= b,
                Op::Eq => a == b,
                Op::Ne => a != b,
            },
            (Fact::Text(a), Fact::Text(b)) => match clause.op {
                Op::Eq => a == b,
                Op::Ne => a != b,
                _ => false,
            },
            // "boss_hp < 0.3" without a boss, or a word compared with a number.
            _ => false,
        }
    }

    fn met(&self, condition: &Condition) -> bool {
        condition.iter().any(|all| all.iter().all(|clause| self.holds(clause)))
    }
}

/// The plan to act on right now: the rules whose conditions hold, laid over
/// `plan` in order, and their positions in its rules.
pub(crate) fn resolve<P: Plan>(plan: &P, s: &Value) -> (P, Vec<usize>) {
    if plan.rules().is_empty() {
        return (plan.clone(), vec![]);
    }
    let facts = Facts::read(s);
    let mut active = plan.clone();
    let mut fired = vec![];
    for (i, rule) in plan.rules().iter().enumerate() {
        if parse(&rule.when).is_some_and(|condition| facts.met(&condition))
            && let Some(next) = active.patched(rule.then.clone(), false)
        {
            active = next;
            fired.push(i);
        }
    }
    (active.with_rules(plan.rules().to_vec()), fired)
}

impl Intent {
    /// The plan to fly right now; see [`resolve`].
    pub fn resolve(&self, s: &Value) -> (Intent, Vec<usize>) {
        resolve(self, s)
    }
}

/// The facts for the prompt, one per line.
pub fn fact_list() -> String {
    FACTS.iter().map(|(name, meaning)| format!("{name} ({meaning})")).collect::<Vec<_>>().join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn state() -> Value {
        json!({"lives":1,"score":900,"heat":0.4,"graze":60,"level":"savanna","loadout":"PULSE+LANCE",
            "ship":{"xy":[-10,0],"immune_s":0},"boss_hp_fraction":0.2,
            "enemies":[{"kind":"boss","in_plane":true}],
            "bullets":[{"xy":[-9,1]},{"xy":[5,5]}],
            "lasers":[{"phase":"Tracking"},{"phase":"Locked"}],"pickups":[]})
    }

    #[test]
    fn conditions_read_the_game() {
        let facts = Facts::read(&state());
        for (text, expected) in [
            ("lives <= 1", true),
            ("lives > 1", false),
            ("boss and boss_hp < 0.3", true),
            ("not boss", false),
            ("laser == locked", true),
            ("laser = 'firing' or bullets_near >= 1", true),
            ("level == SAVANNA && heat < 0.5", true),
            ("gate", false),
            ("bullets_near > 1", false),
            ("loadout != pulse+lance", false),
        ] {
            assert_eq!(facts.met(&parse(text).unwrap()), expected, "{text}");
        }
        let calm = Facts::read(&json!({"lives":3}));
        assert!(!calm.met(&parse("boss_hp < 0.5").unwrap()), "no boss, no boss_hp");
        for bad in ["altitude > 3", "lives >", "", "lives <= 1 and", "speed"] {
            assert!(parse(bad).is_none(), "{bad}");
        }
    }

    #[test]
    fn rules_override_the_plan_in_order_while_they_hold() {
        let mut plan = Intent::from_fields(
            json!({"x":0.5,"hunt":0.9,"rules":[
                {"if":"lives <= 1","then":{"x":-1,"risk":0.1,"loadout":"PULSE+WAVE"}},
                {"if":"boss_hp < 0.3","then":{"hunt":1,"target":"boss"}},
                {"if":"lives > 3","then":{"x":1}},
                {"if":"bogus > 1","then":{"x":1}},
                {"if":"lives < 2","then":{"x":7,"rules":[]}},
                {"if":"lives < 2","then":{"y":"high"}}
            ]})
            .as_object()
            .unwrap()
            .clone(),
        )
        .unwrap();
        // The unreadable condition and the bad override are dropped; the
        // nested rules are ignored and x clamps.
        assert_eq!(plan.rules.len(), 4);
        let (active, fired) = plan.resolve(&state());
        assert_eq!(fired, vec![0, 1, 3]);
        assert_eq!((active.x, active.risk, active.hunt), (1., 0.1, 1.));
        assert_eq!(active.target.as_deref(), Some("boss"));
        assert_eq!(active.loadout.as_deref(), Some("PULSE+WAVE"));
        plan.rules.truncate(2);
        let (quiet, fired) = plan.resolve(&json!({"lives":3}));
        assert!(fired.is_empty());
        assert_eq!((quiet.x, quiet.hunt), (0.5, 0.9));
    }
}
