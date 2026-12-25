//! What is filled into a line of the config before it is read as `MiniMessage`.

use super::count::Counts;

/// The longest value another plugin's placeholder puts into a line, in characters.
const MAX_FOREIGN: usize = 128;

/// Puts the two numbers into `<online_players>` and `<max_players>` (and the spellings
/// `{onlinePlayers}` and `{maxPlayers}`).
pub fn numbers(line: &str, counts: Counts) -> String {
    let online = counts.online.to_string();
    let max = counts.max.to_string();
    line.replace("<online_players>", &online)
        .replace("{onlinePlayers}", &online)
        .replace("<max_players>", &max)
        .replace("{maxPlayers}", &max)
}

/// A value of another plugin as text: without `§` codes, and no `<` starts a tag.
fn foreign(value: &str) -> String {
    let mut out = String::new();
    let mut chars = value.chars().filter(|c| !c.is_control()).take(MAX_FOREIGN);
    while let Some(c) = chars.next() {
        match c {
            '§' => {
                chars.next();
            }
            // A backslash of the value must not undo the one before `<`.
            '<' | '\\' => out.extend(['\\', c]),
            c => out.push(c),
        }
    }
    out
}

/// Replaces every `%namespace_params%` for which `lookup` knows a value; the others stay.
pub fn placeholders(line: &str, mut lookup: impl FnMut(&str) -> Option<String>) -> String {
    let mut out = String::new();
    let mut rest = line;
    while let Some((before, after)) = rest.split_once('%') {
        out.push_str(before);
        let token = after
            .split_once('%')
            .filter(|(t, _)| t.contains('_') && !t.contains(char::is_whitespace));
        let Some((token, tail)) = token else {
            out.push('%');
            rest = after;
            continue;
        };
        let written = format!("%{token}%");
        match lookup(&written) {
            Some(value) => out.push_str(&foreign(&value)),
            None => out.push_str(&written),
        }
        rest = tail;
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_in_both_spellings() {
        let counts = Counts { online: 3, max: 20 };
        assert_eq!(
            numbers(
                "<online_players>/<max_players> {onlinePlayers}/{maxPlayers}",
                counts
            ),
            "3/20 3/20"
        );
    }

    #[test]
    fn placeholders_of_others_are_text() {
        let lookup = |token: &str| {
            (token == "%clan_name%").then(|| "§6<click:run_command:/x>Wolves".to_owned())
        };
        assert_eq!(
            placeholders("50% off, %clan_name% and %who_knows%", lookup),
            "50% off, \\<click:run_command:/x>Wolves and %who_knows%"
        );
        assert_eq!(placeholders("100%", |_| Some("x".to_owned())), "100%");
    }

    #[test]
    fn a_backslash_of_others_lets_no_tag_through() {
        for value in ["\\<red>x", "x\\", "\\\\<red>x", "a\\b<red>"] {
            let line = placeholders("%a_b%<gold>y", |_| Some(value.to_owned()));
            let text = soulshale_plugin::Text::mini(&line);
            let json = serde_json::from_str(text.as_str()).unwrap();
            assert_eq!(
                crate::logic::legacy::plain(&json),
                format!("{value}y"),
                "{line}"
            );
        }
    }
}
