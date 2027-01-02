//! Pezzi esatti: lamiere, tubi, torniti. Per ciò che non si rompe mai e va visto da vicino, dove i cubetti sono
//! troppo grossi per un cardine o una feritoia.
use super::mesh::{Buf, pack};
use bevy::prelude::*;
use std::f32::consts::TAU;

/// Pienezza delle facce e degli spigoli: sotto 0,44 la vernice è consumata (vedi `skin.wesl`).
const FLAT: f32 = 0.5;
const WORN: f32 = 0.35;

/// Una stampata nella lamiera: rettangolo, quanto entra (o esce), quanto è larga la piega.
pub struct Press(pub Rect, pub f32, pub f32);

#[derive(Default)]
pub struct Smith {
    b: Buf,
    /// Dove si lavora adesso.
    pub at: Transform,
}

impl Smith {
    /// Comincia con le coordinate spostate, girate o ingrandite di `at`.
    pub fn on(at: Transform) -> Smith {
        Smith { at, ..default() }
    }
    pub fn done(self) -> Mesh {
        self.mesh().unwrap()
    }
    /// `None` se non si è fatto niente: da lontano i pezzi piccoli spariscono tutti.
    pub fn mesh(self) -> Option<Mesh> {
        self.b.mesh()
    }
    /// Le stesse coordinate spostate di `t` finché dura `f`.
    pub fn within(&mut self, t: Transform, f: impl FnOnce(&mut Smith)) {
        let old = self.at;
        self.at = old * t;
        f(self);
        self.at = old;
    }
    /// Poligono convesso. `out` è il verso in cui si gonfia il tratto nero, `thick` lo spessore del pezzo.
    fn poly(&mut self, p: &[Vec3], n: &[Vec3], out: &[Vec3], thick: f32, m: u8, occl: f32) {
        let pick = |l: &[Vec3], k: usize| if l.len() == 1 { l[0] } else { l[k] };
        let mid: Vec3 = (0..p.len()).map(|k| pick(n, k)).sum();
        let mut flat = Vec3::ZERO;
        for k in 1..p.len() - 1 {
            flat += (p[k] - p[0]).cross(p[k + 1] - p[0]);
        }
        let first = self.b.pos.len() as u32;
        for k in 0..p.len() {
            self.b.vertex(self.at * p[k], self.at.rotation * pick(n, k), [m, 0, 0], [0.0; 2], occl, 0.0);
            let o = self.at.rotation * pick(out, k).normalize_or(Vec3::Y);
            self.b.torn.last_mut().unwrap()[1] = pack(o, thick);
        }
        for k in 1..p.len() as u32 - 1 {
            let t = if flat.dot(mid) > 0.0 { [0, k, k + 1] } else { [0, k + 1, k] };
            self.b.idx.extend(t.map(|i| first + i));
        }
    }
    /// Un cordone pieno che passa per `line` (dove, e quanto è grosso): malta, fango, quel che cola. Senza `ink` non ha il
    /// tratto nero attorno: le gocce fitte col tratto sembrano sassi.
    pub fn cord(&mut self, line: &[(Vec3, f32)], ink: bool, m: u8) {
        const N: u32 = 6;
        let first = self.b.pos.len() as u32;
        let last = line.len() - 1;
        for (k, (p, r)) in line.iter().enumerate() {
            let d = (line[(k + 1).min(last)].0 - line[k.saturating_sub(1)].0).normalize_or(Vec3::Z);
            let u = Vec3::Y.cross(d).normalize_or(Vec3::X);
            let v = d.cross(u);
            for j in 0..N {
                let (s, c) = (j as f32 / N as f32 * TAU).sin_cos();
                let o = u * c + v * s;
                self.b.vertex(self.at * (*p + o * *r), self.at.rotation * o, [m, 0, 0], [0.0; 2], FLAT, 0.0);
                self.b.torn.last_mut().unwrap()[1] = pack(self.at.rotation * o, if ink { r * 2.0 } else { 0.0 });
            }
        }
        for k in 0..last as u32 {
            for j in 0..N {
                let (a, b) = (first + k * N + j, first + k * N + (j + 1) % N);
                self.b.idx.extend([a, b, b + N, a, b + N, a + N]);
            }
        }
    }
    /// Scatola con gli spigoli smussati di `e`: centro, mezze misure.
    pub fn bx(&mut self, c: Vec3, h: Vec3, e: f32, m: u8) {
        let e = e.min(h.min_element() * 0.9);
        let thick = h.min_element() * 2.0;
        let signs = |k: u32| Vec3::new([-1.0, 1.0][(k & 1) as usize], [-1.0, 1.0][(k >> 1 & 1) as usize], 1.0);
        for a in 0..3 {
            let (u, v) = ((a + 1) % 3, (a + 2) % 3);
            let put = |n: f32, x: f32, y: f32| {
                let mut p = Vec3::ZERO;
                (p[a], p[u], p[v]) = (n, x, y);
                p
            };
            for s in [-1.0, 1.0] {
                let ring = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)];
                let out = ring.map(|(x, y)| put(s, x, y));
                let p = out.map(|o| c + o * (h - Vec3::splat(e)) + put(s * e, 0.0, 0.0));
                self.poly(&p, &[put(s, 0.0, 0.0)], &out, thick, m, FLAT);
            }
            if e <= 0.0 {
                continue;
            }
            // i quattro spigoli lungo l'asse a
            for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                let end = |s: f32| c + put(s, x, y) * (h - Vec3::splat(e));
                let (du, dv) = (put(0.0, x * e, 0.0), put(0.0, 0.0, y * e));
                let p = [end(-1.0) + du, end(-1.0) + dv, end(1.0) + dv, end(1.0) + du];
                let out = [put(-1.0, x, y), put(-1.0, x, y), put(1.0, x, y), put(1.0, x, y)];
                self.poly(&p, &[put(0.0, x, y).normalize()], &out, thick, m, WORN);
            }
        }
        if e > 0.0 {
            for k in 0..8 {
                let s = signs(k).with_z(if k > 3 { 1.0 } else { -1.0 });
                let q = c + s * (h - Vec3::splat(e));
                let p = [q + Vec3::X * s.x * e, q + Vec3::Y * s.y * e, q + Vec3::Z * s.z * e];
                self.poly(&p, &[s.normalize()], &[s], thick, m, WORN);
            }
        }
    }
    /// Piatto da `a` a `b`: mezze misure lungo x e di traverso.
    pub fn bx_from(&mut self, a: Vec3, b: Vec3, h: Vec2, m: u8) {
        let y = (b - a).normalize_or(Vec3::Y);
        let x = (Vec3::X - y * y.x).normalize_or(y.any_orthonormal_vector());
        let t = Transform::from_translation((a + b) * 0.5).with_rotation(Quat::from_mat3(&Mat3::from_cols(x, y, x.cross(y))));
        self.within(t, |s| s.bx(Vec3::ZERO, vec3(h.x, a.distance(b) * 0.5, h.y), h.min_element() * 0.3, m));
    }
    /// Sezione convessa nel piano (u, v) tirata lungo u × v da `from` a `to`; `lean` inclina i due tagli.
    pub fn pull(&mut self, o: Vec3, (u, v): (Vec3, Vec3), shape: &[Vec2], (from, to): (f32, f32), lean: Vec2, m: u8) {
        let w = u.cross(v);
        let at = |p: Vec2, z: f32| o + u * p.x + v * p.y + w * (z + lean.dot(p));
        let mid = shape.iter().sum::<Vec2>() / shape.len() as f32;
        let thick = shape.iter().map(|p| p.distance(mid)).fold(9.0, f32::min).min(to - from) * 1.6;
        let out: Vec<Vec3> = shape.iter().map(|p| (u * (p.x - mid.x) + v * (p.y - mid.y)).normalize()).collect();
        // i pezzi a taglio obliquo si toccano: lì il tratto nero non si gonfia, se no fa i gradini
        let tip = if lean == Vec2::ZERO { 1.0 } else { 0.0 };
        for (z, s) in [(from, -1.0), (to, 1.0)] {
            let p: Vec<Vec3> = shape.iter().map(|p| at(*p, z)).collect();
            let far: Vec<Vec3> = out.iter().map(|o| *o + w * s * tip).collect();
            let n = (w - u * lean.x - v * lean.y).normalize() * s;
            self.poly(&p, &[n], &far, thick, m, FLAT);
        }
        let longest = (0..shape.len()).map(|k| shape[k].distance(shape[(k + 1) % shape.len()])).fold(0.0, f32::max);
        for k in 0..shape.len() {
            let j = (k + 1) % shape.len();
            let (a, b) = (shape[k], shape[j]);
            let e = b - a;
            let side = vec2(e.y, -e.x).normalize_or_zero();
            let side = if side.dot((a + b) * 0.5 - mid) < 0.0 { -side } else { side };
            // un lato corto è uno smusso: lì la vernice se ne va
            let occl = if e.length() < longest * 0.12 { WORN } else { FLAT };
            let p = [at(a, from), at(b, from), at(b, to), at(a, to)];
            let far = [out[k] - w * tip, out[j] - w * tip, out[j] + w * tip, out[k] + w * tip];
            self.poly(&p, &[u * side.x + v * side.y], &far, thick, m, occl);
        }
    }
    /// Pezzo tornito attorno all'asse y: profilo (raggio, altezza) percorso col vuoto a destra, da `arc.0` ad
    /// `arc.1`; `lean` fa girare il profilo salendo (radianti al metro). Se l'arco non è intero le teste si chiudono.
    pub fn turn(&mut self, c: Vec3, shape: &[Vec2], arc: (f32, f32), n: usize, round: bool, lean: f32, m: u8) {
        let whole = (arc.1 - arc.0 - TAU).abs() < 1e-3;
        let dir = |a: f32| vec3(a.cos(), 0.0, a.sin());
        let at = |p: Vec2, a: f32| c + dir(a + lean * p.y) * p.x + Vec3::Y * p.y;
        let norm = |k: usize| {
            let e = shape[k + 1] - shape[k];
            vec2(e.y, -e.x).normalize_or_zero()
        };
        let sides = shape.len() - 1;
        let closed = shape[0].distance(shape[sides]) < 1e-5;
        // sul giunto il tratto nero segue la media dei due lati
        let blend = |k: usize| {
            let a = if k > 0 { norm(k - 1) } else if closed { norm(sides - 1) } else { norm(0) };
            let b = if k < sides { norm(k) } else if closed { norm(0) } else { norm(sides - 1) };
            (a + b).normalize_or(a)
        };
        let (lo, hi) = shape.iter().fold((Vec2::MAX, Vec2::MIN), |(a, b), p| (a.min(*p), b.max(*p)));
        let thick = if closed { (hi - lo).min_element() } else { (hi.x * 2.0).min((hi.y - lo.y) * 2.0) };
        let most = (0..sides).map(|k| shape[k].distance(shape[k + 1])).fold(0.0, f32::max);
        for i in 0..n {
            let a = arc.0.lerp(arc.1, i as f32 / n as f32);
            let b = arc.0.lerp(arc.1, (i + 1) as f32 / n as f32);
            for k in 0..sides {
                let (p, q, s) = (shape[k], shape[k + 1], norm(k));
                if p.x.max(q.x) < 1e-5 {
                    continue;
                }
                let on = |s: Vec2, a: f32, y: f32| dir(a + lean * y) * s.x + Vec3::Y * s.y;
                let flat = (a + b) * 0.5;
                let bent = |a: f32, y: f32| on(s, if round { a } else { flat }, y);
                let occl = if p.distance(q) < most * 0.12 { WORN } else { FLAT };
                let quad = [at(p, a), at(q, a), at(q, b), at(p, b)];
                let nor = [bent(a, p.y), bent(a, q.y), bent(b, q.y), bent(b, p.y)];
                let (x, y) = (blend(k), blend(k + 1));
                let out = [on(x, a, p.y), on(y, a, q.y), on(y, b, q.y), on(x, b, p.y)];
                self.poly(&quad, &nor, &out, thick, m, occl);
            }
        }
        if !whole && closed {
            for (a, s) in [(arc.0, -1.0), (arc.1, 1.0)] {
                let side = |a: f32| vec3(-a.sin(), 0.0, a.cos()) * s;
                let p: Vec<Vec3> = shape[..sides].iter().map(|p| at(*p, a)).collect();
                let out: Vec<Vec3> = (0..sides).map(|k| dir(a) * blend(k).x + Vec3::Y * blend(k).y + side(a)).collect();
                self.poly(&p, &[side(a)], &out, thick, m, FLAT);
            }
        }
    }
    /// Tondino o dado (`n` = 6 e `round` falso) tra due punti, con un piccolo smusso in testa.
    pub fn rod(&mut self, a: Vec3, b: Vec3, r: f32, n: usize, m: u8) {
        let (l, e) = (a.distance(b), (r * 0.25).min(a.distance(b) * 0.3));
        let t = Transform::from_translation(a).with_rotation(Quat::from_rotation_arc(Vec3::Y, (b - a) / l));
        let shape =
            [vec2(0.0, 0.0), vec2(r - e, 0.0), vec2(r, e), vec2(r, l - e), vec2(r - e, l), vec2(0.0, l)];
        self.within(t, |s| s.turn(Vec3::ZERO, &shape, (0.0, TAU), n, n > 6, 0.0, m));
    }
    /// Filo piegato lungo i punti dati; se torna al primo punto è un anello.
    pub fn wire(&mut self, path: &[Vec3], r: f32, n: usize, m: u8) {
        let last = path.len() - 1;
        let ring = path[0].distance(path[last]) < 1e-5;
        let along = |k: usize| {
            let a = if k > 0 { k - 1 } else if ring { last - 1 } else { 0 };
            let b = if k < last { k + 1 } else if ring { 1 } else { last };
            (path[b] - path[a]).normalize()
        };
        let first = along(0);
        let mut side = first.cross(if first.y.abs() > 0.9 { Vec3::X } else { Vec3::Y }).normalize();
        let mut hoops: Vec<Vec<Vec3>> = vec![];
        for k in 0..=last {
            let t = along(k);
            side = (side - t * side.dot(t)).normalize();
            let up = side.cross(t);
            hoops.push(
                (0..=n)
                    .map(|i| {
                        let a = i as f32 / n as f32 * TAU;
                        side * a.cos() + up * a.sin()
                    })
                    .collect(),
            );
        }
        for k in 0..last {
            for i in 0..n {
                let d = [hoops[k][i], hoops[k][i + 1], hoops[k + 1][i + 1], hoops[k + 1][i]];
                let c = [path[k], path[k], path[k + 1], path[k + 1]];
                let p: [Vec3; 4] = std::array::from_fn(|j| c[j] + d[j] * r);
                self.poly(&p, &d, &d, r * 2.0, m, FLAT);
            }
        }
        if !ring {
            for (k, s) in [(0, -1.0), (last, 1.0)] {
                let p: Vec<Vec3> = hoops[k][..n].iter().map(|d| path[k] + *d * r).collect();
                self.poly(&p, &[along(k) * s], &[along(k) * s], r * 2.0, m, FLAT);
            }
        }
    }
    /// Lamiera stampata nel piano xy, rivolta a +z, a quota `z`.
    pub fn sheet(&mut self, area: Rect, z: f32, list: &[Press], m: u8) {
        let cuts = |lo: f32, hi: f32, ends: &dyn Fn(&Press) -> (f32, f32)| {
            let mut v = vec![lo, hi];
            for p in list {
                let (a, b) = ends(p);
                v.extend([a, a + p.2, b - p.2, b]);
            }
            v.retain(|x| (lo..=hi).contains(x));
            v.sort_by(f32::total_cmp);
            v.dedup_by(|a, b| (*a - *b).abs() < 1e-4);
            v
        };
        let xs = cuts(area.min.x, area.max.x, &|p| (p.0.min.x, p.0.max.x));
        let ys = cuts(area.min.y, area.max.y, &|p| (p.0.min.y, p.0.max.y));
        let high = |x: f32, y: f32| {
            let rise = |p: &Press| {
                let d = (x - p.0.min.x).min(p.0.max.x - x).min(y - p.0.min.y).min(p.0.max.y - y);
                p.1 * (d / p.2).clamp(0.0, 1.0)
            };
            z + list.iter().map(rise).sum::<f32>()
        };
        for i in 0..xs.len() - 1 {
            for j in 0..ys.len() - 1 {
                let q = [(xs[i], ys[j]), (xs[i + 1], ys[j]), (xs[i + 1], ys[j + 1]), (xs[i], ys[j + 1])];
                let p = q.map(|(x, y)| vec3(x, y, high(x, y)));
                // negli angoli la piega corre in diagonale
                let bend = |a: usize| (p[a].z - p[(a + 1) % 4].z).abs() + (p[a].z - p[(a + 3) % 4].z).abs();
                let odd = (0..4).max_by(|a, b| bend(*a).total_cmp(&bend(*b))).unwrap();
                for t in [[odd, (odd + 1) % 4, (odd + 2) % 4], [odd, (odd + 2) % 4, (odd + 3) % 4]] {
                    let t = t.map(|k| p[k]);
                    let n = (t[1] - t[0]).cross(t[2] - t[0]).normalize();
                    let occl = if n.z < 0.985 { WORN } else { FLAT };
                    self.poly(&t, &[n], &[Vec3::Z], 0.0, m, occl);
                }
            }
        }
    }
    /// Pannello forato nel piano xy: `count` fori a passo `step` dal centro, ognuno di raggio `r`.
    pub fn holed(&mut self, c: Vec3, count: IVec2, step: f32, r: f32, deep: f32, m: u8) {
        for i in 0..count.x {
            for j in 0..count.y {
                let o = c + ((vec2(i as f32, j as f32) - (count - 1).as_vec2() * 0.5) * step).extend(0.0);
                for k in 0..8 {
                    let spot = |k: i32| Vec2::from_angle((k as f32 + 0.5) / 8.0 * TAU).extend(0.0);
                    let (a, b) = (spot(k), spot(k + 1));
                    let wall = |d: Vec3| d * (step * 0.5 / d.x.abs().max(d.y.abs()));
                    let (oa, ob) = (wall(a), wall(b));
                    let mut p = vec![o + a * r, o + oa];
                    // lo spicchio che copre l'angolo del quadrato
                    if (oa.x.abs() - ob.x.abs()).abs() > 1e-4 {
                        p.push(o + vec3(oa.x.signum(), oa.y.signum(), 0.0) * step * 0.5);
                    }
                    p.extend([o + ob, o + b * r]);
                    self.poly(&p, &[Vec3::Z], &[Vec3::Z], 0.0, m, FLAT);
                    let back = Vec3::Z * deep;
                    let tube = [o + a * r, o + b * r, o + b * r - back, o + a * r - back];
                    self.poly(&tube, &[-a, -b, -b, -a], &[Vec3::Z], 0.0, m, 0.75);
                }
            }
        }
    }
    /// Cifre a stampino, piatte sulla faccia +z: centro e altezza.
    pub fn digits(&mut self, c: Vec3, high: f32, text: &str, m: u8) {
        // segmenti accesi: alto, alto a destra, basso a destra, basso, basso a sinistra, alto a sinistra, mezzo
        const LIT: [u8; 10] = [0x3f, 0x06, 0x5b, 0x4f, 0x66, 0x6d, 0x7d, 0x07, 0x7f, 0x6f];
        let (w, t) = (high * 0.52, high * 0.09);
        let step = high * 0.74;
        let n = text.len() as f32;
        for (k, d) in text.bytes().enumerate() {
            let o = c + Vec3::X * (k as f32 - (n - 1.0) * 0.5) * step;
            let (x, y) = (w * 0.5 - t, high * 0.5 - t);
            let ends = [
                (vec2(-x, y), vec2(x, y)),
                (vec2(x, y), vec2(x, 0.0)),
                (vec2(x, 0.0), vec2(x, -y)),
                (vec2(-x, -y), vec2(x, -y)),
                (vec2(-x, -y), vec2(-x, 0.0)),
                (vec2(-x, 0.0), vec2(-x, y)),
                (vec2(-x, 0.0), vec2(x, 0.0)),
            ];
            for (s, (a, b)) in ends.into_iter().enumerate() {
                if LIT[(d - b'0') as usize] >> s & 1 == 0 {
                    continue;
                }
                let l = (b - a).normalize() * t * 0.8;
                let (a, b, side) = (a - l, b + l, l.perp() * 1.25);
                let p = [a - side, b - side, b + side, a + side].map(|q| o + q.extend(0.0));
                self.poly(&p, &[Vec3::Z], &[Vec3::Z], 0.0, m, FLAT);
            }
        }
    }
    /// Lama o penna di lamiera: a ogni punto quanto è larga per parte. La sezione è un rombo spesso `h`, di piatto verso `n`.
    pub fn blade(&mut self, path: &[(Vec3, f32)], n: Vec3, h: f32, m: u8) {
        let last = path.len() - 1;
        let most = path.iter().map(|p| p.1).fold(1e-4, f32::max);
        let rows: Vec<[Vec3; 4]> = (0..=last)
            .map(|k| {
                let (c, w) = path[k];
                let u = (path[(k + 1).min(last)].0 - path[k.saturating_sub(1)].0).normalize();
                let n = n.reject_from(u).normalize();
                let (side, up) = (u.cross(n) * w, n * h * 0.5 * (0.25 + 0.75 * w / most));
                [c + side, c + up, c - side, c - up]
            })
            .collect();
        for k in 0..last {
            for i in 0..4 {
                let j = (i + 1) % 4;
                let p = [rows[k][i], rows[k][j], rows[k + 1][j], rows[k + 1][i]];
                let mid = (path[k].0 + path[k + 1].0) * 0.5;
                let c = p.iter().sum::<Vec3>() * 0.25 - mid;
                let flat = (p[2] - p[0]).cross(p[3] - p[1]).normalize_or(c.normalize_or(Vec3::Y));
                let flat = if flat.dot(c) < 0.0 { -flat } else { flat };
                let out = [p[0] - path[k].0, p[1] - path[k].0, p[2] - path[k + 1].0, p[3] - path[k + 1].0].map(|o| o.normalize_or(flat));
                self.poly(&p, &[flat], &out, h, m, if i % 2 == 0 { FLAT } else { 0.42 });
            }
        }
    }
    /// Filo molato di piatto, avanti verso -z: per ogni punto la x dietro, la x davanti e quanto arriva avanti. Dietro è spesso
    /// `h.0` per parte, sul filo `h.1`.
    pub fn honed(&mut self, line: &[(f32, f32, f32)], back: f32, h: (f32, f32), m: u8) {
        let rear = |k: usize, y: f32| vec3(line[k].0, h.0 * y, -back);
        let lip = |k: usize, y: f32| vec3(line[k].1, h.1 * y, -line[k].2);
        for k in 0..line.len() - 1 {
            for y in [-1.0f32, 1.0] {
                let n = vec3(0.0, y * (line[k].2.max(line[k + 1].2) - back), h.1 - h.0).normalize();
                let out = [Vec3::Y * y, Vec3::Y * y, vec3(0.0, y, -1.0), vec3(0.0, y, -1.0)];
                self.poly(&[rear(k, y), rear(k + 1, y), lip(k + 1, y), lip(k, y)], &[n], &out, h.0, m, FLAT);
            }
            let d = lip(k + 1, 0.0) - lip(k, 0.0);
            let n = vec3(d.z, 0.0, -d.x).normalize();
            self.poly(&[lip(k, -1.0), lip(k + 1, -1.0), lip(k + 1, 1.0), lip(k, 1.0)], &[n], &[n], h.0, m, FLAT);
        }
        for (k, x) in [(0, -1.0), (line.len() - 1, 1.0)] {
            self.poly(&[rear(k, -1.0), lip(k, -1.0), lip(k, 1.0), rear(k, 1.0)], &[Vec3::X * x], &[Vec3::X * x], h.0, m, FLAT);
        }
    }
    /// Triangolo o quadrilatero piatto, senza tratto nero.
    pub fn flat(&mut self, p: &[Vec3], n: Vec3, m: u8) {
        self.poly(p, &[n.normalize()], &[n], 0.0, m, FLAT);
    }
}
/// Quadrato con gli angoli smussati, per `pull`.
pub fn cut(h: Vec2, e: f32) -> [Vec2; 8] {
    let (x, y) = (h.x, h.y);
    [(x, -y + e), (x, y - e), (x - e, y), (-x + e, y), (-x, y - e), (-x, -y + e), (-x + e, -y), (x - e, -y)].map(Vec2::from)
}
