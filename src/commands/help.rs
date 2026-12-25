//! `/soulmotd` and `/soulmotd help`.

use soulshale_plugin::{ClickEvent, Ctx, HoverEvent, Invocation, Result, Text};

use super::sender;
use crate::SoulMotd;
use crate::messages::{self, ACCENT, PLAIN};

const ENTRIES: [(&str, &str); 2] = [
    ("help.preview", "/soulmotd preview"),
    ("help.reload", "/soulmotd reload"),
];

pub fn help(_: &SoulMotd, _: &Ctx<'_>, inv: &Invocation<'_>) -> Result<i32> {
    let to = sender(inv.sender());
    messages::say(to, ACCENT, "help.title", &[env!("CARGO_PKG_VERSION")]);
    for (key, command) in ENTRIES {
        match to {
            Some(_) => {
                let line = messages::line(PLAIN, key, &[command])
                    .click(ClickEvent::RunCommand(command.to_owned()))
                    .hover(HoverEvent::text(messages::line(PLAIN, "help.click", &[])));
                messages::show(to, Text::from(line), "");
            }
            None => messages::say(to, PLAIN, key, &[command]),
        }
    }
    Ok(1)
}
