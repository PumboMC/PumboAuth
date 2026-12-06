//! Host-independent parts of the PumboProx layer: config and message files,
//! where the virtual world puts a player.

use pumbo_auth_core::config::{
    AuthCfg, AuthSettings, HashingCfg, ImportCfg, NicknameCfg, PremiumCfg, SessionsCfg, TwoFactorCfg,
};
use pumbo_common::config::{self, Check, Settings, Warning};
use pumbo_common::lang::{Bundle, COMMON, Lang};
use serde::{Deserialize, Serialize};

/// Plugin id in the manifest (`pumbo-auth.yml`); the `pumbo:player-*` topics belong to it.
pub const PLUGIN_ID: &str = "pumbo-auth";

/// The config file with comments, for the admin to copy into `plugins/pumbo-auth/`.
pub const CONFIG_TEMPLATE: &str = include_str!("../assets/config.yml");

/// Messages of the PumboProx layer (prefix).
pub const LANG: Bundle = Bundle {
    name: "auth-prox",
    files: &[("en", include_str!("../lang/en.yml")), ("pl", include_str!("../lang/pl.yml"))],
};

/// Every message bundle, in load order.
pub const BUNDLES: [Bundle; 3] = [COMMON, pumbo_auth_core::LANG, LANG];

/// Where a player waits for the login: on an invisible platform in the void.
pub const SPAWN: (f64, f64, f64) = (0.5, 64.0, 0.5);

/// Blocks of the platform under [`SPAWN`] (barriers: nothing to see).
pub fn platform() -> impl Iterator<Item = (i32, i32, i32)> {
    (-1..=1).flat_map(|x| (-1..=1).map(move |z| (x, 63, z)))
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct Config {
    pub language: String,
    pub per_player_language: bool,
    pub auth: AuthCfg,
    pub sessions: SessionsCfg,
    pub nickname: NicknameCfg,
    pub premium: PremiumCfg,
    pub two_factor: TwoFactorCfg,
    pub import: ImportCfg,
    pub hashing: HashingCfg,
    /// Short commands for `/pumboauth`.
    pub commands: pumbo_common::config::Commands,
    /// PumboAuth's colours in chat.
    pub colors: pumbo_common::ui::Colors,
}

impl Default for Config {
    fn default() -> Self {
        let s = AuthSettings::default();
        Self {
            language: "en".into(),
            per_player_language: true,
            auth: s.auth,
            sessions: s.sessions,
            nickname: s.nickname,
            premium: s.premium,
            two_factor: s.two_factor,
            import: s.import,
            hashing: s.hashing,
            commands: pumbo_common::config::Commands {
                aliases: vec![pumbo_auth_core::commands::ALIAS.into(), "auth".into()],
                disabled: Vec::new(),
            },
            colors: pumbo_common::ui::Colors::default(),
        }
    }
}

impl Config {
    pub fn settings(&self) -> AuthSettings {
        AuthSettings {
            auth: self.auth.clone(),
            sessions: self.sessions.clone(),
            nickname: self.nickname.clone(),
            premium: self.premium.clone(),
            two_factor: self.two_factor.clone(),
            import: self.import.clone(),
            hashing: self.hashing.clone(),
        }
    }
}

impl Settings for Config {
    fn validate(&mut self, check: &mut Check<'_>) {
        self.language = self.language.trim().to_lowercase();
        let ok = !self.language.is_empty()
            && self.language.len() <= 16
            && self.language.bytes().all(|b| b.is_ascii_lowercase() || b == b'-' || b == b'_');
        check.ensure("language", &mut self.language, "en".into(), |_| ok);
        let mut s = self.settings();
        s.validate(check);
        if s.auth.timeout_seconds > 120 {
            check.warn(
                "auth.timeout-seconds",
                "PumboProx ends a login in the gates after 120 s: raise plugins.gate-timeout-ms and virtual.gate-timeout-ms in pumboprox.yml too",
            );
        }
        (self.auth, self.sessions, self.nickname, self.premium, self.two_factor, self.import, self.hashing) =
            (s.auth, s.sessions, s.nickname, s.premium, s.two_factor, s.import, s.hashing);
        self.commands.validate(check);
        self.colors.validate(check);
    }
}

/// What [`load_config`] found.
pub struct Loaded {
    pub cfg: Config,
    pub warnings: Vec<Warning>,
    /// `config.yml` exists (without it the defaults apply).
    pub found: bool,
    /// The file does not load and there is no good copy of it: logins stay
    /// closed, since the defaults may allow what the admin turned off.
    pub error: Option<String>,
}

/// Reads `config.yml` from the read-only config folder (`/config` in the
/// plugin); a missing file means the defaults. A file that loads is kept as
/// `config.last-good.yml` in the data folder, and a broken one is replaced by
/// that copy.
pub fn load_config(dir: &str, data_dir: &str) -> Loaded {
    let found = std::path::Path::new(&format!("{dir}/config.yml")).exists();
    let (cfg, mut warnings, error) = match config::load_with_last_good::<Config>(dir, data_dir) {
        Ok((cfg, w)) => (cfg, w, None),
        Err(e) => (Config::default(), Vec::new(), Some(e)),
    };
    warnings.extend(config::old_files(dir));
    Loaded { cfg, warnings, found, error }
}

/// The configured language and, with `per-player-language`, every other one
/// with bundled messages or a file in `lang/` (overrides of the bundled ones).
pub fn load_langs(dir: &str, cfg: &Config) -> (Lang, Vec<Lang>, Vec<Warning>) {
    let lang_dir = format!("{dir}/lang");
    let mut codes: Vec<String> = Lang::builtin_codes(&BUNDLES).iter().map(|c| (*c).to_string()).collect();
    if let Ok(entries) = std::fs::read_dir(&lang_dir) {
        for e in entries.flatten() {
            if let Some(code) = e.file_name().to_string_lossy().strip_suffix(".yml") {
                codes.push(code.to_string());
            }
        }
    }
    codes.retain(|c| *c != cfg.language);
    codes.sort();
    codes.dedup();
    let mut warnings = Vec::new();
    let mut load = |code: &str| {
        let user = std::fs::read_to_string(format!("{lang_dir}/{code}.yml")).ok();
        let (lang, w) = Lang::load(&BUNDLES, code, user.as_deref());
        warnings.extend(w.into_iter().map(|w| Warning { message: format!("lang/{code}.yml: {}", w.message), ..w }));
        lang
    };
    let default = load(&cfg.language);
    let others = if cfg.per_player_language { codes.iter().map(|c| load(c)).collect() } else { Vec::new() };
    (default, others, warnings)
}

#[cfg(test)]
mod tests {
    use pumbo_common::lang::check_bundle;

    use super::*;

    #[test]
    fn built_in_language_files_are_current() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/lang");
        let written = Lang::write_templates(&BUNDLES, &dir);
        assert!(written.is_empty(), "rewritten from the message bundles, commit them: {written:?}");
    }

    #[test]
    fn template_is_the_default() {
        let (cfg, w) = config::load::<Config>(CONFIG_TEMPLATE);
        assert!(w.is_empty(), "{w:?}");
        assert_eq!(cfg, Config::default());
    }

    #[test]
    fn messages_and_languages() {
        assert_eq!(check_bundle(&LANG), Vec::<String>::new());
        let dir = std::env::temp_dir().join(format!("pumbo-auth-prox-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let d = dir.to_string_lossy().to_string();
        let Loaded { cfg, warnings: w, found, error } = load_config(&d, &d);
        assert!(w.is_empty() && !found && error.is_none() && cfg == Config::default());
        let (default, others, w) = load_langs(&d, &cfg);
        assert!(w.is_empty(), "{w:?}");
        assert_eq!((default.code(), others.len()), ("en", 1));
        assert!(default.get("prefix").is_empty(), "messages to players start with a dot");
        let _ = std::fs::remove_dir(&dir);
    }

    #[test]
    fn a_broken_config_uses_the_last_good_one_or_closes_logins() {
        let dir = std::env::temp_dir().join(format!("pumbo-auth-prox-cfg-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let (cfg_dir, data_dir) = (dir.join("config"), dir.join("data"));
        std::fs::create_dir_all(&cfg_dir).unwrap();
        std::fs::create_dir_all(&data_dir).unwrap();
        let (c, d) = (cfg_dir.to_string_lossy().to_string(), data_dir.to_string_lossy().to_string());
        // broken from the first start: no copy, logins closed
        std::fs::write(cfg_dir.join("config.yml"), "premium: [\n").unwrap();
        assert!(load_config(&c, &d).error.is_some());
        // a good file is kept, a broken one later falls back to it
        std::fs::write(cfg_dir.join("config.yml"), "premium:\n  forwarded-profiles: false\n").unwrap();
        let l = load_config(&c, &d);
        assert!(l.error.is_none() && !l.cfg.premium.forwarded_profiles);
        std::fs::write(cfg_dir.join("config.yml"), "premium:\n  forwarded-profiles: false\n  oops: [\n").unwrap();
        let l = load_config(&c, &d);
        assert!(l.error.is_none() && !l.cfg.premium.forwarded_profiles, "the last good copy");
        assert!(l.warnings.iter().any(|w| w.fatal), "{:?}", l.warnings);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
