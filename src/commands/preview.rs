//! `/soulmotd preview`: every message as the server list would get it now, in the chat.

use soulshale_plugin::{Ctx, Invocation, Result, Text};

use super::sender;
use crate::SoulMotd;
use crate::logic::legacy;
use crate::logic::settings::IconChoice;
use crate::messages::{self, ACCENT, PLAIN};

/// The words of a component without its colours.
fn words(json: &str) -> String {
    legacy::plain(&serde_json::from_str(json).unwrap_or_default())
}

pub fn preview(this: &SoulMotd, _: &Ctx<'_>, inv: &Invocation<'_>) -> Result<i32> {
    let to = sender(inv.sender());
    let Some(published) = this.core.published() else {
        return Ok(0);
    };
    let counts = published.page.counts;
    let (online, max) = (counts.online.to_string(), counts.max.to_string());
    messages::say(to, ACCENT, "preview.numbers", &[&online, &max]);
    let settings = &published.loaded.settings;
    let total = published.page.cards.len().to_string();
    for (number, card) in (1..).zip(&published.page.cards) {
        let icon = match settings.motds.get(number - 1).map(|m| &m.icon) {
            Some(IconChoice::Named(name)) => name.as_str(),
            Some(IconChoice::Server) => "server",
            _ => "random",
        };
        let number = number.to_string();
        messages::say(to, PLAIN, "preview.title", &[&number, &total, icon]);
        match &card.motd {
            Some(motd) => messages::show(to, Text::json(motd.as_str()), &words(motd)),
            None => messages::say(to, PLAIN, "preview.server", &[]),
        }
    }
    Ok(1)
}
