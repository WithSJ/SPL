use std::cmp::Reverse;
use std::collections::BinaryHeap;
use std::fmt::Write as FmtWrite;
use std::io::Write;

fn find(p: &mut Vec<usize>, mut x: usize) -> usize {
    while p[x] != x {
        p[x] = p[p[x]];
        x = p[x];
    }
    x
}

fn main() {
    let path = std::env::args().nth(1).expect("need input path");
    let data = std::fs::read_to_string(&path).expect("read failed");
    let mut it = data.split_ascii_whitespace().map(|t| t.parse::<usize>().unwrap());
    let n = it.next().unwrap();
    let m = it.next().unwrap();
    let q = it.next().unwrap();

    let mut edges: Vec<(u64, usize, usize)> = Vec::with_capacity(m);
    let mut adj: Vec<Vec<(usize, u64)>> = vec![Vec::new(); n];
    let mut deg = vec![0u64; n];
    let mut parent: Vec<usize> = (0..n).collect();
    let mut size = vec![1usize; n];
    for _ in 0..m {
        let u = it.next().unwrap();
        let v = it.next().unwrap();
        let w = it.next().unwrap() as u64;
        edges.push((w, u, v));
        adj[u].push((v, w));
        if u != v {
            adj[v].push((u, w));
        }
        deg[u] += 1;
        deg[v] += 1;
        let (a, b) = (find(&mut parent, u), find(&mut parent, v));
        if a != b {
            let (big, small) = if size[a] >= size[b] { (a, b) } else { (b, a) };
            parent[small] = big;
            size[big] += size[small];
        }
    }

    let mut out = String::new();
    let mut comps = 0usize;
    let mut largest = 0usize;
    for i in 0..n {
        if find(&mut parent, i) == i {
            comps += 1;
            if size[i] > largest {
                largest = size[i];
            }
        }
    }
    writeln!(out, "components {} largest {}", comps, largest).unwrap();

    let mut dist = vec![u64::MAX; n];
    for _ in 0..q {
        let s = it.next().unwrap();
        let t = it.next().unwrap();
        let d: i64 = if s == t {
            0
        } else {
            for x in dist.iter_mut() {
                *x = u64::MAX;
            }
            let mut heap = BinaryHeap::new();
            dist[s] = 0;
            heap.push(Reverse((0u64, s)));
            let mut found = -1i64;
            while let Some(Reverse((d, u))) = heap.pop() {
                if d > dist[u] {
                    continue;
                }
                if u == t {
                    found = d as i64;
                    break;
                }
                for &(v, w) in &adj[u] {
                    let nd = d + w;
                    if nd < dist[v] {
                        dist[v] = nd;
                        heap.push(Reverse((nd, v)));
                    }
                }
            }
            found
        };
        writeln!(out, "{} {} {}", s, t, d).unwrap();
    }

    let mut bx = 0usize;
    for i in 1..n {
        if deg[i] > deg[bx] {
            bx = i;
        }
    }
    writeln!(out, "degree {} {}", bx, deg[bx]).unwrap();

    edges.sort_unstable();
    let mut p2: Vec<usize> = (0..n).collect();
    let mut total = 0u64;
    for &(w, u, v) in &edges {
        let a = find(&mut p2, u);
        let b = find(&mut p2, v);
        if a != b {
            p2[a] = b;
            total += w;
        }
    }
    writeln!(out, "forest {}", total).unwrap();

    let mut h: u32 = 2166136261;
    for &b in out.as_bytes() {
        h = (h ^ b as u32).wrapping_mul(16777619);
    }
    writeln!(out, "checksum {}", h).unwrap();

    let stdout = std::io::stdout();
    let mut lock = stdout.lock();
    lock.write_all(out.as_bytes()).unwrap();
}
