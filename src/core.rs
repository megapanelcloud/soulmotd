//! What the parts share. A ping only reads the page published last; the looks at the server
//! and at other plugins happen ahead of it, in [`Core::update`].

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, RwLock};
use std::time::Instant;

use soulshale_plugin::{ErrorCode, Player, Result, Uuid, raw, server, services, warn};

use crate::logic::markup;
use crate::logic::page::{self, Icons, Page, Texts};
use crate::logic::settings::Settings;
use crate::logic::vanish::Vanish;
use crate::storage;

/// What the files say.
#[derive(Debug, Default)]
pub struct Loaded {
    pub settings: Settings,
    pub icons: Icons,
}

/// What a page is made of.
#[derive(Clone)]
struct Inputs {
    loaded: Arc<Loaded>,
    texts: Texts,
    visible: HashSet<u128>,
    server_max: u32,
    roll: u64,
}

/// What pings are answered with just now.
pub struct Published {
    pub loaded: Arc<Loaded>,
    pub page: Page,
    /// The players who may be named.
    pub visible: HashSet<u128>,
    inputs: Inputs,
}

pub struct Core {
    dir: PathBuf,
    loaded: RwLock<Arc<Loaded>>,
    /// Held while a page is published, never across a call to the server.
    vanish: Mutex<Vanish>,
    published: RwLock<Option<Arc<Published>>>,
    /// Problems logged already.
    warned: Mutex<HashSet<String>>,
    rolls: AtomicU64,
    started: Instant,
    pub stopping: AtomicBool,
}

/// The data of a lock, also after a panic somewhere else.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Who is online and who does not see whom, as the server says.
#[derive(Default)]
struct Sight {
    /// Every online player with what is hidden from it.
    hidden_from: HashMap<u128, HashSet<u128>>,
    by_default: HashSet<u128>,
}

fn look() -> Result<Sight> {
    let by_default = raw::values(raw::players::hidden_by_default)?;
    let by_default = by_default.into_iter().map(Uuid::to_u128).collect();
    let mut hidden_from = HashMap::new();
    for player in Player::online()? {
        match player.hidden() {
            Ok(hidden) => {
                let hidden = hidden.into_iter().map(Uuid::to_u128).collect();
                hidden_from.insert(player.uuid().to_u128(), hidden);
            }
            // Somebody who left in between.
            Err(e) if e.code() == ErrorCode::NotFound => {}
            Err(e) => return Err(e),
        }
    }
    Ok(Sight {
        hidden_from,
        by_default,
    })
}

/// A line with the placeholders of other plugins filled in.
fn resolve(line: &str) -> String {
    markup::placeholders(line, |token| {
        let value = services::resolve_placeholders(None, token).ok()?;
        (value != token).then_some(value)
    })
}

impl Core {
    /// Reads the files. A wrong `config.toml` leaves the server list to the server.
    pub fn open(dir: PathBuf) -> (Core, Vec<String>) {
        let (settings, mut problems) = match storage::settings(&dir) {
            Ok(settings) => (settings, Vec::new()),
            Err(e) => {
                let problem = format!(
                    "config.toml: {e}. The server list stays the server's own until \
                     /soulmotd reload reads a right file"
                );
                (Settings::default(), vec![problem])
            }
        };
        let (icons, more) = storage::icons(&dir, &Icons::new());
        problems.extend(more);
        problems.extend(page::missing_icons(&settings, &icons));
        let core = Core {
            dir,
            loaded: RwLock::new(Arc::new(Loaded { settings, icons })),
            vanish: Mutex::new(Vanish::default()),
            published: RwLock::new(None),
            warned: Mutex::new(HashSet::new()),
            rolls: AtomicU64::new(0),
            started: Instant::now(),
            stopping: AtomicBool::new(false),
        };
        (core, problems)
    }

    pub fn loaded(&self) -> Arc<Loaded> {
        let loaded = self.loaded.read().unwrap_or_else(PoisonError::into_inner);
        Arc::clone(&loaded)
    }

    pub fn published(&self) -> Option<Arc<Published>> {
        let published = self
            .published
            .read()
            .unwrap_or_else(PoisonError::into_inner);
        published.clone()
    }

    /// Seconds since the plugin started.
    pub fn elapsed(&self) -> u64 {
        self.started.elapsed().as_secs()
    }

    /// A random number (splitmix64 of a counter).
    pub fn roll(&self) -> u64 {
        let count = self.rolls.fetch_add(1, Ordering::Relaxed);
        let mut x = count.wrapping_add(1).wrapping_mul(0x9e37_79b9_7f4a_7c15);
        x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        x ^ (x >> 31)
    }

    /// Reads the files again. A wrong `config.toml` changes nothing and is the error;
    /// otherwise what is wrong with single icons comes back.
    pub fn reload(&self) -> std::result::Result<Vec<String>, String> {
        let settings = storage::settings(&self.dir)?;
        let (icons, mut problems) = storage::icons(&self.dir, &self.loaded().icons);
        problems.extend(page::missing_icons(&settings, &icons));
        let mut loaded = self.loaded.write().unwrap_or_else(PoisonError::into_inner);
        *loaded = Arc::new(Loaded { settings, icons });
        drop(loaded);
        lock(&self.warned).clear();
        self.stay_awake();
        self.update();
        Ok(problems)
    }

    /// Holds the server awake or lets it sleep, as the settings say.
    pub fn stay_awake(&self) {
        if let Err(e) = soulshale_plugin::keep_awake(self.loaded().settings.keep_awake) {
            warn!("keep-awake cannot be set: {e}");
        }
    }

    fn warn_once(&self, problem: String) {
        if lock(&self.warned).insert(problem.clone()) {
            warn!("{problem}");
        }
    }

    /// Makes the next page and returns what is wrong with it, to be logged without a lock.
    fn publish(&self, inputs: Inputs) -> Vec<String> {
        let settings = &inputs.loaded.settings;
        let counts = settings
            .counts
            .counts(inputs.visible.len(), inputs.server_max, inputs.roll);
        let (page, problems) = Page::render(settings, &inputs.loaded.icons, &inputs.texts, counts);
        let published = Arc::new(Published {
            loaded: Arc::clone(&inputs.loaded),
            page,
            visible: inputs.visible.clone(),
            inputs,
        });
        let mut slot = self
            .published
            .write()
            .unwrap_or_else(PoisonError::into_inner);
        *slot = Some(published);
        problems
    }

    /// Looks who is there and may be seen, and publishes a new page.
    pub fn update(&self) {
        if self.stopping.load(Ordering::Acquire) {
            return;
        }
        let loaded = self.loaded();
        let texts = Texts::of(&loaded.settings, resolve);
        let last = self.published();
        let server_max = server::stats().map_or_else(
            |_| last.map_or(20, |p| p.inputs.server_max),
            |stats| stats.max_players,
        );
        // Nobody is shown while it cannot be told who is hidden.
        let seen = look().unwrap_or_else(|e| {
            self.warn_once(format!(
                "hidden players cannot be told, so none is shown: {e}"
            ));
            Default::default()
        });
        let mut vanish = lock(&self.vanish);
        let ignore = loaded.settings.ignore_player_hiders;
        let visible = vanish.update(&seen.hidden_from, &seen.by_default, ignore);
        let problems = self.publish(Inputs {
            loaded,
            texts,
            visible,
            server_max,
            roll: self.roll(),
        });
        drop(vanish);
        for problem in problems {
            self.warn_once(problem);
        }
    }

    /// A player leaves: out of the page at once, also when the server falls asleep next.
    pub fn forget(&self, player: u128) {
        let mut vanish = lock(&self.vanish);
        vanish.left(player);
        if let Some(last) = self.published() {
            let mut inputs = last.inputs.clone();
            if inputs.visible.remove(&player) {
                // The same texts as before: any problem has been logged already.
                self.publish(inputs);
            }
        }
    }
}
