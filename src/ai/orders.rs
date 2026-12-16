//! What the enemy commander answers: one order for every group, a few named
//! exceptions, how hard to press, who to aim at, and rules that switch the
//! orders while they hold (the same engine as the pilot's, see `conditions`).
use super::conditions::{MAX_RULES, Plan, Rule};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// Most named assignments one answer may carry.
pub const MAX_ASSIGNMENTS: usize = 12;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Order {
    Follow,
    Press,
    FlankHigh,
    FlankLow,
    Pincer,
    Hold,
    Evade,
}

impl Order {
    fn parse(text: &str) -> Option<Self> {
        serde_json::from_value(Value::String(text.trim().to_ascii_lowercase())).ok()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Target {
    Ship,
    Wingman,
}

impl Target {
    fn parse(text: &str) -> Option<Self> {
        serde_json::from_value(Value::String(text.trim().to_ascii_lowercase())).ok()
    }
}

/// An order for the enemies called `who`: an enemy id or a kind.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Assignment {
    pub who: String,
    #[serde(rename = "do")]
    pub order: Order,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Orders {
    /// Order for every group not named in `orders`.
    #[serde(rename = "do")]
    pub default: Order,
    pub orders: Vec<Assignment>,
    /// Share of the leash the offset may use, 0..1.
    pub aggression: f32,
    pub target: Target,
    /// How far ahead of the target aimed shots go, 0..1.
    pub lead: f32,
    /// Hold due shots to the next volley beat so they leave together.
    pub volley: bool,
    pub rules: Vec<Rule>,
}

impl Default for Orders {
    fn default() -> Self {
        Self {
            default: Order::Follow,
            orders: Vec::new(),
            aggression: 0.5,
            target: Target::Ship,
            lead: 0.,
            volley: false,
            rules: Vec::new(),
        }
    }
}

fn valid_name(name: &str) -> bool {
    !name.is_empty() && name.len() <= 40 && !name.chars().any(char::is_control)
}

/// One `{"who","do"}` entry, or `None` when it cannot be read.
fn assignment(entry: Value) -> Option<Assignment> {
    let fields: Map<String, Value> =
        entry.as_object()?.iter().map(|(k, v)| (k.trim().to_ascii_lowercase(), v.clone())).collect();
    let who = match fields.get("who")? {
        Value::String(text) => text.trim().to_owned(),
        Value::Number(id) => id.to_string(),
        _ => return None,
    };
    let order = Order::parse(fields.get("do")?.as_str()?)?;
    valid_name(&who).then_some(Assignment { who, order })
}

impl Orders {
    /// Builds orders from the known fields of one JSON object, forgiving what
    /// small models get wrong (see [`Plan::patched`]). `None` if the object
    /// has no known field or one cannot be read.
    pub fn from_fields(fields: Map<String, Value>) -> Option<Orders> {
        Self::default().patched(fields, true)
    }

    /// Index of the last assignment naming this enemy by id or kind, if any.
    pub fn assignment_index(&self, id: &str, kind: &str) -> Option<usize> {
        self.orders.iter().rposition(|a| a.who == id || a.who.eq_ignore_ascii_case(kind))
    }

    /// The last assignment naming this enemy by id or kind, if any.
    #[cfg(test)]
    pub fn order_for(&self, id: &str, kind: &str) -> Option<Order> {
        self.assignment_index(id, kind).map(|i| self.orders[i].order)
    }

    fn is_valid(&self) -> bool {
        (0. ..=1.).contains(&self.aggression)
            && (0. ..=1.).contains(&self.lead)
            && self.orders.len() <= MAX_ASSIGNMENTS
            && self.rules.len() <= MAX_RULES
            && self.orders.iter().all(|a| valid_name(&a.who))
    }
}

impl Plan for Orders {
    fn patched(&self, fields: Map<String, Value>, rules: bool) -> Option<Orders> {
        let mut next = self.clone();
        let mut known = 0;
        let number = |v: &Value| match v {
            Value::String(text) => serde_json::from_str::<f64>(text.trim()).ok(),
            other => other.as_f64(),
        };
        for (key, value) in fields {
            match key.trim().to_ascii_lowercase().as_str() {
                "do" => match value.as_str().and_then(Order::parse) {
                    Some(order) => next.default = order,
                    None => continue,
                },
                "target" => match value.as_str().and_then(Target::parse) {
                    Some(target) => next.target = target,
                    None => continue,
                },
                "aggression" => next.aggression = number(&value)?.clamp(0., 1.) as f32,
                "lead" => next.lead = number(&value)?.clamp(0., 1.) as f32,
                "volley" => {
                    next.volley = match value {
                        Value::Bool(flag) => flag,
                        Value::String(text) => text.trim().eq_ignore_ascii_case("true"),
                        _ => return None,
                    }
                }
                "orders" => {
                    let Value::Array(entries) = value else { return None };
                    next.orders = entries.into_iter().filter_map(assignment).take(MAX_ASSIGNMENTS).collect();
                }
                "rules" if rules => {
                    let Value::Array(items) = value else { return None };
                    next.rules = items.iter().filter_map(|rule| Rule::read(rule, self)).take(MAX_RULES).collect();
                }
                _ => continue,
            }
            known += 1;
        }
        (known > 0 && next.is_valid()).then_some(next)
    }

    fn rules(&self) -> &[Rule] {
        &self.rules
    }

    fn with_rules(mut self, rules: Vec<Rule>) -> Self {
        self.rules = rules;
        self
    }
}
