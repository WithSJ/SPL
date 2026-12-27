use std::collections::HashMap;
use std::io::Write;

fn parse_int(s: &[u8]) -> Option<i64> {
    let (neg, digits) = if !s.is_empty() && s[0] == b'-' { (true, &s[1..]) } else { (false, s) };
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
    let n: usize = if args.len() > 2 { args[2].trim().parse().unwrap() } else { 250 };
    let n = n.max(1);
    let data = std::fs::read(path).unwrap();

    let mut lines = 0u64;
    let mut valid = 0u64;
    let mut revenue: i64 = 0;
    let mut users: HashMap<&[u8], i64> = HashMap::new();
    let mut items: HashMap<&[u8], i64> = HashMap::new();
    let mut days = [0i64; 91];
    let mut values: Vec<f64> = Vec::new();

    for line in data.split(|&b| b == b'\n') {
        if line.is_empty() {
            continue;
        }
        lines += 1;
        let f: Vec<&[u8]> = line.split(|&b| b == b',').collect();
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
        values.push(v as f64);
    }

    let mut out: Vec<u8> = Vec::new();
    writeln!(out, "lines {} valid {} invalid {}", lines, valid, lines - valid).unwrap();
    writeln!(out, "revenue {}", revenue).unwrap();
    writeln!(out, "users {} items {}", users.len(), items.len()).unwrap();

    let mut ul: Vec<(&[u8], i64)> = users.into_iter().collect();
    ul.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
    out.extend_from_slice(b"top users\n");
    for (name, r) in ul.iter().take(5) {
        out.extend_from_slice(name);
        writeln!(out, " {}", r).unwrap();
    }
    let mut il: Vec<(&[u8], i64)> = items.into_iter().collect();
    il.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
    out.extend_from_slice(b"top items\n");
    for (name, q) in il.iter().take(5) {
        out.extend_from_slice(name);
        writeln!(out, " {}", q).unwrap();
    }

    let mut best = 1usize;
    for d in 2..=90 {
        if days[d] > days[best] {
            best = d;
        }
    }
    writeln!(out, "best day {} {}", best, days[best]).unwrap();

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

    let (m, sd) = if valid > 0 {
        let vn = valid as f64;
        let mut sum = 0.0f64;
        for &x in &values {
            sum += x;
        }
        let mean = sum / vn;
        let mut sq = 0.0f64;
        for &x in &values {
            sq += (x - mean) * (x - mean);
        }
        let sd = (sq / vn).sqrt();
        ((mean * 100.0 + 0.5).floor() as i64, (sd * 100.0 + 0.5).floor() as i64)
    } else {
        (0, 0)
    };
    writeln!(out, "mean {} stddev {}", m, sd).unwrap();

    let mut s: u64 = (revenue as u64) % 2147483646 + 1;
    let mut dp = vec![0u64; n];
    for i in 0..n {
        for j in 0..n {
            s = s * 48271 % 2147483647;
            let c = s % 9 + 1;
            let best_prev = if i == 0 && j == 0 {
                0
            } else if i == 0 {
                dp[j - 1]
            } else if j == 0 {
                dp[j]
            } else {
                dp[j].min(dp[j - 1])
            };
            dp[j] = best_prev + c;
        }
    }
    writeln!(out, "path {}", dp[n - 1]).unwrap();

    let mut h: u32 = 2166136261;
    for &b in &out {
        h = (h ^ b as u32).wrapping_mul(16777619);
    }
    writeln!(out, "checksum {}", h).unwrap();
    std::io::stdout().write_all(&out).unwrap();
}
