//! A client asks for the server list entry. It runs on a thread of its own and may come in
//! great numbers: it reads the published page and nothing else.

use soulshale_plugin::{Concurrent, Load, Result, Text, event};

use crate::SoulMotd;
use crate::core::Core;
use crate::logic::page::{self, Sample};
use crate::logic::settings::Order;

fn answer(core: &Core, e: &mut event::ServerListPingEvent<'_>) {
    // Before the first look nobody is shown: somebody may be hidden.
    let Some(published) = core.published() else {
        e.set_online(0);
        e.set_sample(&Text::json("[]"));
        return;
    };
    let page = &published.page;
    let order = published.loaded.settings.order;
    let chosen = page::pick(order, page.cards.len(), core.elapsed(), core.roll());
    if let Some(card) = page.cards.get(chosen) {
        if let Some(motd) = &card.motd {
            e.set_motd(&Text::json(motd.as_str()));
        }
        let icon = page::pick(Order::Random, card.icons.len(), 0, core.roll());
        if let Some(icon) = card.icons.get(icon) {
            e.set_favicon(&Text::plain(&**icon));
        }
    }
    e.set_online(page.counts.online);
    e.set_max(page.counts.max);
    match &page.sample {
        Sample::Server => {
            let sample = page::visible_sample(e.sample(), &published.visible);
            e.set_sample(&Text::json(sample));
        }
        Sample::Fixed(sample) => e.set_sample(&Text::json(sample.as_str())),
    }
    if page.hide_count {
        e.set_hide_players(true);
    }
}

pub fn register(load: &mut Load<SoulMotd, Concurrent>) -> Result<()> {
    load.on::<event::ServerListPing>()
        .ignore_cancelled()
        .handle(|this, _, e| {
            answer(&this.core, e);
            Ok(())
        })?;
    Ok(())
}
