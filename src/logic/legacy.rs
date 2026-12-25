//! A text component as a string with `§` codes. The names shown when hovering over the player
//! count are plain strings, so their colours can only be written this way, in the 16 colours.

use serde_json::Value;

const COLOURS: [(&str, char, u32); 16] = [
    ("black", '0', 0x00_0000),
    ("dark_blue", '1', 0x00_00aa),
    ("dark_green", '2', 0x00_aa00),
    ("dark_aqua", '3', 0x00_aaaa),
    ("dark_red", '4', 0xaa_0000),
    ("dark_purple", '5', 0xaa_00aa),
    ("gold", '6', 0xff_aa00),
    ("gray", '7', 0xaa_aaaa),
    ("dark_gray", '8', 0x55_5555),
    ("blue", '9', 0x55_55ff),
    ("green", 'a', 0x55_ff55),
    ("aqua", 'b', 0x55_ffff),
    ("red", 'c', 0xff_5555),
    ("light_purple", 'd', 0xff_55ff),
    ("yellow", 'e', 0xff_ff55),
    ("white", 'f', 0xff_ffff),
];

const DECORATIONS: [(&str, char); 5] = [
    ("obfuscated", 'k'),
    ("bold", 'l'),
    ("strikethrough", 'm'),
    ("underlined", 'n'),
    ("italic", 'o'),
];

/// The deepest a component is followed.
const MAX_DEPTH: usize = 32;

#[derive(Clone, Copy, Default, PartialEq, Eq)]
struct Style {
    colour: Option<char>,
    decorations: [bool; 5],
}

fn distance(a: u32, b: u32) -> u32 {
    [16, 8, 0]
        .iter()
        .map(|shift| ((a >> shift) & 0xff).abs_diff((b >> shift) & 0xff).pow(2))
        .sum()
}

fn colour(name: &str) -> Option<char> {
    if let Some(hex) = name.strip_prefix('#') {
        let rgb = u32::from_str_radix(hex, 16).ok()?;
        let nearest = COLOURS.iter().min_by_key(|(_, _, c)| distance(*c, rgb));
        return nearest.map(|(_, code, _)| *code);
    }
    let found = COLOURS.iter().find(|(n, _, _)| *n == name);
    found.map(|(_, code, _)| *code)
}

impl Style {
    fn of(mut self, component: &Value) -> Style {
        if let Some(name) = component.get("color").and_then(Value::as_str) {
            self.colour = colour(name).or(self.colour);
        }
        for ((key, _), on) in DECORATIONS.iter().zip(self.decorations.iter_mut()) {
            match component.get(key) {
                Some(Value::Bool(value)) => *on = *value,
                Some(Value::Number(value)) => *on = value.as_i64() != Some(0),
                _ => {}
            }
        }
        self
    }

    fn codes(self, out: &mut String) {
        out.push_str("§r");
        if let Some(code) = self.colour {
            out.push('§');
            out.push(code);
        }
        for ((_, code), on) in DECORATIONS.iter().zip(self.decorations) {
            if on {
                out.push('§');
                out.push(*code);
            }
        }
    }
}

struct Writer {
    out: String,
    written: Style,
}

impl Writer {
    fn text(&mut self, text: &str, style: Style) {
        if text.is_empty() {
            return;
        }
        if style != self.written {
            style.codes(&mut self.out);
            self.written = style;
        }
        self.out.push_str(text);
    }

    fn component(&mut self, component: &Value, inherited: Style, depth: usize) {
        if depth > MAX_DEPTH {
            return;
        }
        match component {
            Value::String(text) => self.text(text, inherited),
            Value::Array(parts) => {
                for part in parts {
                    self.component(part, inherited, depth + 1);
                }
            }
            Value::Object(map) => {
                let style = inherited.of(component);
                let text = map.get("text").or_else(|| map.get(""));
                if let Some(text) = text.and_then(Value::as_str) {
                    self.text(text, style);
                }
                if let Some(extra) = map.get("extra") {
                    self.component(extra, style, depth + 1);
                }
            }
            _ => {}
        }
    }
}

/// The words of a component with `§` codes for their colours and decorations.
pub fn section(component: &Value) -> String {
    let mut writer = Writer {
        out: String::new(),
        written: Style::default(),
    };
    writer.component(component, Style::default(), 0);
    writer.out
}

/// The words of a component alone.
pub fn plain(component: &Value) -> String {
    let coded = section(component);
    let mut chars = coded.chars();
    let mut out = String::new();
    while let Some(c) = chars.next() {
        if c == '§' {
            chars.next();
        } else {
            out.push(c);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn colours_and_decorations() {
        let component = json!({"text": "", "color": "gold", "extra": [
            "Hi ",
            {"text": "you", "bold": true},
            {"text": "!", "color": "#fe5050"},
        ]});
        assert_eq!(section(&component), "§r§6Hi §r§6§lyou§r§c!");
        assert_eq!(plain(&component), "Hi you!");
    }

    #[test]
    fn plain_text_stays_plain() {
        assert_eq!(section(&json!("Hello")), "Hello");
        assert_eq!(section(&json!({"text": "Hello"})), "Hello");
    }
}
