use std::collections::HashMap;
use std::fmt::Write as _;
use std::io::Write as _;

fn parse_int(s: &str) -> Option<i64> {
    let b = s.as_bytes();
    let (neg, digits) = if !b.is_empty() && b[0] == b'-' { (true, &b[1..]) } else { (false, b) };
    if digits.is_empty() || !digits.iter().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let mut v: i64 = 0;
    for &c in digits {
        v = v.saturating_mul(10).saturating_add((c - b'0') as i64);
    }
    Some(if neg { -v } else { v })
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let path = &args[1];
    let n: usize = if args.len() > 2 { args[2].parse().unwrap() } else { 250 };
    let data = std::fs::read(path).unwrap();
    let text = String::from_utf8_lossy(&data);

    let mut lines = 0u64;
    let mut valid = 0u64;
    let mut revenue: i64 = 0;
    let mut users: HashMap<&str, i64> = HashMap::new();
    let mut items: HashMap<&str, i64> = HashMap::new();
    let mut days = [0i64; 91];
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
        let (day, qty, price) = match (parse_int(f[0]), parse_int(f[3]), parse_int(f[4])) {
            (Some(a), Some(b), Some(c)) => (a, b, c),
            _ => continue,
        };
        if !(1..=90).contains(&day) || !(1..=50).contains(&qty) || !(1..=100000).contains(&price) {
            continue;
        }
        if f[1].is_empty() || f[2].is_empty() {
            continue;
        }
        valid += 1;
        let v = qty * price;
        revenue += v;
        *users.entry(f[1]).or_insert(0) += v;
        *items.entry(f[2]).or_insert(0) += qty;
        days[day as usize] += v;
        values.push(v);
    }

    let mut out = String::new();
    writeln!(out, "lines {} valid {} invalid {}", lines, valid, lines - valid).unwrap();
    writeln!(out, "revenue {}", revenue).unwrap();
    writeln!(out, "users {} items {}", users.len(), items.len()).unwrap();

    let mut uv: Vec<(&str, i64)> = users.into_iter().collect();
    uv.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.as_bytes().cmp(b.0.as_bytes())));
    out.push_str("top users\n");
    for (name, r) in uv.iter().take(5) {
        writeln!(out, "{} {}", name, r).unwrap();
    }
    let mut iv: Vec<(&str, i64)> = items.into_iter().collect();
    iv.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.as_bytes().cmp(b.0.as_bytes())));
    out.push_str("top items\n");
    for (name, q) in iv.iter().take(5) {
        writeln!(out, "{} {}", name, q).unwrap();
    }

    let mut best_day = 1usize;
    for d in 2..=90 {
        if days[d] > days[best_day] {
            best_day = d;
        }
    }
    writeln!(out, "best day {} {}", best_day, days[best_day]).unwrap();

    let mut streak = 1;
    let mut cur = 1;
    for d in 2..=90 {
        if days[d] > days[d - 1] {
            cur += 1;
        } else {
            cur = 1;
        }
        if cur > streak {
            streak = cur;
        }
    }
    writeln!(out, "streak {}", streak).unwrap();

    let vf = valid as f64;
    let mut sum = 0.0f64;
    for &x in &values {
        sum += x as f64;
    }
    let mean = sum / vf;
    let mut sq = 0.0f64;
    for &x in &values {
        let d = x as f64 - mean;
        sq += d * d;
    }
    let sd = (sq / vf).sqrt();
    writeln!(
        out,
        "mean {} stddev {}",
        (mean * 100.0 + 0.5).floor() as i64,
        (sd * 100.0 + 0.5).floor() as i64
    )
    .unwrap();

    let n = n.max(1);
    let mut s: u64 = (revenue as u64) % 2147483646 + 1;
    let mut dp = vec![0i64; n];
    for r in 0..n {
        for c in 0..n {
            s = s * 48271 % 2147483647;
            let cost = (s % 9 + 1) as i64;
            let best = if r == 0 && c == 0 {
                0
            } else if r == 0 {
                dp[c - 1]
            } else if c == 0 {
                dp[c]
            } else {
                dp[c].min(dp[c - 1])
            };
            dp[c] = best + cost;
        }
    }
    writeln!(out, "path {}", dp[n - 1]).unwrap();

    let mut h: u32 = 2166136261;
    for &b in out.as_bytes() {
        h = (h ^ b as u32).wrapping_mul(16777619);
    }
    writeln!(out, "checksum {}", h).unwrap();

    std::io::stdout().write_all(out.as_bytes()).unwrap();
}
