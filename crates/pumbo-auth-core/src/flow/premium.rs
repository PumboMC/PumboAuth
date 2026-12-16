//! Premium: the join of a Mojang account and `/premium`, which turns a
//! password account into a premium one.

use super::*;

pub(super) enum PremiumJoin {
    LoggedIn(Option<String>),
    /// A password account with this nickname: the player logs in with it.
    Password(Box<Account>),
    Conflict,
}

impl Auth {
    pub(super) fn premium_account(
        &self,
        store: &AuthStore<'_>,
        info: &JoinInfo,
        now: u64,
    ) -> Result<PremiumJoin, StoreError> {
        if let Some(acc) = store.account_by_premium_uuid(&info.uuid)? {
            // The same Mojang account under a new nickname: the account moves.
            let mut log = None;
            if name_key(&acc.name) != name_key(&info.name) {
                if store.account(&info.name)?.is_some() {
                    return Ok(PremiumJoin::Conflict);
                }
                store.rename_account(&acc.name, &info.name)?;
                log = Some(format!("premium account {} is now {}", acc.name, info.name));
            }
            return Ok(PremiumJoin::LoggedIn(log));
        }
        match store.account(&info.name)? {
            None => {
                if self.cfg.premium.save_accounts {
                    store.put_account(&Account {
                        name: info.name.clone(),
                        premium: true,
                        premium_uuid: Some(info.uuid.clone()),
                        uuid: Some(info.uuid.clone()),
                        reg_ip: Some(info.ip.clone()),
                        reg_time: now,
                        last_ip: Some(info.ip.clone()),
                        last_login: now,
                        ..Account::default()
                    })?;
                }
                Ok(PremiumJoin::LoggedIn(None))
            }
            // Marked premium by an admin (`forcepremium`): the first premium join claims it.
            Some(mut acc) if acc.premium && acc.premium_uuid.is_none() => {
                acc.premium_uuid = Some(info.uuid.clone());
                store.put_account(&acc)?;
                Ok(PremiumJoin::LoggedIn(Some(format!("premium account {} claimed by its Mojang account", acc.name))))
            }
            Some(acc) if acc.premium => Ok(PremiumJoin::Conflict),
            // A password account with this nickname: it is protected by its password.
            Some(acc) => Ok(PremiumJoin::Password(Box::new(acc))),
        }
    }

    pub(super) fn premium(&mut self, uuid: &str, args: &[String], now: u64) -> Vec<Effect> {
        let keyword = self.cfg.auth.confirm_keyword.clone();
        let verified = self.players.get(uuid).is_some_and(|p| p.premium);
        let mut acc = match self.account(uuid) {
            Ok(a) => a,
            Err(fx) => return fx,
        };
        if acc.premium {
            return vec![self.say(uuid, style::info(&self.lang, "premium-already", &Args::new()))];
        }
        let Some(arg) = args.first() else { return vec![self.usage(uuid, "/premium <password>")] };
        if let Some(fx) = self.spaces(uuid, args, 1) {
            return fx;
        }
        if !verified {
            if arg.eq_ignore_ascii_case(&keyword) {
                return vec![self.err(uuid, "premium-not-verified", &Args::new())];
            }
            // The owner proves premium with the next join through the official
            // launcher: on PumboProx that join is not kept offline for a while.
            if let Some(e) = self.throttled(uuid, now) {
                return vec![e];
            }
            return match self.check_password(uuid, &mut acc, arg) {
                Err(fx) => fx,
                Ok(false) => self.wrong(uuid, now, "auth-wrong-password"),
                Ok(true) => {
                    acc.premium_check_until = now + PREMIUM_CHECK_MS;
                    if let Err(fx) = self.save(uuid, &acc) {
                        return fx;
                    }
                    vec![self.say(uuid, style::info(&self.lang, "premium-rejoin", &Args::new()))]
                }
            };
        }
        if arg.eq_ignore_ascii_case(&keyword) {
            let pending = self
                .players
                .get(uuid)
                .is_some_and(|p| matches!(p.pending, Some(Pending::Premium { until }) if until > now));
            if !pending {
                return vec![self.tell(uuid, style::Tone::Error, "premium-not-pending", "/premium <password>")];
            }
            acc.premium = true;
            acc.premium_uuid = Some(uuid.to_string());
            acc.hash = None;
            acc.totp_secret = None;
            acc.totp_last_step = None;
            acc.recovery.clear();
            if let Err(fx) = self.save(uuid, &acc) {
                return fx;
            }
            if let Some(s) = self.store.as_ref().map(AuthStore::new) {
                let _ = s.delete_sessions(&acc.name);
            }
            if let Some(p) = self.players.get_mut(uuid) {
                p.pending = None;
            }
            return vec![
                Effect::Log(format!("{} switched to premium login", acc.name)),
                self.say(uuid, style::success(&self.lang, "premium-enabled", &Args::new())),
            ];
        }
        if let Some(e) = self.throttled(uuid, now) {
            return vec![e];
        }
        match self.check_password(uuid, &mut acc, arg) {
            Err(fx) => fx,
            Ok(false) => self.wrong(uuid, now, "auth-wrong-password"),
            Ok(true) => {
                if let Some(p) = self.players.get_mut(uuid) {
                    p.pending = Some(Pending::Premium { until: now + PENDING_PREMIUM_MS });
                }
                vec![Effect::Say(uuid.to_string(), crate::panels::premium_question(&self.look, &self.lang, &keyword))]
            }
        }
    }
}
