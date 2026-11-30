//! Passwords: register, log in, the second factor at the prompt, change,
//! remove, log out, and the limits around them (cooldown, wrong attempts,
//! locked accounts).

use super::*;

impl Auth {
    pub(super) fn names(&self, uuid: &str) -> Option<(String, String)> {
        self.players.get(uuid).map(|p| (p.name.clone(), p.ip.clone()))
    }

    /// A message instead of hashing, when the player sends password commands
    /// too fast or too many in a minute.
    pub(super) fn throttled(&mut self, uuid: &str, now: u64) -> Option<Effect> {
        let cooldown = u64::from(self.cfg.auth.command_cooldown_ms);
        let p = self.players.get_mut(uuid)?;
        if p.last_secret != 0 && now.saturating_sub(p.last_secret) < cooldown {
            return Some(self.err(uuid, "auth-cooldown", &Args::new()));
        }
        if now.saturating_sub(p.secrets.1) >= 60_000 {
            p.secrets = (0, now);
        }
        if p.secrets.0 >= SECRETS_PER_MINUTE {
            return Some(self.err(uuid, "auth-cooldown", &Args::new()));
        }
        p.secrets.0 += 1;
        p.last_secret = now;
        None
    }

    /// The reply when a password command has more words than it takes (a
    /// password with a space in it).
    pub(super) fn spaces(&self, uuid: &str, args: &[String], max: usize) -> Option<Vec<Effect>> {
        (args.len() > max).then(|| vec![self.err(uuid, "auth-password-spaces", &Args::new())])
    }

    /// Too many wrong passwords for this account: the password is not checked
    /// at the prompt, unless the player comes from the account's last address.
    pub(super) fn locked(&self, uuid: &str, acc: &Account, now: u64) -> Option<Vec<Effect>> {
        let a = &self.cfg.auth;
        if a.account_bruteforce_max == 0 {
            return None;
        }
        let (_, ip) = self.names(uuid)?;
        if acc.last_ip.as_deref().is_some_and(|last| ip_key_str(last) == ip_key_str(&ip)) {
            return None;
        }
        let store = self.accounts()?;
        let failures = store.failures(Counter::Account, &acc.name, now, a.account_window_ms()).unwrap_or(u32::MAX);
        (failures >= a.account_bruteforce_max)
            .then(|| vec![Effect::Kick(uuid.to_string(), self.text("kick-account-locked"))])
    }

    /// The account of an online player, or the effects to show instead.
    pub(super) fn account(&self, uuid: &str) -> Result<Account, Vec<Effect>> {
        let Some((name, _)) = self.names(uuid) else { return Err(Vec::new()) };
        let Some(store) = self.store.as_ref().map(AuthStore::new) else {
            return Err(vec![Effect::Kick(uuid.to_string(), self.text("kick-db-error"))]);
        };
        match store.account(&name) {
            Ok(Some(a)) => Ok(a),
            Ok(None) => {
                Err(vec![self.err(uuid, "auth-not-registered", &Args::new().arg(style::command(self.register_line())))])
            }
            Err(e) => Err(vec![
                Effect::Log(format!("cannot read the account {name}: {e}")),
                self.err(uuid, "auth-error", &Args::new()),
            ]),
        }
    }

    pub(super) fn save(&self, uuid: &str, acc: &Account) -> Result<(), Vec<Effect>> {
        let Some(store) = self.store.as_ref().map(AuthStore::new) else {
            return Err(vec![Effect::Kick(uuid.to_string(), self.text("kick-db-error"))]);
        };
        store.put_account(acc).map_err(|e| {
            vec![
                Effect::Log(format!("cannot save the account {}: {e}", acc.name)),
                self.err(uuid, "auth-error", &Args::new()),
            ]
        })
    }

    /// Checks the password of an account (an old format is upgraded on success).
    pub(super) fn check_password(&self, uuid: &str, acc: &mut Account, password: &str) -> Result<bool, Vec<Effect>> {
        let Some(stored) = acc.hash.clone() else {
            return Err(vec![self.err(uuid, "auth-premium-no-password", &Args::new())]);
        };
        let settings = self.cfg.hashing.argon2();
        match hashing::verify(password, &stored, settings) {
            Verify::Ok { needs_rehash } => {
                if needs_rehash
                    && self.cfg.hashing.rehash_legacy
                    && let Ok(h) = hashing::hash(password, settings)
                {
                    acc.hash = Some(h);
                    let _ = self.save(uuid, acc);
                }
                Ok(true)
            }
            Verify::Wrong => Ok(false),
            Verify::Unsupported => Err(vec![
                Effect::Log(format!("the account {} has a password hash in an unknown format", acc.name)),
                self.err(uuid, "auth-error", &Args::new()),
            ]),
        }
    }

    /// Counts a wrong password or code: address and account limits, attempts.
    pub(super) fn wrong(&mut self, uuid: &str, now: u64, key: &str) -> Vec<Effect> {
        self.stats.wrong += 1;
        let Some((name, ip)) = self.names(uuid) else { return Vec::new() };
        let a = self.cfg.auth.clone();
        let (ip_count, acc_count) = match self.store.as_ref().map(AuthStore::new) {
            Some(s) => (
                if shared_address(&ip) {
                    0
                } else {
                    s.record_failure(Counter::Ip, &ip, now, a.ip_window_ms()).unwrap_or(u32::MAX)
                },
                s.record_failure(Counter::Account, &name, now, a.account_window_ms()).unwrap_or(u32::MAX),
            ),
            None => (u32::MAX, u32::MAX),
        };
        if a.ip_bruteforce_max > 0 && ip_count >= a.ip_bruteforce_max {
            return vec![
                Effect::Log(format!("address {ip} blocked after {ip_count} wrong passwords")),
                Effect::Kick(uuid.to_string(), self.text("kick-ip-blocked")),
            ];
        }
        if a.account_bruteforce_max > 0 && acc_count >= a.account_bruteforce_max {
            return vec![
                Effect::Log(format!("account {name} locked after {acc_count} wrong passwords")),
                Effect::Kick(uuid.to_string(), self.text("kick-account-locked")),
            ];
        }
        let Some(p) = self.players.get_mut(uuid) else { return Vec::new() };
        match &mut p.state {
            State::Prompt { attempts_left, .. } => {
                *attempts_left = attempts_left.saturating_sub(1);
                let left = *attempts_left;
                if left == 0 {
                    return vec![Effect::Kick(uuid.to_string(), self.text("kick-too-many-attempts"))];
                }
                vec![self.err(uuid, key, &Args::new().arg(style::value(left)))]
            }
            _ => vec![self.err(uuid, &format!("{key}-free"), &Args::new())],
        }
    }

    pub(super) fn login(&mut self, uuid: &str, args: &[String], now: u64) -> Vec<Effect> {
        let Some(password) = args.first() else { return vec![self.usage(uuid, "/login <password>")] };
        let mut acc = match self.account(uuid) {
            Ok(a) => a,
            Err(fx) => return fx,
        };
        // An account with two-factor login asks for the code also when the
        // server stopped offering it (`two-factor.enabled: false`).
        let two_factor = acc.totp_secret.is_some();
        if !two_factor && let Some(fx) = self.spaces(uuid, args, 1) {
            return fx;
        }
        if let Some(fx) = self.locked(uuid, &acc, now) {
            return fx;
        }
        if let Some(e) = self.throttled(uuid, now) {
            return vec![e];
        }
        match self.check_password(uuid, &mut acc, password) {
            Err(fx) => fx,
            Ok(false) => self.wrong(uuid, now, "auth-wrong-password"),
            Ok(true) => {
                if two_factor {
                    if let Some(code) = code_of(args.get(1..).unwrap_or_default()) {
                        return self.finish_totp(uuid, &code, now);
                    }
                    if let Some(State::Prompt { step, .. }) = self.players.get_mut(uuid).map(|p| &mut p.state) {
                        *step = Step::Totp;
                    }
                    let a = Args::new().arg(style::command("/2fa <code>"));
                    return vec![
                        self.say(uuid, style::info(&self.lang, "auth-totp-prompt", &a)),
                        Effect::Title {
                            uuid: uuid.to_string(),
                            title: self.text("auth-totp-title"),
                            subtitle: self.text("auth-totp-subtitle"),
                            stay_ticks: 600,
                        },
                    ];
                }
                self.logged_in(uuid, "auth-login-success", now, true)
            }
        }
    }

    /// A TOTP code or a recovery code of the account; true when accepted.
    pub(super) fn code_ok(&self, uuid: &str, acc: &mut Account, code: &str, now: u64) -> bool {
        let Some(secret) = acc.totp_secret.as_deref().and_then(totp::base32_decode) else { return false };
        if let Some(step) = totp::verify(&secret, code, now / 1000, acc.totp_last_step) {
            acc.totp_last_step = Some(step);
            let _ = self.save(uuid, acc);
            return true;
        }
        let hashed = totp::hash_recovery(code);
        if let Some(i) = acc.recovery.iter().position(|h| *h == hashed) {
            acc.recovery.remove(i);
            let _ = self.save(uuid, acc);
            return true;
        }
        false
    }

    pub(super) fn finish_totp(&mut self, uuid: &str, code: &str, now: u64) -> Vec<Effect> {
        let mut acc = match self.account(uuid) {
            Ok(a) => a,
            Err(fx) => return fx,
        };
        if self.code_ok(uuid, &mut acc, code, now) {
            return self.logged_in(uuid, "auth-login-success", now, true);
        }
        self.wrong(uuid, now, "auth-totp-wrong")
    }

    pub(super) fn password_problem(&self, uuid: &str, p: PasswordProblem) -> Effect {
        match p {
            PasswordProblem::TooShort(n) => {
                self.err(uuid, "auth-password-too-short", &Args::new().arg(style::value(n)))
            }
            PasswordProblem::TooLong(n) => self.err(uuid, "auth-password-too-long", &Args::new().arg(style::value(n))),
            PasswordProblem::Common => self.err(uuid, "auth-password-unsafe", &Args::new()),
            PasswordProblem::SameAsName => self.err(uuid, "auth-password-name", &Args::new()),
        }
    }

    pub(super) fn register(&mut self, uuid: &str, args: &[String], now: u64) -> Vec<Effect> {
        let repeat = self.cfg.auth.register_repeat_password;
        let line = self.register_line();
        let (Some(password), confirm) = (args.first(), args.get(1)) else { return vec![self.usage(uuid, line)] };
        if let Some(fx) = self.spaces(uuid, args, if repeat { 2 } else { 1 }) {
            return fx;
        }
        if repeat {
            match confirm {
                None => return vec![self.usage(uuid, line)],
                Some(c) if c != password => {
                    return vec![self.err(uuid, "auth-passwords-differ", &Args::new().arg(style::command(line)))];
                }
                Some(_) => {}
            }
        }
        let Some((name, ip)) = self.names(uuid) else { return Vec::new() };
        if let Err(p) = check_password(password, &name, &self.cfg.auth) {
            return vec![self.password_problem(uuid, p)];
        }
        if let Some(e) = self.throttled(uuid, now) {
            return vec![e];
        }
        let Some(store) = self.store.as_ref().map(AuthStore::new) else {
            return vec![Effect::Kick(uuid.to_string(), self.text("kick-db-error"))];
        };
        match store.account(&name) {
            Ok(None) => {}
            Ok(Some(_)) => {
                if let Some(State::Prompt { step, .. }) = self.players.get_mut(uuid).map(|p| &mut p.state) {
                    *step = Step::Login;
                }
                return vec![self.err(
                    uuid,
                    "auth-already-registered",
                    &Args::new().arg(style::command("/login <password>")),
                )];
            }
            Err(_) => return vec![Effect::Kick(uuid.to_string(), self.text("kick-db-error"))],
        }
        let a = &self.cfg.auth;
        let per_address = a.ip_registrations_max > 0 && !shared_address(&ip);
        if per_address
            && store.registrations(&ip, now, a.registration_window_ms()).unwrap_or(u32::MAX) >= a.ip_registrations_max
        {
            return vec![Effect::Kick(uuid.to_string(), self.text("kick-ip-registrations"))];
        }
        let Ok(hash) = hashing::hash(password, self.cfg.hashing.argon2()) else {
            return vec![self.err(uuid, "auth-error", &Args::new())];
        };
        let acc = Account {
            name: name.clone(),
            hash: Some(hash),
            uuid: Some(uuid.to_string()),
            reg_ip: Some(ip.clone()),
            reg_time: now,
            password_changed: now,
            ..Account::default()
        };
        if let Err(fx) = self.save(uuid, &acc) {
            return fx;
        }
        if per_address {
            let _ = store.add_registration(&ip, now, a.registration_window_ms());
        }
        self.stats.registrations += 1;
        let mut fx = vec![Effect::Log(format!("{name} registered from {ip}"))];
        fx.extend(self.logged_in(uuid, "auth-register-success", now, true));
        fx
    }

    pub(super) fn change_password(&mut self, uuid: &str, args: &[String], now: u64, in_prompt: bool) -> Vec<Effect> {
        let line = "/changepassword <old password> <new password>";
        let (Some(old), Some(new)) = (args.first(), args.get(1)) else { return vec![self.usage(uuid, line)] };
        let mut acc = match self.account(uuid) {
            Ok(a) => a,
            Err(fx) => return fx,
        };
        if acc.hash.is_none() {
            return vec![self.err(uuid, "auth-premium-no-password", &Args::new())];
        }
        let two_factor = in_prompt && acc.totp_secret.is_some();
        if !two_factor && let Some(fx) = self.spaces(uuid, args, 2) {
            return fx;
        }
        if let Err(p) = check_password(new, &acc.name, &self.cfg.auth) {
            return vec![self.password_problem(uuid, p)];
        }
        if in_prompt && let Some(fx) = self.locked(uuid, &acc, now) {
            return fx;
        }
        if let Some(e) = self.throttled(uuid, now) {
            return vec![e];
        }
        match self.check_password(uuid, &mut acc, old) {
            Err(fx) => return fx,
            Ok(false) => return self.wrong(uuid, now, "auth-wrong-password"),
            Ok(true) => {}
        }
        if two_factor {
            // Changing the password does not skip the second factor.
            let Some(code) = code_of(args.get(2..).unwrap_or_default()) else {
                return vec![self.err(
                    uuid,
                    "auth-totp-needed",
                    &Args::new().arg(style::command(format!("{line} <code>"))),
                )];
            };
            if !self.code_ok(uuid, &mut acc, &code, now) {
                return self.wrong(uuid, now, "auth-totp-wrong");
            }
        }
        let Ok(hash) = hashing::hash(new, self.cfg.hashing.argon2()) else {
            return vec![self.err(uuid, "auth-error", &Args::new())];
        };
        acc.hash = Some(hash);
        acc.password_changed = now;
        if let Err(fx) = self.save(uuid, &acc) {
            return fx;
        }
        if let Some(s) = self.store.as_ref().map(AuthStore::new) {
            let _ = s.delete_sessions(&acc.name);
        }
        let mut fx = vec![
            Effect::Log(format!("{} changed the password", acc.name)),
            self.say(uuid, style::success(&self.lang, "changepassword-success", &Args::new())),
        ];
        if in_prompt {
            fx.extend(self.logged_in(uuid, "auth-login-success", now, true));
        } else if let (true, Some(s), Some((name, ip))) =
            (self.cfg.sessions.enabled, self.store.as_ref().map(AuthStore::new), self.names(uuid))
            && !shared_address(&ip)
        {
            let _ = s.create_session(&name, &ip, uuid, now + self.cfg.sessions.ttl_ms());
        }
        fx
    }

    pub(super) fn unregister(&mut self, uuid: &str, args: &[String], now: u64) -> Vec<Effect> {
        let Some(password) = args.first() else { return vec![self.usage(uuid, "/unregister <password>")] };
        if let Some(fx) = self.spaces(uuid, args, 1) {
            return fx;
        }
        let mut acc = match self.account(uuid) {
            Ok(a) => a,
            Err(fx) => return fx,
        };
        if let Some(e) = self.throttled(uuid, now) {
            return vec![e];
        }
        match self.check_password(uuid, &mut acc, password) {
            Err(fx) => fx,
            Ok(false) => self.wrong(uuid, now, "auth-wrong-password"),
            Ok(true) => {
                if let Some(s) = self.store.as_ref().map(AuthStore::new)
                    && let Err(e) = s.delete_account(&acc.name)
                {
                    return vec![
                        Effect::Log(format!("cannot remove {}: {e}", acc.name)),
                        self.err(uuid, "auth-error", &Args::new()),
                    ];
                }
                vec![
                    Effect::Log(format!("{} removed their account", acc.name)),
                    Effect::Kick(uuid.to_string(), self.text("kick-unregistered")),
                ]
            }
        }
    }

    pub(super) fn logout(&mut self, uuid: &str) -> Vec<Effect> {
        let Some((name, _)) = self.names(uuid) else { return Vec::new() };
        if let Some(s) = self.store.as_ref().map(AuthStore::new) {
            let _ = s.delete_sessions(&name);
        }
        vec![self.say(uuid, style::success(&self.lang, "logout-success", &Args::new()))]
    }
}
