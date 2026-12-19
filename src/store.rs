//! The homes file (`homes.txt`) and the data it keeps: every player's last name, home limit
//! and homes. One rule per line:
//!
//! ```text
//! player <uuid> <name>
//! limit <uuid> <limit>
//! home <uuid> <home> <world> <x> <y> <z> <yaw> <pitch>
//! ```
//!
//! `<world>` is the key [`crate::world_key`] gives a world; characters besides letters,
//! digits and `:_-./` are percent-encoded. Home names are stored lower-cased.

use std::collections::BTreeMap;
use std::io;
use std::path::Path;

use soulshale_plugin::abi::Uuid;

/// Homes a player has without any given by an admin.
pub const DEFAULT_LIMIT: u32 = 1;

/// The longest home name.
pub const MAX_NAME_LEN: usize = 30;

/// A saved home location.
#[derive(Clone, Debug, PartialEq)]
pub struct Home {
    /// The stable key of the home's world ([`crate::world_key`]).
    pub world: String,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub yaw: f32,
    pub pitch: f32,
}

/// One player's record.
#[derive(Clone, Debug, PartialEq)]
pub struct PlayerHomes {
    /// The player's name as last seen, for admin commands by name.
    pub name: String,
    pub limit: u32,
    /// Lower-cased home name -> location.
    pub homes: BTreeMap<String, Home>,
}

impl Default for PlayerHomes {
    fn default() -> Self {
        PlayerHomes {
            name: String::new(),
            limit: DEFAULT_LIMIT,
            homes: BTreeMap::new(),
        }
    }
}

/// Everything `homes.txt` keeps, keyed by player UUID as `u128`.
#[derive(Debug, Default, PartialEq)]
pub struct Store {
    players: BTreeMap<u128, PlayerHomes>,
}

impl Store {
    pub fn player_count(&self) -> usize {
        self.players.len()
    }

    pub fn home_count(&self) -> usize {
        self.players.values().map(|p| p.homes.len()).sum()
    }

    /// Names of the players in the file, for suggestions.
    pub fn player_names(&self) -> impl Iterator<Item = &str> {
        self.players
            .values()
            .map(|p| p.name.as_str())
            .filter(|name| !name.is_empty())
    }

    /// The player's home limit (`1` when none was given).
    pub fn limit(&self, player: u128) -> u32 {
        self.players
            .get(&player)
            .map_or(DEFAULT_LIMIT, |p| p.limit.max(DEFAULT_LIMIT))
    }

    /// How many homes the player has.
    pub fn homes_count(&self, player: u128) -> usize {
        self.players.get(&player).map_or(0, |p| p.homes.len())
    }

    /// The player's home names (lower-cased), sorted.
    pub fn names(&self, player: u128) -> Vec<String> {
        self.players
            .get(&player)
            .map(|p| p.homes.keys().cloned().collect())
            .unwrap_or_default()
    }

    /// A home by its lower-cased name.
    pub fn home(&self, player: u128, name: &str) -> Option<&Home> {
        self.players.get(&player)?.homes.get(name)
    }

    /// Adds or replaces a home; `name` is lower-cased.
    pub fn set_home(&mut self, player: u128, name: &str, home: Home) {
        self.players
            .entry(player)
            .or_default()
            .homes
            .insert(name.to_owned(), home);
    }

    /// Deletes a home by its lower-cased name; whether there was one.
    pub fn delete_home(&mut self, player: u128, name: &str) -> bool {
        self.players
            .get_mut(&player)
            .is_some_and(|p| p.homes.remove(name).is_some())
    }

    /// Sets the player's home limit (at least 1).
    pub fn set_limit(&mut self, player: u128, limit: u32) {
        self.players.entry(player).or_default().limit = limit.max(DEFAULT_LIMIT);
    }

    /// Deletes the last homes alphabetically until the player has at most `limit`; returns the
    /// deleted names in alphabetical order.
    pub fn trim_homes(&mut self, player: u128, limit: u32) -> Vec<String> {
        let keep = limit as usize;
        let Some(p) = self.players.get_mut(&player) else {
            return Vec::new();
        };
        if p.homes.len() <= keep {
            return Vec::new();
        }
        let names: Vec<String> = p.homes.keys().cloned().collect();
        let mut deleted = Vec::new();
        for name in names.into_iter().skip(keep) {
            p.homes.remove(&name);
            deleted.push(name);
        }
        deleted
    }

    /// Records the player's name; whether it changed.
    pub fn touch_name(&mut self, player: u128, name: &str) -> bool {
        let entry = self.players.entry(player).or_default();
        if entry.name == name {
            false
        } else {
            entry.name = name.to_owned();
            true
        }
    }

    /// The player saved under a name (case-insensitive), for admin commands.
    pub fn find_by_name(&self, name: &str) -> Option<u128> {
        self.players
            .iter()
            .find(|(_, p)| !p.name.is_empty() && p.name.eq_ignore_ascii_case(name))
            .map(|(&player, _)| player)
    }

    /// Clamps every stored limit into `1..=max`; whether anything changed.
    pub fn clamp_limits(&mut self, max: u32) -> bool {
        let max = max.max(DEFAULT_LIMIT);
        let mut changed = false;
        for p in self.players.values_mut() {
            let limit = p.limit.clamp(DEFAULT_LIMIT, max);
            if p.limit != limit {
                p.limit = limit;
                changed = true;
            }
        }
        changed
    }
}

/// Home names: 1 to 30 letters, digits, underscores or hyphens.
pub fn valid_home_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= MAX_NAME_LEN
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

/// The file's text for a store, players in UUID order.
pub fn format(store: &Store) -> String {
    let mut out = String::new();
    for (&player, p) in &store.players {
        let uuid = format_uuid(Uuid::from_u128(player));
        if !p.name.is_empty() {
            let name = p.name.replace(['\n', '\r'], " ");
            out.push_str(&format!("player {uuid} {name}\n"));
        }
        out.push_str(&format!("limit {uuid} {}\n", p.limit.max(DEFAULT_LIMIT)));
        for (name, h) in &p.homes {
            out.push_str(&format!(
                "home {uuid} {name} {} {} {} {} {} {}\n",
                encode_world(&h.world),
                h.x,
                h.y,
                h.z,
                h.yaw,
                h.pitch
            ));
        }
    }
    out
}

/// Reads the file's text; lines that do not parse are skipped.
pub fn parse(text: &str) -> Store {
    let mut store = Store::default();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let mut parts = line.split_whitespace();
        match parts.next() {
            Some("player") => {
                let rest = line["player".len()..].trim_start();
                let (uuid, name) = rest.split_once(' ').unwrap_or((rest, ""));
                if let Some(player) = parse_uuid(uuid.trim()).map(Uuid::to_u128) {
                    store.players.entry(player).or_default().name = name.trim().to_owned();
                }
            }
            Some("limit") => {
                let (Some(uuid), Some(limit)) = (parts.next(), parts.next()) else {
                    continue;
                };
                let (Some(player), Ok(limit)) =
                    (parse_uuid(uuid).map(Uuid::to_u128), limit.parse::<u32>())
                else {
                    continue;
                };
                store.players.entry(player).or_default().limit = limit.max(DEFAULT_LIMIT);
            }
            Some("home") => {
                let fields: Vec<&str> = parts.collect();
                let [uuid, name, world, x, y, z, yaw, pitch] = fields.as_slice() else {
                    continue;
                };
                let Some(player) = parse_uuid(uuid).map(Uuid::to_u128) else {
                    continue;
                };
                let Some(world) = decode_world(world) else {
                    continue;
                };
                let (Ok(x), Ok(y), Ok(z), Ok(yaw), Ok(pitch)) = (
                    x.parse::<f64>(),
                    y.parse::<f64>(),
                    z.parse::<f64>(),
                    yaw.parse::<f32>(),
                    pitch.parse::<f32>(),
                ) else {
                    continue;
                };
                if [x, y, z].iter().any(|v| !v.is_finite())
                    || !yaw.is_finite()
                    || !pitch.is_finite()
                    || !valid_home_name(name)
                {
                    continue;
                }
                store.players.entry(player).or_default().homes.insert(
                    (*name).to_ascii_lowercase(),
                    Home {
                        world,
                        x,
                        y,
                        z,
                        yaw,
                        pitch,
                    },
                );
            }
            _ => {}
        }
    }
    store
}

/// Writes through a temporary file, so a crash never leaves half a file.
pub fn write(file: &Path, text: &str) -> io::Result<()> {
    if let Some(parent) = file.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let tmp = file.with_extension("tmp");
    std::fs::write(&tmp, text)?;
    std::fs::rename(&tmp, file)
}

/// A UUID as `xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx`.
pub fn format_uuid(uuid: Uuid) -> String {
    let hex = format!("{:032x}", uuid.to_u128());
    format!(
        "{}-{}-{}-{}-{}",
        &hex[0..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..32]
    )
}

/// Parses a UUID with or without hyphens.
pub fn parse_uuid(text: &str) -> Option<Uuid> {
    let hex: String = text.chars().filter(|&c| c != '-').collect();
    if hex.len() != 32 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    u128::from_str_radix(&hex, 16).ok().map(Uuid::from_u128)
}

/// A world key as one whitespace-free token: letters, digits and `:_-./` stay, every other
/// byte becomes `%XX`.
pub fn encode_world(world: &str) -> String {
    let mut out = String::with_capacity(world.len());
    for &b in world.as_bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b':' | b'_' | b'-' | b'.' | b'/') {
            out.push(char::from(b));
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// The inverse of [`encode_world`]; `None` for broken escapes or non-UTF-8.
pub fn decode_world(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            let hi = bytes.get(i + 1)?;
            let lo = bytes.get(i + 2)?;
            let digit = |c: u8| char::from(c).to_digit(16);
            out.push((digit(*hi)? * 16 + digit(*lo)?) as u8);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn home(world: &str, x: f64, y: f64, z: f64) -> Home {
        Home {
            world: world.to_owned(),
            x,
            y,
            z,
            yaw: 90.0,
            pitch: -12.5,
        }
    }

    #[test]
    fn uuid_text_round_trip() {
        let u = Uuid {
            hi: 0x0123_4567_89ab_cdef,
            lo: 0xfedc_ba98_7654_3210,
        };
        let n = 0x0123_4567_89ab_cdef_fedc_ba98_7654_3210;
        assert_eq!(format_uuid(u), "01234567-89ab-cdef-fedc-ba9876543210");
        assert_eq!(
            parse_uuid("01234567-89ab-cdef-fedc-ba9876543210").map(Uuid::to_u128),
            Some(n)
        );
        assert_eq!(
            parse_uuid("0123456789abcdeffedcba9876543210").map(Uuid::to_u128),
            Some(n)
        );
        assert_eq!(parse_uuid("not-a-uuid").map(Uuid::to_u128), None);
        assert_eq!(
            parse_uuid("01234567-89ab-cdef-fedc-ba987654321").map(Uuid::to_u128),
            None
        );
        assert_eq!(parse_uuid("").map(Uuid::to_u128), None);
    }

    #[test]
    fn home_names() {
        assert!(valid_home_name("home"));
        assert!(valid_home_name("Base_2-x"));
        assert!(valid_home_name(&"a".repeat(MAX_NAME_LEN)));
        assert!(!valid_home_name(""));
        assert!(!valid_home_name(&"a".repeat(MAX_NAME_LEN + 1)));
        assert!(!valid_home_name("a b"));
        assert!(!valid_home_name("дом"));
        assert!(!valid_home_name("a.b"));
    }

    #[test]
    fn world_encoding_round_trip() {
        for key in [
            "minecraft:the_nether",
            "my world",
            "100%",
            "world/one",
            "мой мир",
        ] {
            assert_eq!(decode_world(&encode_world(key)).as_deref(), Some(key));
        }
        assert_eq!(encode_world("my world"), "my%20world");
        assert_eq!(decode_world("bad%2"), None);
        assert_eq!(decode_world("bad%zz"), None);
    }

    #[test]
    fn file_round_trip() {
        let mut store = Store::default();
        store.touch_name(1, "Steve Smith");
        store.set_home(1, "home", home("minecraft:overworld", 1.5, 64.0, -20.25));
        store.set_home(1, "base", home("world two", -100.0, 70.0, 42.0));
        store.set_limit(1, 3);
        store.touch_name(2, "Alex");
        let text = format(&store);
        assert_eq!(
            text,
            "player 00000000-0000-0000-0000-000000000001 Steve Smith\n\
             limit 00000000-0000-0000-0000-000000000001 3\n\
             home 00000000-0000-0000-0000-000000000001 base world%20two -100 70 42 90 -12.5\n\
             home 00000000-0000-0000-0000-000000000001 home minecraft:overworld 1.5 64 -20.25 90 -12.5\n\
             player 00000000-0000-0000-0000-000000000002 Alex\n\
             limit 00000000-0000-0000-0000-000000000002 1\n"
        );
        assert_eq!(parse(&text), store);
    }

    #[test]
    fn parser_skips_bad_lines() {
        let text = "\
# comment
limit not-a-uuid 3
limit 00000000-0000-0000-0000-000000000001 nope
home 00000000-0000-0000-0000-000000000001 home minecraft:overworld 1 2 3 4
home 00000000-0000-0000-0000-000000000001 home minecraft:overworld NaN 2 3 4 5
home 00000000-0000-0000-0000-000000000001 bad.name minecraft:overworld 1 2 3 4 5
home 00000000-0000-0000-0000-000000000001 good minecraft:overworld 1 2 3 4 5
unknown line
";
        let store = parse(text);
        assert_eq!(store.names(1), ["good"]);
        assert_eq!(store.limit(1), 1);
        assert_eq!(store.homes_count(1), 1);
    }

    #[test]
    fn limits_and_homes() {
        let mut store = Store::default();
        assert_eq!(store.limit(7), 1);
        assert_eq!(store.homes_count(7), 0);
        assert!(store.names(7).is_empty());
        assert!(store.home(7, "home").is_none());
        store.set_limit(7, 0);
        assert_eq!(store.limit(7), 1);
        store.set_limit(7, 5);
        assert_eq!(store.limit(7), 5);
        store.touch_name(7, "Bob");
        assert!(!store.touch_name(7, "Bob"));
        assert!(store.touch_name(7, "Bobby"));
        assert_eq!(store.find_by_name("bobby"), Some(7));
        assert_eq!(store.find_by_name("alice"), None);
        assert_eq!(store.player_names().collect::<Vec<_>>(), ["Bobby"]);
        let saved = home("minecraft:overworld", 0.0, 64.0, 0.0);
        store.set_home(7, "home", saved.clone());
        assert_eq!(store.home(7, "home"), Some(&saved));
        assert_eq!(store.names(7), ["home"]);
        assert_eq!(store.home_count(), 1);
        assert!(store.delete_home(7, "home"));
        assert!(!store.delete_home(7, "home"));
        assert_eq!(store.home_count(), 0);
    }

    #[test]
    fn trimming_deletes_last_homes() {
        let mut store = Store::default();
        for name in ["alpha", "beta", "gamma", "delta"] {
            store.set_home(1, name, home("minecraft:overworld", 0.0, 64.0, 0.0));
        }
        assert_eq!(store.trim_homes(1, 4), Vec::<String>::new());
        assert_eq!(store.trim_homes(1, 2), ["delta", "gamma"]);
        assert_eq!(store.names(1), ["alpha", "beta"]);
        assert_eq!(store.trim_homes(9, 1), Vec::<String>::new());
        assert_eq!(store.names(1), ["alpha", "beta"]);
    }

    #[test]
    fn clamping_limits() {
        let mut store = Store::default();
        store.set_limit(1, 10);
        store.set_limit(2, 3);
        assert!(store.clamp_limits(5));
        assert_eq!(store.limit(1), 5);
        assert_eq!(store.limit(2), 3);
        assert!(!store.clamp_limits(5));
        assert!(!store.clamp_limits(10));
    }
}
