//! La pianta della zona: il disegno di fondo, e dove stanno le cose che servono. La usano il tavolo del deposito, la
//! mappa in partita e la bussola.
use super::icons::Icon;
use super::ui::{ALARM, BONE, COLD, GRACE, LAMP, SKY, Sign};
use crate::sim::arms::{SPARE_DRUM, SPARE_TANK};
use crate::sim::shift::Zone;
use crate::sim::{ARENA, World as Sim, nest::Nest};
use bevy::prelude::*;

/// Lato dell'immagine in pixel.
pub const SIDE: u32 = 512;

/// Nido ancora sporco.
pub const FOUL: Color = Color::srgb(1.0, 0.42, 0.34);

/// Un posto da raggiungere.
#[derive(Clone, Debug)]
pub struct Place {
    pub at: Vec3,
    pub icon: Icon,
    pub name: String,
    pub color: Color,
    /// Più vicino di così non serve più indicarlo.
    pub near: f32,
    /// Non resta niente da farci.
    pub done: bool,
    /// Sta solo sulla mappa finché non ci si avvicina a questi metri.
    pub seen: f32,
    /// Sulla mappa c'è sempre, anche da lontano.
    pub drawn: bool,
}

/// Da un punto della zona alla pianta: 0..1 da sinistra e dall'alto.
pub fn spot(p: Vec2) -> Vec2 {
    p / (2.0 * ARENA) + 0.5
}
/// Il nome di un nido da scrivere in mezzo a una frase o in un titolo.
pub fn nest_name(n: &Nest) -> String {
    let s = n.name();
    s[..1].to_string() + &s[1..].to_lowercase()
}

/// Tutto ciò che vale la pena indicare a chi gioca, durante un turno.
pub fn places(sim: &Sim) -> Vec<Place> {
    let Some(s) = &sim.shift else { return vec![] };
    let me = sim.players[0].pos;
    let mut out: Vec<Place> = sim
        .nests
        .iter()
        .filter(|n| !n.lone())
        .map(|n| Place {
            at: n.at,
            icon: n.kind.icon(),
            name: nest_name(n),
            color: if n.pure.is_some() { GRACE } else { FOUL },
            near: n.reach,
            drawn: false,
            done: n.pure.is_some(),
            seen: f32::MAX,
        })
        .collect();
    out.push(Place {
        at: sim.soil.on(vec3(s.zone.lift.x, 0.0, s.zone.lift.y)),
        icon: Icon::Lift,
        name: "Montacarichi".into(),
        color: SKY,
        near: 5.0,
        drawn: false,
        done: false,
        seen: f32::MAX,
    });
    // finché non se n'è montato nessuno, il pezzo più vicino si indica anche da lontano: insegna che esistono
    let bare = sim.players[0].halo.set.rounds.iter().all(|r| r.pieces().len() < 2);
    let first = sim.miracles.finds.iter().map(|f| f.at).min_by(|a, b| a.distance(me).total_cmp(&b.distance(me)));
    out.extend(sim.miracles.finds.iter().map(|f| Place {
        at: f.at,
        icon: f.gift.icon(),
        name: f.gift.name().into(),
        color: LAMP,
        near: 2.5,
        drawn: false,
        done: false,
        seen: if bare && Some(f.at) == first { f32::MAX } else { 45.0 },
    }));
    // a corto di colpi le casse si vedono da più lontano
    let kit = &sim.players[0].kit;
    let short = kit.spare_tank * 3 < SPARE_TANK || kit.spare_drum * 3 < SPARE_DRUM;
    out.extend(sim.boxes.iter().filter(|b| !b.open).map(|b| Place {
        at: b.at,
        icon: if b.station { Icon::Drop } else { Icon::Crate },
        name: if b.station { "Stazione" } else { "Cassa di colpi" }.into(),
        color: BONE,
        near: 2.5,
        drawn: false,
        done: false,
        seen: match b.station {
            true => f32::MAX,
            false if short => 120.0,
            false => 45.0,
        },
    }));
    // dove sta per cadere la stazione: schiaccia chi ci sta sotto
    out.extend(sim.station.coming.map(|(at, _)| Place {
        at,
        icon: Icon::Drop,
        name: "Sta cadendo".into(),
        color: ALARM,
        near: 0.0,
        drawn: false,
        done: false,
        seen: f32::MAX,
    }));
    // i posti tra un nido e l'altro: tutti sulla mappa, sulla bussola solo quando si è in zona
    out.extend(s.zone.yards.iter().zip(&s.seen).map(|(y, been)| Place {
        at: sim.soil.on(vec3(y.0.x, 0.0, y.0.y)),
        icon: if *been { Icon::Check } else { Icon::Site },
        name: y.2.short().into(),
        color: if *been { COLD } else { BONE },
        near: 12.0,
        drawn: true,
        done: *been,
        seen: if *been { 0.0 } else { 130.0 },
    }));
    out
}
/// Ciò che una zona non ancora costruita fa già vedere.
pub fn plan(z: &Zone) -> Vec<(Vec2, Icon, Color)> {
    let nests = z.nests.iter().map(|n| (n.at, n.kind.icon(), FOUL));
    nests.chain([(z.lift, Icon::Lift, SKY), (z.land, Icon::Me, BONE)]).collect()
}

fn hash(x: i32, y: i32) -> f32 {
    let h = (x as u32).wrapping_mul(374761393) ^ (y as u32).wrapping_mul(668265263);
    let h = (h ^ (h >> 13)).wrapping_mul(1274126177);
    ((h ^ (h >> 16)) & 0xffff) as f32 / 65535.0
}

/// La pianta come immagine: terreno, curve delle colline, cantieri, nidi stanza per stanza.
pub fn draw(z: &Zone) -> Vec<u8> {
    let n = SIDE as i32;
    let metre = 2.0 * ARENA / n as f32;
    let mut px = vec![Vec3::ZERO; (n * n) as usize];
    let ground = vec3(30.0, 38.0, 34.0);
    for y in 0..n {
        for x in 0..n {
            let p = (vec2(x as f32, y as f32) + 0.5) * metre - ARENA;
            let mut c = ground * (0.92 + 0.16 * hash(x, y));
            // un riquadro ogni quaranta metri
            let g = ((p / 40.0 + 0.5).fract_gl() - 0.5).abs() * 40.0;
            if g.min_element() < metre * 0.55 {
                c = c * 1.45;
            }
            let high: f32 = z.hills.iter().map(|(at, w, h)| h * (1.0 - (at.distance(p) / w).min(1.0).powi(2))).sum();
            if high > 0.05 {
                c += Vec3::splat(9.0) * (high / 0.8).floor();
                if (high / 0.8).fract() < 0.16 {
                    c = vec3(88.0, 98.0, 86.0);
                }
            }
            px[(y * n + x) as usize] = c;
        }
    }
    let mut each = |at: Vec2, r: f32, f: &mut dyn FnMut(Vec2, &mut Vec3)| {
        let lo = ((at - r + ARENA) / metre).floor().as_ivec2().max(IVec2::ZERO);
        let hi = ((at + r + ARENA) / metre).ceil().as_ivec2().min(IVec2::splat(n - 1));
        for y in lo.y..=hi.y {
            for x in lo.x..=hi.x {
                f((vec2(x as f32, y as f32) + 0.5) * metre - ARENA, &mut px[(y * n + x) as usize]);
            }
        }
    };
    for (at, turn, _) in &z.yards {
        let q = Vec2::from_angle(*turn);
        for (k, off) in [vec2(-3.5, -2.5), vec2(3.0, 1.0), vec2(-1.0, 4.0)].into_iter().enumerate() {
            let (c, half) = (*at + q.rotate(off), [vec2(3.2, 0.8), vec2(1.2, 2.8), vec2(1.8, 1.4)][k]);
            each(c, 5.0, &mut |p, c2| {
                let l = Vec2::from_angle(-*turn).rotate(p - c).abs() - half;
                if l.max_element() < 0.0 {
                    *c2 = vec3(120.0, 122.0, 110.0);
                }
            });
        }
    }
    for s in &z.nests {
        let plan = s.kind.plan().turn(s.dir);
        let reach = plan.reach() + 3.0;
        // un bordo nero, più grosso in basso a destra come ogni contorno del gioco
        for (grow, shift, color) in
            [(1.4, vec2(0.7, 0.8), vec3(4.0, 5.0, 4.0)), (0.0, Vec2::ZERO, vec3(142.0, 40.0, 34.0))]
        {
            each(s.at, reach, &mut |p, c| {
                let d = plan.inside(p - s.at - shift).0;
                if d > -grow {
                    let deep = (d / 7.0).clamp(0.0, 1.0);
                    *c = if grow > 0.0 { color } else { color * (1.0 - 0.45 * deep) };
                }
            });
        }
    }
    px.iter().flat_map(|c| [c.x as u8, c.y as u8, c.z as u8, 255]).collect()
}
