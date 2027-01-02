//! Le classi dell'aureola: il terzo posto della dotazione (Marco, 02/01/2027). Ogni classe ha un'utilità sola e si ricarica da
//! sé: niente munizioni, niente Grazia, niente cure.
//!
//! Onda (`Arm::Surge`): fa spazio. Una carica breve, poi un fronte che corre raso terra, solleva il suolo e scaraventa chi
//! trova; i muri lo fermano, le cose leggere no. Cappio (`Arm::Snare`): raduna. L'anello vola dove si guarda, si allarga
//! finché si tiene premuto, e quando si lascia si stringe e trascina tutti in un fascio; più ne ha presi, più li stritola.
use super::flayed::flat;
use super::miracle::{Foe, Who};
use super::rack::Hold;
use super::{Arm, DT, Ev, Input, Out, Shot, Snd, Way, World, voxel};
use bevy::math::{Quat, Vec3, vec3};
use std::collections::BTreeMap;
use std::f32::consts::{PI, TAU};

/// Secondi per riavere l'aureola, dopo un'Onda e dopo un Cappio.
pub const REST: (f32, f32) = (9.0, 12.0);
/// Quanto dura la carica dell'Onda: l'aureola scende alla vita e si stringe.
pub const LOAD: f32 = 0.46;
/// In quanti spicchi si divide il fronte: ognuno si ferma per conto suo contro ciò che trova.
pub const SLICES: usize = 48;
/// A che altezza corre la lama: le ginocchia di uno scorticato.
pub const KNEE: f32 = 0.5;
/// Quanti insieme diventano proiettili: gli altri volano e basta.
const FLYING: usize = 30;

/// Le tre rese dell'Onda fra cui Marco sceglie.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Crest {
    /// La lama: sottile e velocissima, falcia le gambe.
    Blade,
    /// Il tappeto: la terra intera si alza e li butta in aria.
    #[default]
    Carpet,
    /// Il fronte: tutta la forza da una parte sola, più lontano.
    Front,
}
/// Come corre un'onda.
pub struct Swell {
    /// Velocità alla partenza e all'arrivo, e fin dove va.
    pub pace: (f32, f32),
    pub far: f32,
    /// Quanto si alza la terra, e quanto è larga la cresta.
    pub high: f32,
    pub thick: f32,
    /// Con che slancio parte chi viene preso: di lato e in su.
    side: f32,
    up: f32,
    hurt: f32,
    /// Metà dell'apertura, in radianti.
    pub open: f32,
}
impl Crest {
    pub const ALL: [Crest; 3] = [Crest::Blade, Crest::Carpet, Crest::Front];
    pub fn swell(self) -> &'static Swell {
        match self {
            Crest::Blade => &Swell { pace: (27.0, 17.0), far: 13.0, high: 0.38, thick: 1.5, side: 12.0, up: 4.5, hurt: 0.45, open: PI },
            Crest::Carpet => &Swell { pace: (17.0, 10.0), far: 14.0, high: 1.0, thick: 3.0, side: 10.0, up: 8.0, hurt: 0.35, open: PI },
            Crest::Front => &Swell { pace: (23.0, 15.0), far: 24.0, high: 1.45, thick: 3.4, side: 15.0, up: 6.5, hurt: 0.5, open: 0.62 },
        }
    }
}

/// Il Cappio: portata, raggio appena arrivato e del tutto aperto, secondi per aprirsi, quanto si può tenere aperto.
pub const REACH: f32 = 34.0;
pub const WIDE: (f32, f32) = (2.4, 8.5);
const SPREAD: f32 = 0.85;
const PATIENCE: f32 = 3.0;
/// A che velocità vola, e con quale insegue lo sguardo mentre è aperto.
const CAST: f32 = 62.0;
const CHASE: f32 = 11.0;
/// Quanto ci mette a stringersi, e quanto li tiene prima dell'ultimo strappo.
pub const DRAW: f32 = 0.80;
pub const TIE: f32 = 2.2;
/// Lo strappo: quanto fa a uno solo, quanto in più per ogni altro nel fascio, e al massimo.
const WRING: (f32, f32, f32) = (0.28, 0.05, 1.5);
/// Fin dove sopra la terra arriva l'anello.
const TALL: f32 = 5.0;

impl Arm {
    /// Una classe dell'aureola.
    pub fn ring(self) -> bool {
        matches!(self, Arm::Surge | Arm::Snare)
    }
}

/// L'aureola di chi gioca.
#[derive(Clone, Debug)]
pub struct Ring {
    /// Secondi che mancano per riusarla.
    pub wait: f32,
    /// Da quanto si carica l'Onda.
    pub load: Option<f32>,
    /// È via dalla testa: il Cappio è in giro.
    pub away: bool,
    /// Da quanto è partita.
    pub since: f32,
    /// Da quanto si tira la corda del Cappio, che si stringe o tiene il fascio.
    pub tug: f32,
    pub crest: Crest,
    down: bool,
}
impl Default for Ring {
    fn default() -> Ring {
        Ring { wait: 0.0, load: None, away: false, since: 9.0, tug: 0.0, crest: Crest::default(), down: true }
    }
}
impl Ring {
    pub fn ready(&self) -> bool {
        self.wait <= 0.0 && !self.away
    }
    /// Si cambia arma: la carica si perde, il tasto già giù non conta.
    pub(super) fn stow(&mut self) {
        (self.load, self.down) = (None, true);
    }
}

/// Un'onda che corre.
pub struct Wave {
    pub at: Vec3,
    /// Verso dove guarda, in piano.
    pub dir: Vec3,
    pub crest: Crest,
    pub r: f32,
    pub t: f32,
    /// Fin dove è arrivato ogni spicchio che si è fermato; infinito se corre ancora.
    pub stop: [f32; SLICES],
    seen: BTreeMap<u32, u32>,
}
impl Wave {
    /// Il verso di uno spicchio.
    pub fn way(&self, k: usize) -> Vec3 {
        let s = self.crest.swell();
        let a = if s.open >= PI { k as f32 / SLICES as f32 * TAU } else { ((k as f32 + 0.5) / SLICES as f32 * 2.0 - 1.0) * s.open };
        Quat::from_rotation_y(a) * self.dir
    }
    /// Lo spicchio in cui cade `p`, se ce n'è uno.
    pub fn slice(&self, p: Vec3) -> Option<usize> {
        let s = self.crest.swell();
        let d = flat(p - self.at).normalize_or(self.dir);
        let a = self.dir.cross(d).y.atan2(self.dir.dot(d));
        if s.open >= PI {
            return Some((a.rem_euclid(TAU) / TAU * SLICES as f32).round() as usize % SLICES);
        }
        (a.abs() < s.open).then(|| (((a / s.open + 1.0) * 0.5 * SLICES as f32) as usize).min(SLICES - 1))
    }
    /// Quanto è ancora forte, 1..0.
    pub fn force(&self) -> f32 {
        1.0 - (self.r / self.crest.swell().far).min(1.0)
    }
}

/// A che punto è un Cappio.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Knot {
    Fly,
    Open,
    Draw,
    Tie,
}
pub struct Noose {
    pub who: usize,
    pub at: Vec3,
    pub wide: f32,
    pub knot: Knot,
    /// Da quanto è in questa fase.
    pub t: f32,
    from: Vec3,
    goal: Vec3,
    /// Quanto era aperto quando ha cominciato a stringersi.
    pub full: f32,
    pub caught: Vec<u32>,
}
impl Noose {
    /// Quanto è grosso il fascio.
    pub fn bundle(&self) -> f32 {
        0.55 + 0.30 * (self.caught.len() as f32).cbrt()
    }
    /// Il posto del `k`-esimo: un mucchio, non una fila.
    fn seat(&self, k: usize) -> Vec3 {
        let n = self.caught.len().max(1) as f32;
        let u = (k as f32 + 0.5) / n;
        let (r, a) = (self.bundle() * u.cbrt(), k as f32 * 2.399_963);
        let y = 1.0 - 2.0 * (k as f32 * 0.618_034).fract();
        let s = (1.0 - y * y).sqrt();
        vec3(a.cos() * s * r, self.bundle() * 0.9 + y * r * 0.8, a.sin() * s * r)
    }
}

pub enum Omen {
    /// Comincia la carica; l'onda parte.
    Load { player: usize },
    Burst { at: Vec3, dir: Vec3, crest: Crest },
    /// La lama prende qualcuno.
    Reap { at: Vec3, dir: Vec3 },
    /// Uno spicchio si schianta contro un muro.
    Break { at: Vec3, dir: Vec3 },
    /// Il Cappio parte, arriva, comincia a stringere, si chiude, strappa.
    Toss { from: Vec3, to: Vec3 },
    Land { at: Vec3 },
    Draw { at: Vec3, wide: f32 },
    Shut { at: Vec3, n: usize },
    Wring { at: Vec3, wide: f32, n: usize },
}

impl World {
    /// Un passo con l'aureola in mano. Vero sempre: `fire` non deve sparare anche lui.
    pub(super) fn encircle(&mut self, i: usize, inp: &Input, out: &mut Out) -> bool {
        let p = &mut self.players[i];
        let r = &mut p.kit.ring;
        let press = inp.fire && !r.down;
        r.down = inp.fire;
        let mid = p.pos + Vec3::Y;
        if let Some(t) = &mut r.load {
            *t += DT;
            p.since_shot = 0.0;
            if *t >= LOAD && !inp.fire {
                r.load = None;
                (r.wait, r.since) = (REST.0, 0.0);
                let dir = flat(inp.ray_d).normalize_or(Quat::from_rotation_y(p.yaw) * Vec3::NEG_Z);
                let (at, crest) = (p.pos, r.crest);
                self.surge(at, dir, crest, out);
            }
            return true;
        }
        if !press {
            return true;
        }
        if !r.ready() {
            out.ev.push(Ev::Dry);
            out.ev.push(Ev::Sound(Snd::Metal, mid, 0.35));
            return true;
        }
        p.since_shot = 0.0;
        if inp.arm == Arm::Surge {
            r.load = Some(0.0);
            out.ev.push(Ev::Aureole(Omen::Load { player: i }));
            out.ev.push(Ev::Sound(Snd::Whoosh, mid, 0.8));
            return true;
        }
        (r.away, r.since) = (true, 0.0);
        let to = self.lasso(i, inp);
        let from = World::muzzle(&self.players[i]);
        out.ev.push(Ev::Aureole(Omen::Toss { from, to }));
        out.ev.push(Ev::Sound(Snd::Whoosh, mid, 1.3));
        self.yard.nooses.push(Noose { who: i, at: from, wide: 0.5, knot: Knot::Fly, t: 0.0, from, goal: to, full: WIDE.0, caught: vec![] });
        true
    }
    /// Dove si poserebbe il Cappio adesso: a terra, sotto ciò che si guarda.
    fn lasso(&self, i: usize, inp: &Input) -> Vec3 {
        let me = self.players[i].pos;
        let d = inp.ray_d.normalize_or(Vec3::NEG_Z);
        let to = self.sight(i, inp.ray_o, d).map_or(me + flat(d).normalize_or(Vec3::NEG_Z) * REACH, |s| s.0);
        self.soil.on(me + flat(to - me).clamp_length_max(REACH) + Vec3::Y * (to.y - me.y))
    }

    /// Fa partire un'onda da qui.
    pub(super) fn surge(&mut self, at: Vec3, dir: Vec3, crest: Crest, out: &mut Out) {
        out.ev.push(Ev::Aureole(Omen::Burst { at, dir, crest }));
        out.ev.push(Ev::Sound(Snd::Boom, at, 1.0));
        out.ev.push(Ev::Thud(at, 9.0));
        self.yard.waves.push(Wave { at, dir, crest, r: 0.6, t: 0.0, stop: [f32::INFINITY; SLICES], seen: BTreeMap::new() });
    }

    pub(super) fn run_aureole(&mut self, inputs: &[Input], out: &mut Out) {
        for p in &mut self.players {
            let r = &mut p.kit.ring;
            r.since += DT;
            if !r.away && r.load.is_none() {
                r.wait = (r.wait - DT).max(0.0);
            }
        }
        for mut w in std::mem::take(&mut self.yard.waves) {
            if self.run_wave(&mut w, out) {
                self.yard.waves.push(w);
            }
        }
        for mut n in std::mem::take(&mut self.yard.nooses) {
            let input = inputs.get(n.who);
            if self.run_noose(&mut n, input, out) {
                self.yard.nooses.push(n);
            } else if let Some(p) = self.players.get_mut(n.who) {
                (p.kit.ring.away, p.kit.ring.wait) = (false, REST.1);
            }
        }
    }

    // -------------------------------------------------------------------------- l'onda

    fn run_wave(&mut self, w: &mut Wave, out: &mut Out) -> bool {
        let s = w.crest.swell();
        w.t += DT;
        let was = w.r;
        let force = w.force();
        w.r += (s.pace.1 + (s.pace.0 - s.pace.1) * force) * DT;
        if w.r >= s.far {
            return false;
        }
        let ram = Shot { way: Way::Pierce, radius: 0.45, wide: 0.6, power: 6.0, force: 9.0, pierce: 2.6, crack: 1.0, heat: 0.0 };
        // ogni spicchio cammina sul terreno: un muro lo ferma, una staccionata no
        for k in 0..SLICES {
            if w.stop[k].is_finite() {
                continue;
            }
            let d = w.way(k);
            let (a, b) = (self.foot(w.at + d * was), self.foot(w.at + d * w.r));
            let (a, b) = (a + Vec3::Y * KNEE, b + Vec3::Y * KNEE);
            let step = b - a;
            if step.y.abs() > 1.3 {
                w.stop[k] = was;
                continue;
            }
            let (dir, long) = (step.normalize_or(d), step.length() + 0.05);
            let Some((prop, at)) = self.wall(a, dir, long) else { continue };
            // ciò che arriva sopra il petto è un muro e la ferma, anche se si rompe; muretti e staccionate li scavalca
            let tall = self.wall(a + Vec3::Y * 1.1, dir, long + 0.8).is_some();
            self.hit_prop(prop, at, dir, &ram, out);
            if tall {
                w.stop[k] = was;
                out.ev.push(Ev::Aureole(Omen::Break { at, dir }));
            }
        }
        for f in self.foes() {
            let d = flat(f.at - w.at);
            let l = d.length();
            if l - f.r * 0.6 > w.r || w.seen.contains_key(&f.id) {
                continue;
            }
            w.seen.insert(f.id, self.tick);
            let high = f.at.y - self.foot(f.at).y;
            let Some(k) = w.slice(f.at).filter(|k| w.stop[*k] > l - 0.6) else { continue };
            // chi vola alto non la sente
            if high > s.high + 1.0 + f.r {
                continue;
            }
            let dir = d.normalize_or(w.way(k));
            self.mown(f, dir, w, out);
        }
        // l'erba e lo sporco saltano dove passa la cresta
        if self.tick % 3 == 0 {
            let back = w.r - s.pace.0 * DT * 3.0 - 0.3;
            let got = {
                let here = |p: Vec3| {
                    let l = flat(p - w.at).length();
                    let on = l > back && l <= w.r && w.slice(p).is_some_and(|k| w.stop[k] > l);
                    if on { 0.9 } else { 0.0 }
                };
                self.scour(w.at, w.r + 0.5, Vec3::Y, 3.0 + 3.0 * s.high, here, out)
            };
            self.reward(got.shut);
        }
        self.gust(w.at, w.r + 1.0, w.r + 1.0 + s.far * 0.2, (s.side * 3.0, s.up * 0.5));
        true
    }
    /// La terra sotto un punto, senza salire sui tetti.
    fn foot(&self, p: Vec3) -> Vec3 {
        self.soil.on(p)
    }
    /// Il primo pezzo di struttura sul cammino.
    fn wall(&self, o: Vec3, d: Vec3, max: f32) -> Option<(usize, Vec3)> {
        let hit = self.props.along(o, d, max).filter_map(|(i, w)| {
            let h = voxel::raycast_world(&w.body.grid, &w.body.pose, o, d, max)?;
            super::matter::firm(w.body.grid.get(h.cell)).then_some((i, h.t))
        });
        hit.min_by(|a, b| a.1.total_cmp(&b.1)).map(|(i, t)| (i, o + d * t))
    }
    /// Qualcuno è stato preso dalla cresta.
    fn mown(&mut self, f: Foe, dir: Vec3, w: &Wave, out: &mut Out) {
        let s = w.crest.swell();
        let k = 0.6 + 0.4 * w.force();
        self.touch(f.id);
        out.ev.push(Ev::Aureole(Omen::Reap { at: f.at, dir }));
        out.ev.push(Ev::Sound(Snd::Flesh, f.at, 0.7));
        let side = Vec3::Y.cross(dir);
        let v = (dir + side * self.rng.s() * 0.16) * s.side * k + Vec3::Y * s.up * k * (0.8 + 0.4 * self.rng.f());
        // la lama passa alle ginocchia: le gambe restano lì
        if let (Who::Flayed(n), Crest::Blade) = (f.who, w.crest) {
            let low = self.foot(f.at).y + KNEE * 0.8;
            let o = (f.at - dir * 1.5).with_y(low);
            let cut = Shot { way: Way::Cut, radius: 0.22, wide: 0.3, power: 6.0, force: 3.0, pierce: 3.0, crack: 0.6, heat: 0.0 };
            for off in [-0.3, 0.0, 0.3] {
                let o = o + side * off;
                if let Some((t, bit, ..)) = self.pack[n].raycast(o, dir, 3.0) {
                    self.pack[n].damage(bit, o + dir * t, dir, &cut, &mut self.rng, out);
                }
            }
        }
        let who = f.id;
        // le pulci muoiono solo schiantandosi: una folla intera che evapora non mostrerebbe niente
        if !matches!(f.who, Who::Flea(_) | Who::Wheel(_)) {
            self.harm(f, s.hurt, dir, 1.5, out);
        }
        let Some(f) = self.foe(who) else { return };
        let small = match f.who {
            Who::Flayed(n) => self.pack[n].still <= 0.0,
            Who::Flea(n) => !self.fleas[n].held() && self.fleas[n].still <= 0.0,
            _ => false,
        };
        if small && self.yard.thrown.len() < FLYING {
            let at = f.at;
            self.fling(f, v, out);
            self.yard.thrown.push(Hold::new(who, at, v));
        } else {
            self.fling(f, v, out);
        }
    }

    // ------------------------------------------------------------------------ il cappio

    /// Falso quando ha finito, e l'aureola torna.
    fn run_noose(&mut self, n: &mut Noose, inp: Option<&Input>, out: &mut Out) -> bool {
        n.t += DT;
        let alive = self.players.get(n.who).is_some_and(|p| p.hp > 0.0 && p.limp.is_none());
        let held = alive && inp.is_some_and(|i| i.fire && i.arm == Arm::Snare);
        if let Some(p) = self.players.get_mut(n.who) {
            p.kit.ring.tug = match n.knot {
                Knot::Fly | Knot::Open => 0.0,
                Knot::Draw => n.t,
                Knot::Tie => DRAW + n.t,
            };
        }
        match n.knot {
            Knot::Fly => {
                let all = (n.from.distance(n.goal) / CAST).max(0.10);
                let u = (n.t / all).min(1.0);
                n.at = n.from.lerp(n.goal, u) + Vec3::Y * (u * (1.0 - u) * 4.0 * 1.2);
                n.wide = 0.35 + (WIDE.0 - 0.35) * u * u;
                if u >= 1.0 {
                    (n.at, n.knot, n.t) = (n.goal, Knot::Open, 0.0);
                    out.ev.push(Ev::Aureole(Omen::Land { at: n.at }));
                    out.ev.push(Ev::Sound(Snd::Metal, n.at, 1.0));
                }
            }
            Knot::Open => {
                let u = (n.t / SPREAD).min(1.0);
                n.wide = WIDE.0 + (WIDE.1 - WIDE.0) * (1.0 - (1.0 - u) * (1.0 - u));
                if let Some(i) = inp.filter(|_| held) {
                    let d = flat(self.lasso(n.who, i) - n.at).clamp_length_max(CHASE * DT);
                    n.at = self.foot(n.at + d + Vec3::Y * 0.5);
                }
                // un istante per chiudersi c'è sempre: un clic secco prende chi sta al centro
                if !held && n.t > 0.10 || n.t > PATIENCE {
                    (n.full, n.knot, n.t) = (n.wide, Knot::Draw, 0.0);
                    out.ev.push(Ev::Aureole(Omen::Draw { at: n.at, wide: n.wide }));
                    out.ev.push(Ev::Sound(Snd::Whoosh, n.at, 1.5));
                }
            }
            Knot::Draw => {
                let u = (n.t / DRAW).min(1.0);
                // parte con uno strattone e rallenta sul fascio
                let e = 1.0 - (1.0 - u).powf(1.7);
                n.wide = n.full + (n.bundle() + 0.15 - n.full) * e;
                self.rope(n, out);
                let at = n.at;
                let (r, full) = (n.wide, n.full);
                if self.tick % 3 == 0 {
                    let got = self.scour(at, full, Vec3::Y, 2.5, |p| if (flat(p - at).length() - r).abs() < 0.9 { 0.8 } else { 0.0 }, out);
                    self.reward(got.shut);
                }
                for c in 0..self.chunks.len() {
                    let p = self.chunks[c].body.pose.translation;
                    let d = flat(at - p);
                    if d.length() < full && d.length() > r && (p.y - at.y).abs() < 2.0 {
                        self.kick(c, d.normalize_or(Vec3::X) * 8.0 + Vec3::Y * 1.5);
                    }
                }
                if u >= 1.0 {
                    (n.knot, n.t) = (Knot::Tie, 0.0);
                    out.ev.push(Ev::Aureole(Omen::Shut { at, n: n.caught.len() }));
                    out.ev.push(Ev::Sound(Snd::Crack, at, 1.0));
                    out.ev.push(Ev::Thud(at, 4.0 + n.caught.len() as f32 * 0.4));
                }
            }
            Knot::Tie => {
                self.rope(n, out);
                // cede piano mentre stringe: il fascio si fa sempre più piccolo
                n.wide = (n.bundle() + 0.15) * (1.0 - 0.22 * (n.t / TIE).powi(2));
                if n.t >= TIE || n.caught.is_empty() && n.t > 0.3 {
                    self.wring(n, out);
                    return false;
                }
            }
        }
        true
    }
    /// Porta ognuno verso il suo posto nel fascio. Chi pesa resiste; i boss non si legano.
    fn rope(&mut self, n: &mut Noose, out: &mut Out) {
        let tied = n.knot == Knot::Tie;
        let all = self.foes();
        for f in &all {
            let d = flat(f.at - n.at).length();
            let on = (f.at.y - n.at.y).abs() < TALL + f.r;
            // l'anello raccoglie chi tocca da dentro: chi sta vicino al centro non si accorge di niente finché non gli arriva
            let swept = !tied && d > n.wide - f.r - 0.3 && d < n.full + f.r * 0.5;
            if on && swept && !matches!(f.who, Who::Wheel(_) | Who::Soldier(_)) && !n.caught.contains(&f.id) {
                n.caught.push(f.id);
                self.touch(f.id);
                out.ev.push(Ev::Aureole(Omen::Reap { at: f.at, dir: flat(n.at - f.at).normalize_or(Vec3::X) }));
            }
        }
        n.caught.retain(|id| all.iter().any(|f| f.id == *id));
        for f in all {
            let Some(k) = n.caught.iter().position(|id| *id == f.id) else { continue };
            let to = n.at + n.seat(k) - f.at;
            // finché si stringe lo trascina l'anello; poi sta al suo posto, e si dibatte
            let writhe = if tied { vec3((n.t * 17.0 + k as f32).sin(), (n.t * 23.0 + k as f32 * 2.0).sin(), (n.t * 19.0 + k as f32 * 3.0).cos()) * 1.1 } else { Vec3::ZERO };
            let v = (to * if tied { 9.0 } else { 6.0 }).clamp_length_max(if tied { 9.0 } else { 17.0 }) + writhe;
            match f.who {
                Who::Flayed(i) => self.pack[i].lift(v),
                Who::Flea(i) => self.fleas[i].lift(v),
                Who::Hoarder(i) => self.hoard[i].shove(flat(to).clamp_length_max(4.0) * DT * 9.0),
                Who::Otre(i) => {
                    let v = &mut self.otri[i].vel;
                    *v += (to * 5.0 - *v).clamp_length_max(14.0) * (8.0 * DT);
                }
                Who::Kite(i) => {
                    let v = &mut self.kites[i].vel;
                    *v += (to * 3.0 - *v).clamp_length_max(12.0) * (5.0 * DT);
                }
                _ => {}
            }
        }
    }
    /// L'ultimo strappo: più sono, più si stritolano a vicenda.
    fn wring(&mut self, n: &mut Noose, out: &mut Out) {
        let many = n.caught.len();
        let by = (WRING.0 + WRING.1 * many as f32).min(WRING.2);
        let mid = n.at + Vec3::Y * n.bundle() * 0.8;
        for id in std::mem::take(&mut n.caught) {
            let Some(f) = self.foe(id) else { continue };
            let d = (f.at - mid).normalize_or(Vec3::Y);
            self.touch(id);
            let small = matches!(f.who, Who::Flea(_));
            // chi è intero ricade lì, non vola via: il mucchio resta a portata di tutto il resto
            self.harm(f, by, d, if small { 4.0 } else { 2.0 }, out);
        }
        out.ev.push(Ev::Aureole(Omen::Wring { at: n.at, wide: n.wide, n: many }));
        out.ev.push(Ev::Sound(Snd::Boom, n.at, 0.5 + 0.03 * many.min(20) as f32));
    }
}
