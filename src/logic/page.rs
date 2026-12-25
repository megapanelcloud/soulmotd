//! What a ping is answered with, prepared ahead: the ping itself only picks from it.

use std::collections::{BTreeMap, HashSet};
use std::sync::Arc;

use serde_json::{Value, json};
use soulshale_plugin::Text;

use super::count::Counts;
use super::legacy;
use super::markup;
use super::settings::{Hover, IconChoice, Order, Settings};

/// The data URLs of the icons folder by file name without `.png`.
pub type Icons = BTreeMap<String, Arc<str>>;

/// The most UTF-16 units a status answer may have; a longer one is not sent at all.
const STATUS_LIMIT: usize = 32_767;
/// What the server writes around our texts: the version, the numbers, the keys.
const STATUS_FRAME: usize = 500;
/// The most the server's own list of names takes.
const SERVER_SAMPLE: usize = 1_500;
/// The nil UUID's players did not allow to be named.
const NOBODY: u128 = 0;

/// The lines of the config with the placeholders of other plugins filled in.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Texts {
    pub motds: Vec<(String, String)>,
    pub hover: Vec<String>,
}

impl Texts {
    /// The config's lines, each passed through `fill`.
    pub fn of(settings: &Settings, mut fill: impl FnMut(&str) -> String) -> Texts {
        let motds = settings.motds.iter();
        let motds = motds.map(|m| (fill(&m.line1), fill(&m.line2))).collect();
        let hover = match &settings.hover {
            Hover::Lines(lines) => lines.iter().map(|l| fill(l)).collect(),
            _ => Vec::new(),
        };
        Texts { motds, hover }
    }
}

/// One message as a ping sends it.
#[derive(Debug, Default)]
pub struct Card {
    /// The text as a JSON component; `None` leaves the server's.
    pub motd: Option<String>,
    /// The icons one of which goes with it; none leaves the server's.
    pub icons: Vec<Arc<str>>,
}

/// The names shown when hovering.
#[derive(Debug, Default, PartialEq, Eq)]
pub enum Sample {
    /// The server's, without the hidden players.
    #[default]
    Server,
    /// These, as JSON.
    Fixed(String),
}

#[derive(Debug, Default)]
pub struct Page {
    pub counts: Counts,
    pub cards: Vec<Card>,
    pub sample: Sample,
    pub hide_count: bool,
}

/// A line of the config as a component, the numbers filled in.
fn component(line: &str, counts: Counts) -> Value {
    let text = Text::mini(&markup::numbers(line, counts));
    if !text.is_json() {
        return json!({ "text": text.as_str() });
    }
    serde_json::from_str(text.as_str()).unwrap_or_else(|_| json!({ "text": text.as_str() }))
}

/// Both lines as one component; neither passes its colours on to the other.
fn motd(lines: &(String, String), counts: Counts) -> String {
    let (first, second) = (component(&lines.0, counts), component(&lines.1, counts));
    json!({ "text": "", "extra": [first, { "text": "\n" }, second] }).to_string()
}

fn hover_sample(lines: &[String], counts: Counts) -> String {
    let nobody = "00000000-0000-0000-0000-000000000000";
    let names: Vec<Value> = lines
        .iter()
        .map(|l| json!({ "name": legacy::section(&component(l, counts)), "id": nobody }))
        .collect();
    Value::Array(names).to_string()
}

fn icons_of(choice: &IconChoice, icons: &Icons) -> Vec<Arc<str>> {
    match choice {
        IconChoice::Server => Vec::new(),
        IconChoice::Random => icons.values().cloned().collect(),
        IconChoice::Named(name) => icons.get(name).cloned().into_iter().collect(),
    }
}

/// The length of a text as the protocol counts it.
fn units(text: &str) -> usize {
    text.encode_utf16().count()
}

/// The messages that name an icon there is no usable file for.
pub fn missing_icons(settings: &Settings, icons: &Icons) -> Vec<String> {
    if !settings.icon_enabled || !settings.motd_enabled {
        return Vec::new();
    }
    let motds = (1..).zip(&settings.motds);
    motds
        .filter_map(|(number, motd)| match &motd.icon {
            IconChoice::Named(name) if !icons.contains_key(name) => Some(format!(
                "message {number}: there is no usable icons/{name}.png, so the server's icon is shown"
            )),
            _ => None,
        })
        .collect()
}

impl Page {
    /// The page for these numbers, and what had to be left out to keep the answer sendable.
    pub fn render(
        settings: &Settings,
        icons: &Icons,
        texts: &Texts,
        counts: Counts,
    ) -> (Page, Vec<String>) {
        let sample = match &settings.hover {
            Hover::Players => Sample::Server,
            Hover::Lines(_) => Sample::Fixed(hover_sample(&texts.hover, counts)),
            Hover::Off => Sample::Fixed("[]".to_owned()),
        };
        let taken = STATUS_FRAME
            + match &sample {
                Sample::Server => SERVER_SAMPLE,
                Sample::Fixed(json) => units(json),
            };
        let mut problems = Vec::new();
        let mut cards: Vec<Card> = if settings.motd_enabled {
            let cards = settings.motds.iter().zip(&texts.motds).enumerate();
            cards
                .map(|(i, (entry, lines))| {
                    let mut text = Some(motd(lines, counts));
                    if text
                        .as_ref()
                        .is_some_and(|t| taken + units(t) > STATUS_LIMIT)
                    {
                        text = None;
                        problems.push(format!(
                            "message {} is too long for the server list (use fewer gradients \
                             or shorter lines); the server's text is shown instead",
                            i + 1
                        ));
                    }
                    let icons = icons_of(&entry.icon, icons);
                    Card { motd: text, icons }
                })
                .collect()
        } else {
            let icons = icons_of(&IconChoice::Random, icons);
            vec![Card { motd: None, icons }]
        };
        for card in &mut cards {
            if !settings.icon_enabled {
                card.icons.clear();
                continue;
            }
            let text = card.motd.as_ref().map_or(0, |t| units(t));
            let before = card.icons.len();
            card.icons
                .retain(|icon| taken + text + icon.len() <= STATUS_LIMIT);
            if card.icons.len() < before {
                problems.push(
                    "an icon and a message are together too long for the server list; the icon \
                     is left out for that message"
                        .to_owned(),
                );
            }
        }
        problems.dedup();
        let page = Page {
            counts,
            cards,
            sample,
            hide_count: settings.hide_count,
        };
        (page, problems)
    }
}

/// The number of the message a ping gets: `elapsed` seconds since the start, `roll` random.
pub fn pick(order: Order, count: usize, elapsed: u64, roll: u64) -> usize {
    let count = u64::try_from(count.max(1)).unwrap_or(1);
    let index = match order {
        Order::Random => roll % count,
        Order::Rotate(seconds) => elapsed / seconds.max(1) % count,
    };
    usize::try_from(index).unwrap_or(0)
}

fn uuid(entry: &Value) -> Option<u128> {
    let text = entry.get("id")?.as_str()?.replace('-', "");
    u128::from_str_radix(&text, 16).ok()
}

/// The server's list of names with only players who may be seen. Entries without a name stay,
/// as far as there are players left for them.
pub fn visible_sample(server: &str, visible: &HashSet<u128>) -> String {
    let entries: Vec<Value> = serde_json::from_str(server).unwrap_or_default();
    let named = |e: &Value| uuid(e).filter(|id| *id != NOBODY);
    let shown = entries
        .iter()
        .filter(|e| named(e).is_some_and(|id| visible.contains(&id)))
        .count();
    let mut unnamed = visible.len().saturating_sub(shown);
    let kept: Vec<&Value> = entries
        .iter()
        .filter(|e| match named(e) {
            Some(id) => visible.contains(&id),
            None => {
                let room = unnamed > 0;
                unnamed = unnamed.saturating_sub(1);
                room
            }
        })
        .collect();
    serde_json::to_string(&kept).unwrap_or_else(|_| "[]".to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::settings::Motd;

    const COUNTS: Counts = Counts { online: 3, max: 20 };

    fn settings() -> Settings {
        let motd = |line1: &str, icon| Motd {
            line1: line1.to_owned(),
            line2: "<online_players> of <max_players>".to_owned(),
            icon,
        };
        Settings {
            motd_enabled: true,
            icon_enabled: true,
            motds: vec![
                motd("<red>One", IconChoice::Random),
                motd("Two", IconChoice::Named("b".to_owned())),
                motd("Three", IconChoice::Server),
            ],
            ..Settings::default()
        }
    }

    fn icons() -> Icons {
        [("a".to_owned(), "A".into()), ("b".to_owned(), "B".into())].into()
    }

    fn render(settings: &Settings) -> (Page, Vec<String>) {
        let texts = Texts::of(settings, str::to_owned);
        Page::render(settings, &icons(), &texts, COUNTS)
    }

    #[test]
    fn messages_with_their_icons_and_numbers() {
        let (page, problems) = render(&settings());
        assert!(problems.is_empty());
        let first: Value = serde_json::from_str(page.cards[0].motd.as_deref().unwrap()).unwrap();
        assert_eq!(legacy::section(&first), "§r§cOne§r\n3 of 20");
        let icons: Vec<usize> = page.cards.iter().map(|c| c.icons.len()).collect();
        assert_eq!(icons, [2, 1, 0]);
        assert_eq!(&*page.cards[1].icons[0], "B");
        assert_eq!(page.sample, Sample::Server);
    }

    #[test]
    fn switched_off_parts_are_the_servers() {
        let mut off = settings();
        off.icon_enabled = false;
        assert!(render(&off).0.cards.iter().all(|c| c.icons.is_empty()));
        off.icon_enabled = true;
        off.motd_enabled = false;
        let (page, _) = render(&off);
        assert_eq!(page.cards.len(), 1);
        assert!(page.cards[0].motd.is_none());
        assert_eq!(page.cards[0].icons.len(), 2);
    }

    #[test]
    fn lines_of_their_own_when_hovering() {
        let mut lines = settings();
        lines.hover = Hover::Lines(vec!["<gold>Hi <online_players>".to_owned()]);
        let Sample::Fixed(json) = render(&lines).0.sample else {
            panic!("not fixed");
        };
        let names: Vec<Value> = serde_json::from_str(&json).unwrap();
        assert_eq!(names[0]["name"], "§r§6Hi 3");
        lines.hover = Hover::Off;
        assert_eq!(render(&lines).0.sample, Sample::Fixed("[]".to_owned()));
    }

    #[test]
    fn an_answer_too_long_to_send_is_cut_down() {
        let mut long = settings();
        long.motds[0].line1 = format!("<rainbow>{}", "x".repeat(2000));
        let (page, problems) = render(&long);
        assert!(page.cards[0].motd.is_none());
        assert!(problems[0].contains("message 1 is too long"));

        let texts = Texts::of(&settings(), str::to_owned);
        let huge: Icons = [("b".to_owned(), "B".repeat(32_000).into())].into();
        let (page, problems) = Page::render(&settings(), &huge, &texts, COUNTS);
        assert!(page.cards[1].icons.is_empty());
        assert!(page.cards[1].motd.is_some());
        assert_eq!(problems.len(), 1);
    }

    #[test]
    fn emojis_count_as_the_protocol_counts_them() {
        let mut long = settings();
        long.motds[0].line1 = "\u{1f525}".repeat(16_300);
        let (page, problems) = render(&long);
        assert!(page.cards[0].motd.is_none());
        assert_eq!(problems.len(), 1);
    }

    #[test]
    fn a_wrong_icon_name_is_told() {
        let mut wrong = settings();
        assert!(missing_icons(&wrong, &icons()).is_empty());
        wrong.motds[1].icon = IconChoice::Named("typo".to_owned());
        let problems = missing_icons(&wrong, &icons());
        assert_eq!(problems.len(), 1);
        assert!(problems[0].starts_with("message 2: there is no usable icons/typo.png"));
        wrong.icon_enabled = false;
        assert!(missing_icons(&wrong, &icons()).is_empty());
    }

    #[test]
    fn picking() {
        assert_eq!(pick(Order::Random, 3, 0, 7), 1);
        let rotating = |elapsed| pick(Order::Rotate(30), 3, elapsed, 9);
        assert_eq!([0, 29, 30, 60, 90].map(rotating), [0, 0, 1, 2, 0]);
        assert_eq!(pick(Order::Random, 0, 0, 5), 0);
    }

    #[test]
    fn hidden_players_are_not_named() {
        let entry = |id: u32, name: &str| {
            format!(r#"{{"id":"00000000-0000-0000-0000-{id:012x}","name":"{name}"}}"#)
        };
        let server = format!(
            "[{},{},{},{}]",
            entry(1, "Alex"),
            entry(2, "Vanished"),
            entry(0, "Anonymous Player"),
            entry(0, "Anonymous Player"),
        );
        let names = |visible: &[u128]| {
            let out = visible_sample(&server, &visible.iter().copied().collect());
            let out: Vec<Value> = serde_json::from_str(&out).unwrap();
            let names = out.iter().map(|e| e["name"].as_str().unwrap().to_owned());
            names.collect::<Vec<_>>()
        };
        assert_eq!(names(&[1, 3]), ["Alex", "Anonymous Player"]);
        assert_eq!(names(&[1]), ["Alex"]);
        assert!(names(&[]).is_empty());
        assert_eq!(visible_sample("broken", &HashSet::new()), "[]");
    }
}
