//! SoulMOTD: the server list entry of a Soulshale server. This file only starts the plugin
//! and registers it.

mod commands;
mod config;
mod core;
mod events;
mod logic;
mod messages;
mod placeholders;
mod storage;

use std::sync::Arc;
use std::sync::atomic::Ordering;

use soulshale_plugin::{
    Concurrent, ConcurrentPlugin, Ctx, Load, Owner, Result, data_dir, info, scheduler, warn,
};

use crate::core::Core;

/// Ticks between two looks at who is there.
const UPDATE_PERIOD: u64 = 10;

struct SoulMotd {
    core: Arc<Core>,
}

impl ConcurrentPlugin for SoulMotd {
    fn load(load: &mut Load<Self, Concurrent>) -> Result<Self> {
        // Writes the default file on the first start; it is read and checked by `config`.
        let written = load.config(config::DEFAULT);
        let (core, problems) = Core::open(data_dir()?);
        if problems.is_empty()
            && let Err(e) = written
        {
            warn!("{e}");
        }
        for problem in problems {
            warn!("{problem}");
        }
        let core = Arc::new(core);
        commands::register(load)?;
        events::register(load)?;
        placeholders::register(&core)?;
        Ok(SoulMotd { core })
    }

    fn enable(&self, _: &Ctx<'_>) -> Result<()> {
        self.core.stay_awake();
        let core = Arc::clone(&self.core);
        scheduler::run_async(move || core.update())?;
        let core = Arc::clone(&self.core);
        scheduler::every(Owner::Background, UPDATE_PERIOD, UPDATE_PERIOD, move |_| {
            core.update();
            Ok(())
        })?;
        let loaded = self.core.loaded();
        info!(
            "{} messages, {} icons",
            loaded.settings.motds.len(),
            loaded.icons.len()
        );
        Ok(())
    }

    fn disable(&self, _: &Ctx<'_>) -> Result<()> {
        self.core.stopping.store(true, Ordering::Release);
        Ok(())
    }
}

soulshale_plugin::export_plugin!(concurrent SoulMotd);
