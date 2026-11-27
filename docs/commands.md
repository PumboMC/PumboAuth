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

Admin commands, `/pumboauth <command>` or the short `/pa <command>`, permission `pumbo.auth.<command>`:

| Command | What it does |
| --- | --- |
| `stats` | Players logging in, accounts, logins |
| `forceregister <nick> <password>` | Create an account |
| `forcechangepassword <nick> <password>` | Set a password |
| `unregister <nick>` | Remove an account |
| `forcelogin <nick>` | Log in a player who is at the prompt |
| `forcepremium <nick>` / `forceoffline <nick>` | Switch an account to premium or back to a password |
| `reset2fa <nick>` | Turn off two-factor login |
| `unblock <ip\|nick>` | Clear failed logins |
| `logout <nick>` | End the sessions of an account |
| `import authme <file>` | Import accounts from an AuthMe CSV export |
| `reload` / `version` | Reload the config, show the version |

On PumboProx the admin commands also work from the proxy console. On Pumpkin `/pa` and `/auth` are aliases of `/pumboauth` (`commands.admin-aliases` in `config.yml`), the permissions are named `pumboauth:<command>` and default to operators.
