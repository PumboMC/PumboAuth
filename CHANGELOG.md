# Changelog

All notable changes to PumboAuth, one section per release. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

## [Unreleased]

## [1.0.0] - 2026-12-17

### Security

- A player at the login prompt can no longer run `/pumboauth` commands, and on Pumpkin has no operator rights until the login.
- Reloading PumboAuth on Pumpkin no longer lets in players who had not logged in: they are held again.
- Too many wrong passwords lock an account's password, not the player: a session, premium and the owner's last address still get in.
- Players who come from `127.0.0.1` (a proxy or tunnel that hides addresses) get no sessions and no limits per address; the log says so once.
- A `config.yml` that does not load keeps the last one that did; without one, nobody can log in until it is fixed.
- Accounts with two-factor login keep asking for the code when `two-factor.enabled` is off.
- On Pumpkin, players who join while PumboAuth loads are checked like everyone else.

### Added

- `/auth info <player>`: premium or password, two-factor login, the last login and address, wrong passwords.
- On Pumpkin each player gets the messages in the language of their game (`per-player-language`).
- On PumboProx premium accounts always log in with Mojang, and a password account played offline stays offline when its name becomes a Mojang name.
- `commands.aliases` in the config: the short commands for `/pumboauth` (default `[auth, pa]`), on Pumpkin and on PumboProx; the old `commands.admin-aliases` on Pumpkin still works.
- `colors` in the config: PumboAuth's colours in chat.

### Changed

- The short command is now `/auth`; `/pa` still works.
- Runs on Pumpkin 0.3.0 (Minecraft 26.4).
- Release files are named after where they load: `PumboAuth-v<version>-for-Pumpkin-0.3.0.wasm` and `PumboAuth-v<version>-for-PumboProx.wasm`.
- New chat look in PumboAuth's own colours, the one every Pumbo plugin has: the help is one panel with the commands under `/auth`, every line of a panel starts with the `[PA]` tag, as in PumboPerms, and a reply of one line starts with a dot, like a message to a player; a long line goes on under its text.
- `<player>` instead of `<nick>` in usage lines and the help.
- A player logging in sees short lines that start with a dot in PumboAuth's colour (or the server's own `prefix`, empty by default); a command in a line is typed into the chat box with a click. Titles are in PumboAuth's colour.
- Turning on two-factor login shows a panel with numbered steps; the key, the setup link and each recovery code copy themselves with a click.
- `/auth stats` is a panel of eight fields with a dot for the database; the question before premium login is a panel whose confirm line types the command.
- The "busy" texts come from the message files (`plugin-busy`, `plugin-busy-join`) on both hosts, and `/login` from the console answers the same on Pumpkin and on the proxy.
- Switches in `config.yml` written as `yes`, `no`, `on` or `off` are read as true or false.
- A password with a space is refused with a message instead of using its first word; a code from the app may be typed with a space.
- At most 8 password commands per player and minute.
- On PumboProx `/premium <password>` from an offline game asks to join again with the official launcher within 10 minutes.
- Expired sessions and counters are removed every hour.

### Fixed

- The import keeps argon2 hashes with commas, refuses cut hashes and hashes that would take minutes to check, and counts every line it skips.
- Accounts made by an admin or an import take the letter case of their first login.
- On PumboProx a name waiting at the login prompt no longer locks its owner out.
- Changing the game's language during the login no longer restarts the time and the attempts.
- Premium and session logins keep the last login and address.
- `/auth forcelogin` on PumboProx tells the other plugins about the login.
- Limits with a window of 0 hours and sessions without a time are corrected with a warning instead of turning a limit off.
- Messages to players fit one line of the chat.

## [0.1.3-beta] - 2026-10-30

### Added

- Own file for Pumpkin 0.2.0 on GitHub: `PumboAuth-Pumpkin-0.2.0-0.1.3-beta.wasm`.
- On Pumpkin, `config.yml` and `lang/<code>.yml` files you never edited get new options and texts with an update. An edited file stays, and the log names what it lacks.

### Changed

- The 26.3 file (the one on the Pumpkin market) is built for Pumpkin 0.2.1 and no longer loads on 0.2.0.
- The database cache takes up to 16 MiB instead of 1 GiB.

### Fixed

- The first start after a crash opens the database faster.

## [0.1.2-beta] - 2026-10-09

No changes in PumboAuth; released with PumboPerms 0.1.2-beta.

## [0.1.1-beta] - 2026-10-09

### Fixed

- Help pages: the page number works again (`/pa help 2`, the ▶ arrow).

## [0.1.0-beta.1] - 2026-10-09

First public beta.

[Unreleased]: https://github.com/PumboMC/PumboAuth/compare/v1.0.0...HEAD
[1.0.0]: https://github.com/PumboMC/PumboAuth/compare/v0.1.3-beta...v1.0.0
[0.1.3-beta]: https://github.com/PumboMC/PumboAuth/compare/v0.1.2-beta...v0.1.3-beta
[0.1.2-beta]: https://github.com/PumboMC/PumboAuth/compare/v0.1.1-beta...v0.1.2-beta
[0.1.1-beta]: https://github.com/PumboMC/PumboAuth/compare/v0.1.0-beta.1...v0.1.1-beta
[0.1.0-beta.1]: https://github.com/PumboMC/PumboAuth/releases/tag/v0.1.0-beta.1
