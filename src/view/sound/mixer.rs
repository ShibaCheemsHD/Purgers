//! Il mixer: una sola sorgente sonora sempre accesa che somma tutte le voci.
//!
//! Serve per ciò che un suono alla volta non può fare: chi è lontano arriva cupo e perso nella nebbia, un'esplosione
//! abbassa per un attimo tutto il resto, la stanza rimanda i colpi forti, e in cima un limitatore tiene tutto sotto
//! controllo anche quando esplode mezzo cantiere.
use super::synth::RATE;
use std::sync::Arc;
use std::sync::mpsc::Receiver;

/// Voci insieme; oltre, la più debole lascia il posto.
const MOST: usize = 56;

pub enum Order {
    Play(Play),
    /// Un suono continuo: `key` lo riconosce da un fotogramma all'altro, volume zero lo spegne.
    Hold {
        key: u8,
        clip: Arc<[f32]>,
        gain: f32,
        pan: f32,
        speed: f32,
    },
    /// Volume generale.
    Master(f32),
    /// Tace tutto: si cambia mondo.
    Hush,
}
pub struct Play {
    pub clip: Arc<[f32]>,
    pub gain: f32,
    /// Da -1 sinistra a 1 destra.
    pub pan: f32,
    pub speed: f32,
    /// Taglio degli acuti, in hertz: la distanza se li mangia.
    pub cut: f32,
    /// Quanto manda nella stanza.
    pub wet: f32,
    /// Quanto fa abbassare gli altri.
    pub weight: f32,
    /// Secondi prima di partire.
    pub wait: f32,
}

struct Voice {
    clip: Arc<[f32]>,
    pos: f64,
    speed: f32,
    gain: [f32; 2],
    k: f32,
    low: [f32; 2],
    wet: f32,
    weight: f32,
    loud: f32,
}
struct Hum {
    key: u8,
    clip: Arc<[f32]>,
    pos: f64,
    speed: f32,
    now: [f32; 2],
    want: [f32; 2],
}

/// Un pezzo di riverbero: ritardo che torna indietro perdendo gli acuti.
struct Comb {
    buf: Vec<f32>,
    i: usize,
    back: f32,
    low: f32,
}
impl Comb {
    fn new(n: usize, back: f32) -> Comb {
        Comb { buf: vec![0.0; n], i: 0, back, low: 0.0 }
    }
    fn run(&mut self, x: f32) -> f32 {
        let y = self.buf[self.i];
        self.low += (y - self.low) * 0.42;
        self.buf[self.i] = x + self.low * self.back;
        self.i = (self.i + 1) % self.buf.len();
        y
    }
}
/// Sparpaglia gli echi senza cambiare il colore.
struct Blur(Vec<f32>, usize);
impl Blur {
    fn run(&mut self, x: f32) -> f32 {
        let y = self.0[self.1];
        let v = x + y * 0.5;
        self.0[self.1] = v;
        self.1 = (self.1 + 1) % self.0.len();
        y - v * 0.5
    }
}
struct Room {
    comb: [Vec<Comb>; 2],
    blur: [Vec<Blur>; 2],
    /// Il primo rimbalzo, sulle strutture attorno.
    slap: Vec<f32>,
    i: usize,
}
impl Room {
    fn new() -> Room {
        let comb = |off: usize| [2411, 2689, 2917, 3253, 3559, 3821].map(|n| Comb::new(n + off, 0.79)).into();
        let blur = |off: usize| [607, 479, 241].map(|n| Blur(vec![0.0; n + off], 0)).into();
        Room { comb: [comb(0), comb(37)], blur: [blur(0), blur(29)], slap: vec![0.0; 4096], i: 0 }
    }
    fn run(&mut self, x: f32) -> [f32; 2] {
        let n = self.slap.len();
        self.slap[self.i] = x;
        let near = [self.slap[(self.i + n - 1733) % n], self.slap[(self.i + n - 2309) % n]];
        self.i = (self.i + 1) % n;
        std::array::from_fn(|c| {
            let tail = self.comb[c].iter_mut().map(|f| f.run(x)).sum::<f32>() * 0.16;
            self.blur[c].iter_mut().fold(tail, |y, b| b.run(y)) + near[c] * 0.35
        })
    }
}

pub struct Mixer {
    orders: Receiver<Order>,
    voices: Vec<Voice>,
    /// In attesa del loro momento: fotogrammi che mancano.
    late: Vec<(i64, Play)>,
    hums: Vec<Hum>,
    room: Room,
    /// Quanto sono abbassati gli altri adesso.
    duck: f32,
    /// Guadagno del limitatore, e l'attesa che gli fa vedere i picchi in anticipo.
    limit: f32,
    ahead: Vec<[f32; 2]>,
    i: usize,
    master: f32,
    volume: f32,
    next: Option<f32>,
}

fn sides(gain: f32, pan: f32) -> [f32; 2] {
    let a = (pan.clamp(-1.0, 1.0) * 0.82 + 1.0) * std::f32::consts::FRAC_PI_4;
    [a.cos() * gain * 1.2, a.sin() * gain * 1.2]
}
/// Il valore di un suono tra un campione e l'altro.
fn read(c: &[f32], pos: f64) -> f32 {
    let i = pos as usize;
    let f = (pos - i as f64) as f32;
    let a = c.get(i).copied().unwrap_or(0.0);
    a + (c.get(i + 1).copied().unwrap_or(a) - a) * f
}

impl Mixer {
    pub fn new(orders: Receiver<Order>) -> Mixer {
        Mixer {
            orders,
            voices: Vec::with_capacity(MOST),
            late: vec![],
            hums: vec![],
            room: Room::new(),
            duck: 0.0,
            limit: 1.0,
            ahead: vec![[0.0; 2]; 144],
            i: 0,
            master: 1.0,
            volume: 1.0,
            next: None,
        }
    }
    fn start(&mut self, p: Play) {
        if self.voices.len() >= MOST {
            let weak = self.voices.iter().enumerate().min_by(|a, b| a.1.loud.total_cmp(&b.1.loud));
            let Some((k, v)) = weak else { return };
            if v.loud > p.gain {
                return;
            }
            self.voices.swap_remove(k);
        }
        self.duck = self.duck.max((p.weight * p.gain.min(1.0)).min(0.85));
        self.voices.push(Voice {
            pos: 0.0,
            speed: p.speed,
            gain: sides(p.gain, p.pan),
            k: 1.0 - (-std::f32::consts::TAU * p.cut / RATE).exp(),
            low: [0.0; 2],
            wet: p.wet,
            weight: p.weight,
            loud: p.gain,
            clip: p.clip,
        });
    }
    fn listen(&mut self) {
        while let Ok(o) = self.orders.try_recv() {
            match o {
                Order::Play(p) if p.wait > 0.0 => self.late.push(((p.wait * RATE) as i64, p)),
                Order::Play(p) => self.start(p),
                Order::Hold { key, clip, gain, pan, speed } => {
                    let want = sides(gain, pan);
                    if let Some(h) = self.hums.iter_mut().find(|h| h.key == key) {
                        (h.want, h.speed) = (want, speed);
                    } else if gain > 0.0 {
                        self.hums.push(Hum { key, clip, pos: 0.0, speed, now: [0.0; 2], want });
                    }
                }
                Order::Master(v) => self.master = v,
                Order::Hush => {
                    self.late.clear();
                    self.voices.retain(|v| v.weight > 0.3 && v.pos < 4800.0);
                    self.hums.iter_mut().for_each(|h| h.want = [0.0; 2]);
                }
            }
        }
        for k in (0..self.late.len()).rev() {
            self.late[k].0 -= BLOCK;
            if self.late[k].0 <= 0 {
                let p = self.late.swap_remove(k).1;
                self.start(p);
            }
        }
        self.voices.retain(|v| (v.pos as usize) < v.clip.len());
        self.hums.retain(|h| h.want != [0.0; 2] || h.now.iter().any(|g| *g > 1e-4));
        // il volume scivola, così non gratta
        self.volume += (self.master - self.volume) * 0.1;
    }
    pub fn frame(&mut self) -> [f32; 2] {
        if self.i as i64 % BLOCK == 0 {
            self.listen();
        }
        let (mut out, mut send) = ([0.0f32; 2], 0.0f32);
        let hold = 1.0 - self.duck;
        // risale in un quarto di secondo
        self.duck *= 1.0 - 1.0 / (0.16 * RATE);
        for v in &mut self.voices {
            let x = read(&v.clip, v.pos);
            v.pos += v.speed as f64;
            v.low[0] += (x - v.low[0]) * v.k;
            v.low[1] += (v.low[0] - v.low[1]) * v.k;
            let x = v.low[1] * (hold + (1.0 - hold) * (v.weight * 1.6).min(1.0));
            out[0] += x * v.gain[0];
            out[1] += x * v.gain[1];
            send += x * v.wet * v.loud;
        }
        for h in &mut self.hums {
            let x = read(&h.clip, h.pos) * hold;
            h.pos += h.speed as f64;
            if h.pos >= h.clip.len() as f64 - 1.0 {
                h.pos -= h.clip.len() as f64 - 1.0;
            }
            for c in 0..2 {
                h.now[c] += (h.want[c] - h.now[c]) * 0.0004;
                out[c] += x * h.now[c];
            }
        }
        let far = self.room.run(send);
        let n = self.ahead.len();
        let new: [f32; 2] = std::array::from_fn(|c| (out[c] + far[c]) * self.volume);
        let slot = self.i % n;
        let old = std::mem::replace(&mut self.ahead[slot], new);
        self.i = (self.i + 1) % (n * BLOCK as usize);
        // il limitatore vede il picco tre millesimi prima che esca
        let top = new[0].abs().max(new[1].abs());
        let want = if top > 0.86 { 0.86 / top } else { 1.0 };
        self.limit += (want - self.limit) * if want < self.limit { 0.045 } else { 0.00014 };
        old.map(|x| {
            let y = x * self.limit;
            if y.abs() > 0.8 { y.signum() * (0.8 + 0.19 * ((y.abs() - 0.8) / 0.19).tanh()) } else { y }
        })
    }
}
/// Ogni quanti fotogrammi si leggono gli ordini.
const BLOCK: i64 = 64;

impl Iterator for Mixer {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        if let Some(r) = self.next.take() {
            return Some(r);
        }
        let [l, r] = self.frame();
        self.next = Some(r);
        Some(l)
    }
}
