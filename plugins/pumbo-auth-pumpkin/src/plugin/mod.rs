//! The WebAssembly plugin: loading, registration with Pumpkin, other plugins.

mod api;
mod commands;
mod effects;
mod events;
mod state;

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};

use pumbo_auth_core::commands::{reloaded, tree};
use pumbo_auth_core::flow::{Auth, JoinInfo, PLAYER_COMMANDS};
use pumbo_common::clock::now_ms;
use pumbo_common::config::{self, Warning};
use pumbo_common::gate::{self, Hold};
use pumbo_common::lang::Lang;
use pumbo_common::rich::Text;
use pumbo_common::store::Store;
use pumbo_common::style;
use pumbo_common::text::Args;

use api::{
    ArgumentType, Command, CommandNode, Context, EventPriority, Permission, PermissionDefault, PermissionLevel, Plugin,
    PluginMetadata, Server, StringType,
};

use crate::config::{Config, TEMPLATE};
use crate::{BUNDLES, PLUGIN_NAME, pumpkin_node};

/// PumboFilter is asked about waiting players every this many ticks.
const FILTER_POLL_TICKS: u64 = 5;

/// `config.yml` of the data folder, written at the first start and updated
/// while nobody edits it. A file that does not load is replaced by the last one
/// that did (`config.last-good.yml`); without one the error comes back and
/// logins stay closed, since the defaults may allow what the admin turned off.
fn load_config(dir: &str) -> (Config, Vec<Warning>, Option<String>) {
    let (_, written) = config::read_or_create(&format!("{dir}/config.yml"), TEMPLATE);
    let (cfg, mut warnings, error) = match config::load_with_last_good::<Config>(dir, dir) {
        Ok((cfg, w)) => (cfg, w, None),
        Err(e) => (Config::default(), Vec::new(), Some(e)),
    };
    warnings.extend(written);
    warnings.extend(config::old_files(dir));
    (cfg, warnings, error)
}

fn load_lang(dir: &str, code: &str) -> (Lang, Vec<Warning>) {
    let template = Lang::template(&BUNDLES, code);
    let (text, warning) = config::read_or_create(&format!("{dir}/lang/{code}.yml"), &template);
    let (lang, warnings) = Lang::load(&BUNDLES, code, Some(&text));
    let mut warnings: Vec<Warning> =
        warnings.into_iter().map(|w| Warning { message: format!("lang/{code}.yml: {}", w.message), ..w }).collect();
    warnings.extend(warning);
    (lang, warnings)
}

/// The other languages for players whose game uses one of them: the built-in
/// ones and every `lang/<code>.yml`, each with its file over the built-in texts.
fn load_others(dir: &str, cfg: &Config) -> (Vec<Lang>, Vec<Warning>) {
    let mut warnings = Vec::new();
    if !cfg.per_player_language {
        return (Vec::new(), warnings);
    }
    let mut codes: Vec<String> = Lang::builtin_codes(&BUNDLES).iter().map(|c| (*c).to_string()).collect();
    if let Ok(entries) = std::fs::read_dir(format!("{dir}/lang")) {
        for e in entries.flatten() {
            if let Some(code) = e.file_name().to_string_lossy().strip_suffix(".yml") {
                codes.push(code.to_string());
            }
        }
    }
    codes.retain(|c| *c != cfg.language);
    codes.sort();
    codes.dedup();
    let others = codes
        .iter()
        .map(|code| {
            let user = std::fs::read_to_string(format!("{dir}/lang/{code}.yml")).ok();
            let (lang, w) = Lang::load(&BUNDLES, code, user.as_deref());
            warnings.extend(w.into_iter().map(|w| Warning { message: format!("lang/{code}.yml: {}", w.message), ..w }));
            lang
        })
        .collect();
    (others, warnings)
}

/// `/pumboauth reload`: config and messages (the database stays; `commands`
/// changes after a restart).
fn reload(rt: &mut state::Rt) -> Text {
    let (cfg, mut warnings, error) = load_config(&rt.dir);
    if let Some(e) = error {
        api::warn(&format!("PumboAuth: reload refused, the current settings stay: {e}"));
        return style::error(&rt.auth.lang, "command-reload-failed", &Args::new().arg(style::value(&e)));
    }
    let (lang, more) = load_lang(&rt.dir, &cfg.language);
    warnings.extend(more);
    let (others, more) = load_others(&rt.dir, &cfg);
    warnings.extend(more);
    if let Some(w) = warnings.iter().find(|w| w.fatal) {
        api::warn(&format!("PumboAuth: reload refused, the current settings stay: {w}"));
        return style::error(&rt.auth.lang, "command-reload-failed", &Args::new().arg(style::value(&w.message)));
    }
    if cfg.admin_names() != rt.auth.admin_names {
        warnings.push(Warning::new(Some("commands.aliases"), "commands.aliases changes after a restart"));
    }
    for w in &warnings {
        api::warn(&format!("PumboAuth: config: {w}"));
    }
    rt.auth.look = crate::look(&cfg.colors, rt.auth.admin_names.get(1..).unwrap_or_default());
    rt.auth.reload(cfg.settings(), lang);
    rt.auth.set_others(others);
    rt.auth.config_error = None;
    state::set_busy(pumbo_auth_core::look::Busy::new(&rt.auth.look, &rt.auth.lang));
    reloaded(&rt.auth, warnings.len())
}

/// Runs of the timer task (a `static`: thread-locals do not outlive a call).
static TICKS: AtomicU64 = AtomicU64::new(0);

pub struct PumboAuth;

impl Plugin for PumboAuth {
    fn new() -> Self {
        PumboAuth
    }

    fn metadata(&self) -> PluginMetadata {
        PluginMetadata {
            name: PLUGIN_NAME.into(),
            version: env!("CARGO_PKG_VERSION").into(),
            authors: vec!["Qhash".into()],
            description: "Accounts: register, log in, premium, two-factor login, sessions".into(),
            dependencies: vec![],
            permissions: vec![api::permissions::FS_READ_DATA.into(), api::permissions::FS_WRITE_DATA.into()],
        }
    }

    async fn on_load(&self, context: Context) -> Result<(), String> {
        // A panic stops the plugin for good and Pumpkin then lets everyone in:
        // at least the log says where.
        pumbo_common::panic::install(|m| api::error(&format!("PumboAuth: {m}")));
        let dir = context.get_data_folder();
        let _ = std::fs::create_dir_all(format!("{dir}/lang"));
        let (cfg, mut warnings, error) = load_config(&dir);
        let (lang, more) = load_lang(&dir, &cfg.language);
        warnings.extend(more);
        let (others, more) = load_others(&dir, &cfg);
        warnings.extend(more);
        for w in &warnings {
            api::warn(&format!("PumboAuth: config: {w}"));
        }
        let (aliases, more) = cfg.aliases();
        for w in &more {
            api::warn(&format!("PumboAuth: config: {w}"));
        }
        let store = Store::open(format!("{dir}/auth.redb"));
        let mut auth = Auth::new(cfg.settings(), lang, store);
        auth.set_others(others);
        auth.look = crate::look(&cfg.colors, &aliases);
        if let Some(why) = &auth.store_error {
            api::error(&format!("PumboAuth: the database is not available, nobody can log in: {why}"));
        }
        if let Some(why) = &error {
            api::error(&format!("PumboAuth: nobody can log in until config.yml loads: {why}"));
        }
        auth.config_error = error;
        let admin_names: Vec<String> = std::iter::once(crate::PLUGIN_NAME.to_string()).chain(aliases).collect();
        auth.admin_names = admin_names.clone();

        // Players already online (a reload of the plugin): who was logged in
        // stays logged in, the others join again and are held (the unload
        // could only release them).
        let server = context.get_server();
        let mut entities = HashMap::new();
        let mut online = Vec::new();
        for p in server.get_all_players() {
            let uuid = api::uuid_of(&p);
            entities.insert(api::entity_id(&p), uuid.clone());
            online.push(JoinInfo {
                authenticated: pumbo_common::id::is_authenticated_profile(&uuid, events::signed_skin(&p)),
                uuid,
                name: p.get_name(),
                ip: pumbo_common::id::strip_port(&p.get_ip()),
                locale: Some(p.get_locale()),
            });
        }
        state::set_busy(pumbo_auth_core::look::Busy::new(&auth.look, &auth.lang));
        state::install(state::Rt { dir, auth, entities });

        // The events before anything is awaited: a player who joins while the
        // rest of the load waits is seen like any other.
        context.register_event_handler::<api::AsyncPlayerPreLoginEvent, _>(
            events::PreLogin,
            EventPriority::Highest,
            true,
        );
        context.register_event_handler::<api::PlayerJoinEvent, _>(events::Join, EventPriority::Highest, true);
        context.register_event_handler::<api::PlayerLeaveEvent, _>(events::Leave, EventPriority::Highest, true);
        context.register_event_handler::<api::PlayerMoveEvent, _>(events::Move, EventPriority::Normal, false);
        context.register_event_handler::<api::PlayerLocaleChangeEvent, _>(events::Locale, EventPriority::Normal, false);
        context.register_event_handler::<api::PlayerChatEvent, _>(events::Chat, EventPriority::Highest, true);
        context.register_event_handler::<api::PlayerCommandPreprocessEvent, _>(
            events::PlayerCommand,
            EventPriority::Highest,
            true,
        );
        context.register_event_handler::<api::EntityDamageEvent, _>(events::Damage, EventPriority::Highest, true);
        context.register_event_handler::<api::PlayerInteractEvent, _>(events::Interact, EventPriority::Highest, true);
        context.register_event_handler::<api::PlayerInteractEntityEvent, _>(
            events::InteractEntity,
            EventPriority::Highest,
            true,
        );
        context.register_event_handler::<api::BlockBreakEvent, _>(events::Break, EventPriority::Highest, true);
        context.register_event_handler::<api::BlockPlaceEvent, _>(events::Place, EventPriority::Highest, true);
        context.register_event_handler::<api::PlayerDropItemEvent, _>(events::Drop, EventPriority::Highest, true);
        context.register_event_handler::<api::InventoryClickEvent, _>(events::Click, EventPriority::Highest, true);
        context.register_event_handler::<api::InventoryCreativeEvent, _>(
            events::Creative,
            EventPriority::Highest,
            true,
        );
        context.register_event_handler::<api::PlayerItemHeldEvent, _>(events::HeldSlot, EventPriority::Highest, true);
        context.register_event_handler::<api::PlayerItemConsumeEvent, _>(events::Consume, EventPriority::Highest, true);
        context.register_event_handler::<api::PlayerSwapHandsEvent, _>(events::SwapHands, EventPriority::Highest, true);

        let fx = state::with(|rt| rt.auth.loaded(online, now_ms())).unwrap_or_default();
        effects::apply(&server, None, fx).await;

        // A second registration of the same node (after a reload) is an error
        // in Pumpkin; the node is there either way.
        let admin = PermissionDefault::Op(PermissionLevel::Three);
        let mut nodes: Vec<(String, String, PermissionDefault)> = tree()
            .subs()
            .iter()
            .map(|s| (pumpkin_node(&tree().permission(s)), format!("PumboAuth: /pumboauth {}", s.name), admin))
            .collect();
        nodes.push(("pumboauth:command".into(), "PumboAuth: see /pumboauth".into(), admin));
        nodes.push((
            "pumboauth:player".into(),
            "PumboAuth: /login, /register and the other player commands".into(),
            PermissionDefault::Allow,
        ));
        for (node, description, default) in nodes {
            let _ = context.register_permission(&Permission { node, description, default, children: vec![] });
        }

        // Player commands are registered so that clients show and complete them
        // (white, with Tab); a player's command is handled and cancelled in the
        // command event before the server runs or logs it.
        for (name, aliases) in PLAYER_COMMANDS {
            let mut names = vec![(*name).to_string()];
            names.extend(aliases.iter().map(|a| (*a).to_string()));
            let arg = match *name {
                "register" | "changepassword" => "passwords",
                "2fa" | "premium" => "code-or-action",
                _ => "password",
            };
            let cmd = Command::new(&names, "PumboAuth")
                .then(
                    CommandNode::argument(arg, &ArgumentType::String(StringType::Greedy))
                        .execute(commands::PlayersOnly),
                )
                .execute(commands::PlayersOnly);
            context.register_command(cmd, "pumboauth:player".into()).await;
        }
        let admin_cmd = Command::new(&admin_names, "PumboAuth: accounts")
            .then(
                CommandNode::argument("args", &ArgumentType::String(StringType::Greedy))
                    .execute(commands::Admin { with_args: true }),
            )
            .execute(commands::Admin { with_args: false });
        context.register_command(admin_cmd, "pumboauth:command".into()).await;

        // One repeating task for every timer.
        api::scheduler::schedule_repeating_task(1, 1, tick);

        api::info(&format!(
            "PumboAuth {} loaded for {} (commands /{})",
            env!("CARGO_PKG_VERSION"),
            crate::platform(),
            admin_names.join(", /")
        ));
        Ok(())
    }

    async fn on_unload(&self, context: Context) -> Result<(), String> {
        // Pumpkin lets no plugin disconnect players while it is being unloaded:
        // players who have not logged in are released and asked to join again.
        // Then the database is closed.
        let fx = state::with(|rt| rt.auth.unload()).unwrap_or_default();
        let held = fx.iter().filter(|e| matches!(e, pumbo_auth_core::flow::Effect::Unhold(_))).count();
        effects::apply(&context.get_server(), None, fx).await;
        let bars: Vec<_> = state::with_bars(|bars| std::mem::take(bars).into_values().collect()).unwrap_or_default();
        for b in bars {
            b.remove_all().await;
        }
        state::uninstall();
        api::info(&format!("PumboAuth: unloaded, {held} players who had not logged in were released"));
        Ok(())
    }

    // Answered from the state as it is now, with no await: the asking plugin
    // waits for the answer.
    async fn handle_ipc_message(&self, _sender: String, message: Vec<u8>) -> Result<Vec<u8>, String> {
        Ok(gate::answer(&message, "PumboAuth", env!("CARGO_PKG_VERSION"), |uuid| {
            state::with(|rt| rt.auth.holding(uuid)).unwrap_or(Hold::Unknown)
        }))
    }
}

/// The timers, every tick: PumboFilter's answers about waiting players every
/// [`FILTER_POLL_TICKS`], then the core's clock. A player can join, log in or
/// leave while a question to PumboFilter is awaited, so the core takes each
/// answer only for a player who is still waiting.
async fn tick(server: Server) {
    let tick = TICKS.fetch_add(1, Ordering::Relaxed) + 1;
    let now = now_ms();
    if tick.is_multiple_of(FILTER_POLL_TICKS) {
        let waiting = state::with(|rt| rt.auth.waiting()).unwrap_or_default();
        for uuid in waiting {
            let filter = effects::filter_holding(&uuid).await;
            let fx = state::with(|rt| rt.auth.filter_state(&uuid, filter, now)).unwrap_or_default();
            effects::apply(&server, None, fx).await;
        }
    }
    let fx = state::with(|rt| rt.auth.tick(now)).unwrap_or_default();
    effects::apply(&server, None, fx).await;
}

pumpkin_plugin_api::register_plugin!(PumboAuth);
