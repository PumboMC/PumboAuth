//! The parts of the Pumpkin plugin API this plugin uses (API 0.2 of Pumpkin
//! 0.3.0), text conversion, and the hold: a dark screen on the client only and
//! hidden from other players. Nothing of it is written to the player's data
//! file.
//!
//! The helpers that make an `async` host call are `async` too: while one waits,
//! the server can run other code of this plugin, so none of them may be called
//! with the plugin state locked (see `state`).

pub use pumpkin_plugin_api::boss_bar::{BossBar, BossBarColor, BossBarDivision};
pub use pumpkin_plugin_api::command::{
    Arg, ArgumentType, Command, CommandError, CommandNode, CommandSender, ConsumedArgs, StringType,
};
pub use pumpkin_plugin_api::commands::CommandHandler;
pub use pumpkin_plugin_api::common::{NamedColor, RgbColor};
pub use pumpkin_plugin_api::events::{
    AsyncPlayerPreLoginEvent, BlockBreakEvent, BlockPlaceEvent, EntityDamageEvent, EventHandler, EventPriority,
    EventRef, InventoryClickEvent, InventoryCreativeEvent, PlayerChatEvent, PlayerCommandPreprocessEvent,
    PlayerDropItemEvent, PlayerInteractEntityEvent, PlayerInteractEvent, PlayerItemConsumeEvent, PlayerItemHeldEvent,
    PlayerJoinEvent, PlayerLeaveEvent, PlayerLocaleChangeEvent, PlayerMoveEvent, PlayerSwapHandsEvent,
};
pub use pumpkin_plugin_api::java_packets::{CRemoveMobEffect, CUpdateMobEffect, ClientboundPacket};
pub use pumpkin_plugin_api::logging::{LogLevel, log};
pub use pumpkin_plugin_api::permission::{Permission, PermissionDefault, PermissionLevel};
pub use pumpkin_plugin_api::player::{
    BedrockDisconnectReason, BedrockKickOptions, JavaKickOptions, SocketTeardownPolicy,
};
pub use pumpkin_plugin_api::scheduler;
pub use pumpkin_plugin_api::text::TextComponent;
pub use pumpkin_plugin_api::{Context, Player, Plugin, PluginMetadata, Server, ipc, permissions};

use pumbo_common::id::Uuid;
use pumbo_common::rich::{Click, Segment, Text};
use pumbo_common::text::{Color, Named};

/// Registry id of `minecraft:blindness` (the same in 26.2 and 26.3).
const BLINDNESS: i32 = 14;

pub fn info(msg: &str) {
    log(LogLevel::Info, msg);
}

pub fn warn(msg: &str) {
    log(LogLevel::Warn, msg);
}

pub fn error(msg: &str) {
    log(LogLevel::Error, msg);
}

/// `xxxxxxxx-xxxx-...` in lowercase.
pub fn uuid_of(player: &Player) -> String {
    let id = player.get_id();
    Uuid::from_high_low(id.high, id.low).to_string()
}

pub fn api_uuid(uuid: &str) -> Option<pumpkin_plugin_api::uuid::Uuid> {
    let (high, low) = Uuid::parse(uuid)?.high_low();
    Some(pumpkin_plugin_api::uuid::Uuid { high, low })
}

/// The online player with this UUID.
pub fn player_by_uuid(server: &Server, uuid: &str) -> Option<Player> {
    api_uuid(uuid).and_then(|u| server.get_player_by_uuid(u))
}

/// The id of the player's entity (what `EntityDamageEvent` names).
pub fn entity_id(player: &Player) -> i32 {
    i32::try_from(player.as_entity().get_id()).unwrap_or(i32::MAX)
}

/// Dark screen on this client only: the server does not have the effect, so it
/// never reaches the data file.
pub async fn blind(player: &Player, on: bool) {
    let Some(java) = player.as_java() else { return };
    let entity_id = entity_id(player);
    let packet = if on {
        ClientboundPacket::CUpdateMobEffect(CUpdateMobEffect {
            entity_id,
            effect_id: BLINDNESS,
            amplifier: 0,
            duration: -1,
            flags: 0,
        })
    } else {
        ClientboundPacket::CRemoveMobEffect(CRemoveMobEffect { entity_id, effect_id: BLINDNESS })
    };
    java.send_packet(packet).await;
}

/// Shows or hides `player` for every other player (a fresh handle per call:
/// the API takes the player resource by value).
fn visible(server: &Server, player: &Player, show: bool) {
    let me = uuid_of(player);
    for other in server.get_all_players() {
        if uuid_of(&other) == me {
            continue;
        }
        if let Some(handle) = server.get_player_by_uuid(player.get_id()) {
            if show {
                other.show_player(handle);
            } else {
                other.hide_player(handle);
            }
        }
    }
}

/// Holds a player: dark screen, asked to be hidden from everybody else, and
/// permission level 0 until the login (the level from before comes back with
/// [`release`]; Pumpkin itself reads it again at the next join).
pub async fn hold(server: &Server, player: &Player) {
    let uuid = uuid_of(player);
    let level = player.get_permission_level();
    let first = super::state::with_levels(|m| {
        let first = !m.contains_key(&uuid);
        m.entry(uuid).or_insert(level);
        first
    });
    if first == Some(true) {
        player.set_permission_level(PermissionLevel::Zero).await;
    }
    blind(player, true).await;
    visible(server, player, false);
}

/// Gives back the permission level from before the hold, unless someone
/// changed it meanwhile (an `/op` during the hold stays).
pub async fn restore_level(player: &Player) {
    let uuid = uuid_of(player);
    if let Some(Some(level)) = super::state::with_levels(|m| m.remove(&uuid))
        && matches!(player.get_permission_level(), PermissionLevel::Zero)
    {
        player.set_permission_level(level).await;
    }
}

/// Undoes the dark screen and the hiding of [`hold`], not the level.
pub async fn release_view(server: &Server, player: &Player) {
    blind(player, false).await;
    visible(server, player, true);
}

/// Disconnects without waiting for the client to take the reason (a client
/// that does not read would keep the plugin waiting for seconds).
pub async fn drop_connection(player: &Player) {
    if let Some(java) = player.as_java() {
        java.kick(JavaKickOptions {
            reason: TextComponent::text(""),
            log_to_console: false,
            teardown_policy: SocketTeardownPolicy::DropConnection,
        })
        .await;
    } else if let Some(bedrock) = player.as_bedrock() {
        bedrock
            .kick(BedrockKickOptions {
                reason: BedrockDisconnectReason::Kicked,
                message: String::new(),
                skip_message: true,
                filtered_message: String::new(),
                log_to_console: false,
                teardown_policy: SocketTeardownPolicy::DropConnection,
            })
            .await;
    }
}

fn named(n: Named) -> NamedColor {
    match n {
        Named::Black => NamedColor::Black,
        Named::DarkBlue => NamedColor::DarkBlue,
        Named::DarkGreen => NamedColor::DarkGreen,
        Named::DarkAqua => NamedColor::DarkAqua,
        Named::DarkRed => NamedColor::DarkRed,
        Named::DarkPurple => NamedColor::DarkPurple,
        Named::Gold => NamedColor::Gold,
        Named::Gray => NamedColor::Gray,
        Named::DarkGray => NamedColor::DarkGray,
        Named::Blue => NamedColor::Blue,
        Named::Green => NamedColor::Green,
        Named::Aqua => NamedColor::Aqua,
        Named::Red => NamedColor::Red,
        Named::LightPurple => NamedColor::LightPurple,
        Named::Yellow => NamedColor::Yellow,
        Named::White => NamedColor::White,
    }
}

fn segment(seg: &Segment) -> TextComponent {
    let mut c = TextComponent::text(&seg.text);
    match seg.style.color {
        Some(Color::Named(n)) => c = c.color_named(named(n)),
        Some(Color::Rgb(rgb)) => {
            let [_, r, g, b] = rgb.to_be_bytes();
            c = c.color_rgb(RgbColor { r, g, b });
        }
        None => {}
    }
    let st = seg.style;
    if st.bold {
        c = c.bold(true);
    }
    if st.italic {
        c = c.italic(true);
    }
    if st.underlined {
        c = c.underlined(true);
    }
    if st.strikethrough {
        c = c.strikethrough(true);
    }
    if st.obfuscated {
        c = c.obfuscated(true);
    }
    match &seg.click {
        Some(Click::Suggest(s)) => c = c.click_suggest_command(s),
        Some(Click::Run(s)) => c = c.click_run_command(s),
        Some(Click::Copy(s)) => c = c.click_copy_to_clipboard(s),
        Some(Click::Url(s)) => c = c.click_open_url(s),
        None => {}
    }
    if let Some(h) = &seg.hover {
        c = c.hover_show_text(component(h));
    }
    c
}

/// Rich text as one component: lines joined by line breaks.
pub fn component(t: &Text) -> TextComponent {
    let mut root = TextComponent::text("");
    for (i, line) in t.lines.iter().enumerate() {
        if i > 0 {
            root = root.add_child(TextComponent::text("\n"));
        }
        for seg in &line.segments {
            root = root.add_child(segment(seg));
        }
    }
    root
}

pub fn say(player: &Player, t: &Text) {
    if !t.is_empty() {
        player.send_system_message(component(t), false);
    }
}

/// Players get components, the console plain text.
pub fn reply(sender: &CommandSender, t: &Text) {
    if t.is_empty() {
        return;
    }
    match sender.as_player() {
        Some(p) => say(&p, t),
        None => sender.send_message(TextComponent::text(&t.plain())),
    }
}

pub async fn kick(player: &Player, screen: &Text) {
    if let Some(java) = player.as_java() {
        java.kick(JavaKickOptions {
            reason: component(screen),
            log_to_console: false,
            teardown_policy: SocketTeardownPolicy::Graceful,
        })
        .await;
    } else if let Some(bedrock) = player.as_bedrock() {
        let plain = screen.plain();
        bedrock
            .kick(BedrockKickOptions {
                reason: BedrockDisconnectReason::Kicked,
                message: plain.clone(),
                skip_message: false,
                filtered_message: plain,
                log_to_console: false,
                teardown_policy: SocketTeardownPolicy::Graceful,
            })
            .await;
    }
}
