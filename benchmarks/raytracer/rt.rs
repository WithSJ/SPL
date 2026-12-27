// Same scene and features as examples/projects/raytracer, idiomatic Rust f64.
use std::ops::{Add, Mul, Sub};

#[derive(Clone, Copy)]
struct V(f64, f64, f64);
impl Add for V { type Output = V; fn add(self, b: V) -> V { V(self.0 + b.0, self.1 + b.1, self.2 + b.2) } }
impl Sub for V { type Output = V; fn sub(self, b: V) -> V { V(self.0 - b.0, self.1 - b.1, self.2 - b.2) } }
impl Mul<f64> for V { type Output = V; fn mul(self, k: f64) -> V { V(self.0 * k, self.1 * k, self.2 * k) } }
impl V {
    fn dot(self, b: V) -> f64 { self.0 * b.0 + self.1 * b.1 + self.2 * b.2 }
    fn norm(self) -> f64 { self.dot(self).sqrt() }
    fn unit(self) -> V { let n = self.norm(); if n == 0.0 { self } else { self * (1.0 / n) } }
    fn lerp(self, b: V, t: f64) -> V { self + (b - self) * t }
    fn reflect(self, n: V) -> V { self - n * (2.0 * self.dot(n)) }
}

struct Sphere { c: V, r: f64, color: V, mirror: f64 }
const EPS: f64 = 0.001;
const FLOOR: f64 = -1.0;
const LAMP: V = V(-5.0, 4.0, 1.0);
const EYE: V = V(0.0, 0.0, -3.0);
const SCENE: [Sphere; 4] = [
    Sphere { c: V(0.0, 0.0, 3.0), r: 1.0, color: V(0.9, 0.2, 0.2), mirror: 0.0 },
    Sphere { c: V(2.2, 0.0, 4.2), r: 1.0, color: V(0.2, 0.8, 0.3), mirror: 0.5 },
    Sphere { c: V(-2.2, 0.0, 4.0), r: 1.0, color: V(0.2, 0.3, 0.9), mirror: 0.0 },
    Sphere { c: V(0.6, -0.6, 1.8), r: 0.4, color: V(0.95, 0.95, 0.95), mirror: 0.0 },
];

fn hit_sphere(o: V, d: V, s: &Sphere) -> f64 {
    let oc = o - s.c;
    let b = oc.dot(d);
    let disc = b * b - (oc.dot(oc) - s.r * s.r);
    if disc < 0.0 { return -1.0; }
    let r = disc.sqrt();
    [-b - r, -b + r].into_iter().find(|&t| t > EPS).unwrap_or(-1.0)
}

// Returns (t, index); index -2 is the floor, -1 is nothing.
fn look(o: V, d: V) -> (f64, i32) {
    let mut best = (-1.0, -1);
    if d.1 < 0.0 {
        let t = (FLOOR - o.1) / d.1;
        if t > EPS { best = (t, -2); }
    }
    for (i, s) in SCENE.iter().enumerate() {
        let t = hit_sphere(o, d, s);
        if t > 0.0 && (best.1 == -1 || t < best.0) { best = (t, i as i32); }
    }
    best
}

fn normal(p: V, i: i32) -> V { if i == -2 { V(0.0, 1.0, 0.0) } else { (p - SCENE[i as usize].c).unit() } }
fn albedo(p: V, i: i32) -> V {
    if i >= 0 { return SCENE[i as usize].color; }
    let k = if (p.0.floor() + p.2.floor()).rem_euclid(2.0) == 0.0 { 0.9 } else { 0.2 };
    V(k, k, k)
}
fn sky(d: V) -> V { V(1.0, 1.0, 1.0).lerp(V(0.5, 0.7, 1.0), d.1.clamp(0.0, 1.0)) }

fn lit(p: V, d: V, i: i32) -> V {
    let n = normal(p, i);
    let l = LAMP - p;
    let u = l.unit();
    let (t, j) = look(p + n * 0.01, u);
    let shadow = j != -1 && t < l.norm();
    let c = albedo(p, i) * (0.1 + if shadow { 0.0 } else { 0.9 * n.dot(u).max(0.0) });
    if shadow || i < 0 { return c; }
    let s = 0.6 * (u * -1.0).reflect(n).dot(d * -1.0).max(0.0).powi(16);
    c + V(s, s, s)
}

fn direct(o: V, d: V) -> V {
    let (t, i) = look(o, d);
    if i == -1 { sky(d) } else { lit(o + d * t, d, i) }
}

fn trace(o: V, d: V) -> V {
    let (t, i) = look(o, d);
    if i == -1 { return sky(d); }
    let p = o + d * t;
    let c = lit(p, d, i);
    let m = if i >= 0 { SCENE[i as usize].mirror } else { 0.0 };
    if m <= 0.0 { return c; }
    let n = normal(p, i);
    c.lerp(direct(p + n * 0.01, d.reflect(n)), m)
}

fn pixel(x: f64, y: f64, w: f64, h: f64) -> String {
    let mut c = V(0.0, 0.0, 0.0);
    for a in [0.0, 1.0] {
        for b in [0.0, 1.0] {
            let u = (4.0 * x + 2.0 * a + 1.0 - 2.0 * w) / (2.0 * h);
            let v = (2.0 * h - 4.0 * y - 2.0 * b - 1.0) / (2.0 * h) - 0.15;
            c = c + trace(EYE, V(u, v, 2.0).unit());
        }
    }
    let byte = |k: f64| ((k / 4.0).sqrt().clamp(0.0, 1.0) * 255.0) as u8;
    format!("{} {} {}", byte(c.0), byte(c.1), byte(c.2))
}

fn main() {
    let args: Vec<usize> = std::env::args().skip(1).filter_map(|a| a.parse().ok()).collect();
    let (w, h) = (*args.first().unwrap_or(&160), *args.get(1).unwrap_or(&120));
    let rows: Vec<String> = (0..h).flat_map(|y| (0..w).map(move |x| pixel(x as f64, y as f64, w as f64, h as f64))).collect();
    println!("P3\n{w} {h} 255\n{}", rows.join("\n"));
}
