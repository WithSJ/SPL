use std::fmt::Write as _;
use std::io::Write as _;

fn fnv(bytes: &[u8], mut h: u32) -> u32 {
    for &b in bytes {
        h = (h ^ b as u32).wrapping_mul(16777619);
    }
    h
}

fn main() {
    let path = std::env::args().nth(1).expect("usage: solution INPUT");
    let data = std::fs::read_to_string(path).expect("read");
    let mut lines = data.split('\n');
    let head: Vec<usize> = lines
        .next()
        .unwrap()
        .split_whitespace()
        .map(|t| t.parse().unwrap())
        .collect();
    let (w, h, steps) = (head[0], head[1], head[2]);
    let mut cur = vec![0u8; w * h];
    for y in 0..h {
        let row = lines.next().unwrap().as_bytes();
        for x in 0..w {
            cur[y * w + x] = (row[x] == b'#') as u8;
        }
    }
    let mut next = vec![0u8; w * h];
    let left: Vec<usize> = (0..w).map(|x| (x + w - 1) % w).collect();
    let right: Vec<usize> = (0..w).map(|x| (x + 1) % w).collect();

    let mut out = String::new();
    let pop = |g: &[u8]| g.iter().map(|&c| c as usize).sum::<usize>();
    writeln!(out, "gen 0 pop {}", pop(&cur)).unwrap();
    for g in 1..=steps {
        for y in 0..h {
            let up = ((y + h - 1) % h) * w;
            let mid = y * w;
            let dn = ((y + 1) % h) * w;
            let ru = &cur[up..up + w];
            let rm = &cur[mid..mid + w];
            let rd = &cur[dn..dn + w];
            let nr = &mut next[mid..mid + w];
            for x in 0..w {
                let l = left[x];
                let r = right[x];
                let n = ru[l] + ru[x] + ru[r] + rm[l] + rm[r] + rd[l] + rd[x] + rd[r];
                nr[x] = (n == 3 || (n == 2 && rm[x] == 1)) as u8;
            }
        }
        std::mem::swap(&mut cur, &mut next);
        if g % 10 == 0 {
            writeln!(out, "gen {} pop {}", g, pop(&cur)).unwrap();
        }
    }

    let (mut x0, mut y0, mut x1, mut y1) = (usize::MAX, usize::MAX, 0usize, 0usize);
    let mut any = false;
    for y in 0..h {
        for x in 0..w {
            if cur[y * w + x] == 1 {
                any = true;
                x0 = x0.min(x);
                x1 = x1.max(x);
                y0 = y0.min(y);
                y1 = y1.max(y);
            }
        }
    }
    if any {
        writeln!(out, "bbox {} {} {} {}", x0, y0, x1, y1).unwrap();
    } else {
        out.push_str("bbox none\n");
    }

    let mut gh = 2166136261u32;
    let mut text = Vec::with_capacity((w + 1) * h);
    for y in 0..h {
        for x in 0..w {
            text.push(if cur[y * w + x] == 1 { b'#' } else { b'.' });
        }
        text.push(b'\n');
    }
    gh = fnv(&text, gh);
    writeln!(out, "grid {}", gh).unwrap();
    let cs = fnv(out.as_bytes(), 2166136261);
    writeln!(out, "checksum {}", cs).unwrap();
    std::io::stdout().write_all(out.as_bytes()).unwrap();
}
