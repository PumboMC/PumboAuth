//! Panels PumboAuth shows a player: setting up two-factor login, the recovery
//! codes and the question before premium login.

use pumbo_common::lang::Lang;
use pumbo_common::rich::{Click, Line, Segment, Text};
use pumbo_common::style;
use pumbo_common::text::{Args, Style};
use pumbo_common::ui;

use crate::look::Look;

fn hover(lang: &Lang, key: &str) -> Text {
    Text::parse_with(&lang.get(key), Style::colored(style::INFO))
}

fn grey(lang: &Lang, key: &str, args: &Args) -> Line {
    Line::parse_with(&lang.format(key, args), Style::colored(style::INFO))
}

/// A command in the colours of the help, typed into the chat box with a click.
fn typed(look: &Look, lang: &Lang, line: &str) -> Line {
    style::syntax(line, look.ui.palette.light)
        .on_click(Click::Suggest(style::suggestion(line)))
        .on_hover(hover(lang, "command-usage-hover"))
}

/// The key in groups of four (`JBSW Y3DP ...`), easier to type.
fn grouped(secret: &str) -> String {
    let chars: Vec<char> = secret.chars().collect();
    chars.chunks(4).map(|c| c.iter().collect::<String>()).collect::<Vec<_>>().join(" ")
}

/// Turning on two-factor login: the steps by number, the key and the setup
/// link copy themselves with a click (a secret typed into the chat box is
/// easily sent).
pub fn totp_setup(look: &Look, lang: &Lang, secret: &str, url: &str) -> Text {
    let ui = &look.ui;
    let (light, labels) = (ui.palette.light, ui.palette.labels);
    let copy = || hover(lang, "view-click-copy");
    let indent = || Line::from(Segment::new("      ", Style::default()));
    let key = indent().with(Segment::colored(format!("{}: ", lang.get("totp-key")), labels)).with(
        Segment::colored(grouped(secret), style::VALUE).on_click(Click::Copy(secret.to_string())).on_hover(copy()),
    );
    let link = indent().with(Segment::colored(format!("{}: ", lang.get("totp-link")), labels)).with(
        Segment::colored(lang.get("totp-link-copy"), style::INFO)
            .on_click(Click::Copy(url.to_string()))
            .on_hover(copy()),
    );
    let confirm =
        grey(lang, "totp-step-confirm", &Args::new().arg("")).append(typed(look, lang, "/2fa confirm <code>"));
    let rows = vec![
        ui.item(2, ui::step(1, light), grey(lang, "totp-step-key", &Args::new())),
        key,
        link,
        ui.item(2, ui::step(2, light), confirm),
    ];
    ui.panel(Line::from(Segment::colored(lang.get("totp-setup-title"), light)), rows, Line::new())
}

/// Two-factor login is on: the recovery codes, each copies itself.
pub fn recovery(look: &Look, lang: &Lang, codes: &[String]) -> Text {
    let ui = &look.ui;
    let mut rows = vec![ui.text_row(grey(lang, "totp-codes", &Args::new()))];
    for code in codes {
        let value = Line::from(
            Segment::colored(code.clone(), style::VALUE)
                .on_click(Click::Copy(code.clone()))
                .on_hover(hover(lang, "view-click-copy")),
        );
        rows.push(ui.item(4, ui.bullet(), value));
    }
    rows.push(ui.text_row(Line::parse_with(&lang.get("totp-codes-keep"), Style::colored(style::WARN))));
    ui.panel(Line::from(Segment::colored(lang.get("totp-enabled-title"), ui.palette.light)), rows, Line::new())
}

/// The question before premium login: what changes, as warnings, and the
/// command that confirms it, typed with a click.
pub fn premium_question(look: &Look, lang: &Lang, keyword: &str) -> Text {
    let ui = &look.ui;
    let warn = |key: &str| ui.text_row(Line::parse_with(&lang.get(key), Style::colored(style::WARN)));
    let confirm = Line::from(Segment::colored("> ", style::MUTED))
        .append(typed(look, lang, &format!("/premium {keyword}")))
        .with(Segment::colored(format!("   {}", lang.get("premium-within")), style::INFO));
    let rows = vec![warn("premium-warn-account"), warn("premium-warn-password"), confirm];
    ui.panel(Line::from(Segment::colored(lang.get("premium-title"), ui.palette.light)), rows, Line::new())
}
