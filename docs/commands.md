# Commands and permissions

Player commands, for everyone:

| Command | Aliases | What it does |
| --- | --- | --- |
| `/register <password> <password>` | `/reg` | Create an account |
| `/login <password> [code]` | `/l`, `/log` | Log in |
| `/2fa <code>` | `/totp` | The second step of the login |
| `/2fa enable\|confirm\|disable` | | Turn two-factor login on or off |
| `/changepassword <old> <new>` | `/changepass`, `/cp` | Change the password |
| `/unregister <password>` | `/unreg` | Remove the account |
| `/logout` | `/destroysession` | End the session |
| `/premium <password>` | `/license` | Switch the account to premium login |

Admin commands, `/pumboauth <command>` or the short `/pa <command>` and `/auth <command>`, permission `pumbo.auth.<command>`:

| Command | What it does |
| --- | --- |
| `stats` | Players logging in, accounts, logins |
| `forceregister <player> <password>` | Create an account |
| `forcechangepassword <player> <password>` | Set a password |
| `unregister <player>` | Remove an account |
| `forcelogin <player>` | Log in a player who is at the prompt |
| `forcepremium <player>` / `forceoffline <player>` | Switch an account to premium or back to a password |
| `reset2fa <player>` | Turn off two-factor login |
| `unblock <ip\|player>` | Clear failed logins |
| `logout <player>` | End the sessions of an account |
| `import authme <file>` | Import accounts from an AuthMe CSV export |
| `reload` / `version` | Reload the config, show the version |

`/pa` and `/auth` are short for `/pumboauth`, on PumboProx and on Pumpkin (`commands.aliases` in `config.yml`; the old `commands.admin-aliases` still works). On PumboProx the admin commands also work from the proxy console. On Pumpkin the permissions are named `pumboauth:<command>` and default to operators.
