use super::demon::{Act, Gait, Mode};
use super::model::{P, PARTS as P_ALL};
use super::*;

fn idle() -> Input {
    Input { ray_d: Vec3::NEG_Z, ..Default::default() }
}
fn run(w: &mut World, secs: f32) {
    for _ in 0..(secs / DT) as usize {
        w.step(&[idle()]);
        check(w);
    }
}
/// Vale sempre: niente numeri rotti, niente sotto il pavimento.
fn check(w: &World) {
    for b in w.bodies() {
        assert!(b.pose.is_finite(), "posa non valida");
        assert!(b.pose.translation.y > -2.5, "pezzo caduto nel vuoto: {:?}", b.pose.translation);
        assert_eq!(b.grid.count, b.grid.solid().count());
    }
    assert!(w.demon.y.is_finite() && w.demon.y > -0.1 && w.demon.y < 4.0, "altezza {}", w.demon.y);
}
/// Spara al centro di una parte finché non succede `done`.
fn shoot(w: &mut World, p: P, off: Vec3, shot: &Shot, max: usize, done: impl Fn(&World) -> bool) -> usize {
    for n in 0..max {
        if done(w) || !w.demon.alive {
            return n;
        }
        if let Some(q) = &w.demon.parts[p as usize] {
            // la mano di chi gioca non è mai perfettamente ferma
            let j = |k: u32| (voxel::hash3(IVec3::splat(n as i32), k) - 0.5) * 0.16;
            let at = q.body.pose.transform_point(off) + vec3(j(1), j(2), 0.0);
            let dir = (at - (w.demon.pos + w.demon.forward() * 9.0 + Vec3::Y * 1.6)).normalize();
            let o = at - dir * 4.0;
            if let Some((t, hit, _, _)) = w.demon.raycast(o, dir, 8.0) {
                let mut out = Out::default();
                let mut rng = Rng::new(n as u64 + 3);
                w.demon.damage(hit, o + dir * t, dir, shot, &mut rng, &mut out);
                w.absorb(&mut out);
                w.ev.append(&mut out.ev);
            }
        }
        for _ in 0..6 {
            w.step(&[idle()]);
            check(w);
        }
    }
    max
}
fn labels(w: &World) -> Vec<String> {
    w.ev.iter().filter_map(|e| if let Ev::Label(s) = e { Some(s.clone()) } else { None }).collect()
}
fn world(mode: Mode) -> World {
    World::new(mode, 1)
}
const SHIN: Vec3 = Vec3::new(0.0, -0.25, 0.0);
const FORE: Vec3 = Vec3::new(0.0, -0.05, 0.0);

#[test]
fn sta_in_piedi_da_solo() {
    let mut w = world(Mode::Dummy);
    run(&mut w, 5.0);
    assert!(w.demon.alive && w.demon.y > 1.2 && w.demon.gait() == Gait::Biped);
    assert!(w.chunks.is_empty(), "si staccano pezzi da soli");
    println!("cubetti del demone: {}", w.demon.parts.iter().flatten().map(|p| p.n0).sum::<usize>());
    let t = std::time::Instant::now();
    run(&mut w, 2.0);
    println!("passo a riposo {:.2} ms", t.elapsed().as_secs_f32() * 1000.0 / 120.0);
}

#[test]
fn gamba_da_fermo_cade_e_usa_stampella() {
    let mut w = world(Mode::Dummy);
    run(&mut w, 0.5);
    let n = shoot(&mut w, P::ShinL, SHIN, &BURST, 60, |w| !w.demon.works(P::ShinL));
    println!("raffica sul polpaccio: {n} colpi, {:?}", labels(&w));
    assert!((3..40).contains(&n));
    assert!(matches!(w.demon.act, Act::Topple { .. } | Act::Down { .. }));
    run(&mut w, 1.0);
    assert!(w.demon.y < 0.9, "non è caduto: {}", w.demon.y);
    run(&mut w, 4.0);
    assert!(matches!(w.demon.gait(), Gait::Tripod { .. }) && w.demon.y > 0.9, "y {}", w.demon.y);
}

fn in_carica() -> World {
    let mut w = world(Mode::Fight);
    w.players[0].pos = vec3(-20.0, 0.0, 20.0);
    w.demon.order_charge(w.players[0].pos);
    run(&mut w, 1.4);
    assert!(matches!(w.demon.act, Act::Charge { .. }), "{:?}", w.demon.act);
    w
}

#[test]
fn gamba_in_carica_scivola() {
    let mut w = in_carica();
    let v = w.demon.vel.length();
    shoot(&mut w, P::ShinR, SHIN, &SLUG, 9, |w| !w.demon.works(P::ShinR));
    let a = w.demon.pos;
    run(&mut w, 2.0);
    let slid = a.distance(w.demon.pos);
    println!("velocità {v:.1} m/s, scivolata {slid:.1} m, {:?}", labels(&w));
    assert!(!w.demon.works(P::ShinR) && slid > 1.5);
    assert!(labels(&w).iter().any(|l| l.contains("carica")));
}

#[test]
fn braccio_in_carica_non_lo_ferma() {
    let mut w = in_carica();
    shoot(&mut w, P::ForeL, FORE, &SLUG, 9, |w| !w.demon.works(P::ForeL));
    println!("{:?}", labels(&w));
    assert!(w.demon.arms_lost[0]);
    assert!(labels(&w).iter().any(|l| l.contains("sbanda")));
}

#[test]
fn braccio_da_fermo_si_stringe_il_moncone() {
    let mut w = world(Mode::Dummy);
    run(&mut w, 0.5);
    shoot(&mut w, P::ForeR, FORE, &SLUG, 20, |w| !w.demon.works(P::ForeR));
    println!("{:?}", labels(&w));
    assert!(labels(&w).iter().any(|l| l.contains("moncone")));
}

#[test]
fn senza_gambe_si_trascina_poi_si_dimena() {
    let mut w = world(Mode::Fight);
    w.players[0].pos = vec3(0.0, 0.0, 14.0);
    for p in [P::ShinL, P::ShinR] {
        shoot(&mut w, p, SHIN, &SLUG, 40, |w| !w.demon.works(p));
    }
    assert!(matches!(w.demon.gait(), Gait::Crawl { arms: 2, .. }), "{:?}", w.demon.gait());
    run(&mut w, 2.5);
    let a = w.demon.pos;
    run(&mut w, 3.0);
    println!("trascinato {:.1} m, y {:.2}, {}", a.distance(w.demon.pos), w.demon.y, w.demon.status());
    assert!(a.distance(w.demon.pos) > 0.8 && w.demon.y < 0.9);
    for p in [P::ForeL, P::ForeR] {
        shoot(&mut w, p, FORE, &SLUG, 40, |w| !w.demon.works(p));
    }
    println!("{:?}", labels(&w));
    assert!(!w.demon.alive || w.demon.gait() == Gait::Worm);
}

#[test]
fn testa_da_fermo_e_in_carica() {
    let neck = vec3(0.0, 0.0, 0.0);
    let mut w = world(Mode::Dummy);
    run(&mut w, 0.5);
    let n = shoot(&mut w, P::Head, neck, &SLUG, 20, |w| !w.demon.has(P::Head));
    println!("testa: {n} colpi pieni {:?}", labels(&w));
    assert!(matches!(w.demon.act, Act::Headless { charging: false }), "{:?}", w.demon.act);
    run(&mut w, 6.0);
    assert!(!w.demon.alive);
    let mut w = in_carica();
    shoot(&mut w, P::Head, neck, &SLUG, 20, |w| !w.demon.has(P::Head));
    println!("{:?}", labels(&w));
    assert!(!w.demon.has(P::Head));
}

#[test]
fn nucleo_lo_sfascia() {
    let mut w = world(Mode::Dummy);
    run(&mut w, 0.3);
    let n = shoot(&mut w, P::Torso, vec3(0.0, 0.52, -0.08), &SLUG, 30, |w| !w.demon.alive);
    println!("nucleo: {n} colpi pieni {:?}", labels(&w));
    assert!(!w.demon.alive && w.chunks.len() > 5);
    run(&mut w, 4.0);
    // il corpo a terra resta colpibile
    let c = w.chunks.len();
    let mut out = Out::default();
    for k in 0..c {
        if k < w.chunks.len() {
            let at = w.chunks[k].body.pose.transform_point(w.chunks[k].body.grid.centroid());
            w.hit_chunk(k, at, Vec3::NEG_Y, &SLUG, &mut out);
        }
    }
    w.absorb(&mut out);
    run(&mut w, 2.0);
}

#[test]
fn stordito_dai_colpi_pesanti() {
    let mut w = world(Mode::Dummy);
    run(&mut w, 0.3);
    shoot(&mut w, P::Torso, vec3(0.45, 0.35, -0.3), &SLUG, 8, |w| w.demon.act == Act::Stun);
    println!("{:?}", labels(&w));
    assert!(labels(&w).iter().any(|l| l.contains("tordito") || l.contains("Contraccolpo")));
}

#[test]
fn muro_regge_poi_crolla() {
    let mut w = world(Mode::Dummy);
    assert!(
        w.props.iter().all(|x| x.check().loose.is_empty() && x.check().crushed.is_empty()),
        "il muro intero deve reggere"
    );
    run(&mut w, 1.0);
    assert!(w.chunks.is_empty());
    let mut out = Out::default();
    // sega la base da un capo all'altro
    for k in 0..24 {
        let at = vec3(4.1 + k as f32 * 0.38, 0.5, 0.2);
        w.hit_prop(0, at, Vec3::NEG_Z, &Shot { wide: 0.42, power: 4.0, ..SLUG }, &mut out);
    }
    w.absorb(&mut out);
    run(&mut w, 1.0);
    let left = w.props[0].body.grid.count as f32 / w.props[0].n0 as f32;
    println!("muro rimasto {:.0}%, blocchi {}", left * 100.0, w.chunks.len());
    assert!(left < 0.3 && w.chunks.len() > 6);
    let t = std::time::Instant::now();
    run(&mut w, 4.0);
    println!(
        "passo medio durante il crollo: {:.2} ms, blocchi finali {}",
        t.elapsed().as_secs_f32() * 1000.0 / 240.0,
        w.chunks.len()
    );
    let top = w.chunks.iter().map(|c| c.body.pose.transform_point(c.body.grid.centroid()).y).fold(0.0, f32::max);
    assert!(top < 2.6, "blocchi rimasti in aria: {top}");
}

#[test]
fn carica_nel_muro_lo_sfonda() {
    let mut w = world(Mode::Fight);
    w.demon.pos = vec3(9.5, 0.0, -8.0);
    w.players[0].pos = vec3(9.5, 0.0, 9.0);
    w.demon.order_charge(w.players[0].pos);
    run(&mut w, 3.0);
    println!("{:?}", labels(&w));
    assert!(w.props[0].body.grid.count < w.props[0].n0);
    assert!(labels(&w).iter().any(|l| l.contains("muro")));
}

#[test]
fn combattimento_lungo_non_si_rompe() {
    let mut w = world(Mode::Fight);
    let mut worst = 0.0_f32;
    for i in 0..(40.0 / DT) as usize {
        let p = &w.players[0];
        let t = w.demon.waist() + Vec3::Y * (0.6 * (i as f32 * 0.01).sin());
        let eye = p.pos + Vec3::Y * 1.62;
        let d = (t - eye).normalize();
        let inp = Input {
            mv: Vec2::new((i as f32 * 0.02).sin(), -0.4),
            yaw: (-d.x).atan2(-d.z),
            pitch: d.y.asin(),
            fire: true,
            arm: Arm::ALL[i / 200 % 4],
            ray_o: eye,
            ray_d: d,
            ..Default::default()
        };
        let t0 = std::time::Instant::now();
        w.step(&[inp]);
        worst = worst.max(t0.elapsed().as_secs_f32() * 1000.0);
        check(&w);
        if !w.demon.alive && i % 300 == 0 {
            w.respawn_demon(Mode::Fight);
        }
    }
    println!("passo peggiore {worst:.1} ms, {:#?}", labels(&w));
}

/// Una parte non va scavata fino all'ultimo cubetto: quando tiene poco penzola e poi cade da sola.
#[test]
fn arto_indebolito_penzola_poi_cade_da_solo() {
    let zero = Vec3::ZERO;
    for (p, tip, off) in [
        (P::UpArmL, P::ForeL, zero),
        (P::UpArmR, P::ForeR, vec3(0.0, -0.35, 0.0)),
        (P::ForeR, P::ForeR, zero),
        (P::ThighL, P::ShinL, zero),
        (P::ShinR, P::ShinR, SHIN),
        (P::Head, P::Head, vec3(0.0, -0.05, 0.0)),
    ] {
        let mut w = world(Mode::Dummy);
        run(&mut w, 0.3);
        let n = shoot(&mut w, p, off, &BURST, 90, |w| P_ALL.iter().any(|q| w.demon.hanging(*q)));
        let who = P_ALL.into_iter().find(|q| w.demon.hanging(*q));
        let left = who.and_then(|q| w.demon.parts[q as usize].as_ref().map(|q| q.body.grid.count * 100 / q.n0));
        println!("CEDE miro {} -> {:?} dopo {n} colpi, resta il {left:?}% dei cubetti", p.name(), who.map(P::name));
        assert!(who.is_some() && left.unwrap() > 40 && w.demon.works(tip), "{p:?}");
        // da qui in poi nessuno spara più
        run(&mut w, 1.0);
        println!("     {:?}", labels(&w).last());
        assert!(!P_ALL.iter().any(|q| w.demon.hanging(*q)));
        assert!(w.demon.parts.iter().flatten().count() < 11 || !w.demon.works(tip), "{p:?} non è caduto");
    }
}

/// Quanti colpi servono, parte per parte: è la tabella da guardare quando si bilancia l'arma.
#[test]
fn bilanciamento() {
    let targets = [
        (P::ShinL, SHIN, 4..16, 1..4),
        (P::ThighR, vec3(0.0, -0.3, 0.0), 6..22, 1..5),
        (P::ForeL, vec3(0.0, -0.35, 0.0), 8..30, 1..6),
        (P::UpArmR, vec3(0.0, -0.35, 0.0), 6..30, 1..6),
        (P::Head, vec3(0.0, 0.14, -0.18), 6..45, 1..7),
        (P::Torso, vec3(0.0, 0.52, -0.08), 12..70, 3..9),
    ];
    let mut bad = vec![];
    for (p, off, light, heavy) in targets {
        for (shot, name, range) in [(&BURST, "raffica", light), (&SLUG, "colpo pieno", heavy)] {
            let mut w = world(Mode::Dummy);
            run(&mut w, 0.3);
            let tip = |w: &World| match p {
                P::ThighR => w.demon.works(P::ShinR),
                P::UpArmR => w.demon.works(P::ForeR),
                P::Torso => w.demon.alive,
                _ => w.demon.works(p),
            };
            let n = shoot(&mut w, p, off, shot, 90, |w| !tip(w));
            println!("BIL {:<20} {name:<12} {n:>3}  {:?}", p.name(), labels(&w).last());
            if !range.contains(&n) {
                bad.push((p, name, n));
            }
        }
    }
    assert!(bad.is_empty(), "fuori scala: {bad:?}");
}

// ------------------------------------------------------------------ materie

/// Mondo con una sola struttura e il demone lontano.
fn solo(g: Grid) -> World {
    let mut w = World::range(Mode::Dummy, 1);
    for p in std::mem::take(&mut w.props) {
        w.phys.remove_collider(p.collider.unwrap());
    }
    w.demon.pos = vec3(-25.0, 0.0, -25.0);
    w.add(Vec3::ZERO, 0.0, g);
    w
}
fn hit(w: &mut World, at: Vec3, dir: Vec3, shot: &Shot) {
    w.strike(0, at, dir, shot);
}
fn left(w: &World) -> f32 {
    w.props[0].body.grid.count as f32 / w.props[0].n0 as f32
}

#[test]
fn il_campo_regge_da_solo() {
    let mut w = World::range(Mode::Dummy, 1);
    for (k, p) in w.props.iter().enumerate() {
        let c = p.check();
        assert!(c.loose.is_empty() && c.crushed.is_empty(), "struttura {k}: {} {}", c.loose.len(), c.crushed.len());
    }
    let n: Vec<usize> = w.props.iter().map(|p| p.body.grid.count).collect();
    run(&mut w, 2.0);
    assert!(w.chunks.is_empty());
    assert_eq!(n, w.props.iter().map(|p| p.body.grid.count).collect::<Vec<_>>());
}

/// La tabella da guardare quando si ritocca una materia: quanto resta del campione dopo ogni arma.
#[test]
fn ogni_materia_si_rompe_a_modo_suo() {
    let mut t = std::collections::HashMap::new();
    for m in prop::SAMPLES {
        let mut row = vec![];
        for (shot, n) in [(&BURST, 12), (&SLUG, 2), (&BLAST, 1), (&FLAME, 40)] {
            let (edge, g) = prop::sample(m);
            let mut w = solo(g);
            let front = w.props[0].body.grid.dims.z as f32 * w.props[0].body.grid.size - edge;
            for k in 0..n {
                let j = |s| (voxel::hash3(IVec3::splat(k), s) - 0.5) * 0.2;
                hit(&mut w, vec3(edge + 0.64 + j(1), 0.7 + j(2), front - 0.03), Vec3::NEG_Z, shot);
                run(&mut w, 0.1);
            }
            let big = w.chunks.len();
            run(&mut w, if shot.heat > 0.4 { 6.0 } else { 1.5 });
            row.push((left(&w) * 100.0, big));
        }
        println!(
            "MATERIA {:<10} raffica {:?}  pieno {:?}  esplosivo {:?}  fuoco {:?}",
            matter::of(m).name,
            row[0],
            row[1],
            row[2],
            row[3]
        );
        t.insert(m, row);
    }
    let r = |m: u8, k: usize| t[&m][k];
    assert!(r(mat::IRON, 0).0 > 97.0, "la raffica non deve bucare il ferro");
    assert!(r(mat::CONCRETE, 0).0 > r(mat::STONE, 0).0, "il cemento regge più del mattone");
    assert!(r(mat::GLASS, 1).0 < 60.0 && r(mat::GLASS, 1).1 > 5, "il vetro va in frantumi");
    assert!(r(mat::STONE, 1).1 > 0, "dal mattone saltano blocchi");
    assert!(r(mat::EARTH, 1).1 == 0, "la sabbia non fa blocchi");
    assert!(r(mat::WOOD, 3).0 < 85.0, "il legno brucia");
    for m in [mat::STONE, mat::CONCRETE, mat::GLASS, mat::IRON] {
        assert!(r(m, 3).0 > 90.0, "{} non brucia", matter::of(m).name);
    }
}

#[test]
fn rotte_le_assi_la_sabbia_esce() {
    let mut w = solo(prop::sandbox());
    let out = |w: &World| w.props[0].body.grid.count_of(|m, p| m == mat::EARTH && p.z > 2.8);
    assert_eq!(out(&w), 0);
    for x in [1.7, 2.3, 2.9] {
        hit(&mut w, vec3(x, 0.6, 2.68), Vec3::NEG_Z, &SLUG);
        run(&mut w, 0.5);
    }
    run(&mut w, 3.0);
    println!("sabbia uscita: {}", out(&w));
    assert!(out(&w) > 60 && !w.props[0].flowing);
}

/// Il ferro dentro la soletta la tiene su: lo stesso portale senza ferri non sta in piedi.
#[test]
fn il_ferro_armato_conta() {
    let mut g = prop::portal();
    assert!(solo(g.clone()).props[0].check().loose.is_empty());
    g.cells.iter_mut().filter(|m| **m == mat::IRON).for_each(|m| *m = mat::CONCRETE);
    assert!(!solo(g).props[0].check().loose.is_empty());
}

#[test]
fn la_torre_crolla_senza_due_gambe() {
    let mut w = solo(prop::tower());
    let cut = |w: &mut World, x: f32| {
        for k in 0..3 {
            hit(w, vec3(x, 0.8 + 0.1 * k as f32, 2.64), Vec3::NEG_Z, &SLUG);
        }
    };
    cut(&mut w, 1.36);
    run(&mut w, 1.5);
    assert!(left(&w) > 0.9, "con tre gambe deve reggere: {}", left(&w));
    cut(&mut w, 2.64);
    let t = std::time::Instant::now();
    run(&mut w, 4.0);
    println!(
        "torre: resta {:.2}, pezzi {}, passo {:.2} ms",
        left(&w),
        w.chunks.len(),
        t.elapsed().as_secs_f32() * 1000.0 / 240.0
    );
    assert!(!w.chunks.is_empty());
    let g = &w.props[0].body.grid;
    assert!(g.count_of(|m, p| m == mat::IRON && p.y > 2.5) == 0, "il serbatoio è ancora in aria");
}

#[test]
fn la_tettoia_brucia_e_crolla() {
    let mut w = solo(prop::shed());
    for _ in 0..12 {
        hit(&mut w, vec3(1.6, 2.4, 2.35), Vec3::NEG_Z, &FLAME);
    }
    assert!(w.props[0].body.grid.burning());
    let mut worst = 0.0f32;
    for s in 0..6 {
        let t = std::time::Instant::now();
        run(&mut w, 10.0);
        worst = worst.max(t.elapsed().as_secs_f32() * 1000.0 / 600.0);
        println!(
            "fuoco {} s: resta {:.2}, pezzi {}, brace {}",
            (s + 1) * 10,
            left(&w),
            w.chunks.len(),
            w.props[0].body.grid.count_of(|m, _| m == mat::EMBER)
        );
    }
    println!("passo medio peggiore {worst:.2} ms");
    assert!(left(&w) < 0.6);
}
