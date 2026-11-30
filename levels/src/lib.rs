//! The puzzles of Nex, checked in Rust: every level starts broken and has exactly one fix, and
//! game/levels.json holds what the real Rust code answers. Nothing here ships; the game reads the JSON.

pub struct District {
    pub name: &'static str,
    /// Needs the Pro pass.
    pub pro: bool,
}

pub enum Line {
    Fixed(&'static str),
    Choice(&'static [&'static str]),
}

pub struct Case {
    /// The request's arguments, as Rust.
    pub args: &'static str,
    /// The right answer, as Rust.
    pub expected: &'static str,
}

pub struct Level {
    /// Index into DISTRICTS.
    pub district: usize,
    pub title: &'static str,
    pub story: &'static str,
    pub spec: &'static str,
    pub call: &'static str,
    /// Seconds between requests.
    pub interval: f64,
    pub lines: &'static [Line],
    pub cases: &'static [Case],
    pub lesson_title: &'static str,
    pub lesson: &'static str,
    pub real: &'static str,
    run: fn(usize, usize) -> String,
    expected: fn(usize) -> String,
}

/// What the live code answered to one request.
#[derive(Clone)]
pub struct Outcome {
    pub got: String,
    pub want: String,
    pub ok: bool,
}

impl Level {
    /// The option picked on every line (0 on fixed lines), all at their starting option.
    pub fn start(&self) -> Vec<usize> {
        vec![0; self.lines.len()]
    }

    /// Serves request `case` with the code the player has picked.
    pub fn serve(&self, picks: &[usize], case: usize) -> Outcome {
        let (mut combo, mut stride) = (0, 1);
        for (line, &pick) in self.lines.iter().zip(picks) {
            if let Line::Choice(opts) = line {
                combo += pick * stride;
                stride *= opts.len();
            }
        }
        let (got, want) = ((self.run)(combo, case), (self.expected)(case));
        Outcome { ok: got == want, got, want }
    }
}

include!(concat!(env!("OUT_DIR"), "/levels.rs"));

#[cfg(test)]
mod tests {
    use super::*;

    /// Every combination of options for a level.
    fn combos(level: &Level) -> Vec<Vec<usize>> {
        let mut all = vec![level.start()];
        for (i, line) in level.lines.iter().enumerate() {
            if let Line::Choice(opts) = line {
                all = all.into_iter().flat_map(|c| (0..opts.len()).map(move |j| { let mut d = c.clone(); d[i] = j; d })).collect();
            }
        }
        all
    }

    fn serves_all(level: &Level, picks: &[usize]) -> bool {
        (0..level.cases.len()).all(|c| level.serve(picks, c).ok)
    }

    #[test]
    fn every_level_starts_broken_and_has_exactly_one_fix() {
        for level in LEVELS {
            assert!(!serves_all(level, &level.start()), "{} is not broken at the start", level.title);
            let fixes = combos(level).into_iter().filter(|c| serves_all(level, c)).count();
            assert_eq!(fixes, 1, "{} has {fixes} fixes", level.title);
        }
    }

    #[test]
    fn no_option_panics() {
        for level in LEVELS {
            for picks in combos(level) {
                for c in 0..level.cases.len() {
                    let served = std::panic::catch_unwind(|| level.serve(&picks, c).got);
                    assert!(served.is_ok(), "{} panics on case {c} with {picks:?}", level.title);
                }
            }
        }
    }

    #[test]
    fn levels_are_grouped_by_district() {
        assert!(LEVELS.windows(2).all(|w| w[0].district <= w[1].district));
        assert!(LEVELS.iter().all(|l| l.district < DISTRICTS.len()));
    }

    #[test]
    fn bank_shows_the_float_error() {
        assert_eq!(LEVELS[0].serve(&LEVELS[0].start(), 0).got, "0.30000000000000004");
    }

    /// game/levels.json: every level, and what its Rust answers to every request under every
    /// combination of options. Combination k picks option (k / stride) % n on each choice line,
    /// first choice line fastest. A stale file is rewritten and the test fails, so commit the new one.
    #[test]
    fn levels_json_is_current() {
        use serde_json::json;
        let levels: Vec<_> = LEVELS
            .iter()
            .map(|l| {
                let lines: Vec<_> = l.lines.iter().map(|line| match line {
                    Line::Fixed(s) => json!(s),
                    Line::Choice(opts) => json!(opts),
                }).collect();
                let combos: usize = l.lines.iter().map(|line| if let Line::Choice(o) = line { o.len() } else { 1 }).product();
                let cases: Vec<_> = l.cases.iter().enumerate().map(|(c, case)| json!({ "args": case.args, "want": (l.expected)(c) })).collect();
                let answers: Vec<Vec<String>> = (0..combos).map(|k| (0..l.cases.len()).map(|c| (l.run)(k, c)).collect()).collect();
                json!({
                    "district": l.district, "title": l.title, "story": l.story, "spec": l.spec, "call": l.call,
                    "interval": l.interval, "lines": lines, "cases": cases, "answers": answers,
                    "lesson_title": l.lesson_title, "lesson": l.lesson, "real": l.real,
                })
            })
            .collect();
        let districts: Vec<_> = DISTRICTS.iter().map(|d| json!({ "name": d.name, "pro": d.pro })).collect();
        let fresh = serde_json::to_string_pretty(&json!({ "districts": districts, "levels": levels })).unwrap() + "\n";
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../game/levels.json");
        if std::fs::read_to_string(path).ok().as_deref() != Some(fresh.as_str()) {
            std::fs::write(path, fresh).unwrap();
            panic!("game/levels.json was stale and has been rewritten: commit it");
        }
    }
}
