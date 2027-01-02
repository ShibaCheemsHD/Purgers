//! Lo scatto: un colpo d'ala che porta lontano, travolge chi sta in mezzo e si può ripetere finché c'è fiato.
//!
//! Di lato e indietro va coi tasti di movimento; andando avanti o da fermi va dove si guarda, anche in alto o in basso (deciso da
//! Marco, 2/1). Tra la fine di uno e l'inizio del prossimo passa mezzo secondo. Alla partenza la ventata scansa chi è addosso; lungo la
//! strada chi è piccolo o medio vola via, il rigattiere arretra. Non ferisce: apre un varco, non sostituisce le armi.
//!
//! Chi scatta all'ultimo, con un attacco già partito, si riprende parte del fiato (`BACK`).
use super::arms::WING;
use super::flayed::flat;
use super::*;

/// Secondi di spinta, e velocità all'inizio e alla fine, in metri al secondo.
pub const DRIVE: f32 = 0.30;
const SPEED: (f32, f32) = (28.0, 20.0);
/// Con quanto slancio si esce dalla spinta.
const EXIT: f32 = 9.0;
/// Quanto si va piano dritti in alto, rispetto al piano. La direzione resta quella dello sguardo.
const LIFT: f32 = 0.62;
/// Secondi di attesa dalla fine di uno scatto al prossimo (Marco, 30/12: almeno mezzo secondo).
pub const PAUSE: f32 = 0.50;
/// Secondi tra un colpo d'ala e il prossimo, e per quanto vale un tasto premuto in anticipo.
pub const FLAP: f32 = DRIVE + PAUSE;
const EARLY: f32 = 0.22;
/// Per tanti secondi dall'inizio i colpi non lo prendono.
const VEIL: f32 = 0.18;
/// Schivata all'ultimo: quanto fiato torna, e ogni quanto può succedere.
const BACK: f32 = 0.12;
const AGAIN: f32 = 2.5;
/// Fin dove arriva la ventata alla partenza, e quanto scansa.
const GUST: (f32, f32) = (2.1, 7.0);
/// Quanto è largo chi scatta, e come lancia chi trova davanti: avanti e in alto.
const WIDE: f32 = 1.25;
const FLING: (f32, f32) = (8.5, 4.2);

/// Uno scatto in corso.
#[derive(Clone, Debug)]
pub struct Rush {
    pub t: f32,
    pub way: Vec3,
    /// Chi è già stato travolto.
    hit: Vec<u32>,
}
impl Rush {
    fn new(way: Vec3) -> Rush {
        Rush { t: 0.0, way, hit: vec![] }
    }
    /// La velocità adesso.
    pub(super) fn vel(&self) -> Vec3 {
        let k = (self.t / DRIVE).clamp(0.0, 1.0);
        self.way * (1.0 - (1.0 - LIFT) * self.way.y.max(0.0)) * (SPEED.0 + (SPEED.1 - SPEED.0) * k)
    }
    /// Quella che resta a spinta finita: un filo di slancio in alto, così si plana invece di frenare.
    pub(super) fn exit(&self) -> Vec3 {
        let v = self.way * EXIT;
        // chi si è tuffato in basso non rimbalza in su
        vec3(v.x, if self.way.y < -0.1 { v.y } else { (v.y * 0.75).max(2.0) }, v.z)
    }
}
impl Player {
    /// Appena partito: niente lo tocca.
    pub(super) fn veiled(&self) -> bool {
        self.rush.is_some() && self.kit.since_wing < VEIL
    }
}

impl World {
    /// Il tasto dello scatto.
    pub(super) fn flap(&mut self, i: usize, inp: &Input, out: &mut Out) {
        let k = &mut self.players[i].kit;
        k.breathe();
        k.since_wing += DT;
        k.early = if inp.dash { EARLY } else { k.early - DT };
        if k.early <= 0.0 || k.since_wing < FLAP {
            return;
        }
        k.early = 0.0;
        if k.breath < WING {
            return;
        }
        // lo scatto tronca il colpo di lama: non si resta mai legati a un movimento
        k.toil(WING);
        (k.since_wing, k.swing, k.slam) = (0.0, None, None);
        let look = bevy::math::Quat::from_euler(bevy::math::EulerRot::YXZ, inp.yaw, inp.pitch, 0.0) * Vec3::NEG_Z;
        let ahead = vec3(-inp.yaw.sin(), 0.0, -inp.yaw.cos());
        let side = vec3(inp.yaw.cos(), 0.0, -inp.yaw.sin());
        // avanti si segue lo sguardo, di lato e indietro si resta in piano
        let keys = side * inp.mv.x + if inp.mv.y > 0.0 { look } else { ahead } * inp.mv.y;
        let way = keys.try_normalize().unwrap_or(look);
        // da terra, guardando in basso, si va in piano: mirare ai piedi di qualcuno non deve piantarci nel terreno
        let way = if self.players[i].grounded && way.y < 0.0 { flat(way).normalize_or(ahead) } else { way };
        let clean = self.slipped(i);
        let p = &mut self.players[i];
        p.rush = Some(Rush::new(way));
        (p.grounded, p.air) = (false, 1.0);
        if clean {
            p.kit.gift(BACK);
            p.kit.since_clean = 0.0;
        }
        if p.mire > 0.0 {
            // il colpo d'ala se lo strappa di dosso
            let cells = (0..14).map(|k| (p.pos + vec3((k as f32 * 2.4).cos() * 0.35, 0.05 + 0.05 * k as f32, (k as f32 * 2.4).sin() * 0.35), voxel::mat::PHLEGM)).collect();
            out.ev.push(Ev::Voxels { cells, size: 0.035, dir: Vec3::Y, force: 3.0 });
            p.mire = 0.0;
        }
        let at = p.pos;
        out.ev.push(Ev::Wing(at));
        out.ev.push(Ev::Dash { at, way, clean });
        out.ev.push(Ev::Sound(Snd::Whoosh, at + Vec3::Y, 1.6));
        self.scatter(i, way, out);
    }

    /// Qualcuno lo stava per colpire proprio adesso?
    fn slipped(&self, i: usize) -> bool {
        let p = &self.players[i];
        p.kit.since_clean > AGAIN && self.pack.iter().any(|f| f.alive && f.striking(f.pos.distance(p.pos)))
    }

    /// La ventata alla partenza: chi è addosso si scansa e perde l'attacco.
    fn scatter(&mut self, i: usize, way: Vec3, out: &mut Out) {
        let at = self.players[i].pos;
        for f in self.pack.iter_mut().filter(|f| f.alive) {
            let d = flat(f.center() - at);
            let l = d.length();
            if l < GUST.0 && (f.pos.y - at.y).abs() < 1.8 {
                // chi sta sulla strada va di lato: è lì che serve il varco
                let v = (d.normalize_or(-way) + flat(way) * 0.25).normalize_or(d) * GUST.1 * (1.0 - 0.35 * l / GUST.0);
                f.swat(f.center() + Vec3::Y * 0.2, v, out);
            }
        }
        for f in self.fleas.iter_mut().filter(|f| f.alive && !f.held()) {
            let d = flat(f.center() - at);
            if d.length() < GUST.0 && (f.pos.y - at.y).abs() < 1.8 {
                f.toss(d.normalize_or(-way) * GUST.1 + Vec3::Y * 2.5, &mut self.rng);
            }
        }
    }

    /// Un passo dello scatto, dopo che chi gioca si è mosso: travolge chi trova da dov'era a dove va.
    pub(super) fn barge(&mut self, i: usize, out: &mut Out) {
        let p = &mut self.players[i];
        let Some(mut r) = p.rush.take() else { return };
        let (from, to) = (p.prev, p.pos + r.way * 0.5);
        let near = |c: Vec3, wide: f32| {
            let s = to - from;
            let k = ((c - from).dot(s) / s.length_squared().max(1e-4)).clamp(0.0, 1.0);
            let q = from + s * k;
            (flat(c - q).length() < wide && (-0.6..2.2).contains(&(c.y - q.y))).then(|| flat(c - q))
        };
        // avanti e un po' di lato, dalla parte dove già stava: dietro resta un corridoio
        let ahead = flat(r.way);
        let fling = |d: Vec3| (ahead + d.normalize_or(ahead) * 0.7).normalize_or(d) * FLING.0 + Vec3::Y * FLING.1;
        let (rng, mut struck) = (&mut self.rng, None);
        for f in self.pack.iter_mut().filter(|f| f.alive) {
            if let Some(d) = near(f.center(), WIDE).filter(|_| !r.hit.contains(&f.id)) {
                r.hit.push(f.id);
                f.toss(fling(d) * (0.85 + 0.25 * rng.f()), rng, out);
                struck = Some(f.center());
            }
        }
        for f in self.fleas.iter_mut().filter(|f| f.alive && !f.held()) {
            if let Some(d) = near(f.center(), WIDE).filter(|_| !r.hit.contains(&f.id)) {
                r.hit.push(f.id);
                f.toss(fling(d) * (0.9 + 0.3 * rng.f()), rng);
                struck = Some(f.center());
            }
        }
        for (k, h) in self.hoard.iter_mut().enumerate() {
            let id = u32::MAX - k as u32;
            if !r.hit.contains(&id) && near(h.center(), WIDE + 0.6).is_some() {
                r.hit.push(id);
                h.shove(ahead * 4.0);
                struck = Some(h.center());
            }
        }
        if let Some(at) = struck {
            out.ev.push(Ev::Shove { at, dir: ahead.normalize_or(Vec3::Y) });
        }
        r.t += DT;
        let p = &mut self.players[i];
        if p.grounded && r.way.y < 0.0 {
            // un tuffo che tocca terra prosegue rasente
            r.way = ahead.normalize_or_zero();
            if ahead.length() < 0.3 {
                r.t = DRIVE;
            }
        }
        if r.t < DRIVE && p.leap.is_none() && p.fly.is_none() && !p.drop {
            p.rush = Some(r);
        } else if p.leap.is_none() && p.fly.is_none() {
            p.vel = r.exit();
        }
    }
}
