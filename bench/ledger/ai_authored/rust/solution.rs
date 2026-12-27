use std::collections::HashMap;
use std::env;
use std::fs;
use std::io::Write;

fn parse_int(s: &str) -> Option<i64> {
    let b = s.as_bytes();
    let (neg, digits) = if !b.is_empty() && b[0] == b'-' { (true, &b[1..]) } else { (false, b) };
    if digits.is_empty() || !digits.iter().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let mut v: i64 = 0;
    for &c in digits {
        v = v.checked_mul(10)?.checked_add((c - b'0') as i64)?;
    }
    Some(if neg { -v } else { v })
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let path = &args[1];
    let n: usize = if args.len() > 2 { args[2].parse().unwrap() } else { 250 };
    let data = fs::read_to_string(path).unwrap();

    let mut lines = 0u64;
    let mut valid = 0u64;
    let mut revenue: i64 = 0;
    let mut user_rev: HashMap<String, i64> = HashMap::new();
    let mut item_qty: HashMap<String, i64> = HashMap::new();
    let mut day_rev = [0i64; 91];
    let mut values: Vec<i64> = Vec::new();

    for line in data.split('\n') {
        if line.is_empty() {
            continue;
        }
        lines += 1;
        let f: Vec<&str> = line.split(',').collect();
        if f.len() != 5 {
            continue;
        }
        let (day, qty, price) = match (parse_int(f[0]), parse_int(f[3]), parse_int(f[4])) {
            (Some(d), Some(q), Some(p)) => (d, q, p),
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
        *user_rev.entry(f[1].to_string()).or_insert(0) += v;
        *item_qty.entry(f[2].to_string()).or_insert(0) += qty;
        day_rev[day as usize] += v;
        values.push(v);
    }

    let mut out = String::new();
    out.push_str(&format!("lines {} valid {} invalid {}\n", lines, valid, lines - valid));
    out.push_str(&format!("revenue {}\n", revenue));
    out.push_str(&format!("users {} items {}\n", user_rev.len(), item_qty.len()));

    let mut users: Vec<(&String, &i64)> = user_rev.iter().collect();
    users.sort_by(|a, b| b.1.cmp(a.1).then(a.0.cmp(b.0)));
    out.push_str("top users\n");
    for (name, r) in users.iter().take(5) {
        out.push_str(&format!("{} {}\n", name, r));
    }
    let mut items: Vec<(&String, &i64)> = item_qty.iter().collect();
    items.sort_by(|a, b| b.1.cmp(a.1).then(a.0.cmp(b.0)));
    out.push_str("top items\n");
    for (name, q) in items.iter().take(5) {
        out.push_str(&format!("{} {}\n", name, q));
    }

    let mut best_day = 1;
    for d in 2..=90 {
        if day_rev[d] > day_rev[best_day] {
            best_day = d;
        }
    }
    out.push_str(&format!("best day {} {}\n", best_day, day_rev[best_day]));

    let mut streak = 1;
    let mut cur = 1;
    for d in 2..=90 {
        if day_rev[d] > day_rev[d - 1] {
            cur += 1;
        } else {
            cur = 1;
        }
        if cur > streak {
            streak = cur;
        }
    }
    out.push_str(&format!("streak {}\n", streak));

    let (mean, sd) = if valid > 0 {
        let mut s = 0.0f64;
        for &v in &values {
            s += v as f64;
        }
        let mean = s / valid as f64;
        let mut sq = 0.0f64;
        for &v in &values {
            let d = v as f64 - mean;
            sq += d * d;
        }
        (mean, (sq / valid as f64).sqrt())
    } else {
        (0.0, 0.0)
    };
    out.push_str(&format!(
        "mean {} stddev {}\n",
        (mean * 100.0 + 0.5).floor() as i64,
        (sd * 100.0 + 0.5).floor() as i64
    ));

    let mut s: u64 = (revenue as u64) % 2147483646 + 1;
    let mut dp = vec![0u64; n];
    for r in 0..n {
        for c in 0..n {
            s = s * 48271 % 2147483647;
            let cost = s % 9 + 1;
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
    out.push_str(&format!("path {}\n", dp[n - 1]));

    let mut h: u32 = 2166136261;
    for &b in out.as_bytes() {
        h = (h ^ b as u32).wrapping_mul(16777619);
    }
    out.push_str(&format!("checksum {}\n", h));

    std::io::stdout().write_all(out.as_bytes()).unwrap();
}
