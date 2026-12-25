//! What the commands say: translated for players, in English for the console.

use soulshale_plugin::{Component, Player, Text, TextColor, Uuid, info, translations, warn};

/// The plugin's colours.
pub const ACCENT: &str = "#ffb347";
pub const PLAIN: &str = "gray";
pub const VALUE: &str = "white";
pub const ERROR: &str = "#ff6b6b";

fn colour(name: &str) -> TextColor {
    // The names below are all colours.
    TextColor::parse(name).unwrap_or(TextColor::WHITE)
}

/// A translated line in a colour, its values in white.
pub fn line(name: &str, key: &str, values: &[&str]) -> Component {
    let values = values
        .iter()
        .map(|v| Component::text(*v).color(colour(VALUE)));
    Component::translatable(format!("soulmotd.{key}"))
        .color(colour(name))
        .args(values)
}

/// The English words of a key, for the console.
fn english(key: &str, values: &[&str]) -> String {
    let full = format!("soulmotd.{key}");
    let mut text = translations::pattern(&full, "en_us").unwrap_or(full);
    for value in values {
        text = text.replacen("%s", value, 1);
    }
    text
}

fn deliver(to: Uuid, text: Component) {
    if let Err(e) = Player::new(to).send(text) {
        warn!("a message cannot be sent: {e}");
    }
}

/// Says a translated line to a player, or to the console (`None`).
pub fn say(to: Option<Uuid>, name: &str, key: &str, values: &[&str]) {
    match to {
        Some(to) => deliver(to, line(name, key, values)),
        None => info!("{}", english(key, values)),
    }
}

/// Says words that have no translation: what is wrong with a file.
pub fn problem(to: Option<Uuid>, words: &str) {
    match to {
        Some(to) => deliver(to, Component::text(words).color(colour(ERROR))),
        None => warn!("{words}"),
    }
}

/// Sends a ready text to a player, its words to the console.
pub fn show(to: Option<Uuid>, text: Text, words: &str) {
    match to {
        Some(to) => {
            if let Err(e) = Player::new(to).send(text) {
                warn!("a message cannot be sent: {e}");
            }
        }
        None => info!("{words}"),
    }
}
