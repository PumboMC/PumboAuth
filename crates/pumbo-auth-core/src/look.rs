//! How PumboAuth shows itself in chat on a platform: its colours and tag
//! ([`pumbo_common::ui`]), the command its help shows, and how the platform
//! writes a permission.

use pumbo_common::lang::{COMMON, Lang};
use pumbo_common::rich::Text;
use pumbo_common::style;
use pumbo_common::text::Args;
use pumbo_common::ui::{self, Ui};

#[derive(Debug, Clone)]
pub struct Look {
    pub ui: Ui,
    /// The command the help and usage lines show: the first short command
    /// (`/auth`), or `/pumboauth` without one.
    pub root: String,
    /// A permission as the platform writes it (`pumboauth:reload` on Pumpkin).
    pub node: fn(&str) -> String,
}

impl Default for Look {
    fn default() -> Self {
        Self { ui: Ui::new(ui::AUTH), root: format!("/{}", crate::commands::ALIAS), node: str::to_string }
    }
}

impl Look {
    /// A reply to a command: an admin reply in chat, plain text for the console.
    pub fn reply(&self, lang: &Lang, console: bool, text: Text) -> Text {
        if console { self.ui.console(lang, text) } else { self.ui.admin(lang, text) }
    }
}

/// What PumboAuth answers while its state is busy (a rare nested call), from
/// the message file: the platform keeps it outside the state.
#[derive(Debug, Clone)]
pub struct Busy {
    pub chat: Text,
    pub console: Text,
    /// The screen of a refused join.
    pub join: Text,
}

impl Busy {
    pub fn new(look: &Look, lang: &Lang) -> Self {
        let args = Args::new().arg("PumboAuth");
        let reply = style::error(lang, "plugin-busy", &args);
        Self {
            chat: look.ui.admin(lang, reply.clone()),
            console: look.ui.console(lang, reply),
            join: Text::parse(&lang.format("plugin-busy-join", &args)),
        }
    }

    /// The reply to a command.
    pub fn reply(&self, console: bool) -> Text {
        if console { self.console.clone() } else { self.chat.clone() }
    }
}

impl Default for Busy {
    /// The built-in English texts, before the files are read.
    fn default() -> Self {
        Self::new(&Look::default(), &Lang::load(&[COMMON, crate::LANG], "en", None).0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn busy_texts_come_from_the_message_files() {
        let (pl, w) = Lang::load(&[COMMON, crate::LANG], "pl", None);
        assert!(w.is_empty(), "{w:?}");
        let busy = Busy::new(&Look::default(), &pl);
        assert_eq!(busy.chat.plain(), "    • PumboAuth jest zajęty, spróbuj ponownie.");
        assert_eq!(busy.console.plain(), "PumboAuth jest zajęty, spróbuj ponownie.");
        assert_eq!(busy.join.plain(), "PumboAuth jest zajęty, wejdź ponownie.");
        assert_eq!(Busy::default().join.plain(), "PumboAuth is busy, please join again.");
    }
}
