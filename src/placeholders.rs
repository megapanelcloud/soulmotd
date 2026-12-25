//! The placeholder API: the numbers the server list shows. Asked from any thread.

use std::sync::{Arc, Weak};

use soulshale_plugin::Result;
use soulshale_plugin::services::{ServicePriority, register_placeholders};

use crate::core::Core;

pub fn register(core: &Arc<Core>) -> Result<()> {
    let core: Weak<Core> = Arc::downgrade(core);
    register_placeholders("soulmotd", ServicePriority::Normal, move |_, params| {
        let published = core.upgrade()?.published()?;
        match params {
            "online" => Some(published.page.counts.online.to_string()),
            "max" => Some(published.page.counts.max.to_string()),
            _ => None,
        }
    })
}
