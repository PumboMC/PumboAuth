# Configuration

The config file is written on the first start, with a short comment on every option: `plugins/data/pumboauth/config.yml` on Pumpkin, `plugins/pumbo-auth/config.yml` on PumboProx. Reload it with `/auth reload` (`commands` after a restart).

- **A wrong value** is reported in the log with the option name and replaced by the default or the nearest allowed value.
- **A file that is not valid YAML** keeps the last one that loaded (`config.last-good.yml` in the data folder). Without such a copy nobody can log in until the file is fixed, since the defaults may allow what you turned off.
- **Switches** take `true` and `false`; `yes`, `no`, `on` and `off` work too, with a warning.
- **An update** gives a file you never edited the new options. An edited file stays, and the log names what it lacks.

| Option | Default | What it does |
| --- | --- | --- |
| `language` | `en` | Language of the messages: `en`, `pl` or any code with a `lang/<code>.yml` file. |
| `per-player-language` | `true` | Each player gets the language of their game, when there is a file for it. |
| `auth.timeout-seconds` | `60` | Time to log in or register, shown as a countdown bar. On PumboProx above 120 also raise the gate times of the proxy. |
| `auth.login-attempts` | `3` | Wrong passwords per connection before the player is disconnected. |
| `auth.min-password-length` | `4` | Shortest password allowed. |
| `auth.max-password-length` | `71` | Longest password allowed (at most 128). |
| `auth.check-password-strength` | `true` | Refuse common passwords and the nickname as a password. |
| `auth.register-repeat-password` | `true` | Ask for the password twice in `/register`. |
| `auth.disable-registrations` | `false` | New players cannot create accounts. |
| `auth.ip-registrations-max` | `3` | Accounts per address within `ip-registrations-hours` (6). `0` turns it off. |
| `auth.ip-bruteforce-max` | `10` | Wrong passwords before an address is blocked for `ip-bruteforce-hours` (8). |
| `auth.account-bruteforce-max` | `20` | Wrong passwords before an account's password is locked for `account-bruteforce-hours` (8), except from the owner's last address. |
| `auth.command-cooldown-ms` | `750` | Least time between two password commands of a player. |
| `sessions.enabled` | `true` | A player who comes back from the same address skips the password. |
| `sessions.ttl-minutes` | `60` | How long a session lasts. |
| `premium.forwarded-profiles` | `true` | Premium players log in by themselves. Turn it off behind a proxy that forwards profiles without a shared secret. |
| `premium.save-accounts` | `true` | Store an account at a premium player's first join, which protects the nickname. |
| `nickname.blocked` | `[]` | Nicknames that are refused, `*` matches anything (`["admin*"]`). |
| `nickname.case-protection` | `true` | A nickname must be typed in the letter case it was registered with. |
| `nickname.premium-protection` | `true` | Offline players cannot join with a premium account's nickname. |
| `two-factor.enabled` | `true` | Players can turn on two-factor login. Off stops new setups; accounts that have it still need the code. |
| `two-factor.issuer` | `Minecraft` | The name shown in the authenticator app. |
| `two-factor.recovery-codes` | `8` | Recovery codes a player gets (0 to 32). |
| `import.enabled` | `true` | `/auth import authme <file>`. |
| `hashing.argon2-memory-kib` | `19456` | Cost of new password hashes; also `argon2-iterations` (2) and `argon2-parallelism` (1). |
| `hashing.rehash-legacy` | `true` | Imported hashes become argon2id at the next login. |
| `commands.aliases` | `[pa, auth]` | Short commands for `/pumboauth`, the first one in the help. |
| `colors` | built in | PumboAuth's colours in chat as `"#rrggbb"`: `brackets`, `dark`, `light`, `labels`. |

The sections `auth`, `sessions`, `premium`, `nickname`, `two-factor` and `import` also have `enabled`. Messages are in `lang/<code>.yml`: change a line and run `/auth reload`.
