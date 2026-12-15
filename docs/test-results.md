# Test results

Runs of the Pumpkin build of PumboAuth on a real Pumpkin server, newest first. The live check starts the server on `127.0.0.1` in offline mode (compression and encryption off, Bedrock off, telemetry on as shipped) with `allowed_permissions` for `pumboauth`, and drives offline bots with a protocol-level client for Minecraft 26.4 (protocol 778).

## Live checks

| Date | Pumpkin | Plugin file | Result | What was checked |
| --- | --- | --- | --- | --- |
| 2026-12-16 | 0.3.0+26.4-26.70, built from the tag (release, macOS arm64) | `wasm32-wasip3`, plugin API 0.2 | 40/40, twice (with and without debug info) | Load: the load line names Pumpkin 0.3.0 (MC 26.4). A new player is held: the register prompt, the countdown bar, blindness on the client; `/register` without arguments gets its usage, `/login` without an account says to register; chat and other commands are answered by PumboAuth and never reach other players or the log; a step of more than a block brings a teleport back to where the player stood. `/register` logs in, removes the bar and the blindness; `/logout` removes the session and the next join asks for the password. The same name joining while the first one is held: the new connection is refused and the held one kicked; while logged in: refused and the player stays. A wrong password answers with the attempts left, the right one logs in. No password, also not the one of `/pa forceregister`, appears in the server log. As operator: `/pa` help, `/pa version` (Pumpkin 0.3.0 (MC 26.4)), `/pa forceregister` (the account then logs in), `/pa stats`, Tab requests for `/pa` (the client stays connected). Console: `pumboauth version` and `login` (players only). `pumboauth reload` with `timeout-seconds: 8`: an idle player is kicked by the timer with the timeout text. `plugin unload pumboauth` with a held player releases him (bar and blindness off); the file loads again with three players online and `/pa stats` answers. `stop` ends the server; no `ERROR`, panic or trap in the log. |

Notes:

- A build that kept its state in `thread_local!` trapped on the first run of its timer: on `wasm32-wasip3` every call into the plugin runs as a task of its own with fresh thread-locals. The state is in `static`s since.
- A build linked with `rand_core` 0.6 imports WASI 0.2 (through getrandom 0.2) and Pumpkin 0.3.0, which links WASI 0.3 only, would not load it; `build.sh` refuses such a file.
- Pumpkin 0.3.0 itself: `plugin unload` of a plugin with commands logs that its library stays loaded; `plugin load` takes one word, a file in the server folder. Without `allowed_permissions` and without a terminal the plugin is skipped ("No interactive console to confirm permissions"). SIGINT with the console input on an open pipe ends the server at once.
