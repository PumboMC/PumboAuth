# Features

PumboAuth asks players without a Mojang account to register and log in with a password. Premium players, and players who come back within their session, log in by themselves. On PumboProx one account works on every server of the network, and the login happens before any server sees the player.

| | Feature | |
| --- | --- | --- |
| 📝 | **Register** | `/register <password> <password>` creates an account. Common passwords and the nickname as a password are refused. |
| 🔑 | **Login** | `/login <password>`. A wrong password shows the attempts left. After 3 wrong ones the player is disconnected. |
| ⚡ | **Auto-login** | Premium players (with PumboProx, or behind a proxy that checks Mojang accounts) and players with a session go straight in, without a prompt. |
| 👑 | **Premium** | Mojang accounts need no password. A password account can switch to premium with `/premium <password>`. On PumboProx a premium account always logs in with Mojang, and a password account played offline keeps its name when the name becomes a Mojang name. |
| 🕒 | **Sessions** | A player who comes back from the same address within 60 minutes skips the password. `/logout` ends the session. |
| 📱 | **Two-factor login** | TOTP codes from any authenticator app, with recovery codes. |
| 🔒 | **Argon2id** | Passwords are stored as argon2id hashes. Imported hashes are replaced at the next login. |
| 🚫 | **Lockouts** | Too many wrong passwords block the address, and lock the account's password for other addresses. The owner still gets in by session, premium or from their last address. |
| 🏷️ | **Nickname protection** | Length, allowed characters, blocked names and letter case. Offline players cannot take the nickname of a premium account. |
| ⏳ | **Countdown** | A boss bar shows the time left to log in (60 seconds by default). |
| 🧊 | **Held until the login** | On Pumpkin the player waits at their own place: dark screen, no moving away, no actions, no damage, no operator rights. On PumboProx they wait in an empty world before any server. |
| 🙈 | **Passwords stay private** | Password commands never reach the server log. On PumboProx they never reach a server at all. |
| 🔎 | **Account lookup** | `/auth info <player>`: premium or password, two-factor login, the last login and address, wrong passwords. |
| 📥 | **Import** | `/auth import authme <file>` takes over accounts from a CSV export of another login plugin (bcrypt and `$SHA$` hashes). |
| 🌍 | **Multilingual** | English and Polish built in, any other language from `lang/<code>.yml`. Each player gets the language of their game. |

## Works with other Pumbo plugins

PumboAuth works on its own. When it finds other Pumbo plugins, it works with them:

| Plugin | Together |
| --- | --- |
| 🛡️ [PumboFilter](https://github.com/PumboMC/PumboFilter) | The player passes the bot check first, then logs in, on the same connection. |
| 🚫 [PumboBans](https://github.com/PumboMC/PumboBans) | Banned players are refused before PumboAuth asks them anything. On PumboProx a ban also ends the player's sessions. |
| 🌐 [PumboProx](https://github.com/PumboMC/PumboProx) | One login for the whole network. Other proxy plugins get the placeholders `%pumboauth_logged_in%`, `%pumboauth_premium%` and `%pumboauth_registered%`. |
