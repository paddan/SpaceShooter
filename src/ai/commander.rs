//! The enemy commander: asks the model for orders about the fight and reads
//! the answer. The game side that steers the enemies lives in `enemy_ai`.
use super::{Profile, orders::Orders};
use serde_json::Value;
use std::time::Duration;

use crate::enemy_ai::{FLANK, LEASH, VOLLEY_BEAT};

fn prompt() -> String {
    format!(
        r#"You are the enemy commander of a side-scrolling arcade shooter. Your goal is to cost the pilot lives and keep its score low: win the fight against the player's ship. A local controller flies the enemies on their level paths and follows your orders until your next answer, about once a second, so put anything that must react faster into rules. Return only one JSON object, no other text, like {{"do":"press","aggression":0.7,"target":"ship","lead":0.5,"volley":true,"orders":[{{"who":"gunship","do":"flank_high"}}],"rules":[{{"if":"overheated","then":{{"do":"press","aggression":1}}}}]}}. Omitted fields keep their defaults.
Each commandable enemy keeps its scripted path and may stray from it by at most {LEASH} units times aggression (the leash). Bosses and set pieces (dashers, swarms, ground and diving beasts, scattered flocks, wall waves) are not commanded. Enemies in the snapshot marked ai true are commandable; group only labels which enemies move together (an order for one moves the whole group), and who takes an enemy id or a kind, never a group label; offset is how far each has strayed. Fire can only be delayed and aimed, never made faster or more frequent: volley holds due shots for at most {VOLLEY_BEAT} s so they leave together, and lead aims ahead of the target.
Fields: do is the order for every commandable group not named in orders, one of follow (stay on the path), press (move towards the target), flank_high (hold {FLANK} units above the target), flank_low ({FLANK} below), pincer (groups alternate high and low), hold (fall back away from the ship and dodge shots), evade (sidestep player shots about to hit). Default follow. orders is up to 12 entries {{"who": enemy id or kind, "do": order}} that override do; later entries win. aggression 0..1 is the share of the leash the enemies may use (default 0.5). target is ship or wingman (the nearest wingman, else the ship): what orders steer towards and aimed shots aim at. lead 0..1 aims shots at where the target will be when the shot arrives: 0 at its present position, 1 at the predicted one (default 0). volley true holds due shots to the next beat (default false).
rules: up to 8 {{"if": condition, "then": {{fields}}}} checked 40 times a second in order; while a condition holds its fields override the orders and later rules win. then may set do, orders, aggression, target, lead and volley. A condition is clauses joined by and/or; a clause is fact op value with op < <= > >= == !=, or a bare fact (true when not 0) or not fact. Facts: {facts}. rules_firing lists the rules that hold now.
The field is +/-16 by +/-9 and enemies come from the right. orders is your current plan. history lists your recent orders, oldest first, with how long each ran and how the pilot's score, lives, weapon level, graze meter and multiplier changed meanwhile; learn from it and change what is not working. Overheated guns, low lives and the immunity after a hit (immune) are moments to exploit: press and volley when the pilot cannot shoot back, ease off while it is immune."#,
        facts = super::conditions::fact_list(),
    )
}

pub(crate) fn system_prompt() -> &'static str {
    static TEXT: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    TEXT.get_or_init(prompt)
}

/// Reads the model's orders, forgiving what small models get wrong (see
/// `parse_intent`). The last JSON object that makes valid orders wins.
pub(crate) fn parse_orders(text: &str) -> Result<Orders, String> {
    super::json_objects(text)
        .filter_map(|candidate| match serde_json::from_str(candidate) {
            Ok(Value::Object(fields)) => Orders::from_fields(fields),
            _ => None,
        })
        .last()
        .ok_or_else(|| "Model did not return valid JSON orders.".into())
}

/// Asks the model for orders. The snapshot is cut down to what fits a prompt:
/// commandable enemies first.
// Never interpolate credentials, raw responses or transport errors into UI/logs.
pub(crate) fn command(p: &Profile, mut snapshot: Value, timeout: Duration) -> Result<Orders, String> {
    if let Some(list) = snapshot["enemies"].as_array_mut() {
        // Stable, so the nearest-first order survives inside each half.
        list.sort_by_key(|e| e["ai"] != true);
        list.truncate(16);
    }
    if let Some(list) = snapshot["bullets"].as_array_mut() {
        list.truncate(8)
    }
    super::thin_terrain(&mut snapshot);
    parse_orders(&super::request(p, system_prompt(), snapshot.to_string(), 600, timeout)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::{
        Provider,
        conditions::resolve,
        orders::{Order, Target},
        tests::server,
    };
    use serde_json::json;

    #[test]
    fn orders_forgive_what_small_models_get_wrong() {
        let o = parse_orders(
            "<think>{x}</think> ```json\n{\"Do\":\"PRESS\",\"aggression\":\"1.4\",\"lead\":-1,\
            \"volley\":\"true\",\"target\":\"wingman\",\"orders\":[{\"who\":\"gunship\",\"do\":\"flank_high\"},\
            {\"who\":\"x\",\"do\":\"dance\"}]}\n```",
        )
        .unwrap();
        assert_eq!((o.default, o.aggression, o.lead, o.volley, o.target), (Order::Press, 1.0, 0.0, true, Target::Wingman));
        assert_eq!(o.orders.len(), 1, "unknown order dropped");
        assert_eq!(o.order_for("1", "gunship"), Some(Order::FlankHigh));
        assert_eq!(o.order_for("1", "drone"), None);
        assert!(parse_orders("secret-response").unwrap_err().find("secret").is_none());
    }

    #[test]
    fn later_assignments_win_and_lists_are_capped() {
        let many: Vec<_> = (0..20).map(|i| json!({"who":"drone","do": if i == 19 {"hold"} else {"press"}})).collect();
        let o = parse_orders(&json!({"orders": many}).to_string()).unwrap();
        assert_eq!(o.orders.len(), 12);
        // Capping keeps the first 12, so the 20th "hold" is gone.
        assert_eq!(o.order_for("9", "drone"), Some(Order::Press));
        let both = parse_orders(r#"{"orders":[{"who":"drone","do":"press"},{"who":"7","do":"hold"},{"who":"drone","do":"evade"}]}"#)
            .unwrap();
        assert_eq!(both.order_for("7", "drone"), Some(Order::Evade), "last match wins");
    }

    #[test]
    fn rules_switch_orders_while_they_hold() {
        let o = parse_orders(
            r#"{"do":"follow","rules":[{"if":"overheated","then":{"do":"press","aggression":1}},
            {"if":"lives <= 1","then":{"orders":[{"who":"drone","do":"hold"}]}},{"if":"bogus","then":{"do":"hold"}}]}"#,
        )
        .unwrap();
        assert_eq!(o.rules.len(), 2, "unreadable rule dropped");
        let (active, fired) = resolve(&o, &json!({"overheated":true,"lives":3}));
        assert_eq!((active.default, active.aggression, fired), (Order::Press, 1.0, vec![0]));
        assert_eq!(active.rules, o.rules);
        let (calm, fired) = resolve(&o, &json!({"overheated":false,"lives":1}));
        assert_eq!((calm.default, calm.order_for("1", "drone"), fired), (Order::Follow, Some(Order::Hold), vec![1]));
    }

    #[test]
    fn commander_protocol_on_loopback() {
        for provider in [Provider::OpenAi, Provider::Anthropic] {
            let text = r#"{"do":"flank_low","aggression":0.8}"#;
            let anthropic = provider == Provider::Anthropic;
            let response = if anthropic {
                json!({"content":[{"type":"text","text":text}]})
            } else {
                json!({"choices":[{"message":{"content":text}}]})
            };
            let (base, task) = server(response, Duration::ZERO);
            let mut p = provider.preset();
            p.name = "Test".into();
            p.model = "test-model".into();
            p.endpoint = if anthropic { base } else { format!("{base}/v1/") };
            p.key_env = "CARGO_PKG_NAME".into();
            let o = command(&p, json!({"score":7}), Duration::from_secs(3)).unwrap();
            assert_eq!((o.default, o.aggression), (Order::FlankLow, 0.8));
            let (_, body) = task.join().unwrap();
            let system = if anthropic {
                body["system"][0]["text"].as_str().unwrap().to_owned()
            } else {
                body["messages"][0]["content"].as_str().unwrap().to_owned()
            };
            assert!(system.contains("commander") && system.contains("leash"));
            assert!(body["messages"].as_array().unwrap().last().unwrap()["content"].as_str().unwrap().contains('7'));
        }
    }

    #[test]
    fn snapshot_is_cut_to_what_fits() {
        let enemies: Vec<_> = (0..30).map(|i| json!({"id": i.to_string(), "ai": i >= 20})).collect();
        let bullets: Vec<_> = (0..20).map(|i| json!({"xy":[i,0]})).collect();
        let (base, task) = server(json!({"choices":[{"message":{"content":"{\"do\":\"hold\"}"}}]}), Duration::ZERO);
        let mut p = Provider::Compatible.preset();
        p.name = "Test".into();
        p.model = "m".into();
        p.endpoint = base;
        command(&p, json!({"enemies":enemies,"bullets":bullets,"terrain":vec![0; 40]}), Duration::from_secs(3)).unwrap();
        let (_, body) = task.join().unwrap();
        let sent: Value = serde_json::from_str(body["messages"][1]["content"].as_str().unwrap()).unwrap();
        assert_eq!(sent["enemies"].as_array().unwrap().len(), 16);
        assert!(sent["enemies"].as_array().unwrap().iter().take(10).all(|e| e["ai"] == true));
        assert_eq!(sent["bullets"].as_array().unwrap().len(), 8);
        assert_eq!(sent["terrain"].as_array().unwrap().len(), 10);
    }
}
