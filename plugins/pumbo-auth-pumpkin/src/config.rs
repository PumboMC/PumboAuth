//! `config.yml`: the language, `commands`, `colors` and the core sections.

use pumbo_auth_core::config::{
    AuthCfg, AuthSettings, HashingCfg, ImportCfg, NicknameCfg, PremiumCfg, SessionsCfg, TwoFactorCfg,
};
use pumbo_auth_core::flow::player_command;
use pumbo_common::config::{Check, Commands, Settings, Warning};
use pumbo_common::ui::Colors;
use serde::{Deserialize, Serialize};

use crate::PLUGIN_NAME;

/// The file written at the first start.
pub const TEMPLATE: &str = include_str!("../assets/config.yml");

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct Config {
    pub language: String,
    /// Messages in the language of each player's game, when PumboAuth has it.
    pub per_player_language: bool,
    pub commands: CommandsCfg,
    /// PumboAuth's colours in chat.
    pub colors: Colors,
    pub auth: AuthCfg,
    pub sessions: SessionsCfg,
    pub nickname: NicknameCfg,
    pub premium: PremiumCfg,
    pub two_factor: TwoFactorCfg,
    pub import: ImportCfg,
    pub hashing: HashingCfg,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct CommandsCfg {
    /// Short commands for `/pumboauth`, the first one in the help.
    pub aliases: Vec<String>,
    /// The old name of `aliases`: a file that sets only this one keeps its
    /// short commands.
    pub admin_aliases: Vec<String>,
}

impl Default for CommandsCfg {
    fn default() -> Self {
        let aliases = vec![pumbo_auth_core::commands::ALIAS.into(), "auth".into()];
        Self { admin_aliases: aliases.clone(), aliases }
    }
}

impl Default for Config {
    fn default() -> Self {
        let s = AuthSettings::default();
        Self {
            language: "en".into(),
            per_player_language: true,
            commands: CommandsCfg::default(),
            colors: Colors::default(),
            auth: s.auth,
            sessions: s.sessions,
            nickname: s.nickname,
            premium: s.premium,
            two_factor: s.two_factor,
            import: s.import,
            hashing: s.hashing,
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

    /// The short commands to register next to `/pumboauth`: Pumpkin's own
    /// commands and those of the other Pumbo plugins are skipped with a warning.
    pub fn aliases(&self) -> (Vec<String>, Vec<Warning>) {
        let commands = Commands { aliases: self.commands.aliases.clone(), disabled: Vec::new() };
        commands.aliases_to_register(PLUGIN_NAME, |name| {
            let node = format!("minecraft:command.{name}");
            let builtin = pumbo_common::pumpkin::COMMAND_NODES.contains(&node.as_str())
                || pumbo_common::pumpkin::UNGUARDED_ALIASES.iter().any(|(alias, ..)| *alias == name);
            let owner = if builtin { Some("Pumpkin") } else { pumbo_common::pumpkin::pumbo_command_owner(name) };
            owner.filter(|o| *o != "PumboAuth").map(str::to_string)
        })
    }

    /// `pumboauth` and the short commands to register.
    pub fn admin_names(&self) -> Vec<String> {
        std::iter::once(PLUGIN_NAME.to_string()).chain(self.aliases().0).collect()
    }
}

fn valid_alias(a: &str) -> bool {
    !a.is_empty()
        && a.len() <= 32
        && a.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-')
        && a != PLUGIN_NAME
        && player_command(a).is_none()
}

impl Settings for Config {
    fn validate(&mut self, check: &mut Check<'_>) {
        let lang = self.language.trim().to_lowercase();
        check.ensure("language", &mut self.language, "en".into(), |_| {
            !lang.is_empty()
                && lang.len() <= 16
                && lang.bytes().all(|b| b.is_ascii_lowercase() || b == b'-' || b == b'_')
        });
        self.language = self.language.trim().to_lowercase();
        // `admin-aliases` is read as `aliases`; a file with both: the new one wins.
        let default = CommandsCfg::default();
        if self.commands.aliases == default.aliases && self.commands.admin_aliases != default.admin_aliases {
            self.commands.aliases = std::mem::take(&mut self.commands.admin_aliases);
        }
        self.commands.admin_aliases = default.admin_aliases;
        let aliases: Vec<String> =
            self.commands.aliases.iter().map(|a| a.trim().trim_start_matches('/').to_lowercase()).collect();
        if let Some(bad) = aliases.iter().find(|a| !valid_alias(a)) {
            check.invalid("commands.aliases", bad, &"[\"pa\", \"auth\"]");
            self.commands = CommandsCfg::default();
        } else {
            self.commands.aliases = aliases;
        }
        self.colors.validate(check);
        let mut s = self.settings();
        s.validate(check);
        (self.auth, self.sessions, self.nickname, self.premium, self.two_factor, self.import, self.hashing) =
            (s.auth, s.sessions, s.nickname, s.premium, s.two_factor, s.import, s.hashing);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pumbo_common::config;

    #[test]
    fn template_gives_exactly_the_defaults() {
        let (c, w) = config::load::<Config>(TEMPLATE);
        assert!(w.is_empty(), "{w:?}");
        assert_eq!(c, Config::default());
        assert_eq!(c.admin_names(), vec!["pumboauth", "pa", "auth"]);
        let players = pumbo_auth_core::flow::PLAYER_COMMANDS.iter().flat_map(|(n, a)| std::iter::once(n).chain(*a));
        for name in c.admin_names().iter().map(String::as_str).chain(players.copied()) {
            assert_eq!(pumbo_common::pumpkin::pumbo_command_owner(name), Some("PumboAuth"), "{name}");
        }
    }

    #[test]
    fn bad_values_fall_back() {
        let (c, w) = config::load::<Config>("commands:\n  aliases: [login]\nauth:\n  login-attempts: 0\n");
        assert_eq!(c.commands, CommandsCfg::default());
        assert_eq!(c.auth.login_attempts, 1);
        assert_eq!(w.len(), 2, "{w:?}");
        let (c, w) = config::load::<Config>("commands:\n  aliases: []\n");
        assert!(w.is_empty());
        assert_eq!(c.admin_names(), vec!["pumboauth"]);
    }

    /// Short commands and colours from the config; the old `admin-aliases`
    /// still works and gives no warning.
    #[test]
    fn short_commands_and_colours_from_the_config() {
        let (c, w) = config::load::<Config>("commands:\n  admin-aliases: [x]\n");
        assert!(w.is_empty(), "{w:?}");
        assert_eq!(c.admin_names(), vec!["pumboauth", "x"]);
        let (c, w) = config::load::<Config>("commands:\n  admin-aliases: []\n");
        assert!(w.is_empty(), "{w:?}");
        assert_eq!(c.admin_names(), vec!["pumboauth"]);
        let (c, _) = config::load::<Config>("commands:\n  aliases: [y]\n  admin-aliases: [x]\n");
        assert_eq!(c.admin_names(), vec!["pumboauth", "y"]);
        // /tp is Pumpkin's, /pb is PumboBans'
        let (c, w) = config::load::<Config>("commands:\n  aliases: [auth, tp, pb]\n");
        assert!(w.is_empty(), "{w:?}");
        let (aliases, w) = c.aliases();
        assert_eq!(aliases, ["auth"]);
        assert_eq!(w.len(), 2, "{w:?}");
        let (c, w) = config::load::<Config>("colors:\n  light: \"#123456\"\n");
        assert!(w.is_empty(), "{w:?}");
        let look = crate::look(&c.colors, &[]);
        assert_eq!(look.ui.palette.light, pumbo_common::text::Color::Rgb(0x123456));
        assert_eq!(look.root, "/pumboauth");
        assert_eq!(crate::look(&Colors::default(), &c.aliases().0).root, "/pa");
    }
}
