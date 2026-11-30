//! `/2fa enable|confirm|disable`: two-factor login of a logged-in player.

use super::*;

impl Auth {
    pub(super) fn two_factor(&mut self, uuid: &str, args: &[String], now: u64) -> Vec<Effect> {
        let usage = "/2fa <enable|confirm|disable> ...";
        let sub = args.first().map(|s| s.to_lowercase()).unwrap_or_default();
        // Turned off on the server: nobody turns it on, but who has it can turn it off.
        if !self.cfg.two_factor.enabled && sub != "disable" {
            return vec![self.err(uuid, "totp-off", &Args::new())];
        }
        let mut acc = match self.account(uuid) {
            Ok(a) => a,
            Err(fx) => return fx,
        };
        match sub.as_str() {
            "enable" => {
                if acc.totp_secret.is_some() {
                    return vec![self.err(uuid, "totp-already-enabled", &Args::new())];
                }
                let Some(password) = args.get(1) else { return vec![self.usage(uuid, "/2fa enable <password>")] };
                if let Some(fx) = self.spaces(uuid, args, 2) {
                    return fx;
                }
                if let Some(e) = self.throttled(uuid, now) {
                    return vec![e];
                }
                match self.check_password(uuid, &mut acc, password) {
                    Err(fx) => return fx,
                    Ok(false) => return self.wrong(uuid, now, "auth-wrong-password"),
                    Ok(true) => {}
                }
                let secret = totp::base32_encode(&totp::new_secret());
                let url = totp::otpauth_url(&self.cfg.two_factor.issuer, &acc.name, &secret);
                if let Some(p) = self.players.get_mut(uuid) {
                    p.pending = Some(Pending::TotpSetup { secret: secret.clone(), until: now + PENDING_TOTP_MS });
                }
                let copy = Text::from(
                    Line::new().with(
                        Segment::new(self.lang.get("totp-setup-copy"), pumbo_common::text::Style::colored(style::WARN))
                            .on_click(Click::Copy(url)),
                    ),
                );
                vec![
                    self.say(uuid, style::info(&self.lang, "totp-setup", &Args::new().arg(style::value(&secret)))),
                    self.say(uuid, copy),
                    self.say(
                        uuid,
                        style::info(
                            &self.lang,
                            "totp-confirm-prompt",
                            &Args::new().arg(style::command("/2fa confirm <code>")),
                        ),
                    ),
                ]
            }
            "confirm" => {
                let pending = self.players.get(uuid).and_then(|p| match &p.pending {
                    Some(Pending::TotpSetup { secret, .. }) => Some(secret.clone()),
                    _ => None,
                });
                let Some(secret) = pending else {
                    return vec![self.err(
                        uuid,
                        "totp-not-pending",
                        &Args::new().arg(style::command("/2fa enable <password>")),
                    )];
                };
                let Some(code) = code_of(args.get(1..).unwrap_or_default()) else {
                    return vec![self.usage(uuid, "/2fa confirm <code>")];
                };
                let raw = totp::base32_decode(&secret).unwrap_or_default();
                let Some(step) = totp::verify(&raw, &code, now / 1000, None) else {
                    return vec![self.err(uuid, "totp-wrong-code", &Args::new())];
                };
                let codes = totp::recovery_codes(self.cfg.two_factor.recovery_codes);
                acc.totp_secret = Some(secret);
                acc.totp_last_step = Some(step);
                acc.recovery = codes.iter().map(|c| totp::hash_recovery(c)).collect();
                if let Err(fx) = self.save(uuid, &acc) {
                    return fx;
                }
                if let Some(p) = self.players.get_mut(uuid) {
                    p.pending = None;
                }
                let mut fx = vec![
                    Effect::Log(format!("{} turned on two-factor login", acc.name)),
                    self.say(uuid, style::success(&self.lang, "totp-enabled", &Args::new())),
                ];
                if !codes.is_empty() {
                    fx.push(self.say(
                        uuid,
                        style::info(
                            &self.lang,
                            "totp-recovery-codes",
                            &Args::new().arg(style::value(codes.join("  "))),
                        ),
                    ));
                }
                fx
            }
            "disable" => {
                if acc.totp_secret.is_none() {
                    return vec![self.err(uuid, "totp-not-enabled", &Args::new())];
                }
                let Some(code) = code_of(args.get(1..).unwrap_or_default()) else {
                    return vec![self.usage(uuid, "/2fa disable <code>")];
                };
                if !self.code_ok(uuid, &mut acc, &code, now) {
                    return self.wrong(uuid, now, "auth-totp-wrong");
                }
                acc.totp_secret = None;
                acc.totp_last_step = None;
                acc.recovery.clear();
                if let Err(fx) = self.save(uuid, &acc) {
                    return fx;
                }
                vec![
                    Effect::Log(format!("{} turned off two-factor login", acc.name)),
                    self.say(uuid, style::success(&self.lang, "totp-disabled", &Args::new())),
                ]
            }
            _ => vec![self.usage(uuid, usage)],
        }
    }
}
