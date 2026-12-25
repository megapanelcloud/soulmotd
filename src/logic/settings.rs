//! The settings, checked: what `config.toml` says in the types the rest works with.

use super::count::CountRules;

/// Which message a ping gets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Order {
    /// Any of them, anew for every ping.
    Random,
    /// The next one after this many seconds.
    Rotate(u64),
}

/// The icon of a message.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum IconChoice {
    /// The server's own `server-icon.png`.
    Server,
    /// Any file of the icons folder.
    Random,
    /// The file with this name.
    Named(String),
}

/// One message of the day.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Motd {
    pub line1: String,
    pub line2: String,
    pub icon: IconChoice,
}

/// What hovering over the player count shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Hover {
    /// The names of players, as the server picks them.
    Players,
    /// Lines of the config.
    Lines(Vec<String>),
    /// Nothing.
    Off,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub order: Order,
    pub motd_enabled: bool,
    pub icon_enabled: bool,
    /// Whether an empty server stays awake and so keeps this entry.
    pub keep_awake: bool,
    pub motds: Vec<Motd>,
    pub counts: CountRules,
    pub hide_count: bool,
    pub hover: Hover,
    pub ignore_player_hiders: bool,
}

/// What is used while `config.toml` cannot be read: the server list stays the server's own.
/// Hidden players are still left out.
impl Default for Settings {
    fn default() -> Settings {
        Settings {
            order: Order::Random,
            motd_enabled: false,
            icon_enabled: false,
            keep_awake: false,
            motds: Vec::new(),
            counts: CountRules::default(),
            hide_count: false,
            hover: Hover::Players,
            ignore_player_hiders: false,
        }
    }
}
