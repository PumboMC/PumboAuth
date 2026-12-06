//! How PumboAuth shows itself in chat on a platform: its colours and tag
//! ([`pumbo_common::ui`]), the command its help shows, and how the platform
//! writes a permission.

use pumbo_common::lang::Lang;
use pumbo_common::rich::Text;
use pumbo_common::ui::{self, Ui};

#[derive(Debug, Clone)]
pub struct Look {
    pub ui: Ui,
    /// The command the help and usage lines show: the first short command
    /// (`/pa`), or `/pumboauth` without one.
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
