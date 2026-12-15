//! The plugin state, reachable from every handler.
//!
//! It lives in `static`s, not in `thread_local!`: on wasm32-wasip3 every call
//! into the plugin (an event, a task, a command) runs as a task of its own
//! with fresh thread-locals, so what `on_load` put into a thread-local is gone
//! in the next call.
//!
//! A handler takes what it needs from the host first, decides inside [`with`]
//! and calls the host only after the state is released. [`with`] takes a plain
//! closure, so no lock lives across an `.await`: while a handler waits for the
//! host, the server can run another handler of this plugin (an event that the
//! call caused, an `ipc` message), and that one finds the state free. The
//! state can change during such a wait, so a handler that awaits between two
//! [`with`] calls decides again from what it finds the second time.
//!
//! The locks are only tried, never waited for: waiting would stop the whole
//! plugin. A call that finds the state taken (another handler waits for the
//! disk inside [`with`]) gets `None` and answers as when the plugin is busy.

use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex};

use pumbo_auth_core::flow::Auth;
use pumbo_auth_core::look::Busy;

use super::api::{BossBar, PermissionLevel};

pub struct Rt {
    pub dir: String,
    pub auth: Auth,
    /// Entity id -> UUID of online players (damage events only name the entity).
    pub entities: HashMap<i32, String>,
}

static RT: Mutex<Option<Rt>> = Mutex::new(None);
/// The busy texts from the message file, outside the state.
static BUSY: Mutex<Option<Busy>> = Mutex::new(None);
/// Countdown bars by UUID. Kept apart from the state: creating and showing
/// them are host calls. Shared handles, so a bar call is awaited with the map
/// released.
static BARS: Mutex<BTreeMap<String, Arc<BossBar>>> = Mutex::new(BTreeMap::new());
/// The permission level of each held player from before the hold: held players
/// have level 0, so an operator's name gives no operator packets (game mode,
/// game rules) before the login.
static LEVELS: Mutex<BTreeMap<String, PermissionLevel>> = Mutex::new(BTreeMap::new());

/// Keeps the busy texts of the current messages (at load and reload).
pub fn set_busy(busy: Busy) {
    if let Ok(mut b) = BUSY.try_lock() {
        *b = Some(busy);
    }
}

/// The busy texts; the built-in ones before the files are read.
pub fn busy() -> Busy {
    BUSY.try_lock().ok().and_then(|b| b.clone()).unwrap_or_default()
}

pub fn install(rt: Rt) {
    if let Ok(mut g) = RT.try_lock() {
        *g = Some(rt);
    }
}

/// Drops the state (closes the database, so a reloaded plugin can open it).
pub fn uninstall() {
    if let Ok(mut g) = RT.try_lock() {
        *g = None;
    }
}

/// Runs `f` on the state; `None` when it is not loaded or taken.
pub fn with<R>(f: impl FnOnce(&mut Rt) -> R) -> Option<R> {
    RT.try_lock().ok().and_then(|mut g| g.as_mut().map(f))
}

pub fn with_bars<R>(f: impl FnOnce(&mut BTreeMap<String, Arc<BossBar>>) -> R) -> Option<R> {
    BARS.try_lock().ok().map(|mut g| f(&mut g))
}

pub fn with_levels<R>(f: impl FnOnce(&mut BTreeMap<String, PermissionLevel>) -> R) -> Option<R> {
    LEVELS.try_lock().ok().map(|mut g| f(&mut g))
}
