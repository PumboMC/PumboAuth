use pumbo_common::lang::{COMMON, Lang};
use pumbo_common::store::Store;

use super::*;
use crate::config::{AuthSettings, HashingCfg};

const U: &str = "0b4f1c2a-0000-3000-8000-000000000001";
/// A version 4 UUID (Mojang account).
const P: &str = "069a79f4-44e9-4726-a5be-fca90e38aaf5";
const T0: u64 = 1_800_000_000_000;

fn settings() -> AuthSettings {
    AuthSettings {
        hashing: HashingCfg { argon2_memory_kib: 1024, argon2_iterations: 1, ..HashingCfg::default() },
        ..AuthSettings::default()
    }
}

fn auth() -> Auth {
    let lang = Lang::load(&[COMMON, crate::LANG], "en", Some("prefix: \"A » \"\n")).0;
    Auth::new(settings(), lang, Ok(Store::in_memory()))
}

fn info(name: &str, uuid: &str, authenticated: bool) -> JoinInfo {
    JoinInfo { uuid: uuid.into(), name: name.into(), ip: "1.2.3.4".into(), authenticated, locale: None }
}

fn said(fx: &[Effect]) -> Vec<String> {
    fx.iter()
        .filter_map(|e| match e {
            Effect::Say(_, t) => Some(t.plain()),
            _ => None,
        })
        .collect()
}

fn kicked(fx: &[Effect]) -> Option<String> {
    fx.iter().find_map(|e| match e {
        Effect::Kick(_, t) => Some(t.plain()),
        _ => None,
    })
}

fn has(fx: &[Effect], f: impl Fn(&Effect) -> bool) -> bool {
    fx.iter().any(f)
}

fn finished(fx: &[Effect]) -> bool {
    has(fx, |e| matches!(e, Effect::Finish(_)))
}

/// A command at time `t` (each one later than the cooldown).
fn cmd(a: &mut Auth, line: &str, t: u64) -> Vec<Effect> {
    let (cancel, fx) = a.command(U, line, t);
    assert!(cancel, "own commands are always cancelled: {line}");
    fx
}

fn register(a: &mut Auth) {
    a.join(info("Steve", U, false), None, T0);
    let fx = cmd(a, "register hunter22 hunter22", T0 + 1000);
    assert!(finished(&fx), "{fx:?}");
}

#[test]
fn new_player_registers() {
    let mut a = auth();
    let fx = a.join(info("Steve", U, false), None, T0);
    assert!(has(&fx, |e| matches!(e, Effect::Hold(_))));
    assert!(said(&fx).iter().any(|s| s.contains("Create an account: /register <password> <password>")));
    assert!(a.is_held(U));
    // the first movement anchors the player, walking away puts them back
    assert!(a.moved(U, 1.5, 64.0, 1.5).is_empty());
    assert!(a.moved(U, 1.9, 64.0, 1.5).is_empty());
    assert_eq!(a.moved(U, 3.5, 64.0, 1.5), vec![Effect::Teleport(U.into(), (1.5, 64.0, 1.5))]);
    assert!(said(&cmd(&mut a, "register hunter22", T0 + 1000))[0].contains("Usage: /register <password> <password>"));
    assert!(said(&cmd(&mut a, "register hunter22 hunter23", T0 + 2000))[0].contains("passwords differ"));
    assert!(said(&cmd(&mut a, "login hunter22", T0 + 3000))[0].contains("No account yet"));
    assert!(said(&cmd(&mut a, "register abc abc", T0 + 4000))[0].contains("too short"));
    let fx = cmd(&mut a, "register hunter22 hunter22", T0 + 5000);
    assert!(said(&fx).iter().any(|s| s.contains("Account created. You are logged in.")));
    assert!(finished(&fx));
    assert!(has(&fx, |e| matches!(e, Effect::Bossbar(_, None))));
    assert!(!a.is_held(U), "free after registering");
    assert_eq!(a.holding(U), Hold::Free);
    let acc = a.accounts().unwrap().account("steve").unwrap().unwrap();
    assert!(acc.hash.unwrap().starts_with("$argon2id$"));
}

#[test]
fn login_replies_are_distinct() {
    let mut a = auth();
    register(&mut a);
    a.leave(U);
    // another address: no session
    let mut j = info("Steve", U, false);
    j.ip = "5.6.7.8".into();
    a.join(j, None, T0 + 10_000);
    let usage = said(&cmd(&mut a, "login", T0 + 11_000));
    let wrong = said(&cmd(&mut a, "l nothunter", T0 + 12_000));
    let register = said(&cmd(&mut a, "reg x x", T0 + 13_000));
    let fx = cmd(&mut a, "log hunter22", T0 + 14_000);
    let ok = said(&fx);
    assert_eq!(usage, vec!["A » Usage: /login <password>"]);
    assert_eq!(wrong, vec!["A » Wrong password. Attempts left: 2."]);
    assert!(register[0].contains("You already have an account. Log in: /login <password>"));
    assert_eq!(ok, vec!["A » Logged in."]);
    assert!(finished(&fx));
    assert_eq!(said(&cmd(&mut a, "login hunter22", T0 + 15_000)), vec!["A » You are already logged in."]);
}

#[test]
fn session_logs_in_on_the_same_address() {
    let mut a = auth();
    register(&mut a);
    a.leave(U);
    let fx = a.join(info("Steve", U, false), None, T0 + 60_000);
    assert!(!has(&fx, |e| matches!(e, Effect::Hold(_))));
    assert!(said(&fx)[0].contains("Logged in by your session"));
    assert!(!a.is_held(U));
    // /logout removes it
    assert!(said(&cmd(&mut a, "logout", T0 + 61_000))[0].contains("Session removed"));
    a.leave(U);
    assert!(has(&a.join(info("Steve", U, false), None, T0 + 62_000), |e| matches!(e, Effect::Hold(_))));
}

#[test]
fn attempts_and_time_run_out() {
    let mut a = auth();
    register(&mut a);
    a.leave(U);
    let mut j = info("Steve", U, false);
    j.ip = "5.6.7.8".into();
    a.join(j.clone(), None, T0 + 10_000);
    cmd(&mut a, "login a1", T0 + 11_000);
    cmd(&mut a, "login a2", T0 + 12_000);
    let fx = cmd(&mut a, "login a3", T0 + 13_000);
    assert!(kicked(&fx).unwrap().contains("Too many wrong passwords"));
    a.leave(U);
    a.join(j, None, T0 + 20_000);
    assert!(a.tick(T0 + 20_000 + 59_000).iter().all(|e| !matches!(e, Effect::Kick(..))));
    assert!(kicked(&a.tick(T0 + 20_000 + 60_000)).unwrap().contains("did not log in in time"));
}

#[test]
fn waits_for_the_filter() {
    let mut a = auth();
    let fx = a.join(info("Steve", U, false), Some(Hold::Holding), T0);
    assert!(has(&fx, |e| matches!(e, Effect::Hold(_))));
    // the gravity check moves the player: no putting back while waiting
    assert!(a.moved(U, 1.5, 1320.0, 1.5).is_empty());
    assert!(a.moved(U, 1.5, 1000.0, 1.5).is_empty());
    assert!(said(&fx).is_empty());
    assert_eq!(a.waiting(), vec![U.to_string()]);
    assert!(a.is_held(U));
    // commands and chat are cancelled silently (PumboFilter answers)
    assert_eq!(a.command(U, "login x", T0), (true, Vec::new()));
    assert_eq!(a.command(U, "spawn", T0), (true, Vec::new()));
    assert_eq!(a.chat(U), (true, Vec::new()));
    assert!(a.filter_state(U, Some(Hold::Holding), T0 + 100).is_empty());
    let fx = a.filter_state(U, Some(Hold::Free), T0 + 8000);
    assert!(said(&fx)[0].contains("Create an account"));
    assert!(a.waiting().is_empty());
}

#[test]
fn filter_unknown_then_gone() {
    let mut a = auth();
    a.join(info("Steve", U, false), Some(Hold::Unknown), T0);
    assert!(a.filter_state(U, Some(Hold::Unknown), T0 + 1000).is_empty());
    assert!(!a.filter_state(U, Some(Hold::Unknown), T0 + 3000).is_empty(), "unknown for 3 s counts as free");
    let mut a = auth();
    a.join(info("Steve", U, false), Some(Hold::Holding), T0);
    // PumboFilter was unloaded: PumboAuth goes on alone
    assert!(said(&a.filter_state(U, None, T0 + 500))[0].contains("Create an account"));
    // no filter at all: the prompt comes at once
    let mut a = auth();
    assert!(said(&a.join(info("Steve", U, false), None, T0))[0].contains("Create an account"));
}

#[test]
fn own_commands_are_always_cancelled() {
    let mut a = auth();
    register(&mut a);
    for line in ["login x", "changepassword a b", "unregister x", "2fa", "premium", "pumboauth help", "cp a b"] {
        assert!(a.command(U, line, T0 + 100_000).0, "{line}");
    }
    assert_eq!(a.command(U, "spawn", T0 + 100_000), (false, Vec::new()));
    // held players cannot use other commands or chat
    let mut b = auth();
    b.join(info("Steve", U, false), None, T0);
    let (cancel, fx) = b.command(U, "spawn", T0);
    assert!(cancel && said(&fx)[0].contains("Register first"));
    assert!(b.chat(U).0);
    // admin commands too: the permissions belong to the name the player joined with
    let (cancel, fx) = b.command(U, "pumboauth forcelogin Steve", T0);
    assert!(cancel && said(&fx)[0].contains("Register first"), "{fx:?}");
    assert!(!has(&fx, |e| matches!(e, Effect::Admin { .. })));
    let mut w = auth();
    w.join(info("Steve", U, false), Some(Hold::Holding), T0);
    assert_eq!(w.command(U, "pa forceregister Bob secret", T0), (true, Vec::new()));
    // once logged in, the layer runs them with the player's permissions
    let mut c = auth();
    register(&mut c);
    let (cancel, fx) = c.command(U, "pumboauth forceregister Bob secret", T0 + 100_000);
    assert!(cancel);
    assert!(matches!(&fx[0], Effect::Admin { args, .. } if args[0] == "forceregister"));
}

#[test]
fn premium_logs_in_and_offline_cannot_use_the_nickname() {
    let mut a = auth();
    let fx = a.join(info("Notch", P, true), None, T0);
    assert!(!has(&fx, |e| matches!(e, Effect::Hold(_))));
    assert!(said(&fx)[0].contains("premium account"));
    assert!(!a.is_held(P));
    let acc = a.accounts().unwrap().account("notch").unwrap().unwrap();
    assert!(acc.premium && acc.premium_uuid.as_deref() == Some(P) && acc.hash.is_none());
    a.leave(P);
    // an offline client with this nickname: refused before it enters the world
    let offline = pumbo_common::id::Uuid::offline("Notch").to_string();
    let (entry, _) = a.pre_login("Notch", &offline, "6.6.6.6", None, T0 + 10);
    assert!(matches!(entry, Entry::Refuse(t) if t.plain().contains("premium account")));
    // and at join too (a version 4 UUID without a signed skin)
    let fx = a.join(info("Notch", P, false), None, T0 + 20);
    assert!(kicked(&fx).unwrap().contains("premium account"));
    // without trust in forwarded profiles nobody is premium
    let mut b = auth();
    b.cfg.premium.forwarded_profiles = false;
    assert!(has(&b.join(info("Notch", P, true), None, T0), |e| matches!(e, Effect::Hold(_))));
}

#[test]
fn premium_with_a_password_account_logs_in_with_the_password() {
    let mut a = auth();
    register(&mut a);
    a.leave(U);
    let fx = a.join(info("Steve", P, true), None, T0 + 10_000);
    assert!(has(&fx, |e| matches!(e, Effect::Hold(_))));
    assert!(said(&fx).iter().any(|s| s.contains("Log in first, then /premium <password>")));
    let fx = a.command(P, "login hunter22", T0 + 11_000).1;
    assert!(finished(&fx));
    // /premium <password>, then /premium confirm
    // the question is a panel, the command is typed with a click
    let q = said(&a.command(P, "premium hunter22", T0 + 12_000).1)[0].clone();
    assert!(q.contains("Premium login") && q.contains("> /premium confirm   within 30 seconds"), "{q}");
    assert!(said(&a.command(P, "premium confirm", T0 + 13_000).1)[0].contains("Premium login is on"));
    a.leave(P);
    assert!(!has(&a.join(info("Steve", P, true), None, T0 + 20_000), |e| matches!(e, Effect::Hold(_))));
}

#[test]
fn premium_conflict() {
    let mut a = auth();
    a.join(info("Notch", P, true), None, T0);
    a.leave(P);
    let other = "11111111-2222-4333-8444-555555555555";
    let fx = a.join(info("Notch", other, true), None, T0 + 10);
    assert!(kicked(&fx).unwrap().contains("taken by another account"));
}

#[test]
fn damage_protection_ends_on_every_login_path() {
    // register
    let mut a = auth();
    register(&mut a);
    assert!(!a.is_held(U));
    // password
    a.leave(U);
    let mut j = info("Steve", U, false);
    j.ip = "9.9.9.9".into();
    a.join(j.clone(), None, T0 + 10_000);
    assert!(a.is_held(U));
    a.command(U, "login hunter22", T0 + 11_000);
    assert!(!a.is_held(U));
    // session
    a.leave(U);
    a.join(j.clone(), None, T0 + 12_000);
    assert!(!a.is_held(U));
    // premium
    a.join(info("Notch", P, true), None, T0);
    assert!(!a.is_held(P));
    // forcelogin by an admin
    a.leave(U);
    j.ip = "8.8.8.8".into();
    a.join(j, None, T0 + 13_000);
    assert!(a.is_held(U));
    assert!(finished(&a.force_login(U, T0 + 14_000).unwrap()));
    assert!(!a.is_held(U));
    // after leaving nobody is protected
    a.leave(U);
    assert!(!a.is_held(U));
}

fn code_for(secret_b32: &str, now: u64) -> String {
    let secret = totp::base32_decode(secret_b32).unwrap();
    format!("{:06}", totp::totp_at(&secret, now / 1000, 6).unwrap())
}

#[test]
fn two_factor() {
    let mut a = auth();
    register(&mut a);
    let t = T0 + 100_000;
    let fx = cmd(&mut a, "2fa enable hunter22", t);
    // a panel, the key and the link copy themselves
    let copies = |fx: &[Effect]| -> Vec<String> {
        fx.iter()
            .filter_map(|e| if let Effect::Say(_, t) = e { Some(t.clone()) } else { None })
            .flat_map(|t| t.lines.into_iter().flat_map(|l| l.segments))
            .filter_map(|s| if let Some(Click::Copy(v)) = s.click { Some(v) } else { None })
            .collect()
    };
    let copied = copies(&fx);
    let key = copied.iter().find(|v| !v.starts_with("otpauth://")).unwrap().clone();
    assert_eq!(key.len(), 32);
    assert!(copied.iter().any(|v| v.starts_with("otpauth://") && v.contains(&key)));
    assert!(said(&fx)[0].contains("① Add this key") && said(&fx)[0].contains("② Confirm with /2fa confirm <code>"));
    assert!(said(&cmd(&mut a, "2fa confirm 000000", t + 1000))[0].contains("Wrong code"));
    let fx = cmd(&mut a, &format!("2fa confirm {}", code_for(&key, t + 31_000)), t + 31_000);
    assert!(said(&fx)[0].contains("Two-factor login is on"));
    let recovery: Vec<String> = copies(&fx);
    assert_eq!(recovery.len(), 8);
    // log in again: password, then the code
    a.leave(U);
    let mut j = info("Steve", U, false);
    j.ip = "9.9.9.9".into();
    a.join(j.clone(), None, t + 70_000);
    let fx = cmd(&mut a, "login hunter22", t + 71_000);
    assert!(said(&fx)[0].contains("Now the code from your app"));
    assert!(!finished(&fx));
    assert!(a.is_held(U));
    let fx = cmd(&mut a, &format!("2fa {}", code_for(&key, t + 91_000)), t + 91_000);
    assert!(finished(&fx));
    // a recovery code works once, also in one go with the password
    a.leave(U);
    a.join(j.clone(), None, t + 200_000);
    a.leave(U);
    j.ip = "7.7.7.7".into();
    a.join(j, None, t + 300_000);
    assert!(finished(&cmd(&mut a, &format!("login hunter22 {}", recovery[0]), t + 301_000)));
}

#[test]
fn change_password_and_unregister() {
    let mut a = auth();
    register(&mut a);
    assert!(said(&cmd(&mut a, "changepassword wrong newpass1", T0 + 10_000))[0].contains("Wrong password."));
    assert!(said(&cmd(&mut a, "cp hunter22 newpass1", T0 + 20_000))[0].contains("Password changed"));
    let fx = cmd(&mut a, "unregister newpass1", T0 + 30_000);
    assert!(kicked(&fx).unwrap().contains("account was removed"));
    assert!(a.accounts().unwrap().account("steve").unwrap().is_none());
}

#[test]
fn second_connection_is_refused() {
    let mut a = auth();
    a.join(info("Steve", U, false), None, T0);
    let (entry, fx) = a.pre_login("Steve", U, "1.2.3.4", Some(U), T0);
    assert!(matches!(entry, Entry::Refuse(t) if t.plain().contains("Join again")));
    // the connection at the prompt goes without waiting for its client
    assert_eq!(fx, vec![Effect::Drop(U.into())]);
    let mut a = auth();
    let (entry, fx) = a.pre_login("Steve", U, "1.2.3.4", Some(U), T0);
    assert!(matches!(entry, Entry::Refuse(t) if t.plain().contains("already on the server")));
    assert!(fx.is_empty());
}

#[test]
fn nicknames_and_case() {
    let mut a = auth();
    assert!(matches!(a.pre_login("ab", U, "1.2.3.4", None, T0).0, Entry::Refuse(_)));
    register(&mut a);
    a.leave(U);
    let (entry, _) = a.pre_login("STEVE", U, "1.2.3.4", None, T0);
    assert!(matches!(entry, Entry::Refuse(t) if t.plain().contains("registered as Steve")));
    assert_eq!(a.pre_login("Steve", U, "1.2.3.4", None, T0).0, Entry::Allow);
}

#[test]
fn unload_releases_who_is_not_logged_in() {
    let mut a = auth();
    a.join(info("Steve", U, false), None, T0);
    a.join(info("Notch", P, true), None, T0);
    let fx = a.unload();
    assert!(kicked(&fx).is_none(), "Pumpkin cannot disconnect players during the unload");
    assert_eq!(fx.iter().filter(|e| matches!(e, Effect::Unhold(_))).count(), 1);
    assert!(said(&fx)[0].contains("join the server again"));
}

#[test]
fn admin_commands() {
    use crate::commands::{Outcome, Sender, run};
    let mut a = auth();
    let all = |_: &str| true;
    let s = Sender { console: true, allowed: &all };
    let args = |l: &str| l.split_whitespace().map(String::from).collect::<Vec<_>>();
    let reply = |o: Outcome| match o {
        Outcome::Reply(t, fx) => (t.plain(), fx),
        other => (format!("{other:?}"), Vec::new()),
    };
    assert!(reply(run(&mut a, &s, &args("forceregister Bob secret123"), "test", T0)).0.contains("Bob has an account"));
    assert!(reply(run(&mut a, &s, &args("forceregister Bob secret123"), "test", T0)).0.contains("already has"));
    a.join(info("Bob", U, false), None, T0);
    let (text, fx) = reply(run(&mut a, &s, &args("forcelogin Bob"), "test", T0));
    assert!(text.contains("Bob is logged in") && finished(&fx));
    let (text, fx) = reply(run(&mut a, &s, &args("unregister Bob"), "test", T0));
    assert!(text.contains("removed") && kicked(&fx).is_some());
    assert!(reply(run(&mut a, &s, &args("forcepremium Bob"), "test", T0)).0.contains("has no account"));
    run(&mut a, &s, &args("forceregister Notch secret123"), "test", T0);
    assert!(reply(run(&mut a, &s, &args("forcepremium Notch"), "test", T0)).0.contains("premium"));
    // the next premium join claims it
    assert!(!has(&a.join(info("Notch", P, true), None, T0), |e| matches!(e, Effect::Hold(_))));
    assert!(reply(run(&mut a, &s, &args("stats"), "test", T0)).0.contains("Accounts: 1"));
    let info = reply(run(&mut a, &s, &args("info notch"), "test", T0 + 90_000)).0;
    assert!(
        info.contains("Account of Notch") && info.contains("Login: premium") && info.contains("Last login: 1m 30s ago"),
        "{info}"
    );
    assert!(reply(run(&mut a, &s, &args("info nobody"), "test", T0)).0.contains("nobody has no account"));
    assert_eq!(run(&mut a, &s, &args("reload"), "test", T0), Outcome::Reload);
    assert_eq!(run(&mut a, &s, &args("import authme a.csv"), "test", T0), Outcome::Import("a.csv".into()));
    assert!(reply(run(&mut a, &s, &args("import authme ../x"), "test", T0)).0.contains("Invalid file name"));
    let csv = "realname,password\nAlex,$2y$05$oac08OAD6QQQAftaNoKgLeRMW9f5V/AMQ60X77jtjS9NvH5k9qgIa\nbroken\n";
    assert!(crate::commands::import(&a, csv, T0).plain().contains("Imported 1 accounts, skipped 0 existing, 1 lines"));
    assert!(reply(run(&mut a, &s, &args("version"), "test", T0)).0.contains("Platform: test"));
    assert!(reply(run(&mut a, &s, &args(""), "test", T0)).0.contains("/auth forceregister <player> <password>"));
}

#[test]
fn messages_are_complete() {
    assert_eq!(pumbo_common::lang::check_bundle(&crate::LANG), Vec::<String>::new());
}

#[test]
fn messages_in_the_language_of_the_client() {
    let mut a = auth();
    a.others = vec![Lang::load(&[COMMON, crate::LANG], "pl", Some("prefix: \"A » \"\n")).0];
    let fx = a.join(JoinInfo { locale: Some("pl_pl".into()), ..info("Steve", U, false) }, None, T0);
    assert!(said(&fx)[0].contains("Załóż konto"), "{fx:?}");
    let fx = a.tick(T0 + 1500);
    assert!(
        has(&fx, |e| matches!(e, Effect::Bossbar(_, Some((t, _))) if t.plain().contains("Czas na zalogowanie"))),
        "{fx:?}"
    );
    assert_eq!(a.lang.code(), "en");
    // Known only later: the prompt again, in that language.
    let other = "0b4f1c2a-0000-3000-8000-000000000002";
    let fx = a.join(info("Alex", other, false), None, T0);
    assert!(said(&fx)[0].contains("Create an account"), "{fx:?}");
    let fx = a.set_locale(other, Some("pl_PL"), T0 + 10);
    assert!(said(&fx)[0].contains("Załóż konto"), "{fx:?}");
    assert!(a.set_locale(other, Some("pl_pl"), T0 + 20).is_empty());
}

/// `/login` from the console answers the same on Pumpkin and on the proxy
/// (both call this), as plain console text.
#[test]
fn player_commands_answer_the_console() {
    let a = auth();
    assert_eq!(crate::commands::players_only(&a).plain(), "Only players can use this command.");
}

fn auth_on(store: pumbo_common::store::Result<Store>) -> Auth {
    let lang = Lang::load(&[COMMON, crate::LANG], "en", Some("prefix: \"A » \"\n")).0;
    Auth::new(settings(), lang, store)
}

#[test]
fn a_reload_keeps_who_did_not_log_in_held() {
    let path = std::env::temp_dir().join(format!("pumbo-auth-reload-{}.redb", std::process::id()));
    let _ = std::fs::remove_file(&path);
    let other = "0b4f1c2a-0000-3000-8000-000000000002";
    {
        let mut a = auth_on(Store::open(&path));
        register(&mut a);
        a.join(info("Alex", other, false), None, T0);
        assert!(a.is_held(other));
        // the unload releases the held player (Pumpkin cannot kick then)
        assert_eq!(a.unload().iter().filter(|e| matches!(e, Effect::Unhold(_))).count(), 1);
    }
    let mut a = auth_on(Store::open(&path));
    let fx = a.loaded(vec![info("Steve", U, false), info("Alex", other, false)], T0 + 5000);
    assert!(!a.is_held(U), "logged in before the reload");
    assert!(a.is_held(other), "not logged in before the reload: held again");
    assert!(has(&fx, |e| matches!(e, Effect::Hold(u) if u == other)));
    assert!(said(&fx).iter().any(|s| s.contains("Create an account")));
    // the same UUID under another name is not the player who was logged in
    let mut b = auth();
    register(&mut b);
    let mut c = Auth::new(settings(), b.lang.clone(), Ok(Store::in_memory()));
    assert!(c.loaded(vec![info("Steve", U, false)], T0).iter().any(|e| matches!(e, Effect::Hold(_))));
    drop(a);
    let _ = std::fs::remove_file(&path);
}

#[test]
fn a_locked_account_still_lets_its_owner_in() {
    let mut a = auth();
    register(&mut a);
    a.leave(U);
    let store = a.accounts().unwrap();
    for i in 0..20 {
        store.record_failure(Counter::Account, "Steve", T0 + i, a.cfg.auth.account_window_ms()).unwrap();
    }
    // nobody is refused at the door any more
    assert_eq!(a.pre_login("Steve", U, "6.6.6.6", None, T0 + 100).0, Entry::Allow);
    // another address: the password is not even checked
    let mut j = info("Steve", U, false);
    j.ip = "6.6.6.6".into();
    a.join(j, None, T0 + 100);
    assert!(
        kicked(&cmd(&mut a, "login hunter22", T0 + 1000))
            .unwrap()
            .contains("Too many wrong passwords for this account")
    );
    a.leave(U);
    // the owner's last address: logs in (the session was removed to test the password)
    a.accounts().unwrap().delete_sessions("Steve").unwrap();
    a.join(info("Steve", U, false), None, T0 + 2000);
    assert!(finished(&cmd(&mut a, "login hunter22", T0 + 3000)));
    a.leave(U);
    // a session goes in without a password at all
    let mut j = info("Steve", U, false);
    j.ip = "6.6.6.6".into();
    a.accounts().unwrap().create_session("Steve", "6.6.6.6", U, T0 + 999_999).unwrap();
    assert!(!a.join(j, None, T0 + 4000).iter().any(|e| matches!(e, Effect::Hold(_))));
}

#[test]
fn a_shared_address_gets_no_sessions_and_no_limits() {
    let mut a = auth();
    let mut j = info("Steve", U, false);
    j.ip = "127.0.0.1".into();
    let fx = a.join(j.clone(), None, T0);
    assert!(has(&fx, |e| matches!(e, Effect::Log(l) if l.contains("players join from 127.0.0.1"))));
    assert!(finished(&cmd(&mut a, "register hunter22 hunter22", T0 + 1000)));
    a.leave(U);
    // no session from the shared address: the password again
    assert!(has(&a.join(j.clone(), None, T0 + 2000), |e| matches!(e, Effect::Hold(_))));
    // wrong passwords do not block the address everybody comes from
    for i in 0..12 {
        a.leave(U);
        a.join(j.clone(), None, T0 + 10_000 * (i + 1));
        cmd(&mut a, "login wrong1", T0 + 10_000 * (i + 1) + 1000);
    }
    assert_eq!(a.pre_login("Alex", "", "127.0.0.1", None, T0 + 200_000).0, Entry::Allow);
    // the log says it once
    a.leave(U);
    assert!(!has(&a.join(j, None, T0 + 300_000), |e| matches!(e, Effect::Log(_))));
    assert!(shared_address("") && shared_address("::1") && !shared_address("10.0.0.5"));
}

#[test]
fn expired_data_goes_every_hour() {
    let mut a = auth();
    let store = a.accounts().unwrap();
    store.create_session("Steve", "1.2.3.4", U, T0 + 10).unwrap();
    store.record_failure(Counter::Ip, "9.9.9.9", T0, 3_600_000).unwrap();
    a.tick(T0);
    // the first tick purges, the session is still valid then
    assert!(a.accounts().unwrap().session_valid("Steve", "1.2.3.4", U, T0).unwrap());
    a.tick(T0 + 1000);
    let late = T0 + 9 * 3_600_000;
    a.tick(late);
    let s = a.accounts().unwrap();
    assert!(!s.session_valid("Steve", "1.2.3.4", U, T0).unwrap(), "expired and removed");
    assert_eq!(s.failures(Counter::Ip, "9.9.9.9", T0, u64::MAX).unwrap(), 0);
}

#[test]
fn the_language_of_the_client_keeps_the_time_and_attempts() {
    let mut a = auth();
    a.others = vec![Lang::load(&[COMMON, crate::LANG], "pl", Some("prefix: \"A » \"\n")).0];
    register(&mut a);
    a.leave(U);
    let mut j = info("Steve", U, false);
    j.ip = "9.9.9.9".into();
    a.join(j, None, T0 + 10_000);
    cmd(&mut a, "login wrong1", T0 + 11_000);
    cmd(&mut a, "login wrong2", T0 + 12_000);
    let fx = a.set_locale(U, Some("pl_pl"), T0 + 13_000);
    assert!(said(&fx)[0].contains("Zaloguj się"), "{fx:?}");
    // one attempt left, as before the language changed
    assert!(kicked(&cmd(&mut a, "login wrong3", T0 + 14_000)).is_some());
    // and the clock was not reset
    let mut b = auth();
    b.join(info("Alex", U, false), None, T0);
    b.others = a.others.clone();
    b.set_locale(U, Some("pl_pl"), T0 + 50_000);
    assert!(kicked(&b.tick(T0 + 60_000)).is_some());
}

#[test]
fn two_factor_stays_when_the_server_turns_it_off() {
    let mut a = auth();
    register(&mut a);
    let secret = totp::base32_encode(&totp::new_secret().unwrap());
    let store = a.accounts().unwrap();
    let mut acc = store.account("Steve").unwrap().unwrap();
    acc.totp_secret = Some(secret.clone());
    store.put_account(&acc).unwrap();
    a.cfg.two_factor.enabled = false;
    a.leave(U);
    let mut j = info("Steve", U, false);
    j.ip = "9.9.9.9".into();
    a.join(j, None, T0 + 10_000);
    let fx = cmd(&mut a, "login hunter22", T0 + 11_000);
    assert!(!finished(&fx) && said(&fx)[0].contains("Now the code"), "{fx:?}");
    let fx = cmd(&mut a, &format!("2fa {}", code_for(&secret, T0 + 12_000)), T0 + 12_000);
    assert!(finished(&fx));
    // off on the server: no new setup, but the player can turn theirs off
    assert!(said(&cmd(&mut a, "2fa enable hunter22", T0 + 13_000))[0].contains("turned off on this server"));
    let code = code_for(&secret, T0 + 45_000);
    // a code from the app typed with a space
    let fx = cmd(&mut a, &format!("2fa disable {} {}", &code[..3], &code[3..]), T0 + 45_000);
    assert!(said(&fx)[0].contains("Two-factor login is off"), "{fx:?}");
}

#[test]
fn a_refused_player_stays_held_until_gone() {
    let mut a = auth();
    a.join(info("Notch", P, true), None, T0);
    a.leave(P);
    let other = "11111111-2222-4333-8444-555555555555";
    let fx = a.join(info("Notch", other, true), None, T0 + 10);
    assert!(kicked(&fx).unwrap().contains("taken by another account"));
    // if another plugin cancels the kick, the player is still held and the time is up
    assert!(a.is_held(other));
    assert!(kicked(&a.tick(T0 + 20)).is_some());
    assert!(a.command(other, "spawn", T0 + 20).0);
}

#[test]
fn passwords_have_no_spaces() {
    let mut a = auth();
    a.join(info("Steve", U, false), None, T0);
    assert!(said(&cmd(&mut a, "register my pass my pass", T0 + 1000))[0].contains("cannot contain spaces"));
    assert!(finished(&cmd(&mut a, "register hunter22 hunter22", T0 + 2000)));
    assert!(said(&cmd(&mut a, "changepassword hunter22 my new pass", T0 + 3000))[0].contains("cannot contain spaces"));
    assert!(said(&cmd(&mut a, "unregister hunter 22", T0 + 4000))[0].contains("cannot contain spaces"));
    a.leave(U);
    let mut j = info("Steve", U, false);
    j.ip = "9.9.9.9".into();
    a.join(j, None, T0 + 10_000);
    assert!(said(&cmd(&mut a, "login hunter 22", T0 + 11_000))[0].contains("cannot contain spaces"));
    // nothing was counted as a wrong password
    assert!(finished(&cmd(&mut a, "login hunter22", T0 + 12_000)));
}

#[test]
fn password_commands_have_a_limit_per_minute() {
    let mut a = auth();
    register(&mut a);
    let mut refused = 0u32;
    for i in 0..12u64 {
        let fx = cmd(&mut a, "changepassword wrong1 newpass1", T0 + 10_000 + i * 1000);
        if said(&fx).iter().any(|s| s.contains("Wait a moment")) {
            refused += 1;
        }
    }
    // the registration a few seconds before counts in the same minute
    assert_eq!(refused, 12 - (SECRETS_PER_MINUTE - 1));
    // a minute later it works again
    assert!(said(&cmd(&mut a, "cp hunter22 newpass1", T0 + 80_000))[0].contains("Password changed"));
}

#[test]
fn the_first_login_sets_the_letter_case() {
    use crate::commands::{Sender, run};
    let mut a = auth();
    let all = |_: &str| true;
    let s = Sender { console: true, allowed: &all };
    run(&mut a, &s, &["forceregister".into(), "steve".into(), "secret123".into()], "test", T0);
    assert_eq!(a.pre_login("Steve", U, "1.2.3.4", None, T0).0, Entry::Allow);
    a.join(info("Steve", U, false), None, T0);
    assert!(finished(&cmd(&mut a, "login secret123", T0 + 1000)));
    assert_eq!(a.accounts().unwrap().account("steve").unwrap().unwrap().name, "Steve");
    a.leave(U);
    // from then on the case is protected
    assert!(matches!(a.pre_login("STEVE", U, "1.2.3.4", None, T0 + 2000).0, Entry::Refuse(_)));
}

#[test]
fn a_database_of_a_newer_version_is_left_alone() {
    let store = Store::in_memory();
    store.write(|tx| pumbo_common::store::WriteExt::put_u64(tx, crate::store::META, "format", 99)).unwrap();
    let a = auth_on(Ok(store));
    assert!(a.accounts().is_none());
    assert!(a.store_error.as_deref().unwrap().contains("newer PumboAuth"));
    // a new one gets the current format
    let a = auth();
    let format =
        a.store_ref().unwrap().read(|tx| pumbo_common::store::ReadExt::get_u64(tx, crate::store::META, "format"));
    assert_eq!(format.unwrap(), Some(crate::store::FORMAT));
}

#[test]
fn config_errors_refuse_logins() {
    let mut a = auth();
    a.config_error = Some("config.yml is not valid YAML".into());
    assert!(
        matches!(a.pre_login("Steve", U, "1.2.3.4", None, T0).0, Entry::Refuse(t) if t.plain().contains("not available"))
    );
    assert!(kicked(&a.join(info("Steve", U, false), None, T0)).is_some());
}

#[test]
fn known_names_log_in_the_way_of_their_account() {
    let mut a = auth();
    assert_eq!(a.login_mode("Steve", T0), None);
    // played offline (an offline UUID): stays offline on the proxy
    register(&mut a);
    assert_eq!(a.login_mode("steve", T0), Some(false));
    a.join(info("Notch", P, true), None, T0);
    assert_eq!(a.login_mode("Notch", T0), Some(true));
    // nobody logged in yet (no UUID) or first seen online: the proxy decides
    use crate::commands::{Sender, run};
    let all = |_: &str| true;
    let s = Sender { console: true, allowed: &all };
    run(&mut a, &s, &["forceregister".into(), "Bob".into(), "secret123".into()], "test", T0);
    assert_eq!(a.login_mode("Bob", T0), None);
    let store = a.accounts().unwrap();
    let mut alex = Account { name: "Alex".into(), hash: Some("h".into()), uuid: Some(P.into()), ..Account::default() };
    store.put_account(&alex).unwrap();
    assert_eq!(a.login_mode("Alex", T0), None);
    // the owner proving premium: not kept offline for a while
    alex.uuid = Some(U.into());
    alex.premium_check_until = T0 + 1000;
    store.put_account(&alex).unwrap();
    assert_eq!(a.login_mode("Alex", T0), None);
    assert_eq!(a.login_mode("Alex", T0 + 1000), Some(false));
    a.cfg.premium.enabled = false;
    assert_eq!(a.login_mode("Notch", T0), None);
}

#[test]
fn premium_from_an_offline_game_waits_for_a_mojang_login() {
    let mut a = auth();
    register(&mut a);
    assert_eq!(a.login_mode("Steve", T0 + 5000), Some(false));
    let fx = cmd(&mut a, "premium hunter22", T0 + 5000);
    assert!(said(&fx)[0].contains("Rejoin with the official launcher"), "{fx:?}");
    // ten minutes in which the proxy checks the name with Mojang
    assert_eq!(a.login_mode("Steve", T0 + 6000), None);
    assert_eq!(a.login_mode("Steve", T0 + 5000 + 600_000), Some(false));
    // a wrong password sets nothing
    let mut b = auth();
    register(&mut b);
    assert!(said(&cmd(&mut b, "premium wrongpass", T0 + 5000))[0].contains("Wrong password"));
    assert_eq!(b.login_mode("Steve", T0 + 6000), Some(false));
}

#[test]
fn a_player_kept_across_a_reload_keeps_language_and_premium() {
    let mut a = auth();
    register(&mut a);
    a.leave(U);
    a.others = vec![Lang::load(&[COMMON, crate::LANG], "pl", Some("prefix: \"A » \"\n")).0];
    let mut j = info("Steve", P, true);
    j.locale = Some("pl_pl".into());
    a.adopt(&j);
    assert!(a.knows(P) && !a.knows(U));
    // premium: /premium asks the question at once, in Polish
    let q = said(&a.command(P, "premium hunter22", T0 + 10_000).1)[0].clone();
    assert!(q.contains("premium") && !q.contains("Rejoin"), "{q}");
    // a reload with other languages finds the player's language again
    let mut b = auth();
    b.join(JoinInfo { locale: Some("pl_pl".into()), ..info("Alex", U, false) }, None, T0);
    assert!(said(&b.command(U, "spawn", T0).1)[0].contains("Register first"));
    b.set_others(vec![Lang::load(&[COMMON, crate::LANG], "pl", Some("prefix: \"A » \"\n")).0]);
    assert!(said(&b.command(U, "spawn", T0 + 10).1)[0].contains("Najpierw załóż konto"));
}

#[test]
fn a_held_player_is_not_counted_as_logged_in() {
    let mut a = auth();
    register(&mut a);
    a.adopt(&info("Steve", U, false));
    assert!(a.accounts().unwrap().was_logged_in(U, "Steve").unwrap());
    // the same UUID held at the prompt again (a leave nobody saw): not logged in
    let mut j = info("Steve", U, false);
    j.ip = "9.9.9.9".into();
    a.join(j, None, T0 + 10_000);
    assert!(a.is_held(U));
    assert!(!a.accounts().unwrap().was_logged_in(U, "Steve").unwrap());
}

#[test]
fn a_shared_address_is_no_proof_of_the_owner() {
    let mut a = auth();
    let mut j = info("Steve", U, false);
    j.ip = "::ffff:127.0.0.1".into();
    a.join(j.clone(), None, T0);
    assert!(finished(&cmd(&mut a, "register hunter22 hunter22", T0 + 1000)));
    a.leave(U);
    let store = a.accounts().unwrap();
    for i in 0..20 {
        store.record_failure(Counter::Account, "Steve", T0 + i, a.cfg.auth.account_window_ms()).unwrap();
    }
    // the account's last address is the shared one: the lock applies there too
    a.join(j, None, T0 + 2000);
    assert!(kicked(&cmd(&mut a, "login hunter22", T0 + 3000)).is_some());
    assert!(shared_address("::ffff:127.0.0.1") && shared_address("[::1]:25565"));
}
