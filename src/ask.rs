//! `spl ask WORDS...`: one tested SPL23 example for a task, offline, in two
//! lines, so an AI need not read the whole of SPL.md for one answer. The
//! recipes are in `ask_recipes.txt`; tests build and run every one.

/// The recipe table, compiled in.
pub const RECIPES: &str = include_str!("ask_recipes.txt");

/// One recipe: the words it answers, the example, what it uses, and a
/// program holding the example (for tests).
pub struct Recipe {
    pub words: String,
    pub example: String,
    pub uses: String,
    pub program: String,
}

pub fn recipes() -> Vec<Recipe> {
    let mut out = Vec::new();
    for block in RECIPES.split("\n\n") {
        let (mut words, mut example, mut uses, mut program) = (None, None, None, None);
        for line in block.lines() {
            if let Some(v) = line.strip_prefix("q: ") { words = Some(v) }
            else if let Some(v) = line.strip_prefix("ex: ") { example = Some(v) }
            else if let Some(v) = line.strip_prefix("uses: ") { uses = Some(v) }
            else if let Some(v) = line.strip_prefix("run: ") { program = Some(v) }
        }
        if let (Some(w), Some(e), Some(u), Some(p)) = (words, example, uses, program) {
            let program = p.replace("\\n", "\n").replace("EX", e);
            out.push(Recipe { words: w.to_owned(), example: e.to_owned(), uses: u.to_owned(), program });
        }
    }
    out
}

/// Common words that say nothing about the task.
const QUIET: [&str; 24] = ["a", "an", "the", "of", "in", "to", "from", "how", "do", "i", "can", "with", "for", "and", "is", "it", "my", "on", "by", "into", "as", "what", "spl", "write"];

fn stem(word: &str) -> String {
    let w = word.to_ascii_lowercase();
    for end in ["ing", "es", "s"] {
        if w.len() > end.len() + 3 && w.ends_with(end) {
            return w[..w.len() - end.len()].to_owned();
        }
    }
    w
}

fn words(text: &str) -> Vec<String> {
    text.split(|c: char| !(c.is_alphanumeric() || c == '.' || c == '_'))
        .filter(|w| !w.is_empty() && !QUIET.contains(&w.to_ascii_lowercase().as_str()))
        .flat_map(|w| {
            // `text.is_digit` also answers to `digit`.
            let parts: Vec<&str> = w.split(['.', '_']).filter(|p| p.len() > 2).collect();
            std::iter::once(w).chain(if parts.len() > 1 { parts } else { Vec::new() })
        })
        .map(stem)
        .collect()
}

/// Whether recipe words `mine` hold the asked word `a`: 2 exact, 1 by prefix.
fn holds(mine: &[String], a: &str) -> usize {
    if mine.iter().any(|m| m == a) { 2 }
    else if a.len() >= 4 && mine.iter().any(|m| m.len() >= 4 && (m.starts_with(a) || a.starts_with(m.as_str()))) { 1 }
    else { 0 }
}

/// The answer to `question`, ending in a newline.
pub fn answer(question: &str) -> String {
    let asked = words(question);
    if asked.is_empty() {
        return "usage: spl ask WORDS... (for example: spl ask count words)\n".to_owned();
    }
    let all = recipes();
    let mine: Vec<Vec<String>> = all.iter().map(|r| words(&format!("{} {}", r.words, r.uses))).collect();
    // A word that few recipes have tells more than a common one.
    let weight = |a: &str| 12 / mine.iter().filter(|m| holds(m, a) > 0).count().max(1);
    let score = |m: &[String]| asked.iter().map(|a| holds(m, a) * weight(a)).sum::<usize>();
    let best = mine.iter().enumerate().map(|(i, m)| (score(m), std::cmp::Reverse(i))).max();
    match best {
        Some((s, std::cmp::Reverse(i))) if s >= 4 => format!("{}\nuses: {}\n", all[i].example, all[i].uses),
        _ => "no recipe for that; read SPL.md, or try other words\n".to_owned(),
    }
}

pub fn run(args: &[&str]) -> String {
    answer(&args.join(" "))
}
