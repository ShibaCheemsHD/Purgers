//! La pianta della zona: il disegno di fondo, e dove stanno le cose che servono. La usano il tavolo del deposito, la
//! mappa in partita e la bussola.
use super::icons::Icon;
use super::ui::{ALARM, BONE, COLD, GRACE, LAMP, SKY, Sign};
use crate::sim::boon::SCOUT;
use crate::sim::town::Help;
use crate::sim::flora::Kind;
use crate::sim::meadow::Crop;
use crate::sim::scape::{Biome, Plan};
use crate::sim::shift::Zone;
use crate::sim::voxel::mat;
use crate::sim::gloom::depth;
use crate::sim::quest::{Goal, State};
use crate::sim::{ARENA, World as Sim, nest::{Kind as Lair, Nest}};
use bevy::prelude::*;

/// Lato dell'immagine in pixel.
pub const SIDE: u32 = 1024;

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
    let mut out: Vec<Place> = sim
        .nests
        .iter()
        .filter(|n| !n.lone())
        .map(|n| Place {
            at: n.at,
            icon: n.kind.icon(),
            name: nest_name(n),
            color: match n.pure {
                Some(_) => GRACE,
                None if matches!(s.quest.goal, Goal::Purge | Goal::Mother) && n.kind == Lair::Womb || s.quest.goal == Goal::Close => LAMP,
                None => FOUL,
            },
            near: n.reach,
            drawn: false,
            done: n.pure.is_some(),
            seen: f32::MAX,
        })
        .collect();
    // dentro un nido, le tre gole vive più vicine: si vedono anche attraverso i muri
    let me = sim.players[0].pos;
    for n in sim.nests.iter().filter(|n| n.pure.is_none() && n.awake && n.inside(me) > -12.0) {
        let mut near: Vec<Vec3> = n.throats.iter().filter(|t| t.alive).map(|t| t.center()).collect();
        near.sort_by(|a, b| a.distance(me).total_cmp(&b.distance(me)));
        out.extend(near.into_iter().take(3).map(|at| Place {
            at,
            icon: Icon::Site,
            name: "Throat".into(),
            color: FOUL,
            near: 4.0,
            drawn: true,
            done: false,
            seen: f32::MAX,
        }));
    }
    if let Some(h) = &sim.soil.hulk {
        out.push(Place {
            at: h.point(0.0, 34.0, 0.0),
            icon: Icon::Beast,
            name: "The First Draft".into(),
            color: if h.dying.is_some() { GRACE } else { FOUL },
            near: 95.0,
            drawn: false,
            done: h.dying.is_some(),
            seen: f32::MAX,
        });
    }
    out.push(Place {
        at: sim.soil.on(vec3(s.zone.lift.x, 0.0, s.zone.lift.y)),
        icon: Icon::Lift,
        name: "Lift".into(),
        color: SKY,
        near: 5.0,
        drawn: false,
        done: false,
        seen: f32::MAX,
    });
    // l'obiettivo: il faro, o le gabbie
    out.extend(s.quest.posts.iter().map(|q| Place {
        at: q.at,
        icon: goal_icon(s.quest.goal),
        name: q.work.map_or(s.quest.goal.post(), |w| w.name()).into(),
        color: if q.over() { COLD } else { LAMP },
        near: 5.0,
        drawn: true,
        done: q.over(),
        seen: if q.over() { 0.0 } else { f32::MAX },
    }));
    let scouted = |p: Vec2| s.scouted.iter().any(|q| q.distance(p) < SCOUT);
    // a corto di colpi le casse si vedono da più lontano
    let kit = &sim.players[0].kit;
    let short = kit.spare_tank * 3 < kit.most().0 || kit.spare_drum * 3 < kit.most().1;
    out.extend(sim.boxes.iter().filter(|b| !b.open).map(|b| Place {
        at: b.at,
        icon: if b.station { Icon::Drop } else { Icon::Crate },
        name: if b.station { "Station" } else { "Ammo crate" }.into(),
        color: BONE,
        near: 2.5,
        drawn: scouted(vec2(b.at.x, b.at.z)),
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
        name: "Coming down".into(),
        color: ALARM,
        near: 0.0,
        drawn: false,
        done: false,
        seen: f32::MAX,
    }));
    // dal cannocchiale del mulino si vedono anche i branchi, e li si segue mentre marciano
    out.extend(s.bands.iter().filter(|b| scouted(b.at)).map(|b| Place {
        at: sim.soil.on(vec3(b.at.x, 0.0, b.at.y)),
        icon: Icon::Flayed,
        name: "Pack".into(),
        color: ALARM,
        near: 0.0,
        drawn: true,
        done: false,
        seen: 0.0,
    }));
    // i posti tra un nido e l'altro: tutti sulla mappa, sulla bussola solo quando si è in zona
    // (dove c'è l'obiettivo basta il suo segno)
    // la gabbia delle colombe si vede quando si è in zona
    out.extend(s.cote.iter().filter(|c| !c.open).map(|c| Place {
        at: c.at,
        icon: Icon::Spare,
        name: "Caged Eye".into(),
        color: BONE,
        near: 2.5,
        drawn: scouted(c.at.xz()),
        done: false,
        seen: 110.0,
    }));
    out.extend(s.town.iter().filter(|h| !h.gone).map(|h| Place {
        at: h.at,
        icon: match h.help {
            Help::Shop => Icon::Crate,
            Help::Cellar => Icon::Lift,
            Help::Bell => Icon::Bell,
        },
        name: h.name().into(),
        color: if h.rest > 0.0 { COLD } else { LAMP },
        near: 2.5,
        drawn: true,
        done: false,
        seen: 70.0,
    }));
    let taken = |p: Vec2| s.quest.posts.iter().any(|q| !q.over() && q.at.xz().distance(p) < 14.0);
    out.extend(s.zone.yards.iter().zip(&s.seen).filter(|(y, _)| !taken(y.0)).map(|(y, been)| Place {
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
pub fn goal_icon(g: Goal) -> Icon {
    match g {
        Goal::Purge | Goal::Close | Goal::Mother => Lair::Womb.icon(),
        Goal::Hold | Goal::Belfry | Goal::Raze | Goal::Raid | Goal::Plant | Goal::Ashes => Icon::Site,
        Goal::Souls => Icon::Spare,
        Goal::Hunt => Icon::Beast,
    }
}
/// Ciò che una zona non ancora costruita fa già vedere.
pub fn plan(z: &Zone) -> Vec<(Vec2, Icon, Color)> {
    let nests = z.nests.iter().map(|n| (n.at, n.kind.icon(), if z.goal() == Goal::Purge && n.kind == Lair::Womb { LAMP } else { FOUL }));
    let posts = z.stations().into_iter().map(|k| (z.yards[k].0, goal_icon(z.goal()), LAMP));
    nests.chain(posts).chain(z.route.first().map(|p| (*p, Icon::Beast, FOUL))).chain([(z.lift, Icon::Lift, SKY), (z.land, Icon::Me, BONE)]).collect()
}

fn hash(x: i32, y: i32) -> f32 {
    let h = (x as u32).wrapping_mul(374761393) ^ (y as u32).wrapping_mul(668265263);
    let h = (h ^ (h >> 13)).wrapping_mul(1274126177);
    ((h ^ (h >> 16)) & 0xffff) as f32 / 65535.0
}

type Dab<'a> = dyn FnMut(Vec2, &mut Vec3) + 'a;
/// Campi, acqua, strade, case e alberi.
fn land_on(land: &Plan, metre: f32, each: &mut dyn FnMut(Vec2, f32, &mut Dab)) {
    for f in &land.plots {
        let c = f.edge.iter().sum::<Vec2>() / f.edge.len() as f32;
        let r = f.edge.iter().map(|p| p.distance(c)).fold(0.0, f32::max);
        let color = match f.crop {
            Crop::Wheat => vec3(96.0, 78.0, 36.0),
            Crop::Stubble => vec3(74.0, 64.0, 38.0),
            Crop::Sun => vec3(104.0, 74.0, 24.0),
            Crop::Corn => vec3(44.0, 62.0, 28.0),
            Crop::Vine => vec3(60.0, 50.0, 40.0),
            Crop::Greens => vec3(52.0, 70.0, 38.0),
            _ if f.skin == mat::PLOW => vec3(58.0, 44.0, 36.0),
            _ => vec3(44.0, 54.0, 34.0),
        };
        let side = Vec2::from_angle(f.run).perp();
        let rows = f.crop.rows() > 0.0 || f.skin == mat::PLOW;
        each(c, r, &mut |p, px| {
            let n = f.edge.len();
            let deep = (0..n).map(|k| {
                let (a, b) = (f.edge[k], f.edge[(k + 1) % n]);
                (b - a).normalize_or(Vec2::X).perp_dot(p - a)
            });
            if deep.fold(f32::MAX, f32::min) > 0.8 {
                let line = rows && (p.dot(side) / 5.0).rem_euclid(1.0) < 0.42;
                *px = color * if line { 0.78 } else { 1.0 };
            }
        });
    }
    let mut line = |l: &[Vec2], half: f32, c: Vec3| {
        for w in l.windows(2) {
            let d = w[1] - w[0];
            each((w[0] + w[1]) * 0.5, d.length() * 0.5 + half, &mut |p, px| {
                let t = ((p - w[0]).dot(d) / d.length_squared().max(1e-3)).clamp(0.0, 1.0);
                if p.distance(w[0] + d * t) < half {
                    *px = c;
                }
            });
        }
    };
    for w in &land.water {
        line(&w.line, (w.wide * 0.5 + 0.4).max(metre * 0.75), vec3(52.0, 92.0, 92.0));
    }
    for w in &land.roads {
        let c = if w.skin == mat::COBBLE { vec3(104.0, 98.0, 86.0) } else { vec3(112.0, 98.0, 76.0) };
        line(&w.line, (w.wide * 0.5).max(metre * 0.7), c);
    }
    for i in &land.items {
        let (w, d) = i.kind.plot();
        if i.kind.solid() && w > 3.0 {
            let half = vec2(w, d) * 0.5;
            each(i.at, half.length() + 1.4, &mut |p, px| {
                let q = Vec2::from_angle(i.turn).rotate(p - i.at).abs() - half;
                if q.max_element() < 0.0 {
                    *px = vec3(156.0, 88.0, 60.0);
                } else if q.max_element() < 1.1 {
                    *px *= 0.55;
                }
            });
        } else if !i.kind.solid() {
            let r = match i.kind {
                Kind::Elder => 6.0,
                Kind::Hedge | Kind::Drywall => 1.0,
                _ => 1.7,
            };
            let c = if i.kind == Kind::Snag || i.kind == Kind::Rust { vec3(92.0, 62.0, 40.0) } else { vec3(38.0, 66.0, 36.0) };
            each(i.at, r, &mut |p, px| {
                if p.distance(i.at) < r {
                    *px = c * if i.kind == Kind::Elder { 1.35 } else { 1.0 };
                }
            });
        }
    }
}

/// La pianta come immagine: terreno, curve delle colline, cantieri, nidi stanza per stanza.
pub fn draw(z: &Zone) -> Vec<u8> {
    draw_at(z, SIDE)
}
/// La stessa, con tanti pixel per lato.
pub fn draw_at(z: &Zone, side: u32) -> Vec<u8> {
    let n = side as i32;
    let metre = 2.0 * ARENA / n as f32;
    let mut px = vec![Vec3::ZERO; (n * n) as usize];
    let land = z.plan();
    for y in 0..n {
        for x in 0..n {
            let p = (vec2(x as f32, y as f32) + 0.5) * metre - ARENA;
            let ground = vec3(36.0, 42.0, 32.0).lerp(vec3(26.0, 31.0, 24.0), z.cover.wood(p));
            let mut c = ground * (0.92 + 0.16 * hash(x, y));
            // un riquadro ogni ottanta metri
            let g = ((p / 80.0 + 0.5).fract_gl() - 0.5).abs() * 80.0;
            if g.min_element() < metre * 0.55 {
                c = c * 1.45;
            }
            px[(y * n + x) as usize] = c;
        }
    }
    let mut each = |at: Vec2, r: f32, f: &mut Dab| {
        let lo = ((at - r + ARENA) / metre).floor().as_ivec2().max(IVec2::ZERO);
        let hi = ((at + r + ARENA) / metre).ceil().as_ivec2().min(IVec2::splat(n - 1));
        for y in lo.y..=hi.y {
            for x in lo.x..=hi.x {
                f((vec2(x as f32, y as f32) + 0.5) * metre - ARENA, &mut px[(y * n + x) as usize]);
            }
        }
    };
    for (at, w, h) in &z.hills {
        each(*at, *w, &mut |p, c| {
            let high = h * (1.0 - (at.distance(p) / w).min(1.0).powi(2));
            if high > 0.05 {
                *c += Vec3::splat(6.0) * (high / 0.8).floor();
                if (high / 0.8).fract() < 0.16 {
                    *c = vec3(70.0, 78.0, 68.0);
                }
            }
        });
    }
    land_on(&land, metre, &mut each);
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
    // oltre la linea è tutto buio, a gradini
    for y in 0..n {
        for x in 0..n {
            let p = (vec2(x as f32, y as f32) + 0.5) * metre - ARENA;
            let d = depth(p);
            if d > -16.0 {
                let c = &mut px[(y * n + x) as usize];
                let k = ((d + 16.0) / 9.0 + 0.8 * hash(x / 2, y / 2)).floor().clamp(0.0, 4.0) / 4.0;
                *c = c.lerp(vec3(9.0, 4.0, 9.0), k);
            }
        }
    }
    px.iter().flat_map(|c| [c.x as u8, c.y as u8, c.z as u8, 255]).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Disegna in /tmp/piante la pianta di qualche zona per bioma, e dice quanto ci mette.
    #[test]
    #[ignore]
    fn vedi_piante() {
        std::fs::create_dir_all("/tmp/piante").unwrap();
        std::thread::scope(|s| {
            for (k, b) in Biome::ALL.into_iter().enumerate() {
                s.spawn(move || {
                    for seed in [3, 8] {
                        let t = std::time::Instant::now();
                        let z = Zone::of(seed, b);
                        let (zone, t) = (t.elapsed(), std::time::Instant::now());
                        let plan = z.plan();
                        let (lay, t) = (t.elapsed(), std::time::Instant::now());
                        let px = draw(&z);
                        let mut out = format!("P6 {SIDE} {SIDE} 255\n").into_bytes();
                        out.extend(px.chunks(4).flat_map(|c| [c[0], c[1], c[2]]));
                        std::fs::write(format!("/tmp/piante/{k}-{seed}.ppm"), out).unwrap();
                        let mut kinds = std::collections::BTreeMap::<String, usize>::new();
                        plan.items.iter().for_each(|i| *kinds.entry(format!("{:?}", i.kind)).or_default() += 1);
                        println!(
                            "PIANTA {b:?} {seed}: zona {zone:?}, paesaggio {lay:?}, disegno {:?}, {} cose, {} posti, {kinds:?}",
                            t.elapsed(),
                            plan.items.len(),
                            z.yards.len()
                        );
                    }
                });
            }
        });
    }
}
