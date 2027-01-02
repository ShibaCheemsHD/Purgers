//! Cosa si vede quando qualcosa colpisce, si rompe, esplode, muore: schegge, lampi, scossoni, e il fermo immagine di
//! un attimo che dà peso ai colpi grossi. Fumo, fuoco e sangue li disegna `burst.rs`.
use super::burst::{Cloud, Kind, Lay, Mote, rgb};
use super::miracle::hue;
use super::skin::{self, Skin};
use super::{Look, Mats, View, mesh};
use crate::sim::matter::{self, Break};
use crate::sim::miracle::{Element, Sign};
use crate::sim::voxel::{is_stone, mat};
use crate::sim::{Arm, Ev, World as Sim};
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use std::f32::consts::TAU;

const MAX_BITS: usize = 1100;
/// Fiamme nuove al massimo per fotogramma, da tutto ciò che brucia.
const MAX_FLAMES: usize = 7;
/// Luci accese insieme dal fuoco.
const MAX_GLOWS: usize = 3;

/// Una scheggia: cade, rimbalza, si ferma.
#[derive(Component)]
pub struct Bit {
    vel: Vec3,
    spin: Vec3,
    size: f32,
    life: f32,
    age: f32,
}
/// Luce del fuoco.
#[derive(Component)]
pub struct Glow;
/// Un lampo che si spegne.
#[derive(Component)]
pub struct Flash {
    life: f32,
    max: f32,
    /// Candele del lampo.
    power: f32,
}

/// Un lampo che si raffredda di colore mentre sale di tanto.
#[derive(Component)]
pub struct Cooling(f32);
/// Una scheggia che brucia: quanta strada ha fatto dall'ultimo sbuffo.
#[derive(Component)]
pub struct Trail(f32);

/// Qualche scheggia diversa per ogni materiale.
#[derive(Resource)]
pub struct BitAssets {
    /// Una terna per ogni riga della tabella dei materiali, così una materia nuova non resta mai senza.
    shards: Vec<[Handle<Mesh>; 3]>,
    skin: Handle<Skin>,
}

pub fn setup(mut cmd: Commands, mut meshes: ResMut<Assets<Mesh>>, mats: Res<Mats>) {
    let shards = (0..skin::ROWS as u8).map(|m| {
        // la malta e i mattoni si sbriciolano in sasso qualunque
        let look = if is_stone(m) { skin::ROCK } else { m };
        [0, 1, 2].map(|k| meshes.add(mesh::shard(look, k + m as u32 * 3)))
    });
    cmd.insert_resource(BitAssets { shards: shards.collect(), skin: mats.0.clone() });
}

/// Colori di ciò che vola.
fn fire() -> Vec4 {
    vec4(2.7, 0.78, 0.09, 1.0)
}
fn muzzle_hue() -> Vec4 {
    vec4(5.0, 2.3, 0.55, 1.0)
}
fn spark() -> Vec4 {
    vec4(9.0, 4.2, 1.1, 1.0)
}
fn dust() -> Vec4 {
    vec4(0.21, 0.175, 0.135, 0.80)
}
fn soot() -> Vec4 {
    vec4(0.055, 0.046, 0.042, 0.92)
}
fn vapour() -> Vec4 {
    vec4(0.50, 0.52, 0.48, 0.62)
}
const GORE: u32 = 0x8a0a10;
/// Sangue vecchio: lo sporco è questo, quasi nero.
const BILE: u32 = 0x3a0710;
/// Polvere che fa una materia quando si rompe.
fn powder(m: u8) -> Vec4 {
    match m {
        mat::SALT | mat::GLASS => vec4(0.62, 0.60, 0.55, 0.62),
        mat::STONE | mat::STONE_B | mat::ASHLAR => vec4(0.30, 0.170, 0.115, 0.66),
        mat::CONCRETE => vec4(0.30, 0.30, 0.285, 0.80),
        mat::WOOD | mat::WOOD_X | mat::WOOD_Z | mat::BEAM => vec4(0.24, 0.165, 0.095, 0.62),
        mat::PLASTER | mat::PLASTER_B | mat::PLASTER_E | mat::PLASTER_F => vec4(0.36, 0.24, 0.13, 0.72),
        mat::PLASTER_C | mat::PLASTER_D => vec4(0.42, 0.38, 0.30, 0.75),
        mat::TILE => vec4(0.32, 0.14, 0.08, 0.60),
        mat::LEAF | mat::LEAF_B | mat::STALK | mat::GRASS => vec4(0.13, 0.16, 0.05, 0.40),
        mat::LEAF_C | mat::LITTER => vec4(0.22, 0.13, 0.05, 0.45),
        mat::HAY | mat::WHEAT | mat::PETAL => vec4(0.48, 0.34, 0.12, 0.50),
        mat::PLOW => vec4(0.17, 0.11, 0.07, 0.80),
        mat::WATER => vec4(0.30, 0.36, 0.33, 0.45),
        mat::PLATE | mat::BONE => vec4(0.44, 0.38, 0.28, 0.55),
        mat::COAL | mat::EMBER | mat::SCORCH => vec4(0.06, 0.05, 0.05, 0.85),
        _ => dust(),
    }
}
/// Di che colore sanguina, se sanguina.
fn bleeds(m: u8) -> Option<Vec4> {
    let hex = match m {
        mat::FILTH | mat::VEIN | mat::TAR => BILE,
        mat::HEART => 0xd08a08,
        mat::GLUE => 0x6b4a1c,
        // campi, erba, strade e acqua non sono carne, anche se non hanno una riga in `matter::of`
        mat::WHEAT..=mat::ASH => return None,
        _ if matter::of(m).kind == Break::Pulp => GORE,
        _ => return None,
    };
    Some(rgb(hex, 1.0))
}

/// Un lampo che si spegne in `max` secondi.
pub fn flash(cmd: &mut Commands, at: Vec3, color: Color, power: f32, max: f32) {
    let lamp = PointLight { color, intensity: power, range: 16.0, ..default() };
    cmd.spawn((Flash { life: 0.0, max, power }, lamp, Transform::from_translation(at)));
}

struct Spray<'a, 'w, 's> {
    cmd: &'a mut Commands<'w, 's>,
    a: &'a BitAssets,
    c: &'a mut Cloud,
    /// Schegge in giro.
    count: usize,
}
impl Spray<'_, '_, '_> {
    fn r(&mut self) -> f32 {
        self.c.r()
    }
    fn s(&mut self) -> Vec3 {
        self.c.s()
    }
    fn bit(&mut self, at: Vec3, m: u8, vel: Vec3, size: f32, life: f32) {
        if self.count >= MAX_BITS {
            return;
        }
        self.count += 1;
        let spin = self.s() * 14.0;
        let mesh = self.a.shards[m as usize][(self.r() * 2.99) as usize].clone();
        self.cmd.spawn((
            Bit { vel, spin, size, life, age: 0.0 },
            Mesh3d(mesh),
            MeshMaterial3d(self.a.skin.clone()),
            NotShadowCaster,
            Transform::from_translation(at).with_scale(Vec3::splat(size)),
        ));
    }
    /// Polvere che si alza da un punto.
    fn dust(&mut self, at: Vec3, n: usize, speed: f32, up: f32, color: Vec4) {
        for _ in 0..n {
            let mut vel = self.s() * speed;
            vel.y = vel.y.abs() * up;
            let (size, life) = (0.30 + self.r() * 0.50, 0.7 + self.r() * 1.2);
            let p = at + self.s() * 0.25;
            self.c.smoke(p, vel, size, life, color);
        }
    }
    /// Un anello di polvere che corre via raso terra.
    fn skirt(&mut self, at: Vec3, n: usize, speed: f32, size: f32, color: Vec4) {
        let from = self.r();
        for k in 0..n {
            let a = (k as f32 + from) / n as f32 * TAU;
            let vel = vec3(a.cos(), 0.10 + 0.12 * self.r(), a.sin()) * speed * (0.7 + 0.5 * self.r());
            let (size, life) = (size * (0.7 + 0.6 * self.r()), 0.6 + 0.8 * self.r());
            self.c.smoke(at + vel * 0.04 + Vec3::Y * 0.12, vel, size, life, color);
        }
    }
    fn steam(&mut self, at: Vec3, vel: Vec3, size: f32, life: f32) {
        self.c.smoke(at, vel, size, life, vapour());
    }
    fn light(&mut self, at: Vec3, color: Color, power: f32, max: f32) {
        flash(self.cmd, at, color, power, max);
    }
    /// Luce del fuoco: corta e senza ombre, tremola perché ne nasce sempre un'altra.
    fn glow(&mut self, at: Vec3, power: f32) {
        self.cmd.spawn((
            Glow,
            Flash { life: 0.0, max: 0.35, power },
            PointLight { color: Color::srgb(1.0, 0.5, 0.18), intensity: power, range: 7.0, ..default() },
            Transform::from_translation(at),
        ));
    }

    /// Un colpo arriva: ogni materia risponde a modo suo, e il getto esce dal foro, non dal nulla.
    fn impact(&mut self, view: &View, at: Vec3, n: Vec3, dir: Vec3, m: u8, force: f32, foe: bool) {
        let big = (force / 9.0).clamp(0.12, 1.0);
        let out = (n * 0.8 - dir * 0.4).normalize_or(n);
        if let Some(red) = bleeds(m) {
            // indietro lo schizzo, dall'altra parte il grosso
            let n = (7.0 + 26.0 * big) as usize;
            self.c.blood(at, (out + Vec3::Y * 0.25).normalize(), n, 2.6 + 2.6 * big, red);
            self.c.blood(at + dir * 0.18, (dir + Vec3::Y * 0.15).normalize(), n, 4.0 + 4.0 * big, red);
            if foe {
                // il lampo bianco dice "preso" prima ancora che si veda il sangue
                self.c.star(at + n_off(out), 0.16 + 0.34 * big, 0.067 + 0.03 * big, vec4(3.2, 2.7, 2.2, 1.0));
            }
            return;
        }
        let k = matter::of(m).kind;
        let puff = powder(m);
        self.c.star(at + n_off(out), 0.15 + 0.30 * big, 0.067, vec4(3.4, 2.4, 1.3, 1.0));
        match k {
            Break::Bend => {
                self.c.sparks(at, out, 10 + (18.0 * big) as usize, 7.0 + 6.0 * big, 3.4, spark());
                self.c.glow(at + n * 0.02, 0.28 + 0.4 * big, 0.16, vec4(2.4, 0.9, 0.25, 1.0));
            }
            Break::Shatter => {
                self.c.sparks(at, out, 8 + (14.0 * big) as usize, 4.0, 2.8, vec4(3.0, 3.6, 3.6, 1.0));
                self.dust(at, 2, 0.8, 0.8, puff);
            }
            _ => {
                // il getto di polvere lungo la perpendicolare, prima stretto poi largo
                for i in 0..3 + (6.0 * big) as usize {
                    let v = (out * (2.2 + 5.0 * self.r()) + self.s() * 0.9) * (0.6 + 0.8 * big);
                    let size = (0.13 + 0.05 * i as f32 + 0.10 * self.r()) * (0.8 + 1.0 * big);
                    let life = 0.35 + 0.65 * self.r();
                    self.c.smoke(at + out * 0.05, v, size, life, puff);
                }
                let hard = matter::of(m).hard >= 0.9;
                self.c.sparks(at, out, if hard { 3 + (8.0 * big) as usize } else { 0 }, 6.0, 2.6, spark());
                for _ in 0..2 + (5.0 * big) as usize {
                    let v = out * (2.0 + 3.0 * self.r()) + self.s() * 1.4 + Vec3::Y * 1.2;
                    let (size, life) = (0.020 + 0.035 * self.r(), 1.0 + 1.5 * self.r());
                    self.bit(at + out * 0.05, m, v, size, life);
                }
            }
        }
        if big > 0.6 {
            self.c.ring(at + n * 0.04, n, 0.75, 0.16, vec4(1.6, 1.2, 0.8, 0.8));
            if (at.y - view.sim.soil.at(at)).abs() < 0.12 {
                self.c.stamp(Kind::Crack, at, n, 0.55, 14.0, Vec4::ZERO);
            }
        }
    }
    /// Uno scoppio di fuoco: lampo, palla che rotola e si fa fumo, terra scagliata a punte, polvere che corre raso terra,
    /// l'aria che si piega, sassi ardenti con la scia. `k` è la grandezza: 1 è una carica.
    fn blast(&mut self, view: &View, at: Vec3, k: f32) {
        let soil = &view.sim.soil;
        let (n, foot) = (soil.normal(at), soil.on(at));
        let low = at.y - foot.y < 1.6 * k;
        // con l'aria già piena se ne aggiunge meno: il lampo e le scintille restano, il fumo si divide
        let room = 1.0 - self.c.air.full();
        let earth = dust();
        self.burn(at + Vec3::Y * 0.7 * k, 5_200_000.0 * k, 1.15 * k.sqrt(), 2.2 * k);
        self.c.star(at, 2.3 * k, 0.05, muzzle_hue());
        self.c.glow(at, 5.5 * k, 0.16, vec4(3.4, 1.9, 0.8, 1.0));
        // il fumo ha sagome piene: ne basta poco, scuro, e la terra non deve coprire il fuoco
        let soot = vec4(0.080, 0.088, 0.096, 1.1);
        self.c.fireball(at + Vec3::Y * 0.5 * k, Vec3::Y * 2.0 * k.sqrt(), 2.9 * k, 3.4 * k.sqrt(), soot);
        if room > 0.45 {
            // due lobi più piccoli: la sagoma non è mai una palla sola
            for _ in 0..2 {
                let d = (self.c.any() * vec3(1.0, 0.45, 1.0) + Vec3::Y * 0.35).normalize();
                let r = (1.4 + 0.7 * self.r()) * k;
                self.c.fireball(at + d * 0.7 * k + Vec3::Y * 0.3 * k, d * 6.0 * k, r, 3.0 * k.sqrt(), soot);
            }
        }
        for _ in 0..(7.0 * k) as usize {
            // le lingue che escono dalla palla
            let v = (self.c.any() + Vec3::Y * 0.4) * (7.0 + 7.0 * self.r()) * k;
            let (size, life) = ((0.30 + 0.35 * self.r()) * k, 0.16 + 0.16 * self.r());
            self.c.fire(at + v * 0.04, v, size, life, fire());
        }
        self.c.sparks(at, Vec3::Y, (54.0 * k) as usize, 9.0, 17.0, spark());
        self.c.embers(at + Vec3::Y * 0.8 * k, 1.1 * k, (22.0 * k) as usize, 3.4, spark() * 0.6);
        self.c.shock(at, 9.0 * k, 0.34, 1.0);
        self.c.shimmer(at + Vec3::Y * 1.6 * k, 2.6 * k, 1.6);
        for _ in 0..(9.0 * k) as usize {
            let v = (self.c.any() + Vec3::Y * 0.9) * (5.0 + 6.0 * self.r()) * k.sqrt();
            let (size, life) = ((0.05 + 0.10 * self.r().powi(2)) * k.sqrt(), 1.3 + 1.2 * self.r());
            self.ember(at + v * 0.03, v, size, life);
        }
        if low {
            if room > 0.25 {
                self.c.eject(
                    foot,
                    12.5 * k.sqrt(),
                    0.62,
                    k.sqrt(),
                    (earth * vec4(0.55, 0.46, 0.38, 1.0)).with_w(1.6),
                );
                // il gambo che lega la palla a terra
                let stem = (earth * vec4(0.64, 0.53, 0.46, 1.0)).with_w(1.3);
                self.c.plume(foot, (1.1 * k, 1.5 * k), 4.6 * k, 3.0 * k.sqrt(), stem, 0.0);
                self.c.surge(foot, 5.4 * k, 0.75 * k, 1.15 * k.sqrt(), earth.with_w(0.65));
            } else {
                self.skirt(foot, (12.0 * k) as usize, 9.0 * k, 0.8 * k, earth);
            }
            self.c.stamp(Kind::Scorch, foot, n, 2.4 * k, 24.0, vec4(2.6, 0.62, 0.08, 1.0));
            for _ in 0..(16.0 * k) as usize {
                let v = (self.s() * 0.9 + Vec3::Y * 1.3) * (3.0 + 5.0 * self.r()) * k.sqrt();
                let (size, life) = ((0.03 + 0.08 * self.r().powi(2)) * k.sqrt(), 1.6 + 1.4 * self.r());
                self.bit(foot + Vec3::Y * 0.1, mat::PLOW, v, size, life);
            }
        }
    }
    /// La luce di un incendio: bianca, poi arancio, poi rossa, e intanto sale con la palla.
    fn burn(&mut self, at: Vec3, power: f32, max: f32, rise: f32) {
        let lamp = PointLight { color: Color::srgb(1.0, 0.86, 0.62), intensity: power, range: 26.0, ..default() };
        self.cmd.spawn((Flash { life: 0.0, max, power }, Cooling(rise), lamp, Transform::from_translation(at)));
    }
    /// Un sasso ardente: vola come una scheggia e lascia dietro fuoco e fumo.
    fn ember(&mut self, at: Vec3, vel: Vec3, size: f32, life: f32) {
        if self.count >= MAX_BITS {
            return;
        }
        self.count += 1;
        let spin = self.s() * 12.0;
        let mesh = self.a.shards[mat::EMBER as usize][(self.r() * 2.99) as usize].clone();
        self.cmd.spawn((
            Bit { vel, spin, size, life, age: 0.0 },
            Trail(0.0),
            Mesh3d(mesh),
            MeshMaterial3d(self.a.skin.clone()),
            NotShadowCaster,
            Transform::from_translation(at).with_scale(Vec3::splat(size)),
        ));
    }
    /// Un corpo che si apre.
    fn gore(&mut self, view: &View, at: Vec3, k: f32) {
        let red = rgb(GORE, 1.0);
        self.c.blood(at, Vec3::Y, (44.0 * k) as usize, 4.6, red);
        for _ in 0..(30.0 * k) as usize {
            let (d, speed) = (self.c.any(), 4.0 + 5.0 * self.r());
            self.c.blood(at, d, 1, speed, red);
        }
        if k > 1.1 && self.c.air.full() < 0.5 {
            // chi scoppia lascia una nebbia rossa
            self.c.dustball(at, Vec3::Y * 0.6, 1.5 * k, 1.1, vec4(0.30, 0.012, 0.016, 0.7));
        }
        for _ in 0..(7.0 * k) as usize {
            let v = self.c.any() * (1.2 + 2.6 * self.r());
            let (size, life) = ((0.40 + 0.45 * self.r()) * k, 0.28 + 0.36 * self.r());
            self.c.smoke(at, v, size, life, (red.truncate() * 0.9).extend(0.80));
        }
        let soil = &view.sim.soil;
        let foot = soil.on(at);
        if at.y - foot.y < 2.2 {
            self.c.stamp(Kind::Splat, foot, soil.normal(foot), 1.25 * k, 22.0, red);
        }
    }
}
/// Appena fuori dalla superficie, che la forma non ci affoghi dentro.
fn n_off(n: Vec3) -> Vec3 {
    n * 0.07
}

/// Punto della bocca dell'arma disegnata, che può differire di poco da quella simulata.
fn muzzle(look: &Look, sim: &Sim, player: usize) -> Vec3 {
    look.muzzle.filter(|_| player == 0).unwrap_or_else(|| Sim::muzzle(&sim.players[player]))
}

pub fn spawn(
    mut cmd: Commands,
    view: Res<View>,
    assets: Res<BitAssets>,
    mut look: ResMut<Look>,
    mut cloud: ResMut<Cloud>,
    bits: Query<(), With<Bit>>,
    glows: Query<(), With<Glow>>,
) {
    let mut flames = 0;
    let mut lit = glows.iter().len();
    let count = bits.iter().len();
    let mut spray = Spray { cmd: &mut cmd, a: &assets, c: &mut cloud, count };
    for e in &view.pending {
        match e {
            // la superficie la muove `dent.rs`
            Ev::Dent { .. } => {}
            Ev::Voxels { cells, size, dir, force } => {
                let cap = if *force > 3.0 { 70 } else { 20 };
                let step = (cells.len() / cap).max(1);
                for (p, m) in cells.iter().step_by(step) {
                    // la carne vola in gocce, non in cubetti: di pezzi solidi ne basta uno ogni tanto
                    if bleeds(*m).is_some() && spray.r() < 0.75 {
                        continue;
                    }
                    let sp = 1.6 + force.min(9.0) * 0.45;
                    // una parte schizza indietro verso chi spara, il resto esce dietro
                    let back = if spray.r() < 0.35 { -0.6 } else { 1.0 };
                    let v = (*dir * back + spray.s() * 0.75 + Vec3::Y * 0.55) * sp * (0.4 + spray.r());
                    let life = 1.2 + spray.r() * 2.6;
                    let sz = size * (0.7 + 0.5 * spray.r()) * (step as f32).cbrt().min(1.6);
                    spray.bit(*p, *m, v, sz * 1.5, life);
                }
                // ciò che non si vede a pezzi si vede in nuvola: sangue per la carne, polvere per il resto
                // (l'osso di un nemico no: i suoi cubetti sono fini, e una nuvola bianca sulla carne stona)
                if cells.len() > 90 && *size > 0.05 && bleeds(cells[0].1).is_none() {
                    // una parete che cede: la polvere esce da tutta la rottura
                    let mid = cells.iter().map(|c| c.0).sum::<Vec3>() / cells.len() as f32;
                    let r = (cells.len() as f32 * size.powi(3)).cbrt().clamp(0.4, 1.6) * 2.0;
                    spray.c.haze(mid, r, powder(cells[cells.len() / 2].1) * vec4(1.0, 1.0, 1.0, 0.8));
                }
                let cloudy = cells.first().is_some_and(|c| matter::of(c.1).kind != Break::Bend);
                let n = if cloudy { (cells.len() as f32).sqrt() * 0.55 } else { 0.0 };
                for k in 0..(n as usize).min(9) {
                    let (p, m) = cells[(k * 37) % cells.len()];
                    if let Some(red) = bleeds(m) {
                        spray.c.blood(
                            p,
                            (*dir + Vec3::Y * 0.6).normalize_or(Vec3::Y),
                            4,
                            2.0 + force.min(8.0) * 0.5,
                            red,
                        );
                    } else {
                        let v = *dir * force.min(6.0) * 0.35 + spray.s() * 0.9;
                        let (big, life) = (0.18 + size * 3.0 + 0.22 * spray.r(), 0.6 + 0.9 * spray.r());
                        spray.c.smoke(p, v, big, life, powder(m));
                    }
                }
            }
            Ev::Tracer { player, to, heavy, .. } => {
                let from = muzzle(&look, &view.sim, *player);
                let d = *to - from;
                let len = d.length().max(0.1);
                let d = d / len;
                // la Caldaia cresce con la pressione, il Punzone è una botta sola
                let p = &view.sim.players[*player];
                let q = if p.arm == Arm::Boiler { p.kit.press } else { 0.0 };
                // a mezzo metro dagli occhi la vampa coprirebbe tutto
                let near = if *player == 0 && look.first { 0.45 } else { 1.0 };
                if *heavy {
                    let half = from + d * (len * 0.5).min(5.0);
                    spray.c.trace(Kind::Beam, from, *to, 0.17, 0.13, vec4(4.6, 2.2, 0.7, 1.0));
                    spray.c.star(from + d * 0.12, 0.62 * near, 0.075, muzzle_hue());
                    // gli anelli d'aria che il colpo lascia dietro di sé
                    for k in 0..3 {
                        let at = from + d * (0.35 + 0.75 * k as f32).min(len);
                        spray.c.ring(at, d, (0.46 - 0.10 * k as f32) * near.sqrt(), 0.17 + 0.04 * k as f32, vec4(1.3, 1.1, 0.85, 0.9));
                    }
                    for k in 0..10 {
                        let v = d * (1.0 + 5.0 * spray.r()) + spray.s() * 1.3;
                        let (size, life) = (0.22 + 0.24 * spray.r(), 0.5 + 0.7 * spray.r());
                        let at = from + d * 0.1 * k as f32;
                        spray.c.soot(at, v, size, life, vec4(0.30, 0.27, 0.24, 0.62), 0.5);
                    }
                    for k in 0..(len / 0.9).min(12.0) as usize {
                        let at = from + d * (0.9 * k as f32 + 0.5);
                        let v = spray.s() * 0.25 + Vec3::Y * 0.2;
                        let life = 0.35 + 0.3 * spray.r();
                        spray.c.smoke(at, v, 0.13, life, vapour() * 0.7);
                    }
                    spray.c.sparks(from, d, 22, 15.0, 4.0, spark());
                    spray.light(half, Color::srgb(1.0, 0.72, 0.38), 420_000.0, 0.10);
                    spray.light(from, Color::srgb(1.0, 0.72, 0.38), 900_000.0, 0.09);
                    look.kick(0.085, 0.70);
                } else {
                    // il proiettile si vede correre: corto, spesso e veloce
                    let vel = d * 240.0;
                    spray.c.add(Mote {
                        kind: Kind::Spark,
                        lay: Lay::Along(0.0075 + 0.004 * q),
                        at: from,
                        vel,
                        size: (0.020 + 0.018 * q, 0.016 + 0.014 * q),
                        life: (len / 240.0).max(0.017),
                        age: 0.0,
                        color: vec4(9.0, 4.4 - 1.2 * q, 1.3 - 0.8 * q, 1.0),
                        drag: 0.0,
                        fall: 0.0,
                        heat: 0.0,
                        seed: 0.0,
                    });
                    spray.c.trace(Kind::Beam, from, *to, 0.022 + 0.030 * q, 0.07, vec4(1.5, 0.75, 0.28, 0.6 + 0.4 * q));
                    let size = 0.20 + 0.17 * q + 0.06 * spray.r();
                    spray.c.star(from + d * 0.06, size, 0.045 + 0.015 * q, muzzle_hue());
                    for _ in 0..1 + (2.4 * q) as usize {
                        // sbuffa dalla canna, tanto più quanto più scotta
                        let v = d * (1.5 + 2.0 * spray.r()) + Vec3::Y * 0.6 + spray.s() * 0.5;
                        let (size, life) = (0.12 + 0.16 * q + 0.06 * spray.r(), 0.30 + 0.35 * spray.r());
                        spray.steam(from, v, size, life);
                    }
                    spray.c.sparks(from, d, 2 + (5.0 * q) as usize, 10.0, 2.4, spark());
                    spray.light(from, Color::srgb(1.0, 0.72, 0.38), 180_000.0 + 260_000.0 * q, 0.06);
                    // il bossolo salta a destra
                    let side = d.cross(Vec3::Y).normalize_or(Vec3::X);
                    let v = side * (1.5 + spray.r()) + Vec3::Y * (2.0 + 0.8 * spray.r()) - d * 0.4;
                    spray.bit(from - d * 0.55 + side * 0.08, mat::BRASS, v, 0.034, 2.5);
                    look.kick(0.011 + 0.009 * q, 0.13 + 0.14 * q);
                }
            }
            Ev::Impact { at, n, dir, m, force, foe } => {
                spray.impact(&view, *at, *n, *dir, *m, *force, *foe);
                if *force > 6.0 {
                    look.shake_at(*at, 0.30);
                }
            }
            Ev::Severed(p) => {
                let d = (spray.s() + Vec3::Y).normalize_or(Vec3::Y);
                spray.c.blood(*p, d, 14, 3.0, rgb(GORE, 1.0));
                look.shake_at(*p, 0.10);
            }
            Ev::Burst(p) => {
                spray.light(*p, Color::srgb(1.0, 0.80, 0.20), 700_000.0, 0.3);
                spray.gore(&view, *p, 1.0);
                spray.c.star(*p, 0.9, 0.08, vec4(4.0, 2.6, 0.8, 1.0));
                look.shake_at(*p, 0.6);
            }
            Ev::Died(p, burst) => {
                if !*burst {
                    // cade intero: un fiotto e la macchia sotto, niente nuvola
                    let red = rgb(GORE, 1.0);
                    let foot = view.sim.soil.on(*p);
                    spray.c.blood(*p, Vec3::Y, 16, 2.6, red);
                    if p.y - foot.y < 2.2 {
                        spray.c.stamp(Kind::Splat, foot, view.sim.soil.normal(foot), 0.8, 22.0, red);
                    }
                } else {
                    spray.gore(&view, *p, 1.2);
                    spray.light(*p, Color::srgb(1.0, 0.45, 0.25), 1_200_000.0, 0.35);
                    spray.c.ring(*p, Vec3::Y, 2.2, 0.26, vec4(1.8, 0.35, 0.25, 0.9));
                    for _ in 0..24 {
                        let v = spray.c.any() * (3.0 + spray.r() * 6.0) + Vec3::Y * 2.0;
                        let (size, life) = (0.05 + 0.05 * spray.r(), 1.5 + spray.r() * 2.0);
                        spray.bit(*p, mat::MUSCLE, v, size, life);
                    }
                }
                look.shake_at(*p, if *burst { 0.9 } else { 0.12 });
            }
            Ev::Fell { at, m, bulk } => {
                let foot = view.sim.soil.on(*at);
                let puff = powder(*m);
                if *bulk > 0.26 {
                    // la polvere sta dove il pezzo ha toccato, non nel suo mezzo; chi si ferma su un tetto non la fa a terra
                    let (r, puff) = (0.5 + 2.6 * bulk, puff.with_w(0.9 * puff.w));
                    if at.y - foot.y < 3.0 {
                        spray.c.fallout(foot, r, puff);
                    } else {
                        spray.c.haze(*at, r, puff);
                    }
                } else {
                    spray.dust(foot + Vec3::Y * 0.1, 3, 1.4, 0.7, puff);
                }
                for _ in 0..(12.0 * bulk) as usize {
                    let v = spray.s() * (1.5 + 3.0 * bulk) + Vec3::Y * (1.5 + 2.5 * spray.r());
                    let (size, life) = ((0.03 + 0.07 * spray.r().powi(2)) * (0.7 + bulk), 1.0 + 1.4 * spray.r());
                    let from = foot + spray.s().with_y(0.1) * *bulk;
                    spray.bit(from, *m, v, size, life);
                }
                look.shake_at(*at, 0.55 * (bulk * bulk).min(1.0));
            }
            Ev::Dust(p, v) => {
                if *v >= 6.0 && spray.c.air.full() < 0.7 {
                    spray.c.fallout(*p, 0.35 + 0.12 * v, dust().with_w(0.55));
                }
                let n = (*v as usize).clamp(2, 14) / 2 + 1;
                spray.dust(*p, n, 1.2 + v * 0.16, 0.7, dust());
            }
            Ev::Draft { from, to, time, wide } => {
                let vel = (*to - *from) / time.max(0.05);
                // davanti all'obiettivo una lingua diventa un faro: lì solo polvere
                let eye = look.eye();
                let k = ((eye - *from).dot(vel) / vel.length_squared().max(0.01)).clamp(0.0, *time);
                let near = (*from + vel * k).distance(eye) < 4.0;
                if !near {
                    let m = Cloud::plain(Kind::Gust, *from, vel, (*wide, wide * 0.5), *time, vec4(1.0, 0.95, 0.82, 1.0));
                    spray.c.add(Mote { lay: Lay::Along(0.24), ..m });
                }
                // la terra che si porta via: nuvole che si stringono arrivando
                if !near && spray.r() < 0.8 {
                    let size = wide * (4.0 + 4.0 * spray.r());
                    let m = Cloud::plain(Kind::Smoke, *from, vel * 0.75, (size, size * 0.5), *time, dust().with_w(0.8));
                    spray.c.add(m);
                }
            }
            Ev::Thud(p, v) => {
                let k = (*v * 0.12).clamp(0.4, 1.6);
                if *v > 5.5 {
                    spray.c.surge(
                        view.sim.soil.on(*p),
                        1.6 + 2.6 * k,
                        0.45 + 0.35 * k,
                        1.1 + 0.5 * k,
                        dust().with_w(0.7),
                    );
                }
                spray.skirt(*p, 6 + (6.0 * k) as usize, 2.6 + 3.0 * k, 0.45 + 0.35 * k, dust());
                if *v > 6.0 {
                    let n = view.sim.soil.normal(*p);
                    spray.c.stamp(Kind::Crack, view.sim.soil.on(*p), n, 0.9 * k, 16.0, Vec4::ZERO);
                }
                look.shake_at(*p, v * 0.09);
            }
            Ev::Step(p, v) => {
                spray.dust(*p, if *v > 0.5 { 3 } else { 1 }, 0.8, 0.4, dust() * vec4(1.0, 1.0, 1.0, 0.6));
                look.shake_at(*p, v * 0.022);
            }
            Ev::Hurt => look.shake(0.9),
            Ev::Fire(at) => {
                for p in at.iter().step_by((at.len() / MAX_FLAMES).max(1)) {
                    if flames < MAX_FLAMES {
                        flames += 1;
                        let v = spray.s() * 0.25 + Vec3::Y * (0.5 + 0.8 * spray.r());
                        let (size, life) = (0.17 + spray.r() * 0.20, 0.40 + spray.r() * 0.35);
                        let at = *p + spray.s() * 0.05;
                        spray.c.fire(at, v, size, life, fire());
                        if spray.r() < 0.22 {
                            spray.c.soot(
                                at + Vec3::Y * 0.3,
                                v * 1.4,
                                0.35,
                                1.3,
                                soot() * vec4(1.0, 1.0, 1.0, 0.6),
                                0.25,
                            );
                        }
                        if spray.r() < 0.35 {
                            spray.c.embers(at, 0.1, 1, 1.8, spark() * 0.6);
                        }
                    }
                }
                if let Some(p) = at.first().filter(|_| lit < MAX_GLOWS) {
                    lit += 1;
                    spray.glow(*p + Vec3::Y * 0.4, 30_000.0 + 3_000.0 * at.len() as f32);
                }
            }
            Ev::Sparks(p, away) => {
                spray.c.sparks(*p, *away, 16, 11.0, 3.6, spark());
                spray.c.star(*p, 0.20, 0.05, vec4(5.0, 3.4, 1.6, 1.0));
            }
            Ev::Jet { player, to } => {
                let from = muzzle(&look, &view.sim, *player);
                let d = *to - from;
                let life = 0.40;
                // tanti sbuffi piccoli alla bocca che si allargano: un getto, non delle palle
                for k in 0..4 {
                    let v = d / life * (0.75 + 0.35 * spray.r()) + spray.s() * 0.45;
                    let size = 0.34 + 0.34 * spray.r();
                    let ahead = (k as f32 + spray.r()) * 0.010;
                    spray.c.fire(from + v * ahead, v * 1.7, size, life, fire());
                }
                if spray.r() < 0.4 {
                    spray.c.soot(from + d * 0.8, Vec3::Y * 1.2, 0.6, 1.2, soot() * vec4(1.0, 1.0, 1.0, 0.7), 0.4);
                }
                if lit < MAX_GLOWS {
                    lit += 1;
                    spray.glow(from + d * 0.6, 60_000.0);
                }
            }
            Ev::Blast(p) => {
                spray.blast(&view, *p, 1.0);
                look.shake_at(*p, 1.1);
            }
            Ev::Bolt(p) => {
                // scende a gomiti dalle nuvole, coi rami che si perdono; la luce del cielo la fa `day.rs`
                let hot = vec4(3.4, 3.6, 4.6, 1.0);
                let far = p.distance(look.cam.translation);
                let wide = 0.5 + far * 0.010;
                let (mut a, n) = (*p, 9);
                for k in 0..n {
                    let up = 9.0 + 3.0 * k as f32;
                    let side = spray.c.any().with_y(0.0) * up * 0.42;
                    let b = a + Vec3::Y * up + side;
                    spray.c.trace(Kind::Beam, a, b, wide * 0.16, 0.34, hot * 1.6);
                    spray.c.trace(Kind::Bolt, a, b, wide * 1.6, 0.42, hot * 0.55);
                    if k > 1 && k < n - 1 {
                        let c = b + (spray.c.any().with_y(-0.9).normalize_or(Vec3::NEG_Y) + side.normalize_or(Vec3::X) * 0.7) * up * 0.8;
                        spray.c.trace(Kind::Beam, b, c, wide * 0.07, 0.22, hot);
                    }
                    a = b;
                }
                spray.blast(&view, *p, 0.8);
                spray.c.glow(*p, 9.0, 0.35, hot * 0.35);
                spray.c.sparks(*p, Vec3::Y, 40, 9.0, 10.0, hot);
                look.shake_at(*p, 0.9);
            }
            Ev::Shove { at, dir } => {
                let foot = view.sim.soil.on(*at);
                spray.skirt(foot, 5, 5.0, 0.35, dust());
                spray.c.sparks(*at, *dir, 6, 5.0, 4.0, spark());
                look.shake_at(*at, 0.16);
            }
            Ev::Peel { at, dir, load, half } => {
                // i lembi si alzano ai due lati e ricadono, davanti schizza il bagnato
                let side = dir.cross(Vec3::Y).normalize_or(Vec3::X);
                for s in [-1.0, -0.6, -0.2, 0.2, 0.6, 1.0] {
                    let v = side * s * (1.2 + 1.4 * spray.r()) + Vec3::Y * (2.2 + 2.6 * load) + *dir * 3.0;
                    let (size, life) = (0.05 + 0.09 * load.max(0.4) * spray.r(), 0.5 + 0.5 * spray.r());
                    spray.bit(*at + side * s * *half * 0.95, mat::FILTH, v, size, life);
                }
                for s in [-0.7, 0.7] {
                    let d = (*dir + Vec3::Y).normalize_or(Vec3::Y);
                    spray.c.blood(*at + side * s * *half, d, 5, 4.0, rgb(BILE, 1.0));
                }
                let d = (*dir + Vec3::Y * 0.7).normalize_or(Vec3::Y);
                spray.c.blood(*at, d, 4 + (6.0 * load) as usize, 2.0 + 1.6 * load, rgb(BILE, 1.0));
                look.shake_at(*at, 0.03 + 0.05 * load);
            }
            Ev::Slam { at, dir } => {
                let (n, gold) = (view.sim.soil.normal(*at), vec4(3.4, 2.7, 1.3, 1.0));
                let side = dir.cross(Vec3::Y).normalize_or(Vec3::X);
                spray.c.flare(*at + Vec3::Y * 0.5, 1.5, 0.14, gold);
                spray.c.ring(*at + n * 0.12, n, 3.0, 0.30, gold * 0.8);
                spray.c.ring(*at + n * 0.10, n, 1.7, 0.18, vec4(3.0, 2.9, 2.6, 1.0));
                spray.c.trace(Kind::Beam, *at + Vec3::Y * 0.2 - side * 1.3, *at + Vec3::Y * 0.2 + side * 1.3, 0.16, 0.14, gold);
                spray.skirt(*at, 18, 7.0, 0.6, dust());
                spray.c.sparks(*at + n * 0.1, (n + *dir * 0.4).normalize_or(Vec3::Y), 34, 8.0, 7.0, spark());
                spray.light(*at + Vec3::Y, Color::srgb(1.0, 0.86, 0.5), 700_000.0, 0.22);
                look.shake_at(*at, 0.75);
                look.kick(0.05, 0.5);
            }
            Ev::Hurl { at, dir, load } => {
                spray.c.blood(*at, *dir, 24, 5.0 + 3.0 * load, rgb(BILE, 1.0));
                spray.skirt(*at, 8, 4.0, 0.5, dust());
                look.kick(0.0, 0.25 + 0.3 * load);
            }
            Ev::Splat { at, load } => {
                let (n, foot) = (view.sim.soil.normal(*at), view.sim.soil.on(*at));
                let dark = rgb(BILE, 1.0);
                for _ in 0..(30.0 + 40.0 * load) as usize {
                    let (d, speed) = (spray.c.any(), 3.5 + 6.0 * spray.r());
                    spray.c.blood(*at, (d + Vec3::Y * 0.5).normalize_or(Vec3::Y), 1, speed, dark);
                }
                for _ in 0..8 + (14.0 * load) as usize {
                    let v = spray.c.any() * (3.0 + 4.0 * spray.r()) + Vec3::Y * 2.5;
                    let (size, life) = (0.05 + 0.10 * spray.r(), 0.9 + spray.r());
                    spray.bit(*at, mat::FILTH, v, size, life);
                }
                spray.c.stamp(Kind::Splat, foot, n, 0.9 + 1.4 * load, 20.0, dark);
                spray.c.ring(*at + n * 0.1, n, 1.6 + 2.0 * load, 0.24, vec4(0.9, 0.35, 0.28, 0.9));
                look.shake_at(*at, 0.3 + 0.5 * load);
            }
            Ev::Patch { at, streak } => {
                // ogni chiazza della serie brilla un po' di più della precedente
                let k = (*streak as f32 / 8.0).min(1.0);
                let (n, foot) = (view.sim.soil.normal(*at), view.sim.soil.on(*at));
                let clean = vec4(2.2 + 1.4 * k, 1.9 + 0.6 * k, 1.5 - 0.6 * k, 1.0);
                spray.c.star(foot + n * 0.2, 0.45 + 0.35 * k, 0.085, clean * 1.3);
                spray.c.ring(foot + n * 0.07, n, 1.1 + 1.3 * k, 0.26, clean);
                spray.c.embers(foot, 0.5, 10 + (22.0 * k) as usize, 2.6 + k, clean * 1.6);
                for _ in 0..10 {
                    // la chiazza salta in aria a brandelli
                    let v = spray.s() * 1.6 + Vec3::Y * (2.4 + 2.0 * spray.r());
                    let (size, life) = (0.03 + 0.05 * spray.r(), 0.4 + 0.3 * spray.r());
                    spray.bit(foot + Vec3::Y * 0.05, mat::FILTH, v, size, life);
                }
                look.shake(0.05 + 0.08 * k);
            }
            Ev::Steam { player, power } => {
                let p = &view.sim.players[*player];
                let from = p.pos + Vec3::Y * 1.0;
                let ahead = Quat::from_rotation_y(p.yaw) * Vec3::NEG_Z;
                let far = crate::sim::arms::reach(*power);
                for _ in 0..(12.0 + 34.0 * power) as usize {
                    // il freno dell'aria ferma lo sbuffo a un terzo della velocità iniziale
                    let v =
                        ahead * far * 3.2 * (0.25 + 0.75 * spray.r()) + spray.s() * vec3(1.0, 0.45, 1.0) * far * 1.1;
                    let (size, life) = (0.45 + 0.9 * spray.r() * (0.5 + power), 0.6 + 0.9 * spray.r());
                    spray.steam(from + ahead * 0.7, v, size, life);
                }
                spray.c.ring(from + ahead * 0.8, ahead, 0.8 + 1.4 * power, 0.22, vec4(1.6, 1.5, 1.3, 0.9));
                spray.c.star(from + ahead * 0.7, 0.4 + 0.7 * power, 0.07, muzzle_hue());
                spray.light(from + ahead, Color::srgb(1.0, 0.9, 0.75), 120_000.0 + 400_000.0 * power, 0.16);
                look.kick(0.02 + 0.05 * power, 0.3 + 0.5 * power);
            }
            Ev::Cut(p) => {
                // un taglio di luce di traverso, e le scintille lungo il filo
                let p0 = &view.sim.players[0];
                let turn = Quat::from_rotation_y(p0.yaw);
                let side = p0.kit.swing.as_ref().map_or(1.0, |s| -s.side);
                let a = turn * vec3(side, 0.18 * (spray.r() - 0.5), 0.0);
                spray.c.trace(Kind::Beam, *p - a * 0.75, *p + a * 0.75, 0.075, 0.10, vec4(3.6, 3.2, 2.6, 1.0));
                spray.c.sparks(*p, a, 9, 8.0, 3.0, spark());
                look.shake_at(*p, 0.20);
            }
            Ev::Bore { from, to } => {
                // il tubo d'aria che si porta via la folla: anelli larghi quanto uccide, e vapore strappato ai lati
                let d = *to - *from;
                let n = d.normalize_or(Vec3::NEG_Z);
                spray.c.trace(Kind::Beam, *from, *to, 0.34, 0.16, vec4(3.4, 1.7, 0.7, 0.8));
                spray.c.ring(*from + d * 0.5, n, 1.5, 0.20, vec4(1.5, 1.2, 0.9, 0.7));
                for k in 0..5 {
                    let v = spray.s() * 4.0 + n * 3.0;
                    spray.steam(*from + d * (k as f32 / 5.0) + v * 0.08, v, 0.42, 0.45);
                }
                let foot = view.sim.soil.on(from.lerp(*to, 0.5));
                if from.y - foot.y < 3.0 {
                    spray.skirt(foot, 2, 4.5, 0.35, dust());
                }
                look.shake_at(*to, 0.10);
            }
            Ev::Wing(p) => {
                spray.skirt(*p + Vec3::Y * 0.1, 11, 5.5, 0.55, dust());
                spray.c.ring(*p + Vec3::Y * 0.10, Vec3::Y, 1.9, 0.24, vec4(1.2, 1.1, 0.9, 0.7));
                look.shake(0.12);
            }
            Ev::Dash { at, way, clean } => {
                // l'aria si apre dietro: un anello di traverso alla strada e la polvere che resta indietro
                spray.c.ring(*at + Vec3::Y * 1.0 + *way * 0.6, *way, 1.7, 0.20, vec4(1.5, 1.4, 1.2, 0.6));
                for _ in 0..5 {
                    let side = vec3(spray.r() - 0.5, 0.2 * spray.r(), spray.r() - 0.5);
                    let (v, size) = (-*way * (3.0 + 4.0 * spray.r()) + side * 3.0, 0.5 + 0.4 * spray.r());
                    spray.c.smoke(*at + Vec3::Y * 0.3 + side, v, size, 0.40, dust().with_w(0.45));
                }
                look.lunge(0.30);
                if *clean {
                    // schivata all'ultimo: un lampo d'oro, che si riconosce anche con la coda dell'occhio
                    spray.c.ring(*at + Vec3::Y * 1.0, Vec3::Y, 3.6, 0.34, vec4(3.2, 2.3, 0.7, 0.9));
                    spray.c.sparks(*at + Vec3::Y, Vec3::Y, 14, 6.0, 5.0, spark());
                    look.lunge(0.18);
                }
            }
            Ev::Unfurl { at, dir } => {
                // il primo battito schiaccia l'aria a terra
                spray.c.surge(view.sim.soil.on(*at), 5.5, 0.7, 1.4, dust().with_w(0.6));
                spray.c.shock(*at + Vec3::Y, 5.0, 0.30, 0.7);
                spray.skirt(*at + Vec3::Y * 0.1, 8, 9.0, 0.75, dust());
                spray.c.ring(*at + Vec3::Y * 0.12, Vec3::Y, 3.4, 0.30, vec4(1.6, 1.4, 1.1, 0.8));
                spray.c.ring(*at + Vec3::Y * 1.1 + *dir, *dir, 2.0, 0.22, vec4(1.6, 1.5, 1.3, 0.7));
                look.shake(0.35);
            }
            Ev::Smash { at, dir, m } => {
                // la polvere si apre ai lati e resta dietro: chi vola deve vedere dove va
                let side = dir.cross(Vec3::Y);
                for k in 0..6 {
                    let s = if k % 2 == 0 { 1.0 } else { -1.0 };
                    let v =
                        side * s * (6.0 + 6.0 * spray.r()) + *dir * 6.0 * spray.r() + Vec3::Y * (0.3 + 2.0 * spray.r());
                    let (size, life) = (0.5 + 0.4 * spray.r(), 0.45 + 0.4 * spray.r());
                    spray.c.smoke(*at + side * s * 1.3, v, size, life, powder(*m) * vec4(1.0, 1.0, 1.0, 0.7));
                }
                spray.c.dustball(*at - *dir * 0.5, *dir * 2.5 + Vec3::Y * 0.6, 1.9, 2.6, powder(*m).with_w(0.8));
                spray.c.shock(*at, 4.0, 0.22, 0.6);
                spray.c.star(*at, 1.1, 0.06, vec4(2.6, 2.3, 1.9, 1.0));
                look.shake(0.40);
            }
            Ev::Crash { at, dir } => {
                let foot = view.sim.soil.on(*at);
                spray.c.surge(foot, 5.0, 0.9, 1.7, dust().with_w(0.8));
                spray.c.fallout(foot, 1.6, dust().with_w(0.8));
                spray.c.shock(*at, 6.0, 0.28, 0.9);
                spray.skirt(*at - Vec3::Y * 0.8, 8, 7.0, 0.9, dust());
                spray.c.ring(*at - *dir * 0.2, *dir, 2.4, 0.22, vec4(1.8, 1.6, 1.3, 0.9));
                spray.c.sparks(*at, -*dir, 22, 7.0, 6.0, spark());
                look.shake(1.0);
            }
            Ev::Purified(p) => {
                let gold = vec4(3.4, 2.2, 0.8, 1.0);
                spray.light(*p + Vec3::Y * 2.0, Color::srgb(1.0, 0.86, 0.55), 5_000_000.0, 1.2);
                spray.c.trace(Kind::Beam, *p, *p + Vec3::Y * 40.0, 2.4, 1.5, gold);
                for k in 0..3 {
                    let n = view.sim.soil.normal(*p);
                    spray.c.ring(*p + n * 0.15, n, 5.0 + 4.0 * k as f32, 0.6 + 0.35 * k as f32, gold);
                }
                spray.c.embers(*p + Vec3::Y * 0.3, 5.0, 120, 3.4, gold * 1.6);
                spray.c.surge(*p, 16.0, 1.6, 3.0, vapour().with_w(0.5));
                spray.c.shock(*p + Vec3::Y, 22.0, 0.7, 1.4);
                spray.skirt(*p, 10, 13.0, 1.3, vapour());
                look.shake_at(*p, 0.8);
            }
            Ev::Landed(p) => {
                spray.light(*p + Vec3::Y, Color::srgb(1.0, 0.86, 0.55), 2_000_000.0, 0.4);
                let n = view.sim.soil.normal(*p);
                spray.c.ring(*p + n * 0.1, n, 5.0, 0.40, vec4(2.2, 1.6, 0.8, 1.0));
                spray.c.surge(*p, 11.0, 1.6, 2.8, dust().with_w(0.8));
                spray.c.shock(*p + Vec3::Y, 14.0, 0.45, 1.2);
                spray.skirt(*p, 10, 12.0, 1.1, dust());
                spray.c.sparks(*p, Vec3::Y, 30, 8.0, 9.0, spark());
                spray.c.stamp(Kind::Crack, *p, n, 2.2, 30.0, vec4(3.0, 1.8, 0.6, 1.0));
                look.shake(1.0);
            }
            Ev::Miracle(s) => wonder(&mut spray, &mut look, &view, s),
            Ev::Hand(s) => palm(&mut spray, &mut look, s),
            Ev::Star(s) => star(&mut spray, &mut look, s),
            Ev::Ball(s) => boulder(&mut spray, &mut look, s),
            Ev::Organ(s) => organ(&mut spray, &mut look, s),
            Ev::Chariot(s) => chariot(&mut spray, &mut look, s),
            Ev::Lazarus(s) => lazarus(&mut spray, &mut look, s),
            Ev::Supplied(p) => {
                let gold = vec4(3.2, 2.0, 0.7, 1.0);
                spray.c.sparks(*p + Vec3::Y * 0.6, Vec3::Y, 24, 4.0, 4.0, gold * 2.0);
                spray.c.ring(*p + Vec3::Y * 0.1, Vec3::Y, 1.5, 0.3, gold);
            }
            Ev::Pet(p, ..) => {
                // poche faville d'oro che salgono piano
                spray.c.embers(*p + Vec3::Y * 0.15, 0.35, 5, 0.9, vec4(2.6, 1.8, 0.8, 1.0));
            }
            Ev::Ascend(p, who) => {
                // la luce la viene a prendere
                let (gold, k) = (vec4(3.4, 2.3, 0.9, 1.0), if who.is_some() { 1.0 } else { 0.45 });
                let foot = view.sim.soil.on(*p);
                spray.c.trace(Kind::Beam, foot, foot + Vec3::Y * 60.0, 0.85 * k, 2.6, gold * vec4(0.5, 0.5, 0.5, 0.55));
                spray.c.trace(Kind::Beam, foot, foot + Vec3::Y * 60.0, 0.30 * k, 1.5, gold);
                spray.c.ring(foot + Vec3::Y * 0.1, Vec3::Y, 2.4 * k, 0.55, gold);
                spray.c.star(*p, 1.1 * k, 0.10, gold * 1.3);
                spray.c.embers(*p, 0.7, (26.0 * k) as usize, 2.6, gold);
                spray.light(*p + Vec3::Y * 1.5, Color::srgb(1.0, 0.84, 0.5), 2_400_000.0 * k, 1.1);
                look.shake_at(*p, 0.12);
            }
            Ev::Spared(p) => {
                // il colpo si spegne in un velo d'oro
                spray.c.ring(*p, (look.cam.translation - *p).normalize_or(Vec3::Y), 0.75, 0.16, vec4(2.2, 1.5, 0.6, 0.7));
                spray.c.embers(*p, 0.4, 3, 0.9, vec4(2.6, 1.8, 0.8, 1.0));
            }
            Ev::Squish(p, _) => {
                // scoppia sotto il peso: schizzi tutto attorno, pezzi, ciuffi di pelo
                let red = rgb(GORE, 1.0);
                spray.gore(&view, *p, 1.9);
                for k in 0..7 {
                    let a = Vec2::from_angle(k as f32 * 0.9 + spray.r() * 0.6);
                    let q = view.sim.soil.on(*p + vec3(a.x, 0.0, a.y) * (1.2 + 1.9 * spray.r()));
                    let size = 0.45 + 0.7 * spray.r();
                    spray.c.stamp(Kind::Splat, q, view.sim.soil.normal(q), size, 24.0, red);
                    spray.c.blood(*p, vec3(a.x, 0.35, a.y).normalize(), 9, 7.5, red);
                }
                for k in 0..34 {
                    let v = spray.c.any() * (2.5 + spray.r() * 5.5) + Vec3::Y * 3.2;
                    let m = [mat::MUSCLE, mat::MUSCLE, mat::BONE, mat::PLASTER_C][k % 4];
                    let (size, life) = (0.05 + 0.08 * spray.r(), 2.0 + spray.r() * 3.0);
                    spray.bit(*p, m, v, size, life);
                }
                look.shake_at(*p, 0.8);
            }
            Ev::Bleat(..) | Ev::Flock(_) | Ev::Sound(..) | Ev::Label(_) | Ev::Note(_) | Ev::Dry => {}
        }
    }
}

/// Gli urti della Mano: terra che vola, onde, polvere alta.
fn palm(spray: &mut Spray, look: &mut Look, s: &crate::sim::hand::Sign) {
    use crate::sim::hand::{HARM, R, Sign, WAVE};
    let earth = dust() * vec4(1.05, 0.84, 0.62, 1.0);
    let gold = vec4(4.6, 2.9, 1.1, 1.0);
    match *s {
        Sign::Call { at } => {
            spray.c.ring(at + Vec3::Y * 0.1, Vec3::Y, HARM, 0.9, gold * 0.4);
            spray.c.embers(at + Vec3::Y, 5.0, 40, 3.0, gold);
            look.shake_at(at, 0.5);
        }
        Sign::Slam { at, dir } => {
            let up = Vec3::Y;
            spray.light(at + up * 4.0, Color::srgb(1.0, 0.84, 0.55), 26_000_000.0, 0.5);
            spray.c.glow(at + up * 2.0, 12.0, 0.18, vec4(2.4, 1.8, 1.0, 1.0));
            for k in 0..7 {
                // la luce del palmo scappa di lato, fra un dito e l'altro
                let a = (k as f32 + 0.6 * spray.r()) / 7.0 * TAU;
                let out = vec3(a.cos(), 0.30 + 0.35 * spray.r(), a.sin()).normalize();
                let (long, wide, life) = (13.0 + 8.0 * spray.r(), 1.1 + 0.7 * spray.r(), 0.40 + 0.35 * spray.r());
                spray.c.trace(Kind::Shaft, at + out * 3.0, at + out * long, wide, life, gold * 0.9);
            }
            // corona di terra che si alza attorno alle dita, e la polvere che corre via rasoterra. Solo sbuffi: un disco piatto
            // steso a terra, visto dagli occhi, sembrava una lastra
            spray.skirt(at, 26, 24.0, 1.8, earth);
            spray.c.eject(at, 21.0, 0.75, 1.9, earth.with_w(1.5));
            for k in 0..5 {
                // uno sbuffo fra un dito e l'altro
                let a = k as f32 / 5.0 * TAU + 0.3;
                let out = vec3(a.cos(), 0.0, a.sin());
                let r = 2.4 + 0.8 * spray.r();
                spray.c.dustball(at + out * 6.0 + up, out * 6.0 + up * 5.0, r, 1.8, earth.with_w(0.9));
            }
            spray.c.shock(at + up, WAVE * 1.5, 0.42, 1.2);
            for _ in 0..60 {
                let out = spray.s().with_y(0.0).normalize_or(dir);
                let v = out * (3.0 + 8.0 * spray.r()) + up * (6.0 + 9.0 * spray.r());
                let (size, life) = (0.10 + 0.75 * spray.r().powi(3), 1.8 + 1.4 * spray.r());
                let m = if spray.r() < 0.6 { mat::ROCK } else { mat::CONCRETE };
                spray.bit(at + out * 6.5 * R + up * 0.4, m, v, size, life);
            }
            spray.c.sparks(at + up * 0.5, up, 50, 13.0, 12.0, spark());
            look.shake(1.7);
        }
        Sign::Jab { at } => {
            // dodici al secondo: ognuno poco, tutti insieme tanto
            let up = Vec3::Y;
            spray.c.flare(at + up * 1.2, 3.4, 0.07, gold * 0.9);
            spray.c.ring(at + up * 0.3, up, 4.6, 0.24, gold * 0.35);
            spray.skirt(at, 8, 11.0, 1.1, earth);
            for _ in 0..7 {
                let out = spray.s().with_y(0.0).normalize_or(Vec3::X);
                let v = out * (2.0 + 6.0 * spray.r()) + up * (5.0 + 7.0 * spray.r());
                let (size, life) = (0.08 + 0.35 * spray.r().powi(3), 1.0 + 0.8 * spray.r());
                spray.bit(at + out * 1.6 + up * 0.3, mat::ROCK, v, size, life);
            }
            spray.c.sparks(at + up * 0.5, up, 12, 9.0, 9.0, spark());
            look.shake_at(at, 0.35);
        }
        Sign::Lift { at } => {
            spray.skirt(at, 16, 7.0, 1.9, earth);
            spray.c.embers(at + Vec3::Y * 2.0, 4.0, 50, 4.0, gold);
        }
    }
}

/// La Valanga che si crepa e si schianta: terra, pietra e polvere; di luce solo quella che le esce da dentro.
fn boulder(spray: &mut Spray, look: &mut Look, s: &crate::sim::avalanche::Sign) {
    use crate::sim::avalanche::Sign;
    let earth = dust() * vec4(1.0, 0.82, 0.62, 1.0);
    let gold = vec4(5.0, 3.1, 1.2, 1.0);
    let up = Vec3::Y;
    match *s {
        Sign::Crack { at, r } => {
            spray.skirt(at - up * r * 0.9, 16, 7.0, 1.5, earth);
            spray.c.sparks(at, up, 40, 9.0, 10.0, spark());
            look.shake_at(at, 0.5);
        }
        Sign::Break { at, r } => {
            spray.light(at + up * r, Color::srgb(1.0, 0.80, 0.48), 46_000_000.0, 0.45);
            spray.c.glow(at + up * 1.5, r * 2.6, 0.13, vec4(3.4, 2.5, 1.3, 1.0));
            for k in 0..9 {
                // la luce che la teneva insieme scappa fra un pezzo e l'altro
                let a = (k as f32 + 0.6 * spray.r()) / 9.0 * TAU;
                let out = vec3(a.cos(), 0.35 + 0.7 * spray.r(), a.sin()).normalize();
                let (long, wide, life) = (r * (2.2 + 1.6 * spray.r()), 0.7 + 0.6 * spray.r(), 0.30 + 0.25 * spray.r());
                spray.c.trace(Kind::Shaft, at + up + out * r * 0.5, at + up + out * long, wide, life, gold * 0.9);
            }
            // la corona di terra, alta quanto tre volte la palla, e l'onda che corre via
            let pale = vec4(0.34, 0.265, 0.185, 1.0);
            spray.c.eject(at, 25.0, 0.80, 2.6, pale.with_w(3.0));
            for k in 0..3 {
                let a = k as f32 / 3.0 * TAU;
                let fast = 15.0 + 4.0 * spray.r();
                spray.c.eject(at + vec3(a.cos(), 0.0, a.sin()) * r * 1.1, fast, 0.78, 2.2, pale.with_w(2.4));
            }
            spray.skirt(at, 30, 26.0, 2.1, earth);
            spray.c.surge(at, r * 4.6, r * 0.75, 3.0, pale.with_w(3.6));
            for k in 0..4 {
                let a = k as f32 / 4.0 * TAU + 0.4;
                let out = vec3(a.cos(), 0.0, a.sin());
                let big = r * (1.0 + 0.35 * spray.r());
                spray.c.dustball(at + out * r * 1.3 + up, out * 7.0 + up * 5.0, big, 3.6, pale.with_w(2.8));
            }
            for k in 0..46 {
                // la nuvola che resta: bassa e larga attorno, più alta in mezzo
                let a = k as f32 * 2.4;
                let out = vec3(a.cos(), 0.0, a.sin());
                let far = (k as f32 / 46.0).sqrt();
                let v = out * (4.0 + 15.0 * far) + up * (11.0 * (1.0 - far) + 2.5 + 3.0 * spray.r());
                let (size, life) = (r * (0.30 + 0.28 * spray.r()), 1.3 + 1.1 * spray.r());
                spray.c.smoke(at + out * r * 0.8 * far + up * 0.8, v, size, life, pale.with_w(0.95));
            }
            spray.c.shock(at + up, r * 7.0, 0.5, 1.5);
            for _ in 0..90 {
                let out = spray.s().with_y(0.0).normalize_or(Vec3::X);
                let v = out * (4.0 + 13.0 * spray.r()) + up * (6.0 + 13.0 * spray.r());
                let (size, life) = (0.10 + 0.55 * spray.r().powi(3), 2.0 + 1.6 * spray.r());
                let m = if spray.r() < 0.55 { mat::ROCK } else { mat::EARTH };
                spray.bit(at + out * r * 0.8 + up * 0.5, m, v, size, life);
            }
            spray.c.sparks(at + up, up, 70, 17.0, 14.0, spark());
            look.shake_at(at, 2.2);
        }
        Sign::Stone { at, r } => {
            let foot = at - up * r * 0.5;
            spray.skirt(foot, 10, 8.0, 0.9 + 0.5 * r, earth);
            spray.c.eject(foot, 8.0 + 2.5 * r, 0.5, 1.1, earth.with_w(1.2));
            for _ in 0..10 {
                let out = spray.s().with_y(0.0).normalize_or(Vec3::X);
                let v = out * (2.0 + 5.0 * spray.r()) + up * (4.0 + 6.0 * spray.r());
                let (size, life) = (0.08 + 0.3 * spray.r().powi(2), 1.2 + spray.r());
                spray.bit(foot + out * 0.5 + up * 0.3, mat::ROCK, v, size, life);
            }
            look.shake_at(at, 0.30 + 0.25 * r);
        }
    }
}

/// Il fumo degli scoppi sacri, prima della luce.
const SOOTY: Vec4 = vec4(0.20, 0.165, 0.14, 1.1);
fn star(spray: &mut Spray, look: &mut Look, s: &crate::sim::star::Sign) {
    use crate::sim::star::{R, Sign, WAVE};
    let earth = dust() * vec4(0.95, 0.78, 0.60, 1.0);
    let gold = vec4(6.0, 3.8, 1.5, 1.0);
    match *s {
        Sign::Call { at } => {
            spray.c.ring(at + Vec3::Y * 0.1, Vec3::Y, R, 0.9, gold * 0.3);
        }
        Sign::Slam { at, dir } => {
            let up = Vec3::Y;
            spray.light(at + up * 6.0, Color::srgb(1.0, 0.82, 0.52), 90_000_000.0, 0.9);
            spray.c.glow(at + up * 3.0, 26.0, 0.16, vec4(4.0, 3.2, 1.9, 1.0));
            spray.c.glow(at + up * 4.0, 13.0, 0.55, vec4(3.0, 1.6, 0.5, 1.0));
            for (r, life) in [(R, 0.22), (WAVE, 0.45), (WAVE * 1.7, 0.85)] {
                spray.c.ring(at + up * 0.6, up, r, life, vec4(0.85, 0.46, 0.16, 1.0));
            }
            spray.skirt(at, 20, 32.0, 2.4, earth);
            // la terra del cratere sale come una corona, in mezzo una palla d'oro, tre lobi bassi che la tengono larga alla base
            // e dopo un attimo la seconda vampa, che spinge su il cappello del fungo
            spray.c.eject(at, 20.0, 0.42, 1.9, earth.with_w(1.5));
            spray.c.gold = true;
            spray.c.fireball(at + up * 3.0, up * 9.0 + dir * 2.0, 8.0, 6.4, SOOTY);
            spray.c.fireball(at + up * 9.0, up * 7.0, 6.4, 6.8, SOOTY);
            spray.c.air.delay(0.22);
            for k in 0..3 {
                let a = k as f32 * TAU / 3.0 + 0.6;
                let d = vec3(a.cos(), 0.12, a.sin());
                spray.c.fireball(at + d * 3.4 + up * 1.2, d * 2.4, 4.8 + 0.5 * k as f32, 4.0, SOOTY);
            }
            spray.c.gold = false;
            spray.c.plume(at, (3.4, 5.6), 19.0, 7.5, SOOTY, 1.0);
            for k in 0..14 {
                // la stella va in pezzi: schegge ancora accese che ricadono lontano con la scia
                let a = k as f32 * 2.4 + spray.r();
                let v = vec3(a.cos(), 0.0, a.sin()) * (7.0 + 12.0 * spray.r()) + up * (15.0 + 11.0 * spray.r());
                let size = 0.28 + 0.34 * spray.r();
                spray.ember(at + up * 2.5, v, size, 3.4);
            }
            spray.c.surge(at, WAVE * 1.3, 3.2, 2.4, earth.with_w(0.8));
            spray.c.shock(at + up * 2.0, WAVE * 1.8, 0.5, 1.4);
            for k in 0..22 {
                let a = k as f32 * 2.4;
                let v = vec3(a.cos(), 0.25 + 0.9 * spray.r(), a.sin()) * (16.0 + 12.0 * spray.r());
                let (size, life) = (1.4 + 1.2 * spray.r(), 0.35 + 0.35 * spray.r());
                spray.c.fire(at + up * 2.0 + v * 0.05, v, size, life, gold * 0.45);
            }
            for _ in 0..110 {
                let out = spray.s().with_y(0.0).normalize_or(dir);
                let v = out * (6.0 + 14.0 * spray.r()) + up * (9.0 + 15.0 * spray.r());
                let (size, life) = (0.12 + 0.95 * spray.r().powi(3), 2.2 + 1.8 * spray.r());
                let m = if spray.r() < 0.7 { mat::ROCK } else { mat::COAL };
                spray.bit(at + out * 7.0 + up * 0.6, m, v, size, life);
            }
            spray.c.embers(at + up * 2.0, 8.0, 120, 11.0, gold);
            spray.c.sparks(at + up, up, 90, 24.0, 16.0, spark());
            look.shake(2.6);
        }
    }
}

fn organ(spray: &mut Spray, look: &mut Look, s: &crate::sim::organ::Sign) {
    use crate::sim::organ::{R, Sign};
    let gold = vec4(5.0, 3.1, 1.2, 1.0);
    match *s {
        Sign::Open { at } => {
            spray.c.embers(at + Vec3::Y * 0.8, 0.7, 30, 2.6, gold);
            spray.c.star(at + Vec3::Y, 0.7, 0.10, gold);
        }
        Sign::Shot { at, dir, .. } => {
            // la canna soffia da sotto e da sopra
            spray.light(at, Color::srgb(1.0, 0.80, 0.45), 1_600_000.0, 0.12);
            spray.c.star(at, 0.8, 0.07, gold);
            spray.c.sparks(at, dir, 16, 14.0, 4.0, gold);
            for k in 0..5 {
                let v = -dir * (3.0 + k as f32) + spray.s() * 0.8;
                spray.c.smoke(at - dir * 0.8, v, 0.5, 0.7, dust());
            }
            // chi lo porta sta mirando con la sua arma: niente rinculo della visuale
            look.shake(0.05);
        }
        Sign::Burst { at, k: big } => {
            let up = Vec3::Y;
            let earth = dust() * vec4(1.0, 0.82, 0.62, 1.0);
            spray.light(at + up, Color::srgb(1.0, 0.70, 0.34), 7_000_000.0, 0.28);
            spray.c.glow(at + up * 0.5, 4.2 * big, 0.12, vec4(3.4, 2.4, 1.2, 1.0));
            spray.c.ring(at + up * 0.3, up, R * big, 0.22, vec4(1.5, 1.0, 0.5, 1.0));
            for k in 0..5 {
                // le note si vedono: canne di luce di altezze diverse, che saltano su dal punto colpito
                let x = (k as f32 - 2.0) * 0.80 * big;
                let side = (at - look.eye()).cross(up).normalize_or(Vec3::X);
                let tall = [3.4, 5.6, 7.4, 4.6, 2.8][k] * (0.8 + 0.4 * spray.r()) * big;
                let foot = at + side * x - up * 0.2;
                spray.c.trace(Kind::Beam, foot, foot + up * tall, 0.36, 0.24 + 0.05 * k as f32, vec4(3.2, 1.7, 0.35, 1.0));
            }
            // le canne scoppiano una dopo l'altra: finché c'è posto una nuvola piena, poi solo la fiammata
            if spray.c.air.full() < 0.6 {
                spray.c.gold = true;
                spray.c.fireball(at + up * 0.8, up * 3.0, 1.9 * big, 1.5, SOOTY);
                spray.c.gold = false;
            }
            for _ in 0..6 {
                let v = spray.s() * 3.4 + up * (2.0 + 4.0 * spray.r());
                let (size, life) = (1.1 + 0.9 * spray.r(), 0.35 + 0.35 * spray.r());
                spray.c.fire(at + up * 0.5, v, size, life, fire());
            }
            spray.skirt(at, 12, 9.0 * big.sqrt(), 1.5 * big, earth);
            for _ in 0..12 {
                let out = spray.s().with_y(0.0).normalize_or(up);
                let v = out * (2.0 + 6.0 * spray.r()) + up * (5.0 + 7.0 * spray.r());
                let (size, life) = (0.08 + 0.3 * spray.r().powi(2), 1.2 + spray.r());
                spray.bit(at + up * 0.3, mat::ROCK, v, size, life);
            }
            look.shake_at(at, 0.8 * big.min(2.0));
        }
    }
}

fn chariot(spray: &mut Spray, look: &mut Look, s: &crate::sim::chariot::Sign) {
    use crate::sim::chariot::Sign;
    let gold = vec4(5.0, 3.1, 1.2, 1.0);
    let (at, dir, big) = match *s {
        Sign::Call { at, dir } => (at, dir, 1.0),
        Sign::Mount { at, dir } => (at, dir, 0.6),
        Sign::Leave { at, dir } => (at, dir, 0.8),
    };
    spray.light(at + Vec3::Y * 1.5, Color::srgb(1.0, 0.66, 0.30), 9_000_000.0 * big, 0.35);
    spray.c.embers(at + Vec3::Y, 1.6, (60.0 * big) as usize, 6.0, gold);
    for k in 0..20 {
        // le ruote accendono la terra in un cerchio
        let a = k as f32 / 20.0 * TAU;
        let v = vec3(a.cos(), 0.10, a.sin()) * (9.0 + 3.0 * spray.r()) * big;
        let (size, life) = ((0.9 + 0.6 * spray.r()) * big, 0.30 + 0.25 * spray.r());
        spray.c.fire(at + v * 0.08 + Vec3::Y * 0.3, v, size, life, fire());
    }
    spray.skirt(at, (22.0 * big) as usize, 9.0, 1.9, dust());
    for _ in 0..(16.0 * big) as usize {
        let v = dir * (4.0 + 7.0 * spray.r()) + spray.s() * 2.5 + Vec3::Y * 2.5;
        let (size, life) = (1.2 + spray.r(), 0.35 + 0.4 * spray.r());
        spray.c.fire(at + Vec3::Y * 0.6, v, size, life, fire());
    }
    look.shake_at(at, 1.2 * big);
}

/// Lazzaro: carne che si chiude con uno schiocco, passi pesanti, e alla fine tutto torna a terra.
fn lazarus(spray: &mut Spray, look: &mut Look, s: &crate::sim::lazarus::Sign) {
    use crate::sim::lazarus::Sign;
    let gold = vec4(5.0, 3.4, 1.5, 1.0);
    let blood = vec4(0.42, 0.02, 0.03, 1.0);
    let up = Vec3::Y;
    match *s {
        Sign::Call { at, h } => {
            spray.light(at + up, Color::srgb(1.0, 0.86, 0.62), 1_500_000.0 * h, 0.5);
            spray.c.embers(at, 0.5 * h, 40, 3.0, gold);
        }
        Sign::Join { at } => {
            spray.c.blood(at, up, 7, 3.0, blood);
            spray.c.star(at, 0.35, 0.06, gold);
        }
        Sign::Up { at, h } => {
            spray.light(at + up * h * 0.7, Color::srgb(1.0, 0.86, 0.60), 3_000_000.0 * h, 0.35);
            spray.c.star(at + up * h * 0.95, 0.5 * h, 0.14, gold);
            // una luce dall'alto cade su chi si rialza
            spray.c.trace(Kind::Shaft, at, at + up * 9.0 * h, 0.75 * h, 1.3, gold * 0.9);
            spray.c.ring(at + up * 0.2, up, 1.1 * h, 0.35, gold * 0.5);
            spray.skirt(at, (8.0 * h) as usize, 2.5 * h, 0.5 * h, dust());
            look.shake_at(at, 0.35 * h);
        }
        Sign::Step { at, h } => {
            spray.skirt(at, 4 + h as usize, 1.6, 0.16 * h, dust());
            look.shake_at(at, 0.05 * h);
        }
        Sign::Swing { .. } => {}
        Sign::Slam { at, r } => {
            spray.skirt(at, (10.0 * r) as usize, 4.5 * r, 0.8 * r, dust());
            spray.c.ring(at + up * 0.2, up, 1.3 * r, 0.22, vec4(1.6, 1.3, 0.8, 1.0));
            for _ in 0..(8.0 * r) as usize {
                let v = spray.s().with_y(0.0) * 3.0 * r + up * (3.0 + 5.0 * spray.r());
                let (size, life) = (0.06 + 0.2 * spray.r().powi(2), 0.8 + 0.6 * spray.r());
                spray.bit(at + up * 0.2, mat::ROCK, v, size, life);
            }
            look.shake_at(at, 0.5 * r);
        }
        Sign::Fall { at, h } => {
            let mid = at + up * h * 0.5;
            spray.light(mid, Color::srgb(1.0, 0.84, 0.56), 1_800_000.0 * h, 0.4);
            spray.c.embers(mid, 0.4 * h, 70, 5.0, gold);
            spray.c.blood(mid, up, (16.0 * h) as usize, 4.0, blood);
            spray.skirt(at, (8.0 * h) as usize, 5.0, 0.5 * h, dust());
        }
    }
}

/// Lampi, fiamme e pezzi dei miracoli; le forme che durano le disegna `miracle.rs`.
fn wonder(spray: &mut Spray, look: &mut Look, view: &View, s: &Sign) {
    let soil = &view.sim.soil;
    match *s {
        Sign::Cast { player } => {
            let p = &view.sim.players[player];
            let from = p.pos + Vec3::Y * 1.95;
            let gold = vec4(5.5, 3.4, 1.1, 1.0);
            spray.c.embers(from, 0.35, 26, 2.4, gold);
            spray.c.star(from, 0.55, 0.08, gold);
            spray.light(from, Color::srgb(1.0, 0.80, 0.45), 900_000.0, 0.16);
            look.kick(0.0, 0.45);
        }
        Sign::Parry { a, b, el } => {
            let at = a.lerp(b, (1.0 / a.distance(b).max(1.0)).min(1.0));
            let tone = tone(el);
            let d = (b - a).normalize_or(Vec3::Y);
            spray.c.sparks(at, d, 26, 12.0, 5.0, tone * 3.0);
            spray.c.star(at, 0.75, 0.09, tone * 1.6);
            spray.light(at, hue(el), 900_000.0, 0.14);
            look.shake_at(at, 0.35);
        }
        Sign::Hit { at, r, el, first } => element(spray, look, view, at, r, el, first),
        Sign::Curse { at, r, what } => {
            let c = super::miracle::sore(what).mix(&Color::WHITE, 0.15).to_linear();
            let tone = vec4(c.red, c.green, c.blue, 1.0) * 3.0;
            spray.c.embers(at + Vec3::Y * 0.8, r * 0.7, 40, 3.0, tone);
            spray.light(at + Vec3::Y * 1.5, super::miracle::sore(what), 1_200_000.0, 0.3);
            look.shake_at(at, 0.3);
        }
        Sign::Plague { .. } | Sign::Empty(_) => {}
    }
}
/// Il colore di un elemento, abbastanza acceso da fare luce.
pub fn tone(el: Element) -> Vec4 {
    let c = hue(el).to_linear();
    match el {
        Element::Fire => fire(),
        Element::Bolt => vec4(1.1, 2.3, 4.6, 1.0),
        Element::Light => vec4(3.6, 2.7, 1.2, 1.0),
        _ => vec4(c.red, c.green, c.blue, 1.0) * 1.5,
    }
}
/// Un elemento arriva in un punto; `first` è il colpo grosso, gli altri lo ripetono in piccolo.
fn element(spray: &mut Spray, look: &mut Look, view: &View, at: Vec3, r: f32, el: Element, first: bool) {
    let soil = &view.sim.soil;
    let (foot, n) = (soil.on(at), soil.normal(at));
    let ground = at.y - foot.y < 1.2;
    let tone = tone(el);
    // il segno a terra solo ogni tanto, o si coprono a vicenda
    let mark = ground && (first || spray.r() < 0.25);
    if first {
        spray.light(at + Vec3::Y * 1.2, hue(el), 2_400_000.0, 0.34);
        spray.c.star(at + Vec3::Y * 0.4, 0.9 + 0.5 * r, 0.085, tone * 1.4);
        look.shake_at(at, 0.25 + 0.2 * r);
    }
    let k = if first { 1.0 } else { 0.28 };
    let many = |n: f32| (n * k).ceil() as usize;
    let spot = |spray: &mut Spray| {
        let a = spray.r() * TAU;
        let d = spray.r().sqrt() * r * 0.8;
        at + vec3(a.cos() * d, 0.15, a.sin() * d)
    };
    match el {
        Element::Fire => {
            for _ in 0..many(16.0) {
                let p = spot(spray);
                let v = (p - at).with_y(0.0) * 1.6 + Vec3::Y * (1.5 + 4.0 * spray.r());
                let (size, life) = (0.40 + 0.50 * spray.r(), 0.32 + 0.38 * spray.r());
                spray.c.fire(p, v, size, life, tone);
            }
            for _ in 0..many(7.0) {
                let (p, up) = (spot(spray), Vec3::Y * (1.8 + 2.4 * spray.r()));
                let (size, life) = (0.6 + 0.6 * spray.r(), 1.0 + 1.1 * spray.r());
                spray.c.soot(p + Vec3::Y * 0.4, up, size, life, soot(), 0.7);
            }
            spray.c.embers(at, r, many(26.0), 3.4, spark());
            if mark {
                spray.c.stamp(Kind::Scorch, foot, n, r * 1.25, 16.0, tone);
            }
        }
        Element::Bolt => {
            spray.c.sparks(at + Vec3::Y * 0.1, Vec3::Y, many(34.0), 7.0, 9.0, tone * 2.4);
            if ground && first {
                spray.skirt(foot, 9, 6.0, 0.6, dust());
            }
            if mark {
                spray.c.stamp(Kind::Scorch, foot, n, r * 0.95, 12.0, tone);
                spray.c.stamp(Kind::Crack, foot, n, r * 1.2, 12.0, tone * 2.0);
            }
        }
        Element::Light => {
            spray.c.embers(at, r, many(44.0), 3.0, tone * 1.8);
            spray.c.glow(at + Vec3::Y * 0.6, r * 2.0, 0.40, tone * 0.5);
        }
        Element::Water => {
            for _ in 0..many(40.0) {
                let p = spot(spray);
                let out = (p - at).with_y(0.0) * 2.2;
                let up = Vec3::Y * (2.5 + 4.5 * spray.r());
                spray.splash(p, out + up, vec4(0.16, 0.40, 0.40, 1.0));
            }
            for _ in 0..many(8.0) {
                let (p, up) = (spot(spray), Vec3::Y * (0.8 + 1.4 * spray.r()));
                let size = 0.5 + 0.4 * spray.r();
                spray.c.smoke(p, up, size, 0.5, vec4(0.42, 0.56, 0.55, 0.50));
            }
            if mark {
                spray.c.stamp(Kind::Splat, foot, n, r * 1.1, 9.0, vec4(0.030, 0.060, 0.062, 1.0));
            }
        }
        Element::Acid => {
            for _ in 0..many(24.0) {
                let p = spot(spray);
                let out = (p - at).with_y(0.0) * 1.6;
                let up = Vec3::Y * (1.6 + 3.2 * spray.r());
                spray.splash(p, out + up, vec4(0.34, 0.52, 0.05, 1.0));
            }
            for _ in 0..many(9.0) {
                let (p, up) = (spot(spray), Vec3::Y * (0.6 + 1.2 * spray.r()));
                let (size, life) = (0.4 + 0.5 * spray.r(), 0.8 + 0.9 * spray.r());
                spray.c.smoke(p, up, size, life, vec4(0.24, 0.32, 0.06, 0.60));
            }
            if mark {
                spray.c.stamp(Kind::Splat, foot, n, r * 1.15, 12.0, vec4(0.22, 0.34, 0.03, 1.0));
            }
        }
        Element::Wind => {
            spray.skirt(foot, many(16.0), 9.0, 0.7, vec4(0.36, 0.30, 0.22, 0.55));
            for _ in 0..many(6.0) {
                let p = spot(spray);
                let v = (p - at).cross(Vec3::Y) * 4.0 + Vec3::Y * (3.0 + 4.0 * spray.r());
                let (size, life) = (0.5 + 0.4 * spray.r(), 0.5 + 0.4 * spray.r());
                spray.c.smoke(p, v, size, life, vec4(0.52, 0.48, 0.40, 0.45));
            }
        }
        Element::Rock | Element::Salt => {
            let (m, puff) = if el == Element::Rock { (mat::CONCRETE, dust()) } else { (mat::SALT, powder(mat::SALT)) };
            for _ in 0..many(24.0) {
                let p = spot(spray);
                let v = (p - at).with_y(0.0) * 3.0 + Vec3::Y * (2.0 + 4.5 * spray.r()) + spray.s();
                let (size, life) = (0.04 + 0.11 * spray.r().powi(2), 1.6 + 1.6 * spray.r());
                spray.bit(p, m, v, size, life);
            }
            spray.skirt(foot, many(15.0), 7.0, 0.8, puff);
            spray.dust(at, many(6.0), 2.0, 1.4, puff);
            if el == Element::Salt {
                spray.c.sparks(at, Vec3::Y, many(16.0), 5.0, 6.0, vec4(3.2, 3.0, 2.6, 1.0));
            }
            if mark {
                spray.c.stamp(Kind::Crack, foot, n, r * 1.5, 18.0, tone * 0.4);
            }
        }
    }
}
impl Spray<'_, '_, '_> {
    /// Una goccia grossa che non sporca di sangue.
    fn splash(&mut self, at: Vec3, vel: Vec3, color: Vec4) {
        let size = 0.018 + 0.045 * self.r().powi(2);
        self.c.add(Mote {
            kind: Kind::Drop,
            lay: Lay::Along(0.030),
            at,
            vel,
            // sotto la misura che macchia: la pozza la fa già il miracolo
            size: (size.min(0.0168), size),
            life: 1.4,
            age: 0.0,
            color,
            drag: 0.6,
            fall: 13.0,
            heat: 0.0,
            seed: 0.0,
        });
    }
}

/// Un mondo nuovo non eredita le schegge di quello vecchio.
pub fn sweep(
    mut cmd: Commands,
    view: Res<View>,
    old: Query<Entity, Or<(With<Bit>, With<Flash>)>>,
    mut epoch: Local<u32>,
) {
    if std::mem::replace(&mut *epoch, view.epoch) != view.epoch {
        old.iter().for_each(|e| cmd.entity(e).despawn());
    }
}

pub fn update(
    mut cmd: Commands,
    time: Res<Time>,
    view: Res<View>,
    look: Res<Look>,
    mut cloud: ResMut<Cloud>,
    mut bits: Query<(Entity, &mut Bit, &mut Transform, Option<&mut Trail>)>,
    mut flashes: Query<(Entity, &mut Flash, &mut PointLight, &mut Transform, Option<&Cooling>), Without<Bit>>,
) {
    let dt = time.delta_secs().min(0.05);
    for (e, mut b, mut t, trail) in &mut bits {
        b.age += dt;
        if b.age > b.life {
            cmd.entity(e).despawn();
            continue;
        }
        let k = b.age / b.life;
        b.vel.y -= 13.0 * dt;
        t.translation += b.vel * dt;
        let floor = view.sim.soil.at(t.translation) + b.size * 0.3;
        if t.translation.y < floor {
            t.translation.y = floor;
            b.vel = vec3(b.vel.x * 0.55, -b.vel.y * 0.32, b.vel.z * 0.55);
            b.spin *= 0.4;
            if b.vel.length() < 0.5 {
                b.vel = Vec3::ZERO;
                b.spin = Vec3::ZERO;
            }
        }
        if b.spin != Vec3::ZERO {
            t.rotate(Quat::from_scaled_axis(b.spin * dt));
        }
        t.scale = Vec3::splat(b.size * ((1.0 - k) * 4.0).min(1.0) * look.veil(t.translation));
        // la scia: uno sbuffo ogni tanto di strada, non di tempo, così è un filo e non una collana
        if let Some(mut next) = trail
            && k < 0.75
            && b.vel != Vec3::ZERO
        {
            let gap = (b.size * 1.5).max(0.07);
            next.0 += b.vel.length() * dt;
            for n in 0..((next.0 / gap) as usize).min(4) {
                let at = t.translation - b.vel.normalize_or(Vec3::Y) * (gap * n as f32);
                let (wide, v, long) = (b.size * (1.5 + cloud.r()), b.vel * 0.05 + cloud.s() * 0.18, cloud.r());
                if k < 0.26 {
                    cloud.fire(at, v, wide * 1.1, 0.12 + 0.12 * long, fire());
                }
                let tone = soot() * vec4(2.4, 2.4, 2.4, 0.42 * (1.0 - k));
                cloud.soot(at, v, wide * 2.4, 0.8 + 0.8 * long, tone, 0.5 * (1.0 - k * 3.0).max(0.0));
            }
            next.0 %= gap;
        }
    }
    for (e, mut f, mut l, mut t, cool) in &mut flashes {
        f.life += dt;
        if f.life >= f.max {
            cmd.entity(e).despawn();
        } else {
            let k = f.life / f.max;
            l.intensity = f.power * (1.0 - k).powi(2);
            if let Some(rise) = cool {
                t.translation.y += rise.0 * dt / f.max;
                // tremola come ciò che brucia
                l.intensity *= 1.0 + 0.22 * (f.life * 61.0).sin() * (f.life * 37.0).cos();
                l.color = Color::srgb(1.0, 0.86 - 0.52 * k.sqrt(), 0.62 - 0.55 * k.sqrt());
            }
        }
    }
}
