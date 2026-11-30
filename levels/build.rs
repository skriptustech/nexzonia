//! Turns levels.toml into Rust: the level data, plus every combination of each level's code
//! options compiled as a real function. The code a player reads is the code that runs.

use serde::Deserialize;
use std::fmt::Write;

#[derive(Deserialize)]
struct File {
    district: Vec<District>,
    level: Vec<Level>,
}

#[derive(Deserialize)]
struct District {
    name: String,
    pro: bool,
}

#[derive(Deserialize)]
struct Level {
    district: usize,
    title: String,
    story: String,
    spec: String,
    call: String,
    interval: f32,
    lines: Vec<Line>,
    cases: Vec<(String, String)>,
    lesson_title: String,
    lesson: String,
    real: String,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Line {
    Fixed(String),
    Choice(Vec<String>),
}

fn main() {
    println!("cargo::rerun-if-changed=levels.toml");
    let file: File = toml::from_str(&std::fs::read_to_string("levels.toml").unwrap()).unwrap();
    let mut out = String::from("pub static DISTRICTS: &[District] = &[\n");
    for d in &file.district {
        writeln!(out, "  District {{ name: {:?}, pro: {} }},", d.name, d.pro).unwrap();
    }
    out.push_str("];\npub static LEVELS: &[Level] = &[\n");
    let mut modules = String::new();

    for (i, l) in file.level.iter().enumerate() {
        let lines: Vec<String> = l
            .lines
            .iter()
            .map(|line| match line {
                Line::Fixed(s) => format!("Line::Fixed({s:?})"),
                Line::Choice(opts) => format!("Line::Choice(&{opts:?})"),
            })
            .collect();
        let cases: Vec<String> = l.cases.iter().map(|(a, e)| format!("Case {{ args: {a:?}, expected: {e:?} }}")).collect();
        writeln!(
            out,
            "  Level {{ district: {}, title: {:?}, story: {:?}, spec: {:?}, call: {:?}, interval: {:?}, lines: &[{}], cases: &[{}], \
             lesson_title: {:?}, lesson: {:?}, real: {:?}, run: level_{i}::run, expected: level_{i}::expected }},",
            l.district, l.title, l.story, l.spec, l.call, l.interval, lines.join(", "), cases.join(", "), l.lesson_title, l.lesson, l.real
        )
        .unwrap();

        // Combination k picks option (k / stride) % n on each choice line, first choice line fastest.
        let counts: Vec<usize> = l.lines.iter().filter_map(|x| if let Line::Choice(o) = x { Some(o.len()) } else { None }).collect();
        let total: usize = counts.iter().product();
        writeln!(modules, "mod level_{i} {{").unwrap();
        let mut arms = String::new();
        for k in 0..total {
            let (mut stride, mut j) = (1, 0);
            let mut code = String::new();
            for line in &l.lines {
                match line {
                    Line::Fixed(s) => code.push_str(s),
                    Line::Choice(opts) => {
                        code.push_str(&opts[(k / stride) % counts[j]]);
                        stride *= counts[j];
                        j += 1;
                    }
                }
                code.push('\n');
            }
            writeln!(modules, "  #[allow(warnings)] pub mod c{k} {{\npub {code}  }}").unwrap();
            for (c, (args, _)) in l.cases.iter().enumerate() {
                writeln!(arms, "    ({k}, {c}) => format!(\"{{:?}}\", c{k}::{}({args})),", l.call).unwrap();
            }
        }
        let expected: String =
            // `None` has no type on its own, but prints the same whatever its type.
            l.cases.iter().enumerate().map(|(c, (_, e))| {
                if e == "None" { format!("    {c} => \"None\".into(),\n") } else { format!("    {c} => format!(\"{{:?}}\", {e}),\n") }
            }).collect();
        writeln!(
            modules,
            "  pub fn run(combo: usize, case: usize) -> String {{ match (combo, case) {{\n{arms}    _ => unreachable!() }} }}\n  \
             pub fn expected(case: usize) -> String {{ match case {{\n{expected}    _ => unreachable!() }} }}\n}}"
        )
        .unwrap();
    }
    out.push_str("];\n");
    out.push_str(&modules);
    std::fs::write(format!("{}/levels.rs", std::env::var("OUT_DIR").unwrap()), out).unwrap();
}
