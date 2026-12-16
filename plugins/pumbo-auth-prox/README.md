# PumboAuth for PumboProx

The PumboProx build of PumboAuth: one account database for the whole network, and the login in the proxy's virtual world before any server sees the player. The login rules live in `crates/pumbo-auth-core`; this crate connects them to the proxy (pre-login, the gate `auth`, the virtual world, commands, the bus and placeholders).

- Installation, configuration and commands: [docs/](../../docs/)
- Build: `build.sh` writes `dist/pumbo-auth.wasm` (target `wasm32-wasip2`); the manifest `pumbo-auth.yml`, the default config and the messages are built in.
- Tests: `cargo test -p pumbo-auth-prox`.
