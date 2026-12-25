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
        // i pezzi di un portale che si compone sono ancora sotto terra
        let rising = w.portals.iter().any(|p| p.pieces.iter().any(|q| q.body.id == b.id));
        // si guarda il baricentro: l'angolo della griglia di un pezzo lungo può stare dentro una parete.
        // Contro una parete ripida pochi centimetri di lato sono metri di dislivello, da cui la soglia larga.
        let c = b.pose.transform_point(b.grid.centroid());
        let low = w.soil.at(c);
        assert!(c.y > low - 2.5 || rising || b.grid.count == 0, "pezzo caduto nel vuoto: {c}, terreno {low}");
        assert_eq!(b.grid.count, b.grid.solid().count());
    }
}
fn labels(w: &World) -> Vec<String> {
    w.ev.iter().filter_map(|e| if let Ev::Label(s) = e { Some(s.clone()) } else { None }).collect()
}
fn world() -> World {
    World::new(1)
}

#[test]
fn muro_regge_poi_crolla() {
    let mut w = world();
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

// ------------------------------------------------------------------ materie

/// Mondo con una sola struttura.
fn solo(g: Grid) -> World {
    let mut w = World::new(1);
    for p in std::mem::take(&mut w.props) {
        w.phys.remove_collider(p.collider.unwrap());
    }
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

fn empty() -> World {
    let mut w = solo(prop::container());
    let p = w.props.pop().unwrap();
    w.phys.remove_collider(p.collider.unwrap());
    w
}
/// Un blocco solo, staccato e lasciato cadere in `at`: maceria vera, non struttura.
fn rubble(w: &mut World, size: Vec3, m: u8, at: Vec3) {
    let g = Grid::build(Vec3::ZERO, size, 0.08, |_, _| m);
    w.spawn_chunk(g, Pose::from_translation(at), Vec3::ZERO, Vec3::ZERO, 2);
}
fn walk(w: &mut World, secs: f32, mv: Vec2, jump: bool) {
    for k in 0..(secs / DT) as usize {
        w.step(&[Input { mv, jump: jump && k == 0, ..idle() }]);
        check(w);
    }
}

#[test]
fn le_macerie_fermano_chi_cammina() {
    let mut w = empty();
    // una lastra alta un metro davanti a chi gioca
    rubble(&mut w, vec3(3.2, 1.04, 0.96), mat::CONCRETE, vec3(-1.6, 0.0, 0.0));
    run(&mut w, 1.0);
    w.players[0].pos = vec3(0.0, 0.0, 4.0);
    walk(&mut w, 2.0, Vec2::Y, false);
    let p = w.players[0].pos;
    println!("fermo contro la lastra a z {:.2}, y {:.2}", p.z, p.y);
    assert!(p.z > 1.1 && p.y < 0.1, "l'ha attraversata: {p}");
    // con un salto ci sale sopra e ci resta
    walk(&mut w, 0.55, Vec2::Y, true);
    walk(&mut w, 1.0, Vec2::ZERO, false);
    let p = w.players[0].pos;
    println!("in piedi sulla lastra a y {:.2}, z {:.2}", p.y, p.z);
    assert!((0.9..1.2).contains(&p.y) && w.players[0].grounded, "non ci sta sopra: {p}");
    // da lassù può saltare di nuovo
    walk(&mut w, 0.2, Vec2::ZERO, true);
    assert!(w.players[0].pos.y > 1.5);
}

#[test]
fn gradini_bassi_e_pezzi_leggeri_non_bloccano() {
    let mut w = empty();
    rubble(&mut w, vec3(3.2, 0.32, 1.6), mat::CONCRETE, vec3(-1.6, 0.0, 0.0));
    rubble(&mut w, vec3(0.24, 0.24, 0.24), mat::WOOD, vec3(-0.12, 0.0, 3.0));
    run(&mut w, 1.0);
    w.players[0].pos = vec3(0.0, 0.0, 4.5);
    walk(&mut w, 0.75, Vec2::Y, false);
    let mut top = 0.0f32;
    for _ in 0..60 {
        walk(&mut w, DT * 1.5, Vec2::Y, false);
        top = top.max(w.players[0].pos.y);
    }
    let p = w.players[0].pos;
    println!("scavalcato: y massima {top:.2}, arrivato a z {:.2}", p.z);
    assert!(p.z < -0.5 && (0.25..0.5).contains(&top), "{p} {top}");
}

#[test]
fn le_strutture_in_piedi_reggono_chi_ci_sale() {
    let mut w = solo(Grid::build(Vec3::ZERO, vec3(3.2, 1.04, 3.2), 0.08, |_, _| mat::CONCRETE));
    w.players[0].pos = vec3(1.6, 2.0, 1.6);
    run(&mut w, 1.5);
    let y = w.players[0].pos.y;
    assert!((1.0..1.15).contains(&y), "altezza {y}");
    // e il fianco lo ferma
    w.players[0].pos = vec3(1.6, 0.0, 6.0);
    walk(&mut w, 1.5, Vec2::Y, false);
    assert!(w.players[0].pos.z > 3.4, "{}", w.players[0].pos);
}

/// Un crollo addosso sposta chi gioca, non lo lascia incastrato dentro.
#[test]
fn un_crollo_addosso_non_incastra() {
    let mut w = empty();
    w.players[0].pos = vec3(0.0, 0.0, 0.0);
    rubble(&mut w, vec3(1.6, 0.48, 1.6), mat::CONCRETE, vec3(-0.8, 3.0, -0.6));
    run(&mut w, 2.5);
    let from = w.players[0].pos;
    walk(&mut w, 1.5, Vec2::Y, false);
    let p = w.players[0].pos;
    println!("sotto il crollo: {from} poi {p}");
    assert!(p.distance(from) > 1.0, "incastrato: {from} {p}");
}

/// Camminare contro muri e rovine deve costare poco.
#[test]
fn camminare_costa_poco() {
    let mut w = World::range(Mode::Dummy, 1);
    for (name, x, z) in [("aperto", 0.0, 6.0), ("campioni", 1.0, -1.0), ("tettoia", -8.5, -7.6), ("muro", 1.0, -15.0)] {
        w.players[0].pos = vec3(x, 0.0, z);
        let (t, mut worst) = (std::time::Instant::now(), 0.0f32);
        for _ in 0..60 {
            let t = std::time::Instant::now();
            w.step(&[Input { mv: Vec2::Y, ..idle() }]);
            worst = worst.max(t.elapsed().as_secs_f32() * 1000.0);
        }
        println!("PASSI {name}: medio {:.2} ms, peggiore {worst:.2}", t.elapsed().as_secs_f32() * 1000.0 / 60.0);
        println!("   arrivato a {}", w.players[0].pos);
    }
}

// ------------------------------------------------------------------ scorticato

use super::flayed::{Act as Do, Bit};

/// Uno scorticato solo su terreno vuoto, a 14 metri da chi gioca.
fn arena(n: usize) -> World {
    let mut w = empty();
    w.pack.clear();
    w.fleas.clear();
    w.players[0].pos = vec3(0.0, 0.0, 8.0);
    for k in 0..n {
        w.spawn_flayed(vec3((k % 4) as f32 * 1.6, 0.0, -6.0 - (k / 4) as f32 * 1.8), std::f32::consts::PI, Mode::Fight);
    }
    w
}
/// Spara verso un punto del pezzo `b`, da chi gioca.
fn shoot_bit(w: &mut World, b: Bit, off: Vec3, shot: &Shot, n: usize) {
    let Some(f) = w.pack.first() else { return };
    let Some(part) = f.part(b) else { return };
    let j = |k: u32| (voxel::hash3(IVec3::splat(n as i32), k) - 0.5) * 0.12;
    let at = part.pose.transform_point(off * super::flayed::SIZE) + vec3(j(1), j(2), 0.0);
    let dir = (at - (w.players[0].pos + Vec3::Y * 1.5)).normalize();
    let o = at - dir * 1.2;
    if let Some((t, hit, ..)) = f.raycast(o, dir, 3.0) {
        let mut out = Out::default();
        let mut rng = Rng::new(n as u64 + 11);
        w.pack[0].damage(hit, o + dir * t, dir, shot, &mut rng, &mut out);
        w.absorb(&mut out);
        w.ev.append(&mut out.ev);
    }
}

#[test]
fn scorticato_corre_e_colpisce() {
    let mut w = arena(1);
    assert!(w.pack[0].bodies().all(|b| b.grid.components().len() == 1), "modello con frammenti sciolti");
    println!("cubetti dello scorticato: {:?}", w.pack[0].bodies().map(|b| b.grid.count).collect::<Vec<_>>());
    let mut t = 0.0f32;
    while w.pack[0].pos.distance(w.players[0].pos) > 2.2 && t < 9.0 {
        run(&mut w, 0.1);
        t += 0.1;
    }
    println!("scorticato: 14 m in {t:.1} s");
    assert!(t < 4.5);
    run(&mut w, 2.0);
    assert!(w.players[0].hp < 100.0, "non colpisce mai");
    assert!(w.chunks.is_empty(), "perde pezzi da solo");
}

#[test]
fn scorticato_non_si_ferma_sotto_i_colpi() {
    for (name, shot, gap, bit, off) in [
        ("raffica corpo", &BURST, 6, Bit::Body, vec3(0.1, 0.12, -0.3)),
        ("raffica bocca", &BURST, 6, Bit::Body, vec3(0.0, -0.05, -0.4)),
        ("pieno corpo", &SLUG, 51, Bit::Body, vec3(0.1, 0.12, -0.3)),
        ("pieno bocca", &SLUG, 51, Bit::Body, vec3(0.0, -0.05, -0.4)),
        ("fuoco", &FLAME, 3, Bit::Body, vec3(0.0, 0.1, -0.3)),
    ] {
        let mut w = arena(1);
        run(&mut w, 0.7);
        let (mut n, mut path, mut steps) = (0, 0.0, 0);
        while !w.pack.is_empty() && steps < 1200 {
            if steps % gap == 0 {
                shoot_bit(&mut w, bit, off, shot, n);
                n += 1;
            }
            let was = w.pack.first().map(|f| f.pos);
            w.step(&[idle()]);
            check(&w);
            // chi gioca arretra: così si misura solo la corsa
            w.players[0].pos.z = 25.0;
            if let (Some(a), Some(f)) = (was, w.pack.first()) {
                path += f.pos.z - a.z;
            }
            steps += 1;
        }
        let secs = steps as f32 * DT;
        println!("CARNE {name}: {n} colpi, {secs:.1} s, avanza a {:.1} m/s | {:?}", path / secs, labels(&w).last());
        assert!(w.pack.is_empty(), "{name}: non muore mai");
        assert!(path / secs > 1.5 || secs < 0.5, "{name}: si è fermato");
    }
}

#[test]
fn scorticato_osso_rotto_cade_e_riparte() {
    let mut w = arena(1);
    run(&mut w, 0.6);
    let mut n = 0;
    while w.pack[0].leg(3) > 0.9 && n < 40 {
        shoot_bit(&mut w, Bit::Low(3), vec3(0.03, -0.45, 0.0), &BURST, n);
        n += 1;
        run(&mut w, 0.1);
        w.players[0].pos.z = 25.0;
    }
    println!("osso spezzato con {n} colpi, resta {:.2}: {:?}", w.pack[0].leg(3), w.pack[0].last);
    assert!((2..14).contains(&n));
    assert!(matches!(w.pack[0].act, Do::Fall(_) | Do::Rise));
    run(&mut w, 1.2);
    let z = w.pack[0].pos.z;
    w.players[0].pos.z = 28.0;
    run(&mut w, 1.0);
    println!("zoppo: {:.1} m/s", w.pack[0].pos.z - z);
    assert!((1.5..4.0).contains(&(w.pack[0].pos.z - z)));
}

#[test]
fn scorticato_senza_zampe_si_trascina() {
    let mut w = arena(1);
    for k in 0..6 {
        for n in 0..30 {
            if w.pack[0].leg(k) > 0.0 {
                shoot_bit(&mut w, Bit::Low(k), vec3(0.0, -0.10, 0.0), &SLUG, n);
                w.pack[0].pool = 1.0;
            }
        }
        assert_eq!(w.pack[0].leg(k), 0.0, "zampa {k} non si stacca");
    }
    run(&mut w, 1.5);
    let z = w.pack[0].pos.z;
    w.players[0].pos.z = 20.0;
    run(&mut w, 3.0);
    println!("senza zampe: {:.2} m/s, alto {:.2}, {:?}", (w.pack[0].pos.z - z) / 3.0, w.pack[0].y, w.pack[0].last);
    assert!(w.pack[0].pos.z - z > 0.6 && w.pack[0].y < 0.45);
}

#[test]
fn scorticato_vola_e_si_rigira() {
    let mut w = arena(3);
    run(&mut w, 0.5);
    let at = w.pack[0].pos + vec3(-2.2, 0.2, 1.0);
    let mut out = Out::default();
    w.blast(at, &mut out);
    w.absorb(&mut out);
    w.ev.append(&mut out.ev);
    let mut top: f32 = 0.0;
    for _ in 0..200 {
        run(&mut w, DT * 1.01);
        top = w.pack.iter().fold(top, |m, f| m.max(f.y));
    }
    println!("esplosione: vola fino a {top:.1}, {:?}", labels(&w));
    assert!(top > 1.2);
    assert!(w.pack.iter().all(|f| matches!(f.act, Do::Run | Do::Raise(_) | Do::Stab { .. } | Do::Leap { .. })));
}

#[test]
fn branco_lungo_non_si_rompe() {
    let mut w = World::range(Mode::Dummy, 1);
    w.spawn_pack(12, Mode::Fight);
    let (mut worst, mut sum) = (0.0f32, 0.0);
    let steps = 900;
    for n in 0..steps {
        let mut inp = idle();
        if let Some(f) = w.pack.iter().min_by(|a, b| a.pos.z.total_cmp(&b.pos.z).reverse()) {
            let p = w.players[0].pos + Vec3::Y * 1.62;
            inp.ray_o = p;
            inp.ray_d = (f.center() - p).normalize();
            inp.yaw = (-inp.ray_d.x).atan2(-inp.ray_d.z);
            inp.fire = true;
            inp.arm = [Arm::Burst, Arm::Slug, Arm::Flame, Arm::Blast][n / 150 % 4];
        }
        let t = std::time::Instant::now();
        w.step(&[inp]);
        let ms = t.elapsed().as_secs_f32() * 1000.0;
        (worst, sum) = (worst.max(ms), sum + ms);
        check(&w);
        for f in &w.pack {
            assert!(f.y > 0.1 && f.y < 6.0, "altezza {}", f.y);
        }
    }
    println!(
        "BRANCO di 12: medio {:.2} ms, peggiore {worst:.1}, abbattuti {}, pezzi {}",
        sum / steps as f32,
        w.kills,
        w.chunks.len()
    );
    let mut l = labels(&w);
    l.sort();
    let mut seen: Vec<(String, usize)> = vec![];
    for s in l {
        match seen.last_mut() {
            Some(x) if x.0 == s => x.1 += 1,
            _ => seen.push((s, 1)),
        }
    }
    seen.iter().for_each(|x| println!("  {} x{}", x.0, x.1));
    assert!(w.kills > 2);
}

// ------------------------------------------------------------------ pulci, rito, portale

use super::flea::Bit as Tiny;
use super::swarm::{MAX_FLAYED, MAX_FLEAS, NEED};

/// `n` pulci su terreno vuoto, a undici metri da chi gioca.
fn swarm(n: usize) -> World {
    let mut w = arena(0);
    w.spawn_swarm(n, Mode::Fight);
    w
}
/// Un colpo solo in un punto preciso di una pulce.
fn prick(w: &mut World, i: usize, b: Tiny, off: Vec3, shot: &Shot) {
    let at = w.fleas[i].part(b).unwrap().pose.transform_point(off);
    let mut out = Out::default();
    w.fleas[i].damage(b, at, Vec3::NEG_Z, shot, &mut Rng::new(5), &mut out);
    w.absorb(&mut out);
}
fn wait(w: &mut World, max: f32, done: impl Fn(&World) -> bool) -> f32 {
    let mut t = 0.0f32;
    while !done(w) && t < max {
        run(w, DT * 1.01);
        t += DT;
    }
    t
}

#[test]
fn pulci_circondano_e_mordono() {
    let mut w = swarm(10);
    w.fleas.iter().for_each(|f| assert!(f.bodies().all(|b| b.grid.components().len() == 1), "frammenti sciolti"));
    println!("cubetti della pulce: {:?}", w.fleas[0].bodies().map(|b| b.grid.count).collect::<Vec<_>>());
    let (mut gap_sum, mut near) = (0.0, 0.0);
    for k in 0..12 * 60 {
        w.calm = 9.0; // niente rito
        w.step(&[idle()]);
        check(&w);
        if k >= 5 * 60 {
            let p = w.players[0].pos;
            let mut a: Vec<f32> = w.fleas.iter().map(|f| (f.pos.x - p.x).atan2(f.pos.z - p.z)).collect();
            a.sort_by(f32::total_cmp);
            let last = a[0] + std::f32::consts::TAU - a[a.len() - 1];
            gap_sum += a.windows(2).map(|w| w[1] - w[0]).fold(last, f32::max) / 420.0;
            near += w.fleas.iter().map(|f| f.pos.distance(p)).sum::<f32>() / a.len() as f32 / 420.0;
        }
    }
    println!(
        "SCIAME: varco medio {:.0} gradi, distanza media {near:.1}, vita {:.0}",
        gap_sum.to_degrees(),
        w.players[0].hp
    );
    assert!(gap_sum.to_degrees() < 110.0, "non lo circondano");
    assert!((1.2..4.0).contains(&near));
    assert!(w.players[0].hp < 90.0);
}

#[test]
fn pulce_un_colpo_e_muore_ma_senza_zampe_avanza() {
    for (name, shot) in [("raffica", &BURST), ("pieno", &SLUG)] {
        let mut w = swarm(1);
        run(&mut w, 0.4);
        prick(&mut w, 0, Tiny::Body, Vec3::ZERO, shot);
        run(&mut w, 0.1);
        assert!(w.fleas.is_empty(), "{name}: ancora viva");
        println!("pulce, {name}: {} pezzi a terra", w.chunks.len());
        assert_eq!(w.squashed, 1);
    }
    let mut w = swarm(1);
    for (legs, least) in [(1, 1.2), (0, 0.25)] {
        prick(&mut w, 0, Tiny::Shin(legs), vec3(0.0, -0.2, 0.0), &BURST);
        assert_eq!(w.fleas[0].legs(), legs);
        w.players[0].pos.z = 28.0;
        run(&mut w, 1.5);
        let z = w.fleas[0].pos.z;
        run(&mut w, 3.0);
        println!("pulce con {legs} zampe: {:.1} m/s", (w.fleas[0].pos.z - z) / 3.0);
        assert!((w.fleas[0].pos.z - z) / 3.0 > least);
    }
    // il fuoco la accende e la cuoce in poco tempo
    let mut w = swarm(1);
    prick(&mut w, 0, Tiny::Body, Vec3::ZERO, &FLAME);
    assert!(w.fleas[0].burning);
    let t = wait(&mut w, 6.0, |w| w.fleas.is_empty());
    println!("pulce in fiamme: {t:.1} s");
    assert!((0.8..3.0).contains(&t));
}

#[test]
fn rito_apre_il_portale() {
    let mut w = swarm(8);
    let start = wait(&mut w, 20.0, |w| w.rite.as_ref().is_some_and(|r| r.mark.cut > 0.0));
    assert_eq!(w.fleas.iter().filter(|f| f.held()).count(), NEED);
    let low = w.fleas.iter().filter(|f| f.held()).map(|f| f.center().y).fold(9.0, f32::min);
    // ognuna sta davvero sulla sua punta della stella
    let (mark, seats) = w.rite.as_ref().map(|r| (r.mark, r.seats)).unwrap();
    for (k, id) in seats.iter().enumerate() {
        let f = w.fleas.iter().find(|f| Some(f.id) == *id).unwrap();
        let seat = if k < 5 { swarm::point(mark.at, mark.yaw, k) } else { mark.at };
        let off = f.pos.distance(seat);
        assert!(off < 0.1, "la pulce {k} è a {off:.2} m dalla sua punta");
    }
    let draw = wait(&mut w, 10.0, |w| !w.portals.is_empty());
    println!("RITO: impalate dopo {start:.1} s, stella incisa in {draw:.1} s, corpi a {low:.2} m");
    assert!(start < 14.0 && (3.0..6.0).contains(&draw) && (0.55..0.8).contains(&low));
    run(&mut w, 1.5);
    assert!(w.fleas.iter().all(|f| !f.held()), "restano impalate");
}

#[test]
fn rito_si_spezza_sotto_le_sei() {
    let mut w = swarm(8);
    wait(&mut w, 20.0, |w| w.rite.as_ref().is_some_and(|r| r.mark.cut > 0.2));
    for left in [7, 6, 5] {
        let i = w.fleas.iter().position(|f| f.held()).unwrap();
        // una cade col corpo, una perché le si spezza lo spillo
        if left == 6 {
            prick(&mut w, i, Tiny::Shin(0), vec3(0.0, -0.2, 0.0), &BURST);
            run(&mut w, 0.1);
            assert!(!w.fleas[i].held());
        }
        prick(&mut w, i, Tiny::Body, Vec3::ZERO, &BURST);
        run(&mut w, 0.1);
        assert_eq!(w.fleas.len(), left);
        let r = w.rite.as_ref().unwrap();
        assert_eq!(r.broken, left < NEED, "con {left}");
        if left == 7 {
            // un'altra prende il posto e si riparte
            let was = r.mark.cut;
            let t = wait(&mut w, 8.0, |w| w.rite.as_ref().is_none_or(|r| r.mark.cut > was));
            println!("sostituita in {t:.1} s");
            assert!(w.rite.is_some() && t < 7.0);
        }
    }
    run(&mut w, 6.0);
    assert!(w.portals.is_empty() && w.rite.is_none());
    assert!(w.fleas.iter().all(|f| !f.held()));
}

#[test]
fn portale_genera_col_tetto_e_si_chiude() {
    let mut w = swarm(0);
    w.open_portal(vec3(0.0, 0.0, 0.0), std::f32::consts::PI);
    let g = &w.portals[0].body.grid;
    println!("cubetti del portale: {} in {:?}, pezzi {}", g.count, g.dims, g.components().len());
    let (mut sum, mut worst) = (0.0, 0.0f32);
    for _ in 0..60 * 60 {
        w.calm = 9.0;
        let t = std::time::Instant::now();
        w.step(&[idle()]);
        let ms = t.elapsed().as_secs_f32() * 1000.0;
        (sum, worst) = (sum + ms / 3600.0, worst.max(ms));
        assert!(w.fleas.len() <= MAX_FLEAS && w.pack.len() <= MAX_FLAYED);
    }
    check(&w);
    println!(
        "PORTALE 60 s: {} pulci, {} scorticati, passo {sum:.2} ms (picco {worst:.1})",
        w.fleas.len(),
        w.pack.len()
    );
    assert!(w.fleas.len() == MAX_FLEAS && w.pack.len() == MAX_FLAYED);
    // uccisi tutti, ricomincia: è senza fine
    (w.fleas, w.pack) = (vec![], vec![]);
    run(&mut w, 9.0);
    assert!(w.fleas.len() + w.pack.len() >= 2);
    for (name, shot, knot, range) in [
        ("raffica sul nucleo", &BURST, true, 6..30),
        ("raffica sulla carne", &BURST, false, 12..80),
        ("pieno sul nucleo", &SLUG, true, 2..8),
    ] {
        let mut w = swarm(0);
        w.open_portal(Vec3::ZERO, 0.0);
        run(&mut w, 3.2);
        let mut n = 0;
        while w.portals[0].alive && n < 100 {
            let a = if knot { 1.0 } else { 0.5 } * std::f32::consts::TAU / 5.0;
            let j = |k: u32| (voxel::hash3(IVec3::splat(n), k) - 0.5) * if knot { 0.14 } else { 0.40 };
            let to = if knot { swarm::knot(a) } else { w.portals[0].mid() + vec3(a.sin() * 1.12, a.cos() * 1.22, 0.0) };
            let at = to + vec3(j(1), j(2), 2.0);
            if let (t, Target::Portal(0), ..) = w.raycast(at, Vec3::NEG_Z, 4.0) {
                let mut out = Out::default();
                w.portals[0].damage(at + Vec3::NEG_Z * t, Vec3::NEG_Z, shot, &mut out);
                w.absorb(&mut out);
            }
            n += 1;
        }
        println!("PORTALE {name}: chiuso con {n} colpi, {} pezzi", w.chunks.len());
        assert!(range.contains(&n), "{name}: {n}");
        // il vortice si mangia l'anello, poi scoppia e i pezzi volano
        assert!(w.portals[0].pieces.len() >= 8 && w.portals[0].hole() > 0.5);
        run(&mut w, 1.4);
        assert!(w.portals[0].pieces.is_empty() && w.chunks.len() >= 8, "{} pezzi", w.chunks.len());
        run(&mut w, 1.6);
        assert!(w.portals.is_empty());
        let left = w.fleas.len() + w.pack.len();
        run(&mut w, 6.0);
        assert_eq!(left, w.fleas.len() + w.pack.len(), "genera ancora");
    }
}

/// Camminando sul piano, sui bordi e tra i detriti i piedi non devono "staccarsi" a singhiozzo: a ogni
/// distacco si perdeva il controllo e l'angelo scattava.
#[test]
fn camminata_senza_singhiozzi() {
    for (name, start, mv, sprint) in [
        ("piano", vec3(0.0, 0.0, 25.0), Vec2::Y, false),
        ("di corsa", vec3(3.0, 0.0, 25.0), Vec2::Y, true),
        ("di lato", vec3(-12.0, 0.0, 22.0), Vec2::X, false),
        ("su una lastra caduta", vec3(0.0, 0.5, 26.0), Vec2::Y, false),
    ] {
        let mut w = arena(0);
        w.players[0].pos = start;
        let inp = Input { mv, sprint, ..idle() };
        if start.y > 0.0 {
            rubble(&mut w, vec3(2.0, 0.4, 16.0), mat::CONCRETE, vec3(-1.0, 0.0, 14.0));
            (0..90).for_each(|_| w.step(&[idle()]));
        }
        let (mut air, mut slow, mut worst, mut top) = (0, 0, 0.0f32, 0.0f32);
        let mut last = 0.0;
        for n in 0..150 {
            w.step(&[inp]);
            let p = &w.players[0];
            let v = (p.pos - p.prev).with_y(0.0).length() / DT;
            if n > 30 {
                air += (p.air > 0.09) as i32;
                slow += (v < if sprint { 7.0 } else { 4.6 }) as i32;
                worst = worst.max((v - last as f32).abs());
                top = top.max(p.pos.y);
            }
            last = v;
        }
        println!("PASSO {name}: in aria {air}, lenti {slow}, sbalzo {worst:.2}, quota {top:.3}");
        assert!(air == 0 && slow == 0 && worst < 0.5, "{name}");
    }
}

// -------------------------------------------------------------------- rigattiere

/// Campo prova con un rigattiere e nessun altro.
fn junkyard(at: Vec3, player: Vec3) -> World {
    let mut w = World::range(Mode::Dummy, 1);
    w.pack.clear();
    w.fleas.clear();
    w.players[0].pos = player;
    w.spawn_hoarder(at, 0.0, Mode::Fight);
    w
}

#[test]
fn rigattiere_si_fa_la_corazza() {
    let mut w = junkyard(vec3(-3.0, 0.0, -6.2), vec3(1.0, 0.0, 14.0));
    assert_eq!(w.hoard[0].load(), 0);
    let mut last = 0;
    let t0 = w.time;
    while w.hoard[0].seeking && w.time - t0 < 60.0 {
        w.step(&[idle()]);
        let h = &w.hoard[0];
        if (w.time * 60.0) as u32 % 60 == 0 && w.time - t0 > 13.0 {
            println!("RIGATT   {:.1} {:?} {:?} {:.1}", w.time - t0, h.act, h.loot, h.pos);
        }
        if h.load() != last {
            last = h.load();
            println!("RIGATT {:.1} s: {last} pezzi, in {:.1}", w.time - t0, h.pos);
        }
    }
    println!("RIGATT corazzato dopo {:.1} s con {last} pezzi: {:?}", w.time - t0, labels(&w));
    assert!(last >= 18, "{last}, {:?} {:?} {:?}", w.hoard[0].act, w.hoard[0].loot, w.hoard[0].pos);
    let kinds: std::collections::BTreeSet<u8> =
        (0..hoarder::SPOTS).filter_map(|k| w.hoard[0].slab(k)).map(|s| s.body.grid.main()).collect();
    println!("RIGATT materie addosso {kinds:?}");
}

/// Rigattiere già corazzato, fermo.
fn armoured() -> World {
    let mut w = junkyard(vec3(-3.0, 0.0, -6.2), vec3(1.0, 0.0, 14.0));
    for _ in 0..3600 {
        if !w.hoard[0].seeking {
            break;
        }
        w.step(&[idle()]);
    }
    assert!(!w.hoard[0].seeking);
    w.ev.clear();
    w
}
/// Spara da tutti i lati, dove c'è corazza, finché `done`. Restituisce i colpi.
fn strip(w: &mut World, shot: &Shot, max: usize, done: impl Fn(&World) -> bool) -> usize {
    let (mut n, mut miss) = (0, 0);
    while n < max && miss < max * 9 {
        if done(w) {
            return n;
        }
        let Some(h) = w.hoard.first() else { return n };
        let Some(s) = (0..hoarder::SPOTS).map(|k| (k * 7 + n / 6 * 5 + miss) % hoarder::SPOTS).find_map(|k| h.slab(k))
        else {
            return n;
        };
        let to = s.body.pose.translation;
        let away = (to - h.center() + h.forward() * 0.5).normalize_or(Vec3::Y);
        let w0 = miss as f32;
        let away = (away + vec3(w0.sin(), (w0 * 0.7).cos() * 0.6, (w0 * 1.3).cos()) * (w0 * 0.02).min(0.9)).normalize();
        let from = to + away * 3.0;
        if matches!(h.raycast(from, -away, 9.0), Some((_, hoarder::Hit::Slab(_), ..))) {
            w.test_shot(from, -away, shot);
            n += 1;
        } else {
            miss += 1;
        }
        if (n + miss) % 3 == 0 {
            w.step(&[idle()]);
        }
    }
    max
}

#[test]
fn rigattiere_ogni_arma_lo_spoglia_a_modo_suo() {
    for (name, shot, range) in [("raffica", &BURST, 40..900), ("colpo pieno", &SLUG, 8..60), ("fuoco", &FLAME, 60..900)]
    {
        let mut w = armoured();
        w.hoard[0].mode = Mode::Dummy;
        let had = w.hoard[0].load();
        let n = strip(&mut w, shot, 1500, |w| w.hoard.is_empty() || w.hoard[0].load() <= 3);
        let pool = w.hoard.first().map_or(0.0, |h| h.pool);
        println!("RIGATT {name}: da {had} pezzi a nudo con {n} colpi, carne al {:.0}%", pool * 100.0);
        assert!(range.contains(&n) && pool > 0.5, "{name}: {n}");
    }
    let mut w = armoured();
    w.hoard[0].mode = Mode::Dummy;
    let had = w.hoard[0].load();
    let mut n = 0;
    while w.hoard.first().is_some_and(|h| h.load() > 3) {
        // dove arriverebbe il colpo: sulla superficie, da un fianco e poi dall'altro
        let h = &w.hoard[0];
        let d = vec3([-0.8, 0.8, 0.0][n % 3], -0.45, [0.2, -0.2, -0.9][n % 3]).normalize();
        let from = h.center() - h.forward() * 0.4 + Vec3::Y * 0.4 - d * 5.0;
        let Some((t, ..)) = h.raycast(from, d, 9.0) else { panic!("mancato") };
        let mut out = Out::default();
        w.blast(from + d * (t - 0.05), &mut out);
        w.absorb(&mut out);
        w.step(&[idle()]);
        n += 1;
    }
    println!("RIGATT esplosivo: da {had} pezzi a nudo con {n} colpi, {} vivi", w.hoard.len());
    assert!((2..=6).contains(&n));
}

#[test]
fn rigattiere_spogliato_scappa_e_si_rifa() {
    let mut w = armoured();
    // chi spara gli sta davanti, vicino
    let h = &w.hoard[0];
    w.players[0].pos = h.pos + h.forward() * 4.5;
    strip(&mut w, &SLUG, 80, |w| w.hoard[0].seeking);
    assert!(w.hoard[0].seeking, "{}", w.hoard[0].load());
    let (n0, p0) = (w.hoard[0].load(), w.players[0].pos);
    let (mut far, mut most) = (0.0f32, n0);
    for _ in 0..(60 * 25) {
        w.step(&[idle()]);
        let h = &w.hoard[0];
        far = far.max(h.pos.distance(p0));
        most = most.max(h.load());
    }
    println!("RIGATT spogliato a {n0} pezzi: si allontana fino a {far:.1} m, torna a {most} pezzi. {:?}", labels(&w));
    assert!(most >= 9, "{most}");
}

#[test]
fn rigattiere_punto_debole_coperto_poi_scoperto() {
    let gland = |w: &World| w.hoard[0].part(hoarder::Bit::Belly).unwrap().pose.transform_point(vec3(0.0, 0.5, 0.42));
    let mut w = armoured();
    w.hoard[0].mode = Mode::Dummy;
    let g = gland(&w);
    let hit = w.test_shot(g + Vec3::Y * 3.0, Vec3::NEG_Y, &BURST);
    assert!(matches!(hit, Some(hoarder::Hit::Slab(_))), "{hit:?}");
    for (name, shot, range) in [("raffica", &BURST, 3..14), ("colpo pieno", &SLUG, 1..4)] {
        for flesh in [false, true] {
            let mut w = junkyard(vec3(20.0, 0.0, 10.0), vec3(1.0, 0.0, 14.0));
            w.hoard[0].mode = Mode::Dummy;
            let mut n = 0;
            while !w.hoard.is_empty() && n < 300 {
                let j = vec3((n as f32 * 2.1).sin(), 0.0, (n as f32 * 1.3).cos()) * 0.35;
                let at = if flesh { w.hoard[0].center() + j * 1.4 } else { gland(&w) + j * 0.2 };
                let d = if flesh { vec3(0.0, -0.3, 1.0).normalize() } else { Vec3::NEG_Y };
                w.test_shot(at - d * 3.0, d, shot);
                if n % 4 == 0 {
                    w.step(&[idle()]);
                }
                n += 1;
                w.hoard.retain(|h| h.alive);
            }
            println!("RIGATT nudo, {name} {}: {n} colpi", if flesh { "sulla carne" } else { "sulla ghiandola" });
            assert!(flesh || range.contains(&n));
            assert!(!flesh || (4..130).contains(&n));
        }
    }
}

#[test]
fn rigattiere_senza_roba_avanza_e_senza_braccia_striscia() {
    let mut w = arena(0);
    w.spawn_hoarder(vec3(0.0, 0.0, -9.0), std::f32::consts::PI, Mode::Fight);
    let mut hurt = 0;
    for _ in 0..600 {
        w.step(&[idle()]);
        hurt += (w.players[0].since_hurt == 0.0) as i32;
    }
    println!("RIGATT nudo senza roba: {hurt} colpi, {:?}", labels(&w));
    assert!(hurt >= 2 && labels(&w).iter().any(|l| l.starts_with("Niente da")));
    for k in 0..2 {
        for _ in 0..90 {
            if !w.hoard[0].has_arm(k) {
                break;
            }
            let p = w.hoard[0].part(hoarder::Bit::Fore(k)).unwrap().pose.transform_point(vec3(0.0, -0.12, 0.0));
            let d = w.hoard[0].forward();
            w.test_shot(p - d * 2.0, d, &SLUG);
            w.step(&[idle()]);
        }
    }
    assert_eq!(w.hoard[0].arms(), 0);
    w.players[0].pos = w.hoard[0].pos + vec3(8.0, 0.0, 0.0);
    let d0 = 8.0;
    run(&mut w, 5.0);
    let d1 = w.hoard[0].pos.distance(w.players[0].pos);
    println!("RIGATT senza braccia: da {d0} m a {d1:.1} m in 5 s");
    assert!(d1 < d0 - 2.0);
}

#[test]
fn rigattieri_a_lungo_non_si_rompono() {
    let mut w = World::range(Mode::Fight, 1);
    for k in 0..3 {
        w.spawn_hoarder(vec3(-8.0 + k as f32 * 7.0, 0.0, -6.0), 0.0, Mode::Fight);
    }
    let (mut worst, mut sum) = (0.0f32, 0.0f32);
    for n in 0..60 * 50 {
        let t = std::time::Instant::now();
        let a = n as f32 * 0.004;
        let inp = Input {
            mv: Vec2::new((n as f32 * 0.02).sin(), 0.4),
            yaw: a,
            fire: true,
            arm: [Arm::Burst, Arm::Slug, Arm::Flame, Arm::Blast][n / 200 % 4],
            ray_o: w.players[0].pos + Vec3::Y * 1.6,
            ray_d: bevy::math::Quat::from_rotation_y(a) * vec3(0.0, -0.05, -1.0).normalize(),
            ..idle()
        };
        w.step(&[inp]);
        let ms = t.elapsed().as_secs_f32() * 1e3;
        (worst, sum) = (worst.max(ms), sum + ms);
        if n % 20 == 0 {
            check(&w);
            for h in &w.hoard {
                assert!(h.bodies().all(|b| b.pose.translation.is_finite() && b.pose.translation.length() < 90.0));
            }
        }
        w.ev.clear();
    }
    println!(
        "RIGATT a lungo: vivi {}, abbattuti {}, passo medio {:.2} ms, peggiore {worst:.1} ms",
        w.hoard.len(),
        w.junked,
        sum / 3000.0
    );
}

// ------------------------------------------------------------------------ armi

/// Angelo in (0, 0, 0) che guarda verso -z, senza strutture.
fn armed(arm: Arm) -> (World, Input) {
    let mut w = arena(0);
    w.players[0].pos = Vec3::ZERO;
    let inp = Input { arm, ray_o: vec3(0.0, 1.62, 0.0), ..idle() };
    for _ in 0..20 {
        w.step(&[inp]);
    }
    (w, inp)
}
/// Comandi per guardare un punto.
fn look(inp: Input, to: Vec3) -> Input {
    let d = (to - inp.ray_o).normalize();
    Input { ray_d: d, yaw: (-d.x).atan2(-d.z), pitch: d.y.asin(), ..inp }
}
fn steps(w: &mut World, inp: Input, n: usize) {
    for _ in 0..n {
        w.step(&[inp]);
        check(w);
    }
}

#[test]
fn caldaia_sale_di_pressione_e_sfiata() {
    let (mut w, inp) = armed(Arm::Boiler);
    steps(&mut w, Input { fire: true, ..look(inp, vec3(0.0, 1.6, -30.0)) }, 240);
    let k = &w.players[0].kit;
    println!("CALDAIA dopo 4 s: pressione {:.2}, colpi {}", k.press, k.tank);
    assert!(k.press > 0.85 && k.tank < 14 && k.tank > 0);
    // in rosso la vampata cuoce le pulci e ribalta gli scorticati, dietro non succede niente
    w.spawn_flea(vec3(0.5, 0.0, -2.0), 0.0, Mode::Dummy);
    w.spawn_flea(vec3(0.0, 0.0, 2.5), 0.0, Mode::Dummy);
    w.spawn_flayed(vec3(-0.6, 0.0, -3.0), 0.0, Mode::Dummy);
    let z = w.pack[0].pos.z;
    steps(&mut w, Input { reload: true, ..inp }, 1);
    assert_eq!(w.fleas.len(), 1);
    steps(&mut w, inp, 40);
    println!("CALDAIA lo sfiato sposta lo scorticato di {:.1} m", z - w.pack[0].pos.z);
    assert!(z - w.pack[0].pos.z > 1.5);
    assert!(w.players[0].kit.reload > 0.0);
    steps(&mut w, inp, 60);
    assert!(w.players[0].kit.tank == arms::TANK && w.players[0].kit.press == 0.0);
}

/// Quanti colpi, o raschiate, servono a ogni arma per abbattere uno scorticato fermo.
#[test]
fn quanto_regge_uno_scorticato() {
    for (arm, far, range) in [(Arm::Boiler, 5.0, 6..14), (Arm::Punch, 5.0, 2..4), (Arm::Scraper, 1.7, 3..8)] {
        let (mut w, inp) = armed(arm);
        w.spawn_flayed(vec3(0.0, 0.0, -far), std::f32::consts::PI, Mode::Dummy);
        let (mut n, mut t) = (0, 0);
        while !w.pack.is_empty() && t < 1200 {
            let was = w.players[0].since_shot;
            let c = w.pack[0].center();
            w.step(&[Input { fire: true, ..look(inp, c) }]);
            if w.players[0].since_shot < was {
                n += 1;
                // i colpi lo spostano: qui si misura quanto regge, quindi torna al suo posto
                if let Some(f) = w.pack.first_mut() {
                    f.pos = vec3(0.0, 0.0, -far);
                }
            }
            t += 1;
        }
        println!("SCORTICATO {arm:?}: {n} colpi in {:.1} s", t as f32 * DT);
        assert!(range.contains(&n), "{arm:?} {n}");
    }
}

#[test]
fn punzone_passa_da_parte_a_parte() {
    let (mut w, inp) = armed(Arm::Punch);
    for z in [-5.0, -7.0] {
        w.spawn_flayed(vec3(0.0, 0.0, z), std::f32::consts::PI, Mode::Dummy);
    }
    let to = w.pack[0].center() + Vec3::Y * 0.1;
    steps(&mut w, Input { aim: true, fire: true, ..look(inp, to) }, 1);
    let worn = |f: &Flayed| f.bodies().map(|b| b.grid.count).sum::<usize>();
    let whole = arena(1);
    let n: Vec<usize> = w.pack.iter().map(|f| worn(&whole.pack[0]) - worn(f)).collect();
    println!("PUNZONE cubetti tolti: {n:?}");
    assert!(n.iter().all(|n| *n > 20));
}

#[test]
fn raschiatoio_falcia_e_scardina() {
    let (mut w, inp) = armed(Arm::Scraper);
    for a in [-0.9f32, -0.3, 0.3, 0.9] {
        w.spawn_flea(vec3(a.sin() * 1.9, 0.0, -a.cos() * 1.9), 0.0, Mode::Dummy);
    }
    w.spawn_flea(vec3(0.0, 0.0, 2.0), 0.0, Mode::Dummy);
    let hit = look(inp, vec3(0.0, 0.8, -2.0));
    steps(&mut w, Input { fire: true, ..hit }, 1);
    steps(&mut w, hit, 40);
    assert_eq!(w.fleas.len(), 1, "un colpo falcia tutte quelle davanti, non quella dietro");
    // leva sullo scorticato: ogni volta una zampa
    w.fleas.clear();
    w.spawn_flayed(vec3(0.0, 0.0, -1.9), std::f32::consts::PI, Mode::Dummy);
    let legs = |w: &World| (0..6).filter(|k| w.pack.first().is_some_and(|f| f.leg(*k) > 0.0)).count();
    for want in [5, 4] {
        let hit = look(inp, w.pack[0].center());
        steps(&mut w, Input { heavy: true, ..hit }, 32);
        steps(&mut w, hit, 45);
        assert_eq!(legs(&w), want);
    }
    // e su un muro ne porta via un blocco
    let mut w = world();
    w.players[0].pos = vec3(8.0, 0.0, 1.9);
    let inp = Input { arm: Arm::Scraper, ray_o: vec3(8.0, 1.62, 1.9), ..idle() };
    let n0 = w.props[0].body.grid.count;
    steps(&mut w, Input { heavy: true, ..look(inp, vec3(8.0, 1.0, 0.0)) }, 35);
    steps(&mut w, look(inp, vec3(8.0, 1.0, 0.0)), 45);
    println!("LEVA sul muro: {} cubetti, {} pezzi", n0 - w.props[0].body.grid.count, w.chunks.len());
    assert!(n0 - w.props[0].body.grid.count > 200);
}

#[test]
fn raschiatoio_spoglia_il_rigattiere() {
    let mut w = armoured();
    let load = w.hoard[0].load();
    let at = w.hoard[0].center();
    w.hoard[0].mode = Mode::Dummy;
    w.players[0].pos = vec3(at.x, 0.0, at.z) + w.hoard[0].forward() * 2.4;
    for _ in 0..4 {
        let o = w.players[0].pos + Vec3::Y * 1.62;
        let c = w.hoard[0].slab(0).map_or(w.hoard[0].center(), |s| s.body.pose.translation);
        let inp = look(Input { arm: Arm::Scraper, ray_o: o, ..idle() }, c);
        steps(&mut w, Input { heavy: true, ..inp }, 32);
        steps(&mut w, inp, 45);
    }
    println!("LEVA sul rigattiere: da {load} a {} pezzi con 4 leve", w.hoard[0].load());
    assert!(w.hoard[0].load() + 3 <= load);
}

#[test]
fn colpo_d_ala_sposta_e_si_ricarica() {
    let (mut w, inp) = armed(Arm::Boiler);
    let go = Input { mv: Vec2::X, ..inp };
    steps(&mut w, Input { dash: true, ..go }, 1);
    steps(&mut w, go, 40);
    let far = w.players[0].pos.x;
    steps(&mut w, Input { dash: true, ..inp }, 1);
    let y = (0..40)
        .map(|_| {
            w.step(&[inp]);
            w.players[0].pos.y
        })
        .fold(0.0, f32::max);
    println!("ALA: {far:.1} m di lato, secondo colpo subito dopo {y:.2} m");
    assert!((4.0..9.0).contains(&far) && y < 0.1, "la carica è una sola");
    steps(&mut w, inp, 240);
    steps(&mut w, Input { dash: true, ..inp }, 1);
    let y = (0..60)
        .map(|_| {
            w.step(&[inp]);
            w.players[0].pos.y
        })
        .fold(0.0, f32::max);
    println!("ALA: da fermi sale di {y:.1} m");
    assert!((2.0..4.0).contains(&y));
}

// ------------------------------------------------------------------------ nido

fn nest() -> World {
    let mut w = arena(0);
    w.spawn_nest(Kind::Ossuary, Vec3::ZERO, Vec3::X);
    w.phys.detect_collisions(&(), &());
    w.players[0].pos = vec3(0.0, 0.0, 22.0);
    w
}

#[test]
fn nido_regge_e_si_sveglia_da_vicino() {
    let mut w = nest();
    for (k, p) in w.props.iter().enumerate() {
        let c = p.check();
        assert!(
            c.loose.is_empty() && c.crushed.is_empty(),
            "osso {k}: {} {} {:?}",
            c.loose.len(),
            c.crushed.len(),
            (c.lean, c.crushed.first().map(|i| p.body.grid.cell_of(*i)), p.body.grid.dims)
        );
    }
    run(&mut w, 3.0);
    assert!(w.chunks.is_empty() && w.fleas.is_empty() && w.pack.is_empty());
    assert!(!w.nests[0].awake);
    w.players[0].pos = vec3(0.0, 0.0, 12.0);
    let t = std::time::Instant::now();
    run(&mut w, 40.0);
    println!(
        "NIDO 40 s: {} pulci, {} scorticati, passo medio {:.2} ms",
        w.fleas.len(),
        w.pack.len(),
        t.elapsed().as_secs_f32() * 1000.0 / 2400.0
    );
    assert!((1..=5).contains(&w.fleas.len()) && (1..=7).contains(&w.pack.len()));
    assert!(w.portals.is_empty(), "da solo non apre portali");
}

#[test]
fn nido_si_assalta_e_si_purifica() {
    // quanto regge una sacca
    for (arm, range) in [(Arm::Boiler, 8..30), (Arm::Punch, 2..12), (Arm::Scraper, 3..14)] {
        let mut w = nest();
        let c = w.nests[0].sacs[0].center();
        let from = if arm == Arm::Scraper { 1.7 } else { 5.0 };
        let out = vec3(c.x, 0.0, c.z).normalize();
        w.players[0].pos = out * (vec3(c.x, 0.0, c.z).length() + from);
        let (mut n, mut t) = (0, 0);
        while w.nests[0].sacs[0].alive && t < 1800 {
            (w.fleas, w.pack) = (vec![], vec![]);
            let was = w.players[0].since_shot;
            let o = w.players[0].pos + Vec3::Y * 1.62;
            let inp = look(Input { arm, ray_o: o, ..idle() }, c);
            w.step(&[Input { fire: true, ..inp }]);
            n += (w.players[0].since_shot < was) as usize;
            t += 1;
        }
        println!("SACCA {arm:?}: {n} colpi in {:.1} s", t as f32 * DT);
        assert!(range.contains(&n), "{arm:?} {n}");
    }
    let mut w = nest();
    w.players[0].pos = vec3(0.0, 0.0, 28.0);
    // con le sacche vive lo sporco torna, e pulire non basta
    let mut out = Out::default();
    w.scour(Vec3::ZERO, 20.0, Vec3::Y, 1.0, |_| 2.0, &mut out);
    assert!(w.nests[0].filth.left() == 0.0);
    run(&mut w, 12.0);
    let n = &w.nests[0];
    println!("NIDO sporco ricresciuto in 12 s: {:.0}%", n.filth.left() * 100.0);
    assert!(n.pure.is_none() && n.filth.left() > 0.05);
    // rotte tutte, si cammina raschiando finché la zona si libera
    for k in 0..4 {
        for _ in 0..40 {
            let c = w.nests[0].sacs[k].center();
            w.hit_sac((0, k), c + Vec3::X * 0.4, Vec3::NEG_X, &SLUG, &mut out);
        }
        assert!(!w.nests[0].sacs[k].alive);
    }
    w.absorb(&mut out);
    let was = w.nests[0].filth.left();
    run(&mut w, 3.0);
    assert!(w.nests[0].filth.left() <= was, "senza sacche non ricresce");
    let mut n = nest();
    n.nests[0].sacs.iter_mut().for_each(|s| s.alive = false);
    let mut t = 0.0f32;
    while n.nests[0].pure.is_none() && t < 120.0 {
        // spirale verso il centro, raschiando di continuo
        let r = (7.5 - t * 0.17).max(0.5);
        let a = t * 4.2 / r.max(1.5);
        let to = vec3(a.sin() * r, 0.0, a.cos() * r);
        let p = n.players[0].pos;
        let d = (to - p).normalize_or(Vec3::Z);
        n.players[0].pos = to;
        let o = to + Vec3::Y * 1.62;
        let inp = look(Input { arm: Arm::Scraper, ray_o: o, fire: true, ..idle() }, to + d * 3.0);
        n.step(&[inp]);
        t += DT;
    }
    println!("NIDO purificato in {t:.0} s di raschiatoio");
    assert!(t < 60.0);
    run(&mut n, 3.0);
    assert!(n.nests[0].filth.left() == 0.0);
    println!("NIDO alla fine {} pezzi d'osso a terra", n.chunks.len());
    assert!(n.chunks.len() >= 6, "le costole crollano");
}

fn lair(kind: Kind) -> World {
    let mut w = arena(0);
    w.spawn_nest(kind, Vec3::ZERO, Vec3::X);
    w.phys.detect_collisions(&(), &());
    w.players[0].pos = vec3(28.0, 0.0, 0.0);
    w
}
const KINDS: [Kind; 5] = [Kind::Den, Kind::Ossuary, Kind::Spire, Kind::Burrow, Kind::Crypt];

#[test]
fn nidi_di_ogni_tipo_reggono() {
    for kind in KINDS {
        let t = std::time::Instant::now();
        let mut w = lair(kind);
        let made = t.elapsed().as_secs_f32();
        for (k, p) in w.props.iter().enumerate() {
            let t = std::time::Instant::now();
            let c = p.check();
            let g = &p.body.grid;
            if g.cells.len() > 100_000 {
                println!("NIDO {kind:?} controllo {:.1} ms, {} cubetti", t.elapsed().as_secs_f32() * 1e3, g.count);
            }
            assert!(
                c.loose.is_empty() && c.crushed.is_empty(),
                "NIDO {kind:?} pezzo {k}: sciolti {} schiacciati {} {:?} di {} {:?}",
                c.loose.len(),
                c.crushed.len(),
                c.lean,
                g.count,
                (g.dims, c.loose.iter().chain(&c.crushed).next().map(|i| g.cell_of(*i)))
            );
        }
        run(&mut w, 2.0);
        assert!(w.chunks.is_empty() && !w.nests[0].awake, "{kind:?}");
        let n = &w.nests[0];
        assert!(n.sacs.iter().all(|s| s.alive), "{kind:?} sacca caduta da sola");
        println!("NIDO {kind:?}: {} sacche, {} strutture, fatto in {made:.2} s", n.sacs.len(), w.props.len());
    }
}

#[test]
fn nido_tempi() {
    let t = std::time::Instant::now();
    let mut lap = t;
    let mut say = |s: &str| {
        println!("NIDO tempo {s} {:.2}", lap.elapsed().as_secs_f32());
        lap = std::time::Instant::now();
    };
    lair::samples();
    say("sacche");
    lair::rib(3.0, 1);
    say("costola");
    lair::spine(1);
    say("vertebre");
    lair::eggs(1);
    say("uova");
    lair::wreck();
    say("relitto");
    lair::mound();
    say("cumulo");
    lair::spire();
    say("guglia");
    for k in [Kind::Burrow, Kind::Crypt] {
        lair::vault(&k.pit(Vec3::ZERO, Vec3::X).unwrap(), k == Kind::Crypt);
        say("volta");
    }
}
/// Dentro e fuori dai nidi scavati: chi gioca scende e risale la rampa, chi insegue pure.
#[test]
fn nido_sotterraneo_si_entra_e_si_esce() {
    for kind in [Kind::Burrow, Kind::Crypt] {
        let mut w = lair(kind);
        let pit = w.soil.pits[0];
        w.nests[0].sacs.iter_mut().for_each(|s| s.alive = false);
        w.players[0].pos = pit.mouth() + Vec3::X * 2.0;
        // verso il centro è -x: con yaw di un quarto di giro in avanti
        let go = Input { mv: Vec2::Y, yaw: std::f32::consts::FRAC_PI_2, ..idle() };
        let (mut t, mut off) = (0, 0);
        while w.players[0].pos.x > pit.r * 0.5 && t < 600 {
            w.step(&[go]);
            off += !w.players[0].grounded as usize;
            t += 1;
        }
        let p = w.players[0].pos;
        println!("NIDO {kind:?} scende in {:.1} s a quota {:.1}, staccato da terra {off} passi", t as f32 * DT, p.y);
        assert!(t < 600 && (p.y + pit.deep).abs() < 0.5 && off < 6);
        // uno scorticato e una pulce, partiti dalla parte opposta fuori, lo raggiungono passando dalla rampa
        w.spawn_flayed(vec3(-pit.r - 4.0, 0.0, 1.0), 0.0, Mode::Fight);
        w.spawn_flea(vec3(-pit.r - 4.0, 0.0, -2.0), 0.0, Mode::Fight);
        let (mut a, mut b, mut t) = (false, false, 0);
        while !(a && b) && t < 2400 {
            w.players[0].hp = 100.0;
            w.step(&[idle()]);
            let p = w.players[0].pos;
            a |= w.pack.iter().any(|f| f.pos.distance(p) < 2.5);
            b |= w.fleas.iter().any(|f| f.pos.distance(p) < 3.5);
            t += 1;
        }
        let at = (w.pack[0].pos, w.fleas[0].pos);
        println!("NIDO {kind:?} inseguito dentro in {:.1} s {a} {b} {at:?}", t as f32 * DT);
        assert!(a && b, "{at:?}");
        // e risale
        w.pack.clear();
        w.fleas.clear();
        let back = Input { mv: Vec2::NEG_Y, sprint: true, ..go };
        let mut t = 0;
        while w.players[0].pos.y < -0.1 && t < 900 {
            w.players[0].pos.z *= 0.98;
            w.step(&[back]);
            t += 1;
        }
        println!("NIDO {kind:?} risale in {:.1} s", t as f32 * DT);
        assert!(t < 900, "{:?}", w.players[0].pos);
        // chi era dentro lo insegue fuori
        w.spawn_flayed(pit.at - Vec3::X * 1.5, 0.0, Mode::Fight);
        w.players[0].pos = pit.mouth() + Vec3::X * 6.0;
        let mut t = 0;
        while w.pack[0].pos.distance(w.players[0].pos) > 2.5 && t < 1500 {
            w.step(&[idle()]);
            t += 1;
        }
        println!("NIDO {kind:?} inseguito fuori in {:.1} s", t as f32 * DT);
        assert!(t < 1500, "NIDO {:?}", w.pack[0].pos);
    }
}

/// La volta si sfonda dall'alto e chi gioca cade dentro; senza colonne crolla; le sacche appese cadono.
#[test]
fn nido_la_volta_si_sfonda() {
    let mut w = lair(Kind::Crypt);
    let pit = w.soil.pits[0];
    let hung = w.nests[0].sacs.iter().filter(|s| s.hangs()).count();
    let v = w.props.iter().position(|p| Some(p.body.id) == w.nests[0].vault).unwrap();
    w.players[0].pos = vec3(1.5, 2.4, 1.0);
    run(&mut w, 1.0);
    let y = w.players[0].pos.y;
    assert!(y > 0.5, "sulla volta si cammina: {y}");
    // si spara ai propri piedi, disegnando un cerchio
    for arm in [Arm::Boiler, Arm::Punch] {
        let mut w = lair(Kind::Crypt);
        w.nests[0].awake = true;
        w.nests[0].sacs.iter_mut().for_each(|s| s.next = 999.0);
        w.players[0].pos = vec3(1.5, 2.4, 1.0);
        run(&mut w, 0.6);
        let mut t = 0;
        while w.players[0].pos.y > -1.0 && t < 1200 {
            let p = w.players[0].pos;
            let a = t as f32 * 0.09;
            let at = p + vec3(a.cos(), 0.0, a.sin()) * (0.35 + 0.3 * (a * 0.7).sin()) - Vec3::Y * 0.2;
            w.step(&[look(Input { arm, fire: true, ray_o: p + Vec3::Y * 1.62, ..idle() }, at)]);
            t += 1;
        }
        println!("NIDO volta sfondata a piedi con {arm:?} in {:.1} s", t as f32 * DT);
        assert!(t < 900, "NIDO {:?}", w.players[0].pos);
    }
    let mut out = Out::default();
    // via le colonne
    let was = w.props[v].body.grid.count;
    let pose = w.props[v].body.pose;
    let g = &mut w.props[v].body.grid;
    let low: Vec<usize> = g.solid().filter(|&i| pose.transform_point(g.center(g.cell_of(i))).y < -2.2).collect();
    low.into_iter().for_each(|i| _ = g.remove(i));
    w.settle(v, pit.at, &mut out);
    w.absorb(&mut out);
    let t = std::time::Instant::now();
    run(&mut w, 4.0);
    let left = w.props[v].body.grid.count as f32 / was as f32;
    let live = w.nests[0].sacs.iter().filter(|s| s.hangs() && s.alive).count();
    println!(
        "NIDO senza colonne resta il {:.0}% della volta, {} macerie, appese {hung} poi {live}, passo {:.2} ms",
        left * 100.0,
        w.chunks.len(),
        t.elapsed().as_secs_f32() * 1000.0 / 240.0
    );
    assert!(left < 0.7 && live < hung);
}

#[test]
fn nido_la_guglia_cade_con_le_sacche() {
    let mut w = lair(Kind::Spire);
    let id = w.nests[0].ribs[0];
    let v = w.props.iter().position(|p| p.body.id == id).unwrap();
    let hung = w.nests[0].sacs.iter().filter(|s| s.hangs()).count();
    // tagliata alla base a colpi di Punzone
    let mut n = 0;
    while w.props[v].body.grid.count > 6000 && n < 200 {
        let a = n as f32 * 0.7;
        let d = vec3(a.cos(), 0.0, a.sin());
        let b = &w.props[v].body;
        let o = d * 3.0 + Vec3::Y * 1.4;
        let Some(h) = voxel::raycast_world(&b.grid, &b.pose, o, -d, 6.0) else { break };
        w.strike(v, o - d * (h.t + 0.03), -d, Arm::Punch.shot());
        n += 1;
    }
    run(&mut w, 4.0);
    let live = w.nests[0].sacs.iter().filter(|s| s.hangs() && s.alive).count();
    println!("NIDO guglia giù dopo {n} colpi di Punzone; appese {hung} poi {live}");
    assert!(live < 2 && n < 200);
}

#[test]
fn nido_scavato_si_purifica() {
    let mut w = lair(Kind::Crypt);
    w.players[0].pos = vec3(1.0, -4.6, 0.0);
    w.nests[0].sacs.iter_mut().for_each(|s| s.alive = false);
    let mut out = Out::default();
    // pulire sopra la volta non serve a niente
    let was = w.nests[0].filth.left();
    w.wash(Vec3::Y * 1.4, 3.0, &mut out);
    assert_eq!(was, w.nests[0].filth.left());
    let at = w.nests[0].at;
    w.wash(at, 9.0, &mut out);
    run(&mut w, 4.0);
    let n = &w.nests[0];
    println!("NIDO cripta purificata, restano {} strutture e {} macerie", w.props.len(), w.chunks.len());
    assert!(n.pure.is_some() && n.filth.left() == 0.0);
    assert!(w.props.iter().all(|p| Some(p.body.id) != n.vault), "la volta si è disfatta");
}

/// Una partita finta davanti a ogni nido: corre, salta, scatta e spara con tutto, senza mai rompersi.
fn play(k: usize, seed: i32, secs: f32) {
    let mut w = World::range(Mode::Fight, 1);
    let (at, _) = w.doorstep(k);
    w.players[0].pos = at;
    let mut worst = 0.0f32;
    for t in 0..(secs / DT) as u32 {
        let p = w.players[0].pos;
        let inp = bot::play(&w, k, t, seed);
        if t == 1200 {
            w.spawn_hoarder(p + Vec3::X * 6.0, 0.0, Mode::Fight);
            w.spawn_swarm(8, Mode::Fight);
        }
        let clock = std::time::Instant::now();
        w.step(&[inp]);
        worst = worst.max(clock.elapsed().as_secs_f32() * 1e3);
        w.ev.clear();
        if t % 30 == 0 {
            check(&w);
        }
    }
    let n = &w.nests[k];
    println!("NIDO partita {:?} {seed}: sacche {}, sporco {:.2}, pulito {:?}, pezzi {}, abbattuti {}, passo peggiore {worst:.0} ms", n.kind, n.alive(), n.filth.left(), n.pure.is_some(), w.chunks.len(), w.kills);
}
#[test]
fn partita_ossario() { play(0, 1, 60.0) }
#[test]
fn partita_cripta() { play(1, 1, 60.0) }
#[test]
fn partita_guglia() { play(2, 1, 60.0) }
#[test]
fn partita_tana() { play(3, 1, 60.0) }
#[test]
fn partita_covo() { play(4, 1, 60.0) }

/// Uno scorticato fermo a due passi, e una falciata: `side` è il verso della lama.
#[test]
fn reazioni_la_lama_sposta_di_lato() {
    for turns in 0..2 {
        let (mut w, inp) = armed(Arm::Scraper);
        let p = w.players[0].pos;
        let inp = look(inp, p + vec3(0.0, 0.7, -2.0));
        // la lama va una volta di qua e una di là: per il secondo verso ne spreca una a vuoto
        for _ in 0..turns {
            steps(&mut w, Input { fire: true, ..inp }, 1);
            steps(&mut w, inp, 40);
        }
        w.spawn_flayed(p + vec3(0.0, 0.0, -2.0), PI, Mode::Dummy);
        let at = w.pack[0].pos;
        steps(&mut w, Input { fire: true, ..inp }, 1);
        let side = w.players[0].kit.swing.as_ref().unwrap().side;
        steps(&mut w, inp, 70);
        let d = w.pack.first().expect("una falciata sola non lo uccide").pos - at;
        println!("LAMA verso {side}: spostato di {d}");
        assert!(-side * d.x > 0.8 && -side * d.x < 2.4, "deve andare dalla parte della lama: {d}");
    }
}
#[test]
fn reazioni_la_pulce_vola_in_due_dalla_parte_della_lama() {
    let (mut w, inp) = armed(Arm::Scraper);
    let p = w.players[0].pos;
    w.spawn_flea(p + vec3(0.0, 0.0, -1.8), PI, Mode::Dummy);
    let inp = look(inp, p + vec3(0.0, 0.3, -1.8));
    steps(&mut w, Input { fire: true, ..inp }, 1);
    let side = w.players[0].kit.swing.as_ref().unwrap().side;
    steps(&mut w, inp, 30);
    assert!(w.fleas.is_empty(), "un colpo solo");
    let x: Vec<f32> = w.chunks.iter().map(|c| c.body.pose.transform_point(c.body.grid.centroid()).x - p.x).collect();
    println!("PULCE verso {side}: pezzi a {x:?}");
    assert!(x.len() >= 2, "deve restare qualcosa che vola");
    assert!(-side * x.iter().sum::<f32>() / x.len() as f32 > 0.8, "i pezzi vanno con la lama");
}

/// Sotto la Caldaia rallenta e arretra un po', ma continua a venire avanti: la Carne non si ferma.
#[test]
fn reazioni_i_colpi_rallentano_ma_non_fermano() {
    let gap = |hits: bool| {
        let mut w = World::new(1);
        w.spawn_flayed(vec3(0.0, 0.0, -14.0), PI, Mode::Fight);
        w.players[0].pos = vec3(0.0, 0.0, 6.0);
        let (mut out, mut bent, mut far) = (Out::default(), 0.0f32, 0.0f32);
        for t in 0..150 {
            w.step(&[idle()]);
            if hits && t % 7 == 0 {
                let f = &mut w.pack[0];
                let at = f.center() + vec3(0.25, 0.1, 0.3);
                // solo la spinta, senza consumarlo
                let soft = Shot { power: 0.0, radius: 0.01, force: 2.0, ..BURST };
                f.damage(flayed::Bit::Body, at, Vec3::NEG_Z, &soft, &mut w.rng, &mut out);
                f.pool = 1.0;
            }
            let f = &w.pack[0];
            let body = f.part(flayed::Bit::Body).unwrap().pose.translation;
            far = far.max((body - f.center()).length());
            bent = bent.max(f.numb);
        }
        println!("PASSO colpi {hits}: arrivato a z {:.1}, corpo scartato {far:.2}, intorpidito {bent:.2}", w.pack[0].pos.z);
        (w.pack[0].pos.z + 14.0, far)
    };
    let ((free, _), (hit, far)) = (gap(false), gap(true));
    assert!(hit < free * 0.75, "i colpi devono togliergli passo: {hit} contro {free}");
    assert!(hit > free * 0.12, "ma continua a venire: {hit} contro {free}");
    assert!(far > 0.05, "il corpo deve scartare");
}

#[test]
fn reazioni_il_rigattiere_si_deforma_e_non_si_sposta() {
    let mut w = World::new(1);
    w.spawn_hoarder(vec3(0.0, 0.0, -5.0), PI, Mode::Dummy);
    run(&mut w, 0.5);
    let rest = |w: &World, b| w.hoard[0].part(b).unwrap().pose.translation;
    use hoarder::Bit;
    let (at, chest, tail) = (w.hoard[0].pos, rest(&w, Bit::Chest), rest(&w, Bit::Tail));
    let mut out = Out::default();
    let (mut c, mut t) = (0.0f32, 0.0f32);
    let hit = hoarder::Hit::Flesh(Bit::Chest);
    w.hoard[0].damage(hit, chest + Vec3::Z * 0.4, Vec3::X, &arms::PUNCH, &mut w.rng, &mut out);
    for _ in 0..40 {
        w.step(&[idle()]);
        c = c.max(rest(&w, Bit::Chest).distance(chest));
        t = t.max(rest(&w, Bit::Tail).distance(tail));
    }
    println!("RIGATTIERE petto {c:.3}, coda {t:.3}, pool {:.3}", w.hoard[0].pool);
    assert!(w.hoard[0].pos.distance(at) < 0.05, "non si sposta");
    assert!(c > 0.06 && t > 0.012 && t < c, "l'onda parte dal petto e arriva in coda");
    assert!(w.hoard[0].pool < 1.0, "il danno è subito");
}
