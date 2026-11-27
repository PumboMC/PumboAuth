Accounts and login for Pumpkin servers in offline mode. New players register with `/register`, returning ones log in with `/login`. Until then they wait at their spawn on a dark screen, hidden from others, unable to move or be hurt.

> **Beta.** Try PumboAuth on a test server before you put players on it.

## Features

- **Register and login.** Common passwords and the nickname as a password are refused. After 3 wrong passwords the player is disconnected.
- **Sessions.** A player who comes back from the same address within 60 minutes skips the password.
- **Two-factor login.** TOTP codes from any authenticator app, with recovery codes.
- **Safe passwords.** Stored as argon2id and never written to the server log.
- **Lockouts.** Too many wrong passwords block the address and the account for a few hours. New accounts per address are limited.
- **Nickname protection.** Length, allowed characters, blocked names and letter case.
- **Countdown.** A boss bar shows the time left to log in.
- **AuthMe import.** Takes over accounts from an AuthMe CSV export.
- **Languages.** English and Polish built in, any other from `lang/<code>.yml`.

## How it looks

### A new player joins

The title shows the command to type and the boss bar counts the seconds left.

![A new player sees Welcome and /register](assets/market/register.png)

### A player comes back

Chat tells the player how many attempts are left after a wrong password.

![A returning player sees Welcome back and /login](assets/market/login.png)

### Sessions

`/logout` ends the session, so the next login asks for the password again.

![/register, /logout and /login in chat](assets/market/account.png)

### Numbers for admins

`/pa stats` counts the accounts, the logins and the players who are logging in now.

![/pa stats](assets/market/stats.png)

## Commands

Players use `/register`, `/login`, `/2fa`, `/changepassword`, `/logout`, `/unregister` and `/premium`. `/pa help` lists the admin commands you may use; click one to type it. `/pa` is short for `/pumboauth`. Admin permissions are named `pumboauth:<command>` and default to operators. The [command list](https://github.com/PumboMC/PumboAuth/blob/main/docs/commands.md) has every argument and permission.

![/pa help: the admin commands](assets/market/help.png)

## Installation

Drop the file into `plugins/` and start the server. PumboAuth creates its config in `plugins/data/pumboauth/`.

## Pumpkin versions

Each Pumpkin release loads only its own file:

- Pumpkin 0.2.1+26.3-26.51 and 0.2.2+26.3-26.60: the file here, or `PumboAuth-Pumpkin-26.3-<version>.wasm` from GitHub
- Pumpkin 0.2.0+26.3-26.51: `PumboAuth-Pumpkin-0.2.0-<version>.wasm` from GitHub
- Pumpkin 0.1.0-dev+26.2-26.45: `PumboAuth-Pumpkin-26.2-<version>.wasm` from GitHub

The GitHub files are in the [latest release](https://github.com/PumboMC/PumboAuth/releases/latest).

## Premium players

On a plain offline-mode server everyone logs in with a password, because the server can't tell premium players apart. Premium players skip the password behind PumboProx, or behind another proxy that checks Mojang accounts and forwards them with a shared secret.

## Running a network?

PumboAuth also runs on [PumboProx](https://github.com/PumboMC/PumboProx): one account for every server, login before any server sees the player, and premium players join without a password.

## Project Pages

- [Features](https://github.com/PumboMC/PumboAuth/blob/main/docs/features.md)
- [Installation](https://github.com/PumboMC/PumboAuth/blob/main/docs/installation.md)
- [Configuration](https://github.com/PumboMC/PumboAuth/blob/main/docs/configuration.md)
- [Commands](https://github.com/PumboMC/PumboAuth/blob/main/docs/commands.md)
- [How it works](https://github.com/PumboMC/PumboAuth/blob/main/docs/how-it-works.md)
- [Changelog](https://github.com/PumboMC/PumboAuth/blob/main/CHANGELOG.md)
- [Bug reports](https://github.com/PumboMC/PumboAuth/issues)

## License

PumboAuth is licensed under the GNU General Public License v3.0. It is not affiliated with Mojang, Microsoft or the Pumpkin project.

[![PumboProx: everything you need to run a network on Pumpkin](assets/pumboprox.webp)](https://github.com/PumboMC/PumboProx)
