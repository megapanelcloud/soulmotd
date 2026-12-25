//! The only module that reads files: `config.toml` and the icons folder.

use std::fs::{self, File};
use std::io::{self, Read};
use std::path::Path;

use crate::config;
use crate::logic::icon::{self, MAX_FILE};
use crate::logic::page::Icons;
use crate::logic::settings::Settings;

const MAX_ICONS: usize = 100;

/// Whether there is a `config.toml`; there is none before the first start.
pub fn has_settings(dir: &Path) -> bool {
    dir.join("config.toml").exists()
}

/// The settings of `config.toml`, the shipped ones while there is no file.
pub fn settings(dir: &Path) -> Result<Settings, String> {
    match fs::read_to_string(dir.join("config.toml")) {
        Ok(text) => config::parse(&text),
        Err(e) if e.kind() == io::ErrorKind::NotFound => config::parse(config::DEFAULT),
        Err(e) => Err(e.to_string()),
    }
}

/// Reads at most one byte more than the largest icon.
fn read_small(path: &Path) -> Result<Vec<u8>, String> {
    let file = File::open(path).map_err(|e| e.to_string())?;
    let mut bytes = Vec::new();
    let read = file.take(MAX_FILE + 1).read_to_end(&mut bytes);
    read.map_err(|e| e.to_string())?;
    if bytes.len() as u64 > MAX_FILE {
        return Err("larger than 1 MiB".to_owned());
    }
    Ok(bytes)
}

/// The icons of `icons/*.png` and what is wrong with the others. A file that no longer reads
/// keeps the icon it had before.
pub fn icons(dir: &Path, before: &Icons) -> (Icons, Vec<String>) {
    let folder = dir.join("icons");
    let mut problems = Vec::new();
    let listed = fs::create_dir_all(&folder).and_then(|()| fs::read_dir(&folder));
    let entries = match listed {
        Ok(entries) => entries,
        Err(e) => return (before.clone(), vec![format!("the icons folder: {e}")]),
    };
    let mut paths: Vec<_> = entries
        .filter_map(|entry| Some(entry.ok()?.path()))
        .filter(|p| p.is_file() && p.extension().is_some_and(|x| x.eq_ignore_ascii_case("png")))
        .collect();
    paths.sort();
    if paths.len() > MAX_ICONS {
        problems.push(format!("only the first {MAX_ICONS} icons are used"));
        paths.truncate(MAX_ICONS);
    }
    let mut icons = Icons::new();
    for path in paths {
        let Some(name) = path.file_stem().and_then(|s| s.to_str()) else {
            continue;
        };
        match read_small(&path).and_then(|bytes| icon::data_url(&bytes)) {
            Ok(url) => {
                icons.insert(name.to_owned(), url.into());
            }
            Err(e) => {
                let kept = before.get(name);
                let then = if kept.is_some() {
                    "the icon from before stays"
                } else {
                    "it is not used"
                };
                problems.push(format!("icons/{name}.png: {e}; {then}"));
                if let Some(url) = kept {
                    icons.insert(name.to_owned(), url.clone());
                }
            }
        }
    }
    (icons, problems)
}

#[cfg(test)]
mod tests {
    use png::{BitDepth, ColorType};

    use super::*;
    use crate::logic::icon::tests::picture;

    fn folder(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("soulmotd-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn icons_are_read_and_a_broken_one_keeps_the_old() {
        let dir = folder("icons");
        let (none, problems) = icons(&dir, &Icons::new());
        assert!(none.is_empty() && problems.is_empty() && dir.join("icons").is_dir());

        let good = picture(64, 64, ColorType::Rgb, BitDepth::Eight);
        fs::write(dir.join("icons/a.png"), &good).unwrap();
        fs::write(dir.join("icons/b.PNG"), &good).unwrap();
        fs::write(dir.join("icons/notes.txt"), "x").unwrap();
        let (first, problems) = icons(&dir, &Icons::new());
        assert_eq!(first.keys().collect::<Vec<_>>(), ["a", "b"]);
        assert!(problems.is_empty());

        fs::write(dir.join("icons/a.png"), "not a picture").unwrap();
        fs::write(dir.join("icons/c.png"), "not a picture").unwrap();
        let (second, problems) = icons(&dir, &first);
        assert_eq!(second, first);
        assert!(problems[0].contains("icons/a.png") && problems[0].ends_with("before stays"));
        assert!(problems[1].contains("icons/c.png") && problems[1].ends_with("not used"));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn settings_from_the_file() {
        let dir = folder("settings");
        assert_eq!(settings(&dir).unwrap().motds.len(), 2);
        fs::write(dir.join("config.toml"), "motd-enabled = false").unwrap();
        assert!(!settings(&dir).unwrap().motd_enabled);
        fs::write(dir.join("config.toml"), "oops").unwrap();
        assert!(settings(&dir).unwrap_err().starts_with("line 1:"));
        fs::remove_dir_all(dir).unwrap();
    }
}
