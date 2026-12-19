//! Questions answered by an AI, typed into the search after a keyword ("? how tall is the eiffel tower"). Nothing goes
//! to a provider until the person presses Enter on that search or clicks Ask: never while typing. The answer streams
//! in as HTML the model writes, sanitized by the ammonia crate and shown by ai_view.rs in place of the results.
//!
//! Profiles name a provider (Anthropic, OpenAI, OpenRouter, or any OpenAI-compatible endpoint such as Ollama, LM Studio
//! or Azure), a model and, where it applies, an address. Each person's API keys are in Windows Credential Manager, like
//! the calendars' passwords. An organization can add its own profiles, limit the providers, and keep people to its
//! profiles, by policy; it never hands out a key: its profiles sign in to its own endpoint or gateway (Azure OpenAI,
//! API Management, any that takes a Microsoft Entra token) with the person's Microsoft 365 sign-in, or take the
//! person's own key.

use crate::config::Config;
use crate::policy::Policies;
use serde_json::{Value, json};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Provider {
    Anthropic,
    OpenAi,
    OpenRouter,
    Compatible,
}

impl Provider {
    pub const ALL: [Provider; 4] = [Provider::Anthropic, Provider::OpenAi, Provider::OpenRouter, Provider::Compatible];

    /// How it's written in a profile line and a policy.
    pub fn id(self) -> &'static str {
        match self {
            Provider::Anthropic => "anthropic",
            Provider::OpenAi => "openai",
            Provider::OpenRouter => "openrouter",
            Provider::Compatible => "compatible",
        }
    }

    pub fn of(id: &str) -> Option<Provider> {
        Provider::ALL.into_iter().find(|p| p.id().eq_ignore_ascii_case(id.trim()))
    }

    pub fn label(self) -> &'static str {
        match self {
            Provider::Anthropic => "Anthropic", // i18n-ignore: a company name
            Provider::OpenAi => "OpenAI",
            Provider::OpenRouter => "OpenRouter",
            Provider::Compatible => crate::i18n::tx("OpenAI-compatible"),
        }
    }

    /// The tick box in the AiProviders policy.
    pub fn policy_id(self) -> &'static str {
        match self {
            Provider::Anthropic => "AiProvider_Anthropic",
            Provider::OpenAi => "AiProvider_OpenAI",
            Provider::OpenRouter => "AiProvider_OpenRouter",
            Provider::Compatible => "AiProvider_Compatible",
        }
    }

    /// The model a new profile starts with: quick ones, as a start menu should be.
    pub fn default_model(self) -> &'static str {
        match self {
            Provider::Anthropic => "claude-haiku-5-5",
            Provider::OpenAi => "gpt-5-mini",
            Provider::OpenRouter => "openrouter/auto",
            Provider::Compatible => "",
        }
    }

    /// Models offered to pick from; any other can be typed.
    pub fn models(self) -> &'static [&'static str] {
        match self {
            Provider::Anthropic => &["claude-haiku-5-5", "claude-sonnet-5-5", "claude-opus-5-5"],
            _ => &[],
        }
    }

    fn default_address(self) -> &'static str {
        match self {
            Provider::Anthropic => "https://api.anthropic.com",
            Provider::OpenAi => "https://api.openai.com/v1",
            Provider::OpenRouter => "https://openrouter.ai/api/v1",
            Provider::Compatible => "http://localhost:11434/v1",
        }
    }

    /// Whether the provider can search the web on its own servers.
    pub fn searches_web(self) -> bool {
        self != Provider::Compatible
    }
}

/// How a profile proves who's asking.
#[derive(Clone, Debug, PartialEq)]
pub enum Auth {
    /// The person's own API key, from Credential Manager (none for a local endpoint).
    Key,
    /// A Microsoft Entra token for these scopes, from the person's Microsoft 365 sign-in: an organization's own
    /// endpoint or gateway.
    Entra(String),
}

/// What an Entra profile asks a token for when it doesn't say: Azure OpenAI and Azure AI services.
pub const AZURE_AI_SCOPE: &str = "https://cognitiveservices.azure.com/.default";

#[derive(Clone, Debug, PartialEq)]
pub struct Profile {
    pub name: String,
    pub provider: Provider,
    pub model: String,
    /// Empty: the provider's own address.
    pub address: String,
    /// The provider searches the web itself, so links and pictures are real.
    pub web: bool,
    pub auth: Auth,
    /// Added by the organization: not removable.
    pub org: bool,
}

/// "Name|provider|model", then optionally "|address", "|web" and "|entra" or "|entra:<scope>".
pub fn profile_of(line: &str) -> Option<Profile> {
    let parts: Vec<&str> = line.split('|').map(str::trim).collect();
    let (name, provider) = (*parts.first()?, Provider::of(parts.get(1)?)?);
    let model = parts.get(2).copied().unwrap_or("");
    let model = if model.is_empty() { provider.default_model() } else { model };
    let address = parts.get(3).copied().unwrap_or("");
    let web = parts.get(4).is_some_and(|w| w.eq_ignore_ascii_case("web"));
    let auth = match parts.get(5).copied().unwrap_or("") {
        "" => Auth::Key,
        sign if sign.eq_ignore_ascii_case("entra") => Auth::Entra(AZURE_AI_SCOPE.into()),
        sign => match sign.split_once(':') {
            Some((kind, scope)) if kind.eq_ignore_ascii_case("entra") && !scope.trim().is_empty() && !scope.contains(char::is_whitespace) => Auth::Entra(scope.trim().to_string()),
            _ => return None,
        },
    };
    let address_ok = address.is_empty() || ((address.starts_with("https://") || address.starts_with("http://")) && !address.contains(char::is_whitespace));
    // A token for the organization goes only to an address of its own, and only encrypted.
    let auth_ok = auth == Auth::Key || address.starts_with("https://");
    (!name.is_empty() && !model.is_empty() && address_ok && auth_ok).then(|| Profile { name: name.to_string(), provider, model: model.to_string(), address: address.to_string(), web, auth, org: false })
}

pub fn line_of(profile: &Profile) -> String {
    let clean = |s: &str| s.replace('|', " ").trim().to_string();
    let mut line = format!("{}|{}|{}|{}", clean(&profile.name), profile.provider.id(), clean(&profile.model), clean(&profile.address));
    if profile.web || profile.auth != Auth::Key {
        line.push_str(if profile.web { "|web" } else { "|" });
    }
    if let Auth::Entra(scope) = &profile.auth {
        line.push_str(&if scope == AZURE_AI_SCOPE { "|entra".to_string() } else { format!("|entra:{}", clean(scope)) });
    }
    line
}

/// Whether the feature is on and allowed at all.
pub fn enabled(cfg: &Config, policy: &Policies) -> bool {
    cfg.ai && policy.allows("AiAssistant")
}

/// The profiles that can be used: the organization's, then the person's own unless the organization keeps people to
/// its own, without the providers it doesn't allow.
pub fn profiles(cfg: &Config, policy: &Policies) -> Vec<Profile> {
    let org: Vec<String> = policy.added("/ai_profiles").to_vec();
    let own_allowed = policy.allows("AiOwnProfiles");
    let mut out: Vec<Profile> = Vec::new();
    for line in &cfg.ai_profiles {
        let Some(mut profile) = profile_of(line) else { continue };
        profile.org = org.iter().any(|o| o.eq_ignore_ascii_case(line));
        if (profile.org || own_allowed) && policy.allows(profile.provider.policy_id()) && !out.iter().any(|p| p.name == profile.name) {
            if !policy.allows("AiWebSearch") {
                profile.web = false;
            }
            out.push(profile);
        }
    }
    out.sort_by_key(|p| !p.org);
    out
}

/// The profile questions go to: the default one, else the first.
pub fn active(cfg: &Config, policy: &Policies) -> Option<Profile> {
    let all = profiles(cfg, policy);
    all.iter().find(|p| p.name == cfg.ai_default).or(all.first()).cloned()
}

const SECRET_KIND: &str = "ai";

/// Keys an older copy kept in a file of its own move into Credential Manager, once.
fn migrate_keys() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| crate::secrets::migrate_sealed_file(&crate::config::data_dir().join("ai-keys.bin"), SECRET_KIND));
}

/// The person's own API key for a profile, from Credential Manager.
pub fn key_for(profile: &Profile) -> String {
    migrate_keys();
    crate::secrets::get(SECRET_KIND, &profile.name).unwrap_or_default()
}

pub fn has_key(name: &str) -> bool {
    migrate_keys();
    crate::secrets::get(SECRET_KIND, name).is_some()
}

/// Whether a profile can't be used without a key the person still has to give.
pub fn needs_key(profile: &Profile) -> bool {
    profile.auth == Auth::Key && profile.provider != Provider::Compatible && !has_key(&profile.name)
}

/// Keeps a profile's key, or forgets it when empty. False when Windows wouldn't keep it.
pub fn set_key(name: &str, key: &str) -> bool {
    migrate_keys();
    crate::secrets::set(SECRET_KIND, name, key.trim())
}

/// What a question is sent with, worked out on the thread that sends it: a key, or a token from the sign-in.
pub type Credential = Box<dyn FnOnce() -> Result<String, String> + Send>;

/// Whether the organization left an old key in the AiApiKey policy, which is no longer used.
pub fn old_key_policy_set() -> bool {
    use windows::Win32::System::Registry::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
    [HKEY_LOCAL_MACHINE, HKEY_CURRENT_USER].into_iter().any(|root| crate::platform::reg_text(root, "Software\\Policies\\Startline", "AiApiKey").is_some()) // i18n-ignore: registry names
}

// ---- Asking ----

/// What the model is told: answer briefly, in HTML, with nothing that runs.
fn instructions(web: bool) -> String {
    let sources = if web {
        "Use the web search tool when the question needs current facts, and take every link and picture address from what it found." // i18n-ignore: instructions for the model
    } else {
        "You can't search the web: only link to pages and pictures whose exact addresses you are certain exist, and leave them out otherwise." // i18n-ignore: instructions for the model
    };
    [
        "You answer questions typed into the search box of a Windows Start menu. The answer fills the menu, so keep it short and to the point: a sentence or a few short paragraphs, a list or a small table when that's clearer.", // i18n-ignore: instructions for the model
        "Write the answer as an HTML fragment only, without <html>, <head> or <body>, without Markdown and without code fences. Use p, h3, h4, ul, ol, li, table, thead, tbody, tr, th, td, b, strong, i, em, code, pre, blockquote, a href and img src (https addresses only, with alt text).", // i18n-ignore: instructions for the model
        "No scripts, styles, forms, iframes or event attributes: they are removed.", // i18n-ignore: instructions for the model
        sources,
        "Answer in the language of the question.", // i18n-ignore: instructions for the model
    ]
    .join(" ")
}

/// One question or answer in a conversation.
#[derive(Clone, Debug, PartialEq)]
pub struct Turn {
    pub user: bool,
    pub text: String,
}

/// A request ready to send.
#[derive(Clone, Debug, PartialEq)]
pub struct Request {
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body: String,
}

fn address(profile: &Profile) -> String {
    let base = if profile.address.is_empty() { profile.provider.default_address() } else { &profile.address };
    base.trim_end_matches('/').to_string()
}

/// The provider's own request for this conversation, streamed.
pub fn request(profile: &Profile, key: &str, turns: &[Turn]) -> Request {
    let web = profile.web && profile.provider.searches_web();
    let messages: Vec<Value> = turns.iter().map(|t| json!({ "role": if t.user { "user" } else { "assistant" }, "content": t.text })).collect();
    let json_header = ("Content-Type".to_string(), "application/json".to_string()); // i18n-ignore: an HTTP header
    match profile.provider {
        Provider::Anthropic => {
            let model = profile.model.as_str();
            let mut body = json!({ "model": model, "max_tokens": 16000, "stream": true, "system": instructions(web), "messages": messages });
            // A gateway that takes the organization's sign-in wants it as a bearer token, as the others do.
            let credential = if profile.auth == Auth::Key { ("x-api-key".to_string(), key.to_string()) } else { ("Authorization".to_string(), format!("Bearer {key}")) }; // i18n-ignore: HTTP headers
            let mut headers = vec![json_header, credential, ("anthropic-version".into(), "2026-10-21".into())]; // i18n-ignore: HTTP headers
            // The current models take an effort; a quick answer needs little.
            if ["claude-haiku-5", "claude-sonnet-5", "claude-opus-5", "claude-fable-5", "claude-mythos-5"].iter().any(|m| model.starts_with(m)) {
                body["output_config"] = json!({ "effort": "low" });
            }
            // Where a safety classifier declines, the API answers with another model rather than not at all.
            if ["claude-opus-5-5", "claude-sonnet-5-5", "claude-fable-5", "claude-opus-5"].iter().any(|m| model.starts_with(m)) {
                body["fallbacks"] = json!("default");
                headers.push(("anthropic-beta".into(), "server-side-fallback-2026-07-01".into())); // i18n-ignore: an HTTP header
            }
            if web {
                // Haiku and models before 4.6 have the basic tool; the others its newer form.
                let older = model.starts_with("claude-haiku") || model.contains("-4-5") || model.starts_with("claude-3");
                let kind = if older { "web_search_20250305" } else { "web_search_20260209" };
                body["tools"] = json!([{ "type": kind, "name": "web_search", "max_uses": 3 }]);
            }
            Request { url: format!("{}/v1/messages", address(profile)), headers, body: body.to_string() }
        }
        Provider::OpenAi => {
            let mut body = json!({ "model": profile.model, "stream": true, "instructions": instructions(web), "input": messages });
            if web {
                body["tools"] = json!([{ "type": "web_search" }]);
            }
            let mut headers = vec![json_header];
            if !key.is_empty() {
                headers.push(("Authorization".into(), format!("Bearer {key}"))); // i18n-ignore: an HTTP header
            }
            Request { url: format!("{}/responses", address(profile)), headers, body: body.to_string() }
        }
        Provider::OpenRouter | Provider::Compatible => {
            let mut all = vec![json!({ "role": "system", "content": instructions(web) })];
            all.extend(messages);
            let mut body = json!({ "model": profile.model, "stream": true, "messages": all });
            let mut headers = vec![json_header];
            if !key.is_empty() {
                headers.push(("Authorization".into(), format!("Bearer {key}"))); // i18n-ignore: an HTTP header
            }
            if profile.provider == Provider::OpenRouter {
                headers.push(("X-Title".into(), "Startline".into())); // i18n-ignore: an HTTP header
                if web {
                    body["plugins"] = json!([{ "id": "web" }]);
                }
            }
            Request { url: format!("{}/chat/completions", address(profile)), headers, body: body.to_string() }
        }
    }
}

/// What one event of a provider's stream says.
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    Text(String),
    Done,
    Problem(String),
    Nothing,
}

/// One server-sent event's data, as the provider writes it.
pub fn event_of(provider: Provider, data: &str) -> Event {
    let data = data.trim();
    if data == "[DONE]" {
        return Event::Done;
    }
    let Ok(value) = serde_json::from_str::<Value>(data) else { return Event::Nothing };
    let problem = |v: &Value| v["error"]["message"].as_str().or_else(|| v["error"].as_str()).or_else(|| v["message"].as_str()).unwrap_or("error").to_string();
    match provider {
        Provider::Anthropic => match value["type"].as_str().unwrap_or("") {
            "content_block_delta" if value["delta"]["type"] == "text_delta" => Event::Text(value["delta"]["text"].as_str().unwrap_or("").to_string()),
            "message_delta" if value["delta"]["stop_reason"] == "refusal" => Event::Problem(crate::i18n::tr("The model declined to answer this.").into()),
            "message_stop" => Event::Done,
            "error" => Event::Problem(problem(&value)),
            _ => Event::Nothing,
        },
        Provider::OpenAi => match value["type"].as_str().unwrap_or("") {
            "response.output_text.delta" => Event::Text(value["delta"].as_str().unwrap_or("").to_string()),
            "response.completed" => Event::Done,
            "response.failed" => Event::Problem(value["response"]["error"]["message"].as_str().unwrap_or("error").to_string()),
            "error" => Event::Problem(problem(&value)),
            _ => Event::Nothing,
        },
        Provider::OpenRouter | Provider::Compatible => {
            if value.get("error").is_some() {
                return Event::Problem(problem(&value));
            }
            match value["choices"][0]["delta"]["content"].as_str() {
                Some(text) if !text.is_empty() => Event::Text(text.to_string()),
                _ => Event::Nothing,
            }
        }
    }
}

/// Splits a stream into server-sent events' data as it arrives, whatever the chunks.
#[derive(Default)]
pub struct Sse {
    pending: String,
    data: Vec<String>,
}

impl Sse {
    /// The events completed by this chunk.
    pub fn feed(&mut self, chunk: &str) -> Vec<String> {
        self.pending.push_str(chunk);
        let mut out = Vec::new();
        while let Some(end) = self.pending.find('\n') {
            let line: String = self.pending.drain(..=end).collect();
            let line = line.trim_end_matches(['\r', '\n']);
            if line.is_empty() {
                if !self.data.is_empty() {
                    out.push(self.data.join("\n"));
                    self.data.clear();
                }
            } else if let Some(data) = line.strip_prefix("data:") {
                self.data.push(data.strip_prefix(' ').unwrap_or(data).to_string());
            }
        }
        out
    }

    /// What's left when the stream ends without a blank line.
    pub fn finish(&mut self) -> Option<String> {
        if let Some(rest) = self.pending.strip_prefix("data:") {
            self.data.push(rest.trim().to_string());
        }
        self.pending.clear();
        (!self.data.is_empty()).then(|| self.data.join("\n"))
    }
}

/// An error answer's message.
fn problem_of(status: u16, body: &str) -> String {
    let value: Value = serde_json::from_str(body).unwrap_or(Value::Null);
    let message = value["error"]["message"].as_str().or_else(|| value["error"].as_str()).or_else(|| value["message"].as_str()).unwrap_or("").to_string();
    match status {
        401 | 403 => crate::i18n::tr("The API key was refused. Check it in Settings > AI.").to_string(),
        _ if message.is_empty() => crate::trf!("The provider answered {status}.", status = status),
        _ => message,
    }
}

/// The text of what has arrived, leaving a character split between two pieces to wait for the rest of it. Bytes that
/// can never be a character are replaced, not waited on.
fn take_utf8(carry: &mut Vec<u8>) -> String {
    let mut text = String::new();
    loop {
        match std::str::from_utf8(carry) {
            Ok(all) => {
                text.push_str(all);
                carry.clear();
                return text;
            }
            Err(e) => {
                let valid = e.valid_up_to();
                text.push_str(&String::from_utf8_lossy(&carry[..valid]));
                match e.error_len() {
                    Some(bad) => {
                        text.push('\u{FFFD}');
                        carry.drain(..valid + bad);
                    }
                    None => {
                        carry.drain(..valid);
                        return text;
                    }
                }
            }
        }
    }
}

/// Sends the request and hands each piece of the body to `chunk` as it arrives, until the end or `cancel`.
fn stream(request: &Request, cancel: &AtomicBool, mut chunk: impl FnMut(&str)) -> Result<(), String> {
    use windows::Foundation::Uri;
    use windows::Storage::Streams::{DataReader, InputStreamOptions, UnicodeEncoding};
    use windows::Web::Http::{HttpClient, HttpCompletionOption, HttpMethod, HttpRequestMessage, HttpStringContent};
    use windows::core::HSTRING;
    let mut run = || -> windows::core::Result<Result<(), String>> {
        let client = HttpClient::new()?;
        let message = HttpRequestMessage::Create(&HttpMethod::Post()?, &Uri::CreateUri(&HSTRING::from(&request.url))?)?;
        let headers = message.Headers()?;
        let mut kind = "application/json".to_string(); // i18n-ignore: a media type
        for (name, value) in &request.headers {
            if name.eq_ignore_ascii_case("Content-Type") {
                kind = value.clone();
            } else {
                headers.TryAppendWithoutValidation(&HSTRING::from(name), &HSTRING::from(value))?;
            }
        }
        headers.TryAppendWithoutValidation(&HSTRING::from("Accept"), &HSTRING::from("text/event-stream"))?; // i18n-ignore: HTTP header and value
        message.SetContent(&HttpStringContent::CreateFromStringWithEncodingAndMediaType(&HSTRING::from(&request.body), UnicodeEncoding::Utf8, &HSTRING::from(kind))?)?;
        use crate::m365::graph::finish_within;
        use std::time::Duration;
        // A model may think a while before its first word, and between two: never for good, and never past Esc.
        let (first, quiet) = (Duration::from_secs(90), Duration::from_secs(120));
        let sending = client.SendRequestWithOptionAsync(&message, HttpCompletionOption::ResponseHeadersRead)?;
        finish_within(&sending, first, Some(cancel))?;
        let response = sending.join()?;
        let status = response.StatusCode()?.0 as u16;
        if !(200..300).contains(&status) {
            let reading = response.Content()?.ReadAsStringAsync()?;
            finish_within(&reading, Duration::from_secs(30), Some(cancel))?;
            return Ok(Err(problem_of(status, &reading.join()?.to_string())));
        }
        let opening = response.Content()?.ReadAsInputStreamAsync()?;
        finish_within(&opening, Duration::from_secs(30), Some(cancel))?;
        let reader = DataReader::CreateDataReader(&opening.join()?)?;
        reader.SetInputStreamOptions(InputStreamOptions::Partial)?;
        let mut carry: Vec<u8> = Vec::new();
        while !cancel.load(Ordering::Relaxed) {
            let loading = reader.LoadAsync(16 * 1024)?;
            finish_within(&loading, quiet, Some(cancel))?;
            let got = loading.join()? as usize;
            if got == 0 {
                break;
            }
            let mut bytes = vec![0u8; got];
            reader.ReadBytes(&mut bytes)?;
            carry.extend_from_slice(&bytes);
            chunk(&take_utf8(&mut carry));
        }
        Ok(Ok(()))
    };
    run().unwrap_or_else(|e| Err(crate::trf!("The provider can't be reached: {message}", message = e.message())))
}

/// What has arrived of an answer so far.
#[derive(Default, Debug)]
pub struct Live {
    pub text: String,
    pub done: bool,
    pub problem: Option<String>,
}

/// One conversation: what was asked and answered, and the answer arriving now.
pub struct Chat {
    pub profile: Profile,
    pub turns: Vec<Turn>,
    pub question: String,
    pub live: Arc<Mutex<Live>>,
    cancel: Arc<AtomicBool>,
}

impl Chat {
    /// Asks `question`, after what was asked and answered before in this conversation.
    pub fn ask(profile: Profile, credential: Credential, turns: Vec<Turn>, question: String, ctx: egui::Context) -> Chat {
        let live: Arc<Mutex<Live>> = Arc::default();
        let cancel = Arc::new(AtomicBool::new(false));
        let mut asked = turns.clone();
        asked.push(Turn { user: true, text: question.clone() });
        let (slot, stop, provider) = (live.clone(), cancel.clone(), profile.provider);
        let asking = profile.clone();
        let _ = std::thread::Builder::new().name("ai".into()).spawn(move || {
            crate::platform::com_init();
            let secret = match credential() {
                Ok(secret) => secret,
                Err(problem) => {
                    let mut live = slot.lock().unwrap_or_else(|e| e.into_inner());
                    live.problem = Some(problem);
                    live.done = true;
                    ctx.request_repaint();
                    return;
                }
            };
            let request = request(&asking, &secret, &asked);
            crate::log::verbose(&format!("asking {} ({:?})", asking.provider.id(), asking.auth)); // i18n-ignore: a log line
            let secret_given = !secret.is_empty();
            drop(secret);
            if secret_given && !crate::calendars::safe_for_password(&request.url) {
                let mut live = slot.lock().unwrap_or_else(|e| e.into_inner());
                live.problem = Some(crate::i18n::tr("A key is only sent to an https:// address or to this PC.").into());
                live.done = true;
                ctx.request_repaint();
                return;
            }
            let mut sse = Sse::default();
            let take = |events: Vec<String>, slot: &Mutex<Live>| {
                let mut live = slot.lock().unwrap_or_else(|e| e.into_inner());
                for data in events {
                    match event_of(provider, &data) {
                        Event::Text(text) => live.text.push_str(&text),
                        Event::Done => live.done = true,
                        Event::Problem(problem) => live.problem = Some(problem),
                        Event::Nothing => {}
                    }
                }
            };
            let result = stream(&request, &stop, |chunk| {
                take(sse.feed(chunk), &slot);
                ctx.request_repaint();
            });
            take(sse.finish().into_iter().collect(), &slot);
            let mut live = slot.lock().unwrap_or_else(|e| e.into_inner());
            if let Err(problem) = result {
                live.problem = Some(problem);
            }
            if live.text.is_empty() && live.problem.is_none() && !stop.load(Ordering::Relaxed) {
                live.problem = Some(crate::i18n::tr("The provider sent no answer.").into());
            }
            live.done = true;
            ctx.request_repaint();
        });
        Chat { profile, turns, question, live, cancel }
    }

    /// The whole conversation so far, the answer arriving now last, for a follow-up.
    pub fn history(&self) -> Vec<Turn> {
        let mut turns = self.turns.clone();
        turns.push(Turn { user: true, text: self.question.clone() });
        let live = self.live.lock().unwrap_or_else(|e| e.into_inner());
        if !live.text.is_empty() {
            turns.push(Turn { user: false, text: live.text.clone() });
        }
        turns
    }
}

impl Drop for Chat {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}

// ---- Showing the answer ----

/// The model's HTML made safe to show: only formatting, links and https pictures, nothing that runs, loads a frame or
/// sends a form. Links get no opener and no referrer; they open in the browser, never in the menu.
pub fn sanitize(html: &str) -> String {
    let html = html.trim();
    // Code fences some models put around HTML anyway.
    let html = html.strip_prefix("```html").or_else(|| html.strip_prefix("```")).unwrap_or(html);
    let html = html.strip_suffix("```").unwrap_or(html);
    let html = pictures_as_links(html);
    ammonia::Builder::default()
        .rm_tags(["img"])
        .url_schemes(["https", "http", "mailto"].into_iter().collect())
        .link_rel(Some("noopener noreferrer nofollow")) // i18n-ignore: link attributes
        .add_clean_content_tags(["head", "title", "form", "noscript", "template"])
        .attribute_filter(|element, attribute, value| match (element, attribute) {
            ("img", "src") if !value.starts_with("https://") => None,
            _ => Some(value.into()),
        })
        .clean(&html)
        .to_string()
}

/// Pictures as links to them, named by their alt text: a picture loads by itself, and its address could carry the
/// conversation to whoever a web page the model read told it to send it to. A link only goes when it's clicked.
fn pictures_as_links(html: &str) -> String {
    use std::sync::LazyLock;
    static IMG: LazyLock<regex::Regex> = LazyLock::new(|| regex::Regex::new(r#"(?is)<img\b([^>]*)>"#).expect("a valid pattern"));
    static ATTR: LazyLock<regex::Regex> = LazyLock::new(|| regex::Regex::new(r#"(?is)\b(src|alt)\s*=\s*(?:"([^"]*)"|'([^']*)'|([^\s>]+))"#).expect("a valid pattern"));
    IMG.replace_all(html, |found: &regex::Captures| {
        let (mut src, mut alt) = (String::new(), String::new());
        for attr in ATTR.captures_iter(&found[1]) {
            let value = attr.get(2).or(attr.get(3)).or(attr.get(4)).map_or("", |m| m.as_str()).to_string();
            if attr[1].eq_ignore_ascii_case("src") { src = value } else { alt = value }
        }
        let name = if alt.trim().is_empty() { crate::i18n::tr("Picture").to_string() } else { crate::trf!("Picture: {name}", name = alt.trim()) };
        // Only https pictures become links; ammonia cleans what's put here like the rest.
        if src.starts_with("https://") { format!(r#"<a href="{}">{}</a>"#, src.replace('"', "&quot;"), name.replace('<', "&lt;")) } else { String::new() }
    })
    .into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn organizations_decide_who_is_asked() {
        let own = Config { ai: true, ai_profiles: vec!["Mine|openai|gpt-5-mini||web".into(), "Local|compatible|llama3.2|http://localhost:11434/v1".into()], ai_default: "Local".into(), ..Config::default() };
        let free = Policies::default();
        assert!(enabled(&own, &free));
        assert_eq!(active(&own, &free).unwrap().name, "Local", "the one picked");
        assert!(!enabled(&Config::default(), &free), "off at first");

        let org_line = "Company|anthropic||https://ai-gateway.example|web|entra:api://ai-gateway/.default";
        let policy = Policies::from_raw(&crate::policy::tests_raw(json!({
            "AiProfiles": [org_line],
            "AiOwnProfiles": 0,
            "AiWebSearch": 0,
            "Allow_AiProvider_Compatible": 0,
            // An old copy's organization key: never used any more.
            "AiApiKey": "org-key",
        })));
        let mut cfg = own.clone();
        policy.enforce(&mut cfg);
        let usable = profiles(&cfg, &policy);
        assert_eq!(usable.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["Company"], "only the organization's profile");
        assert!(usable[0].org && !usable[0].web, "web search taken away");
        assert_eq!(usable[0].auth, Auth::Entra("api://ai-gateway/.default".into()), "it signs in with the person's Microsoft 365 account");
        assert!(!needs_key(&usable[0]));
        assert_eq!(active(&cfg, &policy).unwrap().name, "Company", "the picked one isn't allowed any more");
        assert!(!serde_json::to_string(&cfg).unwrap().contains("org-key"), "no key from policy anywhere in the settings");
        let sent = request(&usable[0], "eyJ0-token", &[Turn { user: true, text: "Hi".into() }]);
        assert!(sent.headers.contains(&("Authorization".into(), "Bearer eyJ0-token".into())) && !sent.headers.iter().any(|(k, _)| k == "x-api-key"), "a token goes as a bearer token");

        let off = Policies::from_raw(&crate::policy::tests_raw(json!({ "AiAssistant": 0 })));
        let mut cfg = own.clone();
        off.enforce(&mut cfg);
        assert!(!enabled(&cfg, &off), "turned off for everyone");
    }

    #[test]
    fn hostile_html_is_made_harmless() {
        let hostile = r#"```html
<h3 onclick="steal()">Paris</h3><script>alert(1)</script><style>body{display:none}</style>
<p>See <a href="javascript:alert(2)">this</a>, <a href="https://en.wikipedia.org/wiki/Paris" target="_blank">Wikipedia</a>.</p>
<img src="https://upload.wikimedia.org/eiffel.jpg" onerror="alert(3)" alt="Eiffel Tower"><img src="http://example.com/x.png"><img src="data:image/png;base64,AAAA">
<iframe src="https://evil.example"></iframe><form action="https://evil.example"><input name="pw"></form><svg onload="alert(4)"></svg>
```"#;
        let clean = sanitize(hostile);
        for bad in ["script", "alert", "onclick", "onerror", "onload", "javascript:", "<style", "display:none", "iframe", "<form", "<input", "data:", "http://example.com", "target="] {
            assert!(!clean.contains(bad), "{bad} left in: {clean}");
        }
        assert!(clean.contains("<h3>Paris</h3>"));
        assert!(clean.contains(r#"href="https://en.wikipedia.org/wiki/Paris""#) && clean.contains("noopener"));
        // Pictures are links, loaded only when clicked, so an address can't carry anything away by itself.
        assert!(!clean.contains("<img"), "{clean}");
        assert!(clean.contains(r#"href="https://upload.wikimedia.org/eiffel.jpg""#) && clean.contains("Picture: Eiffel Tower"), "{clean}");
        assert_eq!(pictures_as_links(r#"<img alt='A "cat"' src=https://x.test/c.png>"#), r#"<a href="https://x.test/c.png">Picture: A "cat"</a>"#);
        assert!(!clean.contains("```"));
        assert_eq!(sanitize("<p>Half an ans"), "<p>Half an ans</p>", "an answer still arriving shows as far as it goes");
    }

    #[test]
    fn profiles_are_written_and_read_back() {
        let line = "Work|anthropic|claude-sonnet-5-5||web";
        let profile = profile_of(line).unwrap();
        assert_eq!((profile.provider, profile.model.as_str(), profile.web), (Provider::Anthropic, "claude-sonnet-5-5", true));
        assert_eq!(line_of(&profile), line);
        assert_eq!(profile_of("Quick|anthropic").unwrap().model, "claude-haiku-5-5", "Haiku unless another is named");
        assert_eq!(profile_of("Local|compatible|llama3.2|http://localhost:11434/v1").unwrap().address, "http://localhost:11434/v1");
        assert_eq!(profile_of("Local|compatible"), None, "an endpoint of one's own needs a model");
        assert_eq!(profile_of("Bad|anthropic|m|file:///c:/x"), None);
        assert_eq!(profile_of("Bad|nobody|m"), None);
        // An organization's endpoint with the person's Microsoft 365 sign-in.
        let azure = profile_of("Azure|compatible|gpt-5-mini|https://contoso.openai.azure.com/openai/v1||entra").unwrap();
        assert_eq!(azure.auth, Auth::Entra(AZURE_AI_SCOPE.into()));
        assert_eq!(line_of(&azure), "Azure|compatible|gpt-5-mini|https://contoso.openai.azure.com/openai/v1||entra");
        let gateway = profile_of("Gateway|openai|gpt-5|https://apim.contoso.com/ai|web|entra:api://contoso-ai/.default").unwrap();
        assert_eq!(line_of(&gateway), "Gateway|openai|gpt-5|https://apim.contoso.com/ai|web|entra:api://contoso-ai/.default");
        assert_eq!(profile_of("Plain|compatible|m|http://ai.contoso.com/v1||entra"), None, "a token only goes encrypted");
        assert_eq!(profile_of("Odd|openai|m|https://x.test||sometimes"), None);
        // Text that can never be a character doesn't hold up what follows.
        let mut carry = b"ok \xff then \xe2\x82".to_vec();
        assert_eq!(take_utf8(&mut carry), "ok \u{FFFD} then ");
        carry.push(0xac);
        assert_eq!(take_utf8(&mut carry), "\u{20AC}");
    }

    #[test]
    fn each_provider_gets_its_own_request() {
        let turns = [Turn { user: true, text: "What's 2+2?".into() }, Turn { user: false, text: "<p>4</p>".into() }, Turn { user: true, text: "And times 3?".into() }];
        let anthropic = request(&profile_of("A|anthropic||https://mock.test/|web").unwrap(), "sk-a", &turns);
        assert_eq!(anthropic.url, "https://mock.test/v1/messages");
        let body: Value = serde_json::from_str(&anthropic.body).unwrap();
        assert_eq!(body["model"], "claude-haiku-5-5");
        assert_eq!(body["stream"], true);
        assert_eq!(body["messages"].as_array().unwrap().len(), 3);
        assert_eq!(body["messages"][1]["role"], "assistant");
        assert_eq!(body["tools"][0]["type"], "web_search_20250305", "Haiku has the basic web search");
        assert_eq!(body["output_config"]["effort"], "low");
        assert!(body.get("thinking").is_none());
        assert!(anthropic.headers.contains(&("x-api-key".into(), "sk-a".into())) && anthropic.headers.contains(&("anthropic-version".into(), "2026-10-21".into())));
        let opus = request(&profile_of("O|anthropic|claude-opus-5-5||web").unwrap(), "k", &turns);
        let body: Value = serde_json::from_str(&opus.body).unwrap();
        assert_eq!((body["tools"][0]["type"].as_str(), body["fallbacks"].as_str()), (Some("web_search_20260209"), Some("default")));
        assert!(opus.headers.iter().any(|(k, v)| k == "anthropic-beta" && v == "server-side-fallback-2026-07-01"));

        let openai = request(&profile_of("O|openai|gpt-5-mini||web").unwrap(), "sk-o", &turns);
        assert_eq!(openai.url, "https://api.openai.com/v1/responses");
        let body: Value = serde_json::from_str(&openai.body).unwrap();
        assert_eq!((body["tools"][0]["type"].as_str(), body["input"].as_array().map(|a| a.len())), (Some("web_search"), Some(3)));

        let router = request(&profile_of("R|openrouter|openrouter/auto||web").unwrap(), "sk-r", &turns);
        let body: Value = serde_json::from_str(&router.body).unwrap();
        assert_eq!(router.url, "https://openrouter.ai/api/v1/chat/completions");
        assert_eq!((body["plugins"][0]["id"].as_str(), body["messages"][0]["role"].as_str()), (Some("web"), Some("system")));

        let local = request(&profile_of("L|compatible|llama3.2|http://localhost:1234/v1/|web").unwrap(), "", &turns);
        assert_eq!(local.url, "http://localhost:1234/v1/chat/completions");
        assert!(!local.headers.iter().any(|(k, _)| k == "Authorization"), "no key, no header");
        assert!(serde_json::from_str::<Value>(&local.body).unwrap().get("plugins").is_none());
        assert!(local.body.contains("only link to pages"), "without web search the model is told to be careful with addresses");
    }

    #[test]
    fn streams_are_read_in_each_providers_format() {
        let mut sse = Sse::default();
        let mut events = sse.feed("event: content_block_delta\ndata: {\"type\":\"content_block_delta\",\"index\":0,\"delta\":{\"type\":\"text_delta\",\"text\":\"<p>Hel\"}}\n\nevent: content_block_delta\ndata: {\"type\":\"content_bl");
        events.extend(sse.feed("ock_delta\",\"index\":0,\"delta\":{\"type\":\"text_delta\",\"text\":\"lo</p>\"}}\r\n\r\ndata: {\"type\":\"message_stop\"}\n\n"));
        let parsed: Vec<Event> = events.iter().map(|d| event_of(Provider::Anthropic, d)).collect();
        assert_eq!(parsed, [Event::Text("<p>Hel".into()), Event::Text("lo</p>".into()), Event::Done], "events split across pieces join up");
        assert!(matches!(event_of(Provider::Anthropic, r#"{"type":"error","error":{"type":"overloaded_error","message":"Overloaded"}}"#), Event::Problem(p) if p == "Overloaded"));
        assert!(matches!(event_of(Provider::Anthropic, r#"{"type":"message_delta","delta":{"stop_reason":"refusal"}}"#), Event::Problem(_)));
        assert_eq!(event_of(Provider::Anthropic, r#"{"type":"content_block_delta","delta":{"type":"thinking_delta","thinking":""}}"#), Event::Nothing);
        assert_eq!(event_of(Provider::OpenAi, r#"{"type":"response.output_text.delta","delta":"Hi"}"#), Event::Text("Hi".into()));
        assert_eq!(event_of(Provider::OpenAi, r#"{"type":"response.completed","response":{}}"#), Event::Done);
        assert_eq!(event_of(Provider::OpenRouter, r#"{"choices":[{"delta":{"content":"Yo"}}]}"#), Event::Text("Yo".into()));
        assert_eq!(event_of(Provider::Compatible, "[DONE]"), Event::Done);
        assert_eq!(event_of(Provider::OpenRouter, ": OPENROUTER PROCESSING"), Event::Nothing);
        assert!(matches!(event_of(Provider::OpenRouter, r#"{"error":{"message":"No credits"}}"#), Event::Problem(p) if p == "No credits"));
        assert_eq!(problem_of(500, r#"{"error":{"message":"boom"}}"#), "boom");
    }
}
