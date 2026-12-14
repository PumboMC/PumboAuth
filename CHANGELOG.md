# Changelog

All notable changes to PumboAuth, one section per release. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

## [Unreleased]

### Added

- `commands.aliases` in the config: the short commands for `/pumboauth` (default `[pa, auth]`), on Pumpkin and on PumboProx; the old `commands.admin-aliases` on Pumpkin still works.
- `colors` in the config: PumboAuth's colours in chat.

### Changed

- Runs on Pumpkin 0.3.0 (Minecraft 26.4); builds for older Pumpkin stay on the previous release.
- New chat look in PumboAuth's own colours, the one every Pumbo plugin has: the help is one panel with the commands under `/pa`, a panel has the `[PA]` tag on its top and bottom bars, and a reply of one line starts with a dot, like a message to a player; a long line goes on under its text.
- `<player>` instead of `<nick>` in usage lines and the help.
- A player logging in sees short lines that start with a dot in PumboAuth's colour (or the server's own `prefix`, empty by default); a command in a line is typed into the chat box with a click. Titles are in PumboAuth's colour.
- Turning on two-factor login shows a panel with numbered steps; the key, the setup link and each recovery code copy themselves with a click.
- `/pa stats` is a panel of eight fields with a dot for the database; the question before premium login is a panel whose confirm line types the command.
- The "busy" texts come from the message files (`plugin-busy`, `plugin-busy-join`) on both hosts, and `/login` from the console answers the same on Pumpkin and on the proxy.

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

[0.1.3-beta]: https://github.com/PumboMC/PumboAuth/compare/v0.1.2-beta...v0.1.3-beta
[0.1.2-beta]: https://github.com/PumboMC/PumboAuth/compare/v0.1.1-beta...v0.1.2-beta
[0.1.1-beta]: https://github.com/PumboMC/PumboAuth/compare/v0.1.0-beta.1...v0.1.1-beta
[0.1.0-beta.1]: https://github.com/PumboMC/PumboAuth/releases/tag/v0.1.0-beta.1
