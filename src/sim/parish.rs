//! Chiesa, campanile e fienile: ogni zona ha i suoi. Qui stanno le misure, e le usano sia i cubetti (qui sotto) sia la veste
//! (`view/works/church.rs`), se no ciò che si vede e ciò che si rompe non combaciano. Il seme 0 dà quelli approvati da Marco.
use super::home::Luck;
use super::model::{add, both, bx, cap};
use super::soil::lump;
use super::voxel::{Grid, mat};
use bevy::math::{Vec2, Vec3, vec2, vec3};
use std::f32::consts::TAU;

const PAINTS: [u8; 7] = [mat::PLASTER, mat::PLASTER_B, mat::PLASTER_C, mat::PLASTER_C, mat::PLASTER_D, mat::PLASTER_E, mat::PLASTER_F];

/// Un pezzo del profilo della facciata, da `x.0` a `x.1` dal mezzo in fuori: quanto è alto ai due capi.
#[derive(Clone, Copy, Debug)]
pub struct Step {
    pub x: (f32, f32),
    pub y: (f32, f32),
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Front {
    /// Segue il tetto, appena più alta.
    Gable,
    /// Un muro dritto: alto in mezzo, più basso ai lati.
    Screen,
    /// A capanna, con una vela in cima e la sua campanella.
    Sail,
}
#[derive(Clone, Copy, Debug)]
pub struct Church {
    /// Metà larghezza, e quante finestre per fianco.
    pub hx: f32,
    pub bays: i32,
    pub eave: f32,
    pub pitch: f32,
    pub front: Front,
    /// Raggio del rosone e a che altezza sta.
    pub rose: (f32, f32),
    /// Raggio esterno e altezza dell'abside tonda.
    pub apse: Option<(f32, f32)>,
    /// Metà larghezza delle finestre dei fianchi.
    pub light: f32,
    pub paint: u8,
}
impl Church {
    pub fn of(seed: u32) -> Church {
        let old = Church { hx: 5.6, bays: 5, eave: 7.968, pitch: 0.72, front: Front::Gable, rose: (1.35, 7.4), apse: Some((1.95, 5.0)), light: 0.5, paint: mat::PLASTER_C };
        if seed == 0 {
            return old;
        }
        let mut r = Luck(seed ^ 0x51ce, 0);
        let hx = r.of(&[4.6, 5.0, 5.4, 5.6, 6.0]);
        let eave = r.on(6.9, 9.0);
        let pitch = r.on(0.52, 0.92);
        // il rosone sta tra il portale e il colmo, senza toccare né l'uno né l'altro
        let radius = r.on(0.85, 1.45).min(hx * 0.24);
        let (lo, hi) = (4.95 + radius, eave + pitch * hx - 1.2 - radius * 1.5);
        Church {
            hx,
            bays: r.of(&[3, 4, 4, 5, 5, 6]),
            eave,
            pitch,
            front: r.of(&[Front::Gable, Front::Gable, Front::Screen, Front::Sail, Front::Sail]),
            rose: (radius, lo + (hi - lo).max(0.0) * r.on(0.25, 0.7)),
            apse: r.yes(0.75).then(|| (r.on(1.7, 2.5), r.on(4.4, eave - 2.0))),
            light: r.on(0.36, 0.62),
            // qualcuna è tutta di pietra
            paint: if r.yes(0.22) { mat::STONE } else { r.of(&PAINTS) },
        }
    }
    pub fn hz(&self) -> f32 {
        self.bays as f32 * 2.0 + 0.4
    }
    pub fn ridge(&self) -> f32 {
        self.eave + self.pitch * self.hx
    }
    pub fn slope(&self, x: f32) -> f32 {
        self.ridge() - self.pitch * x.abs()
    }
    /// Il mezzo di ogni finestra dei fianchi. I contrafforti stanno tra l'una e l'altra.
    pub fn lights(&self) -> Vec<f32> {
        (0..self.bays).map(|i| (i as f32 - (self.bays - 1) as f32 * 0.5) * 4.0).collect()
    }
    /// Dove sta la porta laterale: sotto il primo contrafforte dal fondo.
    pub fn side(&self) -> f32 {
        4.0 - self.bays as f32 * 2.0
    }
    /// Le finestre: da dove partono, e dove comincia l'arco.
    pub fn tall(&self) -> (f32, f32) {
        (self.eave - 4.168, self.eave - 0.968)
    }
    /// Il profilo di mezza facciata, dal mezzo al fianco.
    pub fn steps(&self) -> Vec<Step> {
        let (hx, top) = (self.hx, self.ridge());
        match self.front {
            Front::Gable => vec![Step { x: (0.0, hx), y: (top + 0.88, self.eave + 0.88) }],
            Front::Sail => vec![Step { x: (0.0, SAIL.0), y: (top + SAIL.1, top + SAIL.1) }, Step { x: (SAIL.0, hx), y: (self.slope(SAIL.0) + 0.88, self.eave + 0.88) }],
            Front::Screen => vec![Step { x: (0.0, hx * 0.56), y: (top + 0.55, top + 0.55) }, Step { x: (hx * 0.56, hx), y: (self.slope(hx * 0.56) + 0.80, self.slope(hx * 0.56) + 0.80) }],
        }
    }
    /// Fin dove sale la facciata in `x`.
    pub fn crest(&self, x: f32) -> f32 {
        let x = x.abs();
        let v = self.steps();
        let s = v.iter().find(|s| x <= s.x.1).unwrap_or(v.last().unwrap());
        s.y.0 + (s.y.1 - s.y.0) * ((x - s.x.0) / (s.x.1 - s.x.0)).clamp(0.0, 1.0)
    }
    /// Il fornice della vela: centro dell'arco, mezza larghezza, piede.
    pub fn sail(&self) -> Option<(f32, f32, f32)> {
        (self.front == Front::Sail).then(|| (self.ridge() + 1.75, 0.48, self.ridge() + 0.75))
    }
    pub fn plot(&self) -> (f32, f32) {
        (self.hx * 2.0 + 1.8, self.hz() * 2.0 + 3.2)
    }
    pub fn grid(&self) -> Grid {
        let (hx, hz, eave) = (self.hx, self.hz(), self.eave);
        let (lights, steps) = (self.lights(), self.steps());
        let deep = self.apse.map_or(1.0, |a| a.0 + 0.3);
        let (low, spring) = self.tall();
        let peak = self.crest(0.0);
        carve(vec3(-hx - 0.8, -1.0, -hz - deep), vec3(hx + 0.8, peak + 1.8, hz + 1.0), 0.25, |p| {
            let slope = self.slope(p.x);
            let x = p.x.abs();
            let outer = both(x - hx, p.z.abs() - hz);
            let inner = both(x - hx + 0.65, p.z.abs() - hz + 0.65);
            // la facciata sale sopra il tetto
            let top = if p.z > hz - 0.8 {
                steps.iter().map(|s| {
                    let t = ((x - s.x.0) / (s.x.1 - s.x.0)).clamp(0.0, 1.0);
                    both(p.y - s.y.0 - (s.y.1 - s.y.0) * t, both(s.x.0 - x, x - s.x.1 - if s.x.1 == hx { 1.0 } else { 0.0 }))
                }).fold(9.0, f32::min)
            } else {
                p.y - slope
            };
            let mut wall = both(both(outer, -inner), both(-1.0 - p.y, top * 0.8));
            let door = both(x - 1.35, p.y - 3.0).min(vec2(p.x, p.y - 3.0).length() - 1.35);
            wall = both(wall, -both(both(door, hz - 1.4 - p.z), -0.15 - p.y));
            let (r, up) = self.rose;
            let rose = vec2(p.x, p.y - up).length();
            let spokes = (p.x.atan2(p.y - up) * 4.0).cos().abs() * rose - 0.10;
            let eye = both(both(rose - r, hz - 1.4 - p.z), -(spokes.min(rose - 0.3)));
            wall = both(wall, -eye);
            if let Some((c, half, foot)) = self.sail() {
                let gap = both(both(x - half, p.y - c), foot - p.y).min(vec2(p.x, p.y - c).length() - half);
                wall = both(wall, -both(gap, hz - 1.4 - p.z));
            }
            // finestre alte sui fianchi, e una porta laterale
            let k = *lights.iter().min_by(|a, b| (p.z - **a).abs().total_cmp(&(p.z - **b).abs())).unwrap();
            let q = vec2(p.z - k, p.y);
            let tall = both(q.x.abs() - self.light, (q.y - (low + spring) * 0.5).abs() - (spring - low) * 0.5).min(vec2(q.x, q.y - spring).length() - self.light);
            wall = both(wall, -both(tall, hx - 1.4 - x));
            let side = both(both((p.z - self.side()).abs() - 0.9, p.y - 2.5), both(-0.15 - p.y, hx - 1.4 - x));
            wall = both(wall, -side);
            // abside tonda
            if let Some((r, high)) = self.apse {
                let q = vec2(p.x, p.z + hz);
                wall = wall.min(both(both((q.length() - r + 0.35).abs() - 0.35, p.z + hz), both(p.y - high, -1.0 - p.y)));
            }
            // contrafforti
            let m = lights.windows(2).map(|w| (w[0] + w[1]) * 0.5).min_by(|a, b| (p.z - a).abs().total_cmp(&(p.z - b).abs())).unwrap();
            let rib = both(both((p.z - m).abs() - 0.35, (x - hx - 0.1).abs() - 0.28), both(p.y - eave + 0.57, if m == self.side() { 3.0 } else { -1.0 } - p.y));
            let mut o = (mat::STONE, wall);
            if o.1 < 0.0 {
                let bare = lump(vec2(p.x + p.z, p.y) * 0.5, 12) * 0.7 + lump(vec2(p.x - p.z, p.y) * 1.8, 13) * 0.3;
                // tutta di pietra: a conci, o sopra le aperture cadrebbe
                o.0 = if self.paint == mat::STONE { mat::ASHLAR } else if p.y < 0.9 + bare || bare > 0.68 || rose < r + 0.4 && p.z > hz - 1.0 { mat::STONE } else { self.paint };
            }
            o = add(o, mat::CONCRETE, rib);
            o = add(o, mat::CONCRETE, both(both((p.z - hz).abs() - 0.35, (door - 0.25).abs() - 0.25), both(-1.0 - p.y, p.y - 4.8)));
            // capriate e tetto
            let beam = eave - 0.068;
            let truss = both((p.z - k).abs() - 0.18, both(inner - 0.3, (p.y - beam).abs() - 0.22));
            let king = both(both((p.z - k).abs() - 0.16, x - 0.18), both(beam - 0.1 - p.y, p.y - slope));
            // lunghe dieci metri: di legno comune cederebbero in mezzo appena nate
            o = add(o, mat::BEAM, truss);
            o = add(o, mat::BEAM, king);
            let over = both(x - hx - 0.6, both(p.z - hz + 0.6, -hz - 0.5 - p.z));
            let tile = 0.06 * (p.z * TAU / 0.6).cos();
            let flat = 1.0 / (1.0 + self.pitch * self.pitch).sqrt();
            o = add(o, mat::TILE, both(((p.y - slope) * flat - 0.2 - tile).abs() - 0.20, over));
            if o.1 > 0.0 {
                o = add(o, mat::WOOD_X, both(((p.y - slope) * flat + 0.10).abs() - 0.14, both(over, ((p.z + 40.0) % 1.6 - 0.8).abs() - 0.14)));
            }
            // croce sulla facciata
            o = add(o, mat::IRON, bx(p, vec3(0.0, peak + 0.52, hz - 0.35), vec3(0.13, 0.95, 0.13), 0.0));
            o = add(o, mat::IRON, bx(p, vec3(0.0, peak + 0.72, hz - 0.35), vec3(0.5, 0.13, 0.13), 0.0));
            // banchi
            if o.1 > 0.0 && p.z < hz - 3.9 && p.z > 5.9 - hz {
                let half = (hx - 1.45 - 1.1) * 0.5;
                let c = 1.1 + half;
                let z = (p.z + 40.0) % 1.7 - 0.85;
                let seat = both((p.y - 0.5).abs() - 0.10, z.abs() - 0.28).min(both((p.y - 0.75).abs() - 0.40, (z + 0.28).abs() - 0.09));
                let legs = both((x - c).abs() - half, both(z.abs() - 0.28, (p.y - 0.15).abs() - 0.4));
                let ends = both(((x - c).abs() - half + 0.1).abs() - 0.12, legs);
                o = add(o, mat::WOOD_X, both(seat, (x - c).abs() - half).min(ends));
            }
            o
        })
    }
}
/// La vela: mezza larghezza, e quanto sale sopra il colmo.
const SAIL: (f32, f32) = (1.15, 3.0);

#[derive(Clone, Copy, Debug)]
pub struct Belfry {
    /// Metà larghezza al piede, e quanto si stringe a ogni metro.
    pub foot: f32,
    pub taper: f32,
    /// I marcapiani sotto la cella.
    pub belts: i32,
    /// Quanto è alta la cuspide. Zero = terrazza coi merli.
    pub spire: f32,
    pub paint: u8,
    /// Pietra viva fino al primo marcapiano, o fino in cima.
    pub stone: bool,
    pub clock: bool,
}
impl Belfry {
    pub fn of(seed: u32) -> Belfry {
        if seed == 0 {
            return Belfry { foot: 2.5, taper: 0.012, belts: 3, spire: 4.45, paint: mat::PLASTER, stone: false, clock: false };
        }
        let mut r = Luck(seed ^ 0xbe11, 0);
        let belts = r.of(&[2, 3, 3, 4]);
        Belfry {
            foot: r.on(2.15, 2.5) + 0.15 * (belts - 2) as f32,
            taper: r.on(0.0, 0.016),
            belts,
            spire: if r.yes(0.28) { 0.0 } else { r.of(&[1.7, 3.2, 4.45, 6.0, 7.4]) },
            paint: r.of(&PAINTS),
            stone: r.yes(0.35),
            clock: r.yes(0.45),
        }
    }
    pub fn half(&self, y: f32) -> f32 {
        self.foot - self.taper * y
    }
    /// Quanto la cella sta più su (o più giù) di quella con tre marcapiani.
    pub fn lift(&self) -> f32 {
        5.2 * (self.belts - 3) as f32
    }
    /// Tutte le cornici: i marcapiani e quella in cima.
    pub fn rims(&self) -> Vec<f32> {
        (0..self.belts).map(|k| 5.4 + 5.2 * k as f32).chain([21.6 + self.lift()]).collect()
    }
    /// Dove sta l'orologio, sulla faccia davanti.
    pub fn dial(&self) -> Option<f32> {
        self.clock.then(|| 5.4 + 5.2 * (self.belts - 2) as f32 + 1.32)
    }
    /// Le feritoie, una ogni cinque metri fino alla cella.
    pub fn slits(&self) -> Vec<f32> {
        (0..6).map(|k| 4.0 + 5.0 * k as f32).filter(|y| *y < 14.5 + self.lift()).collect()
    }
    pub fn plot(&self) -> (f32, f32) {
        (self.foot * 2.0 + 0.6, self.foot * 2.0 + 0.6)
    }
    pub fn grid(&self) -> Grid {
        let l = self.lift();
        let r = self.foot + 0.6;
        let tip = if self.spire > 0.0 { self.spire + 1.4 } else { 1.6 };
        let (rims, slits) = (self.rims(), self.slits());
        let eave = 21.6 + l;
        carve(vec3(-r, -1.0, -r), vec3(r, eave + tip, r), 0.25, |p| {
            let half = self.half(p.y);
            let far = p.x.abs().max(p.z.abs());
            let shell = both(both(far - half, half - 0.7 - far), both(-1.0 - p.y, p.y - eave));
            // la cella delle campane: archi sui quattro lati
            let (u, v) = if p.x.abs() > p.z.abs() { (p.z, p.x) } else { (p.x, p.z) };
            let arch = both(u.abs() - 1.05, (p.y - 18.2 - l).abs() - 1.5).min(vec2(u, p.y - 19.7 - l).length() - 1.05);
            let mut wall = both(shell, -both(arch, half - 1.2 - v.abs()));
            let slit = slits.iter().map(|y| both(u.abs() - 0.22, (p.y - y).abs() - 0.7)).fold(9.0, f32::min);
            wall = both(wall, -both(both(slit, half - 1.2 - v.abs()), 3.5 - p.y));
            let door = both(both(p.x.abs() - 0.75, p.y - 2.4), both(-0.15 - p.y, half - 1.2 - p.z));
            wall = both(wall, -door);
            let mut o = (mat::ROCK, wall);
            if wall < 0.0 {
                let bare = lump(vec2(p.x + p.z, p.y) * 0.45, 22) * 0.65 + lump(vec2(p.x - p.z, p.y) * 1.6, 23) * 0.35;
                o.0 = if self.stone || p.y < 5.0 + 3.0 * bare || bare > 0.66 { mat::ROCK } else { self.paint };
            }
            // cornici
            for y in &rims {
                o = add(o, mat::CONCRETE, both(both(far - half - 0.22, half - 0.6 - far), (p.y - y).abs() - 0.22));
            }
            if self.spire > 0.0 {
                // cuspide a quattro falde
                let r = ((self.foot + 0.25) * (1.0 - (p.y - eave - 0.2) / (self.spire + 0.15))).max(0.0);
                let steep = self.spire / vec2(self.spire, self.foot).length();
                let roof = both(far - r, both(eave + 0.1 - p.y, p.y - eave - self.spire - 0.15)) * steep;
                // bassa e larga si reggerebbe solo piena
                o = add(o, mat::TILE, both(roof, -(roof + 0.45)));
                o = add(o, mat::IRON, cap(p, vec3(0.0, eave + self.spire - 0.15, 0.0), vec3(0.0, eave + self.spire + 1.15, 0.0), 0.12, 0.12));
                if self.spire < 3.0 && o.1 > 0.0 {
                    let rib = both((p.x.abs() - p.z.abs()).abs() * 0.7 - 0.16, both((p.y - eave - 0.05).abs() - 0.2, far - half + 0.3));
                    let king = both(p.x.abs().max(p.z.abs()) - 0.2, both(eave - p.y, p.y - eave - self.spire + 0.2));
                    o = add(o, mat::BEAM, rib.min(king));
                }
            } else {
                // terrazza coi merli
                let deck = both((p.y - eave - 0.05).abs() - 0.17, far - half + 0.3);
                o = add(o, mat::BEAM, deck);
                let wall = both(far - half - 0.12, half - 0.35 - far);
                let teeth = merlon(u, half);
                o = add(o, if self.stone { mat::ROCK } else { self.paint }, both(wall, both(eave - p.y, (p.y - eave - 0.65).min(both(p.y - eave - 1.35, teeth)))));
            }
            for y in &rims[..rims.len() - 1] {
                let plank = both((p.y - y).abs() - 0.13, both(far - half + 0.5, -both((p.x - 1.0).abs() - 0.6, (p.z - 1.0).abs() - 0.6)));
                o = add(o, mat::WOOD_X, plank);
            }
            if let Some(y) = self.dial() {
                o = add(o, mat::CONCRETE, both(vec2(p.x, p.y - y).length() - DIAL, (p.z - half).abs() - 0.14));
            }
            // la campana sta appesa a due travi che entrano nel muro di fianco agli archi, non sopra: lì cadrebbe
            let l = l + HUNG;
            let (y, reach) = ((p.y - 20.3 - l).abs() - 0.18, half - 0.4);
            o = add(o, mat::BEAM, both(y, both((p.z.abs() - 1.3).abs() - 0.16, p.x.abs() - reach)));
            o = add(o, mat::BEAM, both(y, both(p.x.abs() - 0.18, p.z.abs() - 1.3)));
            let b = vec2(p.x, p.z).length();
            let lip = 0.42 + 0.42 * ((20.0 + l - p.y) / 1.7).clamp(0.0, 1.0).powi(2);
            // di ferro nei conti: l'ottone lì è debole e non starebbe appeso. A vista resta di bronzo
            add(o, mat::IRON, both((b - lip + 0.05).abs() - 0.20, (p.y - 19.2 - l).abs() - 0.95).min(both(b - 0.45, (p.y - 20.12 - l).abs() - 0.22)))
        })
    }
}
/// Quanto la campana sta più su di `lift`.
pub const HUNG: f32 = 0.70;
pub const DIAL: f32 = 0.92;
/// Quanto `u`, lungo il muro, sta fuori dal merlo più vicino: cinque per lato, i due in fondo sugli spigoli.
pub fn merlon(u: f32, half: f32) -> f32 {
    let gap = half * 2.0 / 4.0;
    ((u / gap).round() * gap - u).abs() - 0.30
}

#[derive(Clone, Copy, Debug)]
pub struct Barn {
    /// Quante campate da quattro metri.
    pub bays: i32,
    pub hz: f32,
    pub eave: f32,
    pub pitch: f32,
    pub back: Back,
    /// I fianchi chiusi: a sinistra, a destra.
    pub shut: [bool; 2],
    /// Il fieno: dove, e metà larghezza.
    pub hay: (f32, f32),
    pub paint: u8,
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Back {
    /// Mattoni un sì e un no, fra due fasce intonacate.
    Lattice,
    Wall,
    /// Aperto: solo i pilastri.
    Open,
}
impl Barn {
    pub fn of(seed: u32) -> Barn {
        if seed == 0 {
            return Barn { bays: 3, hz: 3.6, eave: 5.112, pitch: 0.58, back: Back::Lattice, shut: [false; 2], hay: (-1.9, 3.6), paint: mat::PLASTER };
        }
        let mut r = Luck(seed ^ 0xba55, 0);
        let bays = r.of(&[2, 3, 3, 4]);
        let hx = bays as f32 * 2.0;
        let half = r.on(1.6, hx * 0.62);
        let back = r.of(&[Back::Lattice, Back::Lattice, Back::Wall, Back::Open]);
        Barn {
            bays,
            hz: r.of(&[3.2, 3.6, 4.0]),
            eave: r.on(4.5, 5.9),
            pitch: r.on(0.44, 0.74),
            back,
            shut: [r.yes(0.35), r.yes(0.35)],
            hay: (r.on(-1.0, 1.0) * (hx - half - 0.5), half),
            paint: r.of(&PAINTS),
        }
    }
    pub fn hx(&self) -> f32 {
        self.bays as f32 * 2.0
    }
    pub fn posts(&self) -> Vec<f32> {
        (0..=self.bays).map(|i| i as f32 * 4.0 - self.hx()).collect()
    }
    pub fn ridge(&self) -> f32 {
        self.eave + self.pitch * self.hz
    }
    pub fn slope(&self, z: f32) -> f32 {
        self.ridge() - self.pitch * z.abs()
    }
    /// La gelosia, dal basso all'alto.
    pub fn lattice(&self) -> (f32, f32) {
        (1.6, 1.6 + ((self.eave - 0.71 - 1.6) / 0.4).round() * 0.4)
    }
    /// Quanto è alto il fieno.
    pub fn heap(&self, x: f32, z: f32) -> f32 {
        self.eave - 1.81 - 0.8 * lump(vec2(x, z) * 0.7, 7) - 0.10 * (z + self.hz - 0.4).powi(2)
    }
    pub fn plot(&self) -> (f32, f32) {
        (self.hx() * 2.0 + 1.0, self.hz * 2.0 + 0.8)
    }
    pub fn grid(&self) -> Grid {
        let (hx, hz, eave) = (self.hx(), self.hz, self.eave);
        let flat = 1.0 / (1.0 + self.pitch * self.pitch).sqrt();
        let (lo, hi) = self.lattice();
        carve(vec3(-hx - 0.9, -1.0, -hz - 0.9), vec3(hx + 0.9, self.ridge() + 1.0, hz + 0.9), 0.20, |p| {
            let slope = self.slope(p.z);
            let px = (((p.x + hx) / 4.0).round() * 4.0 - hx).clamp(-hx, hx);
            let post = both(both((p.x - px).abs() - 0.46, (p.z.abs() - hz).abs() - 0.46), both(p.y - slope, -1.0 - p.y));
            let mut o = (mat::STONE, post);
            if self.back != Back::Open {
                let back = both(both((p.z + hz).abs() - 0.22, p.x.abs() - hx), both(p.y - slope, -1.0 - p.y));
                // muro a gelosia: mattoni un sì e un no
                let gaps = both(((p.x * 2.5).rem_euclid(1.0) - 0.5).abs() * 0.4 - 0.11, ((p.y * 2.5).rem_euclid(1.0) - 0.5).abs() * 0.4 - 0.11);
                o.1 = o.1.min(if self.back == Back::Lattice && (lo..hi).contains(&p.y) { both(back, -gaps) } else { back });
            }
            for (k, e) in [-1.0f32, 1.0].into_iter().enumerate().filter(|(k, _)| self.shut[*k]) {
                let _ = k;
                o.1 = o.1.min(both(both((p.x - e * hx).abs() - 0.22, p.z.abs() - hz), both(p.y - slope, -1.0 - p.y)));
            }
            o = add(o, mat::WOOD_X, both(both((p.y - eave + 0.362).abs() - 0.17, (p.z.abs() - hz).abs() - 0.18), p.x.abs() - hx - 0.2));
            // il colmo sta a più di tre metri dai pilastri: senza ritti in mezzo cadrebbe
            o = add(o, mat::WOOD_Z, both(both((p.x - px).abs() - 0.16, (p.y - eave + 0.312).abs() - 0.18), p.z.abs() - hz - 0.1));
            o = add(o, mat::WOOD, both(bx(p, vec3(px, 3.2, 0.0), vec3(0.16, 4.2 + self.ridge() - 7.2, 0.16), 0.0), p.y - slope));
            let over = both(p.x.abs() - hx - 0.6, p.z.abs() - hz - 0.7);
            let tile = 0.05 * (p.x * TAU / 0.45).cos();
            o = add(o, mat::TILE, both(((p.y - slope) * flat - 0.16 - tile).abs() - 0.16, over));
            o = add(o, mat::WOOD_X, both(((p.y - slope) * flat + 0.08).abs() - 0.12, both(over, ((p.z.abs() + 0.4) % 1.2 - 0.6).abs() - 0.12)));
            // dal muro dietro fin oltre la metà
            add(o, mat::HAY, both(both((p.x - self.hay.0).abs() - self.hay.1, (p.z + hz * 0.5 - 0.2).abs() - hz * 0.5 - 0.1), both(p.y - self.heap(p.x, p.z), -1.0 - p.y)))
        })
    }
}

fn carve(lo: Vec3, hi: Vec3, size: f32, f: impl Fn(Vec3) -> (u8, f32) + Sync) -> Grid {
    Grid::sculpt(lo, hi, size, |p| {
        let (m, d) = f(p);
        (if d < 0.0 { m } else { mat::AIR }, d)
    })
}
/// Un punto della facciata sta dentro il suo profilo? Sotto zero sì.
pub fn over(c: &Church, q: Vec2) -> f32 {
    q.y - c.crest(q.x)
}
