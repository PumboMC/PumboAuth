//! Carrying out the core's effects and the release rule.
//!
//! Effects run one after another, each awaited. While one waits (a kick, a
//! packet, a question to PumboFilter) the server can run other handlers of
//! this plugin, so nothing here keeps the state locked across an await, and
//! what an effect needs from the state it reads when it runs.

use std::sync::Arc;

use pumbo_auth_core::commands::{self, Outcome, Sender};
use pumbo_auth_core::flow::Effect;
use pumbo_common::clock::now_ms;
use pumbo_common::gate::{self, Hold};
use pumbo_common::rich::Text;

use super::api::{self, BossBar, BossBarColor, BossBarDivision, Player, Server};
use super::state;
use crate::{PARTNER, pumpkin_node};

/// Runs `f` on the player an effect is for: the event's own player first (in
/// the leave handler the server no longer finds them by UUID), then the server.
async fn with_player(server: &Server, current: Option<&Player>, uuid: &str, f: impl AsyncFnOnce(&Player)) {
    if let Some(p) = current
        && api::uuid_of(p) == uuid
    {
        f(p).await;
    } else if let Some(p) = api::player_by_uuid(server, uuid) {
        f(&p).await;
    }
}

/// What PumboFilter says about a player; `None` when it is not there.
pub async fn filter_holding(uuid: &str) -> Option<Hold> {
    match api::ipc::send_ipc_message(PARTNER.to_string(), gate::holding_request(uuid)).await {
        Ok(Ok(answer)) => Some(gate::parse_holding(&answer)),
        _ => None,
    }
}

pub async fn apply(server: &Server, current: Option<&Player>, effects: Vec<Effect>) {
    for e in effects {
        match e {
            Effect::Log(line) => api::info(&format!("PumboAuth: {line}")),
            Effect::Hold(uuid) => with_player(server, current, &uuid, async |p| api::hold(server, p).await).await,
            Effect::Finish(uuid) => {
                // The core marked the player free before this: the level comes
                // back now, the screen and the hiding unless PumboFilter still
                // holds them (then it releases).
                let filter = filter_holding(&uuid).await;
                with_player(server, current, &uuid, async |p| {
                    api::restore_level(p).await;
                    if filter != Some(Hold::Holding) {
                        api::release_view(server, p).await;
                    }
                })
                .await;
            }
            Effect::Unhold(uuid) => {
                // The plugin is unloaded: the screen comes back, the level does
                // not (nothing guards commands until it loads again; Pumpkin
                // reads the level again at the next join).
                state::with_levels(|m| m.remove(&uuid));
                with_player(server, current, &uuid, async |p| api::release_view(server, p).await).await;
            }
            Effect::Bossbar(uuid, bar) => bossbar(server, &uuid, bar).await,
            Effect::Admin { uuid, args } => {
                with_player(server, current, &uuid, async |p| {
                    // Boxed: `admin` carries out its own effects through `apply`.
                    let reply = Box::pin(admin(server, Some(p), &args)).await;
                    api::say(p, &reply);
                })
                .await;
            }
            Effect::Teleport(uuid, (x, y, z)) => {
                with_player(server, current, &uuid, async |p| p.teleport((x, y, z), None, None, p.get_world()).await)
                    .await;
            }
            Effect::Say(uuid, t) => with_player(server, current, &uuid, async |p| api::say(p, &t)).await,
            Effect::Title { uuid, title, subtitle, stay_ticks } => {
                with_player(server, current, &uuid, async |p| {
                    p.send_title_animation(5, stay_ticks, 10);
                    p.show_subtitle(api::component(&subtitle));
                    p.show_title(api::component(&title));
                })
                .await;
            }
            Effect::Kick(uuid, t) => with_player(server, current, &uuid, async |p| api::kick(p, &t).await).await,
            Effect::Drop(uuid) => with_player(server, current, &uuid, async |p| api::drop_connection(p).await).await,
        }
    }
}

/// The countdown bar. The map hands out shared handles, so it is never
/// locked while a bar call is awaited.
async fn bossbar(server: &Server, uuid: &str, bar: Option<(Text, f32)>) {
    match bar {
        None => {
            if let Some(Some(old)) = state::with_bars(|bars| bars.remove(uuid)) {
                old.remove_all().await;
            }
        }
        Some((title, progress)) => {
            if let Some(Some(b)) = state::with_bars(|bars| bars.get(uuid).cloned()) {
                b.set_title(api::component(&title)).await;
                b.set_health(progress).await;
                return;
            }
            // In the map before the first await, so a handler that runs
            // meanwhile updates or removes this bar instead of making another.
            let b = Arc::new(BossBar::new(api::component(&title), BossBarColor::Yellow, BossBarDivision::NoDivision));
            state::with_bars(|bars| bars.insert(uuid.to_string(), Arc::clone(&b)));
            b.set_health(progress).await;
            if let Some(p) = api::player_by_uuid(server, uuid) {
                b.add_player(p).await;
            }
            // Removed while it was being shown (the player logged in or left
            // meanwhile): take it down again.
            if !state::with_bars(|bars| bars.get(uuid).is_some_and(|x| Arc::ptr_eq(x, &b))).unwrap_or(false) {
                b.remove_all().await;
            }
        }
    }
}

/// Runs `/pumboauth <args>` for a player (permissions read from the host
/// first) or the console, and returns the reply.
pub async fn admin(server: &Server, player: Option<&Player>, args: &[String]) -> Text {
    let tree = commands::tree();
    let mut nodes: Vec<(String, bool)> = Vec::new();
    for s in tree.subs() {
        let node = tree.permission(s);
        let ok = match player {
            Some(p) => p.has_permission(pumpkin_node(&node)).await,
            None => true,
        };
        nodes.push((node, ok));
    }
    let allowed = |n: &str| nodes.iter().any(|(node, ok)| node == n && *ok);
    let sender = Sender { console: player.is_none(), allowed: &allowed };
    let now = now_ms();
    let out = state::with(|rt| match commands::run(&mut rt.auth, &sender, args, &crate::platform(), now) {
        Outcome::Reply(t, fx) => (t, fx),
        Outcome::Reload => {
            let t = super::reload(rt);
            (rt.auth.look.reply(&rt.auth.lang, sender.console, t), Vec::new())
        }
        Outcome::Import(file) => {
            let path = format!("{}/{file}", rt.dir);
            let t = match std::fs::read_to_string(&path) {
                Ok(text) => commands::import(&rt.auth, &text, now),
                Err(e) => pumbo_common::style::error(
                    &rt.auth.lang,
                    "admin-file-error",
                    &pumbo_common::text::Args::new()
                        .arg(pumbo_common::style::value(&file))
                        .arg(pumbo_common::style::value(e)),
                ),
            };
            (rt.auth.look.reply(&rt.auth.lang, sender.console, t), Vec::new())
        }
    });
    let Some((reply, fx)) = out else { return super::state::busy().reply(player.is_none()) };
    apply(server, player, fx).await;
    reply
}
