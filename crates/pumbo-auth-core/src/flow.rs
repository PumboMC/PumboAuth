//! The login of every online player: who logs in automatically (premium,
//! session), who has to register or log in, the player commands, and the
//! effects a platform layer carries out.
//!
//! A player who has to log in is held (dark screen on the client only, hidden,
//! protected, actions cancelled) and stands at their own place: a player who
//! walks farther than [`ANCHOR_RADIUS`] from where the prompt found them is put
//! back. When PumboFilter checks the player first, PumboAuth waits for it
//! ([`Auth::filter_state`]) and leaves the movement alone meanwhile (the
//! gravity check needs it).
//!
//! Every call takes the time (`now` in Unix ms) and returns [`Effect`]s.

use std::collections::HashMap;
use std::time::Duration;

use pumbo_common::gate::Hold;
use pumbo_common::id::{Uuid, ip_key_str, name_key};
use pumbo_common::lang::Lang;
use pumbo_common::rich::{Click, Text};
use pumbo_common::store::{Store, StoreError};
use pumbo_common::style;
use pumbo_common::text::{Args, Style};

use crate::config::AuthSettings;
use crate::hashing::{self, Verify};
use crate::rules::{NickProblem, PasswordProblem, check_nickname, check_password};
use crate::store::{Account, AuthStore, Counter};
use crate::totp;

use premium::PremiumJoin;

/// `unknown` from PumboFilter for longer than this counts as "free" (it never
/// saw the player join, for example because it was loaded later).
const UNKNOWN_FILTER_MS: u64 = 3000;
const PENDING_TOTP_MS: u64 = 5 * 60_000;
const PENDING_PREMIUM_MS: u64 = 30_000;
/// How long a password account waits for its owner's Mojang login after
/// `/premium <password>` from a game that is not premium.
const PREMIUM_CHECK_MS: u64 = 10 * 60_000;
const BOSSBAR_EVERY_MS: u64 = 1000;
/// Expired sessions and counters are removed this often.
const PURGE_EVERY_MS: u64 = 3_600_000;
/// Commands that hash a password, per player and minute (hashing is the
/// costly part of a login, and it runs where the server runs plugins).
const SECRETS_PER_MINUTE: u32 = 8;
/// How far a player at the prompt may move before being put back. Not
/// Pumpkin's movement lock: that answers every movement with a teleport, and
/// the client answers every teleport with a movement (a loop).
pub const ANCHOR_RADIUS: f64 = 1.0;

/// Player commands with their aliases (all handled and cancelled before the
/// server runs them, so passwords never reach the log).
pub const PLAYER_COMMANDS: &[(&str, &[&str])] = &[
    ("login", &["l", "log"]),
    ("register", &["reg"]),
    ("changepassword", &["changepass", "cp"]),
    ("unregister", &["unreg"]),
    ("logout", &["destroysession"]),
    ("2fa", &["totp"]),
    ("premium", &["license"]),
];

/// The canonical name of a player command, if `name` is one.
pub fn player_command(name: &str) -> Option<&'static str> {
    let name = name.to_lowercase();
    PLAYER_COMMANDS.iter().find(|(n, aliases)| *n == name || aliases.contains(&name.as_str())).map(|(n, _)| *n)
}

/// What the layer knows about a player when they join.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JoinInfo {
    pub uuid: String,
    pub name: String,
    /// Address without the port.
    pub ip: String,
    /// Version 4 UUID with a signed skin ([`pumbo_common::id::is_authenticated_profile`]).
    pub authenticated: bool,
    /// Client locale (`pl_pl`): the player's messages use that language when
    /// PumboAuth has it ([`Auth::others`]).
    pub locale: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Effect {
    /// Dark screen on the client, hidden from other players.
    Hold(String),
    /// Back to a position in the player's own world (rotation unchanged).
    Teleport(String, (f64, f64, f64)),
    Say(String, Text),
    Title {
        uuid: String,
        title: Text,
        subtitle: Text,
        stay_ticks: i32,
    },
    /// The countdown bar (`None` removes it).
    Bossbar(String, Option<(Text, f32)>),
    Kick(String, Text),
    /// Disconnect without waiting for the client to take the reason: a
    /// connection that is not logged in and is replaced by a new one.
    Drop(String),
    /// Done with the player: release them unless PumboFilter still holds them.
    Finish(String),
    /// Release at once (the plugin is being unloaded).
    Unhold(String),
    /// `/pumboauth <args>` from this player: the layer runs
    /// [`crate::commands::run`] with the player's permissions.
    Admin {
        uuid: String,
        args: Vec<String>,
    },
    Log(String),
}

/// Answer to a connection before the player is in the world.
#[derive(Debug, Clone, PartialEq)]
pub enum Entry {
    Allow,
    Refuse(Text),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Register,
    Login,
    /// The password was right, the two-factor code is missing.
    Totp,
}

#[derive(Debug, Clone, PartialEq)]
enum State {
    Free,
    /// Held, waiting for PumboFilter to finish its checks.
    Waiting {
        unknown_since: Option<u64>,
    },
    /// `anchor`: where the player stands, from the first movement at the prompt.
    Prompt {
        step: Step,
        until: u64,
        attempts_left: u32,
        anchor: Option<(f64, f64, f64)>,
    },
}

#[derive(Debug, Clone, PartialEq)]
enum Pending {
    TotpSetup { secret: String, until: u64 },
    Premium { until: u64 },
}

#[derive(Debug, Clone)]
struct Player {
    name: String,
    ip: String,
    premium: bool,
    state: State,
    last_secret: u64,
    /// Commands that hashed a password in the current minute: (count, start).
    secrets: (u32, u64),
    pending: Option<Pending>,
    bar_at: u64,
    /// Index into [`Auth::others`].
    lang: Option<usize>,
    /// The client's locale (`pl_pl`), to find the language again after a reload.
    locale: Option<String>,
}

impl Player {
    fn new(name: &str, ip: &str, premium: bool, lang: Option<usize>) -> Self {
        Self {
            name: name.to_string(),
            ip: ip.to_string(),
            premium,
            state: State::Free,
            last_secret: 0,
            secrets: (0, 0),
            pending: None,
            bar_at: 0,
            lang,
            locale: None,
        }
    }
}

/// An address many players share: the loopback address of a proxy on the
/// same machine that does not forward player addresses, or none at all.
/// Sessions and the limits per address leave it out.
pub fn shared_address(ip: &str) -> bool {
    pumbo_common::id::parse_ip(ip).is_none_or(|a| a.is_loopback() || a.is_unspecified())
}

/// Counters for `/pumboauth stats`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Stats {
    pub logins: u64,
    pub registrations: u64,
    pub sessions: u64,
    pub premium: u64,
    pub wrong: u64,
}

pub struct Auth {
    pub cfg: AuthSettings,
    pub lang: Lang,
    /// Other languages, for players whose client uses one of them (empty:
    /// everyone gets `lang`).
    pub others: Vec<Lang>,
    store: Option<Store>,
    /// Why the database is not available (nobody can log in then).
    pub store_error: Option<String>,
    players: HashMap<String, Player>,
    /// Names of the admin command (`pumboauth` and its aliases).
    pub admin_names: Vec<String>,
    pub stats: Stats,
    /// The chat look on this platform.
    pub look: crate::look::Look,
    /// Why logins are refused although the database works (a config.yml that
    /// does not load and has no good copy).
    pub config_error: Option<String>,
    /// The log said once that players share an address.
    warned_shared: bool,
    /// When expired data was last removed.
    purged_at: u64,
}

fn key(uuid: &str) -> String {
    uuid.trim().to_lowercase()
}

impl Auth {
    pub fn new(cfg: AuthSettings, lang: Lang, store: pumbo_common::store::Result<Store>) -> Self {
        let store = store.and_then(|s| AuthStore::new(&s).check_format().map(|()| s));
        let (store, store_error) = match store {
            Ok(s) => (Some(s), None),
            Err(e) => (None, Some(e.to_string())),
        };
        Self {
            cfg,
            lang,
            others: Vec::new(),
            store,
            store_error,
            players: HashMap::new(),
            admin_names: vec!["pumboauth".into()],
            stats: Stats::default(),
            look: crate::look::Look::default(),
            config_error: None,
            warned_shared: false,
            purged_at: 0,
        }
    }

    pub fn reload(&mut self, cfg: AuthSettings, lang: Lang) {
        self.cfg = cfg;
        self.lang = lang;
    }

    /// The other languages (at start and after a reload); every player online
    /// gets the one of their game again.
    pub fn set_others(&mut self, others: Vec<Lang>) {
        self.others = others;
        for p in self.players.values_mut() {
            p.lang = pumbo_common::lang::index_for_locale(&self.others, p.locale.as_deref());
        }
    }

    /// Whether PumboAuth saw this player join (on Pumpkin a player it never
    /// saw got past it while it was loading).
    pub fn knows(&self, uuid: &str) -> bool {
        self.players.contains_key(&key(uuid))
    }

    /// Runs `f` with `lang` set to the language of the player (swapped in and
    /// back out, so the messages below keep using `self.lang`).
    fn as_player<R>(&mut self, lang: Option<usize>, f: impl FnOnce(&mut Self) -> R) -> R {
        let Some(i) = lang.filter(|i| *i < self.others.len()) else { return f(self) };
        self.swap_lang(i);
        let r = f(self);
        self.swap_lang(i);
        r
    }

    fn swap_lang(&mut self, i: usize) {
        if let Some(other) = self.others.get_mut(i) {
            std::mem::swap(&mut self.lang, other);
        }
    }

    fn lang_of(&self, uuid: &str) -> Option<usize> {
        self.players.get(uuid).and_then(|p| p.lang)
    }

    /// The client's language became known after the join: messages from now on
    /// use it, and a player at the prompt gets it again in that language (the
    /// time and the attempts left stay as they are).
    pub fn set_locale(&mut self, uuid: &str, locale: Option<&str>, now: u64) -> Vec<Effect> {
        let uuid = key(uuid);
        let lang = pumbo_common::lang::index_for_locale(&self.others, locale);
        let Some(p) = self.players.get_mut(&uuid) else { return Vec::new() };
        p.locale = locale.map(str::to_string);
        if p.lang == lang {
            return Vec::new();
        }
        p.lang = lang;
        let State::Prompt { step, .. } = p.state else { return Vec::new() };
        self.as_player(lang, |a| a.prompt_texts(&uuid, step, now))
    }

    pub fn accounts(&self) -> Option<AuthStore<'_>> {
        self.store.as_ref().map(AuthStore::new)
    }

    /// A player online who is logged in already: on Pumpkin one who was logged
    /// in before a reload of the plugin ([`Auth::loaded`]), on PumboProx one
    /// past the gates.
    pub fn adopt(&mut self, info: &JoinInfo) {
        let premium = info.authenticated && self.cfg.premium.enabled && self.cfg.premium.forwarded_profiles;
        let lang = pumbo_common::lang::index_for_locale(&self.others, info.locale.as_deref());
        let mut p = Player::new(&info.name, &info.ip, premium, lang);
        p.locale.clone_from(&info.locale);
        self.players.insert(key(&info.uuid), p);
        self.mark_logged_in(&info.uuid, &info.name);
    }

    /// Kept in the database, so a reload of the plugin knows who was logged in.
    fn mark_logged_in(&self, uuid: &str, name: &str) {
        if let Some(s) = self.accounts() {
            let _ = s.mark_logged_in(uuid, name);
        }
    }

    pub fn holding(&self, uuid: &str) -> Hold {
        match self.players.get(&key(uuid)) {
            None => Hold::Unknown,
            Some(p) if p.state == State::Free => Hold::Free,
            Some(_) => Hold::Holding,
        }
    }

    /// Damage and actions are cancelled only for players this plugin holds.
    pub fn is_held(&self, uuid: &str) -> bool {
        self.holding(uuid) == Hold::Holding
    }

    pub fn held(&self) -> Vec<String> {
        self.players.iter().filter(|(_, p)| p.state != State::Free).map(|(u, _)| u.clone()).collect()
    }

    /// Players waiting for PumboFilter (the layer asks it about them).
    pub fn waiting(&self) -> Vec<String> {
        self.players.iter().filter(|(_, p)| matches!(p.state, State::Waiting { .. })).map(|(u, _)| u.clone()).collect()
    }

    /// The UUID of an online player by nickname.
    pub fn online_uuid(&self, name: &str) -> Option<String> {
        let k = name_key(name);
        self.players.iter().find(|(_, p)| name_key(&p.name) == k).map(|(u, _)| u.clone())
    }

    pub fn online_count(&self) -> usize {
        self.players.len()
    }

    fn text(&self, key: &str) -> Text {
        Text::parse(&self.lang.get(key))
    }

    fn text_args(&self, key: &str, args: &Args) -> Text {
        Text::parse(&self.lang.format(key, args))
    }

    /// A message to the player as a player: a dot in front, or the server's
    /// own prefix ([`pumbo_common::ui::Ui::player`]).
    fn say(&self, uuid: &str, t: Text) -> Effect {
        Effect::Say(uuid.to_string(), self.look.ui.player(&self.lang, t))
    }

    fn err(&self, uuid: &str, key: &str, args: &Args) -> Effect {
        self.say(uuid, style::error(&self.lang, key, args))
    }

    /// A message with a command in it: the command in the colours of the help,
    /// and a click anywhere on the line types it.
    fn tell(&self, uuid: &str, tone: style::Tone, key: &str, line: impl AsRef<str>) -> Effect {
        let line = line.as_ref();
        let shown = format!("{}&r", style::syntax(line, self.look.ui.palette.light).legacy());
        let text = style::message(&self.lang, tone, key, &Args::new().arg(shown));
        let hover = Text::parse_with(&self.lang.get("command-usage-hover"), Style::colored(style::INFO));
        let click = Click::Suggest(style::suggestion(line));
        let lines = text.lines.into_iter().map(|l| l.on_click(click.clone()).on_hover(hover.clone())).collect();
        self.say(uuid, Text { lines })
    }

    fn usage(&self, uuid: &str, line: &str) -> Effect {
        self.say(uuid, style::usage(&self.lang, self.look.ui.palette.light, line))
    }

    /// A title in the colour of the plugin, its subtitle a command (`/login
    /// <password>`) in the colours of the help.
    fn title(&self, uuid: &str, title: &str, subtitle: &str, stay_ticks: i32) -> Effect {
        let light = self.look.ui.palette.light;
        Effect::Title {
            uuid: uuid.to_string(),
            title: Text::parse_with(&self.lang.get(title), Style::colored(light)),
            subtitle: Text::from(style::syntax(&pumbo_common::text::strip(&self.lang.get(subtitle)), light)),
            stay_ticks,
        }
    }

    fn register_line(&self) -> &'static str {
        if self.cfg.auth.register_repeat_password { "/register <password> <password>" } else { "/register <password>" }
    }

    /// Shows the login or registration prompt and starts the clock.
    fn prompt(&mut self, uuid: &str, step: Step, now: u64) -> Vec<Effect> {
        let until = now + u64::from(self.cfg.auth.timeout_seconds) * 1000;
        let attempts = self.cfg.auth.login_attempts;
        let Some(p) = self.players.get_mut(uuid) else { return Vec::new() };
        p.state = State::Prompt { step, until, attempts_left: attempts, anchor: None };
        self.prompt_texts(uuid, step, now)
    }

    /// The prompt of a step in chat and as a title, and the countdown bar.
    fn prompt_texts(&mut self, uuid: &str, step: Step, now: u64) -> Vec<Effect> {
        if let Some(p) = self.players.get_mut(uuid) {
            p.bar_at = 0;
        }
        let (msg, line, title, subtitle) = match step {
            Step::Register => {
                ("auth-register-prompt", self.register_line(), "auth-register-title", "auth-register-subtitle")
            }
            Step::Login => ("auth-login-prompt", "/login <password>", "auth-login-title", "auth-login-subtitle"),
            Step::Totp => ("auth-totp-prompt", "/2fa <code>", "auth-totp-title", "auth-totp-subtitle"),
        };
        let stay = i32::try_from(self.cfg.auth.timeout_seconds.saturating_mul(20)).unwrap_or(1200);
        let mut fx = vec![self.tell(uuid, style::Tone::Info, msg, line), self.title(uuid, title, subtitle, stay)];
        fx.extend(self.bossbar(uuid, now));
        fx
    }

    fn bossbar(&mut self, uuid: &str, now: u64) -> Option<Effect> {
        if !self.cfg.auth.bossbar {
            return None;
        }
        let total = u64::from(self.cfg.auth.timeout_seconds) * 1000;
        let p = self.players.get_mut(uuid)?;
        let State::Prompt { until, .. } = p.state else { return None };
        p.bar_at = now + BOSSBAR_EVERY_MS;
        let left = until.saturating_sub(now);
        let progress = (left as f32 / total.max(1) as f32).clamp(0.0, 1.0);
        let words = style::duration(&self.lang, Duration::from_millis(left.div_ceil(1000) * 1000));
        let text = self.text_args("auth-bossbar", &Args::new().arg(words));
        Some(Effect::Bossbar(uuid.to_string(), Some((text, progress))))
    }

    /// The server reported a movement: a player at the prompt who walks away
    /// is put back.
    pub fn moved(&mut self, uuid: &str, x: f64, y: f64, z: f64) -> Vec<Effect> {
        let uuid = key(uuid);
        self.as_player(self.lang_of(&uuid), |a| a.moved_as(uuid, x, y, z))
    }

    fn moved_as(&mut self, uuid: String, x: f64, y: f64, z: f64) -> Vec<Effect> {
        let Some(p) = self.players.get_mut(&uuid) else { return Vec::new() };
        let State::Prompt { anchor, .. } = &mut p.state else { return Vec::new() };
        match *anchor {
            None => {
                *anchor = Some((x, y, z));
                Vec::new()
            }
            Some(a) if (x - a.0).powi(2) + (y - a.1).powi(2) + (z - a.2).powi(2) > ANCHOR_RADIUS * ANCHOR_RADIUS => {
                vec![Effect::Teleport(uuid, a)]
            }
            Some(_) => Vec::new(),
        }
    }

    /// PumboFilter's latest answer about a waiting player (`None`: PumboFilter
    /// is gone).
    pub fn filter_state(&mut self, uuid: &str, filter: Option<Hold>, now: u64) -> Vec<Effect> {
        let uuid = key(uuid);
        self.as_player(self.lang_of(&uuid), |a| a.filter_state_as(uuid, filter, now))
    }

    fn filter_state_as(&mut self, uuid: String, filter: Option<Hold>, now: u64) -> Vec<Effect> {
        let Some(p) = self.players.get_mut(&uuid) else { return Vec::new() };
        let State::Waiting { unknown_since } = &mut p.state else { return Vec::new() };
        let go = match filter {
            Some(Hold::Holding) => {
                *unknown_since = None;
                false
            }
            Some(Hold::Unknown) => {
                let since = *unknown_since.get_or_insert(now);
                now.saturating_sub(since) >= UNKNOWN_FILTER_MS
            }
            Some(Hold::Free) | None => true,
        };
        if !go {
            return Vec::new();
        }
        let name = p.name.clone();
        let has_account = self.store.as_ref().map(AuthStore::new).map(|s| s.account(&name));
        match has_account {
            Some(Ok(a)) => self.prompt(&uuid, if a.is_some() { Step::Login } else { Step::Register }, now),
            _ => vec![Effect::Kick(uuid, self.text("kick-db-error"))],
        }
    }

    /// Logged in: the session, the account's last login, then release.
    fn logged_in(&mut self, uuid: &str, key: &str, now: u64, session: bool) -> Vec<Effect> {
        let Some(p) = self.players.get_mut(uuid) else { return Vec::new() };
        p.state = State::Free;
        let (name, ip) = (p.name.clone(), p.ip.clone());
        let mut fx = Vec::new();
        if session
            && self.cfg.sessions.enabled
            && !shared_address(&ip)
            && let Some(store) = self.accounts()
        {
            let _ = store.create_session(&name, &ip, uuid, now + self.cfg.sessions.ttl_ms());
        }
        self.touch_account(uuid, &name, &ip, now);
        self.stats.logins += 1;
        fx.push(self.say(uuid, style::success(&self.lang, key, &Args::new())));
        fx.push(Effect::Title {
            uuid: uuid.to_string(),
            title: Text::default(),
            subtitle: Text::default(),
            stay_ticks: 0,
        });
        fx.push(Effect::Bossbar(uuid.to_string(), None));
        fx.push(Effect::Finish(uuid.to_string()));
        fx
    }

    /// A login of any kind: the account's last login and address, and the
    /// player counts as logged in across a reload of the plugin.
    fn touch_account(&self, uuid: &str, name: &str, ip: &str, now: u64) {
        let Some(store) = self.accounts() else { return };
        if let Ok(Some(mut acc)) = store.account(name) {
            if acc.last_login == 0 {
                // An account made by an admin or an import gets the letter case
                // of its first login.
                acc.name = name.to_string();
            }
            acc.last_ip = Some(ip.to_string());
            acc.last_login = now;
            acc.uuid.get_or_insert_with(|| uuid.to_string());
            let _ = store.put_account(&acc);
        }
        let _ = store.mark_logged_in(uuid, name);
    }

    /// Chat from a player; `true` = cancel it (it is neither sent nor logged).
    pub fn chat(&mut self, uuid: &str) -> (bool, Vec<Effect>) {
        let uuid = key(uuid);
        self.as_player(self.lang_of(&uuid), |a| a.chat_as(uuid))
    }

    fn chat_as(&mut self, uuid: String) -> (bool, Vec<Effect>) {
        match self.players.get(&uuid).map(|p| p.state.clone()) {
            None | Some(State::Free) => (false, Vec::new()),
            // PumboFilter answers while it holds the player.
            Some(State::Waiting { .. }) => (true, Vec::new()),
            Some(State::Prompt { step, .. }) => (true, vec![self.blocked(&uuid, step)]),
        }
    }

    fn blocked(&self, uuid: &str, step: Step) -> Effect {
        match step {
            Step::Register => self.tell(uuid, style::Tone::Error, "auth-blocked-register", self.register_line()),
            Step::Login => self.tell(uuid, style::Tone::Error, "auth-blocked", "/login <password>"),
            Step::Totp => self.tell(uuid, style::Tone::Error, "auth-totp-prompt", "/2fa <code>"),
        }
    }

    /// A command from a player (without the slash). Returns whether to cancel
    /// it: always for PumboAuth's own commands, and for every command of a held
    /// player.
    pub fn command(&mut self, uuid: &str, line: &str, now: u64) -> (bool, Vec<Effect>) {
        let uuid = key(uuid);
        self.as_player(self.lang_of(&uuid), |a| a.command_as(uuid, line, now))
    }

    fn command_as(&mut self, uuid: String, line: &str, now: u64) -> (bool, Vec<Effect>) {
        let (name, args) = pumbo_common::command::split_command(line);
        let state = self.players.get(&uuid).map(|p| p.state.clone());
        if self.admin_names.contains(&name) {
            // Cancelled too: `forceregister` has a password in it. Not before the
            // login: the permissions belong to the name the player joined with.
            return match state {
                Some(State::Waiting { .. }) => (true, Vec::new()),
                Some(State::Prompt { step, .. }) => (true, vec![self.blocked(&uuid, step)]),
                None | Some(State::Free) => (true, vec![Effect::Admin { uuid, args }]),
            };
        }
        let Some(cmd) = player_command(&name) else {
            return match state {
                None | Some(State::Free) => (false, Vec::new()),
                Some(State::Waiting { .. }) => (true, Vec::new()),
                Some(State::Prompt { step, .. }) => (true, vec![self.blocked(&uuid, step)]),
            };
        };
        let fx = match state {
            None => Vec::new(),
            Some(State::Waiting { .. }) => Vec::new(),
            Some(State::Prompt { step, .. }) => self.in_prompt(&uuid, step, cmd, &args, now),
            Some(State::Free) => self.when_free(&uuid, cmd, &args, now),
        };
        (true, fx)
    }

    fn in_prompt(&mut self, uuid: &str, step: Step, cmd: &str, args: &[String], now: u64) -> Vec<Effect> {
        match (step, cmd) {
            (Step::Register, "register") => self.register(uuid, args, now),
            (Step::Register, "login") => {
                vec![self.tell(uuid, style::Tone::Error, "auth-not-registered", self.register_line())]
            }
            (Step::Login, "login") => self.login(uuid, args, now),
            (Step::Login, "changepassword") => self.change_password(uuid, args, now, true),
            (Step::Login, "register") => {
                vec![self.tell(uuid, style::Tone::Error, "auth-already-registered", "/login <password>")]
            }
            (Step::Totp, "2fa") => match code_of(args) {
                Some(code) => self.finish_totp(uuid, &code, now),
                None => vec![self.usage(uuid, "/2fa <code>")],
            },
            (Step::Totp, "login") => match code_of(args.get(1..).unwrap_or_default()) {
                // "/login <password> <code>" again: the password was checked already.
                Some(code) => self.finish_totp(uuid, &code, now),
                None => vec![self.blocked(uuid, Step::Totp)],
            },
            (step, _) => vec![self.blocked(uuid, step)],
        }
    }

    fn when_free(&mut self, uuid: &str, cmd: &str, args: &[String], now: u64) -> Vec<Effect> {
        match cmd {
            "login" | "register" => {
                vec![self.say(uuid, style::info(&self.lang, "auth-already-logged-in", &Args::new()))]
            }
            "changepassword" => self.change_password(uuid, args, now, false),
            "unregister" => self.unregister(uuid, args, now),
            "logout" => self.logout(uuid),
            "2fa" => self.two_factor(uuid, args, now),
            "premium" => self.premium(uuid, args, now),
            _ => Vec::new(),
        }
    }

    /// Timers: login time, the countdown bar, pending confirmations, and once
    /// an hour the removal of expired sessions and counters.
    pub fn tick(&mut self, now: u64) -> Vec<Effect> {
        let mut fx = Vec::new();
        if now.saturating_sub(self.purged_at) >= PURGE_EVERY_MS {
            self.purged_at = now;
            let a = &self.cfg.auth;
            let (counters, registrations) = (a.ip_window_ms().max(a.account_window_ms()), a.registration_window_ms());
            if let Some(s) = self.accounts()
                && let Err(e) = s.purge(now, counters, registrations)
            {
                fx.push(Effect::Log(format!("cannot remove expired sessions and counters: {e}")));
            }
        }
        let uuids: Vec<String> = self.players.keys().cloned().collect();
        for uuid in uuids {
            fx.extend(self.as_player(self.lang_of(&uuid), |a| a.tick_player(&uuid, now)));
        }
        fx
    }

    fn tick_player(&mut self, uuid: &str, now: u64) -> Vec<Effect> {
        let Some(p) = self.players.get_mut(uuid) else { return Vec::new() };
        if let Some(Pending::TotpSetup { until, .. } | Pending::Premium { until }) = &p.pending
            && *until <= now
        {
            p.pending = None;
        }
        match p.state {
            State::Prompt { until, .. } if now >= until => {
                vec![Effect::Kick(uuid.to_string(), self.text("kick-auth-timeout"))]
            }
            State::Prompt { .. } if now >= p.bar_at => self.bossbar(uuid, now).into_iter().collect(),
            _ => Vec::new(),
        }
    }

    pub fn leave(&mut self, uuid: &str) {
        if self.players.remove(&key(uuid)).is_some()
            && let Some(s) = self.accounts()
        {
            let _ = s.mark_left(uuid);
        }
    }

    /// The plugin is unloaded. Pumpkin lets no plugin disconnect a player while
    /// it is being unloaded, so players who did not log in are released and
    /// told to join again (nothing guards the server without the plugin).
    pub fn unload(&mut self) -> Vec<Effect> {
        let mut fx = Vec::new();
        for uuid in self.held() {
            fx.push(Effect::Bossbar(uuid.clone(), None));
            fx.push(Effect::Unhold(uuid.clone()));
            fx.push(Effect::Say(uuid, style::warn(&self.lang, "reload-join-again", &Args::new())));
        }
        fx
    }

    /// `forcelogin`: logs in an online player who is at the prompt.
    pub fn force_login(&mut self, uuid: &str, now: u64) -> Option<Vec<Effect>> {
        let uuid = key(uuid);
        self.as_player(self.lang_of(&uuid), |a| a.force_login_as(uuid, now))
    }

    fn force_login_as(&mut self, uuid: String, now: u64) -> Option<Vec<Effect>> {
        match self.players.get(&uuid).map(|p| &p.state) {
            Some(State::Prompt { .. } | State::Waiting { .. }) => {
                Some(self.logged_in(&uuid, "auth-login-success", now, false))
            }
            _ => None,
        }
    }

    pub fn store_ref(&self) -> Option<&Store> {
        self.store.as_ref()
    }
}

/// A two-factor or recovery code from the words after the command (an app
/// shows `123 456`, a recovery code is `abcd-efgh`).
fn code_of(words: &[String]) -> Option<String> {
    let code = words.concat();
    (!code.is_empty()).then_some(code)
}

mod join;
mod password;
mod premium;
mod two_factor;

#[cfg(test)]
mod tests;
