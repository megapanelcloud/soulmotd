//! What the server tells the plugin.

mod leave;
mod ping;

use soulshale_plugin::{Concurrent, Load, Result};

use crate::SoulMotd;

pub fn register(load: &mut Load<SoulMotd, Concurrent>) -> Result<()> {
    ping::register(load)?;
    leave::register(load)
}
