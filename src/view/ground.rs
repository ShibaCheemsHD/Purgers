//! Le trame del terreno, posate pezzo per pezzo: ogni filo d'erba, foglia e sasso è un oggetto con la sua altezza, e chi
//! sta più in alto copre gli altri. Un riquadro è largo `WIDE` metri e si ripete senza giunte.
//! Per ogni terreno due immagini: colore (radice) e altezza; pendenza, luce che arriva nei buchi, ruvidezza.

/// Metri di mondo coperti da un riquadro.
pub const WIDE: f32 = 2.5;
pub const LAYERS: usize = 10;
/// Quanto è alto il rilievo di ogni terreno, in metri, da zero a uno nell'immagine. In `skin.wesl` c'è la stessa riga.
pub const TALL: [f32; LAYERS] = [0.060, 0.035, 0.022, 0.030, 0.040, 0.035, 0.075, 0.034, 0.080, 0.045];

pub(super) type Rgb = [f32; 3];

pub(super) struct Dice(pub u32);
impl Dice {
    pub fn roll(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 >> 8) as f32 / 16_777_216.0
    }
    pub fn span(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.roll()
    }
    fn pick<T: Copy>(&mut self, of: &[T]) -> T {
        of[(self.roll() * of.len() as f32) as usize % of.len()]
    }
}

pub(super) fn hash(x: i32, y: i32, s: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(374_761_393) ^ (y as u32).wrapping_mul(668_265_263) ^ s.wrapping_mul(2_246_822_519);
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    ((h ^ (h >> 16)) & 65_535) as f32 / 65_535.0
}
/// Rumore che si ripete ogni `per` caselle; u e v vanno da 0 a 1 sul riquadro.
fn noise(u: f32, v: f32, per: i32, s: u32) -> f32 {
    let (x, y) = (u * per as f32, v * per as f32);
    let (i, j) = (x.floor(), y.floor());
    let ease = |t: f32| t * t * (3.0 - 2.0 * t);
    let (f, g) = (ease(x - i), ease(y - j));
    let at = |a: i32, b: i32| hash((i as i32 + a).rem_euclid(per), (j as i32 + b).rem_euclid(per), s);
    let (a, b) = (at(0, 0) * (1.0 - f) + at(1, 0) * f, at(0, 1) * (1.0 - f) + at(1, 1) * f);
    a * (1.0 - g) + b * g
}
pub(super) fn cloud(u: f32, v: f32, per: i32, many: u32, s: u32) -> f32 {
    let (mut sum, mut w, mut all) = (0.0, 1.0, 0.0);
    for k in 0..many {
        sum += noise(u, v, per << k, s + k * 17) * w;
        all += w;
        w *= 0.55;
    }
    sum / all
}
pub(super) fn step(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
pub(super) fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}
pub(super) fn dim(a: Rgb, k: f32) -> Rgb {
    a.map(|v| v * k)
}
/// Da esadecimale a luce vera.
pub(super) fn hex(h: u32) -> Rgb {
    [16, 8, 0].map(|s| ((h >> s & 255) as f32 / 255.0).powf(2.2))
}

pub(super) struct Bed {
    n: usize,
    /// Metri per punto.
    m: f32,
    high: Vec<f32>,
    color: Vec<Rgb>,
    rough: Vec<f32>,
}
impl Bed {
    pub fn new(n: usize, wide: f32, f: impl Fn(f32, f32) -> (f32, Rgb, f32)) -> Bed {
        let mut b = Bed { n, m: wide / n as f32, high: vec![], color: vec![], rough: vec![] };
        for i in 0..n * n {
            let (h, c, r) = f((i % n) as f32 / n as f32, (i / n) as f32 / n as f32);
            b.high.push(h);
            b.color.push(c);
            b.rough.push(r);
        }
        b
    }
    /// Un punto, se sta sopra a quello che c'è già.
    fn put(&mut self, x: i32, y: i32, h: f32, c: Rgb, r: f32) {
        let n = self.n as i32;
        let i = (y.rem_euclid(n) * n + x.rem_euclid(n)) as usize;
        if h > self.high[i] {
            (self.high[i], self.color[i], self.rough[i]) = (h, c, r);
        }
    }
    fn ground(&self, x: f32, y: f32) -> f32 {
        let n = self.n as i32;
        let at = |v: f32| ((v / self.m) as i32).rem_euclid(n);
        self.high[(at(y) * n + at(x)) as usize]
    }
    /// Un filo: parte dalla radice, si curva e finisce a punta. Misure in metri; `h` altezza alla radice e in cima.
    #[allow(clippy::too_many_arguments)]
    fn blade(&mut self, x: f32, y: f32, way: f32, bend: f32, long: f32, wide: f32, h: [f32; 2], c: [Rgb; 2], rough: f32) {
        let count = (long / self.m * 1.6) as i32 + 2;
        let (mut px, mut py, mut a) = (x, y, way);
        for k in 0..count {
            let t = k as f32 / count as f32;
            // largo a metà, stretto alla radice, a punta in cima
            let half = wide * 0.5 * (0.55 + 0.45 * (t * 3.0).min(1.0)) * (1.0 - t * t * t).max(0.0) / self.m;
            let tall = h[0] + (h[1] - h[0]) * (1.0 - (1.0 - t) * (1.0 - t));
            let base = mix(c[0], c[1], t);
            let (sx, sy) = (-a.sin(), a.cos());
            let reach = half.max(0.5).ceil() as i32;
            for j in -reach * 2..=reach * 2 {
                let o = j as f32 * 0.5;
                if o.abs() > half.max(0.5) {
                    continue;
                }
                let e = o / half.max(0.5);
                // a doccia: la costa in mezzo è più bassa e più chiara, un lato prende luce e l'altro no
                let shape = 0.0016 * (1.0 - (e.abs() * 2.0 - 1.0).powi(2));
                let shade = 1.0 + 0.16 * e - if e.abs() < 0.2 { -0.10 } else { 0.0 };
                self.put((px / self.m + sx * o) as i32, (py / self.m + sy * o) as i32, tall + shape, dim(base, shade), rough);
            }
            let go = long / count as f32;
            (px, py) = (px + a.cos() * go, py + a.sin() * go);
            a += bend / count as f32;
        }
    }
    /// Un sasso, affondato per metà o più: tondo, con gobbe sue.
    #[allow(clippy::too_many_arguments)]
    fn stone(&mut self, x: f32, y: f32, r: [f32; 2], way: f32, base: f32, tall: f32, c: Rgb, seed: u32) {
        let big = r[0].max(r[1]) * 1.15;
        let k = (big / self.m) as i32 + 1;
        let (cx, cy) = (x / self.m, y / self.m);
        let (s, o) = way.sin_cos();
        for j in -k..=k {
            for i in -k..=k {
                let (dx, dy) = (i as f32 * self.m, j as f32 * self.m);
                let (u, v) = ((dx * o + dy * s) / r[0], (dy * o - dx * s) / r[1]);
                let turn = v.atan2(u);
                let lump = 1.0 + 0.10 * (turn * 3.0 + seed as f32).sin() + 0.07 * (turn * 5.0 + seed as f32 * 2.3).sin();
                let d = (u.abs().powf(2.4) + v.abs().powf(2.4)).powf(1.0 / 2.4) * lump;
                if d >= 1.0 {
                    continue;
                }
                let dome = (1.0 - d * d).sqrt();
                let (fu, fv) = ((cx + i as f32) / self.n as f32, (cy + j as f32) / self.n as f32);
                let grit = cloud(fu, fv, 96, 3, seed % 7);
                let tint = 0.78 + 0.44 * grit;
                self.put(cx as i32 + i, cy as i32 + j, base + tall * (dome.powf(0.7) + (grit - 0.5) * 0.10), dim(c, tint * (0.72 + 0.28 * dome)), 0.80);
            }
        }
    }
    /// Una foglia caduta: costa, nervature, bordi arricciati. `lobes` la fa di quercia.
    #[allow(clippy::too_many_arguments)]
    fn leaf(&mut self, x: f32, y: f32, way: f32, long: f32, wide: f32, lobes: f32, base: f32, curl: f32, c: Rgb) {
        let k = (long * 0.55 / self.m) as i32 + 1;
        let (s, o) = way.sin_cos();
        let (cx, cy) = (x / self.m, y / self.m);
        for j in -k..=k {
            for i in -k..=k {
                let (dx, dy) = (i as f32 * self.m, j as f32 * self.m);
                let t = (dx * o + dy * s) / long + 0.5;
                let v = dy * o - dx * s;
                if !(0.0..=1.0).contains(&t) {
                    continue;
                }
                let lobe = 1.0 - lobes * (0.5 + 0.5 * (t * 26.0).cos());
                let half = if t < 0.12 { 0.0012 } else { wide * 0.5 * (std::f32::consts::PI * ((t - 0.12) / 0.88).powf(0.75)).sin().max(0.0) * lobe };
                let e = v.abs() / half.max(0.0001);
                if e > 1.0 {
                    continue;
                }
                let rib = 1.0 - step(0.0, 0.0016, v.abs());
                let vein = (1.0 - step(0.0, 0.22, ((t * 9.0 - e * 0.9).fract() - 0.5).abs())) * 0.6 * (1.0 - rib);
                let high = base + curl * (e * e * 0.7 + (t - 0.5).powi(2) * 1.6) + 0.0010 * rib;
                let tint = 1.0 + 0.30 * rib - 0.16 * vein + if v > 0.0 { 0.10 } else { -0.08 } - 0.22 * step(0.75, 1.0, e);
                self.put(cx as i32 + i, cy as i32 + j, high, dim(c, tint), 0.72);
            }
        }
    }
    fn blur(&self, r: usize) -> Vec<f32> {
        let n = self.n;
        let pass = |from: &[f32]| -> Vec<f32> {
            // una riga alla volta, e l'uscita è girata: due passate la rimettono dritta
            let mut out = vec![0.0; n * n];
            for y in 0..n {
                let row = &from[y * n..(y + 1) * n];
                let mut sum: f32 = (0..=2 * r).map(|k| row[(k + n - r) % n]).sum();
                for x in 0..n {
                    out[x * n + y] = sum / (2 * r + 1) as f32;
                    sum += row[(x + r + 1) % n] - row[(x + n - r) % n];
                }
            }
            out
        };
        pass(&pass(&self.high))
    }
}

fn soil(n: usize, light: Rgb, dark: Rgb, lift: f32, s: u32) -> Bed {
    Bed::new(n, WIDE, move |u, v| {
        let big = cloud(u, v, 5, 4, s);
        let fine = cloud(u, v, 60, 4, s + 90);
        let crumb = noise(u, v, 330, s + 40);
        let h = lift * (big * 0.55 + fine * 0.32 + crumb * 0.13);
        (h, dim(mix(dark, light, step(0.25, 0.72, big * 0.5 + fine * 0.5)), 0.80 + 0.40 * crumb), 0.96)
    })
}

/// Erba: `count` fili a ciuffi; ogni ciuffo ha verso e tinta suoi.
fn sward(b: &mut Bed, count: usize, long: [f32; 2], tall: f32, hues: &[u32], d: &mut Dice) {
    let tones: Vec<Rgb> = hues.iter().map(|h| hex(*h)).collect();
    let (mut left, mut k) = (count, 0.0f32);
    while left > 0 {
        // sparsi in modo regolare: a caso puro restano chiazze nude, e una chiazza che si ripete si vede da lontano
        k += 1.0;
        let (x, y) = ((k * 0.754_877_7 + 0.03 * d.roll()).fract() * WIDE, (k * 0.569_840_3 + 0.03 * d.roll()).fract() * WIDE);
        let main = d.pick(&tones);
        // il vento li ha pettinati quasi tutti dalla stessa parte, ma ogni ciuffo si apre
        let wind = noise(x / WIDE, y / WIDE, 4, 5) * 5.0;
        let tuft = (d.span(12.0, 46.0) as usize).min(left);
        left -= tuft;
        let up = d.span(0.55, 1.0) * tall;
        for _ in 0..tuft {
            let (a, r) = (d.span(0.0, 6.283), d.roll().sqrt() * 0.055);
            let way = a * 0.45 + wind + d.span(-0.7, 0.7);
            let l = d.span(long[0], long[1]);
            let c = dim(mix(main, d.pick(&tones), d.roll() * 0.45), d.span(0.75, 1.25));
            let (px, py) = (x + a.cos() * r, y + a.sin() * r);
            let h = b.ground(px, py).min(tall * 0.35);
            let wide = d.span(0.0045, 0.0090);
            let top = h + up * d.span(0.45, 1.0);
            b.blade(px, py, way, d.span(-1.1, 1.1), l, wide, [h, top], [dim(c, 0.42), c], 0.82);
        }
    }
}
fn stones(b: &mut Bed, count: usize, size: [f32; 2], hues: &[u32], sunk: f32, d: &mut Dice) {
    for _ in 0..count {
        let (x, y) = (d.span(0.0, WIDE), d.span(0.0, WIDE));
        // molti piccoli, pochi grandi
        let r = size[0] + (size[1] - size[0]) * d.roll().powf(3.2);
        let c = dim(hex(d.pick(hues)), d.span(0.7, 1.25));
        let flat = d.span(0.60, 1.0);
        let base = b.ground(x, y) - r * sunk;
        let seed = (d.roll() * 1000.0) as u32;
        b.stone(x, y, [r, r * flat], d.span(0.0, 6.283), base, r * d.span(0.55, 0.85), c, seed);
    }
}
/// Fuscelli e paglia che stanno per terra.
fn straws(b: &mut Bed, count: usize, long: [f32; 2], wide: f32, hues: &[u32], d: &mut Dice) {
    for _ in 0..count {
        let (x, y) = (d.span(0.0, WIDE), d.span(0.0, WIDE));
        let c = dim(hex(d.pick(hues)), d.span(0.7, 1.2));
        let h = b.ground(x, y) + 0.002;
        let l = d.span(long[0], long[1]);
        b.blade(x, y, d.span(0.0, 6.283), d.span(-0.5, 0.5), l, wide * d.span(0.7, 1.4), [h, h + 0.002], [dim(c, 0.8), c], 0.80);
    }
}

fn lay(which: usize, n: usize) -> Bed {
    let mut d = Dice(0x9E37_79B9 ^ (which as u32 + 1).wrapping_mul(7919));
    let d = &mut d;
    match which {
        // prato folto
        0 => {
            let mut b = soil(n, hex(0x4a3c28), hex(0x2a2118), 0.012, 3);
            straws(&mut b, 900, [0.05, 0.13], 0.005, &[0xa08a52, 0x7c6a3e], d);
            sward(&mut b, 21_000, [0.07, 0.17], 0.050, &[0x72803f, 0x868e4b, 0x5f7038, 0x9c9a58, 0x6b7842], d);
            b
        }
        // erba secca, con la terra che si vede
        1 => {
            let mut b = soil(n, hex(0x87705a), hex(0x57473a), 0.012, 13);
            stones(&mut b, 260, [0.004, 0.016], &[0x9a8c74, 0x7c6f5c, 0xa89a80], 0.4, d);
            straws(&mut b, 2600, [0.05, 0.16], 0.005, &[0xb89f60, 0x94804a, 0xc9b479], d);
            sward(&mut b, 7_500, [0.06, 0.15], 0.026, &[0xb59c5a, 0xa08a4c, 0xc6b070, 0x8c8a48, 0x8a7440], d);
            b
        }
        // terra battuta
        2 => {
            let mut b = soil(n, hex(0x8f7a60), hex(0x62513e), 0.013, 23);
            stones(&mut b, 2600, [0.003, 0.012], &[0x8f7656, 0x76603f, 0xa08a6a], 0.35, d);
            stones(&mut b, 210, [0.008, 0.032], &[0x9c9080, 0x83796a, 0xb0a083, 0x8d6f50], 0.55, d);
            straws(&mut b, 260, [0.03, 0.10], 0.004, &[0xb09a62, 0x6c5638], d);
            b
        }
        // ghiaia pestata
        3 => {
            let mut b = soil(n, hex(0x8a7a64), hex(0x5c4e3c), 0.010, 33);
            stones(&mut b, 9000, [0.005, 0.020], &[0x9c9080, 0x857b6c, 0xb3a68c, 0x8f7a5c, 0x74695c], 0.25, d);
            stones(&mut b, 950, [0.014, 0.046], &[0xa2978a, 0x8a8173, 0xb8ab93, 0x7c7266], 0.45, d);
            b
        }
        4 => cobbles(n, d),
        // foglie del bosco
        5 => {
            let mut b = soil(n, hex(0x4c3726), hex(0x271b13), 0.010, 53);
            straws(&mut b, 5200, [0.03, 0.08], 0.0032, &[0x7a5232, 0x5e3f28, 0x8e6840], d);
            let hues = [0x8a5a30, 0x6e4526, 0xa9713a, 0x5a3b26, 0xb98a48, 0x7d6440, 0x94502a, 0x6f5a3e];
            for k in 0..3400 {
                let c = dim(hex(d.pick(&hues)), d.span(0.62, 1.2));
                let long = d.span(0.050, 0.105);
                let base = 0.006 + 0.020 * k as f32 / 3400.0 + d.span(0.0, 0.003);
                let oak = if d.roll() < 0.4 { 0.42 } else { 0.0 };
                let (x, y, way) = (d.span(0.0, WIDE), d.span(0.0, WIDE), d.span(0.0, 6.283));
                b.leaf(x, y, way, long, long * d.span(0.42, 0.62), oak, base, d.span(-0.004, 0.012), c);
            }
            for _ in 0..70 {
                let (x, y, l) = (d.span(0.0, WIDE), d.span(0.0, WIDE), d.span(0.10, 0.35));
                let c = dim(hex(0x54402c), d.span(0.7, 1.2));
                b.blade(x, y, d.span(0.0, 6.283), d.span(-0.6, 0.6), l, d.span(0.006, 0.013), [0.029, 0.031], [c, dim(c, 1.15)], 0.9);
            }
            b
        }
        7 => mud(n, d),
        8 => strata(n, d),
        // greto: sabbia e sassi tondi portati dall'acqua
        9 => {
            let mut b = soil(n, hex(0x8c7d64), hex(0x5e5140), 0.010, 93);
            let hues = [0x8d897f, 0x6f6d68, 0xa79c88, 0x9b8a70, 0x77705f, 0xb8b0a0, 0x7d6a58];
            stones(&mut b, 6200, [0.005, 0.020], &hues, 0.25, d);
            stones(&mut b, 900, [0.018, 0.050], &hues, 0.40, d);
            stones(&mut b, 80, [0.045, 0.088], &hues, 0.52, d);
            straws(&mut b, 60, [0.05, 0.16], 0.005, &[0x6c5638, 0x86703f], d);
            b
        }
        // zolle
        _ => {
            let mut b = soil(n, hex(0x74604a), hex(0x4a3a2c), 0.022, 63);
            stones(&mut b, 5200, [0.008, 0.030], &[0x725c46, 0x5c4a38, 0x806a52], 0.30, d);
            stones(&mut b, 620, [0.025, 0.075], &[0x766048, 0x64503c, 0x866e54], 0.42, d);
            stones(&mut b, 90, [0.008, 0.026], &[0x968a78, 0x7e7464], 0.45, d);
            straws(&mut b, 420, [0.04, 0.13], 0.005, &[0xa8925c, 0x86703f], d);
            b
        }
    }
}

/// Fango bagnato: gobbe lisce, orme piene d'acqua, qualche sasso e qualche filo affondato.
fn mud(n: usize, d: &mut Dice) -> Bed {
    const SIDE: i32 = 9;
    let mut b = Bed::new(n, WIDE, |u, v| {
        let warp = |s| (cloud(u, v, 14, 3, s) - 0.5) * 0.35;
        let (x, y) = (u * SIDE as f32 + warp(107), v * SIDE as f32 + warp(108));
        // le orme: conche allungate col labbro rialzato
        let (mut dent, mut lip) = (0.0f32, 0.0f32);
        for k in 0..9 {
            let (i, j) = (x.floor() as i32 + k % 3 - 1, y.floor() as i32 + k / 3 - 1);
            let h = |s| hash(i.rem_euclid(SIDE), j.rem_euclid(SIDE), s);
            if h(103) < 0.70 {
                continue;
            }
            let (dx, dy) = (x - i as f32 - 0.5 - (h(104) - 0.5) * 0.6, y - j as f32 - 0.5 - (h(105) - 0.5) * 0.6);
            let (s, c) = (h(106) * 6.283).sin_cos();
            let r = (((dx * c + dy * s) / 0.44).powi(2) + ((dy * c - dx * s) / 0.25).powi(2)).sqrt();
            dent = dent.max(1.0 - step(0.55, 1.0, r));
            lip = lip.max((1.0 - (r - 1.12).abs() / 0.28).max(0.0));
        }
        let big = cloud(u, v, 5, 3, 101);
        let fine = cloud(u, v, 40, 4, 102);
        let h = 0.014 * step(0.2, 0.8, big) + 0.005 * fine + 0.006 * lip * (1.0 - dent) - 0.012 * dent;
        let c = mix(hex(0x3e3124), hex(0x6e5a44), (0.35 * big + 0.65 * fine) * (1.0 - 0.45 * dent));
        (h.max(0.0) + 0.002, c, 0.55 + 0.25 * fine)
    });
    // zolle spremute fuori, e sassi impastati
    stones(&mut b, 2600, [0.006, 0.026], &[0x55442f, 0x4a3a2a, 0x614e3a], 0.62, d);
    stones(&mut b, 420, [0.004, 0.018], &[0x7c6c56, 0x685844, 0x8d8068], 0.55, d);
    straws(&mut b, 240, [0.03, 0.11], 0.004, &[0x7d6a42, 0x5a462e], d);
    b
}
/// Roccia a strati: lamine sottili dentro banchi grossi, mangiate dalla pioggia dove più dove meno, e qualche spacco.
fn strata(n: usize, d: &mut Dice) -> Bed {
    let hues = [0x9c8f78, 0x857a68, 0xa89a7e, 0x766d60, 0x92816a, 0x8a8576].map(hex);
    let mut b = Bed::new(n, WIDE, |u, v| {
        let grit = cloud(u, v, 70, 4, 116);
        let rough = cloud(u, v, 9, 5, 112) - 0.5;
        // la quota nello strato: ondeggia larga e trema stretta
        let y = v + (cloud(u, v, 2, 2, 111) - 0.5) * 0.16 + rough * 0.060 + (grit - 0.5) * 0.010;
        // banchi: ognuno sporge di suo, e il labbro di sopra è consumato
        let bank = |per: i32, s: u32| {
            let (i, f) = ((y * per as f32).floor() as i32, (y * per as f32).rem_euclid(1.0));
            let id = i.rem_euclid(per);
            // la stessa lamina qui sporge e un metro più in là è già crollata
            let reach = 0.55 * hash(id, 0, s) + 0.45 * step(0.35, 0.62, noise(u, hash(id, 1, s), 7, s + 1));
            let lip = (f / 0.30).min(1.0) * ((1.0 - f) / 0.12).min(1.0);
            (id, reach * (0.45 + 0.55 * lip * (2.0 - lip)))
        };
        let (big, a) = bank(7, 113);
        let (thin, c) = bank(31, 123);
        // spacchi quasi verticali, solo a tratti
        let x = u + rough * 0.10;
        let gap = (noise(x, 0.5, 5, 131) - 0.5).abs();
        let split = (1.0 - step(0.0, 0.022, gap)) * step(0.58, 0.70, cloud(u, v, 4, 2, 133));
        let chip = step(0.55, 0.75, cloud(u, v, 18, 3, 117));
        let h = (0.034 * a + 0.018 * c + 0.016 * (rough + 0.5) + 0.006 * grit - 0.006 * chip - 0.030 * split).max(0.0);
        let tone = mix(hues[(hash(big, 3, 119) * 5.99) as usize], hues[(hash(thin, 4, 120) * 5.99) as usize], 0.45);
        let c = dim(tone, (0.62 + 0.62 * grit) * (0.80 + 0.35 * (a * 0.6 + c * 0.4)) * (1.0 - 0.55 * split));
        // ruggine che cola, licheni chiari, terra nelle rientranze
        let c = mix(c, dim(hex(0x8f6238), 0.6 + 0.7 * grit), 0.40 * step(0.55, 0.72, noise(u, v, 13, 135) * 0.6 + noise(u, 0.5, 23, 136) * 0.4));
        let c = mix(c, hex(0xb4b09a), 0.45 * step(0.64, 0.70, cloud(u, v, 14, 4, 121)));
        (h, mix(hex(0x443628), c, step(0.010, 0.030, h)), 0.90)
    });
    stones(&mut b, 420, [0.004, 0.016], &[0x9c9080, 0x857b6c], 0.4, d);
    b
}

/// Ciottoli messi a mano: ognuno riempie il posto che ha, tra l'uno e l'altro terra, muschio e fili d'erba.
fn cobbles(n: usize, d: &mut Dice) -> Bed {
    const SIDE: i32 = 19;
    let cell = WIDE / SIDE as f32;
    let spot = |i: i32, j: i32| {
        let (a, b) = (i.rem_euclid(SIDE), j.rem_euclid(SIDE));
        let slip = if j.rem_euclid(2) == 0 { 0.0 } else { 0.5 };
        ((i as f32 + slip + 0.5 + (hash(a, b, 1) - 0.5) * 0.74) * cell, (j as f32 + 0.5 + (hash(a, b, 2) - 0.5) * 0.66) * cell, a, b)
    };
    let hues = [0x8f8472, 0x7f7566, 0x998c76, 0x756d61, 0x8a7862, 0x838079].map(hex);
    let (joint, moss) = ([hex(0x6e5b46), hex(0x4c3e2e)], [hex(0x62693a), hex(0x464d2a)]);
    let mut b = Bed::new(n, WIDE, |u, v| {
        let warp = |s| (cloud(u, v, 24, 3, s) - 0.5) * 0.030;
        let (x, y) = (u * WIDE + warp(7), v * WIDE + warp(8));
        let (i, j) = ((x / cell) as i32, (y / cell) as i32);
        let near = |f: &mut dyn FnMut(f32, f32, i32, i32)| {
            for q in -2..=2 {
                for p in -2..=2 {
                    let (sx, sy, a, c) = spot(i + p, j + q);
                    f(x - sx, y - sy, a, c);
                }
            }
        };
        let (mut one, mut id, mut off) = (9.0f32, (0, 0), (0.0, 0.0));
        near(&mut |dx, dy, a, c| {
            let r = dx * dx + dy * dy;
            if r < one {
                (one, id, off) = (r, (a, c), (dx, dy));
            }
        });
        let h = |s| hash(id.0, id.1, s);
        // quanto manca al bordo del suo posto: i lati si sommano piano, così gli angoli vengono tondi
        let mut sum = 0.0f32;
        near(&mut |dx, dy, a, c| {
            if (a, c) != id {
                let (nx, ny) = (off.0 - dx, off.1 - dy);
                let l = (nx * nx + ny * ny).sqrt();
                sum += (-((l * 0.5) - (off.0 * nx + off.1 * ny) / l) / 0.010).exp();
            }
        });
        let edge = -0.010 * sum.ln();
        let round = ((edge - 0.004 - 0.008 * h(8)) / 0.036).clamp(0.0, 1.0);
        let grit = cloud(u, v, 80, 4, 71);
        let crumb = noise(u, v, 300, 72);
        if round <= 0.0 {
            let green = step(0.46, 0.60, cloud(u, v, 6, 3, 74));
            let c = mix(mix(joint[1], joint[0], grit), mix(moss[1], moss[0], crumb), green);
            return (0.004 + 0.006 * grit + 0.003 * green * crumb, dim(c, 0.8 + 0.4 * crumb), 0.96);
        }
        let dome = (1.0 - (1.0 - round).powi(2)).sqrt();
        let tilt = (off.0 * (h(3) - 0.5) + off.1 * (h(4) - 0.5)) * 0.12;
        let high = 0.012 + dome * (0.010 + 0.011 * h(5)) + tilt + (grit - 0.5) * 0.0035;
        let c = dim(hues[(h(6) * 5.99) as usize], (0.80 + 0.28 * h(9)) * (0.78 + 0.40 * grit));
        // consumati e chiari in cima, sporchi verso la terra
        (high, dim(mix(joint[0], c, step(0.0, 0.45, dome)), 0.62 + 0.42 * dome), 0.62 + 0.25 * grit)
    });
    // qualche filo d'erba negli spazi
    for _ in 0..1500 {
        let (x, y) = (d.span(0.0, WIDE), d.span(0.0, WIDE));
        if b.ground(x, y) < 0.010 && cloud(x / WIDE, y / WIDE, 6, 3, 74) > 0.50 {
            for _ in 0..6 {
                let c = dim(hex(d.pick(&[0x647a34, 0x7c8a3e, 0x4c642a])), d.span(0.75, 1.2));
                let l = d.span(0.02, 0.055);
                b.blade(x, y, d.span(0.0, 6.283), d.span(-1.0, 1.0), l, 0.005, [0.010, 0.036], [dim(c, 0.4), c], 0.85);
            }
        }
    }
    b
}

/// Le due immagini di una trama (dopo quelle del terreno vengono quelle di `wall.rs`), con le copie rimpicciolite in fila. Restituisce anche quante sono.
pub fn bake(which: usize, n: usize) -> ([Vec<u8>; 2], u32) {
    let (b, tall) = if which < LAYERS { (lay(which, n), TALL[which]) } else { (super::wall::lay(which - LAYERS, n), super::wall::TALL[which - LAYERS]) };
    let (small, wide) = (b.blur(n / 256 + 1), b.blur(n / 64 + 1));
    let g = |x: usize, y: usize| b.high[(y % n) * n + x % n];
    let mut px: Vec<[f32; 8]> = (0..n * n)
        .map(|i| {
            let (x, y) = (i % n, i / n);
            let (dx, dy) = (g(x + 1, y) - g(x + n - 1, y), g(x, y + 1) - g(x, y + n - 1));
            let lean = |v: f32| 0.5 - (v / (2.0 * b.m) * 0.5).clamp(-1.0, 1.0) * 0.5;
            // chi sta sotto ai vicini riceve meno cielo
            let sunk = ((small[i] - b.high[i]) * 1.1 + (wide[i] - b.high[i]) * 0.9) / tall;
            let open = (1.0 - 1.5 * sunk.max(0.0)).clamp(0.10, 1.0);
            let c = b.color[i];
            [c[0], c[1], c[2], (b.high[i] / tall).clamp(0.0, 1.0), lean(dx), lean(dy), open, b.rough[i]]
        })
        .collect();
    let (mut out, mut w, mut levels) = ([vec![], vec![]], n, 0);
    loop {
        for p in &px {
            // il colore si tiene come radice: nei toni scuri servono più gradini
            out[0].extend([p[0].sqrt(), p[1].sqrt(), p[2].sqrt(), p[3]].map(|v| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8));
            out[1].extend([p[4], p[5], p[6], p[7]].map(|v| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8));
        }
        levels += 1;
        if w == 1 {
            return (out, levels);
        }
        let k = w / 2;
        px = (0..k * k)
            .map(|i| {
                let (x, y) = (i % k * 2, i / k * 2);
                let q = [px[y * w + x], px[y * w + x + 1], px[(y + 1) * w + x], px[(y + 1) * w + x + 1]];
                std::array::from_fn(|c| (q[0][c] + q[1][c] + q[2][c] + q[3][c]) * 0.25)
            })
            .collect();
        w = k;
    }
}
