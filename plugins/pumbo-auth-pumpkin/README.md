# PumboAuth for Pumpkin

The Pumpkin build of PumboAuth: a WebAssembly plugin for Pumpkin 0.3.0 (Minecraft 26.4, plugin API 0.2). The login rules live in `crates/pumbo-auth-core`; this crate connects them to Pumpkin's events and commands, the countdown bar and PumboFilter (over `ipc`).

- Installation, configuration and commands: [docs/](../../docs/)
- Build: `build.sh` writes `dist/PumboAuth-26.4.wasm` at the root of the workspace (target `wasm32-wasip3`) and refuses a file that imports WASI 0.2.
- Tests: `cargo test -p pumbo-auth-pumpkin`. The chat screens are in `tests/snapshots/chat.txt`; `PUMBO_SNAPSHOT_WRITE=1` writes them anew.
