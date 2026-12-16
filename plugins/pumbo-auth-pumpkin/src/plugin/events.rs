//! Event handlers. Everything that must happen before the server goes on
//! (cancelling, refusing a connection) is blocking.
//!
//! A handler writes its answer into the event (cancelled, the kick message)
//! before its first await, so the answer stands whatever runs while it waits;
//! the effects come after.

use pumbo_auth_core::flow::{Effect, Entry, JoinInfo};
use pumbo_common::clock::now_ms;
use pumbo_common::id::{is_authenticated_profile, strip_port};

use super::api::{
    self, AsyncPlayerPreLoginEvent, BlockBreakEvent, BlockPlaceEvent, EntityDamageEvent, EventHandler, EventRef,
    InventoryClickEvent, InventoryCreativeEvent, Player, PlayerChatEvent, PlayerCommandPreprocessEvent,
    PlayerDropItemEvent, PlayerInteractEntityEvent, PlayerInteractEvent, PlayerItemConsumeEvent, PlayerItemHeldEvent,
    PlayerJoinEvent, PlayerLeaveEvent, PlayerLocaleChangeEvent, PlayerMoveEvent, PlayerSwapHandsEvent, Server,
};
use super::effects::{self, apply};
use super::state;

pub struct PreLogin;

impl EventHandler<AsyncPlayerPreLoginEvent> for PreLogin {
    async fn handle(&self, server: Server, event: EventRef<'_, AsyncPlayerPreLoginEvent>) {
        let Ok(e) = event.get() else { return };
        let ip = strip_port(&e.ip_address);
        let online = api::player_by_uuid(&server, &e.player_uuid)
            .or_else(|| server.get_player_by_name(&e.player_name))
            .map(|p| api::uuid_of(&p));
        let result =
            state::with(|rt| rt.auth.pre_login(&e.player_name, &e.player_uuid, &ip, online.as_deref(), now_ms()));
        let (refusal, fx) = match result {
            // Not loaded or taken: refusing is the safe answer for a login plugin.
            None => (Some(state::busy().join), Vec::new()),
            Some((Entry::Refuse(screen), fx)) => (Some(screen), fx),
            Some((Entry::Allow, fx)) => (None, fx),
        };
        if let Some(screen) = refusal {
            let _ = event.update(|e| {
                e.cancelled = true;
                e.kick_message = api::component(&screen);
            });
        }
        apply(&server, None, fx).await;
    }
}

pub(super) fn signed_skin(player: &Player) -> bool {
    player.get_skin().is_some_and(|s| s.signature.is_some())
}

pub struct Join;

impl EventHandler<PlayerJoinEvent> for Join {
    async fn handle(&self, server: Server, event: EventRef<'_, PlayerJoinEvent>) {
        let Ok(e) = event.get() else { return };
        let player = &e.player;
        let uuid = api::uuid_of(player);
        let info = JoinInfo {
            uuid: uuid.clone(),
            name: player.get_name(),
            ip: strip_port(&player.get_ip()),
            authenticated: is_authenticated_profile(&uuid, signed_skin(player)),
            locale: Some(player.get_locale()),
        };
        // Asked before the state is taken: the answer is awaited.
        let filter = effects::filter_holding(&uuid).await;
        let entity = api::entity_id(player);
        let result = state::with(|rt| {
            rt.entities.insert(entity, uuid.clone());
            let held = rt.auth.held();
            (held, rt.auth.join(info, filter, now_ms()))
        });
        let Some((held, fx)) = result else {
            api::kick(player, &state::busy().join).await;
            return;
        };
        // Players held right now stay hidden from the newcomer too.
        for h in held {
            if let Some(other) = api::player_by_uuid(&server, &h) {
                player.hide_player(other);
            }
        }
        apply(&server, Some(player), fx).await;
    }
}

pub struct Leave;

impl EventHandler<PlayerLeaveEvent> for Leave {
    async fn handle(&self, server: Server, event: EventRef<'_, PlayerLeaveEvent>) {
        let Ok(e) = event.get() else { return };
        let uuid = api::uuid_of(&e.player);
        state::with(|rt| {
            rt.entities.retain(|_, u| *u != uuid);
            rt.auth.leave(&uuid);
        });
        // Pumpkin reads the level again at the next join.
        state::with_levels(|m| m.remove(&uuid));
        apply(&server, Some(&e.player), vec![Effect::Bossbar(uuid, None)]).await;
    }
}

pub struct Move;

impl EventHandler<PlayerMoveEvent> for Move {
    async fn handle(&self, server: Server, event: EventRef<'_, PlayerMoveEvent>) {
        let Ok(e) = event.get() else { return };
        let uuid = api::uuid_of(&e.player);
        let (x, y, z) = e.to_position;
        let fx = state::with(|rt| rt.auth.moved(&uuid, x, y, z)).unwrap_or_default();
        apply(&server, Some(&e.player), fx).await;
    }
}

/// The game's language changed: PumboAuth's messages follow it.
pub struct Locale;

impl EventHandler<PlayerLocaleChangeEvent> for Locale {
    async fn handle(&self, server: Server, event: EventRef<'_, PlayerLocaleChangeEvent>) {
        let Ok(e) = event.get() else { return };
        let uuid = api::uuid_of(&e.player);
        let fx = state::with(|rt| rt.auth.set_locale(&uuid, Some(&e.new_locale), now_ms())).unwrap_or_default();
        apply(&server, Some(&e.player), fx).await;
    }
}

pub struct Chat;

impl EventHandler<PlayerChatEvent> for Chat {
    async fn handle(&self, server: Server, event: EventRef<'_, PlayerChatEvent>) {
        let Ok(e) = event.get() else { return };
        let uuid = api::uuid_of(&e.player);
        // A cancelled message is neither sent nor written to the server log;
        // with the state not loaded or taken, it is cancelled too.
        let r = state::with(|rt| (rt.auth.knows(&uuid), rt.auth.chat(&uuid)));
        let Some((true, (cancel, fx))) = r else {
            let _ = event.update(|e| e.cancelled = true);
            if r.is_some() {
                api::kick(&e.player, &state::busy().join).await;
            }
            return;
        };
        if cancel {
            let _ = event.update(|e| e.cancelled = true);
        }
        apply(&server, Some(&e.player), fx).await;
    }
}

/// A command a player typed, before the server runs it.
pub struct PlayerCommand;

impl EventHandler<PlayerCommandPreprocessEvent> for PlayerCommand {
    async fn handle(&self, server: Server, event: EventRef<'_, PlayerCommandPreprocessEvent>) {
        let Ok(e) = event.get() else { return };
        let uuid = api::uuid_of(&e.player);
        // Cancelled commands are not run and not written to the server log;
        // with the state not loaded or taken, a command with a password must
        // not get there either. A player PumboAuth never saw join (one who got
        // in while it was loading) joins again.
        let r = state::with(|rt| (rt.auth.knows(&uuid), rt.auth.command(&uuid, &e.command, now_ms())));
        let Some((true, (cancel, fx))) = r else {
            let _ = event.update(|e| e.cancelled = true);
            if r.is_some() {
                api::kick(&e.player, &state::busy().join).await;
            }
            return;
        };
        if cancel {
            let _ = event.update(|e| e.cancelled = true);
        }
        apply(&server, Some(&e.player), fx).await;
    }
}

pub struct Damage;

impl EventHandler<EntityDamageEvent> for Damage {
    async fn handle(&self, _server: Server, event: EventRef<'_, EntityDamageEvent>) {
        let Ok(e) = event.get() else { return };
        // Only players this plugin holds right now, matched by the entity id of
        // their current connection.
        // With the state taken the damage is cancelled, as for a held player.
        let held = state::with(|rt| rt.entities.get(&e.entity_id).is_some_and(|u| rt.auth.is_held(u))).unwrap_or(true);
        if held {
            let _ = event.update(|e| e.cancelled = true);
        }
    }
}

/// Whether an action of the player is cancelled: they are held, or the state
/// is taken (then nobody is checked, so nobody acts).
fn held(player: &Player) -> bool {
    let uuid = api::uuid_of(player);
    state::with(|rt| rt.auth.is_held(&uuid)).unwrap_or(true)
}

/// Handlers that cancel an action of a held player.
macro_rules! block_held {
    ($($name:ident: $event:ty),* $(,)?) => {$(
        pub struct $name;

        impl EventHandler<$event> for $name {
            async fn handle(&self, _server: Server, event: EventRef<'_, $event>) {
                if event.get().is_ok_and(|e| held(&e.player)) {
                    let _ = event.update(|e| e.cancelled = true);
                }
            }
        }
    )*};
}

block_held!(
    Interact: PlayerInteractEvent,
    InteractEntity: PlayerInteractEntityEvent,
    Place: BlockPlaceEvent,
    Drop: PlayerDropItemEvent,
    Click: InventoryClickEvent,
    Creative: InventoryCreativeEvent,
    HeldSlot: PlayerItemHeldEvent,
    Consume: PlayerItemConsumeEvent,
    SwapHands: PlayerSwapHandsEvent,
);

pub struct Break;

impl EventHandler<BlockBreakEvent> for Break {
    async fn handle(&self, _server: Server, event: EventRef<'_, BlockBreakEvent>) {
        if event.get().is_ok_and(|e| e.player.as_ref().is_some_and(held)) {
            let _ = event.update(|e| e.cancelled = true);
        }
    }
}
