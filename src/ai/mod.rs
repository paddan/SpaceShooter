//! Model profiles and one tactical intent per inference. A local pilot flies in between.
pub(crate) mod commander;
pub(crate) mod conditions;
mod memory;
pub(crate) mod orders;
pub(crate) mod pilot;
mod rules;
pub(crate) use memory::Memory;
pub(crate) use pilot::Intent;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{path::Path, time::Duration};

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum Provider {
    Ollama,
    Omlx,
    LmStudio,
    OpenAi,
    Compatible,
    Anthropic,
}

impl Provider {
    pub fn label(self) -> &'static str {
        match self {
            Self::Ollama => "Ollama",
            Self::Omlx => "oMLX",
            Self::LmStudio => "LM Studio",
            Self::OpenAi => "OpenAI",
            Self::Compatible => "Custom / OpenAI compatible",
            Self::Anthropic => "Anthropic",
        }
    }
    /// Short lowercase prefix used in automatic profile names.
    pub fn slug(self) -> &'static str {
        match self {
            Self::Ollama => "ollama",
            Self::Omlx => "omlx",
            Self::LmStudio => "lmstudio",
            Self::OpenAi => "openai",
            Self::Compatible => "custom",
            Self::Anthropic => "anthropic",
        }
    }
    pub fn next(self) -> Self {
        match self {
            Self::Ollama => Self::Omlx,
            Self::Omlx => Self::LmStudio,
            Self::LmStudio => Self::OpenAi,
            Self::OpenAi => Self::Compatible,
            Self::Compatible => Self::Anthropic,
            Self::Anthropic => Self::Ollama,
        }
    }
    pub fn preset(self) -> Profile {
        let (endpoint, key_env, model) = match self {
            Self::Ollama => ("http://localhost:11434/v1", "", ""),
            Self::Omlx => ("http://127.0.0.1:8000/v1", "", ""),
            Self::LmStudio => ("http://localhost:1234/v1", "", ""),
            Self::OpenAi => (
                "https://api.openai.com/v1",
                "OPENAI_API_KEY",
                "gpt-4.1-mini",
            ),
            Self::Compatible => ("", "", ""),
            Self::Anthropic => (
                "https://api.anthropic.com",
                "ANTHROPIC_API_KEY",
                "claude-sonnet-4-6",
            ),
        };
        Profile {
            name: String::new(),
            provider: self,
            endpoint: endpoint.into(),
            key_env: key_env.into(),
            model: model.into(),
        }
    }
}

#[derive(Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Profile {
    pub name: String,
    pub provider: Provider,
    pub model: String,
    pub endpoint: String,
    pub key_env: String,
}

fn secret_or_control(s: &str) -> bool {
    s.chars().any(char::is_control) || s.starts_with("sk-") || s.contains("/sk-")
}

impl Profile {
    /// `provider/model`, cut to the 64-byte name limit. Empty while no model is set.
    pub fn auto_name(&self) -> String {
        if self.model.is_empty() {
            return String::new();
        }
        let mut name = format!("{}/{}", self.provider.slug(), self.model);
        let mut end = name.len().min(64);
        while !name.is_char_boundary(end) {
            end -= 1;
        }
        name.truncate(end);
        name
    }

    /// True while the name is blank or still the automatic one, so it may follow the model.
    pub fn has_auto_name(&self) -> bool {
        self.name.is_empty() || self.name == self.auto_name()
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.name.is_empty()
            || self.name.len() > 64
            || self.model.is_empty()
            || self.model.len() > 160
        {
            return Err("Enter a profile name (1-64 bytes) and model ID (1-160 bytes).".into());
        }
        if [&self.name, &self.model]
            .into_iter()
            .any(|s| secret_or_control(s))
        {
            return Err("Remove control characters or API keys from the profile.".into());
        }
        self.validate_server()
    }

    /// Checks only what is needed to contact the server: base URL and key variable.
    pub fn validate_server(&self) -> Result<(), String> {
        if [&self.endpoint, &self.key_env]
            .into_iter()
            .any(|s| secret_or_control(s))
        {
            return Err("Remove control characters or API keys from the profile.".into());
        }
        let env = &self.key_env;
        if !env.is_empty()
            && (env.len() > 96
                || env.starts_with(|c: char| c.is_ascii_digit())
                || !env.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_'))
        {
            return Err("Enter an environment variable name only. Never paste a key.".into());
        }
        let url = url::Url::parse(&self.endpoint)
            .map_err(|_| "Enter the server base URL including http:// or https://.")?;
        let local = matches!(url.host_str(), Some("localhost" | "127.0.0.1" | "[::1]"));
        if self.endpoint.len() > 512
            || self.endpoint.contains(['@', '\\'])
            || self.endpoint.chars().any(char::is_whitespace)
            || url.host().is_none()
            || url.query().is_some()
            || url.fragment().is_some()
            || !url.username().is_empty()
            || url.password().is_some()
            || !(url.scheme() == "https" || (local && url.scheme() == "http"))
        {
            return Err("Use HTTPS or local HTTP. Remove credentials, query and fragment.".into());
        }
        Ok(())
    }

    /// API root that routes such as `/models` are appended to.
    fn api_root(&self) -> String {
        let base = self.endpoint.trim_end_matches('/');
        if self.provider == Provider::Anthropic && !base.ends_with("/v1") {
            format!("{base}/v1")
        } else {
            base.into()
        }
    }

    /// Version and credential headers. The key is read from the environment at call time.
    fn headers(&self) -> Result<Vec<(&'static str, ureq::http::HeaderValue)>, String> {
        let anthropic = self.provider == Provider::Anthropic;
        let mut headers = Vec::new();
        if anthropic {
            headers.push((
                "anthropic-version",
                ureq::http::HeaderValue::from_static("2023-06-01"),
            ));
        }
        if !self.key_env.is_empty() {
            let key = std::env::var(&self.key_env)
                .ok()
                .filter(|v| !v.trim().is_empty())
                .ok_or("Key variable missing. Set it before launching the game.")?;
            let (header, value) = if anthropic {
                ("x-api-key", key)
            } else {
                ("Authorization", format!("Bearer {key}"))
            };
            let mut secret =
                ureq::http::HeaderValue::from_str(&value).map_err(|_| "Invalid API key format.")?;
            secret.set_sensitive(true);
            headers.push((header, secret));
        }
        Ok(headers)
    }
}

#[derive(Default, Serialize, Deserialize, Clone)]
#[serde(deny_unknown_fields)]
pub(crate) struct Profiles {
    pub entries: Vec<Profile>,
    pub selected: usize,
}

impl Profiles {
    pub fn load(path: &Path) -> Result<Self, String> {
        let error = "Cannot read profiles. Check ai-profiles.json before saving.";
        let data = match std::fs::read(path) {
            Ok(data) => data,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(_) => return Err(error.into()),
        };
        let profiles: Self = serde_json::from_slice(&data).map_err(|_| error)?;
        if profiles.selected >= profiles.entries.len()
            || profiles.entries.iter().any(|p| p.validate().is_err())
        {
            return Err(error.into());
        }
        Ok(profiles)
    }

    pub fn save(&mut self, path: &Path, index: usize, profile: Profile) -> Result<(), String> {
        profile.validate()?;
        if self
            .entries
            .iter()
            .enumerate()
            .any(|(i, p)| i != index && p.name == profile.name)
        {
            return Err("Choose a unique profile name.".into());
        }
        let mut next = self.clone();
        if index == next.entries.len() {
            next.entries.push(profile)
        } else {
            next.entries[index] = profile
        }
        next.selected = index;
        let error = "Cannot save profiles in ~/.space_shooter.";
        let temp = path.with_extension(format!("{}.tmp", std::process::id()));
        std::fs::create_dir_all(path.parent().ok_or(error)?).map_err(|_| error)?;
        std::fs::write(&temp, serde_json::to_vec_pretty(&next).map_err(|_| error)?)
            .map_err(|_| error)?;
        std::fs::rename(temp, path).map_err(|_| error)?;
        *self = next;
        Ok(())
    }
}

const PROMPT: &str = r#"Your goal is to finish this run at the top of the leaderboard: the highest final score wins. leaderboard shows best (the score to beat), rank_now (where your current score would place) and runs. Score comes from kills times the multiplier and the difficulty's score factor; grazing raises the multiplier and a hit resets it. The run ends when the last life is lost, so lives are only worth keeping because they let you keep scoring; take risks when the payoff is worth it.
You are the tactician for a side-scrolling arcade shooter. A local autopilot flies the ship in real time: it dodges bullets, beams, enemies and terrain, aims, fires and collects pickups. It follows your plan until your next answer, about once a second, so put anything that must react faster into rules. Return only one JSON object, no other text, like {"x":0,"y":0,"hunt":0.8,"risk":0.5,"fire":true,"rules":[{"if":"lives <= 1","then":{"x":-1,"risk":0.2}}]}. Omitted fields keep their defaults.
Fields: x -1..1 is the preferred horizontal line: -1 far back (safest, most time to react), 1 forward (kills faster, riskier). y -1..1 is the altitude to hold when not hunting, down to up. waypoint [x,y] flies to that field position instead of x and y; null drops it. hunt 0..1 is how strongly to line up with an enemy instead of holding the altitude. target is an enemy id or kind from enemies to hunt first (e.g. "boss"); null hunts the nearest. risk 0..1 is how close the pilot may pass bullets and enemies: low is safe, high grazes for meter and multiplier but gets hit more (default 0.5). fire false lets weapon heat cool; heat_limit 0.2..1 is the heat at which the pilot pauses firing (default 0.82). pickups: detour for safe pickups; pickup_kinds limits detours to those kinds, null takes all. parry allows a parry when a bullet is about to hit and the meter allows it. loadout: exact name from loadouts to equip. perk: exact name from perks_owned to equip. gate: perk name to take from the badges in pickups; the pilot steers into it and around the other two. null keeps the current loadout, perk or gate choice.
rules: up to 8 {"if": condition, "then": {fields}} checked 40 times a second in order; while a condition holds its fields override the plan and later rules win. A condition is clauses joined by and/or; a clause is fact op value with op < <= > >= == !=, or a bare fact (true when not 0) or not fact. Use rules to dodge, retreat, switch loadout or perk, or go all in the moment the situation changes. rules_firing lists the rules that hold now.
The field is +/-16 by +/-9, enemies come from the right, terrain rows are [x,ground,ceiling] plus [island bottom,island top] where a maze tunnel splits, lasers are sight lines and beams, and intent is your current plan. history lists your recent plans, oldest first, with how long each ran and how score, lives, weapon level, graze meter, multiplier and perks changed meanwhile; learn from it and change what is not working. Hold back and lower hunt when bullets are dense or lives are low; push forward and hunt when the screen is quiet or a boss is weak; pick loadouts that suit the enemy formation."#;

fn system_prompt() -> &'static str {
    static TEXT: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    TEXT.get_or_init(|| format!("{PROMPT}\nFacts: {}.\n\n{}", conditions::fact_list(), rules::rules()))
}

/// Reads the model's plan, forgiving what small models get wrong: prose or a
/// `<think>` block around the JSON, code fences, extra fields, numbers and
/// booleans written as strings, and values just outside their range (they are
/// clamped). The last JSON object that makes a plan wins, since models tend to
/// reason first and answer last.
fn parse_intent(text: &str) -> Result<Intent, String> {
    json_objects(text)
        .filter_map(|candidate| match serde_json::from_str(candidate) {
            Ok(Value::Object(fields)) => Intent::from_fields(fields),
            _ => None,
        })
        .last()
        .ok_or_else(|| "Model did not return a valid JSON plan.".into())
}

/// Every top-level `{...}` in `text`, braces inside strings skipped.
fn json_objects(text: &str) -> impl Iterator<Item = &str> {
    let mut objects = vec![];
    let (mut depth, mut start, mut in_string, mut escaped) = (0usize, 0, false, false);
    for (i, c) in text.char_indices() {
        if in_string {
            match c {
                _ if escaped => escaped = false,
                '\\' => escaped = true,
                '"' => in_string = false,
                _ => {}
            }
            continue;
        }
        match c {
            '"' if depth > 0 => in_string = true,
            '{' => {
                if depth == 0 {
                    start = i;
                }
                depth += 1;
            }
            '}' if depth > 0 => {
                depth -= 1;
                if depth == 0 {
                    objects.push(&text[start..=i]);
                }
            }
            _ => {}
        }
    }
    objects.into_iter()
}

fn http_error(e: ureq::Error) -> String {
    match e {
        ureq::Error::StatusCode(507) => {
            "Server out of capacity. Check model memory requirements.".into()
        }
        ureq::Error::StatusCode(code) => {
            format!("Server returned HTTP {code}. Check URL, key and model.")
        }
        ureq::Error::Timeout(_) => {
            "Model timed out. Check the server or try a faster model.".into()
        }
        _ => "Could not reach model or read response. Check URL and server.".into(),
    }
}

fn agent(timeout: Duration) -> ureq::Agent {
    ureq::Agent::config_builder()
        .max_redirects(0)
        .proxy(None)
        .timeout_global(Some(timeout))
        .timeout_connect(Some(timeout.min(Duration::from_secs(5))))
        .build()
        .into()
}

fn read_json(mut res: ureq::http::Response<ureq::Body>, limit: u64) -> Result<Value, String> {
    if !res.status().is_success() {
        return Err("Use a direct API endpoint. Redirects are disabled.".into());
    }
    let bytes = res
        .body_mut()
        .with_config()
        .limit(limit)
        .read_to_vec()
        .map_err(http_error)?;
    serde_json::from_slice(&bytes).map_err(|_| "Expected a JSON response from the server.".into())
}

/// Model IDs the server offers, sorted. Only IDs that could be saved in a profile are kept.
pub(crate) fn list_models(p: &Profile, timeout: Duration) -> Result<Vec<String>, String> {
    p.validate_server()?;
    let query = if p.provider == Provider::Anthropic {
        "?limit=1000"
    } else {
        ""
    };
    let mut req = agent(timeout).get(format!("{}/models{query}", p.api_root()));
    for (name, value) in p.headers()? {
        req = req.header(name, value);
    }
    let result = read_json(req.call().map_err(http_error)?, 1024 * 1024)?;
    let list = result["data"]
        .as_array()
        .or_else(|| result["models"].as_array())
        .ok_or("Server did not return a model list.")?;
    let mut ids: Vec<String> = list
        .iter()
        .filter_map(|m| m["id"].as_str().or_else(|| m["name"].as_str()))
        .filter(|id| !id.is_empty() && id.len() <= 160 && !secret_or_control(id))
        .map(str::to_owned)
        .collect();
    ids.sort();
    ids.dedup();
    ids.truncate(500);
    if ids.is_empty() {
        return Err("Server returned no models.".into());
    }
    Ok(ids)
}

pub(crate) fn decide(
    p: &Profile,
    mut snapshot: Value,
    timeout: Duration,
) -> Result<Intent, String> {
    for (field, limit) in [("enemies", 8), ("bullets", 12), ("pickups", 6), ("lasers", 4)] {
        if let Some(list) = snapshot[field].as_array_mut() {
            list.truncate(limit)
        }
    }
    // The pilot needs fine terrain; the tactician only needs its shape.
    thin_terrain(&mut snapshot);
    parse_intent(&request(p, system_prompt(), snapshot.to_string(), 600, timeout)?)
}

/// Keeps every fourth terrain row.
pub(crate) fn thin_terrain(snapshot: &mut Value) {
    if let Some(rows) = snapshot["terrain"].as_array_mut() {
        let mut i = 0;
        rows.retain(|_| {
            i += 1;
            i % 4 == 1
        });
    }
}

/// One model call: `system` and `user` go out through the profile's provider
/// and the reply text comes back. Callers parse it.
// Never interpolate credentials, raw responses or transport errors into UI/logs.
pub(crate) fn request(
    p: &Profile,
    system: &str,
    user: String,
    max_tokens: u32,
    timeout: Duration,
) -> Result<String, String> {
    p.validate()?;
    let anthropic = p.provider == Provider::Anthropic;
    let route = if anthropic {
        "/messages"
    } else {
        "/chat/completions"
    };
    let message = json!({"role":"user","content":user});
    let mut body = if anthropic {
        // Mark the fixed system prompt cacheable. Anthropic ignores this below its minimum size.
        let system = json!([{"type":"text","text":system,"cache_control":{"type":"ephemeral"}}]);
        json!({"model":p.model,"system":system,"max_tokens":max_tokens,"messages":[message]})
    } else {
        json!({"model":p.model,"messages":[{"role":"system","content":system},message],"stream":false})
    };
    if p.provider == Provider::Omlx {
        body["max_tokens"] = json!(512);
        body["chat_template_kwargs"] = json!({"enable_thinking":false});
        body["temperature"] = json!(0.1);
    }
    let mut req = agent(timeout)
        .post(format!("{}{route}", p.api_root()))
        .header("Content-Type", "application/json");
    for (name, value) in p.headers()? {
        req = req.header(name, value);
    }
    let result = read_json(req.send(body.to_string()).map_err(http_error)?, 256 * 1024)?;
    let text = if anthropic {
        result["content"]
            .as_array()
            .and_then(|blocks| blocks.iter().find_map(|b| b["text"].as_str()))
    } else {
        result["choices"][0]["message"]["content"].as_str()
    };
    text.map(str::to_owned).ok_or_else(|| "No text returned. Check model and provider.".into())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::{
        io::{BufRead, BufReader, Read, Write},
        net::TcpListener,
        thread,
    };

    #[test]
    fn prompts_state_how_often_rules_are_checked() {
        let rate = crate::core::FIXED_HZ as u32 / conditions::RULE_TICKS;
        let said = format!("checked {rate} times a second");
        for prompt in [system_prompt(), commander::system_prompt()] {
            assert!(prompt.contains(&said), "the prompt should say: {said}");
            assert!(!prompt.contains("every tick"));
        }
    }

    fn fixture(provider: Provider) -> Profile {
        let mut p = provider.preset();
        p.name = "Test".into();
        p.model = "test-model".into();
        p.key_env.clear();
        p
    }

    #[test]
    fn profiles_round_trip_without_credentials() {
        let path =
            std::env::temp_dir().join(format!("ss-profiles-test-{}.json", std::process::id()));
        let mut profiles = Profiles::default();
        let mut p = fixture(Provider::OpenAi);
        p.key_env = "EXAMPLE_AI_KEY".into();
        profiles.save(&path, 0, p.clone()).unwrap();
        assert!(profiles.save(&path, 1, p.clone()).is_err());
        let mut other = fixture(Provider::Omlx);
        other.name = "Local".into();
        profiles.save(&path, 1, other.clone()).unwrap();
        let loaded = Profiles::load(&path).unwrap();
        assert_eq!(loaded.selected, 1);
        assert!(loaded.entries == [p.clone(), other]);
        for bad in [
            "https://user:key@example.test",
            "https://example.test?token=x",
            "file:///tmp",
            "http://example.test",
            "https://example.test#key",
        ] {
            p.endpoint = bad.into();
            assert!(profiles.save(&path, 0, p.clone()).is_err());
        }
        p.endpoint = "https://example.test".into();
        p.key_env = "sk-an-example-key".into();
        assert!(profiles.save(&path, 0, p).is_err());
        assert!(
            !std::fs::read_to_string(&path)
                .unwrap()
                .contains("sk-an-example-key")
        );
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn automatic_names_follow_provider_and_model() {
        let mut p = Provider::OpenAi.preset();
        assert_eq!(p.auto_name(), "openai/gpt-4.1-mini");
        assert!(p.has_auto_name());
        p.name = p.auto_name();
        assert!(p.has_auto_name());
        p.name = "Mine".into();
        assert!(!p.has_auto_name());
        p.model = "å".repeat(40);
        let name = p.auto_name();
        assert!(name.len() <= 64 && name.starts_with("openai/å"));
        p.model.clear();
        assert_eq!(p.auto_name(), "");
    }

    #[test]
    fn reject_unreadable_plans_and_never_echo_content() {
        for text in [
            "secret-response",
            r#"{"op":"start"}"#,
            r#"{"x":"left","y":0}"#,
            r#"{"x":0,"perk":"\u0007bell"}"#,
            "{\"x\":0,",
        ] {
            assert!(!parse_intent(text).unwrap_err().contains(text), "{text}");
        }
        let partial = parse_intent("```json\n{\"x\":-0.5,\"fire\":false}\n```").unwrap();
        assert_eq!((partial.x, partial.fire, partial.hunt), (-0.5, false, 0.8));
    }

    #[test]
    fn forgive_what_small_models_get_wrong() {
        let wrapped = parse_intent(
            "<think>The ship is {low}, so climb.</think>\nHere is my plan: {\"x\": \"0.5\", \"y\": 2, \"hunt\": -1, \
             \"Fire\": \"false\", \"reason\": \"dodge {brace}\", \"perk\": \"null\"} Good luck!",
        )
        .unwrap();
        assert_eq!((wrapped.x, wrapped.y, wrapped.hunt, wrapped.fire), (0.5, 1., 0., false));
        assert_eq!(wrapped.perk, None);
        let last = parse_intent(r#"Draft {"x":-1} final {"x":0.25,"gate":"MAGNET"}"#).unwrap();
        assert_eq!((last.x, last.gate.as_deref()), (0.25, Some("MAGNET")));
    }

    pub(crate) fn server(
        reply: Value,
        delay: Duration,
    ) -> (String, thread::JoinHandle<(String, Value)>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let task = thread::spawn(move || {
            let (mut socket, _) = listener.accept().unwrap();
            socket
                .set_read_timeout(Some(Duration::from_secs(3)))
                .unwrap();
            let mut reader = BufReader::new(&socket);
            let mut headers = String::new();
            while !headers.ends_with("\r\n\r\n") {
                assert!(reader.read_line(&mut headers).unwrap() > 0);
            }
            let len = headers
                .to_lowercase()
                .lines()
                .find_map(|s| {
                    s.strip_prefix("content-length: ")
                        .map(|n| n.parse::<usize>().unwrap())
                })
                .unwrap_or(0);
            let mut data = vec![0; len];
            reader.read_exact(&mut data).unwrap();
            thread::sleep(delay);
            let body = reply.to_string();
            let _ = write!(
                socket,
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            (
                headers.to_lowercase(),
                serde_json::from_slice(&data).unwrap_or(Value::Null),
            )
        });
        (base, task)
    }

    #[test]
    fn model_protocols_on_loopback() {
        for provider in [
            Provider::OpenAi,
            Provider::Ollama,
            Provider::LmStudio,
            Provider::Omlx,
            Provider::Compatible,
            Provider::Anthropic,
        ] {
            let text = r#"{"x":0.5,"y":-1,"hunt":0.3,"fire":true}"#;
            let anthropic = provider == Provider::Anthropic;
            let response = if anthropic {
                json!({"content":[{"type":"text","text":text}]})
            } else {
                json!({"choices":[{"message":{"content":text}}]})
            };
            let (base, task) = server(response, Duration::ZERO);
            let mut p = fixture(provider);
            p.endpoint = if anthropic {
                base
            } else {
                format!("{base}/v1/")
            };
            // Cargo sets this public constant. No user credentials are consulted.
            if anthropic || provider == Provider::OpenAi {
                p.key_env = "CARGO_PKG_NAME".into();
            }
            let d = decide(&p, json!({"score":42}), Duration::from_secs(3)).unwrap();
            assert_eq!((d.x, d.y, d.hunt, d.fire), (0.5, -1., 0.3, true));
            let (headers, body) = task.join().unwrap();
            assert_eq!(body["model"], "test-model");
            assert!(body.to_string().contains("42"));
            if anthropic {
                assert!(headers.starts_with("post /v1/messages "));
                assert!(headers.contains("anthropic-version: 2023-06-01"));
                assert!(headers.contains("x-api-key: space_shooter"));
                assert_eq!(body["system"][0]["cache_control"]["type"], "ephemeral");
                assert!(
                    body["system"][0]["text"]
                        .as_str()
                        .unwrap()
                        .contains("RULES.")
                );
            } else {
                assert!(headers.starts_with("post /v1/chat/completions "));
                assert!(
                    body["messages"][0]["content"]
                        .as_str()
                        .unwrap()
                        .contains("RULES.")
                );
                assert_eq!(
                    headers.contains("authorization: bearer space_shooter"),
                    provider == Provider::OpenAi
                );
            }
        }
    }

    #[test]
    fn model_lists_on_loopback() {
        for provider in [Provider::Ollama, Provider::OpenAi, Provider::Anthropic] {
            let anthropic = provider == Provider::Anthropic;
            let reply = json!({"data":[
                {"id":"zeta"},{"id":"alpha"},{"id":"alpha"},{"id":"bad\nid"},{"id":""},{"object":"x"}
            ]});
            let (base, task) = server(reply, Duration::ZERO);
            let mut p = fixture(provider);
            p.name.clear();
            p.model.clear();
            p.endpoint = if anthropic {
                base
            } else {
                format!("{base}/v1/")
            };
            if provider != Provider::Ollama {
                p.key_env = "CARGO_PKG_NAME".into();
            }
            let ids = list_models(&p, Duration::from_secs(3)).unwrap();
            assert_eq!(ids, ["alpha", "zeta"]);
            let (headers, _) = task.join().unwrap();
            if anthropic {
                assert!(headers.starts_with("get /v1/models?limit=1000 "));
                assert!(headers.contains("x-api-key: space_shooter"));
            } else {
                assert!(headers.starts_with("get /v1/models "));
                assert_eq!(
                    headers.contains("authorization: bearer space_shooter"),
                    provider == Provider::OpenAi
                );
            }
        }
        // Ollama's native shape lists names instead of ids.
        let (base, task) = server(json!({"models":[{"name":"llama3:8b"}]}), Duration::ZERO);
        let mut p = fixture(Provider::Ollama);
        p.endpoint = base;
        assert_eq!(
            list_models(&p, Duration::from_secs(3)).unwrap(),
            ["llama3:8b"]
        );
        task.join().unwrap();
        let (base, task) = server(json!({"data":[]}), Duration::ZERO);
        p.endpoint = base;
        assert!(list_models(&p, Duration::from_secs(3)).is_err());
        task.join().unwrap();
    }

    #[test]
    fn timeout_and_invalid_envelope_are_recoverable() {
        for delay in [Duration::ZERO, Duration::from_millis(300)] {
            let (base, task) = server(json!({"error":"private text"}), delay);
            let mut p = fixture(Provider::Compatible);
            p.endpoint = base;
            let err = decide(&p, json!({}), Duration::from_millis(100)).unwrap_err();
            assert!(!err.contains("private text"));
            if !delay.is_zero() {
                assert!(err.contains("timed out"), "{err}");
            }
            task.join().unwrap();
        }
    }
}
