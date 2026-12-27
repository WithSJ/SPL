use std::collections::HashMap;
use std::fmt::Write;

fn num(s: &str) -> Option<i64> {
    let d = s.strip_prefix('-').unwrap_or(s);
    if d.is_empty() || !d.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    s.parse().ok()
}

fn top<'a>(m: &HashMap<&'a str, i64>) -> Vec<(&'a str, i64)> {
    let mut v: Vec<(&str, i64)> = m.iter().map(|(k, v)| (*k, *v)).collect();
    v.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
    v.truncate(5);
    v
}

fn report(text: &str, n: usize) -> String {
    let (mut lines, mut valid, mut revenue) = (0i64, 0i64, 0i64);
    let mut user_rev: HashMap<&str, i64> = HashMap::new();
    let mut item_qty: HashMap<&str, i64> = HashMap::new();
    let mut day_rev = [0i64; 91];
    let mut values: Vec<i64> = Vec::new();
    for line in text.split('\n') {
        if line.is_empty() {
            continue;
        }
        lines += 1;
        let f: Vec<&str> = line.split(',').collect();
        if f.len() != 5 {
            continue;
        }
        let (Some(day), Some(qty), Some(price)) = (num(f[0]), num(f[3]), num(f[4])) else { continue };
        if !(1..=90).contains(&day) || !(1..=50).contains(&qty) || !(1..=100000).contains(&price)
            || f[1].is_empty() || f[2].is_empty() {
            continue;
        }
        valid += 1;
        let v = qty * price;
        revenue += v;
        values.push(v);
        *user_rev.entry(f[1]).or_insert(0) += v;
        *item_qty.entry(f[2]).or_insert(0) += qty;
        day_rev[day as usize] += v;
    }
    let mut out = String::new();
    writeln!(out, "lines {} valid {} invalid {}", lines, valid, lines - valid).unwrap();
    writeln!(out, "revenue {}", revenue).unwrap();
    writeln!(out, "users {} items {}", user_rev.len(), item_qty.len()).unwrap();
    out.push_str("top users\n");
    for (k, v) in top(&user_rev) { writeln!(out, "{} {}", k, v).unwrap(); }
    out.push_str("top items\n");
    for (k, v) in top(&item_qty) { writeln!(out, "{} {}", k, v).unwrap(); }
    let mut best = 1;
    for d in 2..=90 { if day_rev[d] > day_rev[best] { best = d; } }
    writeln!(out, "best day {} {}", best, day_rev[best]).unwrap();
    let (mut streak, mut run) = (1, 1);
    for d in 2..=90 {
        run = if day_rev[d] > day_rev[d - 1] { run + 1 } else { 1 };
        streak = streak.max(run);
    }
    writeln!(out, "streak {}", streak).unwrap();
    let (mut mean, mut stddev) = (0.0f64, 0.0f64);
    if valid > 0 {
        let total: f64 = values.iter().fold(0.0, |a, &v| a + v as f64);
        mean = total / valid as f64;
        let sq: f64 = values.iter().fold(0.0, |a, &v| a + (v as f64 - mean).powi(2));
        stddev = (sq / valid as f64).sqrt();
    }
    writeln!(out, "mean {} stddev {}", (mean * 100.0 + 0.5).floor() as i64, (stddev * 100.0 + 0.5).floor() as i64).unwrap();
    let mut s = revenue % 2147483646 + 1;
    let mut prev = vec![0i64; n];
    let mut row = vec![0i64; n];
    for r in 0..n {
        for c in 0..n {
            s = s * 48271 % 2147483647;
            let cost = s % 9 + 1;
            row[c] = cost + match (r, c) {
                (0, 0) => 0,
                (0, _) => row[c - 1],
                (_, 0) => prev[c],
                _ => row[c - 1].min(prev[c]),
            };
        }
        std::mem::swap(&mut prev, &mut row);
    }
    writeln!(out, "path {}", prev[n - 1]).unwrap();
    let mut h: u64 = 2166136261;
    for b in out.bytes() { h = ((h ^ b as u64) * 16777619) % 4294967296; }
    writeln!(out, "checksum {}", h).unwrap();
    out
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let n = args.get(2).and_then(|a| a.parse::<i64>().ok()).unwrap_or(250).max(1) as usize;
    let text = std::fs::read_to_string(&args[1]).expect("read input");
    print!("{}", report(&text, n));
}
