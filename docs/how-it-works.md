# How it works

<p align="center">
  <img src="../assets/screens/register.png" alt="A new player is asked to register">
</p>

## How a player gets in

On PumboProx, PumboFilter and PumboAuth work as two gates in a row. Each also works alone, and on a plain Pumpkin server.

```
Player joins
   │
   ▼
Login on the proxy ──────────────────────── before encryption
   ├── PumboFilter   counts connections, attack mode, auto-ban of addresses that keep failing
   └── PumboAuth     refuses bad nicknames, locked accounts, new players while registrations are closed
   │
   ▼
Gates in a virtual world (PumboVir) ─────── no server sees the player yet
   │
   ├── 1. PumboFilter                       gate "filter"
   │      ├── let through: premium (outside an attack), verified in the last 12 h,
   │      │                whitelist, pumbo.filter.bypass
   │      ├── gravity check      falls for 6.4 s, compared with vanilla physics
   │      ├── client check       brand and settings of the game
   │      ├── CAPTCHA if needed  a code on a map in hand → /captcha <code>
   │      └── passed → next gate in the same connection, no reconnect screen
   │
   └── 2. PumboAuth                         gate "auth"
          ├── premium            logged in by Mojang, no password
          ├── session            joined from here in the last 60 min
          ├── new player         /register <password> <password>
          ├── known player       /login <password>   (+ /2fa <code> with 2FA on)
          ├── countdown bar, lockout after wrong passwords, argon2id
          └── logged in → a server
   │
   ▼
lobby (Pumpkin) ─────────────────────────── /changepassword, /logout, /2fa, /premium
                                            are taken by the proxy and never reach a server
```

On a plain Pumpkin server the same rules run in the server itself: PumboFilter (when installed) checks the player first, then PumboAuth holds them at their own place until they log in.

## While a player logs in

- **Pumpkin:** dark screen on the client, a step of more than a block brings the player back, actions, chat and commands are cancelled, damage too, and the player has permission level 0 until the login (an operator's name gives no operator rights before it).
- **PumboProx:** the player waits in an empty world of the proxy; no proxy command runs there, so `/server` cannot skip the login.
- **Commands with passwords** are cancelled before the server runs them, so they never reach the log. On PumboProx they never reach a server.
- **A second connection** with the same name: while the first one is at the prompt, it goes and the new one joins again; while it is logged in, the new one is refused.

## Wrong passwords

- The attempts of one connection are limited (`auth.login-attempts`), then the player is disconnected.
- Too many wrong passwords from an address block that address for some hours.
- Too many for one account lock its password for every other address. The owner still gets in by session, by premium and from the account's last address, so nobody can lock a player out of their own account.
- At most 8 password commands per player and minute; hashing is the costly part of a login.

## Premium on PumboProx

The proxy decides who logs in with Mojang (`login.online-mode`); PumboAuth answers for names it knows. A premium account always goes to a Mojang login. A password account that its owner plays offline stays offline, also when someone buys its name at Mojang later, so the owner keeps the account and its UUID. To switch such an account to premium, the owner types `/premium <password>` and joins again with the official launcher within 10 minutes; then `/premium <password>` and `/premium confirm` finish the switch.

## Sessions and addresses

A session ties the name, the address and the UUID for `sessions.ttl-minutes`. It needs each player's own address: modern forwarding of PumboProx passes it on. Players who all come from `127.0.0.1` (a proxy or tunnel on the same machine) get no sessions and no limits per address; the log says so once.

## Reloads

`/auth reload` reads the config and messages again. On Pumpkin `plugin unload` releases the players who have not logged in yet (Pumpkin lets no plugin disconnect players then), and when PumboAuth loads again everyone who was not logged in is held and asked to log in once more. On PumboProx a reload of the plugin ends the logins in progress; those players join again.

## Data

Accounts, sessions and counters are in `auth.redb` in the data folder: `plugins/data/pumboauth/` on Pumpkin, `plugins/data/pumbo-auth/` on PumboProx. Passwords are argon2id hashes; two-factor keys are stored as they are, since the server needs them to check codes. A database written by a newer PumboAuth is not touched by an older one: nobody logs in until PumboAuth is updated. Back up `auth.redb` before an import or an update.

## Limits

- PumboAuth guards the server only while it runs. If the plugin stops with an error, Pumpkin lets everyone in until a restart; the log names the error.
- On Pumpkin a player at the prompt already gets their inventory, position and the chat of the server from Pumpkin, and Pumpkin 0.3.0 still shows them to other players.
- A plain Pumpkin server in offline mode cannot tell premium players apart, so there every player uses a password.
