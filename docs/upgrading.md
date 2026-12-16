# Upgrading from 0.1.x

**Back up first:** `plugins/data/pumboauth/` on Pumpkin, `plugins/data/pumbo-auth/` on PumboProx.

## Pumpkin

- This version runs on **Pumpkin 0.3.0** (Minecraft 26.4). On Pumpkin 0.2.x and 0.1.0-dev keep the files of 0.1.3-beta.
- Replace the old file in `plugins/` with `PumboAuth-v<version>-for-Pumpkin-0.3.0.wasm`. Keep only one PumboAuth file there.
- Keep `[plugins.overrides.pumboauth]` in `pumpkin.toml` (see [Installation](installation.md)).

## PumboProx

- Replace `pumbo-auth.wasm` (or the old release file) with `PumboAuth-v<version>-for-PumboProx.wasm` and run `/prox plugins reload pumbo-auth`, or restart the proxy.

## What carries over

- **Accounts, sessions, two-factor keys and counters** in `auth.redb` stay. Passwords from 0.1.x still work.
- **config.yml:** a file you never edited gets the new options; an edited one keeps working and the log names what it lacks. `commands.admin-aliases` is still read as `commands.aliases`.
- **lang files:** lines you never changed get the new texts; changed lines stay.
- **Permissions** stay. New: `pumboauth:info` (Pumpkin) and `pumbo.auth.info` (PumboProx) for `/auth info`, operators by default.

## What changes for players and admins

- Loading PumboAuth on a running server asks everyone who was not logged in to log in again; premium players and players with a session go through.
- Too many wrong passwords lock an account's password, not the player: the owner still gets in by session, premium or from their last address.
- Players who come from `127.0.0.1` get no sessions and no limits per address; behind a proxy, use modern forwarding.
- A config.yml that does not load keeps the last one that did (`config.last-good.yml`); without one nobody can log in until it is fixed.
- Going back to 0.1.3-beta works with the same data. From now on a PumboAuth that finds data of a newer one leaves it alone and lets nobody log in until it is updated.
