# Changelog

## 0.1.1

- The first start says in the console that an empty server now stays awake, and which setting
  (`keep-awake`) lets it sleep.
- A slow placeholder of another plugin no longer delays the hiding of a vanished player.
- The server list entry is only prepared again when something on it has changed.

## 0.1.0

First release. A port of [MiniMOTD](https://github.com/jpenilla/MiniMOTD) to Soulshale.

- Several messages of the day in MiniMessage, picked at random or in turn.
- Your own 64x64 icons, one per message or at random.
- The number of players and the limit: real, fixed, "a few more", percent and more, or `???`.
- Hovering over the number shows the players, your own lines or nothing.
- Hidden (vanished) players are left out of the number and the names; the README names the limits.
- `/soulmotd preview` and `/soulmotd reload`; a wrong file keeps the last good settings.
- Placeholders `%soulmotd_online%` and `%soulmotd_max%`, and those of other plugins in every line.
- English and German.
