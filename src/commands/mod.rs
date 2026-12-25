//! `/soulmotd`: help, preview and reload.

mod help;
mod preview;
mod reload;

use soulshale_plugin::{Command, Concurrent, Load, PermissionDefault, Result, Sender, Uuid};

use crate::SoulMotd;

type Node = Command<SoulMotd, Concurrent>;

const RIGHT: &str = "soulmotd.admin";

/// The player behind a command; `None` for the console.
fn sender(sender: Sender) -> Option<Uuid> {
    match sender {
        Sender::Player(uuid) => Some(uuid),
        _ => None,
    }
}

pub fn register(load: &mut Load<SoulMotd, Concurrent>) -> Result<()> {
    load.permission(RIGHT, PermissionDefault::Op)?;
    load.command(
        Node::literal("soulmotd")
            .requires(RIGHT)
            .executes(help::help)
            .then(Node::literal("help").executes(help::help))
            .then(Node::literal("preview").executes(preview::preview))
            .then(Node::literal("reload").executes(reload::reload)),
    )
}
