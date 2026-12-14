# Installation

> [!TIP]
> Download the files from [Releases](https://github.com/PumboMC/PumboAuth/releases/latest), or [build from source](#building).

**On PumboProx**

1. Put `PumboAuth-Proxy-<version>.wasm` into the proxy's `plugins/` folder.
2. Start the proxy. The first start creates `plugins/pumbo-auth/config.yml` with comments.
3. Recommended in `pumboprox.yml`, so nobody gets in without a login:

   ```yaml
   plugins:
     required-gates: [auth]
   ```

Whether a player is premium is decided by the proxy (`login.online-mode` in `pumboprox.yml`).

**On Pumpkin**

1. Put the file that matches your [Pumpkin version](#pumpkin-versions) into the server's `plugins/` folder.
2. **Pumpkin's plugin sandbox.** PumboAuth needs `fs.read.data` and `fs.write.data`: it reads and writes only its own data folder and has no network access. Pumpkin asks about them in the console on the first start. On a hosting panel the server runs without a terminal, so Pumpkin cannot ask: it refuses them and the plugin does not load. Approve them in `pumpkin.toml`:

   ```toml
   [plugins.overrides.pumboauth]
   allowed_permissions = ["fs.read.data", "fs.write.data"]
   ```

   This also overrides a refusal kept in `plugins/permission_cache.json`. Write the names with dots.
3. Start the server. The first start creates `plugins/data/pumboauth/config.yml` and the language files.

## Two builds

The login rules live in one shared core. You pick the build that fits your setup.

| Build | File | Where it goes | What is different |
| --- | --- | --- | --- |
| 🌐 **PumboProx** (whole network) | `PumboAuth-Proxy-<version>.wasm` | `plugins/` of the proxy | One account database for every server. The player logs in in the proxy's virtual world, before any server sees them, so `/server` cannot skip the login. |
| 🎃 **Pumpkin** (one server) | The file for your Pumpkin release ([which one](#pumpkin-versions)) | `plugins/` of the server | The player waits at their own place: dark screen, hidden from others, cannot move or be hurt. Each server has its own accounts. |

> [!IMPORTANT]
> Premium auto-login needs PumboProx, or another proxy that checks Mojang accounts and forwards them with a shared secret (modern forwarding). On a plain Pumpkin server in offline mode the server cannot tell premium players apart, so every player registers and logs in with a password.

## Pumpkin versions

Each Pumpkin release loads only its own file:

- Pumpkin 0.3.0+26.4-26.70: `PumboAuth-Pumpkin-26.4-<version>.wasm` from GitHub, or the file on the Pumpkin market

The GitHub files are in the [latest release](https://github.com/PumboMC/PumboAuth/releases/latest). Files for Pumpkin 0.2.x and 0.1.0-dev are in the earlier releases.

## Building

You need Rust stable with the WebAssembly target:

```sh
rustup target add wasm32-wasip2
```

Cargo fetches the shared Pumbo libraries (`pumbo-common`, `pumbo-sdk`) from the [PumboProx](https://github.com/PumboMC/PumboProx) repository on the first build.

Pumpkin build (`dist/PumboAuth-26.4.wasm`, for Pumpkin 0.3.0):

```sh
plugins/pumbo-auth-pumpkin/build.sh
```

PumboProx build (`plugins/pumbo-auth-prox/dist/pumbo-auth.wasm`):

```sh
plugins/pumbo-auth-prox/build.sh
```

Tests of the core and both builds:

```sh
cargo test
```
