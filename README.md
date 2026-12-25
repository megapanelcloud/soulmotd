# SoulMOTD

<img src="docs/images/icon.png" alt="MegaPanel" width="96" align="right">

A better server list entry for [Soulshale](https://github.com/hthoene/soulshale) servers: two
colourful lines with gradients, your own icon and a player count the way you want it. A native
plugin, ported from [MiniMOTD](https://github.com/jpenilla/MiniMOTD) by Jason Penilla.

![License](https://img.shields.io/badge/license-MIT-blue)
![Soulshale](https://img.shields.io/badge/Soulshale-0.1.0--beta.39%2B-6a5acd)

> [!TIP]
> **Need a Minecraft server?** Host your Soulshale server at [MegaPanel](https://megapanel.cloud/): free Soulshale package, plugins, console and backups in one panel.

![Two entries of the server list with gradients, icons and player counts](docs/images/server-list.png)

## Features

- **Messages of the day** in [MiniMessage](https://docs.papermc.io/adventure/minimessage/format/):
  colours, hex colours, gradients, rainbows. As many as you like, picked at random or in turn.
- **Your own icons**: drop 64x64 PNG files into a folder, give each message its own or let chance
  decide.
- **Player count**: the real one, a few more, a fixed number, a minimum, a percentage, or `???`.
  **Limit**: the server's, a fixed number, or "a few more than are online".
- **Hover text**: the players online, your own lines, or nothing.
- **Vanish stays vanish**: players another plugin hides are neither counted nor named.
- **Safe to edit**: `/soulmotd reload` applies your changes. A mistake in the file is explained
  with its line, and the settings from before stay.
- **Built for many pings**: every answer is prepared ahead. A ping reads nothing from disk and
  asks nothing of the server.

## Install

1. Needs Soulshale **0.1.0-beta.39** or newer.
2. Put `soulmotd-<version>.soul` into `plugins/` and start the server.
3. Edit `plugins/soulmotd/config.toml` and run `/soulmotd reload`.

For icons, copy 64x64 PNG files into `plugins/soulmotd/icons/`, then reload. Without any, the
server's `server-icon.png` stays. Two to start with:
<img src="docs/images/icon-sunset.png" alt="sunset" width="32"> [sunset](docs/images/icon-sunset.png)
<img src="docs/images/icon-island.png" alt="floating island" width="32"> [island](docs/images/icon-island.png)

## A message

```toml
[[motd]]
line1 = "<gradient:#ffb347:#ff5f6d><bold>EMBERFALL</bold></gradient> <dark_gray>»</dark_gray> <gray>Survival"
line2 = "<gray>Players online: <white><online_players></white>"
icon = "sunset"
```

The client does not centre the lines; spaces at the start of a line move it to the right. Every
setting is described in [docs/CONFIGURATION.md](docs/CONFIGURATION.md).

## Commands and permission

| Command | What it does |
|---|---|
| `/soulmotd` | Help |
| `/soulmotd preview` | Every message in the chat, as the server list gets it now |
| `/soulmotd reload` | Reads `config.toml` and the icons again |

All need `soulmotd.admin` (operators, unless a permission plugin says otherwise).

![The preview of two messages in the chat](docs/images/preview.png)

## Placeholders

With [soulshale-placeholders](https://github.com/MobilGame06/soulshale-placeholders), other
plugins can show the numbers of the server list:

| Placeholder | Value | Example |
|---|---|---|
| `%soulmotd_online%` | The number of players the list shows | `13` |
| `%soulmotd_max%` | The limit the list shows | `100` |

Placeholders of other plugins work in every line of a message and of the hover text. There is
no player behind a ping, so only placeholders that need none have a value.

## Good to know

- **Who is named when hovering** is up to the server: up to 12 players, drawn anew every five
  seconds. Players who turned off "Allow Server Listings" appear as "Anonymous Player", and
  `hide-online-players=true` in `server.properties` leaves the names out.
- **Hidden players**: somebody hidden from any player is left out, because the list is public.
  The list is refreshed twice a second, so a change shows within about a second.
- **Sleeping servers**: with `keep-awake = true` (the default) an empty server pauses but does
  not fall asleep, so your entry stays. A sleeping server shows its own text.
- SoulMOTD changes the Java server list only. The list of Bedrock clients and the Query
  protocol (`enable-query`, which lists every player) are the server's.
- The hover lines of `mode = "lines"` can only use the 16 classic colours.

## Coming from MiniMOTD

The ideas and the notations are the same: `<online_players>`, `<max_players>` (also
`{onlinePlayers}` and `{maxPlayers}`), and the player count `"3"`, `"=42"`, `"7+"`, `"3:6"`,
`"25%"`. `main.conf` is not read: copy your lines into `config.toml`.

Not ported: the proxy and mod platforms with their virtual hosts and extra configs,
MiniPlaceholders tags, the update checker, metrics and the reduction of colours for clients
older than 1.16, which cannot join this server.

New here: rotation, own hover lines, the preview
and the handling of hidden players.

## Build

```bash
cargo test
scripts/package.sh   # dist/soulmotd-<version>.soul and dist/SHA256SUMS
```

Rust is picked up from `rust-toolchain.toml`. With `cargo-zigbuild` and zig installed the library
is built for glibc 2.28.

## License

MIT, see [LICENSE](LICENSE). SoulMOTD is a port of
[MiniMOTD](https://github.com/jpenilla/MiniMOTD), Copyright (c) 2020-2025 Jason Penilla, MIT
License. The licences of the libraries in the package are in
[THIRD_PARTY_LICENSES](THIRD_PARTY_LICENSES). The MegaPanel name and logo are not covered by the
MIT license.

---
Made by [MegaPanel](https://megapanel.cloud/) · Host your Soulshale server now at [megapanel.cloud](https://megapanel.cloud/)

Not an official Minecraft product. Not approved by or associated with Mojang or Microsoft.
