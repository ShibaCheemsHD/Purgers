//! Il volo radente: fuori dai guai si tiene premuto il colpo d'ala e si attraversa la zona a pochi palmi da terra,
//! sfondando ciò che si ha davanti.
//!
//! Una regola sola decide che cosa si sfonda: il peso. Ogni chilo portato via costa velocità; chi la perde tutta ci si
//! pianta contro. Un tronco o un muro si passano, una rupe no, e non serve un elenco di cosa è permesso.
//! Le ali non sono un'arma: il primo colpo preso le chiude, e sparare pure.
use super::flayed::flat;
use super::matter::{self, Break};
use super::voxel::{Grid, hash3, mat};
use super::{ARENA, DT, Ev, Input, Out, Player, RAM, Shot, Snd, World, gloom, knock, wrap};
use bevy::math::{IVec3, Vec3, vec2, vec3};
use rapier3d::prelude::Pose;
use std::f32::consts::PI;

/// Secondi senza ferite prima di potersi alzare in volo.
pub const PEACE: f32 = 10.0;
/// Quanto si tiene premuto il tasto: sotto è un colpo d'ala e basta.
const HOLD: f32 = 0.24;
/// Velocità di crociera, quella con cui si parte, e quella sotto cui le ali non reggono più. In m/s.
pub const CRUISE: f32 = 27.0;
const TAKEOFF: f32 = 11.0;
const STALL: f32 = 8.0;
/// Quanto in fretta torna alla crociera.
const THRUST: f32 = 0.95;
/// Radianti al secondo: a tutta velocità un'inversione è larga una ventina di metri.
const TURN: f32 = 2.3;
/// Quota dei piedi sul terreno: guardando avanti, in basso, in alto.
const LOW: (f32, f32, f32) = (0.75, 0.45, 8.0);
/// Il varco aperto da chi passa: mezza larghezza, mezza altezza, e fin dove si apre davanti a lui.
const WIDE: f32 = 1.05;
const TALL: f32 = 1.15;
const BORE: f32 = 2.1;
/// Le fronde si aprono più larghe del corpo: di là deve passare anche lo sguardo di chi segue.
const LEAFY: f32 = 1.75;
/// Se non c'è niente entro questi metri non si scava ancora: così un muro si apre in un colpo solo.
const NOSE: f32 = 1.1;
/// Velocità che costa ogni tonnellata sfondata, in m/s.
const TOLL: f32 = 1.7;
/// Pezzi interi scagliati a ogni varco: gli altri volano via in briciole.
const SHARDS: usize = 5;
/// Metri tra una falciata e l'altra nell'erba.
const SWATH: f32 = 1.3;

/// Un avvitamento: quanto dura, quanto sposta di lato (m), e ogni quanto se ne può fare uno.
pub const TWIRL: f32 = 0.66;
const DODGE: f32 = 4.2;
const AGAIN: f32 = 0.95;

/// Chi sta volando.
#[derive(Clone)]
pub struct Fly {
    pub t: f32,
    /// Verso dove va, in piano: angolo come `yaw`.
    pub way: f32,
    pub speed: f32,
    /// Quanto è piegato in curva, -1..1: positivo a destra.
    pub bank: f32,
    /// Secondi dall'ultima cosa sfondata.
    pub since: f32,
    /// L'ultimo avvitamento: da che parte (1 a destra), e da quanto è cominciato.
    pub twirl: (f32, f32),
    /// Metri fatti dall'ultima falciata.
    swath: f32,
    /// Chi ha già travolto.
    hit: Vec<u32>,
}
impl Fly {
    pub fn dir(&self) -> Vec3 {
        ahead(self.way)
    }
    /// 0 appena partito, 1 a tutta velocità.
    pub fn rush(&self) -> f32 {
        ((self.speed - STALL) / (CRUISE - STALL)).clamp(0.0, 1.0)
    }
}
fn ahead(yaw: f32) -> Vec3 {
    vec3(-yaw.sin(), 0.0, -yaw.cos())
}

/// I cubetti che il corpo tocca andando da `from` verso `dir`, e quanto dista il primo.
fn swept(g: &Grid, pose: &Pose, from: Vec3, dir: Vec3) -> (Vec<usize>, f32) {
    let q = pose.rotation.inverse();
    let (a, d) = (pose.inverse_transform_point(from), q * dir);
    let b = a + d * BORE;
    // l'orlo del varco è strappato, non tornito
    let slack = vec3(WIDE, TALL, WIDE) * 1.12 * LEAFY;
    let lo = ((a.min(b) - slack - g.origin) / g.size).floor().as_ivec3().max(IVec3::ZERO);
    let hi = ((a.max(b) + slack - g.origin) / g.size).ceil().as_ivec3().min(g.dims);
    let (mut cells, mut first) = (vec![], f32::MAX);
    for z in lo.z..hi.z {
        for y in lo.y..hi.y {
            for x in lo.x..hi.x {
                let c = IVec3::new(x, y, z);
                let Some(i) = g.idx(c).filter(|&i| g.cells[i] != 0) else { continue };
                let r = g.center(c) - a;
                let l = r.dot(d);
                if !(-0.4..BORE).contains(&l) {
                    continue;
                }
                let side = r - d * l;
                let far = vec2(side.with_y(0.0).length() / WIDE, side.y / TALL).length();
                let open = if g.matter(i).kind == Break::Tuft { LEAFY } else { 1.0 };
                if far < (0.94 + 0.18 * hash3(c, 21)) * open {
                    first = first.min(l);
                    cells.push(i);
                }
            }
        }
    }
    (cells, first)
}
/// Quanto pesa sfondarli, in tonnellate. Le fronde non fermano nessuno, il ferro molto più di quel che pesa.
fn heft(g: &Grid, cells: &[usize]) -> f32 {
    let each = |&i: &usize| {
        let m = g.matter(i);
        match m.kind {
            Break::Tuft => 0.0,
            Break::Bend => m.density * 3.0,
            _ => m.density,
        }
    };
    cells.iter().map(each).sum::<f32>() * g.size.powi(3) / 1000.0
}

impl Player {
    /// Tiene il tasto e sta per alzarsi: si raccoglie sulle gambe.
    pub fn gathering(&self) -> bool {
        self.fly.is_none() && self.grounded && !self.drop && self.since_hurt >= PEACE && (HOLD * 0.3..HOLD * 2.0).contains(&self.hold)
    }
}

impl World {
    /// Quanto manca a poter volare: 1 quando le ali sono pronte.
    pub fn wings(&self, i: usize) -> f32 {
        (self.players[i].since_hurt / PEACE).clamp(0.0, 1.0)
    }
    /// Un posto in cui non si vola: il deposito, un nido ancora vivo, il bordo buio.
    fn grounded_here(&self, p: Vec3) -> bool {
        self.fence.is_some()
            || self.shift.is_some() && gloom::depth(vec2(p.x, p.z)) > -3.0
            || self.nests.iter().any(|n| !n.lone() && n.pure.is_none() && n.inside(p) > -2.0)
    }

    /// Un istante di volo. Vero se chi gioca vola, e allora non cammina.
    pub(super) fn soar(&mut self, i: usize, inp: &Input, out: &mut Out) -> bool {
        let here = self.players[i].pos;
        let p = &mut self.players[i];
        let was = p.hold;
        p.hold = if inp.wings { p.hold + DT } else { 0.0 };
        let Some(f) = &p.fly else {
            // chi tiene premuto prima del tempo parte appena le ali sono pronte
            if p.hold < HOLD || p.drop || p.gloom > 0.0 {
                return false;
            }
            let (first, left) = (was < HOLD, PEACE - p.since_hurt);
            if left > 0.0 {
                if first {
                    out.ev.push(Ev::Label(format!("Wings closed: {} s more without being hit", left.ceil())));
                }
                return false;
            }
            if self.grounded_here(here) {
                if first && self.fence.is_none() {
                    out.ev.push(Ev::Label("No room to fly here".into()));
                }
                return false;
            }
            self.take_off(i, inp, out);
            return true;
        };
        let t = f.t;
        // il tasto che lo ha fatto partire può essere ancora giù: conta solo premerlo di nuovo
        // col tasto delle ali e un lato ci si avvita da quella parte, senza chiudere le ali
        let aside = inp.mv.x.abs() > 0.3;
        let halt = p.since_hurt < PEACE
            || p.hp <= 0.0
            || inp.mv.y < -0.1
            || inp.fire
            || inp.right
            || inp.halo
            || t > 0.35 && (inp.dash && !aside || inp.jump);
        if halt || self.grounded_here(here) {
            self.fold(i, inp.jump);
            return false;
        }
        let p = &mut self.players[i];
        if let Some(f) = p.fly.as_mut().filter(|f| inp.dash && aside && f.twirl.1 > AGAIN) {
            f.twirl = (inp.mv.x.signum(), 0.0);
            out.ev.push(Ev::Sound(Snd::Whoosh, p.pos + Vec3::Y, 1.0));
        }
        self.glide(i, inp, out);
        true
    }

    fn take_off(&mut self, i: usize, inp: &Input, out: &mut Out) {
        let p = &mut self.players[i];
        // si parte dove si sta andando; da fermi, dove si guarda
        let go = flat(p.vel);
        let way = if go.length() > 3.0 { (-go.x).atan2(-go.z) } else { inp.yaw };
        p.fly = Some(Fly { t: 0.0, way, speed: go.length().max(TAKEOFF), bank: 0.0, since: 9.0, twirl: (0.0, 9.0), swath: SWATH, hit: vec![] });
        (p.kit.swing, p.kit.push, p.kit.slam, p.rush) = (None, None, None, None);
        (p.grounded, p.air, p.aim) = (false, 1.0, false);
        out.ev.push(Ev::Unfurl { at: p.pos, dir: ahead(way) });
    }

    /// Chiude le ali: si torna a piedi con parte dello slancio.
    fn fold(&mut self, i: usize, leap: bool) {
        let p = &mut self.players[i];
        let Some(f) = p.fly.take() else { return };
        // finché il tasto resta giù non si riparte
        p.hold = f32::MIN;
        p.vel = f.dir() * f.speed * 0.55 + Vec3::Y * if leap { 6.5 } else { p.vel.y.min(1.5) };
        (p.grounded, p.air) = (false, 1.0);
    }

    fn glide(&mut self, i: usize, inp: &Input, out: &mut Out) {
        let soil = &self.soil;
        let p = &mut self.players[i];
        let f = p.fly.as_mut().unwrap();
        f.t += DT;
        f.since += DT;
        f.twirl.1 += DT;
        // lassù si riprende fiato
        p.kit.breathe();
        p.kit.since_wing += DT;
        // si va dove si guarda; di lato si stringe la curva
        let off = wrap(inp.yaw - 0.55 * inp.mv.x - f.way);
        let turn = (off * (1.0 - (-5.5 * DT).exp())).clamp(-TURN * DT, TURN * DT);
        f.way = wrap(f.way + turn);
        let lean = (-turn / (TURN * DT)).clamp(-1.0, 1.0);
        f.bank += (lean - f.bank) * (1.0 - (-6.0 * DT).exp());
        f.speed += (CRUISE - f.speed) * (1.0 - (-THRUST * DT).exp());
        let (dir, speed) = (f.dir(), f.speed);

        // segue il terreno guardando avanti: una salita si prende prima di sbatterci
        let floor = [0.0, 0.10, 0.22, 0.36].map(|t| soil.at(p.pos + dir * speed * t)).into_iter().fold(f32::MIN, f32::max);
        let up = ((inp.pitch - 0.06) / 0.7).clamp(-1.0, 1.0);
        let high = LOW.0 + if up > 0.0 { (LOW.2 - LOW.0) * up } else { (LOW.0 - LOW.1) * up };
        let climb = ((floor + high - p.pos.y) * 5.0).clamp(-11.0, 18.0);
        let vy = p.vel.y + (climb - p.vel.y) * (1.0 - (-10.0 * DT).exp());
        // avvitandosi scivola di lato: parte e finisce piano
        let (side, t) = f.twirl;
        let slip = if t < TWIRL { (t / TWIRL * PI).sin() * side * DODGE * PI / (2.0 * TWIRL) } else { 0.0 };
        p.vel = dir * speed + dir.cross(Vec3::Y) * slip + Vec3::Y * vy;
        let was = p.pos;
        p.pos += p.vel * DT;
        p.pos = p.pos.clamp(vec3(-ARENA, -20.0, -ARENA), vec3(ARENA, 80.0, ARENA));
        let least = soil.at(p.pos) + 0.30;
        if p.pos.y < least {
            // la terra non si sfonda: ci si passa sopra, e una parete toglie slancio
            f.speed = (f.speed - (least - p.pos.y) * 3.0).max(STALL);
            (p.pos.y, p.vel.y) = (least, p.vel.y.max(0.0));
        }
        // la creatura non si trapassa: contro un fianco ci si pianta
        if soil.hulk.as_ref().is_some_and(|h| h.dist(p.pos + Vec3::Y * 1.1 + dir * NOSE.min(1.3)) < 0.0) {
            p.pos = was;
            self.slam(i, dir, out);
            return;
        }
        (p.grounded, p.air) = (false, 1.0);
        f.swath += speed * DT;
        if f.swath >= SWATH {
            f.swath = 0.0;
            let at = self.soil.on(was + dir * 1.2);
            if was.y - at.y < 1.4 {
                self.cut_grass(at, 1.25, dir * 0.8 + Vec3::Y * 0.7, 5.0, |_| true, out);
            }
        }
        if !self.mow_down(i, dir, out) || !self.breach(i, dir, out) {
            self.slam(i, dir, out);
        }
    }

    /// Le strutture davanti: apre il varco. Falso se sono troppo pesanti per passarci.
    fn breach(&mut self, i: usize, dir: Vec3, out: &mut Out) -> bool {
        let p = &self.players[i];
        let speed = p.fly.as_ref().unwrap().speed;
        // si guarda lungo la rotta vera: in salita il varco sale
        let path = p.vel.normalize_or(dir);
        let from = p.pos + Vec3::Y * 1.05;
        for w in self.props.touched(from + path * BORE * 0.5, 1.5) {
            let prop = &self.props[w];
            let (mut cells, first) = swept(&prop.body.grid, &prop.body.pose, from, path);
            if first > NOSE {
                continue;
            }
            let g = &prop.body.grid;
            let heavy = heft(g, &cells);
            let f = self.players[i].fly.as_mut().unwrap();
            let left = f.speed - heavy * TOLL;
            // la terra ammucchiata scorre via da sola; una gola viva la chiude solo chi la soffoca
            let gullet = self.nests.iter().flat_map(|n| &n.throats).any(|t| t.alive && t.prop == prop.body.id);
            if left < STALL || gullet {
                return false;
            }
            f.speed = left;
            let light = heavy < 0.02;
            if !light {
                f.since = 0.0;
            }
            let at = from + path * first.max(0.0);
            cells.retain(|&i| g.cells[i] != mat::EARTH);
            self.punch_hole(w, cells, at, dir, speed, light, out);
        }
        true
    }

    /// Toglie i cubetti del varco: qualche pezzo intero vola avanti, il resto è polvere.
    #[allow(clippy::too_many_arguments)]
    fn punch_hole(&mut self, w: usize, cells: Vec<usize>, at: Vec3, dir: Vec3, speed: f32, light: bool, out: &mut Out) {
        if cells.is_empty() {
            return;
        }
        let prop = &mut self.props[w];
        let (g, pose) = (&mut prop.body.grid, prop.body.pose);
        // che rumore fa: quello della materia che c'è di più
        let mut much = [0u32; 256];
        cells.iter().for_each(|&i| much[g.cells[i] as usize] += 1);
        let m = (0..256).max_by_key(|&k| much[k]).unwrap() as u8;
        let hard = !matches!(matter::of(m).kind, Break::Tuft | Break::Pulp);
        let mut parts = if hard { g.fracture(&cells, false) } else { vec![] };
        parts.sort_by_key(|c| std::cmp::Reverse(c.len()));
        parts.truncate(SHARDS);
        let whole: std::collections::HashSet<usize> = parts.iter().flatten().copied().collect();
        let size = g.size;
        let dust: Vec<(Vec3, u8)> = cells
            .into_iter()
            .filter(|i| !whole.contains(i))
            .map(|i| (pose.transform_point(g.center(g.cell_of(i))), g.remove(i)))
            .collect();
        g.rev += 1;
        out.ev.push(Ev::Voxels { cells: dust, size, dir: dir * 0.8 + Vec3::Y * 0.2, force: if light { 3.5 } else { 8.0 } });
        let side = dir.cross(Vec3::Y);
        self.drop(w, parts, out, |c, r| {
            // si aprono ai lati e in alto: davanti agli occhi non resta niente
            let s = (c - at).dot(side);
            // e vanno avanti quasi quanto chi vola: se restassero indietro finirebbero addosso alla telecamera
            dir * speed * (0.55 + 0.45 * r.f()) + side * (s.signum() * (5.0 + 5.0 * r.f())) + Vec3::Y * (1.5 + 3.5 * r.f())
        });
        if light {
            out.ev.push(Ev::Sound(knock(m, false), at, 0.6));
            return self.sync_shape(w);
        }
        let force = if hard { 5.3 } else { 4.0 };
        out.ev.push(Ev::Smash { at, dir, m });
        out.ev.push(Ev::Impact { at, n: -dir, dir, m, force, foe: false });
        // ciò che resta sopra e non si regge cade nel verso di chi è passato
        self.props[w].blow = dir;
        self.ask(w, at);
    }

    /// Chi sta sulla rotta. Falso se è abbastanza grosso da fermarlo.
    fn mow_down(&mut self, i: usize, dir: Vec3, out: &mut Out) -> bool {
        let pos = self.players[i].pos;
        let side = dir.cross(Vec3::Y);
        let mut hit = std::mem::take(&mut self.players[i].fly.as_mut().unwrap().hit);
        let near = |c: Vec3, r: f32| {
            let d = c - pos;
            let l = d.dot(dir);
            l > -0.4 && l < 1.5 + r && d.dot(side).abs() < WIDE + r && d.y > -0.9 - r && d.y < 2.2 + r
        };
        let away = |c: Vec3| (dir + side * (0.45 * (c - pos).dot(side).signum())).normalize();
        let mut toll = 0.0;
        self.prick(|c| near(c, 0.4).then(|| (1.0, away(c))), out);
        for k in 0..self.fleas.len() {
            let f = &mut self.fleas[k];
            if f.alive && near(f.center(), 0.15) {
                f.die(away(f.center()), 3.2, &mut self.rng, out);
                self.touch(self.fleas[k].id);
                toll += 0.25;
            }
        }
        for k in 0..self.pack.len() {
            let f = &mut self.pack[k];
            let c = f.center();
            if f.alive && near(c, 0.35) && !hit.contains(&f.id) {
                hit.push(f.id);
                f.toss(away(c) * 13.0 + Vec3::Y * 5.0, &mut self.rng, out);
                self.touch(self.pack[k].id);
                out.ev.push(Ev::Shove { at: c, dir });
                toll += 1.6;
            }
        }
        let mut wall = false;
        for k in 0..self.hoard.len() {
            if near(self.hoard[k].center(), 0.7) {
                self.hoard[k].shove(dir * 6.0);
                wall = true;
            }
        }
        wall |= self.portals.iter().any(|q| q.alive && near(q.mid(), 0.6));
        // i pezzi già a terra: via dalla strada
        for c in &self.chunks {
            let b = &mut self.phys.bodies[c.rb];
            let at = b.center_of_mass();
            if near(at, 0.2) && b.linvel().dot(dir) < 8.0 {
                b.apply_impulse((away(at) * 9.0 + Vec3::Y * 4.0) * b.mass().min(400.0), true);
                // le schegge di ciò che ha appena rotto le ha già pagate
                if b.mass() > 400.0 {
                    toll += (b.mass() / 1000.0).min(1.0);
                }
            }
        }
        let f = self.players[i].fly.as_mut().unwrap();
        f.hit = hit;
        f.speed -= toll;
        !wall && f.speed > STALL
    }

    /// Ci si è piantato contro: un cratere, un rinculo, e si è a piedi.
    fn slam(&mut self, i: usize, dir: Vec3, out: &mut Out) {
        let p = &mut self.players[i];
        let from = p.pos + Vec3::Y * 1.05;
        let speed = p.fly.take().map_or(0.0, |f| f.speed);
        // mai dentro ciò che lo ha fermato
        p.pos = p.prev;
        p.vel = dir * -3.2 + Vec3::Y * 2.4;
        (p.hold, p.jar, p.grounded, p.air) = (f32::MIN, 1.0, false, 1.0);
        let at = from + dir * 0.9;
        out.ev.push(Ev::Crash { at, dir });
        out.ev.push(Ev::Sound(Snd::Boom, at, 0.5));
        let shot = Shot { radius: 0.5, wide: 0.6, crack: 0.9, force: 2.0 + speed * 0.25, ..RAM };
        for w in self.props.touched(at, 1.2) {
            self.hit_prop(w, at, dir, &shot, out);
        }
    }
}
