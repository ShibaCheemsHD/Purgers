//! Prove del terreno che si scava: crosta, gallerie, chi ci cammina e chi ci cade.
use super::arms::PUNCH;
use super::scape::Biome;
use super::shift::Zone;
use super::soil::CRUST;
use super::vault::{Hall, Tube};
use super::*;
use bevy::math::{Quat, vec2};
use std::sync::atomic::AtomicBool;

fn still() -> [Input; 1] {
    [Input::default()]
}
fn zone(seed: u32, biome: Biome) -> World {
    World::shift(Zone::of(seed, biome), 1, &AtomicBool::new(false)).unwrap()
}
/// Un prato vuoto con una galleria che scende, passa sotto e risale.
fn burrow() -> World {
    let mut w = World::new(1);
    w.clear();
    w.nests.clear();
    w.soil = Default::default();
    w.soil.raise(vec2(-300.0, -300.0), 10.0, 1.0);
    let line = [
        (-30.0, 0.0, 11.0),
        (-14.0, -6.1, 11.0),
        (-9.0, -8.0, 4.4),
        (9.0, -8.0, 4.4),
        (15.0, -6.0, 11.0),
        (34.0, 0.0, 11.0),
    ];
    w.soil.vault.tube(&Tube { line: line.map(|(x, y, h)| (vec3(x, y, 0.0), h)).to_vec(), half: 3.0 });
    w.soil.vault.hall(&Hall { at: vec3(0.0, -8.0, 0.0), r: 6.0, high: 4.6 });
    w.lay();
    w
}

#[test]
fn la_crosta_ha_un_fondo() {
    let mut w = burrow();
    let at = vec3(60.0, 0.0, 60.0);
    let mut deep = vec![];
    for _ in 0..14 {
        let q = w.soil.bare_on(at);
        w.try_shot(q + vec3(0.6, 3.0, 0.0), q, &PUNCH);
        deep.push(-w.soil.at(at));
    }
    println!("scavo del Punzone, colpo per colpo: {deep:.2?}");
    assert!(deep[0] > 0.35 && deep[0] < 0.9, "un colpo toglie {}", deep[0]);
    let all = (0..40).map(|i| w.soil.at(at + vec3(i as f32 * 0.25 - 5.0, 0.0, 0.0))).fold(0.0, f32::min);
    assert!(all < -2.5 && all > -CRUST - 0.01, "fondo a {all}");
    // e la Stella sopra non va oltre
    let mut out = Out::default();
    for _ in 0..6 {
        w.crater(w.soil.bare_on(at), (6.0, 3.0), &mut out);
    }
    assert!(w.soil.at(at) > -CRUST - 0.01);
    // la Caldaia non scava
    let q = vec3(80.0, 0.0, 60.0);
    (0..30).for_each(|_| w.try_shot(q + Vec3::Y * 3.0, q, &arms::steam(1.0)));
    assert_eq!(w.soil.at(q), 0.0);
}

/// Si entra da una parte, si passa sotto, si esce dall'altra; e sopra si cammina come se niente fosse.
#[test]
fn si_attraversa_una_galleria() {
    let mut w = burrow();
    w.players[0].pos = vec3(-34.0, 0.0, 0.0);
    w.players[0].yaw = -std::f32::consts::FRAC_PI_2;
    let mut low = 0.0f32;
    let go = Input { yaw: -std::f32::consts::FRAC_PI_2, mv: vec2(0.0, 1.0), ..Default::default() };
    for k in 0..2600 {
        w.step(&[Input { jump: k % 90 == 0, ..go.clone() }]);
        let p = w.players[0].pos;
        assert!(w.soil.room(p + Vec3::Y * 0.9) > 0.0, "dentro la terra a {p}");
        low = low.min(p.y);
        if p.x > 40.0 {
            break;
        }
    }
    let p = w.players[0].pos;
    assert!(low < -7.0, "non è sceso: {low}");
    assert!(p.x > 40.0 && (-0.3..1.8).contains(&p.y), "non è uscito: {p}");
    // sopra la volta
    w.players[0].pos = vec3(0.0, 0.0, -20.0);
    let go = Input { yaw: std::f32::consts::PI, mv: vec2(0.0, 1.0), ..Default::default() };
    for _ in 0..720 {
        w.step(&[go.clone()]);
        assert!(w.players[0].pos.y > -0.05, "{}", w.players[0].pos);
    }
    assert!(w.players[0].pos.z > 10.0, "sopra la volta: {}", w.players[0].pos);
}

/// Chi insegue trova la strada sotto terra.
#[test]
fn i_nemici_scendono_nelle_gallerie() {
    let mut w = burrow();
    w.players[0].pos = vec3(0.0, -7.9, 0.0);
    for k in 0..4 {
        w.spawn_flayed(vec3(-48.0, 0.0, k as f32 * 2.0 - 3.0), 0.0, Mode::Fight);
        w.spawn_flea(vec3(-50.0, 0.0, k as f32 * 2.0 - 3.0), 0.0, Mode::Fight);
    }
    w.rouse();
    let mut best = f32::MAX;
    for _ in 0..1500 {
        w.players[0].hp = 100.0;
        w.step(&still());
        let me = w.players[0].pos;
        let all = w.pack.iter().map(|f| f.pos).chain(w.fleas.iter().map(|f| f.pos));
        best = all.map(|p| p.distance(me)).fold(best, f32::min);
        if best < 3.0 {
            break;
        }
    }
    assert!(best < 3.0, "il più vicino è arrivato a {best}");
}

/// Un cratere sopra una galleria la apre al cielo, e un pezzo sciolto ci cade dentro e si ferma sul fondo.
#[test]
fn la_volta_cede_sotto_un_cratere() {
    let mut w = burrow();
    let at = vec3(0.0, 0.0, 0.0);
    assert!(!w.soil.open(at) && w.soil.at(at) == 0.0);
    let mut out = Out::default();
    for _ in 0..5 {
        w.crater(w.soil.bare_on(at), (5.0, 3.0), &mut out);
    }
    assert!(w.soil.open(at), "ancora coperta: {}", w.soil.bare(at));
    assert!(w.soil.at(at) < -7.0, "{}", w.soil.at(at));
    assert!(out.ev.iter().any(|e| matches!(e, Ev::Sound(Snd::Crumble, ..))));
    // il raggio passa dal buco
    let t = w.soil.raycast(vec3(0.0, 5.0, 0.0), Vec3::NEG_Y, 40.0).unwrap();
    assert!((t - 13.0).abs() < 0.7, "{t}");
    let g = Grid::build(Vec3::splat(-0.3), Vec3::splat(0.3), 0.1, |_, _| voxel::mat::STONE);
    let mut out = Out::default();
    let i = w.add(vec3(0.0, 1.0, 0.0), 0.0, g);
    let all: Vec<usize> = w.props[i].body.grid.solid().collect();
    w.drop(i, vec![all], &mut out, |_, _| Vec3::ZERO);
    w.absorb(&mut out);
    (0..240).for_each(|_| w.step(&still()));
    let y = w.chunks.iter().map(|c| c.body.pose.translation.y).fold(f32::MAX, f32::min);
    assert!((-8.6..-7.0).contains(&y), "il sasso sta a {y}");
}

/// Portata via la terra sotto, ciò che ci stava sopra cade.
#[test]
fn chi_perde_la_terra_cade() {
    let mut w = burrow();
    let at = vec3(60.0, 0.0, -60.0);
    let g = Grid::build(vec3(-0.3, 0.0, -0.3), vec3(0.3, 5.0, 0.3), 0.1, |_, _| voxel::mat::STONE);
    let i = w.add(at, 0.0, g);
    let id = w.props[i].body.id;
    let whole = w.props[i].body.grid.count;
    for _ in 0..4 {
        let q = w.soil.bare_on(at + Vec3::X * 0.5);
        w.try_shot(q + vec3(2.0, 3.0, 0.0), q, &PUNCH);
    }
    (0..200).for_each(|_| w.step(&still()));
    let left = w.props.iter().find(|p| p.body.id == id).map_or(0, |p| p.body.grid.count);
    assert!(left < whole / 2, "in piedi {left} cubetti su {whole}");
}

/// Ogni nido ha le sue gallerie, e da ogni bocca si arriva a piedi in ogni tana e fuori.
#[test]
fn ogni_nido_ha_gallerie_percorribili() {
    for (seed, biome) in [(3, Biome::ALL[0]), (4, Biome::ALL[1]), (5, Biome::ALL[2])] {
        let t = std::time::Instant::now();
        let w = zone(seed, biome);
        let made = t.elapsed();
        let to = w.paths.reach(w.players[0].pos);
        for (n, r) in w.nests.iter().zip(&w.warrens) {
            let long: f32 = r.tubes.iter().map(|t| t.long()).sum();
            println!(
                "{biome:?} {:?}: {} gallerie, {} tane, {} bocche, {long:.0} m",
                n.kind,
                r.runs.len(),
                r.dens.len(),
                r.mouths.len()
            );
            assert!(r.dens.len() >= 2 && r.mouths.len() >= 2, "{biome:?} {:?}", n.kind);
            for (h, _) in &r.dens {
                assert!(to(h.at + Vec3::Y * 0.2), "{biome:?} {:?}: tana isolata a {}", n.kind, h.at);
                assert!(w.soil.room(h.at + Vec3::Y * 2.0) > 1.0);
            }
            for (p, d) in &r.mouths {
                assert!(to(*p), "bocca chiusa a {p}");
                assert!(to(w.soil.on((*p + *d * 26.0).with_y(60.0))), "non si esce da {p}");
            }
        }
        println!("{biome:?}: zona in {made:.1?}, {} cubi di vuoto", w.soil.vault.keys.len());
    }
}

/// Quanto costa: un colpo di Punzone, un cratere, un morso in galleria, e un passo di gioco dentro una tana.
#[test]
#[ignore = "misura"]
fn quanto_costa_scavare() {
    let mut w = zone(3, Biome::ALL[0]);
    let time = |f: &mut dyn FnMut()| {
        let t = std::time::Instant::now();
        f();
        t.elapsed().as_secs_f32() * 1e3
    };
    let land = w.players[0].pos + vec3(12.0, 0.0, 0.0);
    let shots: Vec<f32> = (0..12)
        .map(|k| {
            let q = w.soil.bare_on(land + vec3(k as f32 * 1.5, 0.0, 0.0));
            time(&mut || w.try_shot(q + Vec3::Y * 3.0, q, &PUNCH))
        })
        .collect();
    let (den, _) = w.warrens[0].dens[0];
    let eye = den.at + Vec3::Y * 1.6;
    let bites: Vec<f32> = (0..12)
        .map(|k| time(&mut || w.try_shot(eye, eye + Quat::from_rotation_y(k as f32 * 0.5) * Vec3::X, &PUNCH)))
        .collect();
    let mut out = Out::default();
    let blow = time(&mut || w.crater(w.soil.bare_on(land + vec3(0.0, 0.0, 20.0)), (12.0, 3.0), &mut out));
    println!("Punzone all'aperto {shots:.2?} ms\nin galleria {bites:.2?} ms\ncratere grande {blow:.2} ms");
    for (what, at) in [("fuori", w.players[0].pos), ("nella tana", den.at + Vec3::Y * 0.1)] {
        w.players[0].pos = at;
        (0..200).for_each(|_| w.step(&still()));
        let ms = time(&mut || (0..240).for_each(|_| w.step(&still())));
        println!("passo {what}: {:.2} ms, {} nemici", ms / 240.0, w.foes_alive());
        w.players[0].hp = 100.0;
    }
}

/// Un albero cui si scava attorno al piede viene giù, senza toccargli il tronco.
#[test]
fn un_albero_senza_terra_cade() {
    let mut w = burrow();
    let at = vec3(60.0, 0.0, -60.0);
    let i = w.add(at, 0.0, super::flora::Kind::Cypress.grid(3));
    let (id, whole) = (w.props[i].body.id, w.props[i].body.grid.count);
    let left = |w: &World| w.props.iter().find(|p| p.body.id == id).map_or(0, |p| p.body.grid.count);
    for k in 0..6 {
        w.try_shot(vec3(52.0, 1.7, -60.0), at + vec3(-0.6, 0.0, [0.5, -0.5, 0.0][k % 3]), &PUNCH);
        (0..45).for_each(|_| w.step(&still()));
    }
    assert!(left(&w) < whole / 2, "in piedi {} cubetti su {whole}", left(&w));
}

/// Dal cielo sotto terra non arriva niente: la stazione si rifiuta, la Stella cade sulla volta.
#[test]
fn sotto_terra_il_cielo_non_arriva() {
    let mut w = burrow();
    let den = vec3(0.0, -7.9, 0.0);
    assert!(w.soil.roofed(den) && !w.soil.roofed(vec3(0.0, 0.0, 0.0)) && !w.soil.roofed(vec3(30.0, -1.2, 0.0)));
    let mut out = Out::default();
    for (at, comes) in [(den, false), (vec3(0.0, 0.0, 30.0), true)] {
        (w.players[0].pos, w.station.wait) = (at, 0.0);
        w.call_station(0, &mut out);
        assert_eq!(w.station.coming.is_some(), comes, "chiamata da {at}");
    }
}

/// Col Punzone ci si apre la strada sotto terra: si spara avanti, e nel buco ci si passa.
#[test]
fn il_punzone_apre_un_passaggio() {
    let mut w = burrow();
    w.players[0].pos = vec3(0.0, -7.9, 3.0);
    for k in 0..12 {
        let me = w.players[0].pos;
        let to = me + vec3(0.0, [1.5, 0.5][k % 2], 4.0);
        w.try_shot(me + vec3(-0.7, 1.9, -1.0), to, &PUNCH);
        for j in 0..52 {
            w.step(&[Input { yaw: std::f32::consts::PI, mv: vec2(0.0, 1.0), jump: j == 5, ..Default::default() }]);
        }
        println!("dopo {} colpi {}", k + 1, w.players[0].pos);
    }
    assert!(w.players[0].pos.z > 9.0, "fermo a {}", w.players[0].pos);
}
/// Quanta memoria prende una zona, pezzo per pezzo. `SEME`, `BIOMA`.
#[test]
#[ignore]
fn pesa_zona() {
    let var = |k: &str, d: u32| std::env::var(k).ok().and_then(|v| v.parse().ok()).unwrap_or(d);
    let rss = || std::fs::read_to_string("/proc/self/status").unwrap().lines().find(|l| l.starts_with("VmRSS")).unwrap().split_whitespace().nth(1).unwrap().parse::<f32>().unwrap() / 1024.0;
    let a = rss();
    let t = std::time::Instant::now();
    let w = zone(var("SEME", 4), Biome::ALL[var("BIOMA", 0) as usize]);
    println!("ZONA: {:.0} MB, {:.1?}, {} cose", rss() - a, t.elapsed(), w.props.len());
    let cells = w.props.iter().map(|p| p.body.grid.cells.len()).sum::<usize>();
    let solid = w.props.iter().map(|p| p.body.grid.count).sum::<usize>();
    println!("cubetti: {:.0} MB di griglia, {solid} pieni; quote {:.0} MB; prati {:.0} MB", cells as f32 / 1e6, w.soil.high.len() as f32 * 4e-6, w.meadow.cells.len() as f32 * 1e-6);
    println!("vuoti {}, corpi {}, sagome {}", w.soil.vault.keys.len(), w.phys.bodies.len(), w.phys.colliders.len());
    let mut kinds: std::collections::HashMap<(bevy::math::UVec3, u32), usize> = Default::default();
    w.props.iter().for_each(|p| *kinds.entry((p.body.grid.dims.as_uvec3(), (p.body.grid.size * 1000.0) as u32)).or_default() += 1);
    let mut k: Vec<_> = kinds.into_iter().map(|((d, s), n)| (d.element_product() as usize * n / 1000, d, s, n)).collect();
    k.sort_by_key(|k| std::cmp::Reverse(k.0));
    k.iter().take(14).for_each(|k| println!("{:>8} kB {:?} {} mm x{}", k.0, k.1, k.2, k.3));
}
