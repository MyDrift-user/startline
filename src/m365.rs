//! Microsoft 365: one optional work or school account, for a calendar beside the menu and for people and mail in
//! search. Everything is off until the person or an administrator turns it on, Microsoft is asked only for what's
//! switched on, and nothing is sent anywhere but Microsoft's sign-in and Graph.

#[path = "m365_auth.rs"]
pub mod auth;
#[path = "m365_calendar.rs"]
pub mod calendar;
#[path = "m365_graph.rs"]
pub mod graph;
#[path = "m365_page.rs"]
pub mod page;
#[path = "m365_panel.rs"]
pub mod panel;
#[cfg(test)]
#[path = "m365_tests.rs"]
mod tests;

use crate::config::Config;
use crate::styles::Experience;
use auth::SignInError;
use graph::{Graph, GraphError, HttpGraph, Me, Tokens};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Startline's own app registration in Microsoft Entra: multi-tenant, a public client with no secret (a client ID
/// isn't one). Empty until it's registered; see "Microsoft 365 app registration" in the README for its settings.
const STARTLINE_CLIENT_ID: &str = "";

/// The app registration built into this copy: STARTLINE_M365_CLIENT_ID when it was built (package.ps1 -M365ClientId,
/// or the release workflow's repository variable), else Startline's own.
pub const BUILT_IN_CLIENT_ID: &str = match option_env!("STARTLINE_M365_CLIENT_ID") {
    Some(id) => id,
    None => STARTLINE_CLIENT_ID,
};

/// The tenant built into this copy, from STARTLINE_M365_TENANT_ID when it was built.
pub const BUILT_IN_TENANT_ID: &str = match option_env!("STARTLINE_M365_TENANT_ID") {
    Some(id) => id,
    None => "",
};

/// Where accounts sign in when no tenant is set: any work or school account, never a personal one.
pub const ANY_TENANT: &str = "organizations";

/// Where the app registration or tenant in use was set.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Source {
    /// Settings: the person's own, or Group Policy's (fixed, or a default they haven't changed).
    Settings,
    /// The MSI's M365CLIENTID or setup.exe's /M365CLIENTID=, in Startline's own registry key.
    Installer,
    /// Built into the program.
    BuiltIn,
}

/// The first usable value: the settings' (the person's or Group Policy's), then the installer's, then the built-in one.
pub fn pick(settings: &str, installer: &str, built_in: &str, usable: fn(&str) -> bool) -> Option<(String, Source)> {
    [(settings, Source::Settings), (installer, Source::Installer), (built_in, Source::BuiltIn)].into_iter().find(|(value, _)| usable(value)).map(|(value, source)| (value.trim().to_string(), source))
}

/// What's used when the settings don't say: the installer's, then the built-in one.
pub fn fallback_client_id() -> Option<String> {
    pick("", &installed().client_id, BUILT_IN_CLIENT_ID, is_guid).map(|(id, _)| id)
}

pub fn fallback_tenant() -> String {
    pick("", &installed().tenant, BUILT_IN_TENANT_ID, is_tenant).map_or_else(|| ANY_TENANT.into(), |(tenant, _)| tenant)
}

/// What the installer wrote into Startline's own key: HKLM\Software\Startline for a for-this-PC install,
/// HKCU\Software\Startline for one account. The PC's wins. Read once: an installer closes Startline anyway.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Installed {
    pub client_id: String,
    pub tenant: String,
}

pub fn installed() -> &'static Installed {
    static INSTALLED: std::sync::OnceLock<Installed> = std::sync::OnceLock::new();
    INSTALLED.get_or_init(|| {
        use windows::Win32::System::Registry::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
        let read = |name: &str| [HKEY_LOCAL_MACHINE, HKEY_CURRENT_USER].into_iter().find_map(|root| crate::platform::reg_text(root, "Software\\Startline", name).filter(|v| !v.trim().is_empty())).unwrap_or_default();
        Installed { client_id: read("M365ClientId"), tenant: read("M365TenantId") }
    })
}

/// The app registration in use and where it was set: the settings, then the installer, then the build.
pub fn client_source(cfg: &Config) -> Option<(String, Source)> {
    pick(&cfg.m365_client_id, &installed().client_id, BUILT_IN_CLIENT_ID, is_guid)
}

/// The tenant in use and where it was set, in the same order. None: any work or school account.
pub fn tenant_source(cfg: &Config) -> Option<(String, Source)> {
    pick(&cfg.m365_tenant, &installed().tenant, BUILT_IN_TENANT_ID, is_tenant)
}

/// How wide the calendar panel makes the menu.
pub const PANEL_WIDTH: f32 = 300.0;

pub fn is_guid(text: &str) -> bool {
    let parts: Vec<&str> = text.trim().split('-').collect();
    parts.len() == 5 && parts.iter().zip([8, 4, 4, 4, 12]).all(|(part, len)| part.len() == len && part.chars().all(|c| c.is_ascii_hexdigit()))
}

/// A tenant's ID or one of its domains.
pub fn is_tenant(text: &str) -> bool {
    let text = text.trim();
    !text.is_empty() && text.len() <= 255 && text.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-')
}

/// The app registration to sign in with.
pub fn client_id(cfg: &Config) -> Option<String> {
    client_source(cfg).map(|(id, _)| id)
}

/// Where accounts sign in: the tenant set somewhere, else any work or school account. "common" as an older copy
/// wrote it means the same.
pub fn tenant(cfg: &Config) -> String {
    match tenant_source(cfg) {
        Some((tenant, _)) if !tenant.eq_ignore_ascii_case("common") => tenant,
        _ => ANY_TENANT.into(),
    }
}

/// Whether this copy can sign in at all: it needs an app registration.
pub fn available(cfg: &Config) -> bool {
    client_id(cfg).is_some()
}

pub fn signed_in(cfg: &Config) -> bool {
    cfg.m365 && available(cfg) && !cfg.m365_account_id.is_empty()
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Feature {
    Calendar,
    People,
    Mail,
}

/// Whether a feature is switched on and can work: someone is signed in.
pub fn feature_on(cfg: &Config, feature: Feature) -> bool {
    signed_in(cfg) && wanted(cfg, feature)
}

fn wanted(cfg: &Config, feature: Feature) -> bool {
    match feature {
        Feature::Calendar => cfg.m365_calendar,
        Feature::People => cfg.m365_people,
        Feature::Mail => cfg.m365_mail,
    }
}

/// What Microsoft is asked for: who's signed in, and only what the features switched on need.
pub fn scopes(cfg: &Config) -> Vec<&'static str> {
    let mut scopes = vec!["User.Read"];
    if wanted(cfg, Feature::People) {
        scopes.push("User.ReadBasic.All");
    }
    if wanted(cfg, Feature::Calendar) {
        scopes.push("Calendars.ReadWrite");
    }
    if wanted(cfg, Feature::Mail) {
        scopes.push("Mail.ReadBasic");
    }
    scopes
}

/// Whether there's a calendar to show: the Microsoft 365 one, or one subscribed to.
pub fn has_calendar(cfg: &Config) -> bool {
    feature_on(cfg, Feature::Calendar) || !cfg.calendars.is_empty()
}

/// Whether the calendar panel is beside the menu: switched on, a calendar to show, and a look that has room for it.
pub fn panel_shown(cfg: &Config) -> bool {
    cfg.calendar_panel && has_calendar(cfg) && matches!(cfg.experience, Experience::Windows11 | Experience::Startline)
}

/// Whether a sign-in error means the organization has to approve Startline first.
pub fn needs_admin_consent(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    // Not AADSTS65001 or consent_required: those only say nobody agreed yet, which the person may do themselves when
    // they sign in again; it's the interactive sign-in that tells whether an administrator has to.
    ["aadsts90094", "aadsts90095", "aadsts900941", "aadsts90099", "admin approval", "admin_consent", "adminconsent"].iter().any(|sign| lower.contains(sign)) // i18n-ignore: error codes
}

/// Whether a sign-in error means the organization's Conditional Access or assignment rules stop this person, device or
/// place from using Startline: something to fix with IT, not by signing in again.
pub fn blocked_by_rules(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    // 53000-53004: device not compliant or not joined, app or place not allowed, setup needed; 530002/530003: the same
    // from the broker; 50105: not assigned to the app; 50097: device authentication needed; 50131: blocked by policy.
    ["aadsts53000", "aadsts53001", "aadsts53002", "aadsts53003", "aadsts53004", "aadsts530002", "aadsts530003", "aadsts50105", "aadsts50097", "aadsts50131"].iter().any(|sign| lower.contains(sign)) // i18n-ignore: error codes
}

/// Whether a sign-in error only needs the person again: multifactor authentication, a password change, a new
/// permission, an expired session.
pub fn needs_person(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    ["interaction_required", "invalid_grant", "consent_required", "aadsts65001", "aadsts50076", "aadsts50079", "aadsts50074", "aadsts50173", "aadsts700082", "aadsts70043", "insufficient_claims"].iter().any(|sign| lower.contains(sign)) // i18n-ignore: error codes
}

/// The address an administrator opens to approve Startline for their organization.
pub fn admin_consent_link(cfg: &Config) -> Option<String> {
    Some(format!("{}/{}/adminconsent?client_id={}", login_base(), tenant(cfg), client_id(cfg)?))
}

/// Microsoft's sign-in; in tests, a stand-in on this PC.
pub fn login_base() -> String {
    #[cfg(test)]
    if let Some(mock) = mock_base() {
        return format!("{mock}/login");
    }
    "https://login.microsoftonline.com".into()
}

// Where the sign-in and Graph stand-ins of a test answer, for the test's own thread only.
#[cfg(test)]
thread_local! {
    pub static MOCK: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) };
}

#[cfg(test)]
pub fn mock_base() -> Option<String> {
    MOCK.with(|m| m.borrow().clone())
}

/// Whether the Teams app is there to take msteams: links.
pub fn teams_installed() -> bool {
    crate::platform::has_protocol("msteams")
}

/// A Teams address, opened in the Teams app when it's there and in the browser otherwise.
pub fn teams_link(url: &str, installed: bool) -> String {
    match url.strip_prefix("https://teams.microsoft.com") {
        Some(rest) if installed => format!("msteams:{rest}"),
        _ => url.to_string(),
    }
}

pub fn chat_link(upn: &str, installed: bool) -> String {
    teams_link(&format!("https://teams.microsoft.com/l/chat/0/0?users={}", crate::search::percent_encode(upn)), installed)
}

pub fn call_link(upn: &str, installed: bool) -> String {
    teams_link(&format!("https://teams.microsoft.com/l/call/0/0?users={}", crate::search::percent_encode(upn)), installed)
}

pub fn mail_link(address: &str) -> String {
    format!("mailto:{address}")
}

// ---- What's kept on disk ----

/// Where the sign-in's own files are: a refresh token after a browser sign-in, and the calendar's last answer. Both
/// encrypted for this Windows account.
#[derive(Clone, Debug)]
pub struct Store {
    pub dir: PathBuf,
}

impl Store {
    pub fn app() -> Store {
        Store { dir: crate::config::data_dir() }
    }

    fn refresh_file(&self) -> PathBuf {
        self.dir.join("m365-refresh.bin")
    }

    pub fn calendar_file(&self) -> PathBuf {
        self.dir.join("m365-calendar.bin")
    }

    /// Kept with DPAPI rather than in Credential Manager: a refresh token can be longer than Credential Manager keeps.
    pub fn save_refresh(&self, token: &str) {
        if let Some(sealed) = auth::protect(token.as_bytes()) {
            crate::config::write_atomic(&self.refresh_file(), &sealed);
        }
    }

    pub fn load_refresh(&self) -> Option<String> {
        let sealed = std::fs::read(self.refresh_file()).ok()?;
        String::from_utf8(auth::unprotect(&sealed)?).ok().filter(|t| !t.is_empty())
    }

    /// Everything the sign-in left on disk.
    pub fn clear(&self) {
        let _ = std::fs::remove_file(self.refresh_file());
        let _ = std::fs::remove_file(self.calendar_file());
    }
}

// ---- Tokens ----

/// Access tokens for Graph: from Windows's account broker, or from the refresh token of a browser sign-in. Only ever
/// kept in memory, until they run out.
struct SignInTokens {
    client_id: String,
    tenant: String,
    account_id: String,
    scopes: Arc<Mutex<Vec<&'static str>>>,
    store: Store,
    cached: Mutex<Option<(String, Instant)>>,
    /// Tokens for other resources, by their scopes.
    others: Mutex<std::collections::HashMap<String, (String, Instant)>>,
}

impl SignInTokens {
    /// A new token for these scopes, without asking the person: from the refresh token, else from the broker.
    fn fetch(&self, scopes: &[&str]) -> Result<(String, Instant), GraphError> {
        crate::log::verbose(&format!("a new token for {}", scopes.join(" "))); // i18n-ignore: a log line
        let (token, lasts) = match self.store.load_refresh() {
            Some(refresh) => {
                let granted = auth::refresh(&self.tenant, &self.client_id, scopes, &refresh)?;
                if !granted.refresh.is_empty() {
                    self.store.save_refresh(&granted.refresh);
                }
                (granted.access, granted.lasts)
            }
            None => (auth::broker_token(&self.tenant, &self.client_id, scopes, &self.account_id)?, 3000),
        };
        Ok((token, Instant::now() + Duration::from_secs(lasts)))
    }
}

fn fresh(slot: Option<&(String, Instant)>) -> Option<String> {
    slot.filter(|(_, until)| Instant::now() + Duration::from_secs(60) < *until).map(|(token, _)| token.clone())
}

impl Tokens for SignInTokens {
    fn token(&self) -> Result<String, GraphError> {
        let mut cached = self.cached.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(token) = fresh(cached.as_ref()) {
            return Ok(token);
        }
        let scopes = self.scopes.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let got = self.fetch(&scopes)?;
        *cached = Some(got.clone());
        Ok(got.0)
    }

    fn forget(&self) {
        *self.cached.lock().unwrap_or_else(|e| e.into_inner()) = None;
        self.others.lock().unwrap_or_else(|e| e.into_inner()).clear();
    }

    fn token_for(&self, scopes: &[&str]) -> Result<String, GraphError> {
        let key = scopes.join(" ");
        let mut others = self.others.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(token) = fresh(others.get(&key)) {
            return Ok(token);
        }
        let got = self.fetch(scopes)?;
        others.insert(key, got.clone());
        Ok(got.0)
    }
}

/// A signed-in account, while it's in use.
pub struct Session {
    pub client_id: String,
    pub tenant: String,
    pub account_id: String,
    pub graph: Arc<dyn Graph>,
    pub store: Store,
    scopes: Arc<Mutex<Vec<&'static str>>>,
    tokens: Arc<dyn Tokens>,
    /// Who it is, once Graph said.
    pub me: Mutex<Option<Me>>,
    /// Whether Windows's account broker holds its tokens, to tell it to forget them on sign-out.
    broker: bool,
}

impl Session {
    /// The session for the account in the settings, talking to the real Graph.
    pub fn open(cfg: &Config, store: Store) -> Option<Session> {
        let (client_id, tenant) = (client_id(cfg)?, tenant(cfg));
        let scopes = Arc::new(Mutex::new(scopes(cfg)));
        let broker = store.load_refresh().is_none();
        let tokens: Arc<dyn Tokens> = Arc::new(SignInTokens { client_id: client_id.clone(), tenant: tenant.clone(), account_id: cfg.m365_account_id.clone(), scopes: scopes.clone(), store: store.clone(), cached: Mutex::new(None), others: Mutex::default() });
        let graph: Arc<dyn Graph> = Arc::new(HttpGraph { tokens: tokens.clone() });
        Some(Session { client_id, tenant, account_id: cfg.m365_account_id.clone(), graph, store, scopes, tokens, me: Mutex::new(None), broker })
    }

    /// A session over any Graph and tokens, for tests.
    #[cfg(test)]
    pub fn with(cfg: &Config, store: Store, graph: Arc<dyn Graph>, tokens: Arc<dyn Tokens>) -> Session {
        Session { client_id: client_id(cfg).unwrap_or_default(), tenant: tenant(cfg), account_id: cfg.m365_account_id.clone(), graph, store, scopes: Arc::new(Mutex::new(scopes(cfg))), tokens, me: Mutex::new(None), broker: false }
    }

    /// Whether this session is still the one the settings describe.
    pub fn fits(&self, cfg: &Config) -> bool {
        client_id(cfg).as_deref() == Some(self.client_id.as_str()) && tenant(cfg) == self.tenant && cfg.m365_account_id == self.account_id
    }

    /// The features switched on changed: tokens from now on carry what they need.
    pub fn set_scopes(&self, cfg: &Config) {
        let wanted = scopes(cfg);
        let mut scopes = self.scopes.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if *scopes != wanted {
            *scopes = wanted;
            self.tokens.forget();
        }
    }

    pub fn scopes(&self) -> Vec<&'static str> {
        self.scopes.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone()
    }

    /// A token for another resource the organization runs, such as its AI gateway, from this sign-in.
    pub fn token_for(&self, scopes: &[&str]) -> Result<String, GraphError> {
        self.tokens.token_for(scopes)
    }

    /// Who's signed in, asked of Graph once.
    pub fn who(&self) -> Result<Me, GraphError> {
        if let Some(me) = self.me.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone() {
            return Ok(me);
        }
        let me = graph::parse_me(&self.graph.get(graph::ME_PATH, &[])?).ok_or(GraphError::SignInNeeded)?;
        *self.me.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(me.clone());
        Ok(me)
    }

    /// Forgets everything of the sign-in: tokens in memory, the files on disk, the account in the settings, and the
    /// tokens Windows's account broker holds for Startline.
    pub fn sign_out(&self, cfg: &mut Config) {
        self.tokens.forget();
        *self.me.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = None;
        self.store.clear();
        if self.broker && !self.account_id.is_empty() {
            auth::broker_forget(&self.tenant, &self.client_id, &self.account_id);
        }
        cfg.m365_account_id.clear();
    }
}

/// What's left after signing out when there's no session (it never opened): the files, and the account's id.
pub fn forget_everything(cfg: &mut Config, store: &Store) {
    store.clear();
    cfg.m365_account_id.clear();
}

/// Signs in: through Windows's account broker over the window `hwnd`, else through the browser. The account's id.
pub fn sign_in(hwnd: isize, cfg: &Config, store: &Store, cancel: &std::sync::atomic::AtomicBool) -> Result<String, SignInError> {
    let client = client_id(cfg).ok_or_else(|| SignInError::Failed(crate::i18n::tr("No app registration").into()))?;
    let (tenant, scopes) = (tenant(cfg), scopes(cfg));
    match auth::broker_sign_in(hwnd, &tenant, &client, &scopes) {
        Ok((_, account)) if !account.is_empty() => {
            // The broker keeps the tokens now; a refresh token from an earlier browser sign-in has no use.
            store.clear();
            return Ok(account);
        }
        // Answers about the person or the organization: the browser would only say the same.
        Err(error @ (SignInError::Cancelled | SignInError::AdminConsent | SignInError::Blocked(_))) => return Err(error),
        // No broker, or one that can't use this registration (no broker redirect address registered for it).
        Err(error) => crate::log::info(&format!("the account broker didn't sign in ({}), trying the browser", match error { SignInError::NoBroker => "not available", _ => "failed" })), // i18n-ignore: a log line
        Ok(_) => {}
    }
    let granted = auth::browser_sign_in(&tenant, &client, &scopes, cancel)?;
    let bearer = format!("Bearer {}", granted.access);
    let (status, body) = graph::http("GET", &format!("{}{}", graph::graph_base(), graph::ME_PATH), &[("Authorization", bearer.as_str())], None).map_err(SignInError::Failed)?; // i18n-ignore: an HTTP header
    let me = graph::parse_me(&body).filter(|_| (200..300).contains(&status)).ok_or_else(|| SignInError::Failed(crate::i18n::tr("Microsoft didn't say who signed in.").into()))?;
    store.save_refresh(&granted.refresh);
    Ok(me.id)
}
