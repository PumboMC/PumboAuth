<p align="center">
  <img src="assets/logo.png" alt="Pumbo logo" width="160">
</p>

<h1 align="center">PumboAuth</h1>

<p align="center">Accounts and login for Pumpkin servers and PumboProx networks.</p>

<p align="center">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-GPL--3.0-blue" alt="License: GPL-3.0"></a>
  <img src="https://img.shields.io/badge/built%20with-Rust-orange?logo=rust" alt="Built with Rust">
  <img src="https://img.shields.io/badge/plugin-WebAssembly-654FF0?logo=webassembly&logoColor=white" alt="WebAssembly plugin">
  <a href="https://github.com/Pumpkin-MC/Pumpkin"><img src="https://img.shields.io/badge/Pumpkin-0.3.0%20%2826.4%29-F28C28" alt="Pumpkin 0.3.0 (26.4)"></a>
  <a href="https://github.com/PumboMC/PumboProx"><img src="https://img.shields.io/badge/PumboProx-supported-62B47A" alt="PumboProx: supported"></a>
  <img src="https://img.shields.io/badge/status-beta-yellow" alt="Status: beta">
</p>

<p align="center">
  <img src="assets/screens/register.png" alt="A new player is asked to register">
</p>

## Versions

Each file loads only where it is listed:

- Pumpkin 0.3.0+26.4-26.70: `PumboAuth-v<version>-for-Pumpkin-0.3.0.wasm` from GitHub, or the file on the Pumpkin market
- PumboProx: `PumboAuth-v<version>-for-PumboProx.wasm` from GitHub
- Pumpkin 0.2.x and 0.1.0-dev: the files of [0.1.3-beta](https://github.com/PumboMC/PumboAuth/releases/tag/v0.1.3-beta)

The GitHub files are in the [latest release](https://github.com/PumboMC/PumboAuth/releases/latest). Coming from 0.1.x: [Upgrading](docs/upgrading.md).

Installation: [the steps](docs/installation.md) for PumboProx and for Pumpkin, with two lines for `pumpkin.toml` that hosting panels need.

## Project Pages

- [Screenshots](docs/screenshots.md)
- [Features](docs/features.md)
- [Installation](docs/installation.md)
- [Configuration](docs/configuration.md)
- [Commands](docs/commands.md)
- [How it works](docs/how-it-works.md)
- [Upgrading from 0.1.x](docs/upgrading.md)
- [Roadmap](docs/roadmap.md)
- [Changelog](CHANGELOG.md)

## Development

- [Contributing](CONTRIBUTING.md)
- [Bug reports](https://github.com/PumboMC/PumboAuth/issues)
- [Security](SECURITY.md)
- [Test results](docs/test-results.md)
- [Releases](https://github.com/PumboMC/PumboAuth/releases)

## Networks

Running more than one server? [PumboProx](https://github.com/PumboMC/PumboProx) is the proxy for Pumpkin networks, with plugins in WebAssembly. PumboAuth runs on it too: one account for every server, and the login happens before any server sees the player.

## License

PumboAuth (the core and both builds) is licensed under the [GNU General Public License v3.0](LICENSE). The shared library for Pumbo plugins (`pumbo-common`) is dual-licensed under MIT and Apache-2.0.

PumboAuth is not affiliated with Mojang, Microsoft or the Pumpkin project.
