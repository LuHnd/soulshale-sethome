# soulshale-sethome

Named homes for [Soulshale](https://github.com/hthoene/soulshale) servers: set, teleport to, list and delete multiple homes per player, with per-player limits and admin commands. It brings the feature set of [SimpleHome](https://hangar.papermc.io/Jelly-Pudding/SimpleHome) to Soulshale as a native plugin.

Download `soulshale-sethome-<version>.soul` from [Releases](https://github.com/LuHnd/soulshale-sethome/releases), put it in `plugins/` and restart the server. Requires Soulshale 0.1.0-beta.34 or newer.

## Commands

### Players

| Command | |
|---|---|
| `/sethome [name]` | Sets a home at your current location; `home` when no name is given. Setting an existing home again asks for confirmation: run the command again within 30 seconds or click the button in chat. |
| `/home [name]` | Teleports to your home (`home` by default). |
| `/delhome <name>` | Deletes a home. |
| `/homes` | Lists your homes with your limit; click a name to put its `/home` command in chat. |

Home names are 1 to 30 letters, digits, `_` or `-` and are case-insensitive; Tab completes your home names. Players start with a limit of 1 home; the admin commands raise or lower it up to `max-home-limit`.

### Admins

| Command | |
|---|---|
| `/homeadmin increase <player>` | Raises the player's home limit by 1. |
| `/homeadmin decrease <player>` | Lowers the limit by 1. When the player has more homes than the new limit allows, the last homes alphabetically are deleted. |
| `/homeadmin get <player>` | Shows the player's home count, limit and clickable home names. |
| `/homeadmin visit <player> <home_name>` | Teleports you to the player's home. |

Admin commands work with offline players who have joined before; Tab completes player names and the target's home names.

## Permissions

| Node | Default | |
|---|---|---|
| `soulshale-sethome.use` | everyone | `/sethome`, `/home`, `/delhome`, `/homes` |
| `soulshale-sethome.admin` | operators | `/homeadmin` |

## Configuration

`plugins/soulshale-sethome/config.toml`, applied on restart:

| Key | Default | |
|---|---|---|
| `max-home-limit` | `10` | The highest limit an admin can give a player; values below 1 fall back to 10. Stored limits above a lowered maximum are clamped. |
| `allow-cross-dimension-teleport` | `false` | Whether `/home` can teleport to a home in another world (dimension). `/homeadmin visit` always can. |
| `language` | `en` | `en` or `ru`. |

## Storage

Homes, limits and the players' last names are kept in `plugins/soulshale-sethome/homes.txt`:

```
player <uuid> <name>
limit <uuid> <limit>
home <uuid> <name> <world> <x> <y> <z> <yaw> <pitch>
```

Every change is written through a temporary file, so a crash never leaves a half-written file. A home in a world that is not loaded (an unloaded extra world) stays saved and can be visited once the world is loaded again.

## Building

```sh
docker run --rm -v "$PWD:/src" -w /src rust:1.99 sh build.sh
```

Writes `dist/soulshale-sethome-<version>.soul` for Linux x86_64 (glibc 2.28+). A pushed `v*` tag builds a GitHub release.

## License

Apache-2.0
