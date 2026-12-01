<div align="center">

<img src="app/assets/branding/gravity/app/gravity_256.png" alt="Gravity logo" width="144">

# Gravity

**Discord, rebuilt as a native desktop app.**

A Windows client written in Rust and drawn with GPUI. Familiar chat, calls, and customization without an Electron interface.

[![Windows](https://img.shields.io/badge/Windows-x64-5865F2?style=flat-square)](#install)
[![Rust + GPUI](https://img.shields.io/badge/Rust-%2B%20GPUI-242424?style=flat-square&logo=rust&logoColor=white)](#build)
[![GPL-3.0-or-later](https://img.shields.io/badge/License-GPL--3.0--or--later-242424?style=flat-square)](LICENSE)

**[Download](https://github.com/admissble/Gravity/releases) · [Features](#features) · [Privacy](PRIVACY.md) · [Plugins](PLUGINS.md) · [Detailed guide](docs/README-details.md)**

</div>

![Gravity desktop client](docs/media/hero.webp)

> [!NOTE]
> Gravity is an unofficial Discord client. It is not made or endorsed by Discord. Third-party clients may violate Discord's terms; use it with your own account at your own discretion.

## Features

- **Native interface:** Rust and GPUI for the main app; WebView2 only where web content is required.
- **Chat and calls:** Messages, servers, DMs, voice, video, and Go Live.
- **Customization:** Built-in plugins and client settings. See the [plugin list](PLUGINS.md).
- **Account storage:** The sign-in token is kept in Windows Credential Manager. Read the [privacy details](PRIVACY.md) for connections and local data.
- **Updates:** Installed copies can check for and install signed releases. Portable builds do not update themselves.

The project is still in development. See [current limitations](docs/README-details.md#known-missing-or-incomplete) before switching from the official client.

## Install

Download the Windows installer from [Releases](https://github.com/admissble/Gravity/releases). The [detailed guide](docs/README-details.md#install) covers installer and portable use.

## Build

Building from source requires the pinned Rust toolchain, MSVC build tools, CMake, NASM, LLVM, and a patched GPUI checkout. Follow the [build instructions](docs/README-details.md#building-from-source).

## More information

[Detailed guide](docs/README-details.md) · [Privacy](PRIVACY.md) · [Plugins](PLUGINS.md) · [License](LICENSE) · [Contributing](docs/README-details.md#contributing) · [Credits](docs/README-details.md#credits-and-attributions)
