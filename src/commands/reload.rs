//! `/soulmotd reload`: reads the files again, off the tick.

use std::sync::Arc;

use soulshale_plugin::{Ctx, Invocation, Result, scheduler};

use super::sender;
use crate::SoulMotd;
use crate::messages::{self, ACCENT, ERROR, PLAIN};

pub fn reload(this: &SoulMotd, _: &Ctx<'_>, inv: &Invocation<'_>) -> Result<i32> {
    let to = sender(inv.sender());
    let core = Arc::clone(&this.core);
    scheduler::run_async(move || match core.reload() {
        Ok(problems) => {
            let loaded = core.loaded();
            let count = loaded.settings.motds.len().to_string();
            let icons = loaded.icons.len().to_string();
            for problem in &problems {
                messages::problem(to, problem);
            }
            messages::say(to, ACCENT, "reload.done", &[&count, &icons]);
        }
        Err(e) => {
            messages::say(to, ERROR, "reload.failed", &[]);
            messages::problem(to, &format!("config.toml: {e}"));
            messages::say(to, PLAIN, "reload.kept", &[]);
        }
    })?;
    Ok(1)
}
