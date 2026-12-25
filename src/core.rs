//! What the parts share. A ping only reads the page published last. Two tasks prepare it:
//! [`Core::watch`] looks who is there on the tick, [`Core::fill`] asks other plugins for their
//! placeholders in the background, so a slow one never delays the hiding of a player.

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

/// The lines of a config as other plugins filled them in last.
struct Filled {
    loaded: Arc<Loaded>,
    texts: Texts,
}

/// What the next page is made of.
#[derive(Default)]
struct State {
    vanish: Vanish,
    /// The players who may be named.
    visible: HashSet<u128>,
    server_max: Option<u32>,
    filled: Option<Filled>,
}

/// What pings are answered with just now.
pub struct Published {
    pub loaded: Arc<Loaded>,
    pub page: Page,
    /// The players who may be named.
    pub visible: HashSet<u128>,
    texts: Texts,
}

pub struct Core {
    dir: PathBuf,
    loaded: RwLock<Arc<Loaded>>,
    /// Held while a page is published, never across a call to the server.
    state: Mutex<State>,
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
            state: Mutex::default(),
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
        self.fill();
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

    /// Publishes a new page if anything on it has changed, and returns what is wrong with it,
    /// to be logged without a lock.
    fn publish(&self, state: &State) -> Vec<String> {
        let Some(Filled { loaded, texts }) = &state.filled else {
            return Vec::new();
        };
        let settings = &loaded.settings;
        let server_max = state.server_max.unwrap_or(20);
        let counts = settings
            .counts
            .counts(state.visible.len(), server_max, self.roll());
        let unchanged = self.published().is_some_and(|last| {
            Arc::ptr_eq(&last.loaded, loaded)
                && last.page.counts == counts
                && last.visible == state.visible
                && last.texts == *texts
        });
        if unchanged {
            return Vec::new();
        }
        let (page, problems) = Page::render(settings, &loaded.icons, texts, counts);
        let published = Arc::new(Published {
            loaded: Arc::clone(loaded),
            page,
            visible: state.visible.clone(),
            texts: texts.clone(),
        });
        let mut slot = self
            .published
            .write()
            .unwrap_or_else(PoisonError::into_inner);
        *slot = Some(published);
        problems
    }

    fn log_problems(&self, problems: Vec<String>) {
        for problem in problems {
            self.warn_once(problem);
        }
    }

    /// Looks who is there and may be seen.
    pub fn watch(&self) {
        if self.stopping.load(Ordering::Acquire) {
            return;
        }
        let ignore = self.loaded().settings.ignore_player_hiders;
        let server_max = server::stats().ok().map(|stats| stats.max_players);
        // Nobody is shown while it cannot be told who is hidden.
        let seen = look().unwrap_or_else(|e| {
            self.warn_once(format!(
                "hidden players cannot be told, so none is shown: {e}"
            ));
            Default::default()
        });
        let problems = self.see(&seen, server_max, ignore);
        self.log_problems(problems);
    }

    fn see(&self, seen: &Sight, server_max: Option<u32>, ignore: bool) -> Vec<String> {
        let mut state = lock(&self.state);
        state.visible = state
            .vanish
            .update(&seen.hidden_from, &seen.by_default, ignore);
        state.server_max = server_max.or(state.server_max);
        self.publish(&state)
    }

    /// Fills in the placeholders of other plugins. This takes as long as they take.
    pub fn fill(&self) {
        if self.stopping.load(Ordering::Acquire) {
            return;
        }
        let loaded = self.loaded();
        // A stop does not wait for one placeholder after the other.
        let texts = Texts::of(&loaded.settings, |line| {
            if self.stopping.load(Ordering::Acquire) {
                line.to_owned()
            } else {
                resolve(line)
            }
        });
        if self.stopping.load(Ordering::Acquire) {
            return;
        }
        let problems = self.filled(loaded, texts);
        self.log_problems(problems);
    }

    fn filled(&self, loaded: Arc<Loaded>, texts: Texts) -> Vec<String> {
        let mut state = lock(&self.state);
        // A reload in between: these are the lines of the old config.
        if !Arc::ptr_eq(&loaded, &self.loaded()) {
            return Vec::new();
        }
        state.filled = Some(Filled { loaded, texts });
        self.publish(&state)
    }

    /// A player leaves: out of the page at once, also when the server falls asleep next.
    pub fn forget(&self, player: u128) {
        let mut state = lock(&self.state);
        state.vanish.left(player);
        let problems = if state.visible.remove(&player) {
            self.publish(&state)
        } else {
            Vec::new()
        };
        drop(state);
        self.log_problems(problems);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALEX: u128 = 1;
    const BEA: u128 = 2;

    fn core() -> Core {
        let dir =
            std::env::temp_dir().join(format!("soulmotd-core-{:?}", std::thread::current().id()));
        let (core, _) = Core::open(dir.clone());
        let _ = std::fs::remove_dir_all(dir);
        core
    }

    fn online(players: &[(u128, &[u128])]) -> Sight {
        let set = |hidden: &[u128]| hidden.iter().copied().collect();
        Sight {
            hidden_from: players.iter().map(|&(p, h)| (p, set(h))).collect(),
            by_default: HashSet::new(),
        }
    }

    fn fill(core: &Core, line: &str) {
        let texts = Texts {
            motds: vec![(line.to_owned(), String::new()); 2],
            hover: Vec::new(),
        };
        core.filled(core.loaded(), texts);
    }

    fn page(core: &Core) -> Arc<Published> {
        core.published().unwrap()
    }

    #[test]
    fn a_new_page_only_after_a_change() {
        let core = core();
        fill(&core, "a");
        let players = online(&[(ALEX, &[])]);
        core.see(&players, Some(20), false);
        core.see(&players, Some(20), false);
        let first = page(&core);
        core.see(&players, Some(20), false);
        fill(&core, "a");
        assert!(Arc::ptr_eq(&first, &page(&core)));

        fill(&core, "b");
        assert!(!Arc::ptr_eq(&first, &page(&core)));
        core.see(&players, Some(30), false);
        assert_eq!(page(&core).page.counts.max, 30);
        core.forget(ALEX);
        assert_eq!(page(&core).page.counts.online, 0);
    }

    #[test]
    fn who_hides_is_gone_without_new_texts() {
        let core = core();
        let both = online(&[(ALEX, &[]), (BEA, &[])]);
        core.see(&both, Some(20), false);
        assert!(core.published().is_none());
        core.see(&both, Some(20), false);
        fill(&core, "a");
        assert_eq!(page(&core).visible.len(), 2);

        let hidden = online(&[(ALEX, &[]), (BEA, &[ALEX])]);
        core.see(&hidden, Some(20), false);
        assert_eq!(page(&core).visible, [BEA].into());
        assert_eq!(page(&core).page.counts.online, 1);
    }

    #[test]
    fn texts_of_an_old_config_are_dropped() {
        let core = core();
        let old = core.loaded();
        *core.loaded.write().unwrap() = Arc::new(Loaded::default());
        core.filled(old, Texts::default());
        assert!(core.published().is_none());
    }
}
