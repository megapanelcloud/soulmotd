# Configuration

`plugins/soulmotd/config.toml` is written on the first start. After a change run
`/soulmotd reload`. A file that cannot be read is named in the log and to the sender with the
line of the mistake; the settings from before stay. If it is already wrong when the server
starts, the server list shows the server's own text and icon until a reload reads a right file.
Hidden players are left out then as well.

## General

| Key | Values | Default | Meaning |
|---|---|---|---|
| `config-version` | `1` | `1` | The format of the file |
| `order` | `"random"`, `"rotate"` | `"random"` | How a message is picked when there are several |
| `rotate-seconds` | 1 to 86400 | `30` | With `"rotate"`: how long each message stays |
| `motd-enabled` | `true`, `false` | `true` | `false` leaves the text to the server |
| `icon-enabled` | `true`, `false` | `true` | `false` leaves the icon to the server |
| `keep-awake` | `true`, `false` | `true` | Keeps an empty server from falling asleep (`performance.sleep`); it still pauses, but keeps its memory and a little CPU. `false` lets it sleep; it then shows `motd` of `server.properties` and `server-icon.png` |

## `[[motd]]`

One block per message, at most 50.

| Key | Meaning |
|---|---|
| `line1`, `line2` | The two lines in MiniMessage, at most 512 characters each |
| `icon` | A file of `icons/` without `.png`, `"random"` (default) or `"server"` |

`<online_players>` and `<max_players>` are the numbers the ping shows. `%namespace_params%`
placeholders of other plugins are filled in; what they return is shown as text, never read as
tags. Write colours as tags, not as `§` or `&` codes.

A status answer can only be so long. Very long lines with gradients, where every letter has its
own colour, can exceed it: then the icon, or else the text, is left out and the log says so.

## `[players]`

| Key | Values | Default | Meaning |
|---|---|---|---|
| `online` | see below | `"real"` | The number of players shown |
| `max` | `"server"`, a number, `"+5"` | `"server"` | The limit shown; `"+5"` is five more than are online |
| `allow-over-max` | `true`, `false` | `false` | `false` keeps the number at or below the limit |
| `hide-count` | `true`, `false` | `false` | Shows `???` and no names |

`online`:

| Value | Shown for 10 players |
|---|---|
| `"real"` | 10 |
| `"3"` | 13 (`"-3"`: 7) |
| `"=42"` | 42 |
| `"15+"` | 15 (never less) |
| `"3:6"` | 13 to 16, drawn anew again and again |
| `"25%"` | 13 (rounded up) |

Some server lists and hosting rules do not allow a made-up player count. Check before you use it.

## `[hover]`

| Key | Values | Default | Meaning |
|---|---|---|---|
| `mode` | `"players"`, `"lines"`, `"off"` | `"players"` | What hovering over the number shows |
| `lines` | up to 12 lines | a greeting | Shown with `"lines"`; MiniMessage, 16 colours |

## `[vanish]`

| Key | Default | Meaning |
|---|---|---|
| `ignore-player-hiders` | `false` | `true`: a viewer who sees none of at least two others is not asked, so a "hide players" item does not empty the list |

## Icons

`plugins/soulmotd/icons/*.png`, 64x64 pixels, up to 100 files of at most 1 MiB. They are read at
the start and with `/soulmotd reload`, never while a ping is answered. A file that cannot be read
is named in the log; if an icon of that name was there before, it stays until the server stops.
A message whose `icon` has no usable file is named at the start and by `/soulmotd reload`, and
shows the server's icon.

## Stored data

SoulMOTD keeps nothing but what you put into its folder. It writes no player data.
