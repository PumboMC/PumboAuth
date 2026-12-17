Accounts and login for Pumpkin servers in offline mode. New players register with `/register`, returning ones log in with `/login`. Until then they wait where they are on a dark screen, unable to walk away, act or be hurt, without operator rights.

![Two-factor login and the admin commands: setting it up, the recovery codes, logging in with a code, /auth info, help, stats and version](assets/market/overview.webp)

## Features

- **Register and login.** Common passwords and the nickname as a password are refused. After 3 wrong passwords the player is disconnected.
- **Sessions.** A player who comes back from the same address within 60 minutes skips the password.
- **Two-factor login.** TOTP codes from any authenticator app, with recovery codes.
- **Safe passwords.** Stored as argon2id and never written to the server log.
- **Lockouts.** Too many wrong passwords block the address, and lock the account's password for other addresses. The owner still gets in. New accounts per address are limited.
- **Nickname protection.** Length, allowed characters, blocked names and letter case.
- **Countdown.** A boss bar shows the time left to log in.
- **Account lookup.** `/auth info <player>` shows what stops a player from logging in.
- **Import.** Takes over accounts from a CSV export of another login plugin.
- **Languages.** English and Polish built in, any other from `lang/<code>.yml`. Each player gets the language of their game.

## How it looks

### A new player joins

The title shows the command to type and the boss bar counts the seconds left.

![A new player sees Welcome and /register](assets/market/register.webp)

### A player comes back

Chat tells the player how many attempts are left after a wrong password. The third one disconnects them.

![A returning player sees Welcome back, /login and a wrong password](assets/market/login.webp)

### Sessions

A player who comes back from the same address within 60 minutes is logged in without the password. `/logout` ends the session.

![/register, a return within the hour and /logout in chat](assets/market/sessions.webp)

### Two-factor login

`/2fa enable <password>` shows a key for any authenticator app. A click copies the key or the setup link.

![/2fa enable: the key and the setup link](assets/market/2fa-enable.webp)

`/2fa confirm <code>` turns it on and gives 8 recovery codes. Each works once in place of a code from the app.

![/2fa confirm: two-factor login is on, with the recovery codes](assets/market/2fa-confirm.webp)

From then on the password comes first, then the code.

![Logging in with two-factor login on](assets/market/2fa-login.webp)

The whole login in the game: a wrong password, the code from the app, in.

![Logging in with two-factor login in the game](assets/market/2fa-film.webp)

### For admins

`/auth info <player>` shows how an account logs in, its last login and address, and the wrong passwords, so you see what stops a player from getting in.

![/auth info Steve](assets/market/info.webp)

`/auth stats` counts the accounts, the logins and the players who are logging in now.

![/auth stats](assets/market/stats.webp)

## Commands

Players use `/register`, `/login`, `/2fa`, `/changepassword`, `/logout`, `/unregister` and `/premium`. `/auth help` lists the admin commands you may use; click one to type it. `/auth` is short for `/pumboauth`, and `/pa` works too. Admin permissions are named `pumboauth:<command>` and default to operators. The [command list](https://github.com/PumboMC/PumboAuth/blob/main/docs/commands.md) has every argument and permission.

![/auth help: the admin commands](assets/market/help.webp)

## Installation

Drop the file into `plugins/` and start the server. PumboAuth creates its config in `plugins/data/pumboauth/`.

Pumpkin asks in the console whether the plugin may read and write its data folder. A hosting panel has no console to answer in, so there the plugin does not load until you add this to `pumpkin.toml`:

```toml
[plugins.overrides.pumboauth]
allowed_permissions = ["fs.read.data", "fs.write.data"]
```

## Pumpkin versions

PumboAuth runs on Pumpkin 0.3.0+26.4-26.70 (Minecraft 26.4).

On GitHub the file is `PumboAuth-v<version>-for-Pumpkin-0.3.0.wasm`, in the [latest release](https://github.com/PumboMC/PumboAuth/releases/latest).

## Premium players

On a plain offline-mode server everyone logs in with a password, because the server can't tell premium players apart. Premium players skip the password behind PumboProx, or behind another proxy that checks Mojang accounts and forwards them with a shared secret.

## Running a network?

PumboAuth also runs on [PumboProx](https://github.com/PumboMC/PumboProx): one account for every server, login before any server sees the player, and premium players join without a password.

## Project Pages

- [Screenshots](https://github.com/PumboMC/PumboAuth/blob/main/docs/screenshots.md)
- [Features](https://github.com/PumboMC/PumboAuth/blob/main/docs/features.md)
- [Installation](https://github.com/PumboMC/PumboAuth/blob/main/docs/installation.md)
- [Configuration](https://github.com/PumboMC/PumboAuth/blob/main/docs/configuration.md)
- [Commands](https://github.com/PumboMC/PumboAuth/blob/main/docs/commands.md)
- [How it works](https://github.com/PumboMC/PumboAuth/blob/main/docs/how-it-works.md)
- [Changelog](https://github.com/PumboMC/PumboAuth/blob/main/CHANGELOG.md)
- [Bug reports](https://github.com/PumboMC/PumboAuth/issues)

## License

PumboAuth is licensed under the GNU General Public License v3.0. It is not affiliated with Mojang, Microsoft or the Pumpkin project.
