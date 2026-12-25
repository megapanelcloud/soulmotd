//! `config.toml` into checked [`Settings`]. A wrong file gives one message that says where.

use serde::Deserialize;

use crate::logic::count::{CountRules, Max, Online};
use crate::logic::settings::{Hover, IconChoice, Motd, Order, Settings};

pub const DEFAULT: &str = include_str!("../config.toml");

const VERSION: u32 = 1;
const MAX_MOTDS: usize = 50;
/// The longest line of a message, in characters.
const MAX_LINE: usize = 512;
/// The client shows no more names than this anyway.
const MAX_HOVER_LINES: usize = 12;
const DAY: u64 = 86_400;

#[derive(Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "kebab-case")]
struct File {
    config_version: u32,
    order: String,
    rotate_seconds: u64,
    motd_enabled: bool,
    icon_enabled: bool,
    keep_awake: bool,
    motd: Vec<MotdFile>,
    players: PlayersFile,
    hover: HoverFile,
    vanish: VanishFile,
}

impl Default for File {
    fn default() -> File {
        File {
            config_version: VERSION,
            order: "random".to_owned(),
            rotate_seconds: 30,
            motd_enabled: true,
            icon_enabled: true,
            keep_awake: true,
            motd: Vec::new(),
            players: PlayersFile::default(),
            hover: HoverFile::default(),
            vanish: VanishFile::default(),
        }
    }
}

#[derive(Deserialize)]
#[serde(default, deny_unknown_fields)]
struct MotdFile {
    line1: String,
    line2: String,
    icon: String,
}

impl Default for MotdFile {
    fn default() -> MotdFile {
        MotdFile {
            line1: String::new(),
            line2: String::new(),
            icon: "random".to_owned(),
        }
    }
}

#[derive(Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "kebab-case")]
struct PlayersFile {
    online: Number,
    max: Number,
    allow_over_max: bool,
    hide_count: bool,
}

impl Default for PlayersFile {
    fn default() -> PlayersFile {
        PlayersFile {
            online: Number::Text("real".to_owned()),
            max: Number::Text("server".to_owned()),
            allow_over_max: false,
            hide_count: false,
        }
    }
}

/// `max = 100` as well as `max = "100"`.
#[derive(Deserialize)]
#[serde(
    untagged,
    expecting = "expected a whole number or a text such as \"25%\""
)]
enum Number {
    Plain(i64),
    Text(String),
}

impl Number {
    fn text(&self) -> String {
        match self {
            Number::Plain(n) => n.to_string(),
            Number::Text(t) => t.clone(),
        }
    }
}

#[derive(Deserialize)]
#[serde(default, deny_unknown_fields)]
struct HoverFile {
    mode: String,
    lines: Vec<String>,
}

impl Default for HoverFile {
    fn default() -> HoverFile {
        HoverFile {
            mode: "players".to_owned(),
            lines: Vec::new(),
        }
    }
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "kebab-case")]
struct VanishFile {
    ignore_player_hiders: bool,
}

fn line(text: String, what: &str) -> Result<String, String> {
    if text.chars().count() > MAX_LINE {
        return Err(format!("{what} is longer than {MAX_LINE} characters"));
    }
    if text.contains('§') {
        return Err(format!(
            "{what} has § codes; write colours as tags such as <gold> or <#ff8800>"
        ));
    }
    if text.contains('\n') || text.contains("<newline>") || text.contains("<br>") {
        return Err(format!("{what} has a line break; use line1 and line2"));
    }
    Ok(text)
}

fn icon(name: String, number: usize) -> Result<IconChoice, String> {
    match name.as_str() {
        "" | "server" => Ok(IconChoice::Server),
        "random" => Ok(IconChoice::Random),
        _ if name.contains(['/', '\\']) || name.ends_with(".png") => Err(format!(
            "motd {number}: icon = \"{name}\" is a name from the icons folder without \".png\""
        )),
        _ => Ok(IconChoice::Named(name)),
    }
}

fn motds(files: Vec<MotdFile>, enabled: bool) -> Result<Vec<Motd>, String> {
    if files.len() > MAX_MOTDS {
        return Err(format!("more than {MAX_MOTDS} [[motd]] blocks"));
    }
    if enabled && files.is_empty() {
        return Err("motd-enabled is true, but there is no [[motd]] block".to_owned());
    }
    files
        .into_iter()
        .zip(1..)
        .map(|(motd, number)| {
            Ok(Motd {
                line1: line(motd.line1, &format!("motd {number}: line1"))?,
                line2: line(motd.line2, &format!("motd {number}: line2"))?,
                icon: icon(motd.icon, number)?,
            })
        })
        .collect()
}

fn hover(file: HoverFile) -> Result<Hover, String> {
    match file.mode.as_str() {
        "players" => Ok(Hover::Players),
        "off" => Ok(Hover::Off),
        "lines" if file.lines.len() > MAX_HOVER_LINES => {
            Err(format!("[hover] has more than {MAX_HOVER_LINES} lines"))
        }
        "lines" => {
            let lines = file.lines.into_iter().zip(1..);
            let lines = lines.map(|(l, n)| line(l, &format!("[hover] line {n}")));
            Ok(Hover::Lines(lines.collect::<Result<_, _>>()?))
        }
        other => Err(format!(
            "[hover] mode = \"{other}\" is none of \"players\", \"lines\", \"off\""
        )),
    }
}

fn order(name: &str, seconds: u64) -> Result<Order, String> {
    match name {
        "random" => Ok(Order::Random),
        "rotate" if (1..=DAY).contains(&seconds) => Ok(Order::Rotate(seconds)),
        "rotate" => Err(format!("rotate-seconds must be 1 to {DAY}")),
        other => Err(format!(
            "order = \"{other}\" is neither \"random\" nor \"rotate\""
        )),
    }
}

/// Where a TOML error is, and what is wrong there, on one line.
fn toml_error(text: &str, error: &toml::de::Error) -> String {
    let message = error.message().replace('\n', " ");
    match error.span().and_then(|span| text.get(..span.start)) {
        Some(before) => format!("line {}: {message}", before.matches('\n').count() + 1),
        None => message,
    }
}

/// The settings of a `config.toml`.
pub fn parse(text: &str) -> Result<Settings, String> {
    let file: File = toml::from_str(text).map_err(|e| toml_error(text, &e))?;
    if file.config_version != VERSION {
        return Err(format!(
            "config-version is {}, this release reads {VERSION}",
            file.config_version
        ));
    }
    let players = file.players;
    let counts = CountRules {
        online: Online::parse(&players.online.text()).map_err(|e| format!("[players] {e}"))?,
        max: Max::parse(&players.max.text()).map_err(|e| format!("[players] {e}"))?,
        allow_over_max: players.allow_over_max,
    };
    Ok(Settings {
        order: order(&file.order, file.rotate_seconds)?,
        motd_enabled: file.motd_enabled,
        icon_enabled: file.icon_enabled,
        keep_awake: file.keep_awake,
        motds: motds(file.motd, file.motd_enabled)?,
        counts,
        hide_count: players.hide_count,
        hover: hover(file.hover)?,
        ignore_player_hiders: file.vanish.ignore_player_hiders,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shipped_file_is_right() {
        let settings = parse(DEFAULT).unwrap();
        assert!(settings.motd_enabled && settings.icon_enabled);
        assert_eq!(settings.motds.len(), 2);
        assert_eq!(settings.counts, CountRules::default());
        assert_eq!(settings.hover, Hover::Players);
        assert_eq!(settings.order, Order::Random);
    }

    fn wrong(text: &str) -> String {
        parse(text).unwrap_err()
    }

    #[test]
    fn mistakes_say_where() {
        let motd = "[[motd]]\nline1 = \"a\"\n";
        assert!(wrong("order = \"random\"\nmaxx = 3").starts_with("line 2: unknown field `maxx`"));
        assert!(wrong("order = \"").starts_with("line 1:"));
        assert!(wrong("").contains("no [[motd]] block"));
        assert!(wrong(&format!("config-version = 2\n{motd}")).contains("config-version is 2"));
        assert!(wrong(&format!("order = \"abc\"\n{motd}")).contains("neither"));
        assert!(wrong(&format!("{motd}[players]\nmax = \"many\"")).contains("[players] max"));
        let number = wrong(&format!("{motd}[players]\nonline = 2.5"));
        assert!(
            number.contains("expected a whole number or a text"),
            "{number}"
        );
        assert!(wrong(&format!("{motd}[hover]\nmode = \"x\"")).contains("[hover] mode"));
        assert!(wrong(&format!("{motd}icon = \"../x\"")).contains("motd 1: icon"));
        assert!(wrong("[[motd]]\nline2 = \"§ahi\"").contains("motd 1: line2 has § codes"));
    }

    #[test]
    fn numbers_and_texts_alike() {
        let text = "motd-enabled = false\norder = \"rotate\"\n[players]\nonline = 3\nmax = 100";
        let settings = parse(text).unwrap();
        assert_eq!(settings.counts.online, Online::Add(3));
        assert_eq!(settings.counts.max, Max::Fixed(100));
        assert_eq!(settings.order, Order::Rotate(30));
    }
}
