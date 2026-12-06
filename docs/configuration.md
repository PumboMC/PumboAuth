# Configuration

The config file is written on the first start, with a short comment on every option. Reload it with `/pumboauth reload`. A wrong value is reported in the log with the option name and replaced by the default. The most used options:

| Option | Default | What it does |
| --- | --- | --- |
| `language` | `en` | Language of the messages: `en`, `pl` or any code with a `lang/<code>.yml` file. |
| `auth.timeout-seconds` | `60` | Time to log in or register, shown as a countdown bar. |
| `auth.login-attempts` | `3` | Wrong passwords per connection before the player is disconnected. |
| `auth.min-password-length` | `4` | Shortest password allowed. |
| `auth.register-repeat-password` | `true` | Ask for the password twice in `/register`. |
| `auth.disable-registrations` | `false` | New players cannot create accounts. |
| `auth.ip-registrations-max` | `3` | Accounts per address within `ip-registrations-hours` (6). |
| `auth.ip-bruteforce-max` | `10` | Wrong passwords before an address is blocked. |
| `sessions.ttl-minutes` | `60` | How long a session lasts. |
| `premium.forwarded-profiles` | `true` | Premium players log in by themselves. Turn it off behind legacy forwarding without a shared secret. |
| `nickname.blocked` | none | Nicknames that are refused, `*` matches anything (`["admin*"]`). |
| `nickname.premium-protection` | `true` | Offline players cannot join with a premium account's nickname. |
| `two-factor.issuer` | `Minecraft` | The name shown in the authenticator app. |
| `commands.aliases` | `[pa, auth]` | Short commands for `/pumboauth`; the first one is shown in the help. `[]` leaves only `/pumboauth`. Takes effect after a restart. |
| `colors` | built in | PumboAuth's colours in chat as `#rrggbb`: `brackets`, `dark`, `light`, `labels`. |

Every section also has `enabled`.
