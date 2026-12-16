//! Who gets in: the answer before the world (`pre_login`), the join of a
//! player (premium, session, or held at the prompt) and the players online
//! when the plugin loads.

use super::*;

impl Auth {
    /// The plugin loads with players online (a reload): who was logged in stays
    /// logged in, everyone else joins again (a session or premium lets them in,
    /// the others are held and asked to log in).
    pub fn loaded(&mut self, online: Vec<JoinInfo>, now: u64) -> Vec<Effect> {
        let uuids: Vec<String> = online.iter().map(|i| i.uuid.clone()).collect();
        let mut fx = Vec::new();
        for info in online {
            let was = self.accounts().is_some_and(|s| s.was_logged_in(&info.uuid, &info.name).unwrap_or(false));
            if was && self.cfg.auth.enabled {
                self.adopt(&info);
            } else {
                fx.extend(self.join(info, None, now));
            }
        }
        if let Some(s) = self.accounts()
            && let Err(e) = s.keep_logged_in(&uuids)
        {
            fx.push(Effect::Log(format!("cannot update the players logged in: {e}")));
        }
        fx
    }

    /// A connection before it enters the world. `online`: the UUID of a player
    /// with the same UUID or nickname who is on the server already.
    pub fn pre_login(
        &mut self,
        name: &str,
        uuid: &str,
        ip: &str,
        online: Option<&str>,
        now: u64,
    ) -> (Entry, Vec<Effect>) {
        if !self.cfg.auth.enabled {
            return (Entry::Allow, Vec::new());
        }
        if self.config_error.is_some() {
            return (Entry::Refuse(self.text("kick-unavailable")), Vec::new());
        }
        if let Some(old) = online {
            // One player never plays on two connections. The one at the prompt
            // goes at once, without waiting for a client that may not read.
            if self.is_held(old) {
                return (Entry::Refuse(self.text("kick-join-again")), vec![Effect::Drop(key(old))]);
            }
            return (Entry::Refuse(self.text("kick-already-online")), Vec::new());
        }
        if self.cfg.nickname.enabled {
            match check_nickname(name, &self.cfg.nickname) {
                Err(NickProblem::Invalid) => {
                    let n = &self.cfg.nickname;
                    let a = Args::new().arg(n.min_length).arg(n.max_length);
                    return (Entry::Refuse(self.text_args("kick-nickname-invalid", &a)), Vec::new());
                }
                Err(NickProblem::Blocked) => return (Entry::Refuse(self.text("kick-nickname-blocked")), Vec::new()),
                Ok(()) => {}
            }
        }
        let Some(store) = self.store.as_ref().map(AuthStore::new) else {
            return (Entry::Refuse(self.text("kick-db-error")), Vec::new());
        };
        let account = match store.account(name) {
            Ok(a) => a,
            Err(_) => return (Entry::Refuse(self.text("kick-db-error")), Vec::new()),
        };
        let a = &self.cfg.auth;
        if a.ip_bruteforce_max > 0
            && !shared_address(ip)
            && store.failures(Counter::Ip, ip, now, a.ip_window_ms()).unwrap_or(0) >= a.ip_bruteforce_max
        {
            return (Entry::Refuse(self.text("kick-ip-blocked")), Vec::new());
        }
        // Too many wrong passwords for an account lock its password, not the
        // player: a session, premium and the owner's last address still get in.
        match account {
            Some(acc) => {
                // The first login of an account made by an admin or an import
                // sets its letter case.
                if self.cfg.nickname.case_protection && acc.name != name && acc.last_login > 0 {
                    let args = Args::new().arg(&acc.name).arg(name);
                    return (Entry::Refuse(self.text_args("kick-nickname-case", &args)), Vec::new());
                }
                let offline = Uuid::parse(uuid).is_some_and(|u| u.version() == 3);
                if acc.premium && offline && self.cfg.nickname.premium_protection {
                    return (Entry::Refuse(self.text("kick-premium-offline")), Vec::new());
                }
            }
            None if a.disable_registrations => {
                return (Entry::Refuse(self.text("kick-registrations-disabled")), Vec::new());
            }
            None => {}
        }
        (Entry::Allow, Vec::new())
    }

    /// How a known name logs in on a proxy that checks names with Mojang:
    /// `Some(true)` for a premium account (always with Mojang), `Some(false)`
    /// for a password account (never), `None` for a name without an account
    /// (the proxy decides).
    pub fn login_mode(&self, name: &str, now: u64) -> Option<bool> {
        if !self.cfg.auth.enabled {
            return None;
        }
        let acc = self.accounts()?.account(name).ok()??;
        if acc.premium {
            return self.cfg.premium.enabled.then_some(true);
        }
        // A password account its owner plays offline stays offline, also when
        // its name becomes a Mojang name later: the owner keeps the account and
        // its UUID. An account seen online, one nobody logged in to yet, and one
        // whose owner is proving premium (`/premium` without a Mojang login) are
        // left to the proxy.
        let offline = acc.uuid.as_deref().and_then(Uuid::parse).is_some_and(|u| u.version() == 3);
        (acc.hash.is_some() && offline && acc.premium_check_until <= now).then_some(false)
    }

    /// A player joins. `filter`: PumboFilter's answer about them (`None`: no
    /// PumboFilter).
    pub fn join(&mut self, info: JoinInfo, filter: Option<Hold>, now: u64) -> Vec<Effect> {
        let lang = pumbo_common::lang::index_for_locale(&self.others, info.locale.as_deref());
        self.as_player(lang, |a| a.join_as(info, filter, lang, now))
    }

    pub(super) fn join_as(
        &mut self,
        info: JoinInfo,
        filter: Option<Hold>,
        lang: Option<usize>,
        now: u64,
    ) -> Vec<Effect> {
        let uuid = key(&info.uuid);
        let premium = info.authenticated && self.cfg.premium.enabled && self.cfg.premium.forwarded_profiles;
        let mut p = Player::new(&info.name, &info.ip, premium, lang);
        p.locale.clone_from(&info.locale);
        if !self.cfg.auth.enabled {
            self.players.insert(uuid, p);
            return Vec::new();
        }
        if self.config_error.is_some() {
            return self.refuse(uuid, p, "kick-unavailable", now);
        }
        let Some(store) = self.store.as_ref().map(AuthStore::new) else {
            return self.refuse(uuid, p, "kick-db-error", now);
        };
        let mut fx = Vec::new();
        let shared = shared_address(&info.ip);
        if shared && !self.warned_shared {
            self.warned_shared = true;
            let ip = if info.ip.trim().is_empty() { "an unknown address" } else { info.ip.as_str() };
            fx.push(Effect::Log(format!(
                "players join from {ip}, an address they share (a proxy or tunnel that does not pass on their own?): sessions and the limits per address are off for them"
            )));
        }
        let account = if premium {
            match self.premium_account(&store, &info, now) {
                Ok(PremiumJoin::LoggedIn(log)) => {
                    fx.extend(log.map(Effect::Log));
                    self.stats.premium += 1;
                    fx.push(self.say(&uuid, style::success(&self.lang, "auth-premium-login", &Args::new())));
                    self.players.insert(uuid.clone(), p);
                    self.touch_account(&uuid, &info.name, &info.ip, now);
                    return fx;
                }
                Ok(PremiumJoin::Password(acc)) => {
                    let acc = *acc;
                    fx.push(self.tell(&uuid, style::Tone::Info, "auth-premium-hint", "/premium <password>"));
                    Some(acc)
                }
                Ok(PremiumJoin::Conflict) => return self.refuse(uuid, p, "kick-account-conflict", now),
                Err(_) => return self.refuse(uuid, p, "kick-db-error", now),
            }
        } else {
            match store.account(&info.name) {
                Ok(a) => a,
                Err(_) => return self.refuse(uuid, p, "kick-db-error", now),
            }
        };
        if let Some(acc) = &account {
            if acc.premium && !premium && self.cfg.nickname.premium_protection {
                return self.refuse(uuid, p, "kick-premium-offline", now);
            }
            if self.cfg.sessions.enabled
                && !shared
                && store.session_valid(&info.name, &info.ip, &uuid, now).unwrap_or(false)
            {
                self.stats.sessions += 1;
                fx.push(self.say(&uuid, style::success(&self.lang, "auth-session-login", &Args::new())));
                self.players.insert(uuid.clone(), p);
                self.touch_account(&uuid, &info.name, &info.ip, now);
                return fx;
            }
        }
        // Held: not logged in, also for a reload of the plugin.
        let _ = store.mark_left(&uuid);
        fx.push(Effect::Hold(uuid.clone()));
        match filter {
            Some(Hold::Holding) => p.state = State::Waiting { unknown_since: None },
            Some(Hold::Unknown) => p.state = State::Waiting { unknown_since: Some(now) },
            Some(Hold::Free) | None => {}
        }
        let waiting = matches!(p.state, State::Waiting { .. });
        self.players.insert(uuid.clone(), p);
        if !waiting {
            let step = if account.is_some() { Step::Login } else { Step::Register };
            fx.extend(self.prompt(&uuid, step, now));
        }
        fx
    }

    /// Disconnects a joining player and holds them until they are gone: when
    /// another plugin cancels the kick, the login time is over at the next tick.
    pub(super) fn refuse(&mut self, uuid: String, mut p: Player, why: &str, now: u64) -> Vec<Effect> {
        p.state = State::Prompt { step: Step::Login, until: now, attempts_left: 0, anchor: None };
        if let Some(s) = self.accounts() {
            let _ = s.mark_left(&uuid);
        }
        self.players.insert(uuid.clone(), p);
        vec![Effect::Hold(uuid.clone()), Effect::Kick(uuid, self.text(why))]
    }
}
