//! I miracoli trasformati: chi chiude il nido dorato può trasformarne uno dei suoi, scelto alla stazione fra tre.
//!
//! Un dono vale per il miracolo, non per il posto nell'aureola, e resta fino alla fine dell'operazione. Che cosa cambia
//! sta accanto a ogni miracolo; qui ci sono la scelta, e ciò che serve a più d'uno: lo scoppio e i massi scagliati.
use super::deck::{CARDS, SEATS, Wonder};
use super::flayed::flat;
use super::mind::Mind;
use super::miracle::{GRACE, Halo};
use super::voxel::{Grid, hash3, mat};
use super::{Body, DT, Ev, Input, Mode, Out, Rng, Shot, Snd, Way, World};
use bevy::math::{Quat, Vec3, vec3};
use rapier3d::prelude::Pose;
use std::collections::BTreeMap;
use std::sync::OnceLock;

/// Quanti se ne offrono, e da quanto vicino alla stazione si sceglie.
pub const OFFER: usize = 3;
pub const REACH: f32 = 3.4;
/// Quanto sono nutriti quelli del nido dorato, e chi fa la guardia.
pub const FED: f32 = 0.9;
const GUARDS: usize = 2;
/// I trasformati approvati da Marco: il nido dorato offre solo questi, e il campo prova mostra solo questi. Gli altri sono
/// pronti e si vedono con `--oro`; quando ne approva uno basta aggiungerlo qui.
pub const APPROVED: [Wonder; 4] = [Wonder::Hand, Wonder::Pillar, Wonder::Ray, Wonder::Dive];
const FIST: Shot = Shot { way: Way::Burst, radius: 0.6, wide: 1.2, power: 12.0, force: 11.0, pierce: 4.0, crack: 1.8, heat: 0.3 };

/// I miracoli trasformati di chi gioca, e la scelta che lo aspetta alla stazione.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Gifts {
    /// Un bit per miracolo.
    bits: u32,
    /// I tre fra cui scegliere, se ce n'è una in attesa.
    pub offer: Option<[Option<Wonder>; OFFER]>,
}
impl Gifts {
    pub fn all() -> Gifts {
        Gifts { bits: (1 << CARDS.len()) - 1, offer: None }
    }
    /// Solo quelli approvati.
    pub fn approved() -> Gifts {
        let mut g = Gifts::default();
        APPROVED.into_iter().for_each(|w| g.give(w));
        g
    }
    pub fn has(&self, w: Wonder) -> bool {
        self.bits & 1 << w as u32 != 0
    }
    pub fn give(&mut self, w: Wonder) {
        self.bits |= 1 << w as u32;
    }
    pub fn save(&self) -> String {
        let keys = |f: &dyn Fn(Wonder) -> bool| CARDS.iter().filter(|c| f(c.wonder)).map(|c| c.key()).collect::<Vec<_>>().join(" ");
        let offer = self.offer.unwrap_or_default();
        format!("{} | {}", keys(&|w| self.has(w)), keys(&|w| offer.contains(&Some(w))))
    }
    pub fn load(s: &str) -> Gifts {
        let (have, offer) = s.split_once('|').unwrap_or((s, ""));
        let list = |s: &str| s.split_whitespace().filter_map(|k| CARDS.iter().find(|c| c.key() == k)).map(|c| c.wonder).collect::<Vec<_>>();
        let mut g = Gifts::default();
        list(have).into_iter().for_each(|w| g.give(w));
        let some = list(offer);
        if !some.is_empty() {
            g.offer = Some(std::array::from_fn(|k| some.get(k).copied()));
        }
        g
    }
}
impl Halo {
    /// Questo miracolo è trasformato?
    pub fn blest(&self, w: Wonder) -> bool {
        self.gifts.has(w)
    }
}

/// Un masso scagliato: vola ad arco fino a un punto, e lì scoppia.
pub struct Shell {
    from: Vec3,
    to: Vec3,
    /// Parte da sotto zero: finché aspetta non si vede.
    pub t: f32,
    dur: f32,
    high: f32,
    r: f32,
    dmg: f32,
    /// Chi insegue, se è ancora vivo.
    prey: Option<u32>,
    pub hot: bool,
    /// Un pezzo della Valanga: cade di peso e resta lì, non scoppia. Com'era girato quando è partito.
    stone: Option<Quat>,
    pub body: Body,
}
impl Shell {
    pub fn flying(&self) -> bool {
        self.t > 0.0
    }
}
/// Un masso di terra e pietra, e una scheggia di stella ancora accesa.
pub fn grids() -> &'static [Grid; 2] {
    static ALL: OnceLock<[Grid; 2]> = OnceLock::new();
    ALL.get_or_init(|| {
        [(mat::ROCK, 0.62f32), (mat::SCORCH, 0.50)].map(|(m, half)| {
            Grid::sculpt(Vec3::splat(-half * 1.25), Vec3::splat(half * 1.25), 0.07, |p| {
                // un masso spaccato: piani storti, non una palla
                let mut d = -9.0f32;
                for k in 0..11 {
                    let h = |s| hash3(bevy::math::IVec3::new(k, m as i32, 3), s) * 2.0 - 1.0;
                    let n = vec3(h(1), h(2), h(3)).normalize_or(Vec3::Y);
                    d = d.max(p.dot(n) - half * (0.80 + 0.18 * h(4)));
                }
                let d = d.max(p.length() - half * 1.1);
                let vein = ((p.x * 7.0 + p.y * 4.0).sin() * (p.z * 8.0 - p.x * 3.0).sin()).abs() < 0.16;
                let m = if m == mat::SCORCH && vein { mat::FIRE } else { m };
                (if d < 0.0 { m } else { 0 }, d)
            })
            .stamp()
        })
    })
}

impl World {
    // ------------------------------------------------------------------ la scelta

    /// Il nido dorato è chiuso: a ognuno tre dei propri miracoli fra cui scegliere, alla stazione.
    pub(super) fn bestow(&mut self, seed: u32, out: &mut Out) {
        for i in 0..self.players.len() {
            let h = &mut self.players[i].halo;
            let mut left: Vec<Wonder> = h.deck.0.into_iter().filter(|w| APPROVED.contains(w) && !h.gifts.has(*w)).collect();
            if left.is_empty() {
                // non ce n'è (più) da trasformare: almeno li riha subito
                (h.grace, h.wait) = (GRACE, [0.0; SEATS]);
                out.ev.push(Ev::Label("None of your miracles has anything left to transform: they are all ready again".into()));
                continue;
            }
            let mut r = Rng::new(seed as u64 * 7 + 401 + i as u64);
            (0..4).for_each(|_| _ = r.f());
            while left.len() > OFFER {
                left.remove((r.f() * left.len() as f32) as usize % left.len());
            }
            h.gifts.offer = Some(std::array::from_fn(|k| left.get(k).copied()));
            out.ev.push(Ev::Label("The light is yours: call a station and transform one of your miracles".into()));
            out.ev.push(Ev::Supplied(self.players[i].pos));
        }
        // ci si arriva con la ricompensa in tasca: la stazione non si fa aspettare
        self.station.wait = self.station.wait.min(8.0);
    }
    /// Chi gioca ha una scelta da fare ed è davanti a una stazione, anche già svuotata.
    pub fn choosing(&self, i: usize) -> Option<[Option<Wonder>; OFFER]> {
        let p = &self.players[i];
        let near = || self.boxes.iter().any(|b| b.station && b.at.distance(p.pos) < REACH);
        p.halo.gifts.offer.filter(|_| p.hp > 0.0 && p.halo.open.is_none() && near())
    }
    /// Alla stazione i tasti 1-3 scelgono. Vero se ha scelto.
    pub(super) fn choose(&mut self, i: usize, inp: &Input, out: &mut Out) -> bool {
        let Some(offer) = self.choosing(i).filter(|_| inp.digit > 0) else { return false };
        let Some(w) = offer.get(inp.digit as usize - 1).copied().flatten() else { return false };
        let p = &mut self.players[i];
        p.halo.gifts.give(w);
        p.halo.gifts.offer = None;
        // si prova subito
        if let Some(k) = p.halo.deck.seat(w) {
            p.halo.wait[k] = 0.0;
        }
        p.halo.grace = GRACE;
        let at = p.pos;
        out.ev.push(Ev::Label(format!("{}, transformed: {}", w.card().name, w.card().plus)));
        out.ev.push(Ev::Ascend(at, None));
        out.ev.push(Ev::Sound(Snd::Bell, at, 1.0));
        true
    }

    // ------------------------------------------------------------------ il nido dorato

    /// Si sveglia: le guardie escono ad accogliere chi arriva.
    pub(super) fn guard(&mut self, i: usize, out: &mut Out) {
        let n = &self.nests[i];
        let me = self.players[self.nearest(n.at)].pos;
        let d = flat(me - n.at).normalize_or(Vec3::Z);
        let (at, side) = (n.at + d * (n.reach * 0.35), d.cross(Vec3::Y));
        let yaw = (-d.x).atan2(-d.z);
        for k in 0..GUARDS {
            let s = k as f32 - (GUARDS as f32 - 1.0) * 0.5;
            self.spawn_hoarder(at + side * s * 7.0, yaw, Mode::Fight);
        }
        self.gather_at(at, 6, 2, Mind::awake());
        out.ev.push(Ev::Sound(Snd::Roar, at, 1.4));
    }

    // ------------------------------------------------------------------ usati da più miracoli

    /// Uno scoppio sacro: chi l'ha chiamato e i suoi non si fanno niente.
    pub(super) fn boom(&mut self, at: Vec3, r: f32, dmg: f32, out: &mut Out) {
        out.ev.push(Ev::Organ(super::organ::Sign::Burst { at, k: r / super::organ::R }));
        out.ev.push(Ev::Sound(Snd::Boom, at, 1.2));
        self.reap(
            &mut BTreeMap::new(),
            14,
            |f| {
                let d = f.at - at;
                let l = (d.length() - f.r).max(0.0);
                let k = 1.0 - l / r;
                let v = flat(d).normalize_or(Vec3::X) * (3.0 + 7.0 * k) + Vec3::Y * (3.0 + 4.0 * k);
                (l < r).then(|| (if l < r * 0.55 { dmg } else { dmg * k * 0.9 }, v))
            },
            out,
        );
        for w in self.props.touched(at, FIST.crack) {
            let d = self.props[w].body.pose.translation - at;
            self.hit_prop(w, at, flat(d).normalize_or(Vec3::NEG_Y), &FIST, out);
        }
        self.maul_throats(at, r * 0.6, &FIST, 4, out);
        self.blast_portals(at, r * 0.6, &FIST, out);
        self.scour(at, r * 0.8, Vec3::Y, 6.0, |_| 1.8, out);
        self.gust(at, 0.5, r + 1.0, (6.0, 4.0));
    }
    /// Scaglia un masso da `from` su `prey`, o sul punto `to`, fra `wait` secondi.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn hurl(&mut self, from: Vec3, to: Vec3, prey: Option<u32>, hot: bool, wait: f32, r: f32, dmg: f32) {
        self.ids += 1;
        let body = Body::new(self.ids, grids()[hot as usize].clone(), Pose::from_translation(from));
        let far = flat(to - from).length();
        let (dur, high) = (0.45 + far / 42.0, 2.0 + far * 0.22);
        self.hurled.push(Shell { from, to, t: -wait, dur, high, r, dmg, prey, hot, stone: None, body });
    }
    /// Lancia un pezzo vero, staccato da qualcosa che stava in `pose`.
    pub(super) fn heave(&mut self, mut piece: Grid, mut pose: Pose, to: Vec3, prey: Option<u32>) {
        super::pivot(&mut piece, &mut pose);
        let r = (piece.count as f32 * piece.size.powi(3) * 0.24).cbrt();
        let far = flat(to - pose.translation).length();
        self.ids += 1;
        let (from, turn) = (pose.translation, pose.rotation);
        let body = Body::new(self.ids, piece, pose);
        self.hurled.push(Shell { from, to, t: 0.0, dur: 0.75 + far / 34.0, high: 3.0 + far * 0.22, r, dmg: 2.2, prey, hot: false, stone: Some(turn), body });
    }
    /// Un pezzo grosso che ricade: chi c'è sotto è schiacciato, e il pezzo rotola ancora un poco.
    fn plop(&mut self, mut s: Shell, at: Vec3, out: &mut Out) {
        out.ev.push(Ev::Ball(super::avalanche::Sign::Stone { at, r: s.r }));
        let wide = s.r + 1.6;
        self.reap(
            &mut BTreeMap::new(),
            6,
            |f| {
                let d = f.at - at;
                (d.length() < wide + f.r).then(|| (s.dmg, flat(d).normalize_or(Vec3::X) * 5.0 + Vec3::Y * 3.5))
            },
            out,
        );
        for w in self.props.touched(at, FIST.crack) {
            let d = self.props[w].body.pose.translation - at;
            self.hit_prop(w, at, flat(d).normalize_or(Vec3::NEG_Y), &FIST, out);
        }
        self.maul_throats(at, wide, &FIST, 2, out);
        self.blast_portals(at, wide, &FIST, out);
        self.scour(at, wide, Vec3::Y, 5.0, |_| 1.6, out);
        super::avalanche::cool(&mut s.body.grid);
        let go = flat(s.to - s.from).normalize_or(Vec3::X);
        let pose = Pose::from_parts(self.soil.on(at).with_y(at.y.max(self.soil.at(at) + s.r * 0.7)), s.body.pose.rotation);
        self.spawn_chunk(s.body.grid, pose, go * 4.5 + Vec3::Y * 2.5, Vec3::Y.cross(go) * 5.0, 0);
    }
    pub(super) fn run_shells(&mut self, out: &mut Out) {
        for mut s in std::mem::take(&mut self.hurled) {
            let was = s.t;
            s.t += DT;
            if s.t <= 0.0 {
                self.hurled.push(s);
                continue;
            }
            if was <= 0.0 {
                out.ev.push(Ev::Sound(Snd::Whoosh, s.from, 1.2));
            }
            // chi cammina lo ritrova dove arriva, non dov'era
            if let Some(f) = s.prey.and_then(|id| self.foe(id)) {
                s.to = f.at;
            }
            let u = (s.t / s.dur).min(1.0);
            let at = s.from.lerp(s.to, u) + Vec3::Y * s.high * 4.0 * u * (1.0 - u);
            let spin = vec3(5.0, 2.0, 3.0) * s.t * if s.stone.is_some() { 0.9 } else { 1.6 };
            let turn = Quat::from_scaled_axis(spin) * s.stone.unwrap_or(Quat::IDENTITY);
            s.body.prev = if was <= 0.0 { Pose::from_parts(at, turn) } else { s.body.pose };
            s.body.pose = Pose::from_parts(at, turn);
            if u < 1.0 {
                self.hurled.push(s);
                continue;
            }
            if s.stone.is_some() {
                self.plop(s, at, out);
            } else {
                self.boom(at, s.r, s.dmg, out);
            }
        }
    }
    /// I bersagli di una raffica di `n` massi partita da `at`: ognuno un nemico diverso, dal più vicino, fra `near` e
    /// `far` metri; finiti i nemici, punti tutt'attorno.
    pub(super) fn targets(&self, at: Vec3, (near, far): (f32, f32), n: usize) -> Vec<(Vec3, Option<u32>)> {
        let mut foes: Vec<_> = self.foes().into_iter().map(|f| (flat(f.at - at).length(), f)).filter(|f| (near..far).contains(&f.0)).collect();
        foes.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut all: Vec<(Vec3, Option<u32>)> = vec![];
        for (_, f) in foes {
            // non due massi sullo stesso mucchio
            if all.len() < n && all.iter().all(|(p, _)| p.distance(f.at) > 3.0) {
                all.push((f.at, Some(f.id)));
            }
        }
        for k in all.len()..n {
            let a = k as f32 * 2.4;
            all.push((self.soil.on(at + vec3(a.cos(), 0.0, a.sin()) * (near + 2.0 + 0.7 * k as f32)), None));
        }
        all
    }
    /// Il punto che sta guardando chi gioca, senza passare dalla telecamera.
    pub(super) fn gaze(&self, i: usize) -> (Vec3, Vec3) {
        let p = &self.players[i];
        let d = Quat::from_rotation_y(p.yaw) * Quat::from_rotation_x(p.pitch) * Vec3::NEG_Z;
        let eye = p.pos + Vec3::Y * 1.62;
        let at = self.sight(i, eye, d).map_or_else(|| self.soil.on(p.pos + flat(d).normalize_or(Vec3::NEG_Z) * 24.0), |s| self.soil.on(s.0));
        (at, d)
    }
}

/// Le forme, pronte prima che servano.
pub(super) fn warm() {
    _ = grids();
}
