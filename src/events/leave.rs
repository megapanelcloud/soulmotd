//! A player leaves.

use soulshale_plugin::{Concurrent, Load, Result, event};

use crate::SoulMotd;

pub fn register(load: &mut Load<SoulMotd, Concurrent>) -> Result<()> {
    load.on::<event::PlayerLeave>().handle(|this, _, e| {
        this.core.forget(e.player().to_u128());
        Ok(())
    })?;
    Ok(())
}
