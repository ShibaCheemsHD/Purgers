//! Le armi di chi gioca: Caldaia, Punzone, Raschiatoio, e il colpo d'ala.
//!
//! Ognuna ha una regola sola. Caldaia: più spari più la pressione sale, e ricaricare la sfiata in avanti.
//! Punzone: il colpo passa da parte a parte. Raschiatoio: un arco che falcia, o una leva che scardina.
use super::flayed::flat;
use super::{Arm, BURST, DT, Ev, Input, Out, Player, Shot, Snd, Target, World, wrap};
use bevy::math::{Quat, Vec3, vec3};

/// Colpi in un serbatoio di Caldaia e in un tamburo di Punzone.
pub const TANK: u32 = 45;
pub const DRUM: u32 = 8;
/// Colpi di riserva con cui si parte in turno, e oltre i quali non se ne raccolgono altri.
pub const SPARE_TANK: u32 = TANK * 5;
pub const SPARE_DRUM: u32 = DRUM * 3;
/// Secondi per ricaricare.
pub const REFILL: f32 = 2.0;
pub const RELOAD: f32 = 1.7;
/// Secondi per mettere via un'arma e impugnare l'altra.
pub const SWAP: f32 = 0.36;
/// Pressione che ogni colpo aggiunge, e che si perde al secondo dopo un po' che non si spara.
const PUMP: f32 = 0.028;
const LEAK: f32 = 0.22;

pub const PUNCH: Shot = Shot { radius: 0.27, wide: 0.36, power: 4.6, force: 9.0, pierce: 3.0, crack: 0.95, heat: 0.0 };
/// Lama del Raschiatoio, e la leva.
pub const BLADE: Shot = Shot { radius: 0.17, wide: 0.24, power: 2.3, force: 3.6, pierce: 1.5, crack: 0.6, heat: 0.0 };
/// Quanto forte la lama sposta uno scorticato, in metri al secondo: circa un metro e mezzo.
const SHOVE: f32 = 8.5;
pub const PRY: Shot = Shot { radius: 0.34, wide: 0.42, power: 6.0, force: 6.0, pierce: 2.8, crack: 0.8, heat: 0.0 };

/// Raschiata: quanto dura, quando la lama taglia, fin dove arriva, mezzo arco.
pub const SWING: f32 = 0.72;
pub const EDGE: (f32, f32) = (0.18, 0.38);
pub const REACH: f32 = 2.9;
const ARC: f32 = 1.25;
/// Leva: quanto si tiene premuto, quanto dura il colpo, quando arriva.
pub const CHARGE: f32 = 0.45;
pub const LUNGE: f32 = 0.74;
pub const BITE: f32 = 0.20;
/// Secondi perché il colpo d'ala ritorni.
pub const WING: f32 = 4.0;

/// Un colpo di Raschiatoio in corso.
#[derive(Clone, Default)]
pub struct Swing {
    pub heavy: bool,
    pub t: f32,
    /// Da che lato parte: 1 da destra.
    pub side: f32,
    /// Chi ha già preso la lama in questo colpo.
    hit: Vec<u32>,
    /// La leva ha trovato qualcosa.
    pub caught: bool,
}

/// Quanto è carica ogni cosa che ha in mano.
#[derive(Clone)]
pub struct Kit {
    pub tank: u32,
    pub drum: u32,
    /// Colpi di riserva. Con `endless` non calano: nel deposito e nel campo prova.
    pub spare_tank: u32,
    pub spare_drum: u32,
    pub endless: bool,
    /// Secondi che mancano alla fine della ricarica.
    pub reload: f32,
    /// Pressione della Caldaia, 0..1.
    pub press: f32,
    pub swing: Option<Swing>,
    /// Da quanto tiene premuta la leva.
    pub charge: f32,
    side: f32,
    /// Carica del colpo d'ala, 0..1, e secondi dall'ultimo.
    pub wing: f32,
    pub since_wing: f32,
    tap: bool,
    /// Il grilletto a vuoto si è già sentito: aspetta che venga rilasciato.
    dry: bool,
}
impl Default for Kit {
    fn default() -> Kit {
        Kit {
            tank: TANK,
            drum: DRUM,
            spare_tank: SPARE_TANK,
            spare_drum: SPARE_DRUM,
            endless: true,
            reload: 0.0,
            press: 0.0,
            swing: None,
            charge: 0.0,
            side: 1.0,
            wing: 1.0,
            since_wing: 9.0,
            tap: false,
            dry: false,
        }
    }
}

impl Kit {
    /// Colpi di riserva per quest'arma. Il Raschiatoio e le armi da banco non ne usano.
    pub fn spare(&self, arm: Arm) -> u32 {
        match arm {
            _ if self.endless => u32::MAX,
            Arm::Boiler => self.spare_tank,
            Arm::Punch => self.spare_drum,
            _ => u32::MAX,
        }
    }
    /// Raccoglie colpi fin dove ci stanno; dice quanti ne ha presi.
    pub fn stock(&mut self, tank: u32, drum: u32) -> (u32, u32) {
        let (a, b) = (tank.min(SPARE_TANK - self.spare_tank), drum.min(SPARE_DRUM - self.spare_drum));
        (self.spare_tank, self.spare_drum) = (self.spare_tank + a, self.spare_drum + b);
        (a, b)
    }
    /// Riempie dalla scorta: i colpi rimasti nell'arma non vanno persi.
    fn refill(&mut self, arm: Arm) {
        let endless = self.endless;
        let (now, most, spare) = match arm {
            Arm::Boiler => (&mut self.tank, TANK, &mut self.spare_tank),
            _ => (&mut self.drum, DRUM, &mut self.spare_drum),
        };
        let n = if endless { most - *now } else { (most - *now).min(*spare) };
        *now += n;
        if !endless {
            *spare -= n;
        }
    }
    /// Sta ricaricando: chi aspetta il momento lo nota.
    pub fn busy(&self) -> bool {
        self.reload > 0.0
    }
    /// Un colpo in meno, e nella Caldaia la pressione che sale.
    pub(super) fn spend(&mut self, arm: Arm) {
        match arm {
            Arm::Boiler => {
                self.tank -= 1;
                self.press = (self.press + PUMP).min(1.0);
            }
            Arm::Punch => self.drum -= 1,
            _ => {}
        }
    }
}

fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}
/// Il colpo della Caldaia secondo la pressione. In rosso spinge oltre 3: chi muore così scoppia.
pub fn steam(q: f32) -> Shot {
    Shot {
        radius: mix(0.14, 0.18, q),
        wide: mix(0.18, 0.27, q),
        power: mix(2.0, 3.2, q),
        force: mix(1.6, 3.6, q),
        pierce: mix(1.0, 2.0, q),
        crack: mix(0.34, 0.60, q),
        ..BURST
    }
}

impl World {
    /// Colpo d'ala: uno scatto dove si sta andando, o in alto da fermi.
    pub(super) fn flap(p: &mut Player, inp: &Input, dir: Vec3, out: &mut Out) {
        let k = &mut p.kit;
        k.wing = (k.wing + DT / WING).min(1.0);
        k.since_wing += DT;
        if !inp.dash || k.wing < 1.0 {
            return;
        }
        (k.wing, k.since_wing) = (0.0, 0.0);
        if dir.length() > 0.1 {
            let d = dir.normalize();
            p.vel = vec3(d.x * 14.0, 3.0, d.z * 14.0);
        } else {
            p.vel.y = 9.6;
        }
        (p.grounded, p.air) = (false, 1.0);
        out.ev.push(Ev::Wing(p.pos));
        out.ev.push(Ev::Sound(Snd::Whoosh, p.pos + Vec3::Y, 1.6));
    }

    /// Ciò che passa da solo: pressione che cala, ricarica, colpo di lama in corso. Vero se l'arma è occupata.
    pub(super) fn handle(&mut self, i: usize, inp: &Input, out: &mut Out) -> bool {
        let p = &mut self.players[i];
        if inp.arm != p.held {
            // cambiare arma interrompe tutto
            (p.kit.reload, p.kit.swing, p.kit.charge) = (0.0, None, 0.0);
            p.held = inp.arm;
            p.cd = p.cd.max(SWAP);
        }
        let k = &mut p.kit;
        if p.since_shot > 0.7 || inp.arm != Arm::Boiler {
            k.press = (k.press - LEAK * DT).max(0.0);
        }
        if k.reload > 0.0 {
            k.reload -= DT;
            if k.reload <= 0.0 {
                k.refill(inp.arm);
                out.ev.push(Ev::Sound(Snd::Metal, p.pos + Vec3::Y, 0.4));
            }
            return true;
        }
        let spare = k.spare(inp.arm);
        let empty = match inp.arm {
            Arm::Boiler => k.tank == 0,
            Arm::Punch => k.drum == 0,
            _ => false,
        };
        if empty && spare == 0 {
            // a secco: scatta a vuoto. La pressione rimasta si può ancora sfiatare
            if inp.reload && inp.arm == Arm::Boiler && k.press > 0.1 {
                let q = std::mem::take(&mut k.press);
                self.vent(i, q, out);
            } else if inp.fire && !k.dry {
                out.ev.push(Ev::Dry);
                out.ev.push(Ev::Sound(Snd::Metal, p.pos + Vec3::Y, 0.35));
            }
            self.players[i].kit.dry = inp.fire;
            return true;
        }
        match inp.arm {
            Arm::Boiler if k.tank == 0 || inp.reload && (k.tank < TANK && spare > 0 || k.press > 0.1) => {
                let q = std::mem::take(&mut k.press);
                k.reload = REFILL;
                self.vent(i, q, out);
                true
            }
            Arm::Punch if k.drum == 0 || inp.reload && k.drum < DRUM && spare > 0 => {
                k.reload = RELOAD;
                out.ev.push(Ev::Sound(Snd::Wood, p.pos + Vec3::Y, 0.5));
                true
            }
            Arm::Scraper => {
                self.scrape(i, inp, out);
                true
            }
            _ => false,
        }
    }

    /// Lo sfiato: una vampata di vapore a cono. Più pressione c'era, più va lontano e più spinge.
    fn vent(&mut self, i: usize, q: f32, out: &mut Out) {
        let p = &self.players[i];
        let (from, ahead) = (p.pos, Quat::from_rotation_y(p.yaw) * Vec3::NEG_Z);
        let far = 2.8 + 3.0 * q;
        out.ev.push(Ev::Steam { player: i, power: q });
        out.ev.push(Ev::Sound(Snd::Steam, from + Vec3::Y, 0.6 + 0.6 * q));
        // quanto prende chi sta in quel punto: 0 fuori dal cono
        let feel = |c: Vec3| {
            let d = flat(c - from);
            let l = d.length();
            let wide = if l < 1.2 { -0.2 } else { 0.62 };
            if l > far || c.y > from.y + 2.6 || d.normalize_or(ahead).dot(ahead) < wide {
                0.0
            } else {
                1.0 - 0.55 * l / far
            }
        };
        let away = |c: Vec3| flat(c - from).normalize_or(ahead);
        for f in &mut self.fleas {
            let k = feel(f.center());
            if k > 0.0 && q > 0.75 {
                f.die(away(f.pos), 2.0, &mut self.rng, out);
            } else if k > 0.0 && !f.held() {
                f.toss(away(f.pos) * (4.0 + 6.0 * q) * k + Vec3::Y * (2.5 + 2.0 * q), &mut self.rng);
            }
        }
        for f in &mut self.pack {
            let k = feel(f.center());
            if k > 0.0 && q > 0.55 {
                f.toss(away(f.pos) * (3.0 + 5.0 * q) * k + Vec3::Y * (2.0 + 2.2 * q), &mut self.rng, out);
            } else if k > 0.0 {
                f.shove(away(f.pos) * (4.0 + 7.0 * q) * k);
            }
        }
        for h in &mut self.hoard {
            let k = feel(h.center());
            if k > 0.0 {
                h.shove(away(h.pos) * (1.0 + 3.0 * q) * k);
            }
        }
        for c in &self.chunks {
            let b = &mut self.phys.bodies[c.rb];
            let k = feel(b.center_of_mass());
            if k > 0.0 {
                let push = (away(b.center_of_mass()) + Vec3::Y * 0.35) * (3.0 + 5.0 * q) * k;
                b.apply_impulse(push * b.mass().min(120.0), true);
            }
        }
        self.scour(from, far, ahead, 5.0, |c| feel(c) * (0.7 + 0.6 * q), out);
    }

    fn scrape(&mut self, i: usize, inp: &Input, out: &mut Out) {
        let p = &mut self.players[i];
        let chest = p.pos + Vec3::Y * 1.1;
        let k = &mut p.kit;
        k.tap |= inp.fire;
        let Some(s) = &mut k.swing else {
            if inp.heavy {
                k.charge += DT;
                k.tap = false;
            } else if k.charge >= CHARGE {
                k.charge = 0.0;
                k.swing = Some(Swing { heavy: true, side: k.side, ..Default::default() });
                p.since_shot = 0.0;
                out.ev.push(Ev::Sound(Snd::Whoosh, chest, 1.0));
            } else if std::mem::take(&mut k.tap) && p.cd <= 0.0 {
                k.charge = 0.0;
                k.side = -k.side;
                k.swing = Some(Swing { side: k.side, ..Default::default() });
                p.since_shot = 0.0;
                out.ev.push(Ev::Sound(Snd::Whoosh, chest, 1.2));
            } else {
                k.charge = 0.0;
            }
            return;
        };
        let was = s.t;
        s.t += DT;
        let t = s.t;
        if s.heavy {
            if was < BITE && t >= BITE {
                self.pry(i, inp, out);
            }
            if t >= LUNGE {
                self.players[i].kit.swing = None;
            }
            return;
        }
        if t >= SWING {
            k.swing = None;
            return;
        }
        // da che angolo a che angolo è passata la lama in questo istante
        let at = |t: f32| {
            let u = ((t - EDGE.0) / (EDGE.1 - EDGE.0)).clamp(0.0, 1.0);
            s.side * ARC * (1.0 - 2.0 * u)
        };
        let (a, b) = (at(was), at(t));
        if a != b {
            let mut hit = std::mem::take(&mut s.hit);
            self.slice(i, inp, a.min(b), a.max(b), &mut hit, out);
            if let Some(s) = &mut self.players[i].kit.swing {
                s.hit = hit;
            }
        }
    }

    /// Il tratto di arco tra due angoli (positivo a destra) taglia ciò che incontra, una volta per colpo.
    fn slice(&mut self, i: usize, inp: &Input, lo: f32, hi: f32, done: &mut Vec<u32>, out: &mut Out) {
        let p = &self.players[i];
        let (pos, yaw) = (p.pos, p.yaw);
        let o = pos + Vec3::Y * 1.05;
        let dir_of = |a: f32| Quat::from_rotation_y(yaw - a) * Vec3::NEG_Z;
        // chi è addosso viene preso comunque
        let passes = |c: Vec3, r: f32| {
            let d = flat(c - pos);
            let l = d.length();
            let a = wrap(yaw - (-d.x).atan2(-d.z));
            let slack = if l < 0.9 { 0.5 } else { 0.0 };
            l < REACH + r && a >= lo - slack && a <= hi + slack
        };
        // si taglia dove si guarda: in basso le zampe, in alto il corpo
        let high = |l: f32| (pos.y + 1.55 + inp.pitch.tan() * l).clamp(pos.y + 0.12, pos.y + 2.2);
        let across = dir_of((lo + hi) * 0.5 + if lo + hi > 0.0 { 0.0 } else { 0.001 });
        let sweep = across.cross(Vec3::Y) * -p.kit.swing.as_ref().map_or(1.0, |s| s.side);
        let push = (across * 0.7 + sweep * 0.7).normalize();
        // chi viene preso va dalla parte in cui gira la lama
        let fling = (across * 0.35 + sweep * 0.94).normalize();

        for k in 0..self.fleas.len() {
            let f = &mut self.fleas[k];
            if passes(f.center(), 0.2) && f.center().y < pos.y + 2.4 && !done.contains(&f.id) {
                done.push(f.id);
                out.ev.push(Ev::Cut(f.center()));
                f.cleave(fling * 5.5, &mut self.rng, out);
                self.touch(self.fleas[k].id);
            }
        }
        for k in 0..self.pack.len() {
            let f = &self.pack[k];
            let c = f.center();
            if !passes(c, 0.55) || c.y > pos.y + 2.6 || done.contains(&f.id) {
                continue;
            }
            done.push(f.id);
            self.touch(self.pack[k].id);
            let l = flat(c - pos).length();
            let y = high(l).min(c.y + 0.16).max(c.y - 1.2);
            let side = flat(c - pos).normalize_or(across).cross(Vec3::Y);
            self.pack[k].swat(vec3(c.x, y, c.z) - across * 0.4, fling * SHOVE, out);
            let mut any = false;
            for s in [0.0, -0.36, 0.36] {
                let to = vec3(c.x, y, c.z) + side * s;
                let d = (to - o).normalize_or(across);
                let f = &mut self.pack[k];
                if let Some((t, b, _, m)) = f.raycast(o, d, REACH + 0.9) {
                    let at = o + d * t;
                    if !any {
                        out.ev.push(Ev::Sound(super::knock(m, false), at, 1.0));
                        out.ev.push(Ev::Cut(at));
                    }
                    // la botta è una sola: i lati della lama tagliano e basta
                    let edge = if any { Shot { force: 0.6, ..BLADE } } else { BLADE };
                    any = true;
                    f.damage(b, at, fling, &edge, &mut self.rng, out);
                }
            }
        }
        for k in 0..self.hoard.len() {
            let h = &self.hoard[k];
            if !passes(h.center(), 1.0) || done.contains(&(u32::MAX - 5000 - k as u32)) {
                continue;
            }
            done.push(u32::MAX - 5000 - k as u32);
            let to = h.center();
            let side = flat(to - pos).normalize_or(across).cross(Vec3::Y);
            for s in [-0.5, 0.0, 0.5] {
                let to = vec3(to.x, high(flat(to - pos).length()).min(to.y + 0.8).max(to.y - 1.2), to.z) + side * s;
                let d = (to - o).normalize_or(across);
                if let Some((t, b, _, m)) = self.hoard[k].raycast(o, d, REACH + 0.6) {
                    let at = o + d * t;
                    out.ev.push(Ev::Cut(at));
                    out.ev.push(Ev::Sound(super::knock(m, false), at, 0.8));
                    self.hoard[k].damage(b, at, fling, &BLADE, &mut self.rng, out);
                }
            }
        }
        // il resto lo trova un raggio per volta: gole, portali, muri, macerie
        let d = (across * 2.0 + Vec3::Y * (high(2.0) - o.y)).normalize_or(across);
        let (t, target, n, m) = self.raycast(o, d, REACH);
        let key = |t: &Target| match t {
            Target::Giant(k, _) => Some((self.miracles.giants[*k].f.id, 2)),
            Target::Portal(k) => Some((u32::MAX - 400 - *k as u32, 2)),
            Target::Throat(.., id) => Some((*id, 2)),
            Target::Prop(k) => Some((u32::MAX - 1000 - *k as u32, 3)),
            Target::Chunk(k) => Some((self.chunks[*k].body.id, 1)),
            _ => None,
        };
        if let Some((id, _)) = key(&target).filter(|(id, most)| done.iter().filter(|x| *x == id).count() < *most) {
            done.push(id);
            let at = o + d * t;
            out.ev.push(Ev::Cut(at));
            self.land(target, at, (d + push * 0.5).normalize(), n, m, &BLADE, out);
        }
        // la lama passa rasoterra e si porta via lo sporco
        let clean = |c: Vec3| {
            let l = flat(c - pos).length();
            if l < 0.7 || passes(c, 0.0) { 0.85 } else { 0.0 }
        };
        self.scour(pos, REACH, push, 4.0, clean, out);
    }

    /// Il Punzone passa da parte a parte: ciò che sta dietro prende lo stesso colpo, un po' più debole.
    pub(super) fn through(&mut self, first: Target, at: Vec3, dir: Vec3, shot: &Shot, out: &mut Out) {
        let (mut last, mut o, mut left) = (first, at, *shot);
        for _ in 0..3 {
            // quanto è spesso ciò che ha appena bucato
            o += dir
                * match last {
                    Target::Flayed(..) => 1.1,
                    Target::Giant(..) => 2.4,
                    Target::Flea(..) => 0.4,
                    Target::Chunk(_) => 0.5,
                    Target::Prop(_) => 0.35,
                    _ => return,
                };
            left.power *= 0.8;
            left.force *= 0.8;
            let (t, target, n, m) = self.raycast(o, dir, 14.0);
            // dentro lo stesso muro: è troppo spesso, si ferma
            if target == last && t < 0.05 || matches!(target, Target::Nothing) {
                return;
            }
            o += dir * t;
            out.ev.push(Ev::Sparks(o, -dir));
            self.land(target, o, dir, n, m, &left, out);
            last = target;
        }
    }

    /// La leva: pianta la lama e scardina un pezzo intero.
    fn pry(&mut self, i: usize, inp: &Input, out: &mut Out) {
        let eye = self.players[i].pos + Vec3::Y * 1.45;
        let skip = (eye - inp.ray_o).dot(inp.ray_d).max(0.0);
        let far = REACH + 0.5;
        let (t, ..) = self.raycast(inp.ray_o + inp.ray_d * skip, inp.ray_d, far + 1.0);
        let mut d = (inp.ray_o + inp.ray_d * (skip + t) - eye).normalize_or(inp.ray_d);
        let mut got = self.raycast(eye, d, far);
        if matches!(got.1, Target::Nothing | Target::Ground | Target::Prop(_) | Target::Chunk(_)) {
            // aiuta la mano: il nemico più centrato davanti
            let near = self.pack.iter().map(|f| f.center()).chain(self.fleas.iter().map(|f| f.center()));
            let near = near.chain(self.hoard.iter().map(|h| h.center() + Vec3::Y * 0.2));
            let look = flat(inp.ray_d).normalize_or(Vec3::NEG_Z);
            let best = near
                .filter(|c| c.distance(eye) < far + 0.4 && flat(*c - eye).normalize_or(look).dot(look) > 0.75)
                .min_by(|a, b| a.distance(eye).total_cmp(&b.distance(eye)));
            if let Some(c) = best {
                d = (c - eye).normalize_or(d);
                got = self.raycast(eye, d, far + 0.4);
            }
        }
        let (t, target, n, m) = got;
        let at = eye + d * t;
        if matches!(target, Target::Nothing) {
            return;
        }
        if let Some(s) = &mut self.players[i].kit.swing {
            s.caught = true;
        }
        // ciò che si stacca viene verso chi tira
        let pull = (flat(-d).normalize_or(Vec3::Z) + Vec3::Y * 0.5).normalize();
        out.ev.push(Ev::Cut(at));
        match target {
            Target::Flayed(k, b) => {
                out.ev.push(Ev::Sound(Snd::Crack, at, 1.0));
                self.pack[k].wrench(b, at, pull, &mut self.rng, out);
            }
            Target::Hoarder(k, hit) if self.hoard[k].grip(hit, at).is_some() => {
                let s = self.hoard[k].grip(hit, at).unwrap();
                out.ev.push(Ev::Sound(Snd::Crack, at, 1.0));
                self.hoard[k].wrench(s, pull * 3.0, &mut self.rng, out);
            }
            Target::Ground => {
                out.ev.push(Ev::Sound(Snd::Stone, at, 1.0));
                self.scour(at, 1.3, pull, 5.0, |_| 1.0, out);
            }
            _ => self.land(target, at, if matches!(target, Target::Prop(_)) { pull } else { d }, n, m, &PRY, out),
        }
    }
}
