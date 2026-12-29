//! Case sempre diverse. Un numero dà un progetto: corpi di fabbrica, tetti, aperture, scale, balconi, crolli. Da qui li
//! leggono i cubetti (`form`), la veste (`view/house.rs`) e la sagoma lontana (`view/afar.rs`): chi aggiunge un pezzo lo
//! aggiunge qui, e gli altri tre lo sanno.
//!
//! Non sono pezzi a caso. Prima si sceglie il tipo di casa, poi le misure che quel tipo può avere, e ogni apertura si mette
//! solo dove il muro è libero e regge. Le case di una stessa zona hanno lo stesso `Dialect`: colori, pendenze e finestre
//! di un paese solo, che la partita dopo è un altro.
use super::flora::Kind;
use super::model::{add, both, bx, cap};
use super::soil::lump;
use super::voxel::{Grid, hash3, mat};
use bevy::math::{IVec3, Rect, Vec2, Vec2Swizzles, Vec3, vec2, vec3};
use std::cell::Cell;
use std::collections::HashMap;
use std::f32::consts::TAU;
use std::sync::Mutex;

pub const STOREY: f32 = 3.0;
/// Spessore dei muri.
pub const THICK: f32 = 0.42;
/// Quanto sporge il tetto: di lato e in gronda.
pub const OVER: Vec2 = Vec2::new(0.35, 0.55);
/// Una scala esterna: larghezza, quanti gradini, quanto è lungo ognuno, mezzo pianerottolo.
pub const FLIGHT: (f32, i32, f32, f32) = (1.1, 14, 0.25, 0.75);
pub const BALCONY: f32 = 0.95;
/// Quanto è alto il muretto di una terrazza.
pub const PARAPET: f32 = 0.95;

/// Un dado che dà sempre gli stessi numeri allo stesso seme.
pub(super) struct Luck(pub u32, pub i32);
impl Luck {
    pub fn f(&mut self) -> f32 {
        self.1 += 1;
        hash3(IVec3::new(self.1, 41, 7), self.0)
    }
    pub fn on(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.f()
    }
    pub fn yes(&mut self, p: f32) -> bool {
        self.f() < p
    }
    pub fn of<T: Copy>(&mut self, v: &[T]) -> T {
        v[((self.f() * v.len() as f32) as usize).min(v.len() - 1)]
    }
    /// Una misura a passi di un cubetto: i muri cadono sempre allo stesso modo nella griglia.
    fn size(&mut self, a: f32, b: f32) -> f32 {
        (self.on(a, b) / 0.4).round() * 0.4
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Cover {
    /// Due falde: il colmo corre lungo x.
    Gable,
    /// Una falda sola, bassa verso +z.
    Shed,
    /// Quattro falde.
    Hip,
    /// Terrazza col suo muretto.
    Flat,
}
/// Un corpo di fabbrica. Le sue misure sono in un sistema suo, girato di `turn` quarti di giro e centrato in `mid`.
#[derive(Clone, Copy, Debug)]
pub struct Wing {
    pub mid: Vec2,
    pub turn: u8,
    /// Metà lunghezza e metà profondità, al filo esterno dei muri.
    pub half: Vec2,
    pub floors: i32,
    pub cover: Cover,
    pub pitch: f32,
    pub paint: u8,
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Cut {
    Door,
    /// Arco grande a terra: portone di stalla, androne, portico.
    Gate,
    /// Arco di una loggia, col suo parapetto.
    Loggia,
    Window,
    /// Finestra con la testa tonda.
    Round,
    /// Finestrella di soffitta o feritoia: niente persiane.
    Slit,
    /// Portafinestra.
    French,
}
/// Un'apertura, sul lato `side` di un corpo: x lungo il muro visto da fuori, y da terra.
#[derive(Clone, Copy, Debug)]
pub struct Hole {
    pub wing: usize,
    pub side: u8,
    pub at: Rect,
    pub cut: Cut,
    /// Persiane aperte.
    pub open: bool,
}
impl Hole {
    /// Dove comincia la testa tonda.
    pub fn spring(&self) -> f32 {
        self.at.max.y - self.at.half_size().x
    }
    pub fn arched(&self) -> bool {
        matches!(self.cut, Cut::Gate | Cut::Loggia | Cut::Round)
    }
    /// Quanto `q` sta fuori dal buco: sotto zero ci sta dentro.
    pub fn gap(&self, q: Vec2) -> f32 {
        let (c, h) = (self.at.center(), self.at.half_size());
        let x = (q.x - c.x).abs() - h.x;
        match self.cut {
            // arco ribassato
            Cut::Door => both(both(x, q.y - 2.45), -0.15 - q.y).min(both((vec2(q.x - c.x, q.y - 1.75).length() - 0.98).max(q.y - 2.75), x)),
            _ if self.arched() => both(both(x, q.y - self.spring()), self.at.min.y - q.y).min((q - vec2(c.x, self.spring())).length() - h.x),
            _ => both(x, (q.y - c.y).abs() - h.y),
        }
    }
}
/// Un muro dentro un corpo, con la sua porta a ogni piano. `cross` = sta di traverso, a x fissa; se no a z fissa.
#[derive(Clone, Copy, Debug)]
pub struct Part {
    pub wing: usize,
    pub cross: bool,
    pub at: f32,
    pub door: f32,
}
/// Ciò che sta attaccato fuori: x lungo il muro, come per le aperture.
#[derive(Clone, Copy, Debug)]
pub enum Extra {
    /// Scala di pietra fino al primo piano: dov'è il pianerottolo, e da che parte scende.
    Stair { x: f32, down: f32 },
    /// Balcone: centro, piano, mezza larghezza.
    Balcony { x: f32, y: f32, half: f32 },
    /// Tettuccio di coppi sopra una porta.
    Canopy { x: f32, y: f32, half: f32 },
    /// Sperone di pietra, alto `y`.
    Buttress { x: f32, y: f32 },
    /// Rampicante: dove nasce, quanto è largo e quanto sale. Solo foglie.
    Ivy { x: f32, half: f32, y: f32 },
}

/// Il modo di costruire di una zona.
struct Dialect {
    paints: [u8; 4],
    shutters: [u8; 2],
    pitch: f32,
    /// Quanto spesso: finestre tonde, pietra a vista, cantonali, tetti a padiglione, logge e portici.
    round: f32,
    stone: f32,
    quoins: f32,
    hip: f32,
    arcade: f32,
    peel: f32,
}
impl Dialect {
    fn of(zone: u32) -> Dialect {
        let mut r = Luck(zone.wrapping_mul(2654435761) ^ 0x51, 0);
        use mat::*;
        let paints = r.of(&[
            [PLASTER, PLASTER_B, PLASTER_C, PLASTER],
            [PLASTER_C, PLASTER_F, PLASTER, PLASTER_C],
            [PLASTER_E, PLASTER, PLASTER_B, PLASTER_F],
            [PLASTER_D, PLASTER_C, PLASTER_F, PLASTER_B],
            [PLASTER_F, PLASTER_E, PLASTER_C, PLASTER_D],
        ]);
        Dialect {
            paints,
            shutters: r.of(&[[WOOD, WOOD], [GREEN, WOOD], [GREEN, GREEN], [BLUE, WOOD], [BLUE, GREEN]]),
            pitch: r.on(0.44, 0.60),
            round: r.of(&[0.05, 0.12, 0.35, 0.6]),
            stone: r.of(&[0.05, 0.12, 0.2, 0.45]),
            quoins: r.of(&[0.3, 0.7, 0.9]),
            hip: r.of(&[0.05, 0.2, 0.5]),
            arcade: r.of(&[0.08, 0.2, 0.4]),
            peel: r.on(-0.05, 0.05),
        }
    }
}

/// Il progetto di una casa.
#[derive(Clone, Debug)]
pub struct Design {
    pub wings: Vec<Wing>,
    pub holes: Vec<Hole>,
    pub parts: Vec<Part>,
    /// Passaggi fra un corpo e l'altro: scatole da togliere ai muri.
    pub ways: Vec<(Vec3, Vec3)>,
    /// Comignoli: il punto del tetto da cui escono.
    pub smoke: Vec<Vec3>,
    pub extras: Vec<(usize, u8, Extra)>,
    /// Di che materia sono le persiane; `None` = non ne ha.
    pub shutter: Option<u8>,
    pub quoins: bool,
    /// Fasce di pietra a ogni piano.
    pub course: bool,
    /// Quanto intonaco manca, rispetto al solito. A 1 è tutta pietra.
    pub peel: f32,
    /// Nata crollata: verso e punto del piano di rottura.
    pub fall: Option<(Vec3, Vec3)>,
    pub seed: u32,
    /// Quanto spazio occupa a terra.
    pub plot: Vec2,
}

impl Wing {
    pub fn eaves(&self) -> f32 {
        self.floors as f32 * STOREY + 0.2
    }
    pub fn ridge(&self) -> f32 {
        match self.cover {
            Cover::Flat => self.eaves() + PARAPET,
            Cover::Shed => self.eaves() + 2.0 * self.half.y * self.pitch,
            _ => self.eaves() + self.half.y * self.pitch,
        }
    }
    /// L'altezza del tetto, che oltre i muri continua a scendere. `p` nel sistema del corpo.
    pub fn roof(&self, p: Vec2) -> f32 {
        let (e, h) = (self.eaves(), self.half);
        match self.cover {
            Cover::Gable => e + (h.y - p.y.abs()) * self.pitch,
            Cover::Shed => e + (h.y - p.y) * self.pitch,
            Cover::Hip => e + (h.y - p.y.abs()).min(h.x - p.x.abs()) * self.pitch,
            Cover::Flat => e + PARAPET,
        }
    }
    /// Quanto sporge il tetto oltre i muri.
    pub fn over(&self) -> Vec2 {
        if self.cover == Cover::Hip { Vec2::splat(0.45) } else { OVER }
    }
    /// Le stanze di questo salgono più del tetto dell'altro?
    pub fn high_over(&self, o: &Wing) -> bool {
        self.eaves() > o.ridge()
    }
    /// Dal sistema della casa a quello del corpo.
    pub fn into(&self, p: Vec3) -> Vec3 {
        let (x, z) = (p.x - self.mid.x, p.z - self.mid.y);
        match self.turn {
            0 => vec3(x, p.y, z),
            1 => vec3(-z, p.y, x),
            2 => vec3(-x, p.y, -z),
            _ => vec3(z, p.y, -x),
        }
    }
    pub fn from(&self, p: Vec3) -> Vec3 {
        let (x, z) = match self.turn {
            0 => (p.x, p.z),
            1 => (p.z, -p.x),
            2 => (-p.x, -p.z),
            _ => (-p.z, p.x),
        };
        vec3(x + self.mid.x, p.y, z + self.mid.y)
    }
    /// Il lato che nella casa guarda verso `k`: 0 davanti (+z), 1 +x, 2 dietro, 3 -x.
    pub fn side(&self, k: u8) -> u8 {
        (k + 4 - self.turn) % 4
    }
    /// Metà di quanto è largo quel lato.
    pub fn wide(&self, side: u8) -> f32 {
        if side.is_multiple_of(2) { self.half.x } else { self.half.y }
    }
    /// Dal sistema del corpo a quello di un suo lato: x lungo il muro, y in alto, z in fuori.
    pub fn onto(&self, side: u8, p: Vec3) -> Vec3 {
        match side {
            0 => vec3(p.x, p.y, p.z - self.half.y),
            1 => vec3(-p.z, p.y, p.x - self.half.x),
            2 => vec3(-p.x, p.y, -p.z - self.half.y),
            _ => vec3(p.z, p.y, -p.x - self.half.x),
        }
    }
    pub fn off(&self, side: u8, p: Vec3) -> Vec3 {
        match side {
            0 => vec3(p.x, p.y, p.z + self.half.y),
            1 => vec3(p.z + self.half.x, p.y, -p.x),
            2 => vec3(-p.x, p.y, -p.z - self.half.y),
            _ => vec3(-p.z - self.half.x, p.y, p.x),
        }
    }
    /// Fin dove sale il muro di quel lato, in `x`.
    pub fn top(&self, side: u8, x: f32) -> f32 {
        let p = self.off(side, vec3(x, 0.0, 0.0));
        self.roof(vec2(p.x, p.z))
    }
    /// Quanto `p` (nel sistema del corpo) sta fuori dalle stanze e dalla soffitta.
    pub fn hollow(&self, p: Vec3, thick: f32) -> f32 {
        both(both(p.x.abs() - self.half.x + thick, p.z.abs() - self.half.y + thick), both(-1.0 - p.y, (p.y - self.roof(vec2(p.x, p.z))) * 0.88))
    }
    /// La vena del legno, che in un corpo girato gira anche lei.
    fn grain(&self, m: u8) -> u8 {
        match m {
            mat::WOOD_X if self.turn % 2 == 1 => mat::WOOD_Z,
            mat::WOOD_Z if self.turn % 2 == 1 => mat::WOOD_X,
            _ => m,
        }
    }
    /// I pali che reggono i solai troppo larghi: ogni quanto, se servono.
    pub fn posts(&self) -> bool {
        self.half.y * 2.0 > 5.7
    }
}

// ------------------------------------------------------------------- progetto

/// Di ogni casa della zona: `zone` sceglie il dialetto, `n` la casa.
pub fn house(zone: u32, n: u32) -> Kind {
    Kind::House((zone % 0xffff) << 12 | n & 0xfff)
}
pub fn farm(zone: u32, n: u32) -> Kind {
    Kind::Farm((zone % 0xffff) << 12 | n & 0xfff)
}

impl Design {
    /// Il progetto di una casa del borgo o di una cascina. Si fa una volta sola e resta.
    pub fn of(kind: Kind) -> Option<&'static Design> {
        if !matches!(kind, Kind::House(_) | Kind::Farm(_)) {
            return None;
        }
        thread_local!(static LAST: Cell<Option<(Kind, &'static Design)>> = const { Cell::new(None) });
        if let Some((k, d)) = LAST.get()
            && k == kind
        {
            return Some(d);
        }
        static ALL: Mutex<Option<HashMap<Kind, &'static Design>>> = Mutex::new(None);
        let mut all = ALL.lock().unwrap_or_else(|e| e.into_inner());
        let d = *all.get_or_insert_default().entry(kind).or_insert_with(|| {
            Box::leak(Box::new(match kind {
                Kind::House(id) => Design::house(id),
                Kind::Farm(id) => Design::farm(id),
                _ => unreachable!(),
            }))
        });
        LAST.set(Some((kind, d)));
        Some(d)
    }
    fn blank(seed: u32) -> Design {
        Design {
            wings: vec![],
            holes: vec![],
            parts: vec![],
            ways: vec![],
            smoke: vec![],
            extras: vec![],
            shutter: None,
            quoins: false,
            course: false,
            peel: 0.0,
            fall: None,
            seed: seed.wrapping_mul(31) % 90_000,
            plot: Vec2::ZERO,
        }
    }

    fn house(id: u32) -> Design {
        let say = Dialect::of(id >> 12);
        let mut r = Luck(id.wrapping_mul(747796405) ^ 0x9d2c, 0);
        let mut d = Design::blank(id);
        let paint = r.of(&say.paints);
        let pitch = say.pitch + r.on(-0.04, 0.04);
        let wing = |mid: Vec2, turn: u8, half: Vec2, floors: i32, cover: Cover| Wing { mid, turn, half, floors, cover, pitch: if cover == Cover::Shed { 0.30 } else { pitch }, paint };
        let hip = |r: &mut Luck| if r.yes(say.hip) { Cover::Hip } else { Cover::Gable };
        let luck = r.f();
        // davanti è +z, verso la via
        let mut arcade = r.yes(say.arcade);
        let mut grand = false;
        if luck < 0.24 {
            // in fila: il colmo segue la via
            let half = vec2(r.size(5.6, 9.2), r.size(7.0, 8.4)) * 0.5;
            let floors = r.of(&[1, 2, 2, 2, 3]);
            let cover = hip(&mut r);
            d.wings.push(wing(Vec2::ZERO, 0, half, floors, if half.x < half.y + 0.4 { Cover::Gable } else { cover }));
        } else if luck < 0.40 {
            // di testa: il timpano guarda la via
            let (wide, deep) = (r.size(5.6, 7.6), r.size(7.2, 8.8));
            d.wings.push(wing(Vec2::ZERO, 1, vec2(deep, wide) * 0.5, r.of(&[1, 2, 2, 3]), Cover::Gable));
        } else if luck < 0.58 {
            // una casa e il suo fianco più basso
            let (a, b, deep) = (r.size(5.2, 6.4), r.size(3.2, 4.4), r.size(7.0, 8.4));
            let e = if r.yes(0.5) { 1.0 } else { -1.0 };
            let floors = r.of(&[2, 2, 3]);
            let low = r.of(&[1, floors - 1]);
            let all = a + b - THICK;
            d.wings.push(wing(vec2(e * (all - a) * 0.5, 0.0), if r.yes(0.3) { 1 } else { 0 }, vec2(a, deep) * 0.5, floors, Cover::Gable));
            if d.wings[0].turn == 1 {
                d.wings[0].half = vec2(deep, a) * 0.5;
            }
            let short = r.size(deep * 0.6, deep);
            let slip = (deep - short) * 0.5 * r.of(&[-1.0, 1.0]);
            let c = vec2(-e * (all - b) * 0.5, slip);
            // la falda scende in fuori, verso la via, o è una terrazza a cui si esce dal piano di sopra
            let w = match r.f() {
                x if x < 0.30 => wing(c, 0, vec2(b, short) * 0.5, low, Cover::Flat),
                x if x < 0.65 => wing(c, if e > 0.0 { 3 } else { 1 }, vec2(short, b) * 0.5, low, Cover::Shed),
                _ => wing(c, 0, vec2(b, short) * 0.5, low, Cover::Gable),
            };
            d.wings.push(w);
        } else if luck < 0.70 {
            // a elle: un corpo lungo la via e uno di traverso, dello stesso tetto
            let (wide, deep) = (r.size(7.2, 9.2), r.size(5.2, 6.0));
            let (b, out) = (r.size(4.0, 4.8), r.size(2.0, 3.0));
            let front = if r.yes(0.6) { 1.0 } else { -1.0 };
            let e = if r.yes(0.5) { 1.0 } else { -1.0 };
            let floors = r.of(&[1, 2, 2]);
            d.wings.push(wing(vec2(0.0, -front * out * 0.5), 0, vec2(wide, deep) * 0.5, floors, Cover::Gable));
            // il traverso arriva fin sotto il colmo dell'altro, e i due tetti si incontrano in una conversa
            let long = deep * 0.5 + out;
            d.wings.push(wing(vec2(e * (wide - b) * 0.5, front * (deep + out - long) * 0.5), 1, vec2(long, b) * 0.5, floors, Cover::Gable));
        } else if luck < 0.78 {
            // casa torre
            let half = vec2(r.size(5.2, 6.0), r.size(5.2, 6.4)) * 0.5;
            let cover = if half.x + 0.1 < half.y { Cover::Gable } else { r.of(&[Cover::Hip, Cover::Hip, Cover::Flat, Cover::Shed]) };
            d.wings.push(wing(Vec2::ZERO, 0, half, r.of(&[3, 4]), cover));
            arcade = false;
        } else if luck < 0.87 {
            // con l'altana: una torretta che esce dal tetto
            let half = vec2(r.size(7.2, 9.2), r.size(7.0, 8.0)) * 0.5;
            let (floors, t) = (r.of(&[1, 2, 2]), r.size(3.2, 3.8) * 0.5);
            let e = vec2(r.of(&[-1.0, 1.0]), r.of(&[-1.0, 1.0, 1.0]));
            let high = floors + if floors == 1 { 1 } else { r.of(&[1, 1, 2]) };
            d.wings.push(wing((half - t) * e, 0, Vec2::splat(t), high, r.of(&[Cover::Hip, Cover::Hip, Cover::Flat])));
            d.wings.push(wing(Vec2::ZERO, 0, half, floors, Cover::Gable));
        } else if luck < 0.93 {
            // due case nate insieme e cresciute ognuna per conto suo
            let (a, b, deep) = (r.size(4.4, 5.6), r.size(4.4, 5.2), r.size(7.0, 8.2));
            let all = a + b - THICK;
            let floors = r.of(&[1, 2, 2]);
            d.wings.push(wing(vec2(-(all - a) * 0.5, 0.0), 0, vec2(a, deep) * 0.5, floors + 1, Cover::Gable));
            d.wings.push(wing(vec2((all - b) * 0.5, 0.0), 0, vec2(b, deep) * 0.5, floors, Cover::Gable));
            d.wings[1].paint = r.of(&say.paints);
            if r.yes(0.5) {
                d.wings.iter_mut().for_each(|w| w.mid.x *= -1.0);
            }
        } else {
            // palazzotto
            let half = vec2(r.size(9.6, 11.2), r.size(8.0, 8.8)) * 0.5;
            d.wings.push(wing(Vec2::ZERO, 0, half, r.of(&[2, 3, 3]), if r.yes(0.75) { Cover::Hip } else { Cover::Gable }));
            arcade |= r.yes(0.5);
            grand = true;
        }
        d.shutter = (!r.yes(0.12)).then(|| r.of(&say.shutters));
        d.quoins = r.yes(say.quoins) || grand;
        d.course = grand || r.yes(0.25);
        d.peel = if r.yes(say.stone) && !grand { 1.0 } else { say.peel + r.on(-0.10, 0.14) };
        let round = if r.yes(say.round) { Cut::Round } else { Cut::Window };
        d.dress(&mut r, arcade, round, 0.35);
        // una su cinque non ha retto
        if r.yes(0.20) {
            d.ruin(&mut r);
        }
        d.settle();
        d
    }
    /// Una cascina: lunga, spesso con la stalla sotto e il portico davanti.
    fn farm(id: u32) -> Design {
        let say = Dialect::of(id >> 12);
        let mut r = Luck(id.wrapping_mul(1664525) ^ 0x33a7, 0);
        let mut d = Design::blank(id + 77);
        let paint = r.of(&say.paints);
        let pitch = say.pitch;
        let wing = |mid: Vec2, turn: u8, half: Vec2, floors: i32, cover: Cover| Wing { mid, turn, half, floors, cover, pitch: if cover == Cover::Shed { 0.30 } else { pitch }, paint };
        let (wide, deep) = (r.size(13.6, 15.6), r.size(7.6, 8.4));
        let e = r.of(&[-1.0f32, 1.0]);
        match r.f() {
            x if x < 0.30 => d.wings.push(wing(Vec2::ZERO, 0, vec2(wide, deep) * 0.5, 2, r.of(&[Cover::Gable, Cover::Gable, Cover::Hip]))),
            // casa alta e stalla bassa
            x if x < 0.62 => {
                let a = r.size(6.8, 8.4);
                let b = wide - a + THICK;
                d.wings.push(wing(vec2(e * (wide - a) * 0.5, 0.0), 0, vec2(a, deep) * 0.5, r.of(&[2, 3]), Cover::Gable));
                d.wings.push(wing(vec2(-e * (wide - b) * 0.5, 0.0), 0, vec2(b, deep - 0.8) * 0.5, 1, Cover::Gable));
            }
            // con la colombaia
            _ => {
                let t = r.size(3.6, 4.2) * 0.5;
                d.wings.push(wing(vec2(e * r.on(0.0, wide * 0.5 - t), r.of(&[0.0, deep * 0.5 - t])), 0, Vec2::splat(t), 3, r.of(&[Cover::Hip, Cover::Hip, Cover::Shed])));
                d.wings[0].mid = (d.wings[0].mid / 0.4).round() * 0.4;
                d.wings.push(wing(Vec2::ZERO, 0, vec2(wide, deep) * 0.5, 2, Cover::Gable));
            }
        }
        d.shutter = r.yes(0.9).then(|| r.of(&say.shutters));
        d.quoins = r.yes(0.8);
        d.peel = if r.yes(say.stone) { 1.0 } else { say.peel + r.on(-0.06, 0.16) };
        let round = if r.yes(say.round * 0.5) { Cut::Round } else { Cut::Window };
        let arcade = r.yes(0.45);
        d.dress(&mut r, arcade, round, 0.6);
        d.settle();
        d
    }

    /// Libero dal resto della casa, e tutto dentro il suo muro?
    fn clear(&self, w: usize, side: u8, at: Rect) -> bool {
        let it = &self.wings[w];
        let wide = it.wide(side);
        if at.min.x < -wide + 0.55 || at.max.x > wide - 0.55 {
            return false;
        }
        if [at.min.x, at.max.x].iter().any(|x| at.max.y + 0.30 > it.top(side, *x)) || it.cover == Cover::Flat && at.max.y + 0.2 > it.eaves() {
            return false;
        }
        for (x, y) in [(at.min.x, at.min.y), (at.max.x, at.min.y), (at.min.x, at.max.y), (at.max.x, at.max.y), (at.center().x, at.center().y)] {
            let p = it.from(it.off(side, vec3(x, y, 0.35)));
            for (k, o) in self.wings.iter().enumerate() {
                let l = o.into(p);
                if k != w && l.x.abs() < o.half.x + 0.35 && l.z.abs() < o.half.y + 0.35 && y < o.roof(vec2(l.x, l.z)) + 0.35 {
                    return false;
                }
            }
        }
        let pad = |r: &Rect, m: f32| Rect::from_corners(r.min - m, r.max + m);
        if self.holes.iter().any(|h| (h.wing, h.side) == (w, side) && !pad(&h.at, 0.28).intersect(at).is_empty()) {
            return false;
        }
        self.extras.iter().filter(|e| (e.0, e.1) == (w, side)).all(|(_, _, e)| {
            let r = match *e {
                Extra::Stair { x, down } => {
                    let (a, b) = (x - down * FLIGHT.3, x + down * (FLIGHT.3 + FLIGHT.1 as f32 * FLIGHT.2));
                    // si può aprire una finestra sopra la rampa, non dietro
                    Rect::new(a.min(b), -1.0, a.max(b), 3.1)
                }
                Extra::Balcony { x, y, half } => Rect::new(x - half, y - 0.5, x + half, y + 0.02),
                Extra::Canopy { x, y, half } => Rect::new(x - half, y - 0.6, x + half, y + 0.5),
                Extra::Buttress { x, y } => Rect::new(x - 0.4, -1.0, x + 0.4, y),
                Extra::Ivy { .. } => return true,
            };
            pad(&r, 0.05).intersect(at).is_empty()
        })
    }
    fn open(&mut self, w: usize, side: u8, at: Rect, cut: Cut, open: bool) -> bool {
        let good = self.clear(w, side, at);
        if good {
            self.holes.push(Hole { wing: w, side, at, cut, open });
        }
        good
    }

    /// Le aperture, i muri dentro e tutto ciò che sta attaccato fuori.
    fn dress(&mut self, r: &mut Luck, arcade: bool, round: Cut, rural: f32) {
        // il corpo principale è il più largo
        let area = |w: &Wing| w.half.x * w.half.y;
        let main = (0..self.wings.len()).max_by(|a, b| area(&self.wings[*a]).total_cmp(&area(&self.wings[*b]))).unwrap();
        let wings = self.wings.clone();
        let small = r.yes(0.3);
        let loggia = r.yes(0.16);
        let (tall, thin) = (r.on(0.62, 0.78), r.on(0.42, 0.52));
        // davanti e dietro del corpo principale per primi: lì vanno le porte
        for (w, k) in [(main, 0u8), (main, 2)].into_iter().chain((0..wings.len()).filter(|w| *w != main).flat_map(|w| [(w, 0), (w, 2)])) {
            let it = &wings[w];
            let side = it.side(k);
            let wide = it.wide(side);
            let n = ((wide * 2.0 - 0.9) / r.on(2.3, 2.9)).round().max(1.0) as i32;
            let step = (wide * 2.0 - 0.9) / n as f32;
            let at = |c: i32| (c as f32 + 0.5 - n as f32 * 0.5) * step;
            let front = k == 0;
            let gate = |x: f32| Rect::new(x - 1.05, -0.15, x + 1.05, 2.65);
            if front && w == main && arcade && wide > 2.6 {
                // portico: archi fitti, e la casa comincia due metri più dentro
                let m = ((wide * 2.0 - 0.7) / 2.75).floor().max(1.0) as i32;
                let gap = (wide * 2.0 - 0.7) / m as f32;
                for c in 0..m {
                    self.open(w, side, gate((c as f32 + 0.5 - m as f32 * 0.5) * gap), Cut::Gate, true);
                }
                let (cross, at) = match side {
                    0 => (false, it.half.y - 2.4),
                    1 => (true, it.half.x - 2.4),
                    2 => (false, 2.4 - it.half.y),
                    _ => (true, 2.4 - it.half.x),
                };
                self.parts.push(Part { wing: w, cross, at, door: r.on(-0.3, 0.3) * wide });
            } else {
                // a volte si sale da fuori
                let run = FLIGHT.3 * 2.0 + FLIGHT.1 as f32 * FLIGHT.2;
                if front && it.floors > 1 && wide * 2.0 > run + 0.9 && r.yes(rural * 0.6) {
                    let down = r.of(&[-1.0f32, 1.0]);
                    let x = -down * (wide - FLIGHT.3 - 0.45);
                    if self.clear(w, side, Rect::new(x - 0.6, 3.05, x + 0.6, 5.2)) && self.clear(w, side, Rect::new((x - down * 0.1).min(x + down * (run - FLIGHT.3)), 0.0, (x - down * 0.1).max(x + down * (run - FLIGHT.3)), 1.0)) {
                        // prima la porta in cima: con la scala già lì, il posto risulterebbe preso
                        self.open(w, side, Rect::new(x - 0.5, 3.05, x + 0.5, 5.2), Cut::French, true);
                        self.extras.push((w, side, Extra::Stair { x, down }));
                    }
                }
                // la porta sta in una colonna di finestre: la facciata resta in ordine
                if front || w == main || r.yes(0.4) {
                    let first = (r.f() * n as f32) as i32;
                    let big = r.yes(0.12 + rural * 0.35) && wide > 1.9;
                    for c in (0..n).map(|c| (c + first) % n) {
                        let x = at(c);
                        if big && self.open(w, side, gate(x), Cut::Gate, true) {
                            break;
                        }
                        if self.open(w, side, Rect::new(x - 0.85, -0.15, x + 0.85, 2.74), Cut::Door, true) {
                            let canopy = Rect::new(x - 1.2, 2.95, x + 1.2, 3.75);
                            if it.floors > 1 && r.yes(0.22) && canopy.min.x > -wide && canopy.max.x < wide && wings.len() == 1 {
                                self.extras.push((w, side, Extra::Canopy { x, y: 3.05, half: 1.15 }));
                            }
                            break;
                        }
                    }
                }
            }
            let top = it.floors - 1;
            for l in 0..it.floors {
                let y = l as f32 * STOREY;
                // sotto il tetto spesso ci sono finestre più basse
                let low = small && l == top && top > 0;
                let airy = loggia && front && l == top && l > 0 && w == main;
                // un balcone al centro, o su una finestra sola
                if front && l > 0 && !airy && r.yes(if l == 1 { 0.34 } else { 0.18 }) {
                    let c = if n % 2 == 1 { n / 2 } else { (r.f() * n as f32) as i32 };
                    let half = if n > 2 && r.yes(0.3) { step + 0.75 } else { r.on(0.95, 1.2) };
                    let room = Rect::new(at(c) - half, y - 0.45, at(c) + half, y + 2.3);
                    if self.clear(w, side, room) {
                        self.extras.push((w, side, Extra::Balcony { x: at(c), y, half }));
                        self.open(w, side, Rect::new(at(c) - 0.5, y + 0.06, at(c) + 0.5, y + 2.25), Cut::French, r.yes(0.8));
                    }
                }
                for c in 0..n {
                    let (x, open) = (at(c), r.yes(0.7));
                    // una murata, ogni tanto
                    if r.yes(if front { 0.07 } else { 0.22 }) {
                        continue;
                    }
                    let c = vec2(x, y + 1.75);
                    if airy {
                        self.open(w, side, Rect::new(x - 0.85, y + 0.95, x + 0.85, y + 2.6), Cut::Loggia, true);
                    } else if low {
                        self.open(w, side, Rect::from_center_half_size(c, vec2(0.34, 0.34)), Cut::Slit, true);
                    } else {
                        self.open(w, side, Rect::from_center_half_size(c, vec2(thin, tall)), round, open);
                    }
                }
            }
            // un occhio nel timpano
            let x = 0.0;
            if it.top(side, x) - it.eaves() > 1.2 {
                self.open(w, side, Rect::from_center_half_size(vec2(x, it.eaves() + 0.45), vec2(0.30, 0.34)), if round == Cut::Round { Cut::Round } else { Cut::Slit }, true);
            }
        }
        // sui fianchi, che in una fila non si vedono, poche feritoie
        for w in 0..wings.len() {
            for k in [1u8, 3] {
                let it = &wings[w];
                let side = it.side(k);
                let plain = r.yes(0.35) && it.wide(side) > 2.4;
                let x = r.on(-0.35, 0.35) * it.wide(side);
                for l in 0..it.floors {
                    let y = l as f32 * STOREY + 1.9;
                    if plain {
                        for s in [-0.45, 0.45] {
                            let c = vec2(s * it.wide(side), y - 0.15);
                            let open = r.yes(0.7);
                            self.open(w, side, Rect::from_center_half_size(c, vec2(thin, tall)), round, open);
                        }
                    } else if !r.yes(0.2) {
                        self.open(w, side, Rect::from_center_half_size(vec2(x, y), vec2(0.34, 0.45)), Cut::Slit, true);
                    }
                }
            }
        }
        // stanze: un muro in mezzo a chi è largo, e un passaggio fra un corpo e l'altro
        for (w, it) in wings.iter().enumerate() {
            let at = r.on(0.05, 0.16) * r.of(&[-1.0, 1.0]) * it.half.x * 2.0;
            let inside = |o: &Wing| {
                let p = o.into(it.from(vec3(at, 1.0, 0.0)));
                p.x.abs() < o.half.x && p.z.abs() < o.half.y
            };
            if it.half.x * 2.0 > 7.2 && !wings.iter().enumerate().any(|(k, o)| k != w && inside(o)) && !self.parts.iter().any(|p| p.wing == w && p.cross) {
                self.parts.push(Part { wing: w, cross: true, at, door: r.on(-0.1, 0.1) * it.half.y });
            }
        }
        if let [a, b] = wings[..] {
            // il centro del muro che hanno in comune
            let (la, ha) = (a.mid - flat(&a), a.mid + flat(&a));
            let (lb, hb) = (b.mid - flat(&b), b.mid + flat(&b));
            let within = la.cmpge(lb - 0.1).all() && ha.cmple(hb + 0.1).all();
            let (lo, hi) = (la.max(lb), ha.min(hb));
            let c = (lo + hi) * 0.5;
            let floors = if a.cover == Cover::Flat || b.cover == Cover::Flat { a.floors.max(b.floors) } else { a.floors.min(b.floors) };
            for l in 0..floors.min(a.floors.min(b.floors) + 1) {
                let y = l as f32 * STOREY;
                if within {
                    // la torretta sta dentro la casa: si entra dal lato che guarda il centro
                    let to = if (a.mid.x - b.mid.x).abs() > 0.2 { vec2(a.mid.x - flat(&a).x * (a.mid.x - b.mid.x).signum(), a.mid.y) } else { vec2(a.mid.x + flat(&a).x, a.mid.y) };
                    if l < b.floors {
                        self.ways.push((vec3(to.x, y + 1.15, to.y), vec3(0.6, 1.15, 0.75)));
                    }
                } else if (hi - lo).min_element() > 1.0 {
                    // il traverso di una elle: la porta sta nel muro del corpo lungo
                    let z = a.mid.y + (b.mid.y - a.mid.y).signum() * (flat(&a).y - THICK * 0.5);
                    self.ways.push((vec3(b.mid.x, y + 1.15, z), vec3(0.75, 1.15, 0.6)));
                } else if hi.x - lo.x < hi.y - lo.y {
                    self.ways.push((vec3(c.x, y + 1.15, c.y), vec3(0.6, 1.15, 0.75)));
                } else {
                    self.ways.push((vec3(c.x, y + 1.15, c.y), vec3(0.75, 1.15, 0.6)));
                }
            }
        }
        // comignoli, dove il tetto è suo
        for _ in 0..r.of(&[1, 1, 2]) {
            let w = (r.f() * wings.len() as f32) as usize % wings.len();
            let it = &wings[w];
            let q = vec2(r.of(&[-1.0, 1.0]) * r.on(0.35, 0.65) * it.half.x, r.of(&[-1.0, 1.0]) * r.on(0.12, 0.35) * it.half.y);
            let p = it.from(vec3(q.x, it.roof(q), q.y));
            let free = wings.iter().enumerate().all(|(k, o)| {
                let l = o.into(p);
                k == w || l.x.abs() > o.half.x + 0.5 || l.z.abs() > o.half.y + 0.5
            });
            if free && it.cover != Cover::Flat && self.smoke.iter().all(|s| s.distance(p) > 1.6) {
                self.smoke.push(p);
            }
        }
        // speroni contro i muri vecchi, e un rampicante
        for (w, k) in [(main, 2u8), (main, 1), (main, 3), (main, 0)] {
            let it = &wings[w];
            let (side, wide) = (it.side(k), it.wide(it.side(k)));
            if r.yes(0.10 + 0.15 * rural) {
                for s in [-1.0f32, 1.0] {
                    let (x, y) = (s * (wide - 0.75), r.on(2.0, 3.4));
                    if self.clear(w, side, Rect::new(x - 0.15, 0.0, x + 0.15, y)) {
                        self.extras.push((w, side, Extra::Buttress { x, y }));
                    }
                }
            }
            if r.yes(0.12) {
                let half = r.on(0.9, 1.9).min(wide - 0.5);
                let x = r.on(-1.0, 1.0) * (wide - half - 0.2);
                self.extras.push((w, side, Extra::Ivy { x, half, y: r.on(2.4, it.eaves().min(6.5)) }));
            }
        }
    }
    /// Un angolo della casa è venuto giù: si vedono i solai.
    fn ruin(&mut self, r: &mut Luck) {
        let (sx, sz) = (r.of(&[-1.0f32, 1.0]), r.of(&[-1.0f32, 1.0]));
        let high = self.wings.iter().map(|w| w.eaves()).fold(0.0, f32::max);
        let way = vec3(sx * r.on(0.35, 0.75), r.on(0.55, 0.85), sz * r.on(0.15, 0.60)).normalize();
        let (lo, hi) = self.bounds();
        let half = (hi - lo) * 0.5;
        let at = vec3(sx * half.x * r.on(0.15, 0.45), high * r.on(0.48, 0.70), 0.0) + vec3(lo.x + half.x, 0.0, lo.y + half.y);
        self.fall = Some((way, at));
        // un comignolo sull'orlo resterebbe per aria
        let smoke = std::mem::take(&mut self.smoke);
        self.smoke = smoke.into_iter().filter(|p| self.gone(*p + Vec3::Y).is_some_and(|g| g < -0.9)).collect();
    }
    fn bounds(&self) -> (Vec2, Vec2) {
        self.wings.iter().fold((Vec2::MAX, Vec2::MIN), |(lo, hi), w| (lo.min(w.mid - flat(w)), hi.max(w.mid + flat(w))))
    }
    /// Mette lo zero in mezzo a tutto ciò che tocca terra, e misura lo spazio che occupa.
    fn settle(&mut self) {
        let (mut lo, mut hi) = self.bounds();
        for (w, side, e) in &self.extras {
            let (a, b, z) = match *e {
                Extra::Stair { x, down } => (x - down * FLIGHT.3, x + down * (FLIGHT.3 + FLIGHT.1 as f32 * FLIGHT.2), FLIGHT.0),
                Extra::Buttress { x, .. } => (x - 0.35, x + 0.35, 0.7),
                _ => continue,
            };
            let it = &self.wings[*w];
            for x in [a, b] {
                let p = it.from(it.off(*side, vec3(x, 0.0, z)));
                (lo, hi) = (lo.min(vec2(p.x, p.z)), hi.max(vec2(p.x, p.z)));
            }
        }
        let mid = (lo + hi) * 0.5;
        let shift = vec3(mid.x, 0.0, mid.y);
        self.wings.iter_mut().for_each(|w| w.mid -= mid);
        self.ways.iter_mut().for_each(|w| w.0 -= shift);
        self.smoke.iter_mut().for_each(|s| *s -= shift);
        if let Some((_, p)) = &mut self.fall {
            *p -= shift;
        }
        self.plot = hi - lo + 0.5;
    }

    /// Nelle case nate crollate: quanto `p` sta oltre la rottura, in metri. Sotto zero la casa c'è ancora.
    pub fn gone(&self, p: Vec3) -> Option<f32> {
        let (way, at) = self.fall?;
        let bite = 0.9 * (lump(vec2(p.x + p.z, p.y) * 0.8, self.seed + 9) - 0.5) + 0.3 * (lump(vec2(p.x - p.z, p.y) * 2.5, 8) - 0.5);
        Some(way.dot(p - at) + bite)
    }
    /// `p` sta nelle stanze, non sulla pelle? `near` = quanto dista dalla faccia di fuori dei muri.
    pub fn indoors(&self, p: Vec3, near: f32) -> bool {
        self.wings.iter().any(|w| w.hollow(w.into(p), near) < 0.0)
    }
    pub fn high(&self) -> f32 {
        self.wings.iter().map(|w| w.ridge()).fold(0.0, f32::max)
    }

    // --------------------------------------------------------------- cubetti

    pub fn form(&self, p: Vec3) -> (u8, f32) {
        let mut o = (mat::STONE, 9.0f32);
        for (k, w) in self.wings.iter().enumerate() {
            let q = w.into(p);
            // lontano da questo corpo non serve guardarlo
            let far = (q.x.abs() - w.half.x).max(q.z.abs() - w.half.y).max(q.y - w.ridge());
            if far > 2.0 {
                o.1 = o.1.min(far - 1.0);
                continue;
            }
            let (mut walls, cover) = self.wing(k, w, q, p);
            // le stanze degli altri: chi viene prima le tiene, chi viene dopo ci si ferma contro
            let mut all = -9.0f32;
            for (j, v) in self.wings.iter().enumerate().filter(|(j, _)| *j != k) {
                let in_it = -v.hollow(v.into(p), THICK);
                all = all.max(in_it);
                if j < k {
                    walls.1 = both(walls.1, in_it);
                }
            }
            o = add(o, walls.0, walls.1);
            o = add(o, cover.0, both(cover.1, all));
        }
        for (w, side, e) in &self.extras {
            let it = &self.wings[*w];
            o = clasp(o, e, it.onto(*side, it.into(p)));
        }
        for c in &self.smoke {
            let c = *c + Vec3::Y * 0.75;
            o = add(o, mat::STONE, bx(p, c, vec3(0.38, 1.0, 0.32), 0.03));
            o = add(o, mat::TILE, bx(p, c + Vec3::Y * 1.1, vec3(0.50, 0.09, 0.44), 0.02));
        }
        if let Some(g) = self.gone(p) {
            o.1 = both(o.1, g);
        }
        o
    }
    /// Muri e solai di un corpo, e il suo tetto. `p` è nel sistema del corpo, `raw` in quello della casa.
    fn wing(&self, k: usize, w: &Wing, p: Vec3, raw: Vec3) -> ((u8, f32), (u8, f32)) {
        let (hx, hz, eaves) = (w.half.x, w.half.y, w.eaves());
        let slope = w.roof(vec2(p.x, p.z));
        let outer = both(p.x.abs() - hx, p.z.abs() - hz);
        let inner = both(p.x.abs() - hx + THICK, p.z.abs() - hz + THICK);
        let mut shell = both(both(outer, -inner), both(-1.0 - p.y, (p.y - slope) * 0.88));
        for part in self.parts.iter().filter(|x| x.wing == k) {
            let (x, z) = if part.cross { (p.x, p.z) } else { (p.z, p.x) };
            // fin sotto il tetto solo se il tetto ci arriva, se no fino alla soffitta
            let d = both(both((x - part.at).abs() - 0.2, inner), both(p.y - eaves, -1.0 - p.y));
            let y = p.y - (p.y / STOREY).floor().clamp(0.0, w.floors as f32 - 1.0) * STOREY;
            shell = shell.min(both(d, -both((z - part.door).abs() - 0.85, (y - 1.2).abs() - 1.25)));
        }
        for (c, h) in &self.ways {
            shell = both(shell, -bx(raw, *c, *h, 0.0));
        }
        let mut o = (w.paint, shell);
        // le aperture della parete più vicina
        let side = if (p.x.abs() - hx) > (p.z.abs() - hz) { if p.x > 0.0 { 1 } else { 3 } } else if p.z > 0.0 { 0 } else { 2 };
        let q = w.onto(side, p);
        let mut frame = false;
        let near = q.z > -1.2 && q.z < 0.8 && p.y < slope + 0.6;
        for h in self.holes.iter().filter(|h| near && (h.wing, h.side) == (k, side) && (q.x - h.at.center().x).abs() < h.at.half_size().x * 2.2 + 0.8) {
            let gap = h.gap(q.truncate());
            o.1 = both(o.1, -both(gap, -THICK - 0.35 - q.z));
            frame |= matches!(h.cut, Cut::Door | Cut::Gate | Cut::Loggia) && gap < 0.35;
            let (c, s) = (h.at.center(), h.at.half_size());
            if matches!(h.cut, Cut::Window | Cut::Round) {
                let sill = bx(vec3(q.x - c.x, q.y - h.at.min.y + 0.08, q.z), Vec3::ZERO, vec3(s.x + 0.16, 0.09, 0.14), 0.02);
                o = add(o, mat::CONCRETE, sill);
            }
            if h.cut == Cut::Window && self.shutter.is_some() {
                for e in [-1.0f32, 1.0] {
                    let x = c.x + e * if h.open { s.x * 1.6 } else { s.x * 0.5 };
                    let slat = 0.02 * (p.y * 28.0).sin();
                    let leaf = bx(vec3(q.x - x, q.y - c.y, q.z - 0.05), Vec3::ZERO, vec3(s.x * 0.5, s.y, 0.07 + slat), 0.01);
                    o = add(o, mat::WOOD, leaf);
                }
            }
        }
        // pietra allo zoccolo, agli spigoli e attorno alle porte; intonaco caduto a chiazze
        if o.0 == w.paint && o.1 < 0.0 {
            let bare = lump(vec2(p.x + p.z, p.y) * 0.75, self.seed + 5) * 0.65 + lump(vec2(p.x - p.z, p.y) * 2.2, 6) * 0.35 + self.peel;
            let quoin = self.quoins && (p.x.abs() - hx).abs().max((p.z.abs() - hz).abs()) < 0.62 + 0.2 * ((p.y * 2.0).floor() as i32 % 2) as f32;
            let frame = frame && q.z > -0.6;
            if p.y < 0.55 + 0.3 * bare || quoin || frame || bare > 0.70 {
                // le torri pesano: la pietra comune in basso si schiaccerebbe
                o.0 = if frame || w.floors > 3 { mat::ASHLAR } else if quoin { mat::CONCRETE } else { mat::STONE };
            }
        }
        // solai di legno sulle travi
        // basta il solaio più vicino
        {
            let y = ((p.y + 0.15) / STOREY).round().clamp(1.0, w.floors as f32) * STOREY - 0.05;
            let beam = both(((p.x + 40.0) % 1.3 - 0.65).abs() - 0.12, (p.y - y + 0.2).abs() - 0.14);
            let slab = both(beam.min((p.y - y).abs() - 0.10), inner - 0.12);
            // la botola della scala
            let hatch = both((p.x + hx - 1.5).abs() - 0.9, (p.z + hz - 1.6).abs() - 0.9);
            if o.1 > 0.0 {
                o = add(o, w.grain(mat::WOOD_Z), both(slab, -hatch));
            }
        }
        // i corpi profondi hanno una fila di pali in mezzo, o i solai cadrebbero
        if w.posts() && o.1 > 0.0 {
            let x = ((p.x / 2.6).round() * 2.6).clamp(-hx + 1.0, hx - 1.0);
            o = add(o, mat::WOOD, bx(p, vec3(x, eaves * 0.5 - 0.5, 0.0), vec3(0.21, eaves * 0.5 + 0.5, 0.21), 0.0));
            // a terra portano tutto: pilastri di pietra
            o = add(o, mat::ASHLAR, bx(p, vec3(x, 0.85, 0.0), vec3(0.30, 1.85, 0.30), 0.0));
        }
        if w.cover == Cover::Flat {
            // il battuto sopra l'ultimo solaio, e il copertino del muretto
            let deck = both((p.y - eaves - 0.02).abs() - 0.14, inner - 0.12);
            // su un'altana la botola sarebbe più di mezza terrazza: lì non c'è
            let deck = if hx.min(hz) > 2.6 { both(deck, -both((p.x + hx - 1.5).abs() - 0.9, (p.z + hz - 1.6).abs() - 0.9)) } else { deck };
            let cope = both((p.y - slope).abs() - 0.10, both(outer - 0.08, -inner - 0.08));
            return (o, add((mat::ASHLAR, deck), mat::CONCRETE, cope));
        }
        // coppi a file su tavole, che sporgono
        let run = p.y - slope;
        if run.abs() > 2.0 {
            return (o, (mat::TILE, run.abs() * 0.88 - 0.6));
        }
        let eave = w.over();
        let over = both(p.x.abs() - hx - eave.x, p.z.abs() - hz - eave.y);
        let tile = 0.05 * (p.x * TAU / 0.45).cos() + 0.03 * ((p.z.abs() * 2.2).fract() - 0.5);
        let mut top = (mat::TILE, both((run * 0.88 - 0.20 - tile).abs() - 0.15, over));
        if top.1 > 0.0 {
            let rafter = both(((p.x + 40.0) % 1.3 - 0.65).abs() - 0.10, (run * 0.88 + 0.08).abs() - 0.13);
            top = add(top, w.grain(mat::WOOD_Z), both(rafter, over + 0.1));
        }
        if w.cover == Cover::Gable {
            let r = w.ridge() + 0.32;
            top = add(top, mat::TILE, both(cap(p, vec3(-hx - 0.35, r, 0.0), vec3(hx + 0.35, r, 0.0), 0.17, 0.17), over));
        }
        (o, top)
    }
    pub fn grid(&self) -> Grid {
        let half = self.plot * 0.5;
        let out = self.extras.iter().any(|e| matches!(e.2, Extra::Balcony { .. } | Extra::Canopy { .. })) as i32 as f32;
        let high = self.high() + 2.6;
        // a passi interi: la griglia cade sempre uguale rispetto ai muri
        let x = ((half.x + 0.5 + out * 0.6) / 0.2).ceil() * 0.2;
        let z = ((half.y + 0.6 + out * 0.6) / 0.2).ceil() * 0.2;
        Grid::sculpt_quick(vec3(-x, -1.0, -z), vec3(x, high, z), 0.20, |p| {
            let (m, d) = self.form(p);
            (if d < 0.0 { m } else { mat::AIR }, d)
        })
    }
}
/// Metà ingombro di un corpo, nel sistema della casa.
fn flat(w: &Wing) -> Vec2 {
    if w.turn.is_multiple_of(2) { w.half } else { w.half.yx() }
}

/// Ciò che sta attaccato fuori, in cubetti. `q` è nel sistema della parete.
fn clasp(o: (u8, f32), e: &Extra, q: Vec3) -> (u8, f32) {
    match *e {
        Extra::Stair { x, down } => {
            let t = (q.x - x) * down;
            let end = FLIGHT.3 + FLIGHT.1 as f32 * FLIGHT.2;
            let step = (((t - FLIGHT.3) / FLIGHT.2).ceil().max(0.0) / FLIGHT.1 as f32).min(1.0);
            let body = both(both(-FLIGHT.3 - t, t - end), both(-0.1 - q.z, q.z - FLIGHT.0));
            add(o, mat::STONE, both(body, both(-1.0 - q.y, q.y - STOREY * (1.0 - step) - 0.04)))
        }
        Extra::Balcony { x, y, half } => {
            let slab = bx(q, vec3(x, y - 0.08, BALCONY * 0.5 - 0.15), vec3(half, 0.13, BALCONY * 0.5 + 0.15), 0.01);
            let o = add(o, mat::ASHLAR, slab);
            // la ringhiera: corrimano e ritti, il resto è della veste
            let edge = both(both((q.x - x).abs() - half, q.z - BALCONY), -both((q.x - x).abs() - half + 0.16, q.z - BALCONY + 0.16)).max(-0.05 - q.z);
            let post = ((q.x - x).abs() - half + 0.08).abs().max((q.z - BALCONY + 0.08).abs()) - 0.10;
            let rail = both(edge, (q.y - y - 0.95).abs() - 0.10).min(both(post, (q.y - y - 0.5).abs() - 0.5));
            add(o, mat::IRON, rail)
        }
        Extra::Canopy { x, y, half } => {
            let run = q.y - y - 0.45 + q.z * 0.45;
            let o = add(o, mat::TILE, both((run - 0.10).abs() - 0.12, both((q.x - x).abs() - half, (q.z - 0.45).abs() - 0.55)));
            let arm = both(((q.x - x).abs() - half + 0.25).abs() - 0.10, both((run + 0.10).abs() - 0.12, (q.z - 0.40).abs() - 0.50));
            add(o, mat::BEAM, arm)
        }
        Extra::Buttress { x, y } => {
            let deep = 0.25 + 0.42 * (1.0 - q.y / y).clamp(0.0, 1.2);
            add(o, mat::STONE, both(both((q.x - x).abs() - 0.35, both(-0.1 - q.z, q.z - deep)), both(-1.0 - q.y, q.y - y + q.z * 0.9)))
        }
        Extra::Ivy { .. } => o,
    }
}
