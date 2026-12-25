//! The two numbers of the server list: who is online and how many fit.

use std::fmt;

/// The most a count in the config may say.
const LIMIT: i64 = 1_000_000;

/// How the number of players online is shown.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Online {
    /// The players who are there.
    #[default]
    Real,
    /// `"3"`: this many more (or fewer).
    Add(i64),
    /// `"=42"`: always this number.
    Constant(i64),
    /// `"7+"`: never less than this.
    Minimum(i64),
    /// `"3:6"`: between these many more.
    Random(i64, i64),
    /// `"25%"`: this much more, rounded up.
    Percent(f64),
}

/// How the player limit is shown.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Max {
    /// `"server"`: the server's own limit.
    #[default]
    Server,
    /// `100`: always this number.
    Fixed(i64),
    /// `"+5"`: this many more than are online.
    More(i64),
}

/// A value of the config that does not say a count.
#[derive(Debug, PartialEq, Eq)]
pub struct NotACount(String);

impl fmt::Display for NotACount {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

fn number(text: &str) -> Option<i64> {
    let value: i64 = text.trim().parse().ok()?;
    (-LIMIT..=LIMIT).contains(&value).then_some(value)
}

fn natural(text: &str) -> Option<i64> {
    number(text).filter(|n| *n >= 0)
}

impl Online {
    pub fn parse(text: &str) -> Result<Online, NotACount> {
        let text = text.trim();
        let rule = if text.eq_ignore_ascii_case("real") {
            Some(Online::Real)
        } else if let Some((from, to)) = text.split_once(':') {
            match (number(from), number(to)) {
                (Some(from), Some(to)) if from <= to => Some(Online::Random(from, to)),
                _ => None,
            }
        } else if let Some(percent) = text.strip_suffix('%') {
            percent
                .trim()
                .parse::<f64>()
                .ok()
                .filter(|p| (-100.0..=10_000.0).contains(p))
                .map(Online::Percent)
        } else if let Some(value) = text.strip_prefix('=') {
            natural(value).map(Online::Constant)
        } else if let Some(value) = text.strip_suffix('+') {
            natural(value).map(Online::Minimum)
        } else {
            number(text).map(Online::Add)
        };
        rule.ok_or_else(|| {
            NotACount(format!(
                "online = \"{text}\" is none of \"real\", \"3\", \"=42\", \"7+\", \"3:6\", \"25%\""
            ))
        })
    }

    /// The number shown for `real` players; `roll` is a random number for `Random`.
    fn apply(self, real: i64, roll: u64) -> i64 {
        match self {
            Online::Real => real,
            Online::Add(more) => real.saturating_add(more),
            Online::Constant(value) => value,
            Online::Minimum(least) => real.max(least),
            Online::Random(from, to) => {
                let span = u64::try_from(to.saturating_sub(from)).unwrap_or(0) + 1;
                let pick = i64::try_from(roll % span).unwrap_or(0);
                real.saturating_add(from).saturating_add(pick)
            }
            Online::Percent(percent) => inflate(real, percent),
        }
    }
}

/// `real` plus `percent` of it, rounded up.
#[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
fn inflate(real: i64, percent: f64) -> i64 {
    // Multiplied first: 4 players and 25 % are 5, not 5.000…01.
    (real as f64 * (100.0 + percent) / 100.0).ceil() as i64
}

impl Max {
    /// `"server"`, a number, or `"+5"`.
    pub fn parse(text: &str) -> Result<Max, NotACount> {
        let text = text.trim();
        let rule = if text.eq_ignore_ascii_case("server") {
            Some(Max::Server)
        } else if let Some(more) = text.strip_prefix('+') {
            natural(more).map(Max::More)
        } else {
            natural(text).map(Max::Fixed)
        };
        rule.ok_or_else(|| {
            NotACount(format!(
                "max = \"{text}\" is none of \"server\", a number such as 100, or \"+5\""
            ))
        })
    }
}

/// The numbers a ping shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Counts {
    pub online: i32,
    pub max: i32,
}

/// What the config says about the numbers.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CountRules {
    pub online: Online,
    pub max: Max,
    pub allow_over_max: bool,
}

fn clamp(value: i64) -> i32 {
    i32::try_from(value.max(0)).unwrap_or(i32::MAX)
}

impl CountRules {
    pub fn counts(&self, real: usize, server_max: u32, roll: u64) -> Counts {
        let real = i64::try_from(real).unwrap_or(i64::MAX);
        let online = self.online.apply(real, roll).max(0);
        let max = match self.max {
            Max::Server => i64::from(server_max),
            Max::Fixed(value) => value,
            Max::More(more) => online.saturating_add(more),
        };
        let online = if self.allow_over_max {
            online
        } else {
            online.min(max)
        };
        Counts {
            online: clamp(online),
            max: clamp(max),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn online(text: &str, real: usize) -> i32 {
        let rules = CountRules {
            online: Online::parse(text).unwrap(),
            max: Max::Fixed(1000),
            allow_over_max: false,
        };
        rules.counts(real, 20, 0).online
    }

    #[test]
    fn every_way_to_show_the_players() {
        assert_eq!(online("real", 4), 4);
        assert_eq!(online("3", 4), 7);
        assert_eq!(online("-10", 4), 0);
        assert_eq!(online("=42", 4), 42);
        assert_eq!(online("7+", 4), 7);
        assert_eq!(online("7+", 9), 9);
        assert_eq!(online("25%", 4), 5);
        assert_eq!(online("25%", 3), 4);
    }

    #[test]
    fn a_random_number_stays_in_its_range() {
        let rule = Online::parse("3:6").unwrap();
        let shown: Vec<i64> = (0..8).map(|roll| rule.apply(10, roll)).collect();
        assert_eq!(shown, [13, 14, 15, 16, 13, 14, 15, 16]);
    }

    #[test]
    fn nonsense_is_named() {
        for text in ["", "many", "6:3", "=-1", "-1+", "99999999", "x%", "1:2:3"] {
            assert!(Online::parse(text).is_err(), "{text}");
        }
        for text in ["", "lots", "-5", "+-1"] {
            assert!(Max::parse(text).is_err(), "{text}");
        }
    }

    #[test]
    fn the_limit() {
        let mut rules = CountRules::default();
        assert_eq!(rules.counts(3, 20, 0), Counts { online: 3, max: 20 });
        rules.max = Max::parse("+5").unwrap();
        assert_eq!(rules.counts(3, 20, 0), Counts { online: 3, max: 8 });
        rules.max = Max::parse("2").unwrap();
        assert_eq!(rules.counts(3, 20, 0), Counts { online: 2, max: 2 });
        rules.allow_over_max = true;
        assert_eq!(rules.counts(3, 20, 0), Counts { online: 3, max: 2 });
    }
}
