//! Named homes. Players set, teleport to, list and delete homes with `/sethome`, `/home`,
//! `/delhome` and `/homes`; each player has a home limit (1 by default) that admins change with
//! `/homeadmin`. Homes, limits and last seen names are kept in
//! `plugins/soulshale-sethome/homes.txt`.
//!
//! - `store`: the data and `homes.txt` format.
//! - `messages`: what players read, in English and Russian.
//! - `ui`: clickable chat lines (home lists, the overwrite confirmation).

mod messages;
mod store;
mod ui;

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use soulshale_plugin::abi::worlds::world_flag;
use soulshale_plugin::prelude::*;
use soulshale_plugin::{Concurrent, Config, Invocation, Sender, SuggestRequest};

use messages::{Messages, fill};
use store::{Home, Store};

/// A player's UUID as `u128`.
type Id = u128;

fn id(uuid: Uuid) -> Id {
    uuid.to_u128()
}

const DEFAULT_HOME: &str = "home";
/// How long a repeated `/sethome` confirms overwriting an existing home.
const OVERWRITE_CONFIRM: Duration = Duration::from_secs(30);
const PERM_USE: &str = "soulshale-sethome.use";
const PERM_ADMIN: &str = "soulshale-sethome.admin";

#[derive(Debug)]
struct Settings {
    max_home_limit: u32,
    allow_cross_dimension: bool,
    msg: &'static Messages,
}

impl Settings {
    fn read(config: &Config) -> Settings {
        let max_home_limit = match config.int("max-home-limit") {
            Ok(v) if v >= 1 => match u32::try_from(v) {
                Ok(limit) => limit,
                Err(_) => {
                    soulshale_plugin::warn!("max-home-limit = {v} is out of range, using 10");
                    10
                }
            },
            Ok(v) => {
                soulshale_plugin::warn!("max-home-limit = {v} is out of range, using 10");
                10
            }
            Err(_) => 10,
        };
        let language = config.string_or("language", "en");
        let msg = messages::by_language(&language).unwrap_or_else(|| {
            soulshale_plugin::warn!("language = {language:?} is unknown, using en");
            &messages::EN
        });
        Settings {
            max_home_limit,
            allow_cross_dimension: config.bool_or("allow-cross-dimension-teleport", false),
            msg,
        }
    }
}

#[derive(Debug)]
struct State {
    store: Store,
    /// Overwrite confirmations waiting for a second `/sethome`: player -> (home, expiry).
    pending: HashMap<Id, (String, Instant)>,
}

#[derive(Debug)]
struct Shared {
    settings: Settings,
    file: PathBuf,
    state: Mutex<State>,
}

/// The stable key of a world to save and find it by: the dimension key for the default
/// world's dimensions and custom-dimension worlds, the folder name for extra worlds with one
/// of the vanilla dimension keys (whose key would collide with the default world's).
fn world_key(world: WorldHandle) -> Result<String> {
    let mut key = None;
    World(world).info(|info| {
        // SAFETY: the host's strings are valid during the callback.
        let dimension = unsafe { info.dimension.to_str() }.unwrap_or_default();
        let folder = unsafe { info.folder.to_str() }.unwrap_or_default();
        let extra = info.flags & world_flag::EXTRA != 0;
        let vanilla = matches!(
            dimension,
            "minecraft:overworld" | "minecraft:the_nether" | "minecraft:the_end"
        );
        key = Some(if extra && vanilla { folder } else { dimension }.to_owned());
    })?;
    key.filter(|key| !key.is_empty())
        .ok_or_else(|| Error::msg("the world has no name"))
}

/// The world saved under `key`, when it exists and is loaded.
fn loaded_world(key: &str) -> Option<World> {
    let world = World::find(key).ok()?;
    let mut loaded = false;
    world
        .info(|info| loaded = info.flags & world_flag::LOADED != 0)
        .ok()?;
    loaded.then_some(world)
}

/// Players the server has saved data of, with the names its lists know (read inside the
/// callback: the host's strings live only for it).
fn known_players() -> Vec<(Uuid, String)> {
    let mut out = Vec::new();
    let _ = soulshale_plugin::raw::players::known(&mut |p| {
        // SAFETY: the host's string is valid during the callback.
        let name = unsafe { p.name.to_str() }.unwrap_or_default().to_owned();
        out.push((p.player, name));
    });
    out
}

/// Writes the store to `file`; a failure is logged and leaves the old file.
fn write_store(file: &Path, store: &Store) {
    if let Err(e) = store::write(file, &store::format(store)) {
        soulshale_plugin::warn!("could not save {}: {e}", file.display());
    }
}

/// What `/sethome` did.
enum SetOutcome {
    /// Saved; `updated` when an existing home was overwritten.
    Set { updated: bool },
    /// An existing home awaits the second run of the command.
    Confirm,
    /// The player already has as many homes as its limit allows.
    Limit(u32),
}

impl Shared {
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Writes the store; called with the state lock held, so a later change is never
    /// overwritten by an older one.
    fn save(&self, state: &State) {
        write_store(&self.file, &state.store);
    }

    /// Keeps the name a joining player is known by, for admin commands while it is offline.
    fn on_join(&self, uuid: Uuid, name: &str) {
        let player = id(uuid);
        let mut state = self.state();
        if state.store.touch_name(player, name) {
            self.save(&state);
        }
    }

    fn sethome(&self, player: &Player, explicit: Option<&str>) -> Result<()> {
        let m = self.settings.msg;
        let typed = explicit.unwrap_or(DEFAULT_HOME);
        if !store::valid_home_name(typed) {
            return Err(Error::msg(m.invalid_name));
        }
        let key = typed.to_ascii_lowercase();
        let position = player.position()?;
        let home = Home {
            world: world_key(position.world)?,
            x: position.pos.x,
            y: position.pos.y,
            z: position.pos.z,
            yaw: position.yaw,
            pitch: position.pitch,
        };
        let player_id = id(player.uuid());
        let now = Instant::now();
        let outcome = {
            let mut state = self.state();
            state.pending.retain(|_, (_, expires)| *expires > now);
            let exists = state.store.home(player_id, &key).is_some();
            if exists {
                let confirmed = state
                    .pending
                    .remove(&player_id)
                    .is_some_and(|(pending, expires)| pending == key && expires >= now);
                if confirmed {
                    state.store.set_home(player_id, &key, home);
                    self.save(&state);
                    SetOutcome::Set { updated: true }
                } else {
                    state
                        .pending
                        .insert(player_id, (key, now + OVERWRITE_CONFIRM));
                    SetOutcome::Confirm
                }
            } else {
                let limit = state.store.limit(player_id);
                if state.store.homes_count(player_id) >= limit as usize {
                    SetOutcome::Limit(limit)
                } else {
                    // A leftover confirmation for this name must not outlive the new home.
                    if state
                        .pending
                        .get(&player_id)
                        .is_some_and(|(pending, _)| pending == &key)
                    {
                        state.pending.remove(&player_id);
                    }
                    state.store.set_home(player_id, &key, home);
                    self.save(&state);
                    SetOutcome::Set { updated: false }
                }
            }
        };
        match outcome {
            SetOutcome::Limit(limit) => {
                let limit = limit.to_string();
                Err(Error::msg(fill(m.limit_reached, &[("limit", &limit)])))
            }
            SetOutcome::Confirm => {
                ui::tell(
                    player.uuid(),
                    &fill(m.overwrite_warning, &[("name", typed)]),
                    "yellow",
                );
                let confirm = if explicit.is_some() {
                    format!("/sethome {typed}")
                } else {
                    "/sethome".to_owned()
                };
                let hover = fill(m.overwrite_hover, &[("name", typed)]);
                let seconds = OVERWRITE_CONFIRM.as_secs().to_string();
                let before = fill(m.overwrite_confirm, &[("seconds", &seconds)]);
                player.send(ui::line(&[
                    ui::part(&before, "yellow"),
                    ui::button(m.click_here, "green", &ui::run_command(&confirm), &hover),
                    ui::part(".", "yellow"),
                ]))?;
                Ok(())
            }
            SetOutcome::Set { updated } => {
                let msg = if updated {
                    fill(m.home_updated, &[("name", typed)])
                } else {
                    m.home_set.to_owned()
                };
                ui::tell(player.uuid(), &msg, "green");
                Ok(())
            }
        }
    }

    fn home(&self, player: &Player, explicit: Option<&str>) -> Result<()> {
        let m = self.settings.msg;
        let typed = explicit.unwrap_or(DEFAULT_HOME);
        let key = typed.to_ascii_lowercase();
        let home = {
            let state = self.state();
            state.store.home(id(player.uuid()), &key).cloned()
        };
        let home = home.ok_or_else(|| Error::msg(fill(m.home_not_found, &[("name", typed)])))?;
        self.teleport_to(player, &home, typed, self.settings.allow_cross_dimension)?;
        ui::tell(player.uuid(), m.teleported, "green");
        Ok(())
    }

    fn delhome(&self, player: &Player, name: &str) -> Result<()> {
        let m = self.settings.msg;
        let key = name.to_ascii_lowercase();
        let player_id = id(player.uuid());
        let removed = {
            let mut state = self.state();
            let removed = state.store.delete_home(player_id, &key);
            if removed {
                if state
                    .pending
                    .get(&player_id)
                    .is_some_and(|(pending, _)| pending == &key)
                {
                    state.pending.remove(&player_id);
                }
                self.save(&state);
            }
            removed
        };
        if !removed {
            return Err(Error::msg(fill(m.home_not_found, &[("name", name)])));
        }
        ui::tell(
            player.uuid(),
            &fill(m.home_deleted, &[("name", name)]),
            "green",
        );
        Ok(())
    }

    fn homes(&self, player: &Player) -> Result<()> {
        let m = self.settings.msg;
        let player_id = id(player.uuid());
        let (names, limit) = {
            let state = self.state();
            (state.store.names(player_id), state.store.limit(player_id))
        };
        if names.is_empty() {
            ui::tell(player.uuid(), m.no_homes, "yellow");
            return Ok(());
        }
        let count = names.len().to_string();
        let limit = limit.to_string();
        let mut parts = vec![ui::part(
            &fill(m.homes_list, &[("count", &count), ("limit", &limit)]),
            "gold",
        )];
        for (i, name) in names.iter().enumerate() {
            if i > 0 {
                parts.push(ui::part(", ", "white"));
            }
            parts.push(ui::link(
                name,
                "white",
                &format!("/home {name}"),
                m.home_click_hover,
            ));
        }
        player.send(ui::line(&parts))?;
        Ok(())
    }

    /// Teleports `player` to a home; with `allow_cross` false, a home in another world than
    /// the player's is refused.
    fn teleport_to(
        &self,
        player: &Player,
        home: &Home,
        name: &str,
        allow_cross: bool,
    ) -> Result<()> {
        let m = self.settings.msg;
        let world = loaded_world(&home.world)
            .ok_or_else(|| Error::msg(fill(m.world_not_loaded, &[("name", name)])))?;
        if !allow_cross {
            let current = player.info()?.world;
            let same = world.0.index == current.index && world.0.generation == current.generation;
            if !same {
                return Err(Error::msg(m.cross_dimension));
            }
        }
        let to = Location {
            world: world.0,
            pos: Vec3 {
                x: home.x,
                y: home.y,
                z: home.z,
            },
            yaw: home.yaw,
            pitch: home.pitch,
        };
        player
            .move_to(&to)
            .map_err(|_| Error::msg(m.teleport_failed))
    }

    /// The UUID of an online or saved player by name, also from the server's known players.
    fn resolve_target(&self, name: &str) -> Option<Id> {
        if let Ok(player) = Player::find(name) {
            return Some(id(player.uuid()));
        }
        let stored = self.state().store.find_by_name(name);
        if let Some(found) = stored {
            return Some(found);
        }
        known_players()
            .into_iter()
            .find(|(_, known)| known.eq_ignore_ascii_case(name))
            .map(|(uuid, _)| id(uuid))
    }

    /// The player's home names starting with `prefix` (case-insensitive), sorted.
    fn suggest_homes(&self, player: Id, prefix: &str) -> Vec<String> {
        let prefix = prefix.to_ascii_lowercase();
        self.state()
            .store
            .names(player)
            .into_iter()
            .filter(|name| name.starts_with(&prefix))
            .collect()
    }

    /// Names for the admin commands' player argument: online, saved and known players.
    fn suggest_players(&self, prefix: &str) -> Vec<String> {
        let mut names: BTreeMap<String, String> = BTreeMap::new();
        if let Ok(players) = Player::online() {
            for player in players {
                if let Ok(name) = player.name() {
                    names.entry(name.to_lowercase()).or_insert(name);
                }
            }
        }
        {
            let state = self.state();
            for name in state.store.player_names() {
                names
                    .entry(name.to_lowercase())
                    .or_insert_with(|| name.to_owned());
            }
        }
        for (_, name) in known_players() {
            if !name.is_empty() {
                names.entry(name.to_lowercase()).or_insert(name);
            }
        }
        let lower = prefix.to_lowercase();
        names
            .into_values()
            .filter(|name| name.to_lowercase().starts_with(&lower))
            .collect()
    }

    fn admin_increase(&self, inv: &Invocation<'_>, target: &str) -> Result<()> {
        let m = self.settings.msg;
        let target_id = self
            .resolve_target(target)
            .ok_or_else(|| Error::msg(fill(m.player_not_found, &[("name", target)])))?;
        let max = self.settings.max_home_limit;
        let (from, to) = {
            let mut state = self.state();
            let from = state.store.limit(target_id);
            if from >= max {
                let limit = max.to_string();
                return Err(Error::msg(fill(
                    m.max_limit,
                    &[("player", target), ("limit", &limit)],
                )));
            }
            let to = from + 1;
            state.store.set_limit(target_id, to);
            self.save(&state);
            (from, to)
        };
        let (from, to) = (from.to_string(), to.to_string());
        inv.reply(&ui::line(&[ui::part(
            &fill(
                m.limit_increased,
                &[("player", target), ("from", &from), ("to", &to)],
            ),
            "green",
        )]))?;
        let _ = Player::new(Uuid::from_u128(target_id)).send(ui::line(&[ui::part(
            &fill(m.your_limit_increased, &[("limit", &to)]),
            "green",
        )]));
        Ok(())
    }

    fn admin_decrease(&self, inv: &Invocation<'_>, target: &str) -> Result<()> {
        let m = self.settings.msg;
        let target_id = self
            .resolve_target(target)
            .ok_or_else(|| Error::msg(fill(m.player_not_found, &[("name", target)])))?;
        let (from, to, deleted) = {
            let mut state = self.state();
            let from = state.store.limit(target_id);
            if from <= 1 {
                return Err(Error::msg(fill(m.min_limit, &[("player", target)])));
            }
            let to = from - 1;
            let deleted = state.store.trim_homes(target_id, to);
            state.store.set_limit(target_id, to);
            self.save(&state);
            (from, to, deleted)
        };
        let target_player = Player::new(Uuid::from_u128(target_id));
        for home in &deleted {
            inv.reply(&ui::line(&[ui::part(
                &fill(m.auto_deleted, &[("home", home), ("player", target)]),
                "yellow",
            )]))?;
            let _ = target_player.send(ui::line(&[ui::part(
                &fill(m.auto_deleted_notify, &[("home", home)]),
                "yellow",
            )]));
        }
        let (from, to) = (from.to_string(), to.to_string());
        inv.reply(&ui::line(&[ui::part(
            &fill(
                m.limit_decreased,
                &[("player", target), ("from", &from), ("to", &to)],
            ),
            "green",
        )]))?;
        let _ = target_player.send(ui::line(&[ui::part(
            &fill(m.your_limit_decreased, &[("limit", &to)]),
            "yellow",
        )]));
        Ok(())
    }

    fn admin_get(&self, inv: &Invocation<'_>, target: &str) -> Result<()> {
        let m = self.settings.msg;
        let target_id = self
            .resolve_target(target)
            .ok_or_else(|| Error::msg(fill(m.player_not_found, &[("name", target)])))?;
        let (names, limit) = {
            let state = self.state();
            (state.store.names(target_id), state.store.limit(target_id))
        };
        inv.reply(&ui::line(&[ui::part(
            &fill(m.admin_info_header, &[("player", target)]),
            "gold",
        )]))?;
        let count = names.len().to_string();
        let limit = limit.to_string();
        inv.reply(&ui::line(&[ui::part(
            &fill(m.admin_info_count, &[("count", &count), ("limit", &limit)]),
            "yellow",
        )]))?;
        if names.is_empty() {
            inv.reply(&ui::line(&[ui::part(m.admin_info_none, "gray")]))?;
            return Ok(());
        }
        let mut parts = vec![ui::part(m.admin_info_names, "aqua")];
        for (i, name) in names.iter().enumerate() {
            if i > 0 {
                parts.push(ui::part(", ", "white"));
            }
            parts.push(ui::link(
                name,
                "white",
                &format!("/homeadmin visit {target} {name}"),
                m.admin_visit_hover,
            ));
        }
        inv.reply(&ui::line(&parts))?;
        Ok(())
    }

    fn admin_visit(&self, player: &Player, target: &str, home: &str) -> Result<()> {
        let m = self.settings.msg;
        let target_id = self
            .resolve_target(target)
            .ok_or_else(|| Error::msg(fill(m.player_not_found, &[("name", target)])))?;
        let key = home.to_ascii_lowercase();
        let location = {
            let state = self.state();
            state.store.home(target_id, &key).cloned()
        };
        let location = location.ok_or_else(|| {
            Error::msg(fill(
                m.admin_home_not_found,
                &[("home", home), ("player", target)],
            ))
        })?;
        self.teleport_to(player, &location, home, true)?;
        ui::tell(
            player.uuid(),
            &fill(m.admin_teleported, &[("player", target), ("home", home)]),
            "green",
        );
        Ok(())
    }
}

type Cmd = Command<Homes, Concurrent>;

/// The player running a command, also through `/execute as <player>`.
fn caller(inv: &Invocation<'_>, m: &Messages) -> Result<Player> {
    match inv.sender() {
        Sender::Player(uuid) | Sender::Entity(uuid) => Ok(Player::new(uuid)),
        _ => Err(Error::msg(m.players_only)),
    }
}

/// The player a command sender stands for in suggestions.
fn sender_player(sender: Sender) -> Option<Uuid> {
    match sender {
        Sender::Player(uuid) | Sender::Entity(uuid) => Some(uuid),
        _ => None,
    }
}

fn suggest_homes(this: &Homes, _ctx: &Ctx<'_>, req: &SuggestRequest<'_>) -> Result<Vec<String>> {
    let Some(uuid) = sender_player(req.sender()) else {
        return Ok(Vec::new());
    };
    Ok(this.shared.suggest_homes(id(uuid), req.remaining()))
}

fn suggest_players(this: &Homes, _ctx: &Ctx<'_>, req: &SuggestRequest<'_>) -> Result<Vec<String>> {
    Ok(this.shared.suggest_players(req.remaining()))
}

fn suggest_target_homes(
    this: &Homes,
    _ctx: &Ctx<'_>,
    req: &SuggestRequest<'_>,
) -> Result<Vec<String>> {
    let target = req.string("player").unwrap_or_default();
    let Some(target_id) = this.shared.resolve_target(target) else {
        return Ok(Vec::new());
    };
    Ok(this.shared.suggest_homes(target_id, req.remaining()))
}

fn usage_admin(this: &Homes, _ctx: &Ctx<'_>, _inv: &Invocation<'_>) -> Result<i32> {
    Err(Error::msg(this.shared.settings.msg.admin_usage))
}

fn usage_visit(this: &Homes, _ctx: &Ctx<'_>, _inv: &Invocation<'_>) -> Result<i32> {
    Err(Error::msg(this.shared.settings.msg.visit_usage))
}

fn commands(load: &mut Load<Homes, Concurrent>) -> Result<()> {
    load.permission(PERM_USE, PermissionDefault::True)?;
    load.permission(PERM_ADMIN, PermissionDefault::Op)?;

    load.command(
        Cmd::literal("sethome")
            .requires(PERM_USE)
            .executes(|this, _ctx, inv| {
                let player = caller(inv, this.shared.settings.msg)?;
                this.shared.sethome(&player, None)?;
                Ok(1)
            })
            .then(
                Cmd::argument("name", ArgType::Word)
                    .suggests(suggest_homes)
                    .executes(|this, _ctx, inv| {
                        let player = caller(inv, this.shared.settings.msg)?;
                        let name = inv.string("name").unwrap_or_default();
                        this.shared.sethome(&player, Some(name))?;
                        Ok(1)
                    }),
            ),
    )?;
    load.command(
        Cmd::literal("home")
            .requires(PERM_USE)
            .executes(|this, _ctx, inv| {
                let player = caller(inv, this.shared.settings.msg)?;
                this.shared.home(&player, None)?;
                Ok(1)
            })
            .then(
                Cmd::argument("name", ArgType::Word)
                    .suggests(suggest_homes)
                    .executes(|this, _ctx, inv| {
                        let player = caller(inv, this.shared.settings.msg)?;
                        let name = inv.string("name").unwrap_or_default();
                        this.shared.home(&player, Some(name))?;
                        Ok(1)
                    }),
            ),
    )?;
    load.command(
        Cmd::literal("delhome")
            .requires(PERM_USE)
            .executes(|this, _ctx, inv| {
                caller(inv, this.shared.settings.msg)?;
                Err(Error::msg(this.shared.settings.msg.delhome_usage))
            })
            .then(
                Cmd::argument("name", ArgType::Word)
                    .suggests(suggest_homes)
                    .executes(|this, _ctx, inv| {
                        let player = caller(inv, this.shared.settings.msg)?;
                        let name = inv.string("name").unwrap_or_default();
                        this.shared.delhome(&player, name)?;
                        Ok(1)
                    }),
            ),
    )?;
    load.command(
        Cmd::literal("homes")
            .requires(PERM_USE)
            .executes(|this, _ctx, inv| {
                let player = caller(inv, this.shared.settings.msg)?;
                this.shared.homes(&player)?;
                Ok(1)
            }),
    )?;
    load.command(
        Cmd::literal("homeadmin")
            .requires(PERM_ADMIN)
            .executes(usage_admin)
            .then(
                Cmd::literal("increase").executes(usage_admin).then(
                    Cmd::argument("player", ArgType::Word)
                        .suggests(suggest_players)
                        .executes(|this, _ctx, inv| {
                            let target = inv.string("player").unwrap_or_default();
                            this.shared.admin_increase(inv, target)?;
                            Ok(1)
                        }),
                ),
            )
            .then(
                Cmd::literal("decrease").executes(usage_admin).then(
                    Cmd::argument("player", ArgType::Word)
                        .suggests(suggest_players)
                        .executes(|this, _ctx, inv| {
                            let target = inv.string("player").unwrap_or_default();
                            this.shared.admin_decrease(inv, target)?;
                            Ok(1)
                        }),
                ),
            )
            .then(
                Cmd::literal("get").executes(usage_admin).then(
                    Cmd::argument("player", ArgType::Word)
                        .suggests(suggest_players)
                        .executes(|this, _ctx, inv| {
                            let target = inv.string("player").unwrap_or_default();
                            this.shared.admin_get(inv, target)?;
                            Ok(1)
                        }),
                ),
            )
            .then(
                Cmd::literal("visit").executes(usage_visit).then(
                    Cmd::argument("player", ArgType::Word)
                        .suggests(suggest_players)
                        .executes(usage_visit)
                        .then(
                            Cmd::argument("home_name", ArgType::Word)
                                .suggests(suggest_target_homes)
                                .executes(|this, _ctx, inv| {
                                    let player = caller(inv, this.shared.settings.msg)?;
                                    let target = inv.string("player").unwrap_or_default();
                                    let home = inv.string("home_name").unwrap_or_default();
                                    this.shared.admin_visit(&player, target, home)?;
                                    Ok(1)
                                }),
                        ),
                ),
            ),
    )?;
    Ok(())
}

fn events(load: &mut Load<Homes, Concurrent>) -> Result<()> {
    load.on::<event::PlayerJoin>().handle(|this, _ctx, e| {
        this.shared.on_join(e.player(), e.name());
        Ok(())
    })?;
    Ok(())
}

#[derive(Debug)]
struct Homes {
    shared: Arc<Shared>,
}

impl ConcurrentPlugin for Homes {
    fn load(load: &mut Load<Self, Concurrent>) -> Result<Self> {
        let config = load.config(include_str!("../config.toml"))?;
        let settings = Settings::read(&config);
        let file = soulshale_plugin::data_dir()?.join("homes.txt");
        let mut store = match std::fs::read_to_string(&file) {
            Ok(text) => store::parse(&text),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Store::default(),
            // Starting empty would let the next save drop every home.
            Err(e) => return Err(Error::msg(format!("cannot read {}: {e}", file.display()))),
        };
        if store.clamp_limits(settings.max_home_limit) {
            write_store(&file, &store);
        }
        soulshale_plugin::info!(
            "{} players, {} homes",
            store.player_count(),
            store.home_count()
        );
        events(load)?;
        commands(load)?;
        Ok(Homes {
            shared: Arc::new(Shared {
                settings,
                file,
                state: Mutex::new(State {
                    store,
                    pending: HashMap::new(),
                }),
            }),
        })
    }
}

soulshale_plugin::export_plugin!(concurrent Homes);
