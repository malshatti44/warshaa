//! Chat completions with tools. Messages and tools are kept in the OpenAI chat format; Claude's
//! Messages API gets them converted.

use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Provider {
    /// The free model running on this computer (llama.cpp).
    #[default]
    Local,
    Claude,
    OpenAi,
    Gemini,
}

impl Provider {
    pub const ALL: [Provider; 4] = [Provider::Local, Provider::Claude, Provider::OpenAi, Provider::Gemini];

    pub fn name(self, ar: bool) -> &'static str {
        match (self, ar) {
            (Provider::Local, true) => "نموذج ورشة المجاني (على جهازك)",
            (Provider::Local, false) => "Free Warsha model (on this computer)",
            (Provider::Claude, _) => "Claude",
            (Provider::OpenAi, _) => "ChatGPT (OpenAI)",
            (Provider::Gemini, _) => "Gemini (Google)",
        }
    }

    /// The service a pasted key belongs to, from how it starts.
    pub fn of_key(key: &str) -> Option<Self> {
        let key = key.trim();
        if key.starts_with("sk-ant-") {
            Some(Self::Claude)
        } else if key.starts_with("AIza") || key.starts_with("AQ.") {
            Some(Self::Gemini)
        } else if key.starts_with("sk-") {
            Some(Self::OpenAi)
        } else {
            None
        }
    }

    pub fn default_model(self) -> &'static str {
        match self {
            Provider::Local => "local",
            Provider::Claude => "claude-opus-5-6",
            Provider::OpenAi => "gpt-5-mini",
            Provider::Gemini => "gemini-2.5-flash",
        }
    }

    /// Where the user gets a key.
    pub fn key_page(self) -> &'static str {
        match self {
            Provider::Local => "",
            Provider::Claude => "https://platform.claude.com/settings/keys",
            Provider::OpenAi => "https://platform.openai.com/api-keys",
            Provider::Gemini => "https://aistudio.google.com/apikey",
        }
    }

    fn base(self) -> &'static str {
        match self {
            Provider::Local => "",
            Provider::Claude => "https://api.anthropic.com/v1",
            Provider::OpenAi => "https://api.openai.com/v1",
            Provider::Gemini => "https://generativelanguage.googleapis.com/v1beta/openai",
        }
    }
}

#[derive(Clone)]
pub struct Endpoint {
    pub provider: Provider,
    /// The local server's address (`http://127.0.0.1:<port>/v1`); providers use their own.
    pub local_base: String,
    pub key: String,
    pub model: String,
    pub think: bool,
}

fn agent(timeout: u64) -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(timeout)))
        .http_status_as_error(false)
        .build()
        .into()
}

fn post(url: &str, headers: &[(&str, &str)], body: &Value, timeout: u64) -> Result<Value, String> {
    let mut req = agent(timeout).post(url).header("Content-Type", "application/json");
    for (k, v) in headers {
        req = req.header(*k, *v);
    }
    let mut resp = req.send_json(body).map_err(|e| format!("network: {e}"))?;
    let status = resp.status().as_u16();
    let text = resp.body_mut().with_config().limit(32 * 1024 * 1024).read_to_string().map_err(|e| format!("network: {e}"))?;
    let v: Value = serde_json::from_str(&text).unwrap_or_else(|_| json!({"raw": text}));
    if status >= 400 {
        let msg = v
            .pointer("/error/message")
            .or_else(|| v.pointer("/0/error/message"))
            .and_then(Value::as_str)
            .map(str::to_string)
            .unwrap_or_else(|| text.chars().take(300).collect());
        return Err(match status {
            401 | 403 => format!("the key was refused ({status}): {msg}"),
            429 => format!("rate limit or quota reached (429): {msg}"),
            _ => format!("error {status}: {msg}"),
        });
    }
    Ok(v)
}

/// One assistant message (OpenAI format: `content`, optional `tool_calls`).
pub fn complete(ep: &Endpoint, messages: &[Value], tools: &[Value]) -> Result<Value, String> {
    complete_at(ep, messages, tools, 0.2)
}

/// [`complete`] at a given sampling temperature (0 for transcription: no guessing). Claude has none.
pub fn complete_at(ep: &Endpoint, messages: &[Value], tools: &[Value], temperature: f64) -> Result<Value, String> {
    match ep.provider {
        Provider::Claude => claude(ep, messages, tools),
        _ => openai(ep, messages, tools, temperature),
    }
}

fn openai(ep: &Endpoint, messages: &[Value], tools: &[Value], temperature: f64) -> Result<Value, String> {
    let local = ep.provider == Provider::Local;
    let base = if local { ep.local_base.as_str() } else { ep.provider.base() };
    // Claude's own blocks (after a switch from Claude) mean nothing here.
    let messages: Vec<Value> = messages
        .iter()
        .cloned()
        .map(|mut m| {
            if let Some(o) = m.as_object_mut() {
                o.remove(CLAUDE_BLOCKS);
            }
            m
        })
        .collect();
    let mut body = json!({"model": ep.model, "messages": messages, "tools": tools, "temperature": temperature});
    if local {
        body["max_tokens"] = json!(if ep.think { 6000 } else { 2000 });
        body["chat_template_kwargs"] = json!({"enable_thinking": ep.think});
    }
    let auth = format!("Bearer {}", ep.key);
    let r = post(&format!("{base}/chat/completions"), &[("Authorization", &auth)], &body, if local { 900 } else { 300 })?;
    let mut m = r.pointer("/choices/0/message").cloned().ok_or("no reply from the model")?;
    // Thinking stays out of the conversation that is sent back.
    if let Some(o) = m.as_object_mut() {
        o.remove("reasoning_content");
        o.remove("reasoning");
        if o.get("content").is_none_or(Value::is_null) {
            o.insert("content".into(), json!(""));
        }
    }
    Ok(m)
}

/// Where an assistant message keeps Claude's reply as it came (`{model, content}`): its thinking
/// blocks go back unchanged while the model works through its tool calls.
pub const CLAUDE_BLOCKS: &str = "claude_blocks";

/// How a Claude model is asked to think: `(thinking, effort)` parameters it accepts. Models from
/// 4.6 on think adaptively and take an effort; the older ones get neither.
fn claude_thinking(model: &str, deep: bool) -> Option<(Value, &'static str)> {
    let version: Vec<u32> = model.trim_start_matches("claude-").split('-').skip(1).map_while(|p| p.parse().ok()).filter(|n| *n < 100).collect();
    let (major, minor) = (version.first().copied().unwrap_or(0), version.get(1).copied().unwrap_or(0));
    (major > 4 || (major == 4 && minor >= 6)).then(|| (json!({"type": "adaptive"}), if deep { "high" } else { "medium" }))
}

/// The Messages API request for OpenAI-format `messages`.
fn claude_request(ep: &Endpoint, messages: &[Value], tools: &[Value]) -> Value {
    let mut system = String::new();
    let mut out: Vec<Value> = Vec::new();
    let push = |out: &mut Vec<Value>, role: &str, block: Value| {
        if let Some(last) = out.last_mut().filter(|m| m["role"] == role) {
            if let Some(a) = last["content"].as_array_mut() {
                a.push(block);
                return;
            }
        }
        out.push(json!({"role": role, "content": [block]}));
    };
    for m in messages {
        match m["role"].as_str().unwrap_or("") {
            "system" => system.push_str(m["content"].as_str().unwrap_or("")),
            "user" => match &m["content"] {
                Value::String(s) => push(&mut out, "user", json!({"type": "text", "text": s})),
                Value::Array(parts) => {
                    for p in parts {
                        if p["type"] == "text" {
                            push(&mut out, "user", json!({"type": "text", "text": p["text"]}));
                        } else if p["type"] == "image_url" {
                            let url = p.pointer("/image_url/url").and_then(Value::as_str).unwrap_or("");
                            if let Some((head, data)) = url.split_once(";base64,") {
                                let mime = head.trim_start_matches("data:");
                                push(&mut out, "user", json!({"type": "image", "source": {"type": "base64", "media_type": mime, "data": data}}));
                            }
                        }
                    }
                }
                _ => {}
            },
            "assistant" if m[CLAUDE_BLOCKS]["model"] == ep.model.as_str() => {
                for b in m[CLAUDE_BLOCKS]["content"].as_array().into_iter().flatten() {
                    push(&mut out, "assistant", b.clone());
                }
            }
            "assistant" => {
                if let Some(t) = m["content"].as_str().filter(|t| !t.is_empty()) {
                    push(&mut out, "assistant", json!({"type": "text", "text": t}));
                }
                for c in m["tool_calls"].as_array().into_iter().flatten() {
                    let input: Value = serde_json::from_str(c.pointer("/function/arguments").and_then(Value::as_str).unwrap_or("{}")).unwrap_or(json!({}));
                    push(&mut out, "assistant", json!({"type": "tool_use", "id": c["id"], "name": c.pointer("/function/name"), "input": input}));
                }
            }
            "tool" => push(&mut out, "user", json!({"type": "tool_result", "tool_use_id": m["tool_call_id"], "content": m["content"]})),
            _ => {}
        }
    }
    let tools: Vec<Value> = tools
        .iter()
        .map(|t| json!({"name": t.pointer("/function/name"), "description": t.pointer("/function/description"), "input_schema": t.pointer("/function/parameters")}))
        .collect();
    // No sampling settings: current models refuse them. The cache makes each step of a long job
    // pay for the conversation so far once.
    let mut body = json!({"model": ep.model, "max_tokens": 16000, "system": system, "messages": out, "tools": tools, "cache_control": {"type": "ephemeral"}});
    if let Some((thinking, effort)) = claude_thinking(&ep.model, ep.think) {
        body["thinking"] = thinking;
        body["output_config"] = json!({"effort": effort});
    }
    body
}

/// OpenAI-format messages → Claude Messages API, and the reply back.
fn claude(ep: &Endpoint, messages: &[Value], tools: &[Value]) -> Result<Value, String> {
    let body = claude_request(ep, messages, tools);
    let r = post(&format!("{}/messages", Provider::Claude.base()), &[("x-api-key", &ep.key), ("anthropic-version", "2023-06-01")], &body, 600)?;
    claude_reply(&ep.model, &r)
}

/// The Messages API's reply as an OpenAI-format assistant message.
fn claude_reply(model: &str, r: &Value) -> Result<Value, String> {
    // Tool calls count only when the model finished asking for them.
    match r["stop_reason"].as_str() {
        Some("refusal") => return Err("Claude declined this request; try wording it another way".into()),
        Some("max_tokens") if r["content"].as_array().is_some_and(|c| c.iter().any(|b| b["type"] == "tool_use")) => {
            return Err("the reply was too long and was cut; ask for a smaller step".into());
        }
        _ => {}
    }
    let mut text = String::new();
    let mut calls = Vec::new();
    for b in r["content"].as_array().into_iter().flatten() {
        match b["type"].as_str() {
            Some("text") => text.push_str(b["text"].as_str().unwrap_or("")),
            Some("tool_use") => calls.push(json!({"id": b["id"], "type": "function",
                "function": {"name": b["name"], "arguments": b["input"].to_string()}})),
            _ => {}
        }
    }
    let mut m = json!({"role": "assistant", "content": text});
    m[CLAUDE_BLOCKS] = json!({"model": model, "content": r["content"]});
    if !calls.is_empty() {
        m["tool_calls"] = Value::Array(calls);
    }
    Ok(m)
}

/// The models a key can use (ids), for the settings list.
pub fn list_models(provider: Provider, key: &str) -> Result<Vec<String>, String> {
    let url = format!("{}/models{}", provider.base(), if provider == Provider::Claude { "?limit=1000" } else { "" });
    let mut req = agent(30).get(&url);
    req = match provider {
        Provider::Claude => req.header("x-api-key", key).header("anthropic-version", "2023-06-01"),
        _ => req.header("Authorization", &format!("Bearer {key}")),
    };
    let mut resp = req.call().map_err(|e| format!("network: {e}"))?;
    let status = resp.status().as_u16();
    let v: Value = resp.body_mut().read_json().map_err(|e| format!("network: {e}"))?;
    if status >= 400 {
        return Err(v.pointer("/error/message").and_then(Value::as_str).unwrap_or("the key was refused").to_string());
    }
    let mut ids: Vec<String> = v["data"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|m| m["id"].as_str().map(|s| s.trim_start_matches("models/").to_string()))
        .filter(|id| match provider {
            Provider::OpenAi => id.starts_with("gpt") || id.starts_with('o'),
            Provider::Gemini => id.starts_with("gemini"),
            _ => true,
        })
        .collect();
    ids.sort();
    ids.dedup();
    Ok(ids)
}

/// `claude-opus-5-6` as people say it: "Claude Opus 5.6". Names that don't follow the pattern stay.
pub fn friendly(model: &str) -> String {
    let title = |w: &str| w.chars().next().map(|c| c.to_uppercase().chain(w.chars().skip(1)).collect::<String>()).unwrap_or_default();
    let parts: Vec<&str> = model.split('-').collect();
    match parts.as_slice() {
        ["claude", name, version @ ..] if !name.is_empty() && name.chars().all(char::is_alphabetic) => {
            let numbers: Vec<&str> = version.iter().copied().take_while(|v| v.len() < 3 && v.chars().all(|c| c.is_ascii_digit())).collect();
            format!("Claude {} {}", title(name), numbers.join(".")).trim_end().to_string()
        }
        ["gpt", rest @ ..] if !rest.is_empty() => format!("GPT-{}", rest.join(" ")),
        ["gemini", rest @ ..] if !rest.is_empty() => format!("Gemini {}", rest.iter().map(|w| title(w)).collect::<Vec<_>>().join(" ")),
        _ => model.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_and_names_are_recognised() {
        assert_eq!(Provider::of_key(" sk-ant-api03-x"), Some(Provider::Claude));
        assert_eq!(Provider::of_key("sk-proj-x"), Some(Provider::OpenAi));
        assert_eq!(Provider::of_key("AIzaSyx"), Some(Provider::Gemini));
        assert_eq!(Provider::of_key("hello"), None);
        assert_eq!(friendly("claude-opus-5-6"), "Claude Opus 5.6");
        assert_eq!(friendly("claude-haiku-4-5-20251001"), "Claude Haiku 4.5");
        assert_eq!(friendly("gpt-5-mini"), "GPT-5 mini");
        assert_eq!(friendly("gemini-2.5-flash"), "Gemini 2.5 Flash");
    }

    fn ep(model: &str) -> Endpoint {
        Endpoint { provider: Provider::Claude, local_base: String::new(), key: String::new(), model: model.into(), think: false }
    }

    #[test]
    fn claude_requests_hold_only_what_the_model_accepts() {
        let messages = [json!({"role": "system", "content": "s"}), json!({"role": "user", "content": "hi"})];
        for model in ["claude-opus-5-6", "claude-sonnet-5-6", "claude-haiku-5-5", "claude-opus-4-6"] {
            let b = claude_request(&ep(model), &messages, &[]);
            assert!(b.get("temperature").is_none(), "{model}");
            assert_eq!(b["thinking"]["type"], "adaptive", "{model}");
            assert_eq!(b["output_config"]["effort"], "medium", "{model}");
        }
        for model in ["claude-haiku-4-5", "claude-haiku-4-5-20251001", "claude-sonnet-4-5"] {
            let b = claude_request(&ep(model), &messages, &[]);
            assert!(b.get("thinking").is_none() && b.get("output_config").is_none(), "{model}");
        }
    }

    #[test]
    fn claude_blocks_go_back_unchanged_to_the_same_model_only() {
        let content = json!([{"type": "thinking", "thinking": "", "signature": "x"}, {"type": "tool_use", "id": "t1", "name": "look", "input": {}}]);
        let m = claude_reply("claude-opus-5-6", &json!({"stop_reason": "tool_use", "content": content})).unwrap();
        assert_eq!(m["tool_calls"][0]["function"]["name"], "look");
        let messages = [json!({"role": "user", "content": "hi"}), m, json!({"role": "tool", "tool_call_id": "t1", "content": "ok"})];
        let same = claude_request(&ep("claude-opus-5-6"), &messages, &[]);
        assert_eq!(same["messages"][1]["content"], content);
        assert_eq!(same["messages"][2]["content"][0]["tool_use_id"], "t1");
        let other = claude_request(&ep("claude-sonnet-5-6"), &messages, &[]);
        assert_eq!(other["messages"][1]["content"][0]["type"], "tool_use");
    }

    #[test]
    fn a_refusal_or_a_cut_tool_call_is_an_error() {
        assert!(claude_reply("m", &json!({"stop_reason": "refusal", "content": []})).is_err());
        assert!(claude_reply("m", &json!({"stop_reason": "max_tokens", "content": [{"type": "tool_use", "id": "a", "name": "b", "input": {}}]})).is_err());
        assert!(claude_reply("m", &json!({"stop_reason": "end_turn", "content": [{"type": "text", "text": "ok"}]})).is_ok());
    }
}
