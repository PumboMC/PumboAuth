# Commands and permissions

Player commands, for everyone:

| Command | Aliases | What it does |
| --- | --- | --- |
| `/register <password> <password>` | `/reg` | Create an account |
| `/login <password> [code]` | `/l`, `/log` | Log in |
| `/2fa <code>` | `/totp` | The second step of the login |
| `/2fa enable <password>`, `confirm <code>`, `disable <code>` | | Turn two-factor login on or off |
| `/changepassword <old> <new>` | `/changepass`, `/cp` | Change the password |
| `/unregister <password>` | `/unreg` | Remove the account |
| `/logout` | `/destroysession` | End the session |
| `/premium <password>`, then `/premium confirm` | `/license` | Switch the account to premium login (join with the official launcher first) |

A password has no spaces. A code from the app may be typed with one (`123 456`), and a recovery code works wherever a code does.

Admin commands, `/pumboauth <command>` or the short `/auth <command>` (`/pa` works too):

| Command | What it does |
| --- | --- |
| `stats` | Players logging in, accounts, logins |
| `info <player>` | The account: premium or password, two-factor login, where the player is now, the last login and address, wrong passwords |
| `forceregister <player> <password>` | Create an account |
| `forcechangepassword <player> <password>` | Set a password (also turns a premium account back into a normal one) |
| `unregister <player>` | Remove an account; a player online is disconnected |
| `forcelogin <player>` | Log in a player who is at the prompt |
| `forcepremium <player>` / `forceoffline <player>` | Switch an account to premium or back to a password |
| `reset2fa <player>` | Turn off two-factor login |
| `unblock <ip\|player>` | Clear failed logins of an address or an account |
| `logout <player>` | End the sessions of an account |
| `import authme <file>` | Import accounts from a CSV file (`nickname,hash`) in the data folder |
| `reload` / `version` | Reload the config and messages, show the version |

`/auth` alone shows the help with the commands you may use. A player who has not logged in cannot run admin commands, whatever their name.

## Permissions

| Build | Admin commands | Player commands |
| --- | --- | --- |
| Pumpkin | `pumboauth:<command>`, operators of level 3 by default; `pumboauth:command` to see `/pumboauth` | `pumboauth:player`, everyone |
| PumboProx | `pumbo.auth.<command>`; the proxy console may use them all | everyone |

On Pumpkin `/auth` and `/pa` come from `commands.aliases` in `config.yml`. On PumboProx the admin commands also work as `/pumbo auth <command>` and from the proxy console.
