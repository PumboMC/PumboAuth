//! `/pumboauth` (alias `/auth`) and its subcommands (permissions
//! `pumbo.auth.<action>`).

use std::time::Duration;

use pumbo_common::command::{Commands, Dispatch, Sub};
use pumbo_common::help::{Entry, Help};
use pumbo_common::rich::{Line, Segment, Text};
use pumbo_common::style;
use pumbo_common::text::{Args, Style};

use crate::ID;
use crate::flow::{Auth, Effect};
use crate::hashing;
use crate::import::parse_csv;
use crate::rules::check_password;
use crate::store::{Account, Counter};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Reload,
    Stats,
    Info,
    ForceRegister,
    ForceChangePassword,
    Unregister,
    ForceLogin,
    ForcePremium,
    ForceOffline,
    Reset2fa,
    Unblock,
    Logout,
    Import,
    Version,
}

/// The command shown in usage lines and the help.
pub const LABEL: &str = "/pumboauth";
/// Short command for [`LABEL`], on PumboProx (`short-alias`) and Pumpkin.
pub const ALIAS: &str = "auth";

pub fn tree() -> Commands<Action> {
    tree_at(LABEL)
}

/// [`tree`] with usage lines under `root` (`/auth`).
fn tree_at(root: &str) -> Commands<Action> {
    let sub = |name, action: Action, usage, min| {
        Sub::new(name, name, action).usage(usage, min).description(help_key(name)).details(details_key(name))
    };
    Commands::new(ID)
        .label(root)
        .short_alias(format!("/{ALIAS}"))
        .with(Sub::new("reload", "reload", Action::Reload).description("help-reload"))
        .with(Sub::new("stats", "stats", Action::Stats).description("help-stats"))
        .with(sub("info", Action::Info, "<player>", 1))
        .with(sub("forceregister", Action::ForceRegister, "<player> <password>", 2))
        .with(sub("forcechangepassword", Action::ForceChangePassword, "<player> <password>", 2))
        .with(sub("unregister", Action::Unregister, "<player>", 1))
        .with(sub("forcelogin", Action::ForceLogin, "<player>", 1))
        .with(sub("forcepremium", Action::ForcePremium, "<player>", 1))
        .with(sub("forceoffline", Action::ForceOffline, "<player>", 1))
        .with(sub("reset2fa", Action::Reset2fa, "<player>", 1))
        .with(sub("unblock", Action::Unblock, "<ip|player>", 1))
        .with(sub("logout", Action::Logout, "<player>", 1))
        .with(sub("import", Action::Import, "authme <file>", 2))
        .with(Sub::new("version", "version", Action::Version).description("version-description"))
}

fn help_key(name: &str) -> &'static str {
    match name {
        "info" => "help-info",
        "forceregister" => "help-forceregister",
        "forcechangepassword" => "help-forcechangepassword",
        "unregister" => "help-unregister",
        "forcelogin" => "help-forcelogin",
        "forcepremium" => "help-forcepremium",
        "forceoffline" => "help-forceoffline",
        "reset2fa" => "help-reset2fa",
        "unblock" => "help-unblock",
        "logout" => "help-logout",
        _ => "help-import",
    }
}

fn details_key(name: &str) -> &'static str {
    match name {
        "info" => "help-info-details",
        "forceregister" => "help-forceregister-details",
        "forcechangepassword" => "help-forcechangepassword-details",
        "unregister" => "help-unregister-details",
        "forcelogin" => "help-forcelogin-details",
        "forcepremium" => "help-forcepremium-details",
        "forceoffline" => "help-forceoffline-details",
        "reset2fa" => "help-reset2fa-details",
        "unblock" => "help-unblock-details",
        "logout" => "help-logout-details",
        _ => "help-import-details",
    }
}

/// Who runs a command.
pub struct Sender<'a> {
    pub console: bool,
    pub allowed: &'a dyn Fn(&str) -> bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Outcome {
    Reply(Text, Vec<Effect>),
    /// Read the config and messages again, then reply with [`reloaded`].
    Reload,
    /// Read this file from the data folder and pass it to [`import`].
    Import(String),
}

pub fn reloaded(auth: &Auth, warnings: usize) -> Text {
    if warnings == 0 {
        style::success(&auth.lang, "command-reloaded", &Args::new())
    } else {
        style::warn(&auth.lang, "reloaded-warnings", &Args::new().arg(style::value(warnings)))
    }
}

/// The help: every command in one panel, under the short command.
fn help(auth: &Auth, sender: &Sender, page: usize) -> Text {
    let (look, lang) = (&auth.look, &auth.lang);
    let tree = tree_at(&look.root);
    let mut help = Help::new("PumboAuth", look.ui.palette.light, tree.help_line())
        .version(env!("CARGO_PKG_VERSION"))
        .section(lang.get("help-section"))
        .root(look.root.clone())
        .per_page(usize::MAX)
        .tag(look.ui.tag(), Line::parse("&8> "))
        .whole_descriptions()
        .framed()
        .palette(look.ui.palette)
        .permission_names(look.node);
    for sub in tree.subs() {
        let details = if sub.details.is_empty() { String::new() } else { lang.get(sub.details) };
        help.push(
            Entry::new(format!("{} {}", look.root, sub.name), lang.get(sub.description))
                .args(sub.usage)
                .details(details)
                .permission(tree.permission(sub)),
        );
    }
    if sender.console { help.console(lang, sender.allowed) } else { help.chat(lang, page, sender.allowed) }
}

fn ok(auth: &Auth, key: &str, args: &Args) -> Outcome {
    Outcome::Reply(style::success(&auth.lang, key, args), Vec::new())
}

fn fail(auth: &Auth, key: &str, args: &Args) -> Outcome {
    Outcome::Reply(style::error(&auth.lang, key, args), Vec::new())
}

fn db_error(auth: &Auth, e: impl std::fmt::Display) -> Outcome {
    fail(auth, "database-error", &Args::new().arg(style::value(e)))
}

/// Runs `/pumboauth <args>`. `platform` is shown by `version`. A reply is an
/// admin reply in chat ([`crate::look::Look::reply`]).
pub fn run(auth: &mut Auth, sender: &Sender, args: &[String], platform: &str, now: u64) -> Outcome {
    match answer(auth, sender, args, platform, now) {
        Outcome::Reply(t, fx) => Outcome::Reply(auth.look.reply(&auth.lang, sender.console, t), fx),
        other => other,
    }
}

fn answer(auth: &mut Auth, sender: &Sender, args: &[String], platform: &str, now: u64) -> Outcome {
    let tree = tree_at(&auth.look.root);
    let lang = auth.lang.clone();
    let light = auth.look.ui.palette.light;
    match tree.dispatch(args, sender.allowed) {
        Dispatch::Help { page } => Outcome::Reply(help(auth, sender, page), Vec::new()),
        Dispatch::Unknown { name } => {
            Outcome::Reply(style::unknown_subcommand(&lang, light, &name, &tree.help_line()), Vec::new())
        }
        Dispatch::NoPermission { .. } => fail(auth, "command-no-permission", &Args::new()),
        Dispatch::Usage { usage } => Outcome::Reply(style::usage(&lang, light, &usage), Vec::new()),
        Dispatch::Run { sub, args } => {
            let nick = args.first().cloned().unwrap_or_default();
            let v = style::value(&nick);
            match sub.handler {
                Action::Reload => Outcome::Reload,
                Action::Version => Outcome::Reply(
                    style::version(
                        "PumboAuth",
                        light,
                        env!("CARGO_PKG_VERSION"),
                        [(lang.get("version-platform"), platform.to_string())],
                    ),
                    Vec::new(),
                ),
                Action::Stats => Outcome::Reply(stats(auth), Vec::new()),
                Action::Info => info(auth, &nick, now),
                Action::Import => {
                    if !auth.cfg.import.enabled {
                        return fail(auth, "admin-import-disabled", &Args::new());
                    }
                    if !nick.eq_ignore_ascii_case("authme") {
                        return Outcome::Reply(style::usage(&lang, light, &tree.usage(sub)), Vec::new());
                    }
                    let file = args.get(1).cloned().unwrap_or_default();
                    if file.is_empty() || file.contains("..") || file.starts_with('/') {
                        return fail(auth, "admin-file-name", &Args::new().arg(style::value(&file)));
                    }
                    Outcome::Import(file)
                }
                Action::ForceRegister | Action::ForceChangePassword => {
                    if args.len() > 2 {
                        return fail(auth, "auth-password-spaces", &Args::new());
                    }
                    let password = args.get(1).cloned().unwrap_or_default();
                    if let Err(p) = check_password(&password, &nick, &auth.cfg.auth) {
                        let why = match p {
                            crate::rules::PasswordProblem::TooShort(n) => {
                                lang.format("auth-password-too-short", &Args::new().arg(n))
                            }
                            crate::rules::PasswordProblem::TooLong(n) => {
                                lang.format("auth-password-too-long", &Args::new().arg(n))
                            }
                            crate::rules::PasswordProblem::Common => lang.get("auth-password-unsafe"),
                            crate::rules::PasswordProblem::SameAsName => lang.get("auth-password-name"),
                        };
                        return Outcome::Reply(style::toned(&lang, style::Tone::Error, &why), Vec::new());
                    }
                    let Ok(hash) = hashing::hash(&password, auth.cfg.hashing.argon2()) else {
                        return fail(auth, "command-error", &Args::new());
                    };
                    let Some(store) = auth.accounts() else { return db_error(auth, "no database") };
                    let existing = match store.account(&nick) {
                        Ok(a) => a,
                        Err(e) => return db_error(auth, e),
                    };
                    let acc = match (sub.handler, existing) {
                        (Action::ForceRegister, Some(_)) => return fail(auth, "admin-exists", &Args::new().arg(v)),
                        (Action::ForceRegister, None) => Account {
                            name: nick.clone(),
                            hash: Some(hash),
                            reg_time: now,
                            password_changed: now,
                            ..Account::default()
                        },
                        (_, None) => return fail(auth, "admin-no-account", &Args::new().arg(v)),
                        (_, Some(mut acc)) => {
                            // A password makes the account a normal one again.
                            acc.hash = Some(hash);
                            acc.premium = false;
                            acc.premium_uuid = None;
                            acc.password_changed = now;
                            acc
                        }
                    };
                    // One transaction: the account never goes missing in between.
                    let saved = if sub.handler == Action::ForceRegister {
                        store.put_account(&acc)
                    } else {
                        store.replace_account(&acc.name, &acc)
                    };
                    if let Err(e) = saved {
                        return db_error(auth, e);
                    }
                    let key =
                        if sub.handler == Action::ForceRegister { "admin-registered" } else { "admin-password-set" };
                    ok(auth, key, &Args::new().arg(v))
                }
                Action::Unregister => {
                    let Some(store) = auth.accounts() else { return db_error(auth, "no database") };
                    match store.delete_account(&nick) {
                        Ok(true) => {
                            let fx = auth
                                .online_uuid(&nick)
                                .map(|u| vec![Effect::Kick(u, Text::parse(&lang.get("kick-unregistered")))])
                                .unwrap_or_default();
                            Outcome::Reply(style::success(&lang, "admin-unregistered", &Args::new().arg(v)), fx)
                        }
                        Ok(false) => fail(auth, "admin-no-account", &Args::new().arg(v)),
                        Err(e) => db_error(auth, e),
                    }
                }
                Action::ForceLogin => {
                    let fx = auth.online_uuid(&nick).and_then(|u| auth.force_login(&u, now));
                    match fx {
                        Some(fx) => Outcome::Reply(style::success(&lang, "admin-forcelogin", &Args::new().arg(v)), fx),
                        None => fail(auth, "admin-not-waiting", &Args::new().arg(v)),
                    }
                }
                Action::ForcePremium | Action::ForceOffline | Action::Reset2fa => {
                    let Some(store) = auth.accounts() else { return db_error(auth, "no database") };
                    let mut acc = match store.account(&nick) {
                        Ok(Some(a)) => a,
                        Ok(None) => return fail(auth, "admin-no-account", &Args::new().arg(v)),
                        Err(e) => return db_error(auth, e),
                    };
                    let key = match sub.handler {
                        Action::ForcePremium => {
                            // The next premium join with this nickname claims the account.
                            acc.premium = true;
                            acc.premium_uuid = None;
                            acc.hash = None;
                            acc.totp_secret = None;
                            acc.recovery.clear();
                            "admin-premium-set"
                        }
                        Action::ForceOffline => {
                            acc.premium = false;
                            acc.premium_uuid = None;
                            "admin-offline-set"
                        }
                        _ => {
                            acc.totp_secret = None;
                            acc.totp_last_step = None;
                            acc.recovery.clear();
                            "admin-2fa-reset"
                        }
                    };
                    // Replacing also drops the old premium index entry and the sessions.
                    if let Err(e) = store.replace_account(&acc.name, &acc) {
                        return db_error(auth, e);
                    }
                    let cmd = style::command(format!("{} forcechangepassword {nick} <password>", auth.look.root));
                    ok(auth, key, &Args::new().arg(v).arg(cmd))
                }
                Action::Unblock => {
                    let Some(store) = auth.accounts() else { return db_error(auth, "no database") };
                    let cleared = store
                        .clear_failures(Counter::Ip, &nick)
                        .and_then(|_| store.clear_failures(Counter::Account, &nick));
                    match cleared {
                        Ok(()) => ok(auth, "admin-unblocked", &Args::new().arg(v)),
                        Err(e) => db_error(auth, e),
                    }
                }
                Action::Logout => {
                    let Some(store) = auth.accounts() else { return db_error(auth, "no database") };
                    match store.delete_sessions(&nick) {
                        Ok(()) => ok(auth, "admin-logged-out", &Args::new().arg(v)),
                        Err(e) => db_error(auth, e),
                    }
                }
            }
        }
    }
}

/// `import authme <file>` with the file's text (`authme` names the CSV format).
pub fn import(auth: &Auth, text: &str, now: u64) -> Text {
    let parsed = parse_csv(text);
    let accounts: Vec<Account> = parsed
        .rows
        .iter()
        .map(|r| Account { name: r.name.clone(), hash: Some(r.hash.clone()), reg_time: now, ..Account::default() })
        .collect();
    let Some(store) = auth.accounts() else {
        return style::error(&auth.lang, "database-error", &Args::new().arg("no database"));
    };
    match store.import_accounts(&accounts) {
        Ok((added, skipped)) => style::success(
            &auth.lang,
            "admin-imported",
            &Args::new().arg(style::value(added)).arg(style::value(skipped)).arg(style::value(parsed.invalid)),
        ),
        Err(e) => style::error(&auth.lang, "database-error", &Args::new().arg(style::value(e))),
    }
}

/// What `/login` and the other player commands answer the console, the same
/// on both hosts.
pub fn players_only(auth: &Auth) -> Text {
    let reply = style::error(&auth.lang, "command-players-only", &Args::new());
    auth.look.reply(&auth.lang, true, reply)
}

/// `info <player>`: the account in a panel, for helping a player who cannot
/// log in.
fn info(auth: &Auth, nick: &str, now: u64) -> Outcome {
    let Some(store) = auth.accounts() else { return db_error(auth, "no database") };
    let acc = match store.account(nick) {
        Ok(Some(a)) => a,
        Ok(None) => return fail(auth, "admin-no-account", &Args::new().arg(style::value(nick))),
        Err(e) => return db_error(auth, e),
    };
    let (lang, ui, a) = (&auth.lang, &auth.look.ui, &auth.cfg.auth);
    let value = |s: String| Line::from(Segment::colored(s, style::VALUE));
    let field = |key: &str, s: String| ui.field(&lang.get(key), value(s));
    let when = |ms: u64| {
        if ms == 0 {
            lang.get("info-never")
        } else {
            let ago = Duration::from_millis(now.saturating_sub(ms).max(1000));
            lang.format("info-ago", &Args::new().arg(pumbo_common::time::format_duration_coarse(ago, 2)))
        }
    };
    let two_factor = if acc.totp_secret.is_some() {
        lang.format("info-2fa-on", &Args::new().arg(acc.recovery.len()))
    } else {
        lang.get("info-2fa-off")
    };
    let now_state = match auth.online_uuid(&acc.name) {
        Some(u) if auth.is_held(&u) => "info-at-prompt",
        Some(_) => "info-online",
        None => "info-offline",
    };
    let failures = store.failures(Counter::Account, &acc.name, now, a.account_window_ms()).unwrap_or(0);
    let mut wrong = lang.format("info-wrong", &Args::new().arg(failures).arg(a.account_bruteforce_max));
    if a.account_bruteforce_max > 0 && failures >= a.account_bruteforce_max {
        wrong = format!("{wrong}, {}", lang.get("info-locked"));
    }
    let rows = vec![
        field("info-label-kind", lang.get(if acc.premium { "info-premium" } else { "info-password" })),
        field("info-label-2fa", two_factor),
        field("info-label-now", lang.get(now_state)),
        field("info-label-registered", when(acc.reg_time)),
        field("info-label-last-login", when(acc.last_login)),
        field("info-label-address", acc.last_ip.clone().unwrap_or_else(|| "-".into())),
        field("info-label-wrong", wrong),
    ];
    let title = lang.format("info-title", &Args::new().arg(&acc.name));
    Outcome::Reply(ui.panel(Line::from(Segment::colored(title, ui.palette.light)), rows, Line::new()), Vec::new())
}

/// `stats`: a panel of eight fields, the database with a dot of its state.
fn stats(auth: &Auth) -> Text {
    let lang = &auth.lang;
    let ui = &auth.look.ui;
    let s = auth.stats;
    let number = |v: u64| Line::from(Segment::colored(style::number(lang, v), style::VALUE));
    let field = |key: &str, value: Line| ui.field(&lang.get(key), value);
    let accounts = auth.accounts().and_then(|st| st.count_accounts().ok()).unwrap_or(0);
    let online = Args::new()
        .arg(style::value(style::number(lang, auth.held().len() as u64)))
        .arg(style::value(style::number(lang, auth.online_count() as u64)));
    let (dot, db) = match &auth.store_error {
        None => (style::SUCCESS, lang.get("stats-ok")),
        Some(e) => (style::ERROR, e.clone()),
    };
    let rows = vec![
        field(
            "stats-label-online",
            Line::parse_with(&lang.format("stats-online-of", &online), Style::colored(style::INFO)),
        ),
        field("stats-label-accounts", number(accounts)),
        field("stats-label-premium", number(s.premium)),
        field("stats-label-logins", number(s.logins)),
        field("stats-label-sessions", number(s.sessions)),
        field("stats-label-registrations", number(s.registrations)),
        field("stats-label-wrong", number(s.wrong)),
        field(
            "stats-label-database",
            Line::from(pumbo_common::ui::dot(dot))
                .with(Segment::new(" ", Style::default()))
                .with(Segment::colored(db, style::VALUE)),
        ),
    ];
    ui.panel(Line::from(Segment::colored(lang.get("stats-title"), ui.palette.light)), rows, Line::new())
}
