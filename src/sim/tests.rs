use super::*;
use bevy::math::IVec3;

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
        // e una gola ha il pozzo sotto terra: lì aspetta il bolo, e lì resta ciò che avanza di una morta
        let rising = rising
            || w.nests.iter().flat_map(|n| &n.throats).any(|t| t.prop == b.id || t.bodies().any(|q| q.id == b.id));
        // la Mano e la Stella entrano nel terreno apposta: dove il fondo è ripido un dito finisce dentro la parete
        let rising = rising || w.hands.iter().flat_map(|h| &h.bodies).chain(w.stars.iter().map(|s| &s.body)).any(|q| q.id == b.id);
        // un Rigattiere addossato alla parete di un nido ci affonda una spalla: conta dove posa i piedi
        let leaning = w.hoard.iter().any(|h| h.pos.y > w.soil.at(h.pos) - 1.0 && h.bodies().any(|q| q.id == b.id));
        // si guarda il baricentro: l'angolo della griglia di un pezzo lungo può stare dentro una parete.
        // Contro una parete ripida pochi centimetri di lato sono metri di dislivello: vale il terreno più basso
        // entro mezzo metro.
        // Le foglie non pesano e non reggono: una chioma che batte per terra ci entra per un attimo, il suo tronco no
        let loose = w.chunks.iter().find(|q| q.body.id == b.id).map(|q| w.phys.bodies[q.rb].center_of_mass());
        let c = loose.unwrap_or(b.pose.transform_point(b.grid.centroid()));
        let around = (0..8).map(|k| k as f32 * 0.785).map(|a| vec3(a.cos(), 0.0, a.sin()) * 0.5);
        let low = around.chain([Vec3::ZERO]).map(|o| w.soil.at(c + o)).fold(f32::MAX, f32::min);
        // il rigattiere è largo: accostato a una parete di terra un braccio ci entra. Vale il terreno sotto i suoi piedi
        let whose = w.hoard.iter().find(|h| h.bodies().any(|q| q.id == b.id));
        let low = whose.map_or(low, |h| low.min(w.soil.at(h.pos)));
        assert!(
            c.y > low - 2.5 || rising || leaning || b.grid.count == 0,
            "pezzo caduto nel vuoto: {c}, terreno {low}, materia {}, {} cubetti",
            b.grid.main(),
            b.grid.count
        );
        assert_eq!(b.grid.count, b.grid.solid().count());
    }
}
fn labels(w: &World) -> Vec<String> {
    w.ev.iter().filter_map(|e| if let Ev::Label(s) | Ev::Note(s) = e { Some(s.clone()) } else { None }).collect()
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

pub fn empty() -> World {
    let mut w = solo(prop::container());
    let p = w.props.pop().unwrap();
    w.phys.remove_collider(p.collider.unwrap());
    w
}
/// Lo stesso, ma col terreno vero: una pelle senza spessore, non il blocco pieno della stanza di prova.
fn prairie() -> World {
    let mut w = empty();
    w.soil.raise(bevy::math::vec2(60.0, 60.0), 3.0, 0.3);
    w.lay();
    w
}
/// Un blocco solo, staccato e lasciato cadere in `at`: maceria vera, non struttura.
pub fn rubble(w: &mut World, size: Vec3, m: u8, at: Vec3) {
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
    walk(&mut w, 1.1, Vec2::Y, false);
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
    w.rouse();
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
    // quindici secondi controllati passo per passo, poi altri quindici solo per contare: a quota tre si arrivava appena
    for n in 0..steps * 2 {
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
        if n >= steps {
            if w.kills > 2 {
                break;
            }
            continue;
        }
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
    w.rouse();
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
fn pulci_circondano_e_non_mordono() {
    let w = swarm(10);
    w.fleas.iter().for_each(|f| assert!(f.bodies().all(|b| b.grid.components().len() == 1), "frammenti sciolti"));
    println!("cubetti della pulce: {:?}", w.fleas[0].bodies().map(|b| b.grid.count).collect::<Vec<_>>());
    // il carattere dipende dal numero di nascita: si guarda la media di otto sciami, non un caso solo
    let all: Vec<[f32; 3]> = (0..8).map(|_| ring()).collect();
    let mean = |i: usize| all.iter().map(|a| a[i]).sum::<f32>() / all.len() as f32;
    let (gap, near, hp) = (mean(0), mean(1), mean(2));
    println!("SCIAME: varco medio {gap:.0} gradi, distanza media {near:.1}, vita {hp:.0} {all:.0?}");
    assert!(gap < 130.0, "non gli stanno attorno");
    // alla larga, e mai un morso: il loro lavoro è il portale
    assert!((9.0..16.0).contains(&near), "distanza media {near}");
    assert!(all.iter().all(|a| a[2] == 100.0), "hanno morso");
}
/// Dieci pulci attorno a chi sta fermo: varco più largo in gradi, distanza, vita dopo dodici secondi.
fn ring() -> [f32; 3] {
    let mut w = swarm(10);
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
    [gap_sum.to_degrees(), near, w.players[0].hp]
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
    for (legs, least) in [(1, 1.0), (0, 0.25)] {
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
    for _ in 0..90 * 60 {
        w.calm = 9.0;
        let t = std::time::Instant::now();
        w.step(&[idle()]);
        let ms = t.elapsed().as_secs_f32() * 1000.0;
        (sum, worst) = (sum + ms / 5400.0, worst.max(ms));
        assert!(w.fleas.len() <= MAX_FLEAS && w.pack.len() <= MAX_FLAYED);
    }
    check(&w);
    println!(
        "PORTALE 90 s: {} pulci, {} scorticati, passo {sum:.2} ms (picco {worst:.1})",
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
                slow += (v < if sprint { RUN * 0.88 } else { WALK * 0.92 }) as i32;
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
    w.rouse();
    w
}

#[test]
fn rigattiere_si_fa_la_corazza() {
    let mut w = junkyard(vec3(-3.0, 0.0, -6.2), vec3(1.0, 0.0, 14.0));
    assert_eq!(w.hoard[0].load(), 0);
    // appena finito può già scagliarne uno: conta quanti ne ha avuti addosso
    let (mut last, mut most) = (0, 0);
    let t0 = w.time;
    while w.hoard[0].seeking && w.time - t0 < 60.0 {
        w.step(&[idle()]);
        let h = &w.hoard[0];
        if (w.time * 60.0) as u32 % 60 == 0 && w.time - t0 > 13.0 {
            println!("RIGATT   {:.1} {:?} {:?} {:.1}", w.time - t0, h.act, h.loot, h.pos);
        }
        if h.load() != last {
            last = h.load();
            most = most.max(last);
            println!("RIGATT {:.1} s: {last} pezzi, in {:.1}", w.time - t0, h.pos);
        }
    }
    println!("RIGATT corazzato dopo {:.1} s con {last} pezzi: {:?}", w.time - t0, labels(&w));
    assert!(most >= 18, "{most}, {:?} {:?} {:?}", w.hoard[0].act, w.hoard[0].loot, w.hoard[0].pos);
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
    w.rouse();
    let mut hurt = 0;
    for _ in 0..600 {
        w.step(&[idle()]);
        hurt += (w.players[0].since_hurt == 0.0) as i32;
    }
    println!("RIGATT nudo senza roba: {hurt} colpi, {:?}", labels(&w));
    assert!(hurt >= 2 && labels(&w).iter().any(|l| l.starts_with("Nothing to gather")));
    for k in 0..2 {
        for _ in 0..90 {
            if !w.hoard[0].has_arm(k) {
                break;
            }
            let p = w.hoard[0].part(hoarder::Bit::Fore(k)).unwrap().pose.transform_point(vec3(0.0, -0.12, 0.0));
            let d = w.hoard[0].forward();
            // da davanti: da dietro il colpo passa nel corpo, e dipende da come tiene il braccio
            w.test_shot(p + d * 2.0, -d, &SLUG);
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
    // il tempo di impugnarla
    for _ in 0..(arms::SWAP * 60.0) as usize + 9 {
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
    assert!(k.press > 0.85 && k.tank < arms::TANK - 30 && k.tank > 0);
    // in rosso la vampata cuoce pulci e scorticati, anche alle spalle se sono vicini; più in là dietro non arriva
    w.spawn_flea(vec3(0.5, 0.0, -2.0), 0.0, Mode::Dummy);
    w.spawn_flea(vec3(0.0, 0.0, 5.0), 0.0, Mode::Dummy);
    w.spawn_flayed(vec3(-0.6, 0.0, -3.0), 0.0, Mode::Dummy);
    steps(&mut w, Input { reload: true, ..inp }, 1);
    assert_eq!(w.fleas.len(), 1);
    steps(&mut w, inp, 40);
    assert!(w.pack.is_empty(), "lo scorticato davanti alla vampata è cotto");
    assert!(w.players[0].kit.reload > 0.0);
    steps(&mut w, inp, (arms::REFILL * 60.0) as usize);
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
fn raschiatoio_falcia_davanti() {
    let (mut w, inp) = armed(Arm::Scraper);
    for a in [-0.9f32, -0.3, 0.3, 0.9] {
        w.spawn_flea(vec3(a.sin() * 1.9, 0.0, -a.cos() * 1.9), 0.0, Mode::Dummy);
    }
    w.spawn_flea(vec3(0.0, 0.0, 2.0), 0.0, Mode::Dummy);
    let hit = look(inp, vec3(0.0, 0.8, -2.0));
    steps(&mut w, Input { fire: true, ..hit }, 1);
    steps(&mut w, hit, 40);
    assert_eq!(w.fleas.len(), 1, "un colpo falcia tutte quelle davanti, non quella dietro");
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
        w.players[0].kit.breath = 1.0;
        w.players[0].pos = vec3(at.x, 0.0, at.z) + w.hoard[0].forward() * 2.4;
    }
    println!("CARICA sul rigattiere: da {load} a {} pezzi con 4 cariche", w.hoard[0].load());
    assert!(w.hoard[0].load() + 3 <= load);
}

/// Gli stessi comandi, con lo sguardo girato di `yaw` e alzato di `pitch`.
fn facing(inp: Input, yaw: f32, pitch: f32) -> Input {
    Input { yaw, pitch, ray_d: bevy::math::Quat::from_euler(bevy::math::EulerRot::YXZ, yaw, pitch, 0.0) * Vec3::NEG_Z, ..inp }
}
#[test]
fn colpo_d_ala_sposta_e_si_ricarica() {
    // da fermi e in avanti si va dove si guarda, di lato e indietro coi tasti; da terra, guardando in basso, in piano.
    // `turn`: di quanto la strada si scosta dallo sguardo, verso sinistra
    use std::f32::consts::{FRAC_PI_2, FRAC_PI_4, PI};
    for (yaw, pitch, mv, turn) in [
        (0.0f32, 0.0, Vec2::ZERO, 0.0f32),
        (2.0, 0.0, Vec2::Y, 0.0),
        (0.5, 0.0, Vec2::X, -FRAC_PI_2),
        (2.0, 0.0, -Vec2::Y, PI),
        (1.0, 0.0, Vec2::new(-0.7, 0.7), FRAC_PI_4),
        (-1.0, -0.7, Vec2::ZERO, 0.0),
        // guardando in su, di lato e indietro si resta in piano
        (0.0, 0.9, Vec2::X, -FRAC_PI_2),
        (0.0, 0.9, -Vec2::Y, PI),
    ] {
        let (mut w, inp) = armed(Arm::Boiler);
        let go = facing(inp, yaw, pitch);
        steps(&mut w, Input { dash: true, mv, ..go }, 1);
        steps(&mut w, go, 40);
        let (p, to) = (w.players[0].pos, yaw + turn);
        let far = p.dot(vec3(-to.sin(), 0.0, -to.cos()));
        println!("ALA: sguardo {yaw} {pitch}, tasti {mv}: {far:.1} m, arrivo {p:.1}");
        assert!((8.0..12.5).contains(&far) && p.with_y(0.0).length() < far + 0.4);
    }
    let (mut w, inp) = armed(Arm::Boiler);
    // senza fiato non si scatta
    w.players[0].kit.breath = arms::WING * 0.5;
    steps(&mut w, Input { dash: true, ..inp }, 1);
    steps(&mut w, inp, 40);
    assert!(w.players[0].pos.length() < 0.1, "senza fiato non si scatta");
    // dritti in alto, e poi in picchiata: non ci si pianta e non si rimbalza
    steps(&mut w, inp, 240);
    let (up, down) = (facing(inp, 0.0, 1.5), facing(inp, 0.0, -0.8));
    steps(&mut w, Input { dash: true, ..up }, 1);
    let mut y = 0.0f32;
    for k in 0..60 {
        w.step(&[Input { dash: k == 50, ..if k < 50 { up } else { down } }]);
        y = y.max(w.players[0].pos.y);
    }
    steps(&mut w, down, 30);
    let p = &w.players[0];
    println!("ALA: in alto sale di {y:.1} m, in picchiata finisce a {:.1}", p.pos);
    assert!((3.5..7.0).contains(&y) && p.grounded && p.pos.z < -3.0);
}
/// In sequenza finché c'è fiato, ma con mezzo secondo tra la fine di uno e l'inizio del prossimo.
#[test]
fn scatto_in_sequenza_e_in_alto() {
    let run = |pitch: f32| {
        let (mut w, inp) = armed(Arm::Boiler);
        let inp = facing(inp, 0.0, pitch);
        let (mut top, mut at) = (0.0f32, vec![]);
        for k in 0..420 {
            let was = w.players[0].kit.since_wing;
            // il tasto martellato non fa partire niente prima del tempo
            w.step(&[Input { dash: k % 4 == 0 && k < 190, ..inp }]);
            let p = &w.players[0];
            assert!(p.pos.is_finite() && p.pos.y >= -0.1);
            if p.kit.since_wing < was {
                at.push(k as f32 * DT);
            }
            top = top.max(p.pos.y);
        }
        assert!(w.players[0].grounded, "è tornato a terra");
        assert!(at.windows(2).all(|a| a[1] - a[0] > dash::DRIVE + 0.49), "troppo ravvicinati: {at:.2?}");
        (at.len(), top, w.players[0].pos.with_y(0.0).length(), at)
    };
    let (flat, up, slant) = (run(0.0), run(1.5), run(0.8));
    println!("SCATTI (quanti, quota, strada, quando): in piano {flat:.2?}, in alto {up:.2?}, in diagonale {slant:.2?}");
    assert!(flat.0 == 4 && flat.2 > 26.0 && flat.1 < 2.5);
    assert!(up.0 == 4 && up.1 > 7.0 && slant.1 > 5.0 && slant.2 > 15.0);
}
/// Contro un muro, guardando in su, si sale lungo la parete; guardando dritto ci si ferma.
#[test]
fn scatto_sale_lungo_un_muro() {
    for (pitch, high) in [(0.75f32, 2.0..6.0), (1.2, 3.0..7.0), (0.0, 0.0..0.5)] {
        let mut w = world();
        run(&mut w, 0.3);
        w.players[0].pos = vec3(4.9, 0.0, 1.2);
        let go = facing(Input { mv: Vec2::Y, ..idle() }, 0.0, pitch);
        steps(&mut w, go, 30);
        let z = w.players[0].pos.z;
        let (mut top, mut low) = (0.0f32, z);
        for k in 0..30 {
            w.step(&[Input { dash: k == 0, ..go }]);
            let p = w.players[0].pos;
            top = top.max(p.y);
            if p.y < 1.0 {
                low = low.min(p.z);
            }
        }
        println!("PARETE: sguardo {pitch}, fermo a z {z:.2}, sale di {top:.1} m, arriva a {:.1}", w.players[0].pos);
        assert!(high.contains(&top) && low > z - 0.25);
    }
}
/// Travolge chi sta in mezzo, scansa chi è addosso, e per quel poco non lo tocca nessuno.
#[test]
fn scatto_apre_un_varco() {
    let (mut w, inp) = armed(Arm::Boiler);
    w.pack.clear();
    w.fleas.clear();
    let me = w.players[0].pos;
    // tre sulla strada, tre attorno
    for d in [3.0, 5.0, 7.0] {
        w.spawn_flayed(me + Vec3::X * d, 0.0, Mode::Fight);
    }
    for a in [2.2f32, 3.1, 4.0] {
        w.spawn_flayed(me + vec3(a.cos(), 0.0, a.sin()) * 1.6, 0.0, Mode::Fight);
    }
    w.rouse();
    let (was, hp) = (w.pack.iter().map(|f| f.pos).collect::<Vec<_>>(), w.players[0].hp);
    let inp = facing(inp, -std::f32::consts::FRAC_PI_2, 0.0);
    steps(&mut w, Input { dash: true, ..inp }, 1);
    steps(&mut w, inp, 12);
    assert_eq!(w.players[0].hp, hp, "durante lo scatto nessuno lo tocca");
    steps(&mut w, inp, 18);
    let went = w.players[0].pos.x - me.x;
    let moved: Vec<f32> = w.pack.iter().zip(&was).map(|(f, p)| f.pos.distance(*p)).collect();
    println!("VARCO: fatti {went:.1} m, spostati di {moved:.1?} m, in vita {}", w.pack.len());
    assert!(w.pack.len() == 6 && went > 7.0, "lo scatto passa, e non uccide");
    assert!(moved[..3].iter().all(|m| *m > 1.5) && moved[3..].iter().filter(|m| **m > 0.6).count() >= 2, "{moved:?}");
}

// ------------------------------------------------------------------------ nido

fn nest(kind: Kind) -> World {
    let mut w = arena(0);
    w.spawn_nest(kind, Vec3::ZERO, Vec3::Z);
    w.phys.detect_collisions(&(), &());
    w.players[0].pos = vec3(270.0, 0.0, 270.0);
    w
}
const KINDS: [Kind; 3] = [Kind::Womb, Kind::Ossuary, Kind::Crypt];

#[test]
fn nidi_interi_reggono() {
    let mut wrong = false;
    for kind in KINDS {
        let t = std::time::Instant::now();
        let mut w = nest(kind);
        let made = t.elapsed().as_secs_f32();
        for (k, p) in w.props.iter().enumerate() {
            let t = std::time::Instant::now();
            let c = p.check();
            let g = &p.body.grid;
            if g.count > 60_000 {
                println!("NIDO {kind:?} controllo {:.1} ms, {} cubetti", t.elapsed().as_secs_f32() * 1e3, g.count);
            }
            if !c.loose.is_empty() || !c.crushed.is_empty() {
                wrong = true;
                println!(
                    "NIDO {kind:?} pezzo {k}: sciolti {} schiacciati {} {:?} di {} {:?}",
                    c.loose.len(),
                    c.crushed.len(),
                    c.lean,
                    g.count,
                    (g.dims, c.loose.iter().chain(&c.crushed).next().map(|i| g.cell_of(*i)))
                );
            }
        }
        let t = std::time::Instant::now();
        run(&mut w, 2.0);
        let step = t.elapsed().as_secs_f32() * 1000.0 / 120.0;
        assert!(w.chunks.is_empty() && !w.nests[0].awake && w.pack.is_empty() && w.fleas.is_empty(), "{kind:?}");
        let n = &w.nests[0];
        assert!(n.throats.iter().all(|l| l.alive), "{kind:?} gola caduta da sola");
        println!(
            "NIDO {kind:?}: largo {:.0} m, {} gole, {} strutture, fatto in {made:.1} s, passo {step:.2} ms",
            n.reach * 2.0,
            n.throats.len(),
            w.props.len()
        );
    }
    assert!(!wrong, "qualcosa non sta su da solo");
}

/// Un'orda esce all'aperto, dalla bocca più comoda per chi insegue.
#[test]
fn nidi_le_uscite_stanno_all_aperto() {
    for kind in KINDS {
        let w = nest(kind);
        for to in [vec3(200.0, 0.0, 0.0), vec3(-200.0, 0.0, 60.0), vec3(0.0, 0.0, 200.0)] {
            let outs = w.outlets(0, to);
            assert!(!outs.is_empty());
            assert!(outs.windows(2).all(|p| p[0].0.distance(to) <= p[1].0.distance(to)));
            for (p, out) in outs {
                let spread = out.cross(Vec3::Y);
                // davanti c'è posto per una fila larga dieci metri
                for k in -5..=5 {
                    let q = w.soil.on(p + spread * k as f32);
                    assert!(w.soil.slope(q).length() < 0.9, "{kind:?} {q}");
                    assert!(q.y > w.nests[0].plan.rooms[0].deep * -0.5 - 1.0, "{kind:?} {q}");
                }
            }
        }
    }
}

/// Le stanze sono a misura di orda: larghe, col centro sgombro, e chi si ritira non finisce in trappola.
#[test]
fn nidi_a_misura_di_orda() {
    for kind in KINDS {
        let w = nest(kind);
        let n = &w.nests[0];
        for (k, r) in n.plan.rooms.iter().enumerate() {
            let open = |q: Vec3| {
                let q = w.soil.on(q);
                w.soil.slope(q).length() < super::soil::STEEP && w.props.probe(q, 0.6, 0.3, 1.8).is_none()
            };
            let mid = n.at + vec3(r.at.x, 0.0, r.at.y);
            let cells: Vec<Vec3> = (0..6400)
                .map(|i| vec3((i % 80) as f32 - 40.0, 0.0, (i / 80) as f32 - 40.0))
                .filter(|o| o.length() < r.r)
                .collect();
            let free: Vec<bool> = cells.iter().map(|o| open(mid + *o)).collect();
            let area = free.iter().filter(|f| **f).count();
            // il cerchio vuoto più largo
            let shut: Vec<Vec3> = cells.iter().zip(&free).filter(|(_, f)| !**f).map(|(o, _)| *o).collect();
            let room = |o: &Vec3| shut.iter().map(|s| s.distance(*o)).fold(r.r - o.length(), f32::min);
            let wide = cells.iter().map(room).fold(0.0, f32::max) * 2.0;
            let doors = n.plan.doors(k).len();
            println!(
                "ORDA {kind:?} stanza {k}: larga {:.0} m, libera {area} m² ({:.0}%), cerchio vuoto {wide:.0} m, {doors} uscite",
                r.r * 2.0,
                area as f32 / cells.len() as f32 * 100.0
            );
            assert!(wide > 11.0 && area > 600, "{kind:?} stanza {k}: troppo stretta");
            assert!(doors > 1 || r.deep == 0.0, "{kind:?} stanza {k}: una trappola");
        }
    }
}

/// Da fuori si arriva a piedi davanti a ogni gola, e nessuna rampa è troppo ripida.
#[test]
fn nidi_ogni_gola_si_raggiunge() {
    for kind in KINDS {
        let mut w = nest(kind);
        let door = w.doorstep(0).0;
        w.paths.update([door].into_iter(), 0, &w.props, 0);
        for (k, l) in w.nests[0].throats.iter().enumerate() {
            let at = l.at + l.out * 3.2 * l.size;
            let d = w.paths.left(&w.soil, at, 0);
            println!("NIDO {kind:?} gola {k} a {d:?} m di strada");
            assert!(d.is_some_and(|d| d < 300.0), "NIDO {kind:?} gola {k} in {at}");
        }
    }
}

/// Un nido regge ed è percorribile comunque sia girato, anche di sbieco e lontano dal centro.
fn girato(kind: Kind) {
    for (deg, x, z) in [(37.0f32, 20.0, -25.0), (90.0, -30.0, 14.0), (161.0, 0.0, 30.0), (245.0, 28.0, 21.0)] {
        let a = deg.to_radians();
        let mut w = arena(0);
        w.players[0].pos = vec3(270.0, 0.0, 270.0);
        let t = std::time::Instant::now();
        w.spawn_nest(kind, vec3(x, 0.0, z), vec3(a.cos(), 0.0, a.sin()));
        let made = t.elapsed().as_secs_f32();
        w.phys.detect_collisions(&(), &());
        let bad = w.props.iter().map(|p| p.check()).filter(|c| !c.loose.is_empty() || !c.crushed.is_empty()).count();
        let door = w.doorstep(0).0;
        w.paths.update([door].into_iter(), 0, &w.props, 0);
        let far = |l: &throat::Throat| w.paths.left(&w.soil, l.at + l.out * 3.2 * l.size, 0);
        let lost: Vec<_> =
            w.nests[0].throats.iter().map(far).enumerate().filter(|d| d.1.is_none_or(|d| d > 330.0)).collect();
        println!("GIRATO {kind:?} {deg}: {bad} instabili, irraggiungibili {lost:?}, fatto in {made:.1} s");
        assert!(bad == 0 && lost.is_empty(), "{kind:?} {deg}");
    }
}
#[test]
fn girato_grembo() {
    girato(Kind::Womb);
}
#[test]
fn girato_ossario() {
    girato(Kind::Ossuary);
}
#[test]
fn girato_cripta() {
    girato(Kind::Crypt);
}

/// Chi insegue trova la strada dentro e fuori, tra stanze diverse.
#[test]
fn nidi_inseguono_tra_le_stanze() {
    for (kind, from, to) in [(Kind::Womb, 2, 5), (Kind::Womb, 6, 3), (Kind::Crypt, 1, 2), (Kind::Ossuary, 1, 2)] {
        let mut w = nest(kind);
        w.nests[0].throats.iter_mut().for_each(|l| l.alive = false);
        let at = |w: &World, k: usize| {
            let p = w.nests[0].plan.rooms[k].at;
            w.soil.on(vec3(p.x + 1.5, 0.0, p.y + 1.5))
        };
        let (a, b) = (at(&w, from), at(&w, to));
        w.players[0].pos = b;
        w.spawn_flayed(a, 0.0, Mode::Fight);
        w.spawn_flea(a + Vec3::X, 0.0, Mode::Fight);
        w.rouse();
        let (mut near, mut t) = ([None; 2], 0);
        while near.contains(&None) && t < 9000 {
            w.players[0].hp = 100.0;
            w.players[0].pos = b;
            // qui si prova la strada, non la memoria: così lontano perderebbe le tracce
            w.pack[0].mind.lost = 0.0;
            w.fleas[0].mind.lost = 0.0;
            w.step(&[idle()]);
            let p = w.players[0].pos;
            let ok = [w.pack[0].pos.distance(p) < 3.0, w.fleas[0].pos.distance(p) < 14.0]; // le pulci restano a una dozzina di metri
            for k in 0..2 {
                near[k] = near[k].or(ok[k].then_some(t as f32 * DT));
            }
            if t % 300 == 299 && near[0].is_none() {
                let q = w.pack[0].pos;
                println!("  scorticato in {q}, mancano {:?}, punta {}", w.paths.left(&w.soil, q, 0), w.paths.way(&w.soil, q, b, 0));
                for p in &w.props {
                    if let Some(h) = p.probe(q, 1.1, 0.2, 1.3) {
                        println!(
                            "    tocca {:?} low {} a {} {:?}",
                            p.body.grid.dims, p.low, p.body.pose.translation, h
                        );
                    }
                }
            }
            t += 1;
        }
        println!("NIDO {kind:?} da {from} a {to}: {near:?} s, sono in {:?}", (w.pack[0].pos, w.fleas[0].pos, b));
        assert!(!near.contains(&None));
    }
}

/// Tra due pareti più strette di lei ogni spinta si annulla: deve trovare da sola un posto libero.
#[test]
fn nidi_la_pulce_esce_da_una_fessura() {
    let mut w = arena(0);
    // due muri alti e accostati, chiusi in fondo: lo spazio in mezzo è più stretto di lei
    let wall = || prop::brick_wall(6.0, 4.5, &[], 8);
    w.add(vec3(-3.0, 0.0, -10.0), 0.0, wall());
    w.add(vec3(-3.0, 0.0, -9.1), 0.0, wall());
    let gap = vec3(0.0, 0.0, -9.35);
    assert!(w.props.probe(gap, 0.45, 0.1, 0.6).is_some(), "qui non c'è nessuna fessura");
    let to = vec3(0.0, 0.0, 6.0);
    for _ in 0..6 {
        w.fleas.clear();
        w.spawn_flea(gap, 0.0, Mode::Fight);
        w.fleas[0].pos = gap;
        w.rouse();
        let mut t = 0;
        while w.fleas[0].pos.distance(gap) < 4.0 {
            (w.players[0].hp, w.players[0].pos, w.fleas[0].mind.lost) = (100.0, to, 0.0);
            w.step(&[idle()]);
            t += 1;
            assert!(t < 20 * 60, "ancora in {}", w.fleas[0].pos);
        }
        println!("FESSURA fuori in {:.1} s", t as f32 * DT);
    }
}

/// Una gola sola, in campo aperto.
fn gorge(size: f32) -> World {
    let mut w = arena(0);
    w.lone_throat(Vec3::ZERO, Vec3::Z, size);
    w.players[0].pos = vec3(0.0, 0.0, 9.0);
    w
}
fn shoot(w: &mut World, arm: Arm, at: Vec3) -> bool {
    let was = w.players[0].since_shot;
    let o = w.players[0].pos + Vec3::Y * 1.62;
    let inp = look(Input { arm, ray_o: o, ..idle() }, at);
    w.step(&[Input { fire: true, ..inp }]);
    w.players[0].since_shot < was
}

#[test]
fn gola_partorisce_e_si_richiude() {
    for (size, fleas, pack) in [(throat::SMALL, 8, 0), (throat::PLAIN, 2, 2), (throat::GREAT, 3, 3)] {
        let mut w = gorge(size);
        let mut t = 0.0;
        let most = w.nests[0].throats[0].litter().0 as usize;
        while w.nests[0].throats[0].sent < most && t < 30.0 {
            w.step(&[idle()]);
            t += DT;
        }
        println!("GOLA {size}: nasce dopo {t:.1} s, {} pulci e {} scorticati", w.fleas.len(), w.pack.len());
        assert!((w.fleas.len(), w.pack.len()) == (fleas, pack));
        assert!(w.chunks.is_empty(), "nascere non rompe la gola");
        // e non restano incastrati nel cono
        w.players[0].pos = vec3(0.0, 0.0, 18.0);
        run(&mut w, 2.5);
        println!("  {:?}", w.pack.iter().map(|f| f.pos).chain(w.fleas.iter().map(|f| f.pos)).collect::<Vec<_>>());
        assert!(w.pack.iter().map(|f| f.pos).chain(w.fleas.iter().map(|f| f.pos)).all(|p| p.z > 1.5));
        assert!(w.nests[0].throats[0].open() == 0.0, "si richiude");
    }
}

/// Colpita dentro mentre è aperta: chi nasceva muore, e la seconda volta la gola soffoca.
#[test]
fn gola_strozzata_non_partorisce() {
    for (arm, most) in [(Arm::Boiler, 14), (Arm::Punch, 4)] {
        let mut w = gorge(throat::PLAIN);
        let mut shots = vec![];
        for turn in 0..2 {
            let mut t = 0;
            while !matches!(w.nests[0].throats[0].phase, throat::Phase::Gulp(_)) && t < 3000 {
                w.step(&[idle()]);
                t += 1;
            }
            // dall'alto e di fronte: dentro la bocca
            let c = w.nests[0].throats[0].center();
            let up = w.nests[0].throats[0].gaze();
            let (mut n, was) = (0, w.nests[0].throats[0].sent);
            for _ in 0..170 {
                w.players[0].pos = c + up * 5.0 - Vec3::Y * 1.62;
                w.players[0].vel = Vec3::ZERO;
                if matches!(w.nests[0].throats[0].phase, throat::Phase::Choke(_) | throat::Phase::Dying(_)) {
                    break;
                }
                n += shoot(&mut w, arm, c) as usize;
            }
            shots.push(n);
            let g = &w.nests[0].throats[0];
            println!("GOLA {arm:?} volta {turn}: {n} colpi, {:?}, nati {}", g.phase, g.sent - was);
            assert!(matches!(g.phase, throat::Phase::Choke(_) | throat::Phase::Dying(_)));
        }
        run(&mut w, 3.0);
        assert!(!w.nests[0].throats[0].alive && shots.iter().all(|n| (1..=most).contains(n)), "{shots:?}");
    }
}

#[test]
fn gola_muore_senza_petali() {
    let mut wrong = false;
    for size in [throat::SMALL, throat::PLAIN, throat::GREAT] {
        for (arm, range) in [(Arm::Boiler, 12..90), (Arm::Punch, 3..24), (Arm::Scraper, 3..34)] {
            let mut w = gorge(size);
            let (mut n, mut t) = (0, 0);
            while w.nests[0].throats[0].alive && t < 3600 {
                (w.fleas, w.pack) = (vec![], vec![]);
                let g = &w.nests[0].throats[0];
                let p = w.players[0].pos;
                let near = |a: &Vec3| a.distance(p);
                let to = g.targets().min_by(|a, b| near(a).total_cmp(&near(b))).unwrap_or(g.center());
                w.players[0].pos = if arm == Arm::Scraper {
                    // si gira attorno e si taglia da vicino
                    let d = (to - g.at).with_y(0.0).normalize_or(Vec3::Z);
                    to.with_y((to.y - 1.0).max(0.0)) + d * 1.3
                } else {
                    vec3(0.0, 0.0, 7.0)
                };
                w.players[0].vel = Vec3::ZERO;
                n += shoot(&mut w, arm, to) as usize;
                t += 1;
            }
            println!("GOLA {size} {arm:?}: morta con {n} colpi in {:.1} s", t as f32 * DT);
            wrong |= !range.contains(&n);
            run(&mut w, 3.0);
            // può non restare nemmeno il moncone
            let left = w.props.first().map_or(0.0, |p| {
                let g = &p.body.grid;
                g.solid().map(|i| g.center(g.cell_of(i)).y).fold(0.0, f32::max)
            });
            assert!(w.chunks.len() >= 3 && left < 1.2 * size, "crolla tutto: resta alto {left}");
            (w.fleas, w.pack) = (vec![], vec![]);
            run(&mut w, 20.0);
            assert!(w.fleas.is_empty() && w.pack.is_empty(), "da lì non nasce più niente");
        }
    }
    assert!(!wrong, "una gola regge troppo o troppo poco");
}

#[test]
fn nido_si_sveglia_a_pezzi_e_non_esagera() {
    let mut w = nest(Kind::Womb);
    let p = w.nests[0].plan.rooms[4].at;
    w.players[0].pos = w.soil.on(vec3(p.x, 0.0, p.y));
    let t = std::time::Instant::now();
    let mut worst = 0.0f32;
    // le forme dei nemici si preparano una volta sola: nel gioco è già successo all'avvio
    w.spawn_flayed(Vec3::ZERO, 0.0, Mode::Dummy);
    w.spawn_flea(Vec3::X, 0.0, Mode::Dummy);
    (w.pack, w.fleas) = (vec![], vec![]);
    for k in 0..2400 {
        let t = std::time::Instant::now();
        w.players[0].hp = 100.0;
        w.step(&[idle()]);
        if k > 0 && t.elapsed().as_millis() > 40 {
            println!("  passo {k}: {} ms", t.elapsed().as_millis());
        }
        if k > 0 {
            worst = worst.max(t.elapsed().as_secs_f32() * 1e3);
        }
    }
    let up = w.nests[0].throats.iter().filter(|l| l.awake).count();
    println!(
        "NIDO 40 s nella stanza sud: {up} gole sveglie, {} pulci, {} scorticati, passo medio {:.2} ms, peggiore {worst:.0}",
        w.fleas.len(),
        w.pack.len(),
        t.elapsed().as_secs_f32() * 1000.0 / 2400.0
    );
    assert!(w.nests[0].awake && (1..10).contains(&up));
    // il tetto vale attorno a ogni gola, e una volta e mezza in tutto
    assert!(w.fleas.len() <= throat::MAX_FLEAS * 3 / 2 && (3..=throat::MAX_FLAYED * 3 / 2).contains(&w.pack.len()));
    // dalla prova 39 le pulci chiamano portali anche qui, ma uno alla volta
    assert!(w.portals.iter().filter(|p| p.alive).count() <= 1, "più di un portale insieme");
}

#[test]
fn nidi_si_purificano() {
    for kind in KINDS {
        let mut w = nest(kind);
        let at = w.nests[0].at;
        let mut out = Out::default();
        // con le gole vive pulire non basta
        w.scour(at, 160.0, Vec3::Y, 1.0, |_| 2.0, &mut out);
        run(&mut w, 1.0);
        assert!(w.nests[0].pure.is_none());
        let mut w = nest(kind);
        w.players[0].pos = w.doorstep(0).0;
        // giù tutte, una per volta, strappando i petali
        for k in 0..w.nests[0].throats.len() {
            for t in 0..400 {
                let c = w.nests[0].throats[k].center();
                if t % 20 == 0 {
                    w.maul_throats(c, 0.5, &BLAST, 4, &mut out);
                }
                (w.pack, w.fleas) = (vec![], vec![]);
                w.step(&[idle()]);
                if !w.nests[0].throats[k].alive {
                    break;
                }
            }
            assert!(!w.nests[0].throats[k].alive, "{kind:?} {k}");
        }
        // chiusa l'ultima gola è finita: lo sporco non va raschiato
        w.players[0].pos = vec3(270.0, 0.0, 270.0);
        let t = std::time::Instant::now();
        run(&mut w, 8.0);
        let n = &w.nests[0];
        println!(
            "NIDO {kind:?} purificato, restano {} strutture e {} macerie, passo {:.1} ms",
            w.props.len(),
            w.chunks.len(),
            t.elapsed().as_secs_f32() * 1e3 / 480.0
        );
        assert!(n.pure.is_some() && n.filth.left() == 0.0 && w.props.is_empty());
    }
}

/// Le volte si sfondano camminandoci sopra.
#[test]
fn nido_la_volta_si_sfonda() {
    for (kind, arm) in [(Kind::Womb, Arm::Boiler), (Kind::Crypt, Arm::Punch)] {
        let mut w = nest(kind);
        // una gola resta viva: chiuse tutte, il nido è purificato e la volta viene giù da sola
        w.nests[0].throats.iter_mut().skip(1).for_each(|l| l.alive = false);
        let room = w.nests[0].plan.rooms.iter().find(|r| r.lid.is_some()).unwrap().at;
        w.players[0].pos = w.soil.on(vec3(room.x + 13.0, 0.0, room.y + 1.0)).with_y(7.0);
        for p in &w.props {
            let q = w.players[0].pos.with_y(0.0);
            if let Some(h) = p.floor(q, 0.3, -9.0, 9.0) {
                println!("  sotto: {h} {:?} soft {}", p.body.grid.dims, p.soft);
            }
        }
        run(&mut w, 1.0);
        assert!(w.players[0].pos.y > 0.5, "sulla volta si cammina: {}", w.players[0].pos);
        let (mut t, mut worst) = (0, 0.0f32);
        while w.players[0].pos.y > -1.0 && t < 1200 {
            (w.fleas, w.pack) = (vec![], vec![]);
            let p = w.players[0].pos;
            let a = t as f32 * 0.09;
            let at = p + vec3(a.cos(), 0.0, a.sin()) * (0.35 + 0.3 * (a * 0.7).sin()) - Vec3::Y * 0.2;
            let clock = std::time::Instant::now();
            w.step(&[look(Input { arm, fire: true, ray_o: p + Vec3::Y * 1.62, ..idle() }, at)]);
            worst = worst.max(clock.elapsed().as_secs_f32() * 1e3);
            t += 1;
        }
        println!("NIDO volta {kind:?} sfondata con {arm:?} in {:.1} s, passo peggiore {worst:.0} ms", t as f32 * DT);
        assert!(t < 1000, "NIDO {:?}", w.players[0].pos);
    }
}

/// Una partita finta davanti a ogni nido: corre, salta, scatta e spara con tutto, senza mai rompersi.
fn play(k: usize, seed: i32, secs: f32) {
    let mut w = World::range(Mode::Fight, 1);
    let (at, _) = w.doorstep(k);
    w.players[0].pos = at;
    let mut worst = 0.0f32;
    for t in 0..(secs / DT) as u32 {
        let p = w.players[0].pos;
        let inp = bot::play(&mut w, k, t, seed);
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
    println!(
        "NIDO partita {:?} {seed}: gole {}, sporco {:.2}, pulito {:?}, pezzi {}, abbattuti {}, passo peggiore {worst:.0} ms",
        n.kind,
        n.alive(),
        n.filth.left(),
        n.pure.is_some(),
        w.chunks.len(),
        w.kills
    );
}
#[test]
fn partita_grembo() {
    play(0, 1, 60.0)
}
#[test]
fn partita_grembo_da_un_altro_lato() {
    play(0, 4, 60.0)
}
#[test]
fn partita_ossario() {
    play(1, 1, 60.0)
}
#[test]
fn partita_cripta() {
    play(2, 1, 60.0)
}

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
            steps(&mut w, inp, (arms::BLOW.long * 60.0) as usize + 3);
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
        w.rouse();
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
        println!(
            "PASSO colpi {hits}: arrivato a z {:.1}, corpo scartato {far:.2}, intorpidito {bent:.2}",
            w.pack[0].pos.z
        );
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

/// Quanto si aspetta all'avvio, e quanto ogni volta che si ricomincia.
#[test]
fn campo_intero_si_costruisce_in_fretta() {
    for k in 0..2 {
        let t = std::time::Instant::now();
        let w = World::range(Mode::Dummy, 1);
        println!("CAMPO costruzione {k}: {:.1} s, {} strutture", t.elapsed().as_secs_f32(), w.props.len());
    }
}

// ---------------------------------------------------------------------- turno

mod turno {
    use super::super::shift::{End, Phase, SPARES, WAIT, Zone};
    use super::super::*;
    use std::sync::atomic::AtomicBool;

    fn zone(seed: u32) -> World {
        World::shift(Zone::roll(seed), 1, &AtomicBool::new(false)).unwrap()
    }
    fn idle(w: &mut World, n: usize) {
        (0..n).for_each(|_| w.step(&[Input::default()]));
        w.ev.clear();
    }
    /// Arriva una volta sola, dopo il primo nido ripulito e lontano dagli altri.
    #[test]
    fn macina_entra_in_partita_una_volta() {
        let mut seen = 0;
        for seed in [3, 5, 8] {
            let mut w = zone(seed);
            idle(&mut w, 300);
            assert!(w.wheels.is_empty(), "troppo presto");
            let open: Vec<usize> = (0..w.nests.len()).filter(|k| !w.nests[*k].lone()).collect();
            if open.len() < 2 {
                continue;
            }
            w.nests[open[0]].pure = Some(1.0);
            // fuori da tutti i nidi, in un punto qualunque della zona
            let spot = (0..900).map(|i| vec3((i % 30) as f32 * 12.0 - 174.0, 0.0, (i / 30) as f32 * 12.0 - 174.0));
            let spot = spot.map(|p| w.soil.on(p)).find(|p| w.nests.iter().all(|n| n.inside(*p) < -40.0)).unwrap();
            for _ in 0..900 {
                w.players[0].hp = 100.0;
                w.players[0].pos = spot;
                w.step(&[Input::default()]);
            }
            println!("MACINA in partita, seme {seed}: {}, a {:.0} m", w.wheels.len(), w.wheels.first().map_or(0.0, |m| m.pos.distance(spot)));
            assert_eq!(w.wheels.len(), 1);
            w.wheels.clear();
            for _ in 0..400 {
                w.players[0].hp = 100.0;
                w.step(&[Input::default()]);
            }
            assert!(w.wheels.is_empty(), "ne arriva un'altra");
            seen += 1;
        }
        assert!(seen > 0);
    }
    fn quiet(w: &mut World) {
        w.pack.clear();
        w.fleas.clear();
        w.hoard.clear();
    }

    #[test]
    fn le_zone_sono_sparse_e_diverse() {
        let all: Vec<Zone> = (0..60).map(Zone::roll).collect();
        let hunts = (0..30).map(|k| Zone::hunt(k, super::super::scape::Biome::ALL[k as usize % 3])).collect::<Vec<_>>();
        for z in all.iter().chain(&hunts) {
            // dove cammina la creatura ci stanno meno nidi
            let many = if z.route.is_empty() { 5 } else { 3 };
            assert!(z.nests.len() == many && z.land.distance(z.lift) > 520.0, "{z:?}");
            for (i, a) in z.nests.iter().enumerate() {
                for p in [z.land, z.lift].into_iter().chain(z.yards.iter().map(|y| y.0)) {
                    assert!(a.kind.plan().turn(a.dir).inside(p - a.at).0 < -8.0, "seme {} nido {i}", z.seed);
                }
                assert!(gloom::depth(a.at) < -10.0);
            }
        }
        // stesso seme stessa zona, seme diverso zona diversa
        assert_eq!(format!("{:?}", Zone::roll(5)), format!("{:?}", all[5]));
        assert!(all.iter().all(|z| z.route.is_empty()) && hunts.iter().all(|z| !z.route.is_empty()));
        for w in all.windows(2) {
            assert!(w[0].nests[0].at.distance(w[1].nests[0].at) > 1.0 || w[0].lift.distance(w[1].lift) > 1.0);
        }
    }

    #[test]
    fn nel_buio_si_muore_e_si_torna() {
        let mut w = zone(4);
        idle(&mut w, 240);
        let out = w.players[0].pos.with_y(0.0).normalize();
        // tanti metri oltre la linea, andando dritti in fuori
        let past = |d: f32| (0..2600).map(|k| out * k as f32 * 0.5).find(|p| gloom::depth(Vec2::new(p.x, p.z)) >= d).unwrap();
        // un passo appena oltre e poi indietro: solo un avvertimento
        w.players[0].pos = w.soil.on(past(2.0));
        idle(&mut w, 60);
        let p = &w.players[0];
        assert!(p.gloom > 0.0 && p.hp == 100.0, "{} {} {} {}", p.pos, p.gloom, p.hp, p.drop);
        w.players[0].pos = w.soil.on(past(-12.0));
        idle(&mut w, 120);
        assert_eq!(w.players[0].gloom, 0.0);
        w.players[0].pos = w.soil.on(past(14.0));
        let dead = (0..600).find(|_| {
            quiet(&mut w);
            idle(&mut w, 1);
            w.players[0].hp <= 0.0
        });
        let dead = dead.expect("il buio non uccide") as f32 * DT;
        assert!((3.0..8.0).contains(&dead), "{dead} s");
        idle(&mut w, 600);
        let p = &w.players[0];
        assert!(p.hp == 100.0 && p.gloom == 0.0 && gloom::depth(Vec2::new(p.pos.x, p.pos.z)) < -10.0, "{:?}", p.pos);
    }

    /// In ogni bioma chi insegue può arrivare dovunque serva andare.
    #[test]
    #[ignore]
    fn si_arriva_dappertutto() {
        let seed = std::env::var("SEME").ok().and_then(|v| v.parse().ok()).unwrap_or(3);
        for b in scape::Biome::ALL {
            let z = Zone::of(seed, b);
            let w = World::shift(z.clone(), 1, &AtomicBool::new(false)).unwrap();
            let flat = |p: Vec2| w.soil.on(vec3(p.x, 0.0, p.y));
            let left = w.paths.reach(flat(z.land));
            let doors = z.nests.iter().map(|n| n.at + n.dir * (n.kind.plan().reach() + 4.0));
            let all: Vec<Vec2> = z.yards.iter().map(|y| y.0).chain(doors).chain([z.lift]).collect();
            let lost: Vec<&Vec2> = all.iter().filter(|p| !left(flat(**p))).collect();
            println!("{b:?}: {} posti, isolati {lost:?}, strutture {}", all.len(), w.props.len());
            assert!(lost.is_empty());
        }
    }

    #[test]
    fn si_scende_e_si_riparte() {
        let t = std::time::Instant::now();
        let mut w = zone(3);
        println!("zona costruita in {:.1} s, {} strutture", t.elapsed().as_secs_f32(), w.props.len());
        idle(&mut w, 240);
        assert!(!w.players[0].drop && w.players[0].grounded, "non è atterrato: {:?}", w.players[0].pos);
        assert!(w.players[0].hp == 100.0);
        // le strutture reggono da sole
        idle(&mut w, 300);
        let fallen: Vec<_> = w.props.iter().filter(|p| !p.check().crushed.is_empty()).map(|p| { let (c, g) = (p.check(), &p.body.grid); (g.dims, g.size, p.body.pose.translation, c.load, c.crushed.len(), g.count as f32 / p.n0 as f32) }).collect();
        assert!(fallen.is_empty(), "cedono da sole: {fallen:?}");
        let lift = w.shift.as_ref().unwrap().zone.lift;
        // da lontano non si chiama
        w.step(&[Input { hand: true, ..Default::default() }]);
        assert_eq!(w.shift.as_ref().unwrap().phase, Phase::Work);
        w.players[0].pos = w.soil.on(vec3(lift.x, 0.0, lift.y));
        w.step(&[Input { hand: true, ..Default::default() }]);
        assert!(matches!(w.shift.as_ref().unwrap().phase, Phase::Called(_)));
        let mut most = 0;
        for _ in 0..(WAIT / DT) as usize + 5 {
            idle(&mut w, 1);
            most = most.max(w.pack.len() + w.fleas.len());
            w.players[0].hp = 100.0;
            w.players[0].pos = w.soil.on(vec3(lift.x, 0.0, lift.y));
        }
        assert!(most > 3, "nessuno disturba l'attesa");
        for _ in 0..500 {
            idle(&mut w, 1);
            if !w.shift.as_ref().unwrap().riding() {
                w.players[0].hp = 100.0;
                w.players[0].pos = w.soil.on(vec3(lift.x, 0.0, lift.y));
            }
        }
        assert_eq!(w.shift.as_ref().unwrap().phase, Phase::Done(End::Left));
        assert!(w.players[0].pos.y > 20.0);
    }

    #[test]
    fn finiti_i_ricambi_il_turno_finisce() {
        let mut w = zone(8);
        idle(&mut w, 200);
        for k in 0..=SPARES {
            quiet(&mut w);
            assert_eq!(w.shift.as_ref().unwrap().spares, SPARES - k);
            w.players[0].hp = 0.0;
            idle(&mut w, 420);
        }
        assert_eq!(w.shift.as_ref().unwrap().phase, Phase::Done(End::Lost));
    }

    #[test]
    fn nel_deposito_si_cammina_e_ci_si_butta() {
        let mut w = World::depot(1);
        idle(&mut w, 60);
        for (k, p) in w.props.iter().enumerate() {
            let c = p.check();
            assert!(c.loose.is_empty() && c.crushed.is_empty(), "cade {k}: {} {}", c.loose.len(), c.crushed.len());
        }
        // camminando si urta il bordo della botola, saltando ci si finisce dentro
        for _ in 0..240 {
            w.step(&[Input { mv: Vec2::new(-0.08, 1.0), ..Default::default() }]);
        }
        assert!(!w.leapt(), "ci è caduto camminando: {:?}", w.players[0].pos);
        for k in 0..120 {
            w.step(&[Input { mv: Vec2::new(0.0, 1.0), jump: k == 5, ..Default::default() }]);
            if w.leapt() {
                return;
            }
        }
        panic!("non riesce a buttarsi: {:?}", w.players[0].pos);
    }

    /// Una zona intera giocata dal giocatore automatico: niente crash, e il passo resta sotto controllo.
    #[test]
    fn una_zona_regge() {
        let mut w = zone(11);
        let (mut worst, mut sum, n) = (0.0f32, 0.0f32, 3600);
        for t in 0..n {
            let inp = bot::play(&mut w, 1 + (t / 1800) as usize, t, 3);
            let s = std::time::Instant::now();
            w.step(&[inp]);
            let ms = s.elapsed().as_secs_f32() * 1e3;
            if ms > 40.0 {
                println!("passo {t}: {ms:.0} ms");
            }
            (worst, sum) = (worst.max(ms), sum + ms);
            w.ev.clear();
        }
        println!("passo medio {:.2} ms, peggiore {worst:.1} ms, {} strutture", sum / n as f32, w.props.len());
        assert!(w.players[0].pos.is_finite());
    }
}

// -------------------------------------------------------------------- miracoli

use super::deck::{CARDS, Make, Wonder};
use super::miracle::{Element, Form, GRACE, Leap, PERCH, Piece};

/// Un mondo piano con chi gioca nell'origine che guarda verso -z, e un miracolo al primo posto.
fn chapel(first: Wonder) -> World {
    let mut w = World::new(1);
    w.clear();
    (w.players[0].pos, w.players[0].prev) = (Vec3::ZERO, Vec3::ZERO);
    w.players[0].halo.deck.put(0, first);
    w
}
fn sight(w: &World, at: Vec3) -> Input {
    let o = w.players[0].pos + Vec3::Y * 1.62;
    Input { ray_o: o, ray_d: (at - o).normalize(), ..idle() }
}
/// Q, il tasto del posto `k` da 1 a 4, e il clic mirando a un punto.
fn beat(w: &mut World, k: u8, at: Vec3) {
    let inp = sight(w, at);
    for i in [Input { halo: true, ..inp }, Input { digit: k, ..inp }, Input { fire: true, ..inp }] {
        w.step(&[i]);
    }
}
/// Lancia il miracolo del primo posto verso un punto e aspetta che finisca.
fn cast(w: &mut World, at: Vec3, secs: f32) {
    let h = &mut w.players[0].halo;
    (h.grace, h.wait) = (GRACE, [0.0; 4]);
    beat(w, 1, at);
    let p = &w.players[0];
    assert!(p.halo.wait[0] > 0.0 && p.halo.last.is_some_and(|l| l.0 == 0), "non è partito: {:?} da {}", p.halo.last, p.pos);
    run(w, secs);
}
fn dummy(w: &mut World, x: f32, z: f32) -> u32 {
    w.spawn_flayed(vec3(x, 0.0, z), PI, Mode::Dummy);
    w.pack.last().unwrap().id
}
/// Quelli che partono puntando e basta: Lazzaro vuole prima i resti.
fn built() -> impl Iterator<Item = Wonder> {
    CARDS.iter().filter(|c| c.make != Make::Lazarus).map(|c| c.wonder)
}

/// Ogni miracolo finito, in mezzo a nemici di ogni taglia e a una struttura: parte, finisce e non lascia niente di storto.
#[test]
fn miracoli_ognuno_parte_e_finisce() {
    for wonder in built() {
        let mut w = chapel(wonder);
        w.add(vec3(-3.0, 0.0, -12.5), 0.0, prop::brick_wall(6.0, 3.2, &[(1.6, 2.8, -1.0, 2.2)], 8));
        for k in 0..4 {
            w.spawn_flayed(vec3(k as f32 * 1.8 - 2.7, 0.0, -9.0), PI, Mode::Fight);
            w.spawn_flea(vec3(k as f32 * 0.9 - 1.3, 0.0, -7.6), PI, Mode::Fight);
        }
        w.spawn_hoarder(vec3(4.5, 0.0, -10.0), PI, Mode::Fight);
        w.players[0].hp = 1e6;
        let t = std::time::Instant::now();
        let at = w.pack[1].center();
        // un Muro resta in piedi più a lungo di tutto il resto
        cast(&mut w, at, if wonder == Wonder::Wall { 22.0 } else { 14.0 });
        let ms = t.elapsed().as_secs_f32() * 1000.0 / 843.0;
        println!("{ms:5.1} ms {:<18} uccisi {} pulci {}", wonder.card().name, w.kills, w.squashed);
        assert!(w.miracles.casts.is_empty() && w.miracles.wires.is_empty(), "{wonder:?} non finisce");
        assert!(w.players[0].leap.is_none() && w.players[0].pos.is_finite(), "{wonder:?}");
    }
}

/// L'anteprima mostra ciò che partirà davvero: stesso punto, stessa forma.
#[test]
fn miracoli_l_anteprima_dice_il_vero() {
    for wonder in built().filter(|w| matches!(w.card().make, Make::Cast(..) | Make::Curse(_))) {
        let mut w = chapel(wonder);
        let at = vec3(1.0, 0.0, -9.0);
        let inp = sight(&w, at);
        let (aim, _) = w.mark(0, wonder, inp.ray_o, inp.ray_d).unwrap();
        let see = w.preview(wonder.card().make, false, w.players[0].pos, aim);
        w.players[0].halo.grace = GRACE;
        beat(&mut w, 1, at);
        // gli attacchi si piantano dopo il volo dall'aureola
        run(&mut w, 0.25);
        let real = &w.miracles.casts.first().unwrap_or_else(|| panic!("{wonder:?} non è partito")).acts;
        assert_eq!(see.len(), real.len(), "{wonder:?}");
        let spot = |f: &Form| match f {
            Form::Pillar { at, .. } | Form::Circle { at, .. } | Form::Curse { at, .. } => *at,
            Form::Rubble { mid, .. } => *mid,
            Form::Ray { to, .. } | Form::Rush { to, .. } | Form::Swap { to, .. } | Form::Dive { to, .. } => *to,
            Form::Wire { a, b } => (*a + *b) * 0.5,
            Form::Spill { path, .. } => path[path.len() - 1],
            Form::Wall { slabs } => slabs[2].0,
            Form::Shield => Vec3::ZERO,
        };
        let (a, b) = (spot(&see[0].form), spot(&real[0].form));
        assert!(a.distance(b) < 0.3, "{wonder:?}: anteprima in {a}, partito in {b}");
    }
}

#[test]
fn miracoli_la_colonna_uccide_e_si_ricarica() {
    let mut w = chapel(Wonder::Pillar);
    dummy(&mut w, 0.0, -10.0);
    dummy(&mut w, 8.0, -10.0);
    cast(&mut w, vec3(0.0, 0.4, -10.0), 3.0);
    assert!(w.pack.iter().all(|f| f.pos.x > 4.0 && f.pool > 0.95), "chi sta lontano non si fa niente");
    let (left, card) = (w.players[0].halo.wait[0], Wonder::Pillar.card());
    assert!((left - (card.wait - 3.0)).abs() < 0.1, "ricarica {}, ne restano {left}", card.wait);
    assert!(w.players[0].halo.grace <= GRACE - card.cost + 2.0, "un miracolo non si paga da solo");
    run(&mut w, card.wait - 2.9);
    assert_eq!(w.players[0].halo.wait[0], 0.0);
}

#[test]
fn miracoli_senza_grazia_non_partono_e_le_armi_ripagano() {
    let mut w = chapel(Wonder::Pillar);
    w.players[0].halo.grace = 2.0;
    beat(&mut w, 1, vec3(0.0, 0.0, -9.0));
    let h = &w.players[0].halo;
    assert!(w.miracles.casts.is_empty() && h.wait[0] == 0.0 && h.open.is_some(), "si resta nel lancio a sceglierne un altro");
    // uno Scorticato abbattuto con la Caldaia rende
    let (mut w, inp) = armed(Arm::Boiler);
    w.spawn_flayed(vec3(0.0, 0.0, -5.0), PI, Mode::Dummy);
    w.players[0].halo.grace = 0.0;
    let mut t = 0;
    while !w.pack.is_empty() && t < 600 {
        let c = w.pack[0].center();
        w.step(&[Input { fire: true, ..look(inp, c) }]);
        t += 1;
    }
    let got = w.players[0].halo.grace;
    assert!((4.0..6.0).contains(&got), "resa {got}");
}

#[test]
fn miracoli_locuste_e_stigmate_passano() {
    let mut w = chapel(Wonder::Locusts);
    for k in 0..4 {
        dummy(&mut w, k as f32 * 3.2, -10.0);
    }
    cast(&mut w, vec3(0.0, 0.4, -10.0), 9.0);
    println!("LOCUSTE uccisi {}", w.kills);
    assert!(w.kills >= 3, "divorato il primo passano agli altri: {}", w.kills);

    let mut w = chapel(Wonder::Stigmata);
    let ids = [-1.4, 1.4].map(|x| dummy(&mut w, x, -10.0));
    cast(&mut w, vec3(0.0, 0.0, -10.0), 1.0);
    let before = w.pack[1].pool;
    let mut out = Out::default();
    let mut r = Rng::new(3);
    w.pack[0].smite(0.3, Vec3::X, 1.0, &mut r, &mut out);
    run(&mut w, 0.2);
    // il primo può anche morirne, e allora la lista si accorcia: l'altro si cerca per nome
    let other = w.pack.iter().find(|f| f.id == ids[1]).map_or(0.0, |f| f.pool);
    assert!(other < before - 0.1, "le ferite dell'uno le sente l'altro");
}

/// Le Locuste stanno aggrappate al corpo, scavano dove mordono, e chi ne è coperto perde pezzi prima di morire.
#[test]
fn miracoli_le_locuste_si_aggrappano_e_scavano() {
    use super::locusts::Bug;
    let mut w = chapel(Wonder::Locusts);
    let id = dummy(&mut w, 0.0, -10.0);
    let whole: usize = w.pack[0].bodies().map(|b| b.grid.count).sum();
    cast(&mut w, vec3(0.0, 0.4, -10.0), 0.4);
    let (mut most, mut legs, mut least, mut thrown, mut slip) = (0, 6, whole, 0, 0.0f32);
    for _ in 0..420 {
        run(&mut w, DT);
        let on: Vec<_> = w.miracles.locusts.iter().filter(|b| b.act == Bug::Eat).collect();
        for b in &on {
            let h = b.hold.expect("chi mangia è aggrappata");
            if let Some(p) = w.flesh(h.body) {
                slip = slip.max(p.pose.transform_point(h.at).distance(b.at));
            }
        }
        most = most.max(on.len());
        thrown += w.miracles.locusts.iter().filter(|b| b.act == Bug::Thrown && b.t < DT * 1.5).count();
        if let Some(f) = w.pack.iter().find(|f| f.id == id && f.alive) {
            legs = legs.min((0..6).filter(|j| f.tip(*j).is_some()).count());
            least = least.min(f.bodies().map(|b| b.grid.count).sum());
        }
    }
    println!("LOCUSTE addosso {most}, scrollate via {thrown}, zampe rimaste {legs}, cubetti {whole} -> {least}, scarto {slip:.2} m, uccisi {}", w.kills);
    assert!(most >= 8 && thrown >= 2 && legs <= 4 && least < whole * 7 / 10);
    assert!(slip < 0.35, "seguono il corpo");
    assert!(w.kills == 1 && w.miracles.locusts.is_empty(), "finito, se ne vanno");
}

/// Un corvo afferra, tira, strappa e se ne va in alto col pezzo: la causa si deve vedere.
#[test]
fn miracoli_i_corvi_strappano_e_portano_via() {
    let mut w = chapel(Wonder::Crows);
    let ids = [-1.4, 1.4].map(|x| dummy(&mut w, x, -10.0));
    cast(&mut w, vec3(0.0, 0.4, -10.0), 0.4);
    let (mut high, mut trips, mut tugs) = (0.0f32, std::collections::BTreeSet::new(), 0);
    let mut lost = [0; 2];
    for _ in 0..360 {
        run(&mut w, DT);
        tugs += w.miracles.crows.iter().filter(|c| c.strain() > 0.0).count();
        for (c, id) in w.miracles.crows.iter().filter_map(|c| Some((c, c.held?))) {
            let k = w.chunk(id).expect("tiene un pezzo che c'è");
            let p = w.phys.bodies[w.chunks[k].rb].center_of_mass();
            assert!(c.t < 0.4 || p.distance(c.at) < 1.2, "il pezzo sta negli artigli: {}", p.distance(c.at));
            high = high.max(p.y);
            trips.insert(id);
        }
        for (k, id) in ids.iter().enumerate() {
            let legs = w.pack.iter().find(|f| f.id == *id).map_or(0, |f| (0..6).filter(|j| f.tip(*j).is_some()).count());
            lost[k] = lost[k].max(6 - legs);
        }
    }
    println!("CORVI pezzi portati via {}, fino a {high:.1} m, uccisi {}, zampe perse {lost:?}, passi a tirare {tugs}", trips.len(), w.kills);
    assert!(trips.len() >= 5 && high > 5.0);
    assert!(lost.iter().all(|l| *l >= 3));
    run(&mut w, 3.0);
    assert!(w.miracles.crows.is_empty(), "finito, se ne vanno");
}

#[test]
fn miracoli_zizzania_li_mette_contro() {
    // il carattere cambia con l'id: deve valere per tutti, non per quello che capita
    for _ in 0..8 {
        let mut w = chapel(Wonder::Tares);
        for k in 0..3 {
            dummy(&mut w, k as f32 * 2.0 - 2.0, -14.0);
            w.pack[k].mode = Mode::Fight;
        }
        let at = w.pack[1].center();
        cast(&mut w, at, 7.0);
        let lost: f32 = w.pack.iter().map(|f| 1.0 - f.pool).sum::<f32>() + w.kills as f32;
        println!("ZIZZANIA vita persa tra loro {lost:.2}");
        assert!(lost > 0.3, "si devono ferire tra loro: {lost}");
    }
}

/// Cinque secondi in cielo, o meno se si clicca; poi giù sul punto scelto, mai oltre venti metri.
#[test]
fn miracoli_la_caduta_aspetta_in_cielo_e_scende_dove_si_sceglie() {
    let mut w = chapel(Wonder::Dive);
    dummy(&mut w, 0.0, -14.0);
    cast(&mut w, vec3(6.0, 0.4, -14.0), 1.5);
    let p = &w.players[0];
    assert!(p.pos.y > 9.0 && matches!(p.leap, Some(Leap::Perch { .. })), "sta su: {}", p.pos);
    let inp = sight(&w, vec3(0.0, 0.4, -14.0));
    w.step(&[Input { fire: true, ..inp }]);
    run(&mut w, 1.6);
    let p = &w.players[0];
    assert!(p.pos.distance(vec3(0.0, 0.0, -14.0)) < 1.5, "atterra dove si clicca: {}", p.pos);
    assert!(p.leap.is_none() && p.hp == 100.0);
    assert!(w.kills == 1 && !w.props.is_empty(), "la roccia resta");
    // senza cliccare scende da sola, e chi guarda lontano si ferma a venti metri
    let mut w = chapel(Wonder::Dive);
    let far = vec3(0.0, 0.0, -45.0);
    cast(&mut w, far, 0.0);
    let mut t = 0.0;
    while w.players[0].leap.is_some() && t < 9.0 {
        let inp = sight(&w, far);
        w.step(&[inp]);
        t += DT;
    }
    let away = w.players[0].pos.with_y(0.0).length();
    println!("CADUTA da sola dopo {t:.1} s, a {away:.1} m");
    assert!((PERCH..PERCH + 1.6).contains(&t) && (18.0..21.0).contains(&away));
}

#[test]
fn miracoli_le_gole_cedono() {
    for (wonder, at) in [
        (Wonder::Pillar, vec3(0.0, 0.0, -9.0)),
        (Wonder::Spill, vec3(3.0, 0.0, -3.0)),
        (Wonder::Ray, vec3(0.0, 0.0, -5.0)),
    ] {
        let mut w = chapel(wonder);
        w.lone_throat(vec3(0.0, 0.0, -9.0), Vec3::Z, 1.0);
        let mut n = 0;
        while w.nests[0].alive() > 0 && n < 6 {
            n += 1;
            (w.players[0].pos, w.players[0].hp) = (Vec3::ZERO, 100.0);
            cast(&mut w, at, 3.0);
        }
        println!("GOLA {}: {n} miracoli", wonder.card().name);
        assert!(w.nests[0].alive() == 0 && n <= 3, "{wonder:?}: {n}");
    }
}

/// Q entra e basta: ci si resta finché non si lancia o non si esce, e intanto ci si muove come sempre.
#[test]
fn miracoli_q_apre_il_lancio_e_ci_si_resta() {
    let mut w = chapel(Wonder::Pillar);
    let inp = Input { fire: true, ..sight(&w, vec3(0.0, 0.0, -10.0)) };
    let rest = Input { fire: false, ..inp };
    w.step(&[inp]);
    w.step(&[Input { halo: true, ..inp }]);
    let tank = w.players[0].kit.tank;
    (0..600).for_each(|_| w.step(&[inp]));
    let p = &w.players[0];
    assert!(p.halo.open.is_some() && p.halo.last.is_none(), "il grilletto già premuto non lancia, e il tempo non chiude niente");
    assert_eq!(p.kit.tank, tank, "nel lancio l'arma tace");
    // si salta e ci si sposta
    w.step(&[Input { jump: true, ..rest }]);
    assert!(w.players[0].vel.y > 3.0 && w.players[0].halo.open.is_some());
    run(&mut w, 1.5);
    // la rotella gira in tondo, i numeri scelgono
    for (turn, digit, pick) in [(1, 0, 1), (-2, 0, 3), (1, 0, 0), (0, 3, 2)] {
        w.step(&[Input { turn, digit, ..rest }]);
        assert_eq!(w.players[0].halo.pick, pick);
    }
    // il destro esce, Q pure
    w.step(&[Input { right: true, ..rest }]);
    assert!(w.players[0].halo.open.is_none());
    w.step(&[Input { halo: true, ..rest }]);
    assert!(w.players[0].halo.open.is_some());
    w.step(&[Input { halo: true, ..rest }]);
    let h = &w.players[0].halo;
    assert!(h.open.is_none() && h.grace == GRACE && w.miracles.casts.is_empty(), "uscire non costa niente");
}

#[test]
fn miracoli_le_difese_difendono() {
    // il Muro: struttura vera, resta aperto il lancio e se ne piazza subito un altro
    let mut w = chapel(Wonder::Wall);
    cast(&mut w, vec3(0.0, 0.0, -10.0), 0.5);
    let one = w.props.len();
    assert!(one > 0);
    assert!(w.players[0].halo.open.is_some(), "dopo un muro si resta nel lancio");
    let inp = sight(&w, vec3(-9.0, 0.0, -9.0));
    w.step(&[Input { fire: true, ..inp }]);
    run(&mut w, 0.5);
    assert_eq!(w.props.len(), one * 2, "basta un altro clic");
    assert!(w.players[0].halo.grace <= GRACE - 2.0 * Wonder::Wall.card().cost + 1.0);

    // il Cerchio cura anche mentre si viene colpiti
    let mut w = chapel(Wonder::Circle);
    w.players[0].hp = 10.0;
    cast(&mut w, vec3(0.0, 0.0, -10.0), 0.2);
    for _ in 0..120 {
        w.players[0].since_hurt = 0.0;
        w.step(&[idle()]);
    }
    println!("CERCHIO in due secondi: vita {:.0}", w.players[0].hp);
    assert!((38.0..55.0).contains(&w.players[0].hp));

    // lo Scudo: non si perde vita e il colpo torna indietro
    let mut w = chapel(Wonder::Shield);
    dummy(&mut w, 0.0, -1.3);
    cast(&mut w, vec3(0.0, 0.0, -10.0), 0.2);
    let blow = || Out { hurt: vec![(Vec3::Z * 3.0, 20.0)], ..Default::default() };
    w.wound(0, &mut blow());
    assert_eq!(w.players[0].hp, 100.0);
    assert!(w.pack.iter().all(|f| f.pool < 0.9), "non ha restituito niente");
    run(&mut w, 5.5);
    w.wound(0, &mut blow());
    assert!(w.players[0].hp < 100.0, "finito il tempo si torna a prenderle");
}

#[test]
fn miracoli_i_movimenti_portano() {
    // Slancio: si travolge chi c'è in mezzo e resta la scia
    let mut w = chapel(Wonder::Rush);
    let id = dummy(&mut w, 0.2, -5.0);
    cast(&mut w, vec3(0.0, 0.0, -20.0), 0.6);
    let p = w.players[0].pos;
    assert!((p.z + 11.0).abs() < 0.6 && w.players[0].leap.is_none(), "arrivato a {p}");
    let far = |f: &Flayed| f.pos.distance(vec3(0.2, 0.0, -5.0));
    assert!(w.pack.iter().find(|f| f.id == id).is_none_or(|f| far(f) > 2.0), "scagliato via");
    assert_eq!(w.miracles.wires.len(), 1);
    // contro un muro ci si ferma prima
    let mut w = chapel(Wonder::Rush);
    w.add(vec3(-3.0, 0.0, -6.0), 0.0, prop::brick_wall(6.0, 3.2, &[], 8));
    cast(&mut w, vec3(0.0, 0.0, -20.0), 0.8);
    println!("SLANCIO contro un muro: fermo a {}", w.players[0].pos);
    assert!((-5.9..-3.5).contains(&w.players[0].pos.z));

    // Varco: si arriva dove si guarda, cioè dove stava la sagoma
    let mut w = chapel(Wonder::Swap);
    let at = vec3(4.0, 0.0, -13.0);
    cast(&mut w, at, 0.3);
    println!("VARCO arrivo in {}", w.players[0].pos);
    assert!(w.players[0].pos.distance(at) < 0.6);
}

/// Qualunque zona esca, il primo attacco sta a pochi passi da dove si atterra.
#[test]
fn zona_il_primo_punto_di_interesse_sta_vicino() {
    for seed in 1..=60 {
        let z = super::shift::Zone::roll(seed);
        let near = z.yards.iter().map(|y| y.0.distance(z.land)).fold(f32::MAX, f32::min);
        assert!(near < 60.0, "zona {seed}: {near:.0} m");
    }
}

/// Un Rigattiere accostato a una parete di terra se ne scosta: niente spalle infilate dentro.
#[test]
fn rigattiere_sta_fuori_dalle_pareti() {
    let mut w = World::new(1);
    let (at, r) = (bevy::math::vec2(30.0, 0.0), 9.0);
    w.soil.dig(&[super::soil::Dig::Room { at, r, deep: 6.0 }], |_| true);
    for k in 0..4 {
        let turn = k as f32 * 1.57;
        // il punto più vicino alla parete dove si sta ancora in piedi
        let out = bevy::math::Quat::from_rotation_y(turn) * Vec3::X;
        let foot = |d: f32| vec3(at.x, 0.0, at.y) + out * d;
        let edge = (0..90).map(|i| i as f32 * 0.1).find(|d| w.soil.slope(foot(*d)).length() > 0.6).unwrap();
        w.hoard.clear();
        w.spawn_hoarder(foot(edge - 0.2), turn, Mode::Dummy);
        let deepest = |w: &World| {
            let mid = w.hoard[0].bodies().map(|b| b.pose.transform_point(b.grid.centroid()));
            mid.map(|c| w.soil.at(c) - c.y).fold(f32::MIN, f32::max)
        };
        run(&mut w, 0.1);
        let was = deepest(&w);
        run(&mut w, 2.0);
        let now = deepest(&w);
        println!("PARETE {k}: il pezzo più dentro da {was:.2} a {now:.2} m sotto la terra");
        assert!(now < 0.15, "{now}");
    }
}

/// Qualunque materia si prenda a colpi, non devono restare né lamelle attaccate né briciole a terra.
#[test]
fn niente_rimasugli_attaccati_o_a_terra() {
    for m in [mat::STONE, mat::CONCRETE, mat::WOOD, mat::GLASS, mat::BONE, mat::FLESH, mat::SALT] {
        let mut w = solo(prop::sample(m).1);
        w.chunks.clear();
        let (at, high) = {
            let b = &w.props[0].body;
            (b.pose.translation, b.grid.dims.y as f32 * b.grid.size)
        };
        let mut r = Rng::new(5 + m as u64);
        for _ in 0..30 {
            let p = at + vec3(r.s() * 0.4, (0.1 + 0.8 * r.f()) * high, r.s() * 0.3);
            hit(&mut w, p, Vec3::NEG_Z, &arms::PUNCH);
            for _ in 0..6 {
                w.step(&[Input::default()]);
            }
        }
        assert!(w.props[0].body.grid.scraps(SCRAP).is_empty(), "attaccati, materia {m}");
        for _ in 0..60 * 12 {
            w.step(&[Input::default()]);
        }
        let small = w.chunks.iter().filter(|c| c.body.grid.count as f32 * c.body.grid.size.powi(3) < SCRAP).count();
        assert_eq!(small, 0, "a terra, materia {m}");
    }
}

/// Per guardare: la mappa delle strade di un nido, una lettera ogni due metri.
#[test]
#[ignore]
fn vedi_strade() {
    for kind in KINDS {
        let mut w = nest(kind);
        let door = w.doorstep(0).0;
        for bare in [true, false] {
            let none = super::site::Props::default();
            w.paths.update([door].into_iter(), 0, if bare { &none } else { &w.props }, 0);
            println!("{kind:?} porta {door} senza strutture {bare}");
            let r = w.nests[0].reach as i32 / 2 + 2;
            for z in -r..=r {
                let row = (-r..=r).map(|x| {
                    let p = vec3(x as f32 * 2.0, 0.0, z as f32 * 2.0);
                    let near = |l: &throat::Throat| (l.at + l.out * 3.2 * l.size).distance(p.with_y(l.at.y)) < 1.5;
                    let deep = w.soil.at(p) < -1.0;
                    match w.paths.left(&w.soil, p, 0) {
                        _ if w.nests[0].throats.iter().any(near) => 'G',
                        None => {
                            if deep {
                                '#'
                            } else {
                                '+'
                            }
                        }
                        Some(_) if deep => '.',
                        Some(_) => ' ',
                    }
                });
                println!("|{}", row.collect::<String>());
            }
        }
    }
}

/// Disegna le strutture degli avamposti in /tmp/forme, di tre quarti, per guardarle in fretta.
#[test]
#[ignore]
fn vedi_avamposti() {
    std::fs::create_dir_all("/tmp/forme").unwrap();
    let only = scape::Biome::ALL.into_iter().flat_map(places::Place::of).map(outpost::Spot::Only);
    for spot in only {
        for (k, (_, _, g)) in spot.build(0).into_iter().enumerate() {
            const N: usize = 420;
            let size = g.dims.as_vec3() * g.size;
            let mid = g.origin + size * 0.5;
            let turn = bevy::math::Quat::from_rotation_x(0.35) * bevy::math::Quat::from_rotation_y(0.6);
            let k1 = N as f32 * 0.92 / size.length();
            let mut deep = vec![(f32::MIN, 0u8); N * N];
            for i in g.solid() {
                let p = turn * (g.center(g.cell_of(i)) - mid);
                let (x, y) = (N as f32 * 0.5 + p.x * k1, N as f32 * 0.5 - p.y * k1);
                let r = (g.size * k1 * 0.75).max(0.6);
                for v in (y - r) as usize..=((y + r) as usize).min(N - 1) {
                    for u in (x - r) as usize..=((x + r) as usize).min(N - 1) {
                        let d = &mut deep[u + v * N];
                        if p.z > d.0 {
                            *d = (p.z, g.cells[i]);
                        }
                    }
                }
            }
            let mut out = format!("P6 {N} {N} 255\n").into_bytes();
            for i in 0..N * N {
                let (z, m) = deep[i];
                let near = |j: usize| if deep[j].0 > f32::MIN && z > f32::MIN { z - deep[j].0 } else { 0.0 };
                let lit =
                    0.55 + 1.6 * (near((i + N).min(N * N - 1)) * -0.6 + near((i + 1).min(N * N - 1)) * 0.4) * k1 * 0.12;
                let c = [(m as f32 * 0.37).fract(), (m as f32 * 0.61).fract(), (m as f32 * 0.83).fract()];
                let lit = if z == f32::MIN { 0.0 } else { lit.clamp(0.15, 1.0) };
                out.extend(c.map(|c| ((0.45 + 0.55 * c) * lit * 255.0) as u8));
            }
            std::fs::write(format!("/tmp/forme/{spot:?}-{k}.ppm"), out).unwrap();
        }
    }
}

/// Dalle porte di case, chiesa e luoghi si entra davvero.
#[test]
fn si_entra_dalle_porte() {
    use flora::Kind::*;
    let grave = places::Place::Graves.build(0).swap_remove(0).2;
    // la porta delle case la dice il progetto: basta il lato davanti
    let door = |k: flora::Kind| {
        k.home().map(|d| {
            let ahead = |h: &home::Hole| {
                let w = &d.wings[h.wing];
                (w.from(w.off(h.side, Vec3::Z)) - w.from(w.off(h.side, Vec3::ZERO))).z > 0.9
            };
            let h = d.holes.iter().find(|h| ahead(h) && matches!(h.cut, home::Cut::Door | home::Cut::Gate));
            let h = h.unwrap_or_else(|| panic!("{k:?} non ha una porta davanti"));
            d.wings[h.wing].from(d.wings[h.wing].off(h.side, h.at.center().extend(0.0)))
        })
    };
    let homes = (0..6).map(|n| home::house(3, n)).chain((0..3).map(|n| home::farm(3, n)));
    let all = homes.chain((0..4).flat_map(|n| [Church(n), Belfry(n)])).map(|k| (format!("{k:?}"), k.grid(0), door(k).map_or((0.0, k.plot().1), |p| (p.x, p.z * 2.0))));
    for (name, g, (x, deep)) in all.chain([("sepolcro".into(), grave, (0.0, 8.8))]) {
        let mut w = World::new(1);
        w.clear();
        w.add(Vec3::ZERO, 0.0, g);
        w.lay();
        w.players[0].pos = vec3(x, 0.05, deep * 0.5 + 1.5);
        (0..240).for_each(|_| w.step(&[Input { mv: Vec2::Y, ..Default::default() }]));
        let z = w.players[0].pos.z;
        assert!(z < deep * 0.5 - 1.4, "{name}: resta fuori, a {z}");
    }
}

/// La scala del mulino si sale a piedi, dalla porta al ballatoio.
#[test]
fn si_sale_sul_mulino() {
    let mut w = World::new(1);
    w.clear();
    let g = places::Place::Mill.build(0).swap_remove(0).2;
    let foot = (g.origin + g.dims.as_vec3() * g.size * 0.5).with_y(0.0);
    w.add(-foot, 0.0, g);
    w.lay();
    w.players[0].pos = vec3(0.0, 0.05, -6.5);
    let goal = |k: i32| {
        // dentro, poi in tondo lungo il muro, poi fuori dalla porta di sopra
        let a = -PI * 0.5 + 0.35 + 0.12 * (k - 1) as f32;
        match k {
            0 => vec3(0.0, 0.0, -3.0),
            1..=46 => vec3(a.cos(), 0.0, a.sin()) * 2.85,
            _ => vec3(0.0, 0.0, -4.6),
        }
    };
    let mut k = 0;
    for _ in 0..1500 {
        let p = w.players[0].pos;
        let d = (goal(k) - p).with_y(0.0);
        if d.length() < 0.35 {
            k += 1;
            if k == 48 {
                break;
            }
        }
        let yaw = (-d.x).atan2(-d.z);
        w.step(&[Input { mv: Vec2::Y, yaw, ..Default::default() }]);
    }
    let p = w.players[0].pos;
    assert!(k == 48 && p.y > 6.0, "si ferma alla tappa {k}, in {p}");
    let glass = places::Place::Mill.boon().unwrap().0;
    assert!(p.distance(glass) < 1.5, "dal ballatoio non si arriva al cannocchiale: {p}");
}

/// Una zona di quel bioma senza nemici, con chi gioca accanto a ciò che offre `place`; e quale `boon` è.
fn doni(biome: scape::Biome, place: places::Place) -> (World, usize) {
    let mut w = World::shift(shift::Zone::of(3, biome), 1, &std::sync::atomic::AtomicBool::new(false)).unwrap();
    let s = w.shift.as_mut().unwrap();
    s.camps.fill(true);
    let k = s.boons.iter().position(|b| b.place == place).unwrap();
    (w.players[0].drop, w.players[0].grounded) = (false, true);
    accanto(&mut w, k);
    (w, k)
}
/// Porta chi gioca in un punto libero da cui si arriva alla cosa `k`.
fn accanto(w: &mut World, k: usize) {
    let at = w.shift.as_ref().unwrap().boons[k].at;
    let free = (0..64).map(|i| at + bevy::math::Quat::from_rotation_y(i as f32 * 0.7) * Vec3::Z * (0.3 + 0.03 * i as f32));
    let q = free.into_iter().find(|q| w.props.probe(*q, 0.35, 0.3, 1.8).is_none()).expect("nessuno può starci accanto");
    (w.players[0].pos, w.players[0].prev, w.players[0].vel) = (q, q, Vec3::ZERO);
    assert_eq!(w.shift.as_ref().unwrap().near_boon(q), Some(k));
}
fn premi() -> Input {
    Input { hand: true, ..Default::default() }
}

#[test]
fn case_utili_del_borgo() {
    let stop = std::sync::atomic::AtomicBool::new(false);
    let mut w = World::shift(shift::Zone::of(4, scape::Biome::Fields), 1, &stop).unwrap();
    let list: Vec<_> = w.shift.as_ref().unwrap().town.iter().map(|h| (h.help, h.at)).collect();
    let count = |k| list.iter().filter(|h| h.0 == k).count();
    assert!(count(town::Help::Shop) == 1 && count(town::Help::Cellar) >= 2 && count(town::Help::Bell) == 1, "{list:?}");
    let go = |w: &mut World, at: Vec3| {
        let p = &mut w.players[0];
        (p.pos, p.prev, p.vel, p.drop) = (at, at, Vec3::ZERO, false);
        w.step(&[Input { hand: true, ..Input::default() }]);
        w.step(&[Input::default()]);
    };
    let at = |k| list.iter().find(|h| h.0 == k).unwrap().1;
    w.players[0].kit.spare_tank = 0;
    go(&mut w, at(town::Help::Shop));
    assert_eq!(w.players[0].kit.spare_tank, w.players[0].kit.most().0, "la bottega riempie");
    w.players[0].kit.spare_tank = 0;
    go(&mut w, at(town::Help::Shop));
    assert_eq!(w.players[0].kit.spare_tank, 0, "poi è vuota per un po'");
    let from = at(town::Help::Cellar);
    go(&mut w, from);
    let to = w.players[0].pos;
    println!("cantina: da {from} a {to}");
    assert!(to.distance(from) > 40.0 && w.players[0].dark > 0.8);
    assert!(list.iter().any(|h| h.0 == town::Help::Cellar && h.1.distance(to) < 1.0));
    // la campana porta via chi sta attorno
    let bell = at(town::Help::Bell);
    (w.pack, w.fleas) = (vec![], vec![]);
    let q = w.soil.on(bell + vec3(60.0, 0.0, 0.0));
    w.spawn_flayed(q, 0.0, Mode::Fight);
    go(&mut w, bell);
    let away = w.soil.on(bell + vec3(60.0, 0.0, 70.0));
    (w.players[0].pos, w.players[0].prev) = (away, away);
    let id = w.pack.iter().min_by(|a, b| a.pos.distance(q).total_cmp(&b.pos.distance(q))).unwrap().id;
    let far = |w: &World| w.pack.iter().find(|f| f.id == id).map(|f| f.pos.distance(bell));
    let was = far(&w).unwrap();
    (0..60 * 14).for_each(|_| {
        w.players[0].hp = 100.0;
        w.step(&[Input::default()]);
    });
    println!("campana: da {was:.0} m a {:?}", far(&w));
    assert!(far(&w).is_none_or(|d| d < was * 0.5), "i demoni devono correrci, non passeggiare");
}

#[test]
fn doni_campagna_e_borgo() {
    use boon::State;
    use places::Place;
    let (mut w, k) = doni(scape::Biome::Fields, Place::Mill);
    w.step(&[premi()]);
    let s = w.shift.as_ref().unwrap();
    assert!(s.boons[k].state == State::Spent && s.scouted.len() == 1);

    let (mut w, k) = doni(scape::Biome::Town, Place::Market);
    w.players[0].kit.spare_tank = 3;
    w.step(&[premi()]);
    assert_eq!(w.players[0].kit.spare_tank, 2 * arms::SPARE_TANK);
    // una cassa qualunque non toglie quello che si ha in più
    assert_eq!(w.players[0].kit.stock(400, 16), (0, 0));

    // il cimitero: la porta chiude, si apre a ondata finita, e il miracolo si lancia una volta sola senza Grazia
    assert_eq!(w.shift.as_ref().unwrap().boons[k].state, State::Spent);
    let k = w.shift.as_ref().unwrap().boons.iter().position(|b| b.place == Place::Graves).unwrap();
    accanto(&mut w, k);
    let state = |w: &World| w.shift.as_ref().unwrap().boons[k].state;
    let n = w.props.len();
    w.step(&[premi()]);
    assert!(matches!(state(&w), State::Busy(_)) && w.due.len() + w.alive() >= 23);
    for _ in 0..240 {
        w.players[0].hp = 100.0;
        w.step(&[Input::default()]);
    }
    assert!(matches!(state(&w), State::Busy(_)), "si è aperta con l'ondata ancora in piedi");
    let c = w.shift.as_ref().unwrap().boons[k].mid;
    for _ in 0..300 {
        w.cull(c, 70.0);
        w.step(&[Input::default()]);
        if state(&w) == State::Ripe {
            break;
        }
    }
    assert_eq!(state(&w), State::Ripe, "non si apre");
    assert!(w.props.len() <= n);
    // si entra a piedi dal viale, anche coi pezzi della porta per terra
    let (at, yaw) = { let b = &w.shift.as_ref().unwrap().boons[k]; (b.at, b.yaw) };
    let q = w.soil.on(c + bevy::math::Quat::from_rotation_y(yaw) * vec3(0.0, 0.0, -5.0));
    (w.players[0].pos, w.players[0].prev, w.players[0].vel) = (q, q, Vec3::ZERO);
    let run = (at - q).with_y(0.0).normalize();
    for _ in 0..480 {
        w.players[0].hp = 100.0;
        // i corpi per terra lo spostano di lato: come farebbe chiunque, torna in mezzo al viale
        let me = w.players[0].pos;
        let to = q + run * ((me - q).dot(run) + 1.2) - me;
        w.step(&[Input { mv: Vec2::Y, yaw: (-to.x).atan2(-to.z), ..Default::default() }]);
        if w.players[0].pos.distance(at) < 1.6 {
            break;
        }
    }
    let me = w.players[0].pos;
    assert_eq!(w.shift.as_ref().unwrap().near_boon(me), Some(k), "resta fuori dalla cappella: {me}, {at}");
    w.step(&[premi()]);
    assert_eq!(w.shift.as_ref().unwrap().eyes, 1);
    // il miracolo grande lo presta il nido più grande: si lancia una volta sola, senza Grazia
    let mut out = Out::default();
    w.lend(5, &mut out);
    let h = &mut w.players[0].halo;
    assert!(h.loan && h.deck.seat(h.at(4)).is_none() && h.seats() == 5);
    h.grace = 0.0;
    assert!(h.ready(4) && !h.ready(0));
}

#[test]
fn doni_foresta() {
    use boon::State;
    use places::Place;
    let (mut w, k) = doni(scape::Biome::Wood, Place::Hollow);
    w.players[0].hp = 20.0;
    w.step(&[premi()]);
    assert!(w.players[0].hp > 99.0 && w.players[0].bark == boon::BARK);
    let state = |w: &World, k: usize| w.shift.as_ref().unwrap().boons[k].state;
    assert_eq!(state(&w, k), State::Spent);

    let k = w.shift.as_ref().unwrap().boons.iter().position(|b| b.place == Place::Henge).unwrap();
    accanto(&mut w, k);
    let h = &mut w.players[0].halo;
    (h.grace, h.wait[0]) = (0.0, 60.0);
    w.step(&[premi()]);
    let mut seen = 0;
    for _ in 0..(10.5 / DT) as usize {
        w.players[0].hp = 100.0;
        w.step(&[Input::default()]);
        seen = seen.max(w.alive() + w.due.len());
    }
    let h = &w.players[0].halo;
    assert!(h.grace > 50.0 && h.wait[0] < 1.0, "Grazia {}, attesa {}", h.grace, h.wait[0]);
    assert!(seen >= 14, "non è arrivato nessuno: {seen}");
    // fuori dal cerchio il tempo si ferma
    let c = w.shift.as_ref().unwrap().boons[k].mid;
    w.players[0].pos = w.soil.on(c + Vec3::X * 20.0);
    let was = state(&w, k);
    w.step(&[Input::default()]);
    assert_eq!(state(&w, k), was);
}

#[test]
#[ignore]
fn conta_luoghi() {
    for p in scape::Biome::ALL.into_iter().flat_map(places::Place::of) {
        for (k, (_, _, g)) in p.build(0).into_iter().enumerate() {
            let mut n = std::collections::BTreeMap::new();
            g.solid().for_each(|i| *n.entry(g.cells[i]).or_insert(0) += 1);
            println!("{p:?} {k}: {} {:?} {n:?}", g.dims, g.origin);
        }
    }
}

/// I punti di interesse: ogni struttura è un pezzo solo e resta in piedi, anche su terreno mosso.
#[test]
fn avamposti_reggono() {
    let mut bad = vec![];
    let only = scape::Biome::ALL.into_iter().flat_map(places::Place::of).map(|p| (outpost::Spot::Only(p), 1));
    for (spot, n) in outpost::MIX.into_iter().chain(only) {
        for k in 0..if spot == outpost::Spot::Yard(0) { n } else { 1 } {
            let spot = if let outpost::Spot::Yard(_) = spot { outpost::Spot::Yard(k) } else { spot };
            let mut w = World::new(1);
            w.clear();
            w.players[0].pos = vec3(40.0, 0.0, 40.0);
            for (off, yaw, g) in spot.build(k as u32) {
                let foot = (g.origin + g.dims.as_vec3() * g.size * 0.5).with_y(0.0);
                w.add(vec3(off.x, 0.0, off.y) - bevy::math::Quat::from_rotation_y(yaw) * foot, yaw, g);
            }
            w.lay();
            let count = |w: &World| w.props.iter().map(|p| p.body.grid.count).sum::<usize>();
            let (all, was) = (w.props.len(), count(&w));
            let look = |(k, p): (usize, &Prop)| {
                let (c, g) = (p.check(), &p.body.grid);
                let at = c.loose.iter().chain(&c.crushed).next().map(|&i| (g.cells[i], g.center(g.cell_of(i))))?;
                Some((k, c.loose.len(), c.crushed.len(), at))
            };
            let broken: Vec<_> = w.props.iter().enumerate().filter_map(look).collect();
            run(&mut w, 2.0);
            println!("AVAMPOSTO {spot:?}: {all} strutture, {was} cubetti, {broken:?} rotte, restano {}", count(&w));
            if !broken.is_empty() || count(&w) < was {
                bad.push(spot);
            }
        }
    }
    assert!(bad.is_empty(), "{bad:?}");
}

/// Le forme ingrandite dei nidi restano intere.
#[test]
fn nidi_le_forme_reggono() {
    use lair::Thing::*;
    let mut bad = 0;
    let mut look = |name: String, g: Grid, small: usize| {
        let p = Prop::new(0, Vec3::ZERO, 0.0, g);
        let c = p.check();
        let n = p.body.grid.count;
        println!("FORMA {name}: {n} cubetti di {small}, sciolti {}, schiacciati {}", c.loose.len(), c.crushed.len());
        bad += (n * 10 < small * 9 || !c.loose.is_empty() || !c.crushed.is_empty()) as i32;
    };
    for t in [Eggs, Pods, Stalks, Heap, Spine, Wreck, Mound, Spire, Husk, Spur, Boulder] {
        let most = if t == Pods { 1.8 } else { 2.0 };
        for (k, s) in [(0, 1.4), (1, most), (2, most)] {
            look(format!("{t:?} {k} x{s}"), lair::thing(t, k, s).0, lair::thing(t, k, 1.0).0.count);
        }
    }
    for w in [8.0, 9.0] {
        (0..3).for_each(|k| look(format!("velo {k} {w}"), lair::drape(w, k).0, lair::veil(k).count));
        look(format!("fauci {w}"), lair::gate(w).0, lair::maw().count);
    }
    (0..3).for_each(|k| look(format!("campata {k}"), lair::great_bay(k).0, lair::bay(k).count));
    look("cranio".into(), lair::great_skull().0, lair::skull().count);
    for (tall, k) in [(5.0, 0), (6.5, 3), (8.5, 1), (8.5, 4)] {
        look(format!("zanna {tall}"), lair::tusk(tall, k).0, 1);
    }
    assert!(bad == 0);
}

/// Un mondo piatto in cui le munizioni contano, senza costruire una zona intera.
fn counted(arm: Arm) -> (World, Input) {
    let (mut w, inp) = armed(arm);
    w.players[0].kit.endless = false;
    (w, inp)
}

#[test]
fn munizioni_calano_e_a_secco_resta_il_raschiatoio() {
    for (arm, full) in [(Arm::Boiler, arms::TANK + arms::SPARE_TANK), (Arm::Punch, arms::DRUM + arms::SPARE_DRUM)] {
        let (mut w, inp) = counted(arm);
        let inp = look(inp, vec3(0.0, 8.0, -30.0));
        let (mut n, mut dry) = (0, 0);
        for _ in 0..60 * 90 {
            let was = w.players[0].since_shot;
            w.step(&[Input { fire: true, ..inp }]);
            n += (w.players[0].since_shot < was) as u32;
            dry += w.ev.drain(..).filter(|e| matches!(e, Ev::Dry)).count();
        }
        println!("MUNIZIONI {arm:?}: {n} colpi in tutto, scatti a vuoto {dry}");
        assert_eq!(n, full);
        assert_eq!(dry, 1, "col grilletto tenuto scatta a vuoto una volta sola");
        // la lama funziona sempre
        steps(&mut w, Input { fire: true, arm: Arm::Scraper, ..inp }, (arms::SWAP * 60.0) as usize + 10);
        assert!(w.players[0].kit.swing.is_some());
    }
}

#[test]
fn munizioni_ricaricare_prima_non_butta_colpi() {
    let (mut w, inp) = counted(Arm::Boiler);
    let inp = look(inp, vec3(0.0, 8.0, -30.0));
    steps(&mut w, Input { fire: true, ..inp }, 60);
    let k = w.players[0].kit.clone();
    assert!(k.tank < arms::TANK);
    steps(&mut w, Input { reload: true, ..inp }, 1);
    steps(&mut w, inp, (arms::REFILL * 60.0) as usize + 10);
    let now = &w.players[0].kit;
    assert_eq!(now.tank, arms::TANK);
    assert_eq!(now.tank + now.spare_tank, k.tank + k.spare_tank);
}

#[test]
fn munizioni_casse_e_stazione_in_un_turno() {
    let mut w = World::shift(shift::Zone::roll(5), 1, &std::sync::atomic::AtomicBool::new(false)).unwrap();
    println!("CASSE nella zona: {}", w.boxes.len());
    assert!(w.boxes.len() >= w.nests.len() + 2);
    assert!(!w.players[0].kit.endless);
    let lift = w.shift.as_ref().unwrap().zone.lift;
    let by = w.boxes.iter().map(|b| b.at.with_y(0.0).distance(vec3(lift.x, 0.0, lift.y)));
    let by: Vec<f32> = by.filter(|d| *d < 14.0).collect();
    println!("CASSE al montacarichi: {by:?}");
    assert_eq!(by.len(), 2);
    // una cassa all'aperto: quelle delle tane sono sotto terra, e lì la stazione non arriva
    let i = w.boxes.iter().position(|b| !w.soil.roofed(b.at) && !w.soil.roofed(b.at + Vec3::X * 1.3)).unwrap();
    w.boxes.swap(0, i);
    let at = w.boxes[0].at;
    (w.players[0].pos, w.players[0].prev) = (at + Vec3::X * 1.3, at + Vec3::X * 1.3);
    (w.players[0].drop, w.players[0].vel) = (false, Vec3::ZERO);
    // piena: la cassa resta chiusa
    w.step(&[Input { hand: true, ..idle() }]);
    assert!(!w.boxes[0].open);
    (w.players[0].kit.spare_tank, w.players[0].kit.spare_drum) = (0, 0);
    w.step(&[Input { hand: true, ..idle() }]);
    let k = &w.players[0].kit;
    assert!(w.boxes[0].open && k.spare_tank == supply::BOX.0 && k.spare_drum == supply::BOX.1);
    w.step(&[Input { hand: true, ..idle() }]);
    assert_eq!(w.players[0].kit.spare_tank, supply::BOX.0, "una cassa si apre una volta sola");

    // la stazione: non prima del tempo, poi arriva, riempie e cura
    w.step(&[Input { call: true, ..idle() }]);
    assert!(w.station.coming.is_none());
    w.station.wait = 0.0;
    w.step(&[Input { call: true, ..idle() }]);
    let (land, _) = w.station.coming.unwrap_or_else(|| panic!("non chiamata da {}: {:?}", w.players[0].pos, w.soil.roofed(w.players[0].pos)));
    for _ in 0..(supply::FALL * 60.0) as usize + 5 {
        w.players[0].hp = 40.0;
        w.step(&[idle()]);
        check(&w);
    }
    let b = w.boxes.last().unwrap();
    assert!(b.station && b.at == land && w.station.wait > 0.0);
    println!("STAZIONE a {:.1} m da chi l'ha chiamata", land.distance(w.players[0].pos));
    (w.players[0].pos, w.players[0].prev) = (land + Vec3::X * 1.8, land + Vec3::X * 1.8);
    w.step(&[Input { hand: true, ..idle() }]);
    assert!(w.players[0].hp > 99.0 && w.players[0].kit.spare_tank == arms::SPARE_TANK);
    for _ in 0..60 {
        w.step(&[idle()]);
        check(&w);
    }
}

/// Quanti colpi costa abbattere ciò che arriva davvero, mirando bene: serve a dimensionare le scorte.
#[test]
#[ignore]
fn misura_colpi_per_nemico() {
    for (arm, flayed, fleas) in [(Arm::Boiler, 3, 0), (Arm::Boiler, 1, 6), (Arm::Punch, 3, 0)] {
        let (mut w, inp) = counted(arm);
        let (mut shots, mut waves) = (0, 0);
        for t in 0..60 * 60 {
            if t % 720 == 0 {
                waves += 1;
                for i in 0..flayed + fleas {
                    let at = vec3(i as f32 * 1.6 - 3.0, 0.0, -20.0);
                    if i < flayed { w.spawn_flayed(at, PI, Mode::Fight) } else { _ = w.spawn_flea(at, PI, Mode::Fight) }
                }
            }
            let p = w.players[0].pos;
            let foe = w.pack.iter().map(|f| f.center()).chain(w.fleas.iter().map(|f| f.center()));
            let foe = foe.min_by(|a, b| a.distance(p).total_cmp(&b.distance(p)));
            let was = w.players[0].since_shot;
            let at = foe.unwrap_or(vec3(0.0, 1.0, -20.0));
            w.step(&[Input { fire: foe.is_some(), ..look(Input { ray_o: p + Vec3::Y * 1.62, ..inp }, at) }]);
            shots += (w.players[0].since_shot < was) as u32;
            w.players[0].hp = 100.0;
        }
        println!(
            "MUNIZIONI {arm:?} gruppi da {flayed}+{fleas}: {} colpi a gruppo, abbattuti {} e {}",
            shots / waves,
            w.kills,
            w.squashed
        );
    }
}

// ---------------------------------------------------------------- comportamenti

mod testa {
    use super::super::mind::{self, CRY_FOR, Mood, Plan};
    use super::*;
    use bevy::math::Quat;
    use std::collections::BTreeMap;

    /// Un gruppo che pascola attorno a un punto, senza sapere di chi gioca, che sta in (0, 8).
    fn herd(flayed: usize, fleas: usize, z: f32) -> World {
        let mut w = arena(0);
        for k in 0..flayed + fleas {
            let a = k as f32 * 2.4;
            let at = vec3(a.cos(), 0.0, a.sin()) * 1.3 * (k as f32).sqrt() + vec3(0.0, 0.0, z);
            if k < flayed {
                w.spawn_flayed(at, std::f32::consts::PI, Mode::Fight)
            } else {
                _ = w.spawn_flea(at, std::f32::consts::PI, Mode::Fight)
            }
        }
        w
    }
    fn aware(w: &World) -> usize {
        w.pack.iter().filter(|f| f.mind.aware()).count() + w.fleas.iter().filter(|f| f.mind.aware()).count()
    }
    fn attackers(w: &World) -> usize {
        w.pack.iter().filter(|f| f.mind.mood == Mood::Hunt && !f.mad()).count()
            + w.fleas.iter().filter(|f| f.biting()).count()
    }

    #[test]
    fn testa_da_lontano_pascolano() {
        let mut w = herd(3, 5, -26.0);
        let from: Vec<Vec3> = w.pack.iter().map(|f| f.pos).collect();
        let mut path = 0.0;
        for _ in 0..30 * 60 {
            let was = w.pack[0].pos;
            w.step(&[idle()]);
            path += was.distance(w.pack[0].pos);
        }
        check(&w);
        println!("PASCOLO: {path:.1} m in 30 s, consapevoli {}", aware(&w));
        assert_eq!(aware(&w), 0);
        assert!(path > 4.0, "stanno impalati");
        assert!(w.pack.iter().zip(from).all(|(f, a)| f.pos.distance(a) < 14.0), "se ne vanno");
    }

    #[test]
    fn testa_chi_vede_chiama_e_si_puo_zittire() {
        for hush in [false, true] {
            // uno di guardia vicino, gli altri oltre la vista: possono saperlo solo dalla chiamata
            let mut w = herd(3, 4, -24.0);
            w.pack.iter_mut().for_each(|f| f.yaw = 0.0);
            w.spawn_flayed(vec3(0.0, 0.0, -4.0), std::f32::consts::PI, Mode::Fight);
            let t = wait(&mut w, 8.0, |w| w.pack.iter().any(|f| f.act == Do::Alarm));
            assert!(t < 5.0, "non lo nota: {t}");
            if hush {
                run(&mut w, CRY_FOR * 0.5);
                let k = w.pack.iter().position(|f| f.act == Do::Alarm).unwrap();
                w.pack.remove(k);
            }
            run(&mut w, 2.5);
            println!(
                "CHIAMATA dopo {t:.1} s, zittito {hush}: lo sanno in {} di {}",
                aware(&w),
                w.pack.len() + w.fleas.len()
            );
            assert!(if hush { aware(&w) == 0 } else { aware(&w) >= 6 });
        }
    }

    /// La richiesta di Marco: mai tutti addosso insieme, e nello stesso momento ognuno fa una cosa sua.
    /// Quante volte in un minuto feriscono chi gioca.
    fn siege(flayed: usize, fleas: usize, turn: bool) -> usize {
        let mut w = herd(flayed, fleas, -6.0);
        w.pack.iter_mut().for_each(|f| f.alarm());
        let (secs, mut most, mut sum, mut varied, mut hits) = (60, 0, 0, 0, 0);
        let (mut near, mut plans) = (0.0f32, BTreeMap::<String, usize>::new());
        for n in 0..secs * 60 {
            w.calm = 9.0;
            let mut inp = idle();
            let t = n as f32 * DT;
            if turn {
                (inp.yaw, inp.mv) = (0.5 * t, Vec2::new(0.0, if t % 8.0 < 4.0 { 1.0 } else { 0.0 }));
                inp.ray_d = Quat::from_rotation_y(inp.yaw) * Vec3::NEG_Z;
            }
            w.players[0].hp = 100.0;
            w.step(&[inp]);
            hits += (w.players[0].since_hurt == 0.0) as usize;
            if n % 30 != 0 || n < 300 {
                continue;
            }
            check(&w);
            let a = attackers(&w);
            (most, sum) = (most.max(a), sum + a);
            let mut kinds: Vec<String> = vec![];
            for (m, plan) in w
                .pack
                .iter()
                .map(|f| (f.mind.mood, f.mind.plan))
                .chain(w.fleas.iter().map(|f| (f.mind.mood, if f.biting() { Plan::Charge } else { f.mind.plan })))
            {
                let s = if m == Mood::Hunt { "Charge".into() } else { format!("{plan:?}") };
                *plans.entry(s.clone()).or_default() += 1;
                kinds.push(s);
            }
            kinds.sort();
            kinds.dedup();
            varied += (kinds.len() >= 2) as usize;
            let p = w.players[0].pos;
            let d = w.pack.iter().map(|f| f.pos).chain(w.fleas.iter().map(|f| f.pos)).map(|q| q.distance(p));
            near += d.sum::<f32>() / (flayed + fleas) as f32;
        }
        let looks = (secs * 2 - 10) as f32;
        println!(
            "ASSEDIO {flayed}+{fleas} gira {turn}: attaccano in media {:.1}, al massimo {most} (tetto {}), ferite {hits} al minuto, distanza {:.1}, momenti vari {:.0}% {plans:?}",
            sum as f32 / looks,
            mind::budget(flayed + fleas),
            near / looks,
            varied as f32 / looks * 100.0
        );
        // un impulsivo colpito può aggiungersi: qui nessuno spara
        assert!(most <= mind::budget(flayed + fleas), "{most}");
        // le pulci da sole non mordono: chiamano i portali e basta
        assert!(if flayed == 0 { hits == 0 } else { hits > if flayed + fleas > 1 { 3 } else { 0 } }, "ferite {hits}");
        if flayed + fleas > 3 {
            assert!(varied as f32 / looks > 0.7, "fanno tutti la stessa cosa");
        }
        hits
    }
    #[test]
    fn testa_assedio_folla() {
        siege(6, 24, false);
    }
    /// Centinaia: attaccano in tanti ma non tutti, e la massa sta dietro in file che si riempiono da sole.
    #[test]
    fn testa_strati_centinaia() {
        for (flayed, fleas) in [(20, 80), (40, 160)] {
            let mut w = herd(flayed, fleas, -16.0);
            w.rouse();
            let (mut most, mut hits, mut ms, mut worst) = (0, 0, 0.0f32, 0.0f32);
            for n in 0..20 * 60 {
                w.calm = 9.0;
                w.players[0].hp = 100.0;
                let t = std::time::Instant::now();
                w.step(&[idle()]);
                let t = t.elapsed().as_secs_f32() * 1000.0;
                (ms, worst) = (ms + t, worst.max(t));
                hits += (w.players[0].since_hurt == 0.0) as usize;
                if n > 300 {
                    most = most.max(attackers(&w));
                }
            }
            check(&w);
            let c = w.players[0].pos;
            let all = w.pack.iter().map(|f| (f.mind.layer, f.pos)).chain(w.fleas.iter().map(|f| (f.mind.layer, f.pos)));
            let mut far = [(0, 0.0f32); 4];
            for (l, p) in all {
                far[l as usize].0 += 1;
                far[l as usize].1 += p.distance(c);
            }
            let far = far.map(|(n, d)| (n, d / (n as f32).max(1.0)));
            println!(
                "STRATI {flayed}+{fleas}: al massimo {most} attaccano, tetto {}, ferite {} al minuto, file (quanti, a che distanza) {far:.1?}, passo {:.2} ms, peggiore {worst:.1}",
                mind::budget(flayed + fleas),
                hits * 3,
                ms / 1200.0
            );
            assert!(most <= mind::budget(flayed + fleas) + 2, "{most}");
            assert!(far[0].1 < far[1].1 && far[1].1 < far[2].1, "le file si mescolano: {far:?}");
        }
    }
    #[test]
    fn testa_assedio_uno() {
        // uno solo può essere timido: conta come si comportano in tanti, uno per volta
        let hits = (0..10).map(|_| siege(1, 0, false)).sum::<usize>() as f32 / 10.0;
        println!("PESO in media {hits:.1} ferite al minuto");
        assert!(hits > 5.0, "{hits}");
    }
    #[test]
    fn testa_assedio_scorticati() {
        siege(5, 0, false);
    }
    #[test]
    fn testa_assedio_scorticati_girando() {
        siege(5, 0, true);
    }
    #[test]
    fn testa_assedio_pulci() {
        siege(0, 9, true);
    }
    #[test]
    fn testa_assedio_misto() {
        siege(4, 8, true);
    }

    #[test]
    fn testa_i_danni_cambiano_le_scelte() {
        // stesse condizioni: chi è prudente e spaventato carica molto meno, un impulsivo furioso di più
        let mut w = herd(6, 0, -6.0);
        for f in &mut w.pack {
            f.mind = mind::Mind::awake();
            f.pool = 0.4;
        }
        run(&mut w, 0.1);
        for f in &w.pack {
            assert_eq!(f.mad(), mind::temper(f.id) > 0.45);
        }
        // chi è fuori di sé si butta per primo, ma non oltre i posti che ci sono
        let hot: Vec<bool> = w.pack.iter().filter(|f| f.mind.mood == Mood::Hunt).map(|f| f.mad()).collect();
        assert!(!hot.is_empty() && hot.iter().all(|m| *m) && hot.len() <= mind::budget(6), "{hot:?}");
    }

    #[test]
    fn testa_il_rigattiere_avverte_poi_scaglia() {
        let mut w = armoured();
        w.clear();
        w.flung.clear();
        w.hoard[0].mind = Default::default();
        let at = w.hoard[0].pos;
        w.players[0].pos = at + w.hoard[0].forward() * 15.0;
        let mut t = 0.0;
        while w.hoard[0].act != hoarder::Act::Warn && t < 8.0 {
            let h = &w.hoard[0];
            w.players[0].pos = h.pos + h.forward() * 15.0;
            run(&mut w, DT * 1.01);
            t += DT;
        }
        assert!(t < 6.0, "non avverte");
        assert_eq!(w.players[0].hp, 100.0);
        let n = w.hoard[0].load();
        let (mut threw, mut struck) = (0, 0);
        for _ in 0..25 * 60 {
            // sta fermo, e si riallontana solo quando gli arriva sotto e niente è in volo
            let h = w.hoard[0].pos;
            let d = w.players[0].pos - h;
            if d.length() < 9.0 && w.flung.is_empty() {
                w.players[0].pos = h + d.normalize() * 16.0;
            }
            w.players[0].hp = 100.0;
            let was = w.flung.len();
            w.step(&[idle()]);
            threw += (w.flung.len() > was) as usize;
            struck += (w.players[0].since_hurt < DT * 0.5) as usize;
        }
        println!(
            "RIGATT avverte dopo {t:.1} s, scaglia {threw} pezzi, da {n} a {}; a segno {struck}",
            w.hoard[0].load()
        );
        assert!(threw >= 2 && struck >= 1);
    }
}

/// Un nido vero, col giocatore nel mezzo dello sporco più largo, girato verso dove ce n'è di più.
fn filthy() -> (World, Input) {
    let mut w = nest(Kind::Ossuary);
    let at = w.nests[0].at;
    let spot = |r: f32, a: f32| at + vec3(a.sin() * r, 0.0, a.cos() * r);
    let ahead = |a: f32| bevy::math::Quat::from_rotation_y(a) * Vec3::NEG_Z;
    let row = |w: &World, p: Vec3, a: f32| {
        // la strada dev'essere libera
        let o = w.soil.on(p) + Vec3::Y * 0.6;
        let side = ahead(a).cross(Vec3::Y) * 0.8;
        let open = [-1.0, 0.0, 1.0].iter().all(|s| w.raycast(o + side * *s, ahead(a), 13.0).1 == Target::Nothing);
        if open { (1..16).map(|k| w.dirt(w.soil.on(p + ahead(a) * k as f32 * 0.6))).sum::<f32>() } else { 0.0 }
    };
    let tries = (0..900).map(|k| (spot((k % 45) as f32, k as f32 * 0.7), k as f32 * 1.3));
    let (p, a) = tries.max_by(|x, y| row(&w, x.0, x.1).total_cmp(&row(&w, y.0, y.1))).unwrap();
    let p = w.soil.on(p);
    let pl = &mut w.players[0];
    (pl.pos, pl.prev, pl.yaw) = (p, p, a);
    let inp = Input { arm: Arm::Scraper, yaw: a, ray_o: p + Vec3::Y * 1.62, ray_d: ahead(a), ..idle() };
    (w, inp)
}
fn calm(w: &mut World) {
    (w.fleas, w.pack, w.hoard) = (vec![], vec![], vec![]);
}

/// Tenuto il destro la lama si allarga e lascia pulito un quadrato, non una striscia; poi il rotolo parte da solo.
#[test]
fn spalata_pulisce_un_quadrato() {
    let (mut w, inp) = filthy();
    let from = w.players[0].pos;
    let push = Input { heavy: true, ..inp };
    let (mut most, mut peels, mut rolls, mut t) = (0.0f32, 0, 0, 0);
    while t < 200 && (t < 20 || w.players[0].kit.push.is_some()) {
        calm(&mut w);
        w.step(&[push]);
        most = most.max(w.players[0].kit.push.as_ref().map_or(0.0, |k| k.load));
        for e in w.ev.drain(..) {
            peels += matches!(e, Ev::Peel { .. }) as u32;
            rolls += matches!(e, Ev::Hurl { .. }) as u32;
        }
        t += 1;
    }
    let p = w.players[0].pos;
    let d = (p - from).normalize();
    let long = p.distance(from) + plow::BLADE_AT;
    println!("SPALATA: {:.2} s, {long:.1} m per {:.1}, rotolo {most:.2}, {peels} raschi", t as f32 * DT, plow::WIDE * 2.0);
    assert!((1.0..1.7).contains(&(t as f32 * DT)) && (6.5..10.0).contains(&long));
    assert!(most > 0.1 && peels > 4 && rolls == 1);
    for k in 2..8 {
        for s in [-3.6, -1.8, 0.0, 1.8, 3.6] {
            let q = from + d * long * (k as f32 / 8.0) + d.cross(Vec3::Y) * s;
            assert_eq!(w.dirt(w.soil.on(q)), 0.0, "sporco a {k} {s}");
        }
    }
    // tenendo premuto non riparte da sola
    steps(&mut w, push, 60);
    assert!(w.players[0].kit.push.is_none() && w.players[0].kit.slam.is_none());
    // due di fila col fiato pieno, poi manca
    assert!((0.45..0.60).contains(&w.players[0].kit.breath) || w.players[0].kit.breath > 0.6);
}

/// Un clic solo schianta la lama davanti: chi c'è sotto muore, e una gola cede in due o tre colpi.
#[test]
fn schianto_apre_le_gole() {
    let (mut w, inp) = armed(Arm::Scraper);
    let p = w.players[0].pos;
    for k in 0..5 {
        w.spawn_flea(p + vec3(k as f32 * 0.6 - 1.2, 0.0, -2.4), 0.0, Mode::Dummy);
    }
    w.spawn_flayed(p + vec3(0.0, 0.0, -2.6), PI, Mode::Dummy);
    let pool = w.pack[0].pool;
    let inp = look(inp, p + vec3(0.0, 1.0, -9.0));
    let slam = |w: &mut World, inp: Input| {
        steps(w, Input { heavy: true, ..inp }, 4);
        steps(w, inp, 50);
    };
    slam(&mut w, inp);
    let left = w.pack.first().map_or(0.0, |f| f.pool);
    println!("SCHIANTO: pulci {}, scorticato da {pool:.2} a {left:.2}", w.fleas.iter().filter(|f| f.alive).count());
    assert!(w.fleas.iter().all(|f| !f.alive) && left < pool * 0.6 && w.players[0].kit.push.is_none());

    // davanti a ogni gola di un nido
    let (mut w, inp) = filthy();
    let mut need = vec![];
    for k in 0..w.nests[0].throats.len() {
        let (at, dir) = (w.nests[0].throats[k].at, w.nests[0].throats[k].out);
        let mut n = 0;
        while w.nests[0].throats[k].alive && n < 9 {
            calm(&mut w);
            let stand = w.soil.on(at + dir.with_y(0.0).normalize_or(Vec3::Z) * 2.3);
            (w.players[0].pos, w.players[0].vel, w.players[0].kit.breath) = (stand, Vec3::ZERO, 1.0);
            let o = stand + Vec3::Y * 1.62;
            slam(&mut w, look(Input { ray_o: o, ..inp }, at.with_y(o.y)));
            steps(&mut w, inp, 60);
            n += 1;
        }
        need.push(n);
    }
    println!("SCHIANTO: colpi per gola {need:?}");
    assert!(need.iter().all(|n| (1..=4).contains(n)));
}

#[test]
fn spinta_il_rotolo_pieno_travolge_uno_scorticato() {
    for (load, dead) in [(0.15, false), (1.0, true)] {
        let (mut w, inp) = armed(Arm::Scraper);
        let p = w.players[0].pos;
        w.spawn_flayed(p + vec3(0.0, 0.0, -5.0), PI, Mode::Dummy);
        let inp = look(inp, p + vec3(0.0, 1.0, -5.0));
        steps(&mut w, Input { heavy: true, ..inp }, 14);
        w.players[0].pos = p;
        w.players[0].kit.push.as_mut().expect("col destro si spala").load = load;
        // un salto indietro la tronca, e il rotolo parte
        steps(&mut w, Input { heavy: true, mv: Vec2::NEG_Y, ..inp }, 14);
        let pool = w.pack[0].pool;
        steps(&mut w, inp, 90);
        let left = w.pack.first().map_or(0.0, |f| f.pool);
        println!("ROTOLO {load}: riserva dello scorticato da {pool:.2} a {left:.2}");
        assert!(left < pool && (dead || left > 0.0));
    }
}

/// Un colpo solo, che si ripete finché si vuole e si lascia a metà quando si vuole.
#[test]
fn raschiatoio_si_ripete_e_si_interrompe() {
    let (mut w, inp) = armed(Arm::Scraper);
    let from = w.players[0].pos;
    let hit = Input { fire: true, ..inp };
    let blows = |w: &mut World, inp: Input, n: usize| {
        let mut seen = 0;
        for _ in 0..n {
            let was = w.players[0].since_shot;
            w.step(&[inp]);
            seen += (w.players[0].since_shot < was) as usize;
        }
        seen
    };
    let n = blows(&mut w, hit, 600);
    println!("LAMA: {n} colpi in dieci secondi, spostato di {:.2} m", w.players[0].pos.distance(from));
    // un colpo ogni mezzo secondo: ha un peso (Marco, 30/12: erano troppo veloci)
    assert!((17..21).contains(&n) && w.players[0].pos.distance(from) < 0.1);
    // lasciato il tasto non ne parte un altro
    assert_eq!(blows(&mut w, inp, 60), 0);
    assert!(w.players[0].kit.swing.is_none());
    // un clic, un colpo
    assert_eq!(blows(&mut w, hit, 1) + blows(&mut w, inp, 60), 1);
    // lo scatto e la carica lo troncano, anche prima che abbia tagliato
    for cut in [Input { dash: true, ..inp }, Input { heavy: true, ..inp }] {
        steps(&mut w, hit, 3);
        assert!(w.players[0].kit.swing.is_some());
        steps(&mut w, cut, 1);
        assert!(w.players[0].kit.swing.is_none());
        steps(&mut w, inp, 240);
    }
    // e un colpo tronca la spalata
    steps(&mut w, Input { heavy: true, ..inp }, 20);
    assert!(w.players[0].kit.push.is_some());
    steps(&mut w, Input { heavy: true, ..hit }, 2);
    assert!(w.players[0].kit.push.is_none() && w.players[0].kit.swing.is_some());
}

/// La spalata alza tutti da terra e li butta oltre il pulito.
#[test]
fn spalata_scaglia_in_alto_e_avanti() {
    let (mut w, inp) = armed(Arm::Scraper);
    let p = w.players[0].pos;
    for k in 0..36 {
        let at = p + vec3((k % 6) as f32 * 1.2 - 3.0, 0.0, -2.5 - (k / 6) as f32 * 1.1);
        if k % 4 == 1 { w.spawn_flayed(at, 0.0, Mode::Dummy) } else { _ = w.spawn_flea(at, 0.0, Mode::Dummy) }
    }
    w.spawn_hoarder(p + vec3(0.0, 0.0, -6.0), 0.0, Mode::Dummy);
    let was = w.hoard[0].pos;
    let inp = look(inp, p + vec3(0.0, 1.0, -40.0));
    let mut top = 0.0f32;
    for t in 0..190 {
        w.step(&[Input { heavy: t < 90, ..inp }]);
        top = w.pack.iter().map(|f| f.center().y).chain(w.fleas.iter().map(|f| f.center().y)).fold(top, f32::max);
    }
    let me = w.players[0].pos;
    let edge = p.z - me.distance(p) - plow::BLADE_AT;
    let all: Vec<Vec3> = w.pack.iter().map(|f| f.center()).chain(w.fleas.iter().map(|f| f.center())).collect();
    let inside = all.iter().filter(|c| c.z > edge && (c.x - p.x).abs() < plow::WIDE).count();
    println!("SPALATA: avanti {:.1} m, fino a {top:.1} m da terra, dentro {inside} su {}, Rigattiere spostato {:.1}", me.distance(p), all.len(), w.hoard[0].pos.distance(was));
    assert!(top > 2.2 && inside * 6 <= all.len() && all.len() > 25);
    assert!((0.5..6.0).contains(&w.hoard[0].pos.distance(was)));
}

/// Dentro una folla che attacca non si pianta.
#[test]
fn spalata_regge_nella_folla_vera() {
    let mut poor = 0;
    for seed in 0..4 {
        let (mut w, inp) = armed(Arm::Scraper);
        for i in 0..200 {
            let a = i as f32 * 2.4 + seed as f32;
            let at = vec3(a.cos(), 0.0, a.sin()) * 1.4 * (i as f32).sqrt() + vec3(0.0, 0.0, -16.0);
            if i < 40 { w.spawn_flayed(at, PI, Mode::Fight) } else { _ = w.spawn_flea(at, PI, Mode::Fight) }
        }
        w.rouse();
        for _ in 0..200 {
            w.step(&[inp]);
            w.players[0].hp = 100.0;
        }
        let p = w.players[0].pos;
        let o = p + Vec3::Y * 1.62;
        for _ in 0..90 {
            w.step(&[Input { heavy: true, ..look(Input { ray_o: o, ..inp }, o - Vec3::Z * 30.0) }]);
            w.players[0].hp = 100.0;
        }
        let far = p.z - w.players[0].pos.z;
        println!("SPALATA nella folla {seed}: avanti {far:.1} m");
        poor += (far < 4.5) as usize;
    }
    assert_eq!(poor, 0);
}

/// Corsa, scatto e carica pescano dallo stesso fiato.
#[test]
fn fiato_finisce_e_torna() {
    let (mut w, inp) = armed(Arm::Boiler);
    let run = Input { sprint: true, mv: Vec2::Y, ..inp };
    let mut t = 0;
    while !w.players[0].kit.spent && t < 3000 {
        w.players[0].pos = Vec3::new(0.0, 0.0, 6.0);
        w.step(&[run]);
        t += 1;
    }
    let long = t as f32 * DT;
    steps(&mut w, run, 60);
    let slow = w.players[0].vel.length();
    t = 0;
    while w.players[0].kit.breath < 1.0 && t < 3000 {
        w.step(&[inp]);
        t += 1;
    }
    let back = t as f32 * DT;
    let mut n = 0;
    for _ in 0..60 * 3 {
        let was = w.players[0].kit.since_wing;
        w.step(&[Input { dash: true, mv: Vec2::X, ..inp }]);
        n += (w.players[0].kit.since_wing < was) as usize;
    }
    println!("FIATO: corsa {long:.1} s, poi a {slow:.1} m/s; torna in {back:.1} s; {n} scatti di fila");
    assert!((9.0..13.0).contains(&long) && slow < WALK * 1.2 && back < 7.0 && n == 4);
}

/// Dopo qualunque pulizia non restano isolotti di sporco grandi come un piatto.
#[test]
fn sporco_senza_rimasugli() {
    let (mut w, inp) = filthy();
    let at = w.players[0].pos;
    let mut out = Out::default();
    for k in 0..40 {
        let a = k as f32 * 2.4;
        let p = w.soil.on(at + vec3(a.sin(), 0.0, a.cos()) * (k as f32 * 0.22));
        w.scour(p, 0.7, inp.ray_d, 1.0, |_| 2.0, &mut out);
    }
    let least = w.nests[0].filth.isles().into_iter().min().unwrap_or(0);
    println!("SPORCO: isolotto più piccolo {least} caselle");
    assert!(least as f32 * nest::CELL * nest::CELL > 1.4);
}

/// Trenta nemici in un nido grande, con chi gioca in mezzo: quanto costa un passo. `cargo test --release trenta -- --ignored --nocapture`
#[test]
#[ignore]
fn misura_trenta_nemici() {
    for many in [0usize, 10, 30, 60] {
        let mut w = nest(Kind::Womb);
        let p = w.nests[0].plan.rooms[4].at;
        w.players[0].pos = w.soil.on(vec3(p.x, 0.0, p.y));
        let mut all = vec![];
        let mut most = 0;
        for k in 0..1200 {
            w.players[0].hp = 100.0;
            // chi muore viene rimpiazzato, così il numero resta quello
            while w.pack.len() + w.fleas.len() + w.hoard.len() < many {
                let n = w.pack.len() + w.fleas.len() + w.hoard.len();
                let a = (n * 7 + k) as f32 * 0.61;
                let at = w.soil.on(w.players[0].pos + vec3(a.cos(), 0.0, a.sin()) * (6.0 + (n % 5) as f32));
                match n % 15 {
                    0 => w.spawn_hoarder(at, 0.0, Mode::Fight),
                    1..=4 => w.spawn_flayed(at, 0.0, Mode::Fight),
                    _ => _ = w.spawn_flea(at, 0.0, Mode::Fight),
                }
            }
            let mut i = idle();
            (i.fire, i.yaw) = (k % 60 < 30, k as f32 * 0.01);
            let t = std::time::Instant::now();
            w.step(&[i]);
            all.push(t.elapsed().as_secs_f32() * 1e3);
            // al ritmo vero del gioco: crolli e strade si calcolano intanto altrove, e andando più in fretta li si aspetta
            std::thread::sleep(std::time::Duration::from_secs_f32(DT).saturating_sub(t.elapsed()));
            w.ev.clear();
            most = most.max(w.pack.len() + w.fleas.len() + w.hoard.len());
        }
        let mean = all.iter().sum::<f32>() / all.len() as f32;
        let mut worst: Vec<_> = all.iter().copied().enumerate().collect();
        worst.sort_by(|a, b| b.1.total_cmp(&a.1));
        println!("PEGGIORI passo e ms: {:.1?}", &worst[..4]);
        all.sort_by(f32::total_cmp);
        println!(
            "FOLLA {many}: medio {mean:.2} ms, 95% sotto {:.2}, 99% sotto {:.2}, peggiore {:.1}, fino a {most} nemici, {} pezzi, {} strutture",
            all[1140],
            all[1188],
            all[1199],
            w.chunks.len(),
            w.props.len()
        );
    }
}
// ------------------------------------------------------------------ folle da 20 e 30 nemici

/// Quanto pesano e come vanno gli scontri con gruppi molto grandi.
mod folla {
    use super::*;
    use bevy::math::Quat;

    /// Pulci, scorticati e rigattieri sparsi attorno a un punto davanti a chi gioca, che non sanno ancora niente.
    fn horde(flayed: usize, fleas: usize, seed: u64) -> World {
        let mut w = World::new(1);
        w.rng = Rng::new(seed);
        w.clear();
        w.pack.clear();
        w.fleas.clear();
        w.players[0].pos = vec3(0.0, 0.0, 8.0);
        for k in 0..flayed + fleas {
            let a = k as f32 * 2.4;
            let at = vec3(a.cos(), 0.0, a.sin()) * 1.3 * (k as f32).sqrt() + vec3(0.0, 0.0, -14.0);
            if k < flayed {
                w.spawn_flayed(at, std::f32::consts::PI, Mode::Fight)
            } else {
                _ = w.spawn_flea(at, std::f32::consts::PI, Mode::Fight)
            }
        }
        w
    }

    /// Chi gioca, ma non perfetto: ci mette un attimo a cambiare bersaglio, mira a dove il nemico era poco fa,
    /// trema, arretra girando, ricarica a vuoto e usa la lama su chi gli è addosso.
    struct Hand {
        on: Option<(bool, u32)>,
        wait: f32,
        trail: std::collections::VecDeque<Vec3>,
        /// Riflessi, in secondi, e quanto trema.
        slow: f32,
        shake: f32,
    }
    impl Hand {
        fn new(good: bool) -> Hand {
            let (slow, shake) = if good { (0.30, 1.0) } else { (0.45, 1.8) };
            Hand { on: None, wait: 0.0, trail: Default::default(), slow, shake }
        }
        fn play(&mut self, w: &World, t: f32) -> Input {
            let p = &w.players[0];
            let eye = p.pos + Vec3::Y * 1.62;
            let find = |(big, id): (bool, u32)| {
                if big {
                    w.pack.iter().find(|f| f.id == id).map(|f| f.center())
                } else {
                    w.fleas.iter().find(|f| f.id == id).map(|f| f.center())
                }
            };
            let foes = w
                .pack
                .iter()
                .map(|f| (true, f.id, f.center()))
                .chain(w.fleas.iter().map(|f| (false, f.id, f.center())));
            // oltre la foschia non vede nemmeno lui
            let foes = foes.filter(|n| n.2.distance(eye) < 36.0);
            let near = foes.min_by(|a, b| a.2.distance(eye).total_cmp(&b.2.distance(eye)));
            let close = near.filter(|n| n.2.distance(eye) < 2.6);
            if self.on.and_then(find).is_none()
                || close.is_some_and(|c| self.on != Some((c.0, c.1))) && self.wait < -0.5
            {
                self.on = near.map(|n| (n.0, n.1));
                self.wait = self.slow;
                self.trail.clear();
            }
            self.wait -= DT;
            let Some(at) = self.on.and_then(find) else { return idle() };
            self.trail.push_back(at);
            if self.trail.len() > 7 {
                self.trail.pop_front();
            }
            let d = (self.trail[0] - eye).normalize();
            // la mano sbaglia ogni volta un po' diverso: a segno va circa un colpo su due o su tre, come a una persona
            let dice = |k: u32| {
                super::super::voxel::hash3(bevy::math::IVec3::new((t / 0.11) as i32, k as i32, 5), 9) * 2.0 - 1.0
            };
            let shake = Quat::from_rotation_y(0.034 * self.shake * dice(1))
                * Quat::from_rotation_x(0.022 * self.shake * dice(2));
            let d = shake * d;
            let blade = close.is_some() && (p.kit.tank < 8 || p.kit.reload > 0.0);
            let fire = self.wait < 0.0;
            // arretra e gira, senza uscire dal campo
            let home = p.pos.length() > 30.0;
            Input {
                arm: if blade { Arm::Scraper } else { Arm::Boiler },
                fire,
                ray_o: eye,
                ray_d: d,
                yaw: (-d.x).atan2(-d.z),
                pitch: d.y.asin(),
                mv: Vec2::new(0.8 * (t * 0.35).sin().signum(), if home { 1.0 } else { -0.6 }),
                dash: close.is_some() && p.kit.breath >= arms::WING,
                ..Default::default()
            }
        }
    }

    fn fight(flayed: usize, fleas: usize, seed: u64, good: bool) {
        battle(horde(flayed, fleas, seed), "SCONTRO", seed, good, 1);
    }
    /// Fino all'ultimo nemico. `limit`: quante volte chi gioca può cadere prima che sia troppo.
    fn battle(mut w: World, name: &str, seed: u64, good: bool, limit: usize) {
        let (flayed, fleas) = (w.pack.len(), w.fleas.len());
        w.pack.iter_mut().for_each(|f| f.alarm());
        let mut hand = Hand::new(good);
        let (mut lost, mut low, mut t, mut hot, mut worst) = (0.0, 100.0f32, 0.0f32, 0, 0.0f32);
        let (mut deaths, mut spare, mut most) = (0, 0u32, 0);
        let mut near = 0.0;
        while w.pack.len() + w.fleas.len() > 0 && t < 150.0 {
            w.calm = 9.0;
            let inp = hand.play(&w, t);
            let (hp, tank) = (w.players[0].hp, w.players[0].kit.tank);
            let clock = std::time::Instant::now();
            w.step(&[inp]);
            worst = worst.max(clock.elapsed().as_secs_f32() * 1000.0);
            let p = &mut w.players[0];
            spare += tank.saturating_sub(p.kit.tank);
            lost += (hp - p.hp).max(0.0);
            low = low.min(p.hp);
            if p.hp <= 1.5 {
                deaths += 1;
                p.hp = 100.0;
            }
            let a = w.pack.iter().filter(|f| f.mind.mood == super::super::mind::Mood::Hunt).count()
                + w.fleas.iter().filter(|f| f.biting()).count();
            (hot, most) = (hot + a, most.max(a));
            let c = w.players[0].pos;
            near += (w.pack.iter().map(|f| f.pos).chain(w.fleas.iter().map(|f| f.pos)))
                .filter(|q| q.distance(c) < 9.0)
                .count() as f32;
            t += DT;
            if std::env::var("TRACCIA").is_ok() && (t / DT) as u32 % 120 == 0 {
                let d = |v: Vec<Vec3>| {
                    let mut d: Vec<f32> = v.iter().map(|q| q.distance(c)).collect();
                    d.sort_by(f32::total_cmp);
                    d.iter().map(|x| format!("{x:.0}")).collect::<Vec<_>>().join(" ")
                };
                let mut m = std::collections::BTreeMap::<String, usize>::new();
                for x in w.pack.iter().map(|f| &f.mind).chain(w.fleas.iter().map(|f| &f.mind)) {
                    *m.entry(format!("{:?}/{:?}", x.mood, x.plan)).or_default() += 1;
                }
                println!(
                    "  {t:.0}s scorticati [{}] pulci [{}] {m:?}",
                    d(w.pack.iter().map(|f| f.pos).collect()),
                    d(w.fleas.iter().map(|f| f.pos).collect())
                );
            }
        }
        let n = t / DT;
        println!(
            "{name} {flayed}+{fleas} bravo {good} seme {seed}: {t:.0} s, restano {}, danno {lost:.0}, morti {deaths}, vita minima {low:.0}, colpi {spare}, attaccano {:.1} (max {most}), entro 9 m {:.1}, passo peggiore {worst:.1} ms",
            w.pack.len() + w.fleas.len(),
            hot as f32 / n,
            near / n
        );
        check(&w);
        assert!(w.pack.is_empty() && w.fleas.is_empty(), "non si finiscono mai");
        assert!(deaths <= limit, "troppo duro");
    }
    /// Quanto preme la folla su una persona normale: si accorge tardi di chi ha addosso, scatta solo a volte, non cade mai.
    #[derive(Default, Debug, Clone, Copy)]
    pub struct Strain {
        /// Al minuto: vita persa, colpi presi.
        pub lost: f32,
        pub hits: f32,
        /// Parte dei colpi arrivati a meno di 0,7 s dal precedente, e da fuori dallo sguardo.
        pub piled: f32,
        pub blind: f32,
        /// Media di chi attacca, il massimo, e quanti stanno entro 4 m.
        pub hunt: f32,
        pub most: f32,
        pub near: f32,
        /// Uccisi al minuto.
        pub kills: f32,
        /// Parte del tempo in cui nessuno sta attaccando da vicino.
        pub lull: f32,
    }
    /// `siege`: gruppi che arrivano come all'attesa del montacarichi; se no il gruppo si rinnova quando è quasi finito.
    fn strain(flayed: usize, fleas: usize, siege: bool, seed: u64) -> Strain {
        let mut w = horde(if siege { 0 } else { flayed }, if siege { 0 } else { fleas }, seed);
        w.pack.iter_mut().for_each(|f| f.alarm());
        let (mut hand, mut dice) = (Hand { slow: 0.8, shake: 3.4, ..Hand::new(false) }, Rng::new(seed + 90));
        let (mut s, mut last, mut late, mut wait) = (Strain::default(), 9.0f32, 0.0f32, 0.0f32);
        let secs = 90;
        for n in 0..secs * 60 {
            w.calm = 9.0;
            let alive = w.pack.len() + w.fleas.len();
            let due = if siege {
                n % (super::super::shift::SIEGE.1 * 60.0) as i32 == 0 && alive < super::super::shift::SIEGE.0
            } else {
                wait -= DT;
                w.pack.len() <= flayed / 4 && wait < 0.0
            };
            if due && n > 0 || due && siege {
                wait = 12.0;
                let a = dice.f() * 6.28;
                let at = w.players[0].pos + vec3(a.cos(), 0.0, a.sin()) * 42.0;
                w.gather_at(at, flayed, fleas, super::super::mind::Mind::awake());
            }
            let mut inp = hand.play(&w, n as f32 * DT);
            // la persona ci mette quattro decimi a capire che ne ha uno addosso, e poi non sempre scatta
            let me = w.players[0].pos;
            let by = w.pack.iter().any(|f| f.pos.distance(me) < 2.6);
            late = if by { late + DT } else { 0.0 };
            inp.dash = late > 0.4 && dice.f() < 0.025;
            let hp = w.players[0].hp;
            w.step(&[inp]);
            let p = &mut w.players[0];
            last += DT;
            if p.hp < hp - 0.5 {
                s.lost += hp - p.hp;
                s.hits += 1.0;
                s.piled += (last < 0.7) as i32 as f32;
                let face = vec3(-p.yaw.sin(), 0.0, -p.yaw.cos());
                s.blind += (face.dot(p.bite) < 0.3) as i32 as f32;
                last = 0.0;
            }
            (p.hp, p.hurt.part) = (100.0, [0.0; 4]);
            (p.limp, p.steady) = (None, 0.0);
            let c = p.pos;
            let hot: Vec<f32> = w.pack.iter().filter(|f| f.mind.mood == super::super::mind::Mood::Hunt).map(|f| f.pos.distance(c)).collect();
            s.hunt += hot.len() as f32;
            s.most = s.most.max(hot.len() as f32);
            s.lull += hot.iter().all(|d| *d > 6.0) as i32 as f32;
            s.near += w.pack.iter().filter(|f| f.pos.distance(c) < 4.0).count() as f32;
        }
        let (steps, min) = (secs as f32 * 60.0, secs as f32 / 60.0);
        (s.piled, s.blind) = (s.piled / s.hits.max(1.0), s.blind / s.hits.max(1.0));
        (s.hunt, s.near, s.lull) = (s.hunt / steps, s.near / steps, s.lull / steps);
        (s.lost, s.hits, s.kills) = (s.lost / min, s.hits / min, (w.kills + w.squashed) as f32 / min);
        s
    }
    /// Media di sei semi.
    fn strained(name: &str, flayed: usize, fleas: usize, siege: bool) -> Strain {
        let all = side(|k| strain(flayed, fleas, siege, k));
        let of = |g: fn(&Strain) -> f32| all.iter().map(g).sum::<f32>() / all.len() as f32;
        let s = Strain {
            lost: of(|s| s.lost),
            hits: of(|s| s.hits),
            piled: of(|s| s.piled),
            blind: of(|s| s.blind),
            hunt: of(|s| s.hunt),
            most: of(|s| s.most),
            near: of(|s| s.near),
            kills: of(|s| s.kills),
            lull: of(|s| s.lull),
        };
        println!(
            "PRESSIONE {name}: danno {:.0}/min, colpi {:.1}/min (ammucchiati {:.0}%, alle spalle {:.0}%), attaccano {:.1} (max {:.0}), entro 4 m {:.1}, uccisi {:.0}/min, tregua {:.0}%",
            s.lost, s.hits, s.piled * 100.0, s.blind * 100.0, s.hunt, s.most, s.near, s.kills, s.lull * 100.0
        );
        s
    }
    #[test]
    fn folla_pressione_piccola() {
        strained("pattuglia 5+7", 5, 7, false);
    }
    #[test]
    fn folla_pressione_media() {
        strained("pattuglia 10+9", 10, 9, false);
    }
    #[test]
    fn folla_pressione_grande() {
        strained("pattuglia 15+13", 15, 13, false);
    }
    #[test]
    fn folla_pressione_assedio() {
        let (a, b) = super::super::shift::SQUAD;
        strained("assedio", a, b, true);
    }
    /// Un minuto come l'attesa del montacarichi: ondate da ogni parte, che sanno già dove andare.
    fn waves(seed: u64, good: bool) -> (f32, usize) {
        let mut w = horde(0, 0, seed);
        let mut late = 0.0f32;
        let (mut hand, mut dice) = (Hand::new(good), Rng::new(seed + 40));
        let (mut lost, mut deaths, mut most, mut shots, mut sum) = (0.0, 0, 0, 0, 0);
        for n in 0..60 * 60 {
            w.calm = 9.0;
            let alive = w.pack.len() + w.fleas.len();
            (most, sum) = (most.max(alive), sum + alive);
            if n % (super::super::shift::SIEGE.1 * 60.0) as i32 == 0 && alive < super::super::shift::SIEGE.0 {
                let a = dice.f() * 6.28;
                let at = w.players[0].pos + vec3(a.cos(), 0.0, a.sin()) * 42.0;
                let many = super::super::shift::SQUAD;
                w.gather_at(at, many.0, many.1, super::super::mind::Mind::awake());
            }
            // riflessi da persona: lo scatto nuovo, dato nell'istante giusto ogni volta, rende quasi intoccabili
            let mut inp = hand.play(&w, n as f32 * DT);
            let me = w.players[0].pos;
            late = if w.pack.iter().any(|f| f.pos.distance(me) < 2.6) { late + DT } else { 0.0 };
            inp.dash = late > if good { 0.25 } else { 0.4 } && dice.f() < if good { 0.05 } else { 0.025 };
            let (hp, tank) = (w.players[0].hp, w.players[0].kit.tank);
            w.step(&[inp]);
            let p = &mut w.players[0];
            (lost, shots) = (lost + (hp - p.hp).max(0.0), shots + tank.saturating_sub(p.kit.tank));
            if p.hp <= 1.5 {
                (deaths, p.hp) = (deaths + 1, 100.0);
            }
        }
        println!(
            "ONDATE bravo {good} seme {seed}: danno {lost:.0}, morti {deaths}, vivi in media {:.0}, al massimo {most}, uccisi {}, colpi {shots}",
            sum as f32 / 3600.0,
            w.kills + w.squashed
        );
        check(&w);
        (lost, deaths)
    }
    /// Sei prove insieme, una per seme.
    fn side<T: Send>(f: impl Fn(u64) -> T + Sync) -> Vec<T> {
        std::thread::scope(|s| {
            let f = &f;
            let all: Vec<_> = (1..7).map(|k| s.spawn(move || f(k))).collect();
            all.into_iter().map(|j| j.join().unwrap()).collect()
        })
    }
    /// Le pattuglie più grosse della mappa.
    #[test]
    fn folla_scontro_70() {
        side(|s| fight(14, 56, s / 2 + 1, s % 2 == 0));
    }
    /// Una pattuglia davanti e l'orda di un otre alle spalle.
    #[test]
    fn folla_due_lati() {
        side(|s| {
            let mut w = horde(14, 56, s);
            for i in 0..super::super::otre::HORDE.0 + super::super::otre::HORDE.1 {
                let at = w.berth(vec3(6.0, 0.0, 44.0), i);
                if i < super::super::otre::HORDE.0 {
                    w.spawn_flayed(at, 0.0, Mode::Fight);
                    w.pack.last_mut().unwrap().mind = super::super::mind::Mind::sent();
                } else {
                    let k = w.spawn_flea(at, 0.0, Mode::Fight);
                    w.fleas[k].mind = super::super::mind::Mind::sent();
                }
            }
            battle(w, "DUE LATI", s, s % 2 == 0, 3);
        });
    }
    /// L'orda che esce dal nido: il grosso davanti, due ali che aggirano.
    #[test]
    fn folla_orda_avvisata() {
        side(|s| {
            let mut w = horde(0, 0, s);
            let (big, small) = super::super::otre::HORDE;
            let all = big + small;
            for i in 0..all {
                let at = w.berth(vec3(0.0, 0.0, -55.0), i);
                let mind = super::super::otre::part(i, Vec3::Z, 20.0);
                if i * big / all != (i + 1) * big / all {
                    w.spawn_flayed(at, 0.0, Mode::Fight);
                    w.pack.last_mut().unwrap().mind = mind;
                } else {
                    let k = w.spawn_flea(at, 0.0, Mode::Fight);
                    w.fleas[k].mind = mind;
                }
            }
            w.close = 20.0;
            battle(w, "ORDA", s, s % 2 == 0, 4);
        });
    }
    /// La stessa orda, ma chiamata davvero, su una mappa con nidi, buche e pendii.
    #[test]
    fn folla_orda_vera() {
        let spots: Vec<(usize, f32)> = (0..3).flat_map(|k| [0.6, 2.7].map(|a| (k, a))).collect();
        let side = std::thread::available_parallelism().map_or(2, |n| n.get()).min(3);
        let mut all = vec![];
        for few in spots.chunks(side) {
            all.extend(std::thread::scope(|s| {
                let mut jobs = vec![];
                for &(k, a) in few {
                    jobs.push(s.spawn(move || real(k, a)));
                }
                jobs.into_iter().map(|j| j.join().unwrap()).collect::<Vec<f32>>()
            }));
        }
        // chi gioca nella prova sta fermo e spara bene: a volte li ferma tutti, ma non può essere la regola
        let mean = all.iter().sum::<f32>() / all.len() as f32;
        assert!(mean > 40.0 && all.iter().filter(|l| **l > 30.0).count() >= 3, "l'orda non fa male: {all:?}");
    }
    /// Il nido `k` avvisato, con chi gioca a una quarantina di metri dal bordo, dalla parte `a`.
    fn real(k: usize, a: f32) -> f32 {
        let mut w = World::range(Mode::Dummy, 1);
        w.pack.clear();
        w.fleas.clear();
        w.hoard.clear();
        let hive = w.nests[k].at;
        // la prima direzione da `a` in poi che resta dentro la mappa e fuori dagli altri nidi
        let at = (0..24)
            .find_map(|i| {
                let d = vec3((a + i as f32 * 0.26).sin(), 0.0, (a + i as f32 * 0.26).cos());
                let p = (0..90).map(|r| hive + d * r as f32 * 2.0).find(|p| w.nests[k].inside(*p) < -44.0)?;
                let free = w.nests.iter().all(|n| n.inside(p) < -30.0) && p.abs().max_element() < ARENA - 25.0;
                free.then_some(p)
            })
            .expect("un posto");
        w.players[0].pos = w.soil.on(at);
        let mut out = Out::default();
        w.answer(hive, &mut out);
        let until = w.close;
        let (mut hand, mut lost, mut deaths, mut most, mut t) = (Hand::new(false), 0.0, 0, 0, 0.0f32);
        let mut line = vec![];
        while t < 90.0 && (t < 3.0 || w.pack.len() + w.fleas.len() > 0) {
            w.calm = 9.0;
            // fermo e senza scatti: il tiratore finto scatta sempre nell'istante giusto, e con quattro scatti a volte non si
            // faceva toccare mai. Qui conta se l'orda arriva e morde
            let inp = Input { mv: Vec2::ZERO, dash: false, ..hand.play(&w, t) };
            let hp = w.players[0].hp;
            w.step(&[inp]);
            t += DT;
            let p = &mut w.players[0];
            lost += (hp - p.hp).max(0.0);
            if p.hp <= 1.5 {
                (deaths, p.hp) = (deaths + 1, 100.0);
            }
            let c = p.pos;
            let far: Vec<f32> =
                w.pack.iter().map(|f| f.pos.distance(c)).chain(w.fleas.iter().map(|f| f.pos.distance(c))).collect();
            let near = |r: f32| far.iter().filter(|d| **d < r).count();
            most = most.max(near(15.0));
            if (t / DT) as u32 % 240 == 0 {
                line.push(format!("{t:.0}s {}/{}/{}/{}", near(15.0), near(30.0), near(50.0), far.len()));
            }
        }
        println!(
            "VERA nido {k} da {a}: si chiude a {until:.0} s, danno {lost:.0}, morti {deaths}, insieme entro 15 m {most}, restano {} | entro 15/30/50/vivi: {}",
            w.pack.len() + w.fleas.len(),
            line.join(" ")
        );
        // arrivano insieme e fanno male; nessuno, o quasi, resta incastrato all'uscita. Il gruppo del nido 2 da 0.6 varia da 12 a 17
        // per un niente che cambia altrove: la soglia sta sotto
        assert!(most >= 10, "nido {k} da {a}: insieme {most}, danno {lost:.0}");
        let c = w.players[0].pos;
        let stuck = w.pack.iter().map(|f| f.pos).chain(w.fleas.iter().map(|f| f.pos)).filter(|p| p.distance(c) > 30.0).count();
        assert!(stuck <= 2, "nido {k} da {a}: {stuck} incastrati");
        lost
    }
    #[test]
    fn folla_ondate() {
        // cinque giri da sei: da un caso all'altro cambia troppo per fidarsi di pochi
        let all: Vec<_> = (0..5).flat_map(|k| side(|s| waves(s + 6 * k, s % 2 == 0))).collect();
        let n = all.len() as f32;
        let (lost, deaths) = all.iter().fold((0.0, 0.0), |a, b| (a.0 + b.0 / n, a.1 + b.1 as f32 / n));
        println!("ONDATE media: danno {lost:.0}, morti {deaths:.2}");
        // il minuto più duro della partita: deve fare paura, ma si deve poter reggere anche senza miracoli
        // dopo la pressione più bassa chiesta da Marco (30/12) la media è 34-37, con un'incertezza di 5: il minimo sta due volte sotto
        assert!((25.0..300.0).contains(&lost) && deaths <= 1.35, "danno {lost}, morti {deaths}");
    }
    #[test]
    fn folla_scontro_12() {
        side(|s| fight(3, 9, s / 2 + 1, s % 2 == 0));
    }
    #[test]
    fn folla_scontro_20() {
        side(|s| fight(4, 16, s / 2 + 1, s % 2 == 0));
    }
    #[test]
    fn folla_scontro_30() {
        side(|s| fight(6, 24, s / 2 + 1, s % 2 == 0));
    }
    #[test]
    fn folla_peso() {
        for (a, b) in [(3, 9), (4, 16), (6, 24), (8, 32)] {
            let mut w = horde(a, b, 1);
            w.rouse();
            let (mut sum, mut worst) = (0.0f32, 0.0f32);
            for _ in 0..600 {
                w.calm = 9.0;
                w.players[0].hp = 100.0;
                let clock = std::time::Instant::now();
                w.step(&[idle()]);
                let ms = clock.elapsed().as_secs_f32() * 1000.0;
                (sum, worst) = (sum + ms, worst.max(ms));
            }
            println!("PESO {a}+{b}: passo medio {:.2} ms, peggiore {worst:.1}", sum / 600.0);
        }
    }
}

/// Gruppi grossi (20 e 30 insieme) contro un'arma sola: colpi, secondi e danni subiti.
/// Chi spara mira come una persona: ci mette un po' a cambiare bersaglio, la mano insegue in ritardo e trema.
#[test]
#[ignore]
fn misura_folla() {
    for arm in [Arm::Boiler, Arm::Punch, Arm::Scraper] {
        for (flayed, fleas) in [(6usize, 24usize), (20, 80), (40, 160)] {
            let (mut w, inp) = armed(arm);
            for i in 0..flayed + fleas {
                let a = i as f32 * 2.4;
                let at = vec3(a.cos(), 0.0, a.sin()) * 1.4 * (i as f32).sqrt() + vec3(0.0, 0.0, -22.0);
                if i < flayed { w.spawn_flayed(at, PI, Mode::Fight) } else { _ = w.spawn_flea(at, PI, Mode::Fight) }
            }
            w.rouse();
            let (mut shots, mut hurt, mut most, mut end) = (0, 0.0, 0.0f32, 0);
            let mut second = Vec::new();
            let mut gap = vec![];
            // dove si sta mirando, il bersaglio scelto e da quanto lo si insegue
            let (mut aim, mut mark, mut since) = (vec3(0.0, 1.0, -20.0), Vec3::ZERO, 0.0f32);
            for t in 0..60 * 120 {
                let p = w.players[0].pos;
                let all: Vec<Vec3> = w
                    .pack
                    .iter()
                    .filter(|f| f.alive)
                    .map(|f| f.center())
                    .chain(w.fleas.iter().map(|f| f.center()))
                    .collect();
                if all.is_empty() {
                    break;
                }
                end = t;
                // resta sul bersaglio finché c'è, poi passa al più vicino
                let kept = all.iter().copied().find(|a| a.distance(mark) < 0.45);
                let near = |a: &&Vec3, b: &&Vec3| a.distance(p).total_cmp(&b.distance(p));
                let new = *all.iter().min_by(near).unwrap();
                let swap = kept.is_none_or(|k| new.distance(p) < 3.0 && k.distance(p) > 5.0);
                (mark, since) = if swap { (new, 0.0) } else { (kept.unwrap(), since + DT) };
                let far = mark.distance(p);
                if since > 0.12 {
                    aim += (mark - aim) * 0.22
                }
                let s = t as f32 * DT;
                let shake =
                    vec3((s * 5.1).sin() + (s * 11.3).sin(), (s * 6.7).sin() * 0.6, (s * 4.3).cos()) * 0.011 * far;
                let on = (aim - mark).length() < 0.10 * far.max(4.0);
                let mv = match arm {
                    Arm::Scraper => {
                        if far > 2.0 {
                            Vec2::Y
                        } else {
                            Vec2::ZERO
                        }
                    }
                    _ => {
                        if far < 9.0 {
                            Vec2::new((s * 0.7).sin().signum() * 0.7, -0.7)
                        } else {
                            Vec2::ZERO
                        }
                    }
                };
                let fire = match arm {
                    Arm::Boiler => on,
                    Arm::Scraper => far < 3.0,
                    _ => on && t % 8 < 4,
                };
                let was = w.players[0].since_shot;
                w.step(&[Input { fire, mv, ..look(Input { ray_o: p + Vec3::Y * 1.62, ..inp }, aim + shake) }]);
                shots += (w.players[0].since_shot < was) as u32;
                w.ev.clear();
                if t % 30 == 0 && w.fleas.len() > 5 {
                    let c: Vec<Vec3> = w.fleas.iter().map(|f| f.center()).collect();
                    let near = |a: &Vec3| c.iter().filter(|b| *b != a).map(|b| b.distance(*a)).fold(99.0, f32::min);
                    gap.push(c.iter().map(near).sum::<f32>() / c.len() as f32);
                }
                let lost = 100.0 - w.players[0].hp;
                hurt += lost;
                second.push(lost);
                most = most.max(second.iter().rev().take(180).sum());
                w.players[0].hp = 100.0;
            }
            println!(
                "MUNIZIONI folla {arm:?} {flayed}+{fleas}: {} colpi, {:.1} a nemico, {:.0} s, restano {} e {}, danni {hurt:.0}, peggio in 3 s {most:.0}, tra una pulce e l'altra {:.1} m",
                shots,
                shots as f32 / (flayed + fleas - w.pack.len() - w.fleas.len()).max(1) as f32,
                end as f32 / 60.0,
                w.pack.len(),
                w.fleas.len(),
                gap.iter().sum::<f32>() / gap.len().max(1) as f32
            );
        }
    }
}

/// Circondati da scorticati, lo sfiato in rosso apre il cerchio; a freddo li spinge soltanto.
#[test]
fn caldaia_lo_sfiato_in_rosso_rompe_il_cerchio() {
    let left = |press: f32| {
        let (mut w, inp) = armed(Arm::Boiler);
        for k in 0..8 {
            let a = k as f32 * TAU / 8.0;
            w.spawn_flayed(vec3(a.sin(), 0.0, a.cos()) * 2.4, a, Mode::Dummy);
        }
        w.players[0].kit.press = press;
        w.players[0].kit.tank = 20;
        w.step(&[Input { reload: true, ..inp }]);
        steps(&mut w, inp, 30);
        w.pack.iter().filter(|f| f.alive).count()
    };
    let (cold, hot) = (left(0.4), left(1.0));
    println!("MUNIZIONI sfiato: di 8 scorticati attorno ne restano {cold} a freddo, {hot} in rosso");
    assert_eq!(cold, 8);
    assert!(hot <= 3, "ne restano {hot}");
}

// ------------------------------------------------------------------- La Mano

/// Chiama la Mano a 18 metri e la segue fino a quando se ne va.
fn mano(w: &mut World) -> (f32, Vec3) {
    let me = w.players[0].pos;
    assert!(w.call_hand(0, me + Vec3::NEG_Z * 18.0));
    assert!(!w.call_hand(0, me), "una alla volta");
    let at = w.hands[0].at;
    let (mut worst, mut n) = (0.0f32, 0);
    while !w.hands.is_empty() {
        let t = std::time::Instant::now();
        w.step(&[idle()]);
        worst = worst.max(t.elapsed().as_secs_f32() * 1000.0);
        n += 1;
        assert!(n < 600, "la Mano non se ne va più");
    }
    (worst, at)
}

#[test]
fn mano_lascia_un_impronta_da_cui_si_esce() {
    let mut w = world();
    w.clear();
    (w.pack, w.fleas) = (vec![], vec![]);
    let (_, at) = mano(&mut w);
    let deep = |w: &World, d: f32| w.soil.at(at + Vec3::X * d);
    println!("MANO: fondo {:.1}, a 6 m {:.1}, a 12 m {:.1}", deep(&w, 0.0), deep(&w, 6.0), deep(&w, 12.0));
    assert!(deep(&w, 0.0) < -1.3, "l'impronta resta");
    assert!(deep(&w, 12.0).abs() < 0.1, "fuori dal palmo la terra non si tocca");
    // la fisica vede la stessa terra
    let ray = rapier3d::prelude::Ray::new(at + Vec3::Y * 20.0, Vec3::NEG_Y);
    let floor = w.floor.iter().filter_map(|c| {
        let c = &w.phys.colliders[*c];
        c.shape().cast_ray(c.position(), &ray, 60.0, true)
    });
    let y = at.y + 20.0 - floor.fold(f32::MAX, f32::min);
    assert!((y - w.soil.at(at)).abs() < 0.05, "fisica {y}, terreno {}", w.soil.at(at));
    // chi ci scende dentro ne esce camminando
    (w.players[0].pos, w.players[0].prev) = (w.soil.on(at), w.soil.on(at));
    let out = look(idle(), at + vec3(60.0, 0.0, 0.0));
    steps(&mut w, Input { mv: Vec2::Y, ..out }, 300);
    assert!(w.players[0].pos.y > -0.3, "dall'impronta non si esce: {}", w.players[0].pos);
    check(&w);
}

#[test]
fn mano_schiaccia_solo_sotto_il_palmo() {
    let mut w = world();
    w.clear();
    (w.pack, w.fleas) = (vec![], vec![]);
    let from = w.players[0].pos;
    // tre sotto il palmo, due appena fuori, uno lontano
    for (x, z) in [(0.0, -18.0), (1.5, -17.0), (-1.5, -19.0), (10.0, -18.0), (-10.0, -18.0), (30.0, -18.0)] {
        w.spawn_flayed(from + vec3(x, 0.0, z), 0.0, Mode::Dummy);
    }
    // chi vola sopra il palmo non si salva
    w.spawn_otre(from + vec3(0.5, 0.0, -18.5), Mode::Dummy);
    let hp = w.players[0].hp;
    mano(&mut w);
    assert!(w.otri.is_empty(), "l'otre sotto il palmo scoppia");
    assert_eq!(w.pack.iter().filter(|f| f.pool > 0.0).count(), 3, "chi sta fuori viene solo sbalzato");
    assert_eq!(w.players[0].hp, hp, "a 18 metri chi la chiama non si fa niente");
    // chi ci corre sotto vola via ammaccato, ma non muore
    let at = w.players[0].pos;
    assert!(w.call_hand(0, at));
    steps(&mut w, idle(), 200);
    assert!(w.players[0].hp < hp && w.players[0].hp > 50.0, "{}", w.players[0].hp);
}

#[test]
fn mano_non_cade_addosso_a_chi_la_chiama() {
    let mut w = world();
    w.clear();
    w.players[0].halo.deck.put(2, Wonder::Hand);
    let me = w.players[0].pos;
    let hp = w.players[0].hp;
    beat(&mut w, 3, me + vec3(0.0, 0.0, -4.0));
    let far = (w.hands[0].at - me).with_y(0.0).length();
    assert!((14.0..16.5).contains(&far), "cade a {far} m");
    steps(&mut w, idle(), 260);
    assert_eq!(w.players[0].hp, hp);
}

/// La Mano parte dal lancio come gli altri: paga Grazia e ricarica, e finché ricarica non riparte.
#[test]
fn mano_parte_dal_lancio() {
    let mut w = world();
    w.clear();
    w.players[0].halo.deck.put(2, Wonder::Hand);
    let at = w.players[0].pos + vec3(0.0, 0.0, -25.0);
    beat(&mut w, 3, at);
    let card = Wonder::Hand.card();
    let h = &w.players[0].halo;
    assert!(w.hands.len() == 1 && h.wait[2] > card.wait - 1.0 && h.grace <= GRACE - card.cost + 1.0);
    steps(&mut w, idle(), 20);
    w.players[0].halo.grace = GRACE;
    beat(&mut w, 3, at);
    assert!(w.hands.len() == 1 && w.players[0].halo.grace > GRACE - 1.0);
}

/// La Stella uccide tutto dentro il cratere, chi l'ha chiamata compreso, e nessuno fuori.
#[test]
fn stella_uccide_dentro_e_lascia_il_cratere() {
    let mut w = chapel(Wonder::Star);
    let at = vec3(0.0, 0.0, -26.0);
    for (x, z) in [(0.0, -26.0), (4.0, -22.0), (-5.0, -30.0), (0.0, -52.0)] {
        dummy(&mut w, x, z);
    }
    w.spawn_otre(at + vec3(1.0, 0.0, 1.0), Mode::Dummy);
    assert!(w.call_star(0, at));
    run(&mut w, 1.0);
    assert_eq!(w.pack.len(), 4, "prima si accende e basta");
    run(&mut w, 6.0);
    assert!(w.pack.len() == 1 && w.otri.is_empty(), "restano {}", w.pack.len());
    assert!(w.soil.at(at) < -2.0, "cratere {}", w.soil.at(at));
    assert!(w.players[0].hp > 50.0 && w.stars.is_empty());
    let me = w.players[0].pos;
    assert!(w.call_star(0, me));
    run(&mut w, 6.0);
    // fuori da un turno non si muore: si resta a uno
    assert!(w.players[0].hp <= 1.0, "chi ci resta sotto muore");
    check(&w);
}

/// L'Organo aggancia da solo, un razzo a testa anche se chi lo porta guarda altrove, e intanto le armi sparano.
#[test]
fn organo_un_razzo_a_testa() {
    let mut w = chapel(Wonder::Organ);
    for k in 0..15 {
        dummy(&mut w, (k % 5) as f32 * 5.0 - 10.0, -16.0 - (k / 5) as f32 * 5.0);
    }
    let away = vec3(-30.0, 1.0, -10.0);
    assert!(w.call_organ(0) && !w.call_organ(0));
    let mut shot = false;
    for _ in 0..60 {
        let inp = Input { fire: true, ..sight(&w, away) };
        w.step(&[inp]);
        shot |= w.players[0].cd > 0.0;
    }
    assert!(shot, "con l'Organo in spalla l'arma deve sparare");
    assert!(w.organs[0].locks.len() + w.organs[0].gone >= 5, "non aggancia");
    for _ in 0..300 {
        w.step(&[sight(&w, away)]);
    }
    println!("ORGANO: {} su 15", w.kills);
    assert!(w.kills >= 13, "ne prende {}", w.kills);
    assert!(w.organs.is_empty() && w.players[0].hp > 90.0);
    check(&w);
}
/// Con un nemico solo ne tira pochi e tiene gli altri per chi arriva; poi si ripiega.
#[test]
fn organo_non_spreca() {
    let mut w = chapel(Wonder::Organ);
    dummy(&mut w, 0.0, -20.0);
    let far = vec3(0.0, 1.0, -20.0);
    assert!(w.call_organ(0));
    (0..240).for_each(|_| w.step(&[sight(&w, far)]));
    assert!(w.kills == 1 && w.organs[0].gone <= 2, "{} razzi per un nemico", w.organs[0].gone);
    dummy(&mut w, 6.0, -18.0);
    (0..150).for_each(|_| w.step(&[sight(&w, far)]));
    assert!(w.kills == 2, "non prende chi arriva dopo");
    (0..500).for_each(|_| w.step(&[sight(&w, far)]));
    assert!(w.organs.is_empty(), "non si ripiega");
    check(&w);
}

/// Il carro porta chi lo chiama fin dove ha mirato, travolge chi c'è in mezzo e passa dai muri.
#[test]
fn carro_porta_e_travolge() {
    let mut w = chapel(Wonder::Chariot);
    w.add(vec3(0.0, 0.0, -16.0), 0.0, prop::brick_wall(6.0, 3.2, &[], 8));
    for z in [-8.0, -12.0, -22.0, -28.0] {
        dummy(&mut w, 0.6, z);
    }
    dummy(&mut w, 9.0, -20.0);
    assert!(w.call_chariot(0, vec3(0.0, 0.0, -34.0)));
    run(&mut w, 5.0);
    let p = &w.players[0];
    println!("CARRO: arrivo {} vita {} uccisi {}", p.pos, p.hp, w.kills);
    assert!(p.leap.is_none() && (p.pos.z + 34.0).abs() < 6.0 && p.hp > 90.0);
    assert!(w.pack.iter().filter(|f| f.pool > 0.0).count() == 1, "restano {}", w.pack.len());
    assert!(w.chariots.is_empty());
    check(&w);
}

/// Il mirino raccoglie i resti, il clic ne fa un soldato alto quanto la materia, che combatte e poi la restituisce.
#[test]
fn lazzaro_piu_materia_piu_grande() {
    let mut tall = vec![];
    for n in [0, 1, 4, 10] {
        let mut w = chapel(Wonder::Lazarus);
        for k in 0..n {
            dummy(&mut w, (k % 4) as f32 * 1.6 - 2.4, -8.0 - (k / 4) as f32 * 1.6);
        }
        w.cull(vec3(0.0, 0.0, -9.0), 12.0);
        run(&mut w, 1.0);
        let bulk: f32 = w.chunks.iter().map(|c| c.body.grid.count as f32 * c.body.grid.size.powi(3) * 1000.0).sum();
        w.step(&[Input { halo: true, ..sight(&w, vec3(0.0, 0.0, -9.0)) }]);
        // il mirino passa su tutto il prato davanti
        for z in 0..8 {
            for x in -8..=8 {
                w.step(&[sight(&w, vec3(x as f32 * 0.6, 0.1, -6.0 - z as f32))]);
            }
        }
        let before = w.chunks.len();
        let heap = w.players[0].halo.heap.len();
        let inp = Input { fire: true, ..sight(&w, vec3(0.0, 0.0, -9.0)) };
        w.step(&[inp]);
        println!("LAZZARO: {n} morti, {bulk:.0} litri, {heap} pezzi su {before}, alto {:?}", w.soldiers.first().map(|s| s.h));
        if n == 0 {
            assert!(w.soldiers.is_empty() && w.players[0].halo.grace > GRACE - 1.0, "senza resti non parte e non costa");
            continue;
        }
        tall.push(w.soldiers[0].h);
        assert!(w.chunks.len() < before);
        run(&mut w, 2.0);
        assert!(w.soldiers[0].standing());
        for k in 0..12 {
            w.spawn_flayed(vec3(k as f32 * 1.5 - 9.0, 0.0, -20.0), 0.0, Mode::Fight);
        }
        w.rouse();
        w.players[0].hp = 1e6;
        let kills = w.kills;
        run(&mut w, 14.0);
        println!("   in 14 s ne uccide {} su 12, gli resta {:?}", w.kills - kills, w.soldiers.first().map(|s| s.life));
        assert!(w.kills > kills + 2, "non combatte");
        run(&mut w, 40.0);
        assert!(w.soldiers.is_empty(), "non finisce mai");
        check(&w);
    }
    assert!(tall[0] < tall[1] && tall[1] < tall[2], "{tall:?}");
}

/// Quanto pesa con un'orda vera: `cargo test --release misura_mano -- --ignored --nocapture`.
#[test]
#[ignore]
fn misura_mano() {
    for n in [60, 200, 400] {
        let mut w = world();
        w.clear();
        (w.pack, w.fleas) = (vec![], vec![]);
        let from = w.players[0].pos;
        for k in 0..n {
            let (a, b) = ((k as f32 * 0.618).fract() - 0.5, (k as f32 * 0.381).fract());
            let p = from + vec3(a * 50.0, 0.0, -14.0 - b * 50.0);
            if k % 6 == 0 {
                w.spawn_flayed(p, 0.0, Mode::Fight);
            } else {
                w.spawn_flea(p, 0.0, Mode::Fight);
            }
        }
        w.rouse();
        // come in una zona: terreno già mosso, e la prima chiamata non paga la costruzione della Mano
        w.soil.raise(Vec2::splat(80.0), 8.0, 1.0);
        w.lay();
        hand::grids();
        let mut calm = 0.0f32;
        for _ in 0..60 {
            let t = std::time::Instant::now();
            w.step(&[idle()]);
            calm = calm.max(t.elapsed().as_secs_f32() * 1000.0);
        }
        w.players[0].hp = 1.0e6;
        let (worst, ..) = mano(&mut w);
        let left = w.pack.iter().filter(|f| f.pool > 0.0).count() + w.fleas.iter().count();
        println!("MANO con {n} nemici: passo peggiore prima {calm:.1} ms, durante {worst:.1} ms; ne restano {left}");
    }
}

// ---------------------------------------------------------------------- l'otre

mod otri {
    use super::super::otre::{Act, BUSY};
    use super::super::shift::Zone;
    use super::super::*;
    use std::sync::atomic::AtomicBool;

    fn prairie() -> World {
        let mut w = World::new(1);
        w.clear();
        w.pack.clear();
        w.fleas.clear();
        w.players[0].pos = vec3(0.0, 0.0, 8.0);
        w
    }
    fn still() -> Input {
        Input::default()
    }
    /// Va avanti finché il primo otre non fa `ok`, al massimo `secs`.
    fn until(w: &mut World, secs: f32, inp: Input, ok: impl Fn(&World) -> bool) -> f32 {
        let mut t = 0.0;
        while t < secs && !ok(w) {
            w.step(&[inp]);
            t += DT;
        }
        assert!(ok(w), "in {secs} s non succede: {:?}", w.otri.first().map(|o| (o.act, o.pos, o.t)));
        t
    }

    #[test]
    fn otre_stringe_i_cerchi_e_poi_si_gonfia() {
        let mut w = prairie();
        w.spawn_otre(vec3(0.0, 0.0, -10.0), Mode::Fight);
        until(&mut w, 2.0, still(), |w| w.otri[0].awake());
        let me = w.players[0].pos;
        let mut far = vec![];
        let mut turned = 0.0;
        let mut was = w.otri[0].pos - me;
        let mut t = 0.0;
        while matches!(w.otri[0].act, Act::Buzz(_)) && t < 40.0 {
            w.step(&[still()]);
            t += DT;
            let d = w.otri[0].pos - me;
            turned += (was.z.atan2(was.x) - d.z.atan2(d.x) + 9.42478).rem_euclid(6.28318) - 3.14159;
            was = d;
            far.push(d.with_y(0.0).length());
        }
        let n = far.len();
        let mean = |r: &[f32]| r.iter().sum::<f32>() / r.len() as f32;
        let quarters: Vec<f32> = (0..4).map(|q| mean(&far[n * q / 4..n * (q + 1) / 4])).collect();
        println!("OTRE {t:.1} s di cerchi, giri {:.1}, distanze {quarters:.1?}", turned.abs() / 6.28);
        assert!((8.0..22.0).contains(&t) && turned.abs() > 2.0 * 6.28, "deve girargli attorno: {t} {turned}");
        assert!(quarters.windows(2).all(|q| q[1] < q[0] - 0.4), "ogni giro più stretto: {quarters:?}");
        assert!(w.otri[0].act == Act::Swell);
    }
    #[test]
    fn otre_bomba_si_schiva_o_fa_male() {
        // senza nidi si butta addosso: chi resta fermo lo prende, chi scatta via no
        for dodge in [false, true] {
            let mut w = prairie();
            w.spawn_otre(vec3(0.0, 0.0, -6.0), Mode::Fight);
            until(&mut w, 30.0, still(), |w| matches!(w.otri[0].act, Act::Dive(_)));
            assert!(w.otri[0].full > 0.9 && w.players[0].hp == 100.0);
            let mv = if dodge { bevy::math::Vec2::new(1.0, 0.0) } else { bevy::math::Vec2::ZERO };
            until(&mut w, 3.0, Input { mv, dash: dodge, ..still() }, |w| w.otri.is_empty());
            let hp = w.players[0].hp;
            println!("BOMBA schiva {dodge}: vita {hp}");
            assert!(if dodge { hp > 85.0 } else { (30.0..75.0).contains(&hp) }, "schiva {dodge}: vita {hp}");
        }
    }
    #[test]
    fn otre_bomba_abbattuta_scoppia_fra_i_suoi() {
        let mut w = prairie();
        w.spawn_otre(vec3(0.0, 0.0, -6.0), Mode::Fight);
        until(&mut w, 30.0, still(), |w| matches!(w.otri[0].act, Act::Swell) && w.otri[0].t > 1.0);
        let at = w.soil.on(w.otri[0].pos + (w.otri[0].pos - w.players[0].pos).with_y(0.0));
        w.otri[0].pos = at + Vec3::Y * 1.2;
        for i in 0..6 {
            let a = i as f32;
            w.spawn_flea(at + vec3(a.cos(), 0.0, a.sin()), 0.0, Mode::Fight);
        }
        let mut out = Out::default();
        w.prick(|_| Some((1.0, Vec3::Y)), &mut out);
        (0..30).for_each(|_| w.step(&[still()]));
        assert!(w.otri.is_empty() && w.fleas.len() <= 2, "restano {} pulci", w.fleas.len());
    }
    #[test]
    fn otre_mai_troppi_insieme() {
        let mut w = prairie();
        (0..6).for_each(|i| w.spawn_otre(vec3(i as f32 * 3.0 - 8.0, 0.0, -8.0), Mode::Fight));
        for _ in 0..60 * 30 {
            w.step(&[still()]);
            w.players[0].hp = 100.0;
            assert!(w.otri.iter().filter(|o| o.awake()).count() <= BUSY);
        }
    }
    #[test]
    fn otre_cade_con_pochi_colpi() {
        for (arm, most) in [(Arm::Boiler, 4), (Arm::Punch, 1)] {
            let mut w = prairie();
            w.spawn_otre(vec3(0.0, 0.0, 0.0), Mode::Dummy);
            (0..60).for_each(|_| w.step(&[Input { arm, ..still() }]));
            let (mut n, mut t) = (0, 0);
            while !w.otri.is_empty() && t < 600 {
                let (eye, c) = (w.players[0].pos + Vec3::Y * 1.62, w.otri[0].center());
                let d = (c - eye).normalize();
                let load = |w: &World| (w.players[0].kit.tank, w.players[0].kit.drum);
                let was = load(&w);
                w.step(&[Input { arm, fire: t % 40 < 38, ray_o: eye, ray_d: d, yaw: (-d.x).atan2(-d.z), pitch: d.y.asin(), ..still() }]);
                n += (was != load(&w)) as u32;
                t += 1;
            }
            println!("OTRE {arm:?}: {n} colpi");
            assert!(w.otri.is_empty() && n <= most, "{arm:?}: {n} colpi");
        }
    }
    /// Mentre scappa si può sempre colpire: vicino, lontano, con la mano che trema.
    #[test]
    fn otre_in_fuga_si_ferma_sempre() {
        for far in [20.0, 60.0, 110.0, 170.0f32] {
            for arm in [Arm::Boiler, Arm::Punch] {
                let mut w = prairie();
                w.players[0].pos = vec3(0.0, 0.0, 200.0);
                w.spawn_otre(vec3(0.0, 0.0, 200.0 - far), Mode::Fight);
                w.otri[0].pos.y = 20.0;
                w.otri[0].act = Act::Flee(vec3(0.0, 0.0, -260.0));
                let mut t = 0.0;
                while !w.otri.is_empty() && t < 6.0 {
                    let (eye, c) = (w.players[0].pos + Vec3::Y * 1.62, w.otri[0].center());
                    let d = (c - eye).normalize();
                    let fire = arm == Arm::Boiler || (t / 0.5) as u32 % 2 == 0;
                    w.step(&[Input { arm, fire, ray_o: eye, ray_d: d, yaw: (-d.x).atan2(-d.z), pitch: d.y.asin(), ..still() }]);
                    t += DT;
                }
                println!("OTRE in fuga a {far} m, {arm:?}: {t:.1} s");
                assert!(w.otri.is_empty(), "a {far} m con {arm:?} non si ferma");
            }
        }
    }
    /// Sulla mappa vera, da una cinquantina di metri dal nido: da quando parte a quando arriva resta sempre a tiro.
    #[test]
    fn otre_in_fuga_resta_a_tiro() {
        std::thread::scope(|s| {
            for k in 0..3 {
                s.spawn(move || {
                    let mut w = World::range(Mode::Dummy, 1);
                    let hive = w.nests[k].at;
                    for a in [0.4, 1.7, 3.0, 4.3, 5.6f32] {
                        (w.pack, w.fleas, w.hoard, w.otri) = (vec![], vec![], vec![], vec![]);
                        let d = vec3(a.sin(), 0.0, a.cos());
                        let mut out = (0..90).map(|r| hive + d * r as f32 * 2.0);
                        let at = out.find(|p| w.nests[k].inside(*p) < -44.0).filter(|p| p.abs().max_element() < ARENA - 10.0);
                        let Some(at) = at else { continue };
                        w.players[0].pos = w.soil.on(at);
                        w.spawn_otre(at + d * 11.0, Mode::Fight);
                        w.otri[0].pos.y += 14.0;
                        w.otri[0].act = Act::Flee(hive);
                        let (mut all, mut seen, mut dark, mut worst) = (0, 0, 0, 0);
                        while !w.otri.is_empty() && all < 60 * 40 {
                            w.step(&[still()]);
                            w.players[0].hp = 100.0;
                            let Some(o) = w.otri.first() else { break };
                            let eye = w.players[0].pos + Vec3::Y * 1.62;
                            let hit = w.raycast(eye, (o.center() - eye).normalize(), 260.0).1;
                            all += 1;
                            if matches!(hit, Target::Otre(_)) { (seen, dark) = (seen + 1, 0) } else { dark += 1 }
                            worst = worst.max(dark);
                        }
                        println!(
                            "OTRE verso il nido {k} da {:.0} m: {:.1} s di volo, a tiro {:.0}%, al massimo {:.1} s nascosto",
                            at.distance(hive), all as f32 * DT, 100.0 * seen as f32 / all as f32, worst as f32 * DT
                        );
                        assert!(seen * 100 > all * 95 && worst < 30, "sparisce mentre scappa");
                        (w.due, w.stirred) = (vec![], 0);
                    }
                });
            }
        });
    }
    /// In una zona vera: se arriva al nido parte l'orda e raggiunge chi gioca, se cade per strada non succede niente.
    #[test]
    fn otre_avvisa_il_nido() {
        let mut w = World::shift(Zone::roll(3), 1, &AtomicBool::new(false)).unwrap();
        let quiet = |w: &mut World| {
            w.pack.clear();
            w.fleas.clear();
            w.hoard.clear();
            w.otri.clear();
            w.shift.as_mut().unwrap().bands.clear();
        };
        quiet(&mut w);
        (0..60 * 6).for_each(|_| w.step(&[still()]));
        quiet(&mut w);
        for shot in [true, false] {
            let me = w.players[0].pos;
            w.spawn_otre(me + vec3(7.0, 0.0, 3.0), Mode::Fight);
            let buzz = until(&mut w, 40.0, still(), |w| matches!(w.otri[0].act, Act::Flee(_)));
            (0..60).for_each(|_| w.step(&[still()]));
            if shot {
                let mut out = Out::default();
                w.prick(|_| Some((1.0, Vec3::Y)), &mut out);
                (0..60 * 5).for_each(|_| w.step(&[still()]));
                assert!(w.otri.is_empty() && w.stirred == 0 && w.pack.len() + w.fleas.len() == 0);
                continue;
            }
            let fly = until(&mut w, 40.0, still(), |w| w.stirred == 1);
            until(&mut w, 5.0, still(), |w| w.due.is_empty());
            let gap = |p: Vec3| p.distance(w.players[0].pos);
            let born: Vec<f32> = w.pack.iter().map(|f| gap(f.pos)).chain(w.fleas.iter().map(|f| gap(f.pos))).collect();
            let first = born.iter().copied().fold(f32::MAX, f32::min);
            let horde = super::super::otre::HORDE.0 + super::super::otre::HORDE.1;
            assert!(born.len() >= horde && first > 24.0, "{} nati, il più vicino a {first} m", born.len());
            let mut met = vec![0; 5];
            for t in 0..60 * 75 {
                w.step(&[still()]);
                w.players[0].hp = 100.0;
                if t % 900 == 899 {
                    let me = w.players[0].pos;
                    let all = w.pack.iter().map(|f| f.pos).chain(w.fleas.iter().map(|f| f.pos));
                    met[t / 900] = all.filter(|p| p.distance(me) < 45.0).count();
                }
            }
            println!("ORDA cerchi {buzz:.0} s, volo {fly:.0} s, nati {} da {first:.0} m, entro 45 m ogni 15 s {met:?}", born.len());
            assert!(met.iter().any(|n| *n > horde / 2), "l'orda si perde per strada: {met:?}");
        }
    }
}

/// Un mucchio non fa da scudo a chi gli sta dietro, e non ferma la mira di un miracolo.
#[test]
fn la_carne_non_fa_da_scudo() {
    let mut w = World::new(1);
    w.clear();
    w.players[0].pos = Vec3::ZERO;
    w.spawn_flayed(vec3(0.0, 0.0, -8.0), 0.0, Mode::Dummy);
    let leg = w.pack[0].bodies().map(|b| b.grid.clone()).max_by_key(|g| g.count).unwrap();
    let (pool, c) = (w.pack[0].pool, w.pack[0].center());
    let from = Vec3::Y * 1.62;
    let d = (c - from).normalize();
    let aim = Input { aim: true, arm: Arm::Slug, ray_o: from, ray_d: d, ..idle() };
    // il tempo di impugnare l'arma
    (0..(arms::SWAP * 60.0) as usize + 9).for_each(|_| w.step(&[aim]));
    // proprio sulla linea di tiro, ferma a mezz'aria
    let pose = Pose::from_parts(from + d * 5.0, bevy::math::Quat::IDENTITY);
    w.spawn_chunk(leg, pose, Vec3::ZERO, Vec3::ZERO, 2);
    let whole = w.chunks[0].body.grid.count;
    w.step(&[Input { fire: true, ..aim }]);
    assert!(w.pack[0].pool < pool, "il colpo si è fermato sulla carne morta");
    assert!(w.chunks.iter().map(|c| c.body.grid.count).max().unwrap() < whole, "la carne morta non si strappa");
}

/// I pezzi di carne caduti nello stesso punto fanno un mucchio, che poi sta fermo e non costa più niente.
#[test]
fn la_carne_si_ammucchia() {
    let mut w = World::new(1);
    w.clear();
    w.spawn_flayed(vec3(30.0, 0.0, 30.0), 0.0, Mode::Dummy);
    let parts: Vec<_> = w.pack[0].bodies().map(|b| b.grid.clone()).filter(|g| !gore::tips(g, g.main()).is_empty()).collect();
    w.pack.clear();
    let (mut worst, mut sum) = (0.0f32, 0.0);
    for k in 0..780usize {
        if k < 360 && k % 6 == 0 {
            let a = k as f32 * 0.7;
            let at = vec3(a.cos() * 0.3, 2.5, a.sin() * 0.3 - 6.0);
            let turn = bevy::math::Quat::from_rotation_y(a) * bevy::math::Quat::from_rotation_x(a * 1.7);
            let pose = Pose::from_parts(at, turn);
            w.spawn_chunk(parts[k / 6 % parts.len()].clone(), pose, Vec3::NEG_Y, Vec3::ZERO, 2);
        }
        let t = std::time::Instant::now();
        w.step(&[idle()]);
        let ms = t.elapsed().as_secs_f32() * 1e3;
        (worst, sum) = (worst.max(if k > 0 { ms } else { 0.0 }), sum + ms);
        w.ev.clear();
    }
    let ys: Vec<f32> = w.chunks.iter().map(|c| c.body.pose.translation.y - w.soil.at(c.body.pose.translation)).collect();
    let high = ys.iter().copied().fold(0.0, f32::max);
    let awake = w.chunks.iter().filter(|c| !w.phys.bodies[c.rb].is_sleeping()).count();
    // quanti cubetti stanno dentro un altro pezzo
    let (mut inside, mut all) = (0, 0);
    for (k, c) in w.chunks.iter().enumerate() {
        for i in c.body.grid.solid().step_by(37) {
            let p = c.body.pose.transform_point(c.body.grid.center(c.body.grid.cell_of(i)));
            all += 1;
            inside += w.chunks.iter().enumerate().any(|(j, o)| {
                let g = &o.body.grid;
                let q = ((o.body.pose.inverse_transform_point(p) - g.origin) / g.size).floor().as_ivec3();
                j != k && g.get(q) != 0
            }) as i32;
        }
    }
    let wide: f32 = w.chunks.iter().map(|c| (c.body.pose.translation - vec3(0.0, 0.0, -6.0)).with_y(0.0).length()).sum::<f32>() / ys.len() as f32;
    println!("MUCCHIO dentro un altro {inside} su {all}, distanza media dal centro {wide:.2}");
    println!("MUCCHIO {} pezzi, il più alto {high:.2} m, svegli {awake}, passo medio {:.2} ms, peggiore {worst:.1}", ys.len(), sum / 780.0);
    // senza urti tra pezzi erano 2064 su 2415, e il più alto a 23 cm
    assert!(high > 0.38 && inside * 10 < all * 3, "la carne si compenetra: {high}, {inside} su {all}");
    assert!(awake * 3 <= ys.len(), "{awake} pezzi non si fermano mai");
}

/// Uno scoppio vicino e una botta forte buttano a terra chi gioca, poi si rialza da solo; un morso no; da morto resta giù.
#[test]
fn una_botta_forte_butta_a_terra() {
    let hit = |w: &mut World, push: Vec3, dmg: f32| {
        let mut out = Out::default();
        out.hurt.push((push, dmg));
        w.wound(0, &mut out);
    };
    let bodies = |w: &World| w.phys.bodies.len();
    // un morso scuote e basta
    let mut w = World::new(1);
    w.players[0].pos = vec3(0.0, 0.0, 8.0);
    run(&mut w, 0.5);
    let before = bodies(&w);
    hit(&mut w, vec3(0.0, 1.5, 3.0), 10.0);
    assert!(w.players[0].limp.is_none(), "un morso non deve far cadere");
    run(&mut w, 1.0);
    // da ogni parte, e in corsa: torna in piedi, sul terreno, e i corpi della fisica spariscono
    for k in 0..8 {
        let a = k as f32 * 0.785;
        w.players[0].hp = 100.0;
        w.players[0].steady = 0.0;
        hit(&mut w, vec3(a.sin() * 7.0, 3.5, a.cos() * 7.0), 26.0);
        assert!(w.players[0].limp.is_some(), "la botta {k} non lo butta giù");
        let mut n = 0;
        while w.players[0].limp.is_some() {
            w.step(&[idle()]);
            let l = w.players[0].limp.as_ref();
            for b in l.iter().flat_map(|l| l.now) {
                let at = b.translation;
                assert!(at.is_finite() && at.y > w.soil.at(at) - 0.30, "un pezzo sotto terra: {at}");
            }
            n += 1;
            assert!(n < 300, "non si rialza più");
        }
        let p = &w.players[0];
        println!("botta {k}: a terra {:.2} s", n as f32 * DT);
        assert!((p.pos.y - w.soil.at(p.pos)).abs() < 0.1 && bodies(&w) == before);
        // appena in piedi un'altra botta lo scuote e basta
        hit(&mut w, vec3(7.0, 3.5, 0.0), 1.0);
        assert!(w.players[0].limp.is_none());
        run(&mut w, 0.5);
    }
    w.players[0].steady = 0.0;
    let mut out = Out::default();
    let at = w.players[0].pos + vec3(1.0, 0.4, 0.0);
    w.blast(at, &mut out);
    assert!(w.players[0].limp.is_some(), "uno scoppio a un metro lo butta giù");
    run(&mut w, 5.0);
    assert!(w.players[0].limp.is_none());
    w.players[0].hp = 0.5;
    w.shift = None;
    w.players[0].hp = 0.0;
    w.floor_him(0, vec3(0.0, 0.0, 3.0));
    run(&mut w, 6.0);
    assert!(w.players[0].limp.as_ref().is_some_and(|l| l.rise.is_none()), "da morto resta a terra");
}

/// Quanto costa preparare una zona, passo per passo, e poi farla girare, con `ORDA` nemici addosso. `BIOMA=0..2`.
#[test]
#[ignore]
fn tempi_zona() {
    let b = std::env::var("BIOMA").map_or(0, |s| s.parse().unwrap());
    let zone = shift::Zone::of(3, super::scape::Biome::ALL[b]);
    let t = std::time::Instant::now();
    let mut w = World::shift(zone, 1, &Default::default()).unwrap();
    println!("tutto {:.1} s, strutture {}", t.elapsed().as_secs_f32(), w.props.len());
    let n: usize = std::env::var("ORDA").map_or(0, |s| s.parse().unwrap());
    let from = w.players[0].pos;
    for k in 0..n {
        let (a, b) = ((k as f32 * 0.618).fract() * TAU, (k as f32 * 0.381).fract());
        let mut p = from + vec3(a.cos(), 0.0, a.sin()) * (18.0 + 40.0 * b);
        p.y = w.soil.at(p);
        if k % 6 == 0 {
            w.spawn_flayed(p, 0.0, Mode::Fight);
        } else {
            w.spawn_flea(p, 0.0, Mode::Fight);
        }
    }
    w.rouse();
    let (mut all, mut hurt) = (vec![], 0.0);
    let mut worst = 0.0f64;
    let t = std::time::Instant::now();
    for k in 0..600 {
        w.players[0].hp = 100.0;
        // chi gioca spara sempre al più vicino, e ogni tanto ricarica
        let me = w.players[0].pos;
        let foes = w.fleas.iter().map(|f| f.pos).chain(w.pack.iter().map(|f| f.pos));
        let act = match foes.min_by(|a, b| a.distance(me).total_cmp(&b.distance(me))) {
            Some(at) if n > 0 => Input { fire: k % 200 > 5, reload: k % 200 < 3, ..look(Input::default(), at + Vec3::Y * 0.4) },
            _ => Input::default(),
        };
        let t = std::time::Instant::now();
        w.step(&[act]);
        hurt += 100.0 - w.players[0].hp;
        all.push(t.elapsed().as_secs_f64() * 1e3);
        worst = worst.max(*all.last().unwrap());
    }
    let mean = t.elapsed().as_secs_f64() * 1e3 / 600.0;
    let me = w.players[0].pos;
    let close = w.fleas.iter().map(|f| f.pos).chain(w.pack.iter().map(|f| f.pos)).filter(|p| p.distance(me) < 12.0).count();
    println!("addosso {close}, spostamento {:.1}, a terra {:?}, colpi {:.0}", me.distance(from), w.shift.as_ref().unwrap().down, hurt);
    all.sort_by(f64::total_cmp);
    println!("orda {n}: passo medio {mean:.2} ms, 99% sotto {:.1}, peggiore {worst:.1}, oltre 16 ms {}; restano {}", all[594], all.iter().filter(|t| **t > 16.0).count(), w.pack.len() + w.fleas.iter().count());
}

/// Alberi, case e muretti stanno in piedi da soli e non sono tagliati dai limiti della loro griglia.
#[test]
fn piante_e_case_reggono() {
    use flora::Kind::*;
    let kinds = [Cypress, Poplar, Oak, Olive, Fir, Beech, Rust, Elder, Snag, Bush, Hedge, Log, Stump, Mossy, Bale, Drywall, Scarecrow, Well, Stall, Fountain, Barn(0), Church(0), Belfry(0)];
    let kinds: Vec<_> = kinds.into_iter().chain((0..12).flat_map(|z| (0..12).map(move |n| home::house(z * 977 + 3, n))).chain((0..24).map(|z| home::farm(z * 131 + 7, z))).chain((1..25).flat_map(|n| [Barn(n), Church(n), Belfry(n)]))).collect();
    flora::warm(kinds.iter().copied());
    let mut bad = vec![];
    let each = kinds.into_iter().flat_map(|k| (0..k.many()).map(move |s| (k, s)));
    for (k, seed) in each {
        let mut w = World::new(1);
        w.clear();
        w.players[0].pos = vec3(40.0, 0.0, 40.0);
        let g = k.grid(seed);
        let (dims, count) = (g.dims, g.count);
        // facce piatte di cubetti contro i limiti: la forma è stata tagliata
        let cut = g.solid().filter(|&i| {
            let c = g.cell_of(i);
            c.x == 0 || c.z == 0 || c.x == dims.x - 1 || c.z == dims.z - 1 || c.y == dims.y - 1
        });
        let cut = cut.count();
        w.add(Vec3::Y * -(k.sunk() - 0.05), 0.0, g);
        w.lay();
        let c = w.props[0].check();
        run(&mut w, 1.0);
        let left: usize = w.props.iter().map(|p| p.body.grid.count).sum();
        println!("FORMA {k:?} {seed}: {dims}, {count} cubetti, al limite {cut}, sciolti {}, schiacciati {}, restano {left}", c.loose.len(), c.crushed.len());
        if !c.loose.is_empty() || !c.crushed.is_empty() || left < count {
            bad.push((k, seed));
        }
    }
    assert!(bad.is_empty(), "{bad:?}");
}

/// Un pezzo staccato da una struttura del nido resta del nido: se no tornerebbe rosso come un nemico.
#[test]
fn pezzi_di_nido_restano_viola() {
    let mut w = empty();
    let (g, foot) = lair::tusk(6.0, 1);
    let i = w.add(vec3(0.0, 0.0, -8.0) - foot, 0.0, g);
    assert!(w.props[i].body.grid.lair);
    // la si taglia al piede finché non cade
    for _ in 0..40 {
        let mut out = Out::default();
        for x in [-0.6, 0.0, 0.6] {
            w.blast(vec3(x, 0.9, -8.0), &mut out);
        }
        w.absorb(&mut out);
        run(&mut w, 0.2);
        if !w.chunks.is_empty() {
            break;
        }
    }
    println!("{} pezzi", w.chunks.len());
    assert!(!w.chunks.is_empty() && w.chunks.iter().all(|c| c.body.grid.lair));
}

// ------------------------------------------------------------------------ volo

/// Un prato vuoto e chi gioca che guarda verso -Z, col tasto delle ali premuto.
fn sky() -> (World, Input) {
    let mut w = World::new(1);
    w.clear();
    w.lay();
    (w.players[0].pos, w.players[0].prev) = (vec3(0.0, 0.0, 40.0), vec3(0.0, 0.0, 40.0));
    (w, Input { mv: Vec2::Y, wings: true, arm: Arm::Boiler, ..Default::default() })
}
#[test]
fn volo_solo_dopo_dieci_secondi_senza_ferite() {
    let (mut w, hold) = sky();
    w.players[0].since_hurt = 4.0;
    steps(&mut w, hold, 5 * 60);
    assert!(w.players[0].fly.is_none(), "troppo presto");
    // chi tiene premuto parte appena le ali sono pronte
    steps(&mut w, hold, 90);
    assert!(w.players[0].fly.is_some());
    steps(&mut w, Input { wings: false, ..hold }, 240);
    let p = &w.players[0];
    println!("VOLO: dopo 4 s va a {:.1} m/s, a {:.1} m da terra", p.vel.length(), p.pos.y);
    assert!(p.vel.length() > 24.0 && (0.4..1.5).contains(&p.pos.y));
    // un morso lo mette a piedi
    let mut out = Out { hurt: vec![(Vec3::X, 4.0)], ..Default::default() };
    w.wound(0, &mut out);
    steps(&mut w, hold, 90);
    let p = &w.players[0];
    assert!(p.fly.is_none() && p.grounded && p.vel.length() < 7.0, "ancora in volo");
}
#[test]
fn volo_un_tocco_e_solo_un_colpo_d_ala() {
    let (mut w, hold) = sky();
    steps(&mut w, Input { dash: true, ..hold }, 1);
    steps(&mut w, hold, 6);
    steps(&mut w, Input { wings: false, ..hold }, 60);
    assert!(w.players[0].fly.is_none());
    // si chiude ripremendo il tasto, e tenendolo giù non riparte
    steps(&mut w, hold, 60);
    assert!(w.players[0].fly.is_some());
    steps(&mut w, Input { wings: false, ..hold }, 30);
    steps(&mut w, Input { dash: true, ..hold }, 1);
    steps(&mut w, hold, 120);
    assert!(w.players[0].fly.is_none());
}
#[test]
fn volo_l_avvitamento_sposta_di_lato_senza_chiudere_le_ali() {
    for side in [-1.0f32, 1.0] {
        let (mut w, hold) = sky();
        steps(&mut w, hold, 240);
        let hold = Input { wings: false, ..hold };
        let (x, v) = (w.players[0].pos.x, w.players[0].vel.length());
        steps(&mut w, Input { mv: Vec2::new(side, 1.0), dash: true, ..hold }, 1);
        steps(&mut w, hold, 70);
        let p = &w.players[0];
        println!("VOLO: avvitamento di {:.1} m, da {v:.1} a {:.1} m/s", p.pos.x - x, p.vel.length());
        assert!(p.fly.is_some() && (2.5..6.0).contains(&((p.pos.x - x) * side)));
        // senza un lato, lo stesso tasto chiude
        steps(&mut w, Input { dash: true, ..hold }, 1);
        assert!(w.players[0].fly.is_none());
    }
}
#[test]
fn volo_sfonda_muri_e_alberi_e_si_pianta_nella_roccia() {
    let (mut w, hold) = sky();
    w.add(vec3(-4.4, 0.0, 0.0), 0.0, prop::brick_wall(8.8, 3.6, &[], 3));
    w.add(vec3(0.0, -0.3, -25.0), 0.0, flora::Kind::Oak.grid(0));
    let rock = |_: Vec3, _: IVec3| mat::ROCK;
    w.add(vec3(-4.0, 0.0, -80.0), 0.0, Grid::build(Vec3::ZERO, vec3(8.0, 6.0, 8.0), 0.2, rock));
    let (wall, oak) = (w.props[0].body.grid.count, w.props[1].body.grid.count);
    let mut slow = [0.0f32; 2];
    let mut worst = 0.0f64;
    let mut far = 0.0f32;
    for _ in 0..420 {
        let was = w.players[0].fly.as_ref().map(|f| f.speed);
        let t = std::time::Instant::now();
        w.step(&[hold]);
        worst = worst.max(t.elapsed().as_secs_f64() * 1e3);
        let p = &w.players[0];
        if let (Some(a), Some(f)) = (was, &p.fly) {
            slow[(p.pos.z < -12.0) as usize] += (a - f.speed).max(0.0);
        }
        far = far.min(p.pos.z);
    }
    println!(
        "VOLO: muro da {wall} a {} cubetti ({:.1} m/s persi), quercia da {oak} a {} ({:.1}), fermo a {far:.1}, passo peggiore {worst:.1} ms",
        w.props[0].body.grid.count, slow[0], w.props[1].body.grid.count, slow[1]
    );
    assert!(w.props[0].body.grid.count < wall && w.props[1].body.grid.count < oak / 4, "la quercia doveva cadere");
    assert!(w.players[0].fly.is_none() && (-72.5..-65.0).contains(&far), "la rupe doveva fermarlo");
}
#[test]
fn volo_travolge_le_pulci_e_il_rigattiere_lo_ferma() {
    let (mut w, hold) = sky();
    for k in 0..6 {
        w.spawn_flea(vec3(0.4 - 0.15 * k as f32, 0.0, 10.0 - 2.0 * k as f32), 0.0, Mode::Dummy);
    }
    w.spawn_flayed(vec3(0.2, 0.0, -14.0), 0.0, Mode::Dummy);
    w.spawn_hoarder(vec3(0.0, 0.0, -40.0), 0.0, Mode::Dummy);
    steps(&mut w, hold, 300);
    println!("VOLO: pulci rimaste {}, fermo a {:.1}", w.fleas.len(), w.players[0].pos.z);
    assert!(w.fleas.is_empty() && w.players[0].fly.is_none() && w.players[0].pos.z > -40.0);
}
/// Quanto costa volare a zigzag in una zona vera, sfondando quello che capita. `BIOMA=0..2`.
#[test]
#[ignore]
fn tempi_volo() {
    let b = std::env::var("BIOMA").map_or(1, |s| s.parse().unwrap());
    let mut w = World::shift(shift::Zone::of(3, super::scape::Biome::ALL[b]), 1, &Default::default()).unwrap();
    run(&mut w, 6.0);
    let (mut all, mut smash, mut crash, mut up, mut most, mut road) = (vec![], 0, 0, 0, 0, 0.0);
    let mut yaw = 0.3f32;
    // a tempo vero: le strade si calcolano in un altro processore mentre il gioco va avanti, e qui hanno lo stesso tempo
    let beat = std::time::Duration::from_secs_f32(DT);
    for k in 0..1200 {
        let p = &mut w.players[0];
        (p.hp, p.since_hurt) = (100.0, 99.0);
        let was = p.pos;
        // dal bordo si torna verso il centro
        if gloom::depth(bevy::math::vec2(p.pos.x, p.pos.z)) > -60.0 {
            yaw = p.pos.x.atan2(p.pos.z);
        }
        // e dai nidi, dove non si vola, ci si allontana
        let (at, dir) = (w.players[0].pos, |a: f32| vec3(-a.sin(), 0.0, -a.cos()));
        let den = |q: Vec3| w.nests.iter().any(|n| !n.lone() && n.inside(q) > -10.0);
        if (1..6).any(|d| den(at + dir(yaw) * d as f32 * 9.0)) {
            yaw += 0.06;
        }
        let p = &w.players[0];
        let turn = yaw + 0.8 * (k as f32 * 0.012).sin();
        let on = p.fly.is_some();
        let inp = Input { mv: Vec2::Y, wings: !on && k % 60 > 10, sprint: true, yaw: turn, ..Default::default() };
        let t = std::time::Instant::now();
        w.step(&[inp]);
        all.push(t.elapsed().as_secs_f64() * 1e3);
        std::thread::sleep(beat.saturating_sub(t.elapsed()));
        if on && w.players[0].fly.is_none() {
            let p = &w.players[0];
            let nest = w.nests.iter().map(|n| if n.lone() { -999.0 } else { n.inside(p.pos) }).fold(f32::MIN, f32::max);
            let stuck = w.ev.iter().any(|e| matches!(e, Ev::Crash { .. }));
            let edge = gloom::depth(bevy::math::vec2(p.pos.x, p.pos.z));
            println!("  passo {k}: a piedi in {:.0}, bordo {edge:.0}, nido {nest:.0}, piantato {stuck}", p.pos);
        }
        smash += w.ev.iter().filter(|e| matches!(e, Ev::Smash { .. })).count();
        crash += w.ev.iter().filter(|e| matches!(e, Ev::Crash { .. })).count();
        w.ev.clear();
        up += on as usize;
        most = most.max(w.chunks.len());
        road += w.players[0].pos.distance(was);
    }
    let mean = all.iter().sum::<f64>() / all.len() as f64;
    all.sort_by(f64::total_cmp);
    println!(
        "bioma {b}: in volo {:.0}%, {road:.0} m in 20 s, sfondate {smash}, piantato {crash}, pezzi al massimo {most}; passo medio {mean:.2} ms, 99% sotto {:.1}, peggiore {:.1}, oltre 16 ms {}",
        up as f32 / 12.0, all[all.len() * 99 / 100], all[all.len() - 1], all.iter().filter(|t| **t > 16.0).count()
    );
}
/// Un bosco fitto attraversato in linea retta: quanto costa ogni passo, e quanti tronchi cadono insieme.
#[test]
#[ignore = "misura"]
fn tempi_volo_bosco() {
    let (mut w, hold) = sky();
    let kinds = [flora::Kind::Fir, flora::Kind::Beech, flora::Kind::Fir, flora::Kind::Oak];
    for k in 0..90 {
        let (row, col) = (k / 6, k % 6);
        let at = vec3(-13.0 + 5.2 * col as f32 + 1.3 * (row % 3) as f32, -0.3, 22.0 - 5.0 * row as f32);
        w.add(at, 0.0, kinds[(k * 7 + row) % 4].grid(k as u32 % 3));
    }
    let mut all = vec![];
    let beat = std::time::Duration::from_secs_f32(DT);
    for k in 0..600 {
        w.players[0].since_hurt = 99.0;
        let t = std::time::Instant::now();
        w.step(&[Input { wings: k % 60 > 10 && w.players[0].fly.is_none(), ..hold }]);
        all.push(t.elapsed().as_secs_f64() * 1e3);
        std::thread::sleep(beat.saturating_sub(t.elapsed()));
        w.ev.clear();
        if k % 40 == 39 {
            let a = &all[k - 39..];
            println!("  {:.1} s, z {:.0}, pezzi {}: media {:.1} ms, peggiore {:.1}", k as f32 / 60.0, w.players[0].pos.z, w.chunks.len(),
                a.iter().sum::<f64>() / 40.0, a.iter().cloned().fold(0.0, f64::max));
        }
    }
}

/// Taglia il tronco di `w` a mezzo metro da terra, colpo dopo colpo, spingendo verso `dir`.
fn fell(w: &mut World, i: usize, foot: Vec3, dir: Vec3) {
    let id = w.props[i].body.id;
    for _ in 0..60 {
        let Some(i) = w.props.iter().position(|p| p.body.id == id) else { return };
        let mut out = Out::default();
        for s in [-0.4, 0.0, 0.4] {
            w.hit_prop(i, foot + Vec3::Y * 0.6 + dir.cross(Vec3::Y) * s, dir, &BLAST, &mut out);
        }
        w.absorb(&mut out);
        run(w, 0.1);
        if w.chunks.iter().any(|c| c.body.grid.count > 800) {
            return;
        }
    }
    panic!("l'albero non cade");
}

/// Tagliato fine, un albero resta attaccato al ceppo e ci gira sopra: il piede non scivola via finché la fibra non si strappa
/// a metà caduta.
#[test]
fn albero_gira_sul_ceppo() {
    let mut w = empty();
    w.players[0].pos = vec3(40.0, 0.0, 40.0);
    let g = (0..6).map(|k| flora::Kind::Beech.grid(k)).max_by_key(|g| g.dims.y).unwrap();
    let i = w.add(Vec3::ZERO, 0.0, g);
    let mut shots = 0;
    while w.chunks.iter().all(|c| c.body.grid.count < 800) && shots < 200 {
        let mut out = Out::default();
        let x = [0.0, -0.16, 0.16, -0.32, 0.32][shots % 5];
        let (far, ..) = w.raycast(vec3(x, 0.7, 5.0), Vec3::NEG_Z, 6.0);
        w.hit_prop(i, vec3(x, 0.7, 5.0 - far), Vec3::NEG_Z, &SLUG, &mut out);
        w.absorb(&mut out);
        run(&mut w, 0.05);
        shots += 1;
    }
    println!("caduto con {shots} colpi, cerniere {}", w.hinges.len());
    assert_eq!(w.hinges.len(), 1, "scivola via dal ceppo");
    let foot = |w: &World| {
        let c = w.chunks.iter().max_by_key(|c| c.body.grid.count).unwrap();
        let g = &c.body.grid;
        let wood = g.solid().filter(|&i| matter::firm(g.cells[i])).map(|i| g.center(g.cell_of(i)));
        let low = wood.min_by(|a, b| a.y.total_cmp(&b.y)).unwrap();
        (c.body.pose.transform_point(low), (c.body.pose.rotation * Vec3::Y).y.acos())
    };
    let from = foot(&w).0;
    let (mut slip, mut tilt) = (0.0f32, 0.0);
    for t in 0..400 {
        w.step(&[idle()]);
        let (at, lean) = foot(&w);
        if t % 12 == 0 {
            println!("  {t}: piegato {lean:.2}, piede a {:.2}, cerniere {}", at.distance(from), w.hinges.len());
        }
        if w.hinges.is_empty() {
            break;
        }
        (slip, tilt) = (slip.max(at.distance(from)), lean);
    }
    assert!(tilt > 0.7 && slip < 1.2, "si stacca a {tilt:.2}, scivola di {slip:.2}");
}

/// La sagoma fisica sta dove si vede la struttura, anche quando la forma non parte dallo zero.
#[test]
fn sagoma_fisica_dove_si_vede() {
    let mut w = empty();
    let i = w.add(vec3(0.0, 0.0, -8.0), 0.7, flora::Kind::Beech.grid(1));
    w.phys.detect_collisions(&(), &());
    let p = &w.props[i];
    let a = w.phys.colliders[p.collider.unwrap()].compute_aabb();
    let wood: Vec<Vec3> = p.body.grid.solid().map(|i| p.body.pose.transform_point(p.body.grid.center(p.body.grid.cell_of(i)))).collect();
    let (lo, hi) = wood.iter().fold((Vec3::MAX, Vec3::MIN), |a, p| (a.0.min(*p), a.1.max(*p)));
    println!("si vede {lo} {hi}, si tocca {} {}", a.mins, a.maxs);
    assert!(((a.mins + a.maxs) * 0.5).distance((lo + hi) * 0.5) < 2.0);
}

/// Un albero cade in mezzo ad altri alberi e contro una casa: niente schizzi, e si ferma.
#[test]
fn albero_cade_tra_gli_altri() {
    use flora::Kind::*;
    for (name, near) in [("solo", vec![]), ("bosco", vec![(Beech, 3.5, -3.0), (Oak, -4.0, -5.0), (Beech, 1.0, -8.0), (Fir, -2.5, -10.0)]), ("casa", vec![(House(0), 0.0, -9.0)])] {
        for kind in [Beech, Oak, Fir] {
            let mut w = empty();
            w.players[0].pos = vec3(30.0, 0.0, 30.0);
            let i = w.add(vec3(0.0, -0.3, 0.0), 0.0, kind.grid(1));
            for (k, x, z) in &near {
                w.add(vec3(*x, -0.3, *z), 0.0, k.grid(2));
            }
            fell(&mut w, i, Vec3::ZERO, Vec3::NEG_Z);
            let (mut fast, mut spin, mut worst, mut sum, mut most) = (0.0f32, 0.0f32, 0.0f64, 0.0f64, 0);
            let mut still = 0.0;
            for t in 0..600 {
                let c = std::time::Instant::now();
                w.step(&[idle()]);
                let ms = c.elapsed().as_secs_f64() * 1e3;
                (worst, sum) = (worst.max(ms), sum + ms);
                most = most.max(w.chunks.len());
                for c in w.chunks.iter().filter(|c| c.body.grid.count > 60) {
                    let b = &w.phys.bodies[c.rb];
                    (fast, spin) = (fast.max(b.linvel().length()), spin.max(b.angvel().length()));
                    if b.linvel().length() > 0.4 {
                        still = t as f32 * DT;
                    }
                }
            }
            println!("CADUTA {name:6} {kind:?}: vel max {fast:.1}, giro max {spin:.1}, fermo dopo {still:.1} s, pezzi max {most} fine {}, passo medio {:.2} ms peggiore {worst:.1}", w.chunks.len(), sum / 600.0);
            assert!(fast < 22.0, "schizza via: {name} {kind:?} {fast}");
            let awake = w.chunks.iter().filter(|c| w.phys.bodies[c.rb].linvel().length() > 0.6).count();
            assert!(awake == 0, "non si ferma: {name} {kind:?}, {awake} pezzi");
        }
    }
}

/// Una trave di `m` spessa `thick`, lunga quattro metri, cade di traverso su uno spigolo di cemento da `high` metri.
fn beam(m: u8, thick: f32, high: f32) -> usize {
    let mut w = empty();
    w.players[0].pos = vec3(30.0, 0.0, 30.0);
    w.add(vec3(-0.2, 0.0, -1.0), 0.0, Grid::build(Vec3::ZERO, vec3(0.4, 1.0, 2.0), 0.1, |_, _| mat::CONCRETE));
    let g = Grid::build(vec3(-2.0, 0.0, 0.0), vec3(2.0, thick, thick), 0.08, |_, _| m);
    w.spawn_chunk(g, Pose::from_translation(vec3(0.0, 1.0 + high, -thick * 0.5)), Vec3::ZERO, Vec3::ZERO, 0);
    run(&mut w, 2.5);
    w.chunks.iter().filter(|c| c.body.grid.main() == m).count()
}
/// Più è grosso, più urto ci vuole a spezzarlo; e ogni materia ha la sua soglia.
#[test]
fn si_spezza_secondo_spessore_e_materia() {
    let limit = |m, thick| [0.5, 1.0, 2.0, 4.0, 7.0, 12.0].into_iter().find(|&h| beam(m, thick, h) != 1).unwrap_or(99.0);
    let row = |m| [0.16, 0.32, 0.64].map(|t| limit(m, t));
    let (wood, stone, iron, bone) = (row(mat::WOOD_X), row(mat::ROCK), row(mat::IRON), row(mat::BONE));
    println!("TRAVE si spezza da (m): legno {wood:?}, roccia {stone:?}, ferro {iron:?}, osso {bone:?}");
    assert!(wood[0] < wood[2] && wood[0] <= wood[1] && wood[1] <= wood[2], "il ramo grosso regge di più");
    assert!(stone[1] < wood[1] && iron.iter().all(|h| *h > 50.0), "la roccia è fragile, il ferro no");
    // la stessa caduta finisce sempre allo stesso modo, anche se tocca terra a metà di un passo
    for (t, pieces) in [(0.16, 2), (0.32, 2), (0.64, 1)] {
        let all: Vec<usize> = (0..8).map(|k| beam(mat::WOOD_X, t, 3.0 + k as f32 * 0.05)).collect();
        assert!(all.iter().all(|n| *n == pieces), "trave da {t}: {all:?}");
    }
}

/// Mezza tonnellata di roccia cade da quattro metri: chi la riceve si rompe secondo la sua materia.
#[test]
fn chi_viene_colpito_si_rompe_a_modo_suo() {
    let drop = |m: u8, floor: u8| {
        let mut w = empty();
        w.players[0].pos = vec3(30.0, 0.0, 30.0);
        let i = w.add(vec3(-1.6, 0.0, -1.6), 0.0, Grid::build(Vec3::ZERO, vec3(3.2, 0.8, 3.2), 0.08, |_, _| floor));
        let n = w.props[i].body.grid.count;
        let g = Grid::build(Vec3::splat(-0.3), Vec3::splat(0.3), 0.08, |_, _| m);
        w.spawn_chunk(g, Pose::from_translation(vec3(0.0, 5.0, 0.0)), Vec3::ZERO, vec3(0.6, 0.0, 0.3), 0);
        run(&mut w, 1.5);
        (n - w.props[i].body.grid.count, w.chunks.iter().filter(|c| c.body.grid.main() == m).count())
    };
    let floors = [mat::GLASS, mat::PLASTER, mat::STONE, mat::WOOD_X, mat::CONCRETE, mat::IRON];
    let dug = floors.map(|f| drop(mat::ROCK, f).0);
    println!("ROCCIA su vetro, intonaco, mattone, legno, cemento, ferro: cubetti persi {dug:?}");
    assert!(dug[0] > dug[2] && dug[1] >= dug[4] && dug[2] > dug[3] && dug[5] < 6, "{dug:?}");
    // e lo stesso sasso si rompe meno sulla terra che sul cemento
    let glass = drop(mat::GLASS, mat::ROCK);
    println!("VETRO su roccia: persi {}, pezzi di vetro {}", glass.0, glass.1);
}

/// Dodici alberi tagliati insieme in un bosco fitto, uno ogni cinque passi. `heat` = quanto scalda lo scoppio che li taglia.
fn bosco(seed: u32, heat: f32) -> (World, [f64; 3]) {
    use flora::Kind::*;
    let mut w = empty();
    w.players[0].pos = vec3(40.0, 0.0, 40.0);
    let off = |k: u32, s: u32| voxel::hash3(IVec3::new(k as i32, seed as i32, 7), s) - 0.5;
    let spot = |k: u32| vec3((k % 6) as f32 * 3.6 - 9.0 + off(k, 1), -0.3, (k / 6) as f32 * -3.6 + off(k, 2));
    let spots: Vec<Vec3> = (0..36).map(spot).collect();
    for (k, p) in spots.iter().enumerate() {
        w.add(*p, k as f32 + seed as f32, [Beech, Oak, Fir][k % 3].grid(k as u32 + seed));
    }
    let ids: Vec<u32> = w.props.iter().map(|p| p.body.id).collect();
    let mut all = vec![];
    for t in 0..900 {
        if t < 60 && t % 5 == 0 {
            let k = t / 5 * 3;
            let mut out = Out::default();
            for _ in 0..12 {
                for s in [-0.4, 0.0, 0.4] {
                    if let Some(i) = w.props.iter().position(|p| p.body.id == ids[k]) {
                        w.hit_prop(i, spots[k] + vec3(s, 0.9, 0.0), Vec3::NEG_Z, &Shot { heat, ..BLAST }, &mut out);
                    }
                }
            }
            w.absorb(&mut out);
        }
        let c = std::time::Instant::now();
        w.step(&[idle()]);
        all.push(c.elapsed().as_secs_f64() * 1e3);
    }
    let mean = all.iter().sum::<f64>() / all.len() as f64;
    all.sort_by(f64::total_cmp);
    (w, [mean, all[890], all[899]])
}
/// I pezzi svegli, cioè quelli che per la fisica si muovono ancora.
fn restless(w: &World) -> Vec<String> {
    let up = w.chunks.iter().filter(|c| !w.phys.bodies[c.rb].is_sleeping());
    let say = |c: &Chunk| format!("{} cubetti a {:.2} m/s in {:.1}", c.body.grid.count, c.vel.length(), c.body.pose.translation);
    up.map(say).collect()
}
/// Nove boschi diversi: dopo quindici secondi tutto dorme, e gli altri alberi sono ancora in piedi.
#[test]
fn dodici_alberi_insieme() {
    let nine: Vec<u32> = (0..9).collect();
    for few in nine.chunks(3) {
        std::thread::scope(|s| {
            for &seed in few {
                s.spawn(move || {
                    let (w, ms) = bosco(seed, 0.0);
                    let up = w.props.iter().filter(|p| p.body.grid.solid().any(|i| p.body.grid.cell_of(i).y > 20)).count();
                    let moving = restless(&w);
                    println!("BOSCO {seed}: ms medio, 99%, peggiore {ms:.2?}, pezzi {}, in piedi {up}, svegli {moving:?}", w.chunks.len());
                    assert!(moving.len() <= 3, "bosco {seed}: si muovono ancora {moving:?}");
                    assert!(w.chunks.iter().all(|c| c.vel.length() < 1.0), "bosco {seed}: {moving:?}");
                    assert!(up >= 18, "bosco {seed} viene giù come un domino: ne restano {up} su 24");
                });
            }
        });
    }
}
/// Lo stesso bosco preso dal fuoco: gli alberi cadono uno dopo l'altro per un minuto. Alla fine tutto dorme, e nel frattempo
/// nessun pezzo resta piantato nel terreno o ci saltella.
#[test]
fn bosco_che_brucia() {
    let go = |seed: u32| {
        let (mut w, _) = bosco(seed, BLAST.heat);
        let (mut t, mut calm, mut worst) = (900, 0, 0.0f64);
        while t < 12000 && calm < 120 {
            let c = std::time::Instant::now();
            (0..60).for_each(|_| w.step(&[idle()]));
            worst = worst.max(c.elapsed().as_secs_f64() * 1e3 / 60.0);
            t += 60;
            let fire = w.props.iter().any(|p| p.body.grid.burning());
            calm = if fire || restless(&w).len() > 3 { 0 } else { calm + 60 };
        }
        let up = w.props.iter().filter(|p| p.body.grid.solid().any(|i| p.body.grid.cell_of(i).y > 20)).count();
        println!("INCENDIO {seed}: finito dopo {} s, in piedi {up}, pezzi {}, secondo peggiore {worst:.1} ms a passo", t / 60, w.chunks.len());
        assert!(calm >= 120, "bosco {seed}: si muovono ancora {:?}", restless(&w));
        // il mezzo di un pezzo sta dentro il pezzo, non nel vuoto fra due legni lontani
        for c in &w.chunks {
            let b = &w.phys.bodies[c.rb];
            let Some(h) = b.colliders().first() else { continue };
            let (at, room) = (b.center_of_mass(), w.phys.colliders[*h].compute_aabb());
            let gap = at.distance(at.clamp(room.mins, room.maxs));
            assert!(gap < 0.2, "bosco {seed}: baricentro a {gap:.2} m dal suo pezzo, {} cubetti", c.body.grid.count);
        }
    };
    // qualcuno di questi, prima, non si fermava mai: 4, 6, 9, 13, 23, 25
    for few in [0, 4, 6, 9, 13, 25].chunks(3) {
        std::thread::scope(|s| few.iter().for_each(|&seed| _ = s.spawn(move || go(seed))));
    }
}
/// Due legni tenuti insieme solo dalle foglie non sono un pezzo solo.
#[test]
fn le_foglie_non_reggono_due_rami() {
    let g = Grid::build(Vec3::ZERO, vec3(6.0, 0.8, 0.8), 0.1, |p, _| if (1.5..4.5).contains(&p.x) { mat::LEAF } else { mat::WOOD });
    let mut w = empty();
    let mut g = g;
    let all: Vec<usize> = g.solid().collect();
    let mut out = Out::default();
    w.shard(&mut g, &all, Pose::from_translation(vec3(0.0, 3.0, 0.0)), (Vec3::ZERO, Vec3::ZERO), 0, &mut out);
    let wood = |c: &Chunk| c.body.grid.solid().filter(|&i| c.body.grid.cells[i] == mat::WOOD).count();
    assert_eq!(w.chunks.iter().map(wood).collect::<Vec<_>>(), [960, 960]);
}

/// Nel campo le pulci passano senza stenderlo, il Raschiatoio lo falcia davanti a chi lo usa e basta.
#[test]
fn il_raschiatoio_falcia_il_grano() {
    use super::meadow::{CUT, Crop, FLAT, Meadow};
    let (mut w, inp) = armed(Arm::Scraper);
    let n = super::soil::PATCHES;
    w.meadow = Meadow::new(vec![Crop::Wheat as u8; n * n]);
    let me = w.players[0].pos;
    for k in 0..6 {
        w.spawn_flea(me + vec3(k as f32 - 3.0, 0.0, -20.0), 0.0, Mode::Fight);
    }
    w.rouse();
    steps(&mut w, inp, 60);
    assert!(w.meadow.cells.iter().all(|c| c & (FLAT | CUT) == 0), "il campo resta in piedi");
    w.fleas.clear();
    let far = me + vec3(0.0, 1.0, -10.0);
    steps(&mut w, Input { fire: true, ..look(inp, far) }, 60);
    let me = w.players[0].pos;
    let cut: Vec<_> = (0..16).filter(|k| {
        let a = *k as f32 * TAU / 16.0;
        w.meadow.at(me + vec3(-a.sin(), 0.0, -a.cos()) * 1.8) & CUT != 0
    }).collect();
    println!("TAGLIO {cut:?}, girato {}", w.players[0].yaw);
    assert!(w.meadow.at(me + Vec3::NEG_Z * 1.8) & CUT != 0, "davanti è tagliato");
    assert!(w.meadow.at(me + Vec3::Z * 2.2) & CUT == 0, "dietro no");
}

/// Chi si arrampica: nessun posto in alto è al sicuro.
mod scala {
    use super::super::mind::Mind;
    use super::super::voxel::Grid;
    use super::super::flora::Kind;
    use super::super::{Mode, World, prop};
    use super::{check, idle};
    use crate::sim::DT;
    use crate::sim::soil;
    use bevy::math::{Vec3, vec3};

    /// Il punto più alto di una struttura messa in mezzo a un campo vuoto.
    fn stage(g: Grid) -> (World, Vec3) {
        let mut w = World::new(1);
        w.clear();
        w.pack.clear();
        w.fleas.clear();
        let half = (g.dims.as_vec3() * g.size * 0.5 + g.origin).with_y(0.0);
        w.add(-half, 0.0, g);
        let mut top = Vec3::ZERO;
        for i in 0..900 {
            let q = vec3((i % 30) as f32 - 15.0, 0.0, (i / 30) as f32 - 15.0) * 0.4;
            // un posto dove sta in piedi, non la punta di un palo
            let near = [Vec3::ZERO, Vec3::X * 0.3, Vec3::NEG_X * 0.3, Vec3::Z * 0.3, Vec3::NEG_Z * 0.3];
            let high = near.map(|d| w.props[0].floor(q + d, 0.15, -9.0, 60.0).unwrap_or(0.0));
            let y = high.iter().copied().fold(f32::MAX, f32::min);
            if y > top.y + 0.2 {
                top = q.with_y(y);
            }
        }
        w.players[0].pos = top;
        (w, top)
    }
    /// Quanto ci mettono a ferire chi sta lassù, e quanto in alto arrivano.
    fn hunt(name: &str, w: &mut World, at: Vec3, flayed: usize, fleas: usize, secs: f32) -> Option<f32> {
        for k in 0..flayed + fleas {
            let a = k as f32 * 2.4;
            let q = w.soil.on(at + vec3(a.cos(), 0.0, a.sin()) * (13.0 + (k % 3) as f32));
            if k < flayed {
                w.spawn_flayed(q, 0.0, Mode::Fight);
                w.pack.last_mut().unwrap().mind = Mind::sent();
            } else {
                let i = w.spawn_flea(q, 0.0, Mode::Fight);
                w.fleas[i].mind = Mind::sent();
            }
        }
        let (mut first, mut high, mut hung) = (None, 0.0f32, 0);
        for n in 0..(secs / DT) as u32 {
            w.calm = 9.0;
            w.players[0].hp = 100.0;
            // resta lassù qualunque cosa succeda
            (w.players[0].pos, w.players[0].vel) = (at, Vec3::ZERO);
            w.step(&[idle()]);
            for c in w.pack.iter().map(|f| f.center()).chain(w.fleas.iter().filter(|f| !f.held()).map(|f| f.center())) {
                assert!(c.y > -0.3, "{name}: un corpo sotto terra, {c}");
            }
            check(w);
            hung += w.pack.iter().filter(|f| f.grip.on).count() + w.fleas.iter().filter(|f| f.grip.on).count();
            high = w.pack.iter().map(|f| f.pos.y).chain(w.fleas.iter().map(|f| f.pos.y + f.y)).fold(high, f32::max);
            if w.players[0].hp < 100.0 && first.is_none() {
                first = Some(n as f32 * DT);
            }
            for f in &w.pack {
                assert!(f.pos.is_finite() && f.center().y < at.y + 9.0, "{name}: scorticato in {}", f.pos);
            }
            if std::env::var("TRACCIA").is_ok() && n % 60 == 0 {
                let p: Vec<String> = w.pack.iter().map(|f| format!("{:.1?} {} {:?} n{:.1?} ord{} rung{:.1?} st{:.1} v{:.1}", f.pos.to_array(), f.grip.on, f.act, f.grip.n.to_array(), f.order.is_some(), f.rung.map(|r| r.to_array()), f.blocked(), f.vel.length())).collect();
                let q: Vec<String> = w.fleas.iter().map(|f| format!("{:.1?}+{:.1} {} n{:.1?} {:?} j{:.1}", f.pos.to_array(), f.y, f.grip.on, f.grip.n.to_array(), f.goal, f.jam.1)).collect();
                println!("  {:.0}s {p:?} {q:?}", n as f32 * DT);
            }
        }
        println!(
            "SCALA {name} alto {:.1} m, {flayed}+{fleas}: primo morso {first:?}, arrivano a {high:.1} m, appesi in media {:.1}",
            at.y,
            hung as f32 / (secs / DT)
        );
        first
    }
    fn tops() -> Vec<(&'static str, Grid)> {
        let only = std::env::var("SOLO").unwrap_or_default();
        let all = vec![("tettoia", prop::shed()), ("serra", prop::greenhouse()), ("torre", prop::tower()), ("sacchi", prop::sandbox())];
        let all = all.into_iter().chain([
            ("casa", Kind::House(0).grid(0)),
            ("casa alta", Kind::House(4).grid(0)),
            ("fienile", Kind::Barn(0).grid(0)),
            ("campanile", Kind::Belfry(0).grid(0)),
            ("quercia", Kind::Oak.grid(0)),
            ("albero vecchio", Kind::Elder.grid(0)),
            ("masso", Kind::Mossy.grid(0)),
        ]);
        all.into_iter().filter(|a| a.0.contains(&only)).collect()
    }
    /// Ogni struttura per conto suo; `few` giri con branchi diversi, e si guarda in quanti qualcuno arriva a ferirlo.
    fn all_tops(flayed: usize, fleas: usize) {
        let few = std::env::var("GIRI").map_or(2, |s| s.parse().unwrap());
        let done: Vec<(&str, Vec<Option<f32>>)> = std::thread::scope(|s| {
            let each = |(n, g): (&'static str, Grid)| {
                // tra i rami si sale a tentativi
                let secs = if matches!(n, "albero vecchio" | "quercia") { 60.0 } else { 35.0 };
                let one = move |k: u32| {
                    let (mut w, at) = stage(g.clone());
                    // il carattere di ciascuno viene dal suo numero
                    (0..k * 7).for_each(|_| w.spawn_flayed(Vec3::X * 40.0, 0.0, Mode::Dummy));
                    w.pack.clear();
                    hunt(n, &mut w, at, flayed, fleas, secs)
                };
                (n, s.spawn(move || (0..few).map(one).collect()))
            };
            tops().into_iter().map(each).collect::<Vec<_>>().into_iter().map(|(n, j)| (n, j.join().unwrap())).collect()
        });
        for (n, t) in &done {
            let got: Vec<f32> = t.iter().flatten().copied().collect();
            let mean = got.iter().sum::<f32>() / got.len().max(1) as f32;
            println!("TUTTI {n}: {} su {}, in media dopo {mean:.0} s", got.len(), t.len());
        }
        for (n, t) in &done {
            assert!(t.iter().flatten().count() * 2 >= t.len(), "{n}: non ci arrivano, {t:?}");
        }
    }
    /// Chi gioca sta su un tetto: le pulci non ci salgono, e aprono il portale lì sotto.
    #[test]
    fn scala_pulci_no_portale_si() {
        let mut w = super::swarm(8);
        let top = w.players[0].pos + Vec3::Y * 7.0;
        let mut t = 0.0;
        while w.portals.is_empty() && t < 40.0 {
            (w.players[0].pos, w.players[0].vel) = (top, Vec3::ZERO);
            w.step(&[idle()]);
            t += DT;
        }
        println!("SCALA pulci: portale dopo {t:.1} s, vita {}", w.players[0].hp);
        assert!(!w.portals.is_empty() && w.players[0].hp == 100.0);
    }
    #[test]
    fn scala_scorticati() {
        all_tops(4, 0);
    }
    /// Dal fondo di una buca dalle pareti a picco escono da ogni parte, senza cercare la rampa.
    #[test]
    fn scala_buca() {
        for (flayed, fleas) in [(4, 0)] {
            let mut w = World::new(1);
            w.clear();
            w.pack.clear();
            w.fleas.clear();
            let at = bevy::math::vec2(30.0, 0.0);
            w.soil.dig(&[soil::Dig::Room { at, r: 9.0, deep: 6.0 }], |_| true);
            // chi gioca sta sul bordo, loro in mezzo
            let me = w.soil.on(vec3(16.0, 0.0, 0.0));
            w.players[0].pos = me;
            for k in 0..flayed + fleas {
                let q = w.soil.on(vec3(30.0 + (k as f32 * 2.4).cos() * 3.0, 0.0, (k as f32 * 2.4).sin() * 3.0));
                if k < flayed {
                    w.spawn_flayed(q, 0.0, Mode::Fight);
                    w.pack.last_mut().unwrap().mind = Mind::sent();
                } else {
                    let i = w.spawn_flea(q, 0.0, Mode::Fight);
                    w.fleas[i].mind = Mind::sent();
                }
            }
            let low = w.soil.at(vec3(30.0, 0.0, 0.0));
            assert!(me.y - low > 4.0, "buca di {:.1} m", me.y - low);
            let mut first = None;
            for n in 0..(25.0 / DT) as u32 {
                w.players[0].hp = 100.0;
                (w.players[0].pos, w.players[0].vel) = (me, Vec3::ZERO);
                w.step(&[idle()]);
                check(&w);
                if w.players[0].hp < 100.0 && first.is_none() {
                    first = Some(n as f32 * DT);
                }
            }
            println!("SCALA buca {flayed}+{fleas}: primo morso {first:?}");
            assert!(first.is_some(), "restano nella buca");
        }
    }
    /// Un colpo forte a chi sta appeso lo stacca, e la caduta gli costa.
    #[test]
    fn scala_cade() {
        let (mut w, at) = stage(Kind::Belfry(0).grid(0));
        for k in 0..4 {
            let a = k as f32 * 1.57 + 0.4;
            w.spawn_flayed(at.with_y(0.0) + vec3(a.cos(), 0.0, a.sin()) * 8.0, 0.0, Mode::Fight);
            w.pack.last_mut().unwrap().mind = Mind::sent();
        }
        let (mut shot, mut fell) = (vec![], 0);
        for _ in 0..(40.0 / DT) as u32 {
            w.players[0].hp = 100.0;
            (w.players[0].pos, w.players[0].vel) = (at, Vec3::ZERO);
            w.step(&[idle()]);
            check(&w);
            for f in &mut w.pack {
                if f.grip.wall() && f.pos.y > 8.0 && !shot.iter().any(|s: &(u32, f32)| s.0 == f.id) {
                    shot.push((f.id, f.pool));
                    let n = f.grip.n;
                    f.shove(n * 4.0);
                }
            }
            for f in w.pack.iter().filter(|f| !f.grip.on && !f.airborne()) {
                if let Some(k) = shot.iter().position(|s| s.0 == f.id && s.1 > 0.0) {
                    assert!(f.pool < shot[k].1 - 0.1, "la caduta non gli costa niente");
                    shot[k].1 = 0.0;
                    fell += 1;
                }
            }
        }
        let gone = shot.iter().filter(|s| s.1 > 0.0 && !w.pack.iter().any(|f| f.id == s.0)).count();
        println!("SCALA cade: colpiti {}, a terra {fell}, morti di caduta {gone}", shot.len());
        assert!(!shot.is_empty() && fell + gone >= shot.len().min(2));
    }
    /// Sulla mappa vera: chi gioca si mette nei punti più alti attorno a sé, e aspetta. A mano: BIOMA=0..2.
    #[test]
    #[ignore = "lenta: genera una mappa intera"]
    fn scala_mappa() {
        let b = std::env::var("BIOMA").map_or(2, |s| s.parse().unwrap());
        let zone = crate::sim::shift::Zone::of(3, crate::sim::scape::Biome::ALL[b]);
        let mut w = World::shift(zone, 1, &Default::default()).unwrap();
        let from = w.players[0].pos;
        // i posti più alti dove si sta in piedi, lontani tra loro
        let mut spots: Vec<(f32, Vec3)> = vec![];
        for i in 0..160 * 160 {
            let q = from + vec3((i % 160) as f32 - 80.0, 0.0, (i / 160) as f32 - 80.0) * 1.5;
            let g = w.soil.at(q);
            let up = w.props.near(q, 0.3).filter(|p| !p.low).filter_map(|p| p.floor(q.with_y(g), 0.3, 0.0, 30.0));
            let y = up.fold(g, f32::max);
            spots.push((y - g, q.with_y(y)));
        }
        spots.sort_by(|a, b| b.0.total_cmp(&a.0));
        let mut picks: Vec<Vec3> = vec![];
        for (h, p) in &spots {
            if *h > 1.5 && crate::sim::gloom::depth(bevy::math::vec2(p.x, p.z)) < -30.0 && picks.len() < 24 && picks.iter().all(|q| q.distance(*p) > 14.0) {
                picks.push(*p);
            }
        }
        // e le cime dei pendii più ripidi
        let mut steep: Vec<(f32, Vec3)> = spots
            .iter()
            .filter(|s| s.0 < 0.1 && crate::sim::gloom::depth(bevy::math::vec2(s.1.x, s.1.z)) < -30.0)
            .map(|s| ((0..8).map(|k| s.1.y - w.soil.at(s.1 + bevy::math::Quat::from_rotation_y(k as f32 * 0.785) * Vec3::X * 5.0)).fold(0.0, f32::max), s.1))
            .collect();
        steep.sort_by(|a, b| b.0.total_cmp(&a.0));
        picks.extend(steep.iter().step_by(40).take(8).map(|s| s.1));
        let (mut bad, all) = (0, picks.len());
        for at in picks {
            w.pack.clear();
            w.fleas.clear();
            w.hoard.clear();
            w.otri.clear();
            for _ in 0..40 {
                (w.players[0].pos, w.players[0].vel, w.players[0].hp) = (at, Vec3::ZERO, 100.0);
                w.step(&[idle()]);
            }
            w.pack.clear();
            w.fleas.clear();
            let (mut first, mut spent, mut worst) = (None, 0.0f64, 0.0f64);
            for k in 0..24 {
                let a = k as f32 * 2.4;
                let q = w.soil.on(at + vec3(a.cos(), 0.0, a.sin()) * (18.0 + (k % 5) as f32));
                if k < 6 {
                    w.spawn_flayed(q, 0.0, Mode::Fight);
                    w.pack.last_mut().unwrap().mind = Mind::sent();
                } else {
                    let i = w.spawn_flea(q, 0.0, Mode::Fight);
                    w.fleas[i].mind = Mind::sent();
                }
            }
            for n in 0..(30.0 / DT) as u32 {
                (w.players[0].pos, w.players[0].vel, w.players[0].hp) = (at, Vec3::ZERO, 100.0);
                let t = std::time::Instant::now();
                w.step(&[idle()]);
                let t = t.elapsed().as_secs_f64() * 1000.0;
                (spent, worst) = (spent + t, worst.max(t));
                if w.players[0].hp < 100.0 {
                    first = Some(n as f32 * DT);
                    break;
                }
            }
            bad += first.is_none() as usize;
            let near = w.pack.iter().map(|f| f.pos).chain(w.fleas.iter().map(|f| f.pos)).map(|p| p.distance(at)).fold(99.0, f32::min);
            println!(
                "MAPPA {at:.1} alto {:.1} su {}: morso {first:?}, il piu vicino a {near:.1}, {:.2} ms a passo, massimo {worst:.1}",
                at.y - w.soil.at(at),
                w.props.near(at, 0.4).map(|p| p.body.grid.main().to_string()).collect::<Vec<_>>().join(","),
                spent / (first.unwrap_or(30.0) / DT).max(1.0) as f64
            );
        }
        println!("MAPPA non raggiunti {bad} su {all}");
    }
}

/// Il suolo visto dall'alto senza aprire il gioco: rilievo e cause. `POSE=cartella BIOMA=n SEME=n`.
#[test]
#[ignore]
fn vedi_suolo() {
    let var = |k: &str| std::env::var(k).ok().and_then(|v| v.parse().ok());
    let dir = std::env::var("POSE").unwrap_or("/tmp/suolo".into());
    std::fs::create_dir_all(&dir).unwrap();
    for b in 0..3 {
        if var("BIOMA").is_some_and(|k: usize| k != b) {
            continue;
        }
        let zone = shift::Zone::of(var("SEME").unwrap_or(3) as u32, scape::Biome::ALL[b]);
        let mut s = soil::Soil::default();
        let t = std::time::Instant::now();
        let (plan, crop) = zone.shape(&mut s);
        println!("{:?}: {:.2} s, {} cose, bosco {:.2}", zone.biome, t.elapsed().as_secs_f32(), plan.items.len(), (0..10000).filter(|k| zone.cover.wood((bevy::math::vec2((k % 100) as f32, (k / 100) as f32) / 50.0 - 1.0) * gloom::LINE) > 0.5).count() as f32 / 10000.0);
        let n = erode::CAUSES;
        let (mut shade, mut why) = (vec![], vec![]);
        let play: Vec<Vec3> = (0..n * n / 16).map(|i| vec3((i % (n / 4) * 4) as f32 - soil::HALF, 0.0, (i / (n / 4) * 4) as f32 - soil::HALF)).filter(|p| gloom::depth(bevy::math::vec2(p.x, p.z)) < 0.0).collect();
        let mut tall: Vec<f32> = play.iter().map(|p| s.at(*p)).collect();
        tall.sort_by(f32::total_cmp);
        let part = |k: f32| tall[(k * (tall.len() - 1) as f32) as usize];
        let hill = play.iter().map(|p| { let near = (0..16).map(|k| s.at(*p + bevy::math::Quat::from_rotation_y(k as f32 * 0.3927) * Vec3::X * if k % 2 == 0 { 60.0 } else { 30.0 })); let (a, b) = near.fold((f32::MAX, f32::MIN), |a, h| (a.0.min(h), a.1.max(h))); b - a });
        let pend = play.iter().map(|p| s.slope(*p).length()).sum::<f32>() / play.len() as f32;
        println!("quote: min {:.1} 10% {:.1} media {:.1} 90% {:.1} max {:.1}; dislivello entro 60 m: {:.1}; pendenza media {pend:.2}", tall[0], part(0.1), part(0.5), part(0.9), part(1.0), hill.sum::<f32>() / play.len() as f32);
        let mut steep = 0;
        for i in 0..n * n {
            let p = vec3((i % n) as f32 + 0.5 - soil::HALF, 0.0, (i / n) as f32 + 0.5 - soil::HALF);
            let g = s.slope(p);
            steep += (g.length() > soil::STEEP) as usize;
            let l = 0.62 - 0.45 * (g.x + g.z);
            let h = 0.62 + 0.013 * s.at(p);
            let grown = crop[(i % n) * 2 + (i / n) * 2 * soil::PATCHES] & 15 != 0;
            let tint = match s.skin(p) {
                m if m == voxel::mat::WATER => [0.3, 0.5, 1.0],
                m if m == voxel::mat::TRACK || m == voxel::mat::COBBLE => [1.0, 0.85, 0.6],
                _ if grown => [0.75, 1.0, 0.65],
                _ => [0.9; 3],
            };
            shade.extend(tint.map(|c| (c * l * h * 255.0).clamp(0.0, 255.0) as u8));
            let c = s.cause[i];
            why.extend([c[1], c[3].max(c[2] / 3), c[0]].map(|v| (v as f32 * 0.7 + 70.0 * l) as u8));
        }
        println!("troppo ripido: {:.3}%", steep as f32 * 100.0 / (n * n) as f32);
        // case bianche, alberi scuri, nidi rossi
        for i in &plan.items {
            let r = if i.kind.solid() { i.kind.plot().0.max(i.kind.plot().1) * 0.45 } else { 1.8 };
            let c = if i.kind.solid() && r > 1.6 { [250, 240, 235] } else { [25, 60, 30] };
            for k in 0..((2.0 * r) as i32 + 1).pow(2) {
                let w = (2.0 * r) as i32 + 1;
                let q = i.at + bevy::math::vec2((k % w) as f32 - r, (k / w) as f32 - r) + soil::HALF;
                if q.min_element() >= 0.0 && q.max_element() < n as f32 {
                    let j = (q.x as usize + q.y as usize * n) * 3;
                    shade[j..j + 3].copy_from_slice(&c);
                }
            }
        }
        for s in &zone.nests {
            for (at, r) in shift::footprint(s) {
                for k in 0..(r * 14.0) as i32 {
                    let q = at + Vec2::from_angle(k as f32 * 2.4) * r * (k as f32 / (r * 14.0)).sqrt() + soil::HALF;
                    let j = (q.x as usize + q.y as usize * n) * 3;
                    shade[j..j + 3].copy_from_slice(&[220, 40, 30]);
                }
            }
        }
        for (name, px) in [("rilievo", shade), ("cause", why)] {
            let mut out = format!("P6 {n} {n} 255\n").into_bytes();
            out.extend(px);
            std::fs::write(format!("{dir}/{b}-{name}.ppm"), out).unwrap();
        }
    }
}

/// Tante case di tante zone: ognuna sta in piedi com'è disegnata, senza che si debba togliere quasi niente, ed è diversa.
#[test]
fn case_sempre_diverse_reggono() {
    let kinds: Vec<_> = (0..16u32).flat_map(|z| (0..14).map(move |n| home::house(z * 977 + 3, n)).chain((0..3).map(move |n| home::farm(z * 977 + 3, n)))).collect();
    let only = std::env::var("CASA").ok();
    let kinds: Vec<_> = kinds.into_iter().filter(|k| only.as_ref().is_none_or(|o| o.split(',').any(|o| format!("{k:?}").contains(o)))).collect();
    let next = std::sync::atomic::AtomicUsize::new(0);
    let bad = std::sync::Mutex::new(vec![]);
    let forms = std::sync::Mutex::new(std::collections::HashSet::new());
    let most = std::sync::Mutex::new((0.0f32, 0usize, std::time::Duration::ZERO));
    std::thread::scope(|s| {
        for _ in 0..4 {
            s.spawn(|| {
                while let Some(k) = kinds.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
                    let d = k.home().unwrap();
                    let t = std::time::Instant::now();
                    let raw = d.grid();
                    let whole = raw.count;
                    let g = k.grid(0);
                    let took = t.elapsed();
                    let lost = 1.0 - g.count as f32 / whole as f32;
                    let cut = g.solid().filter(|&i| {
                        let c = g.cell_of(i);
                        c.x == 0 || c.z == 0 || c.x == g.dims.x - 1 || c.z == g.dims.z - 1 || c.y == g.dims.y - 1
                    });
                    let cut = cut.count();
                    let c = prop::Prop::new(0, Vec3::ZERO, 0.0, g.clone()).check();
                    let doors = d.holes.iter().filter(|h| matches!(h.cut, home::Cut::Door | home::Cut::Gate)).count();
                    let limit = if d.fall.is_some() { 0.065 } else { 0.02 };
                    if lost > limit || cut > 0 || !c.loose.is_empty() || !c.crushed.is_empty() || doors == 0 {
                        let spot = |it: &mut dyn Iterator<Item = usize>| {
                            let (mut lo, mut hi, mut what) = (Vec3::MAX, Vec3::MIN, std::collections::BTreeMap::new());
                            it.for_each(|i| {
                                let p = g.origin + (g.cell_of(i).as_vec3() + 0.5) * g.size;
                                (lo, hi) = (lo.min(p), hi.max(p));
                                *what.entry(raw.cells[i]).or_insert(0) += 1;
                            });
                            format!("{lo:.1} {hi:.1} {what:?}")
                        };
                        let gone = spot(&mut raw.solid().filter(|&i| g.cells[i] == 0));
                        let press = spot(&mut c.crushed.iter().copied());
                        bad.lock().unwrap().push(format!("  tolti {gone}\n  schiacciati {press}\n{k:?}: persi {:.1}%, al limite {cut}, sciolti {}, schiacciati {}, porte {doors}, crollata {}, {:?}", lost * 100.0, c.loose.len(), c.crushed.len(), d.fall.is_some(), d.wings));
                    }
                    forms.lock().unwrap().insert((g.dims, g.count));
                    let mut m = most.lock().unwrap();
                    *m = (m.0.max(lost), m.1.max(g.count), m.2.max(took));
                }
            });
        }
    });
    let bad = bad.into_inner().unwrap();
    println!("CASE {} progetti, {} forme, {:?}", kinds.len(), forms.lock().unwrap().len(), most.lock().unwrap());
    bad.iter().for_each(|b| println!("{b}"));
    assert!(bad.is_empty(), "{} su {}", bad.len(), kinds.len());
    assert!(forms.into_inner().unwrap().len() * 100 >= kinds.len() * 99);
}

/// Chiese, campanili e fienili di tante zone: niente che cada da solo, e poco da togliere.
#[test]
fn chiese_e_fienili_sempre_diversi_reggono() {
    use flora::Kind::*;
    let kinds: Vec<_> = (0..24u32).flat_map(|n| [Church(n * 37), Belfry(n * 37), Barn(n * 37)]).collect();
    let next = std::sync::atomic::AtomicUsize::new(0);
    let bad = std::sync::Mutex::new(vec![]);
    std::thread::scope(|s| {
        for _ in 0..4 {
            s.spawn(|| {
                while let Some(k) = kinds.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
                    let (raw, plan) = match *k {
                        Church(n) => (parish::Church::of(n).grid(), format!("{:?}", parish::Church::of(n))),
                        Belfry(n) => (parish::Belfry::of(n).grid(), format!("{:?}", parish::Belfry::of(n))),
                        Barn(n) => (parish::Barn::of(n).grid(), format!("{:?}", parish::Barn::of(n))),
                        _ => unreachable!(),
                    };
                    let g = lair::sound(raw.clone());
                    if let Belfry(n) = *k {
                        let brass = |g: &Grid| g.solid().filter(|&i| g.cells[i] == mat::IRON && (g.origin.y + g.cell_of(i).y as f32 * 0.25 - 19.7 - parish::Belfry::of(n).lift()).abs() < 1.3).count();
                        if brass(&g) * 10 < brass(&raw) * 8 {
                            bad.lock().unwrap().push(format!("BRUTTO il campanile {n} perde la campana: {} di {}", brass(&g), brass(&raw)));
                        }
                    }
                    let c = prop::Prop::new(0, Vec3::ZERO, 0.0, g.clone()).check();
                    let lost = 1.0 - g.count as f32 / raw.count as f32;
                    let cut = g.solid().filter(|&i| {
                        let c = g.cell_of(i);
                        c.x == 0 || c.z == 0 || c.x == g.dims.x - 1 || c.z == g.dims.z - 1 || c.y == g.dims.y - 1
                    });
                    let cut = cut.count();
                    if lost > 0.027 || c.crushed.len() + c.loose.len() > 0 || cut > 0 {
                        let (mut lo, mut hi, mut what) = (Vec3::MAX, Vec3::MIN, std::collections::BTreeMap::new());
                        raw.solid().filter(|&i| g.cells[i] == 0).chain(c.crushed.iter().copied()).for_each(|i| {
                            let p = g.origin + (g.cell_of(i).as_vec3() + 0.5) * g.size;
                            (lo, hi) = (lo.min(p), hi.max(p));
                            *what.entry(raw.cells[i]).or_insert(0) += 1;
                        });
                        bad.lock().unwrap().push(format!("BRUTTO persi {:.1}% al limite {cut} sciolti {} schiacciati {} {lo:.1} {hi:.1} {what:?} {plan}", lost * 100.0, c.loose.len(), c.crushed.len()));
                    }
                }
            });
        }
    });
    let bad = bad.into_inner().unwrap();
    bad.iter().for_each(|b| println!("{b}"));
    assert!(bad.is_empty(), "{} su {}", bad.len(), kinds.len());
}

/// Quante case diverse ha ogni zona, e quante volte torna la stessa.
#[test]
#[ignore = "solo misura"]
fn conta_le_case() {
    use scape::Biome;
    use shift::Zone;
    for (seed, biome) in (0..6).flat_map(|s| Biome::ALL.map(|b| (s, b))) {
        let (plan, _) = Zone::of(seed, biome).shape(&mut World::new(1).soil);
        let own: Vec<_> = plan.items.iter().filter(|i| i.kind.own()).map(|i| i.kind).collect();
        let once: std::collections::HashSet<_> = own.iter().copied().collect();
        let farms = once.iter().filter(|k| matches!(k, flora::Kind::Farm(_))).count();
        println!("ZONA {biome:?} {seed}: {} edifici, {} diversi, di cui cascine {farms}", own.len(), once.len());
    }
}

/// L'aquilone: vola, avvisa, aggancia, tira, e ogni pezzo perso lo cambia.
mod kiting {
    use super::super::kiting::{AIM, Act, Hit};
    use super::super::*;

    fn prairie() -> World {
        let mut w = World::new(1);
        w.clear();
        w.pack.clear();
        w.fleas.clear();
        w.players[0].pos = vec3(0.0, 0.0, 8.0);
        w
    }
    /// Uno già in caccia, pronto a tirare.
    fn hunter() -> World {
        let mut w = prairie();
        w.spawn_kite(vec3(0.0, 0.0, -12.0), Mode::Fight);
        w.kites[0].act = Act::Circle;
        w.kites[0].rest = 0.0;
        w
    }
    fn until(w: &mut World, secs: f32, inp: Input, ok: impl Fn(&World) -> bool) -> f32 {
        let mut t = 0.0;
        while t < secs && !ok(w) {
            w.step(&[inp]);
            t += DT;
        }
        assert!(ok(w), "in {secs} s non succede: {:?}", w.kites.first().map(|k| (k.act, k.pos, k.t, k.rest, k.lift())));
        t
    }
    fn hit(w: &mut World, bit: Hit, at: Vec3, shot: &Shot) {
        let mut out = Out::default();
        let mut rng = Rng::new(3);
        w.kites[0].damage(bit, at, Vec3::Y, shot, &mut rng, &mut out);
        w.queue.extend(out.groups);
    }
    fn wing(w: &World, k: usize, s: f32) -> Vec3 {
        w.kites[0].on_wing(k, s)
    }

    #[test]
    fn aquilone_sta_in_quota_e_gira() {
        let mut w = prairie();
        w.spawn_kite(vec3(0.0, 0.0, -14.0), Mode::Fight);
        until(&mut w, 5.0, Input::default(), |w| w.kites[0].awake());
        let (mut low, mut top, mut near, mut far) = (f32::MAX, 0.0f32, f32::MAX, 0.0f32);
        // non gira come su un binario: ogni pochi secondi cambia quota, passo e inclinazione
        let (mut still, mut dull, mut fast, mut lean, mut jerk) = ((0.0, 0.0), 0.0f32, (f32::MAX, 0.0f32), 0.0f32, 0.0f32);
        for i in 0..3600 {
            w.kites[0].rest = 5.0;
            let was = w.kites[0].vel;
            w.step(&[Input::default()]);
            if i > 200 {
                let k = &w.kites[0];
                (low, top) = (low.min(k.pos.y), top.max(k.pos.y));
                let d = (k.pos - w.players[0].pos).with_y(0.0).length();
                (near, far) = (near.min(d), far.max(d));
                fast = (fast.0.min(k.vel.length()), fast.1.max(k.vel.length()));
                lean = lean.max(k.bank().abs());
                jerk = jerk.max(k.vel.distance(was) / DT);
                still = if (k.pos.y - still.1 as f32).abs() < 1.2 { (still.0 + DT, still.1) } else { (0.0, k.pos.y) };
                dull = dull.max(still.0);
            }
        }
        println!("AQUILONE quota {low:.1}-{top:.1}, distanza {near:.1}-{far:.1}, passo {:.1}-{:.1}, piega {lean:.2}, alla stessa quota al massimo {dull:.1} s, strappo {jerk:.0}", fast.0, fast.1);
        assert!(low > 4.5 && top < 19.0 && near > 7.0 && far < 40.0, "{low} {top} {near} {far}");
        assert!(top - low > 5.0 && fast.1 > 1.8 * fast.0 && lean > 0.7 && dull < 4.0 && jerk < 90.0);
        assert!(w.kites[0].lift() > 0.99 && w.kites[0].broken == [false; 4]);
    }
    /// La coda è viva: la punta spazia per metri attorno al corpo, e lo fa senza scatti.
    #[test]
    fn aquilone_muove_la_coda() {
        let mut w = prairie();
        w.spawn_kite(vec3(0.0, 0.0, -14.0), Mode::Fight);
        until(&mut w, 5.0, Input::default(), |w| w.kites[0].awake());
        let (mut lo, mut hi, mut jerk, mut fast, mut path) = (Vec3::MAX, Vec3::MIN, 0.0f32, 0.0f32, 0.0f32);
        let (mut was, mut vel) = (None::<Vec3>, Vec3::ZERO);
        for i in 0..2400 {
            w.kites[0].rest = 5.0;
            w.step(&[Input::default()]);
            let tip = w.kites[0].lash_tip().unwrap();
            if let (Some(old), true) = (was, i > 60) {
                let now = (tip - old) / DT;
                (lo, hi) = (lo.min(tip), hi.max(tip));
                path += (tip - old).length();
                fast = fast.max(now.length());
                if i > 62 {
                    jerk = jerk.max((now - vel).length());
                }
                vel = now;
            }
            was = Some(tip);
        }
        println!("AQUILONE coda: la punta spazia {:.1?} m, fa {:.1} m al secondo, al massimo {fast:.1}, strappo {jerk:.1} m/s in un istante", (hi - lo).to_array(), path / 39.0);
        assert!((hi - lo).x > 2.0 && (hi - lo).y > 1.2 && jerk < 10.0);
    }
    #[test]
    fn aquilone_avvisa_poi_aggancia_chi_sta_fermo() {
        let mut w = hunter();
        until(&mut w, 3.0, Input::default(), |w| w.kites[0].act == Act::Aim);
        let t = until(&mut w, 3.0, Input::default(), |w| matches!(w.kites[0].act, Act::Throw(_)));
        assert!(t > AIM * 0.9, "l'avviso dura: {t}");
        until(&mut w, 2.0, Input::default(), |w| w.kites[0].act == Act::Hook(0));
        let from = w.players[0].pos;
        until(&mut w, 9.0, Input::default(), |w| w.kites[0].act == Act::Wind);
        let p = &w.players[0];
        println!("AGGANCIATO trascinato di {:.1} m, vita {:.0}", (p.pos - from).length(), p.hp);
        assert!((p.pos - from).length() > 2.0 && p.hp > 60.0);
        until(&mut w, 6.0, Input::default(), |w| w.kites[0].act == Act::Circle);
        assert!(w.kites[0].rest > 7.0, "poi lascia respirare");
    }
    #[test]
    fn aquilone_si_schiva_cambiando_passo() {
        let mut w = hunter();
        until(&mut w, 6.0, Input::default(), |w| matches!(w.kites[0].act, Act::Throw(_)));
        let mv = bevy::math::Vec2::new(1.0, 0.0);
        w.step(&[Input { mv, dash: true, ..Input::default() }]);
        let inp = Input { mv, ..Input::default() };
        until(&mut w, 2.0, inp, |w| matches!(w.kites[0].act, Act::Stuck | Act::Wind | Act::Hook(_)));
        assert!(w.kites[0].act != Act::Hook(0) && w.players[0].hp > 99.0, "{:?}", w.kites[0].act);
    }
    #[test]
    fn aquilone_tagliato_il_tendine_ti_lascia() {
        let mut w = hunter();
        until(&mut w, 8.0, Input::default(), |w| w.kites[0].act == Act::Hook(0));
        // si spara verso un punto del tendine
        let (a, b) = (w.players[0].pos + Vec3::Y * 1.15, w.kites[0].lips());
        let side = (b - a).cross(Vec3::Y).normalize() * 3.0;
        let d = (w.kites[0].on_line(0.6) - (a + side)).normalize();
        let (.., m) = w.raycast(a + side, d, 20.0);
        let found = w.kites[0].raycast(a + side, d, 20.0);
        assert!(matches!(found, Some((_, Hit::Line, ..))), "il tendine si prende: {:?} {m}", found.map(|f| f.1));
        for _ in 0..2 {
            hit(&mut w, Hit::Line, a.lerp(b, 0.4), &BURST);
        }
        assert!(w.kites[0].act == Act::Reel && w.kites[0].grown == 0.0);
        until(&mut w, 3.0, Input::default(), |w| w.kites[0].act == Act::Circle);
        for _ in 0..240 {
            w.kites[0].rest = -1.0;
            w.step(&[Input::default()]);
            assert!(!w.kites[0].out(), "senza dente non tira");
        }
    }
    #[test]
    fn aquilone_bucato_scende_e_con_la_stecca_rotta_cade() {
        let mut w = hunter();
        w.kites[0].rest = 99.0;
        (0..300).for_each(|_| w.step(&[Input::default()]));
        let mean = |w: &mut World| (0..360).map(|_| { w.kites[0].rest = 9.0; w.step(&[Input::default()]); w.kites[0].pos.y }).sum::<f32>() / 360.0;
        let was = mean(&mut w);
        let mut n = 0;
        while w.kites[0].lift() > 0.80 && n < 80 {
            let k = n % 4;
            let at = w.kites[0].on_skin(k, 0.55 + 0.1 * (n / 4 % 4) as f32, (0.15 + 0.31 * (n / 4) as f32).fract());
            hit(&mut w, Hit::Wing(k), at, &BURST);
            n += 1;
        }
        let k = &w.kites[0];
        let sails = [0, 1, 2, 3].map(|n| k.sail(n));
        assert!(k.broken == [false; 4] && k.alive, "{n} colpi, {:?} {sails:?} {}", k.broken, k.pool);
        (0..240).for_each(|_| w.step(&[Input::default()]));
        let now = mean(&mut w);
        println!("PELLE {n} colpi, regge {:.2}, quota {was:.1} -> {now:.1}, vita {:.2}", w.kites[0].lift(), w.kites[0].pool);
        assert!(now < was - 2.0, "deve scendere: {was} {now}");
        // la stecca
        let mut n = 0;
        while !w.kites[0].broken[0] && n < 30 {
            let at = wing(&w, 0, 0.35);
            hit(&mut w, Hit::Wing(0), at, &BURST);
            n += 1;
        }
        println!("STECCA {n} colpi");
        assert!((2..15).contains(&n));
        w.step(&[Input::default()]);
        assert!(w.kites[0].act == Act::Fall);
        until(&mut w, 6.0, Input::default(), |w| w.kites[0].grounded());
        let from = (w.kites[0].pos - w.players[0].pos).with_y(0.0).length();
        (0..480).for_each(|_| w.step(&[Input::default()]));
        let to = (w.kites[0].pos - w.players[0].pos).with_y(0.0).length();
        println!("A TERRA da {from:.1} a {to:.1} m, vita di chi gioca {:.0}", w.players[0].hp);
        assert!(to < from - 3.0 || to < 2.5, "striscia verso chi gioca: {from} {to}");
    }
    #[test]
    fn aquilone_senza_rocchetto_si_butta() {
        let mut w = hunter();
        for _ in 0..3 {
            let at = w.kites[0].pos;
            hit(&mut w, Hit::Drum, at, &SLUG);
            w.step(&[Input::default()]);
        }
        assert!(w.kites[0].alive);
        until(&mut w, 8.0, Input::default(), |w| matches!(w.kites[0].act, Act::Swoop(_)));
        until(&mut w, 40.0, Input::default(), |w| w.players[0].hp < 95.0);
    }
    #[test]
    fn aquilone_muore_intero_e_di_sale_va_in_pezzi() {
        let mut w = hunter();
        let mut n = 0;
        while w.kites.first().is_some_and(|k| k.alive) {
            let at = w.kites[0].pos;
            hit(&mut w, Hit::Trunk, at, &BURST);
            n += 1;
        }
        println!("TRONCO {n} colpi");
        assert!((12..25).contains(&n));
        (0..300).for_each(|_| w.step(&[Input::default()]));
        assert!(w.kites.is_empty() && !w.chunks.is_empty());
        let low = w.chunks.iter().map(|c| c.body.pose.translation.y).fold(f32::MAX, f32::min);
        assert!(low > -1.0 && low < 1.5, "il corpo è a terra: {low}");
        let mut w = hunter();
        w.kites[0].petrify(6.0, &mut Out::default());
        until(&mut w, 5.0, Input::default(), |w| w.kites.is_empty());
    }
    #[test]
    fn aquilone_non_pesa() {
        let mut w = hunter();
        (0..60).for_each(|_| w.step(&[Input::default()]));
        let time = |w: &mut World| {
            let t = std::time::Instant::now();
            (0..400).for_each(|_| w.step(&[Input::default()]));
            t.elapsed().as_secs_f32() / 400.0 * 1000.0
        };
        let with = time(&mut w);
        w.kites.clear();
        let without = time(&mut w);
        println!("PASSO con {with:.3} ms, senza {without:.3} ms");
        assert!(with - without < 1.0);
    }
}

/// La Macina: rotola, si apre, si richiude, e i due modi di ucciderla.
mod wheel {
    use super::super::wheel::{Act, End, Hit};
    use super::super::*;

    fn field(far: f32) -> World {
        let mut w = World::new(1);
        w.clear();
        w.pack.clear();
        w.fleas.clear();
        w.players[0].pos = w.soil.on(Vec3::ZERO);
        w.spawn_wheel(vec3(0.0, 0.0, far), Mode::Fight);
        w
    }
    fn until(w: &mut World, secs: f32, ok: impl Fn(&World) -> bool) -> f32 {
        let mut t = 0.0;
        while t < secs && !ok(w) {
            // qui si guarda lei: chi gioca non muore
            w.players[0].hp = 100.0;
            w.step(&[Input::default()]);
            for b in w.wheels.iter().flat_map(|m| m.bodies()) {
                assert!(b.pose.translation.is_finite() && b.pose.rotation.is_normalized(), "posa rotta");
            }
            t += DT;
        }
        assert!(ok(w), "in {secs} s non succede: {:?}", w.wheels.first().map(|m| (m.act, m.t, m.pos, m.gut)));
        t
    }
    fn act(a: Act) -> impl Fn(&World) -> bool {
        move |w| w.wheels.first().is_some_and(|m| m.act == a)
    }
    fn hit(w: &mut World, bit: Hit, at: Vec3, n: usize) {
        let (mut out, mut rng) = (Out::default(), Rng::new(3));
        for _ in 0..n {
            w.wheels[0].damage(bit, at, Vec3::X, &BURST, &mut rng, &mut out);
        }
        w.queue.extend(out.groups);
        w.ev.extend(out.ev);
    }
    /// Le toglie tutti i nodi.
    fn open(w: &mut World) {
        for n in 0..3 {
            let at = w.wheels[0].on_knot(n, 0);
            hit(w, Hit::Knot(n), at, 100);
        }
    }
    /// Quanto salta al massimo una vertebra da un passo all'altro.
    fn jump(w: &World) -> f32 {
        // il budello no: allungandosi cambia numero di pezzi
        let spine = w.wheels[0].bodies().take(17 + 30 + 6 + 3);
        spine.map(|b| b.pose.translation.distance(b.prev.translation)).fold(0.0, f32::max)
    }

    #[test]
    fn macina_travolge_chi_sta_fermo() {
        let mut w = field(-45.0);
        for _ in 0..4 {
            w.spawn_flea(vec3(0.0, 0.0, -22.0), 0.0, Mode::Dummy);
        }
        let t = until(&mut w, 14.0, |w| w.players[0].hp < 80.0);
        println!("MACINA arriva in {t:.1} s, a {:.1} m/s, ne ha travolti {}", w.wheels[0].speed, w.wheels[0].eaten);
        assert!(t > 3.0, "troppo di sorpresa");
        assert!(w.wheels[0].eaten > 0);
        let foot = w.wheels[0].pos.y - w.soil.at(w.wheels[0].pos);
        assert!((3.0..6.0).contains(&foot), "quota {foot}");
    }
    #[test]
    fn macina_si_schiva_di_lato() {
        let mut w = field(-45.0);
        until(&mut w, 14.0, |w| w.wheels[0].pos.z > -9.0);
        w.players[0].pos = w.soil.on(vec3(5.0, 0.0, 0.0));
        let mut worst = 100.0f32;
        for _ in 0..180 {
            w.step(&[Input::default()]);
            worst = worst.min(w.players[0].hp);
        }
        assert!(worst > 99.0, "colpito lo stesso: {worst}");
        until(&mut w, 25.0, |w| w.players[0].hp < 80.0); // ma poi torna
    }
    #[test]
    fn macina_si_apre_e_si_richiude() {
        let mut w = field(-40.0);
        until(&mut w, 3.0, |w| w.wheels[0].speed > 5.0);
        w.wheels[0].eaten = 4;
        open(&mut w);
        assert_eq!(w.wheels[0].act, Act::Snap);
        let mut worst = (0.0f32, Act::Roll, 0.0);
        let mut line = vec![(Act::Snap, 0.0)];
        let mut t = 0.0;
        while w.wheels[0].rounds == 0 && t < 60.0 {
            w.players[0].hp = 100.0;
            w.step(&[Input::default()]);
            t += DT;
            let m = &w.wheels[0];
            if m.act != line.last().unwrap().0 {
                line.push((m.act, t));
            }
            let j = jump(&w);
            if j > worst.0 {
                worst = (j, w.wheels[0].act, w.wheels[0].t);
            }
        }
        println!("MACINA fasi {line:.1?}, salto massimo {worst:?}, pulci {}", w.fleas.len());
        assert_eq!(w.wheels[0].rounds, 1, "non si richiude");
        assert!(worst.0 < 1.2, "scatta: {worst:?}");
        assert_eq!(w.wheels[0].broken(), 1, "richiusa ha due nodi");
        assert!(w.wheels[0].eaten == 0);
    }
    #[test]
    fn macina_un_miracolo_nello_stomaco_la_uccide() {
        let mut w = field(-40.0);
        until(&mut w, 3.0, |w| w.wheels[0].speed > 5.0);
        open(&mut w);
        until(&mut w, 8.0, act(Act::Daze));
        let gut = w.wheels[0].gut;
        // le armi no
        hit(&mut w, Hit::Gut, gut, 200);
        hit(&mut w, Hit::Cord, gut, 200);
        assert!(w.wheels[0].end.is_none());
        let foe = w.foes().into_iter().find(|f| f.id == w.wheels[0].id).unwrap();
        assert!(foe.at.distance(gut) < 0.1);
        w.harm(foe, 1.2, Vec3::Y, 1.0, &mut Out::default());
        assert_eq!(w.wheels[0].end, Some(End::Gut));
        until(&mut w, 4.0, |w| w.wheels.is_empty());
    }
    #[test]
    fn macina_recidere_il_budello_teso_la_uccide() {
        let mut w = field(-40.0);
        until(&mut w, 3.0, |w| w.wheels[0].speed > 5.0);
        open(&mut w);
        until(&mut w, 25.0, act(Act::Coil));
        let at = w.wheels[0].on_cord(0.5);
        let eye = at + vec3(0.0, 6.0, 0.0);
        let seen = w.wheels[0].raycast(eye, Vec3::NEG_Y, 20.0).map(|h| h.1);
        assert_eq!(seen, Some(Hit::Cord), "dall'alto il budello si prende");
        hit(&mut w, Hit::Cord, at, 14);
        assert_eq!(w.wheels[0].end, Some(End::Cord));
        until(&mut w, 4.0, |w| w.wheels.is_empty());
    }
    #[test]
    fn macina_nodi_si_colpiscono_di_lato_e_le_zampe_si_spezzano() {
        let mut w = field(-20.0);
        until(&mut w, 2.0, |w| w.wheels[0].speed > 2.0);
        for n in 0..3 {
            let m = &w.wheels[0];
            let side = vec3(m.way.cos(), 0.0, -m.way.sin());
            let seen = [1.0, -1.0].iter().any(|s| {
                let p = m.on_knot(n, if *s > 0.0 { 0 } else { 1 });
                m.raycast(p + side * *s * 6.0, side * -*s, 12.0).is_some_and(|h| h.1 == Hit::Knot(n))
            });
            assert!(seen, "nodo {n} coperto");
        }
        let before = w.wheels[0].bodies().count();
        let at = w.wheels[0].link(6).unwrap();
        hit(&mut w, Hit::Leg(12), at, 40);
        assert_eq!(w.wheels[0].bodies().count(), before - 1);
    }
    #[test]
    fn macina_aperta_non_si_attraversa() {
        let mut w = field(-40.0);
        until(&mut w, 3.0, |w| w.wheels[0].speed > 5.0);
        open(&mut w);
        until(&mut w, 8.0, act(Act::Daze));
        let c = w.wheels[0].link(8).unwrap();
        let side = vec3(w.wheels[0].way.cos(), 0.0, -w.wheels[0].way.sin());
        w.players[0].pos = w.soil.on(c + side * 3.0);
        w.players[0].yaw = side.x.atan2(side.z);
        let go = Input { mv: bevy::math::vec2(0.0, 1.0), yaw: w.players[0].yaw, ..Input::default() };
        for _ in 0..100 {
            w.step(&[go]);
        }
        let far = (w.players[0].pos - c).dot(side);
        assert!((0.6..2.9).contains(&far), "si ferma a {far}");
    }
    #[test]
    fn macina_sfonda_i_muri_e_rallenta() {
        let mut w = field(-34.0);
        let g = flora::Kind::House(0).grid(0);
        let half = (g.dims.as_vec3() * g.size * 0.5 + g.origin).with_y(0.0);
        w.add(vec3(0.0, 0.0, -8.0) - half, 0.0, g);
        w.players[0].pos = w.soil.on(vec3(0.0, 0.0, 16.0));
        let mut most = 0.0f32;
        for _ in 0..900 {
            w.players[0].hp = 100.0;
            let t = std::time::Instant::now();
            w.step(&[Input::default()]);
            most = most.max(t.elapsed().as_secs_f32() * 1000.0);
        }
        println!("MACINA muri aperti {}, passo più lungo {most:.1} ms", w.wheels[0].rubble);
        assert!(w.wheels[0].rubble > 0);
    }
}

/// Il Mantice: cammina, risucchia, risputa, e i modi di aprirlo e di ucciderlo.
mod bellows {
    use super::super::bellows::{Act, Hit};
    use super::super::*;

    fn field(far: f32) -> World {
        let mut w = World::new(1);
        w.clear();
        w.pack.clear();
        w.fleas.clear();
        w.players[0].pos = w.soil.on(Vec3::ZERO);
        w.spawn_bellows(vec3(0.0, 0.0, far), Mode::Fight);
        w
    }
    fn step(w: &mut World, inp: Input) {
        w.step(&[inp]);
        for b in w.bellows.iter().flat_map(|m| m.bodies()) {
            assert!(b.pose.translation.is_finite() && b.pose.rotation.is_normalized(), "posa rotta");
        }
    }
    fn until(w: &mut World, secs: f32, ok: impl Fn(&World) -> bool) -> f32 {
        let mut t = 0.0;
        while t < secs && !ok(w) {
            w.players[0].hp = 100.0;
            step(w, Input::default());
            t += DT;
        }
        assert!(ok(w), "in {secs} s non succede: {:?}", w.bellows.first().map(|m| (m.act, m.t, m.pos)));
        t
    }
    fn act(a: Act) -> impl Fn(&World) -> bool {
        move |w| w.bellows.first().is_some_and(|m| m.act == a)
    }
    fn hit(w: &mut World, bit: Hit, n: usize) {
        let (mut out, mut rng) = (Out::default(), Rng::new(3));
        for _ in 0..n {
            let at = w.bellows[0].gola();
            w.bellows[0].damage(bit, at, Vec3::X, &BURST, &mut rng, &mut out);
        }
        w.queue.extend(out.groups);
        w.ev.extend(out.ev);
    }
    fn smite(w: &mut World, by: f32) {
        let foe = w.foes().into_iter().find(|f| f.id == w.bellows[0].id).unwrap();
        let mut out = Out::default();
        w.harm(foe, by, Vec3::Y, 1.0, &mut out);
        w.queue.extend(out.groups);
        w.ev.extend(out.ev);
    }

    #[test]
    fn mantice_cammina_senza_scatti_e_coi_piedi_a_terra() {
        let mut w = field(-48.0);
        let mut when = (Act::Stalk, 0.0);
        let mut loose = 0.0f32;
        let (mut feet, mut slip, mut slid) = (Vec::<(usize, Vec3)>::new(), 0.0f32, 0.0f32);
        let mut bad = std::collections::BTreeMap::<String, f32>::new();
        let (mut worst, mut deep) = (0.0f32, 0.0f32);
        let t = until(&mut w, 40.0, |w| w.bellows[0].pos.length() < 21.0);
        println!("MANTICE da 48 a 21 m in {t:.1} s");
        assert!((8.0..25.0).contains(&t));
        for _ in 0..1500 {
            w.players[0].hp = 100.0;
            step(&mut w, Input::default());
            loose = w.bellows[0].gap().max(loose);
            let now = w.bellows[0].planted();
            for (k, at) in &now {
                if let Some((_, old)) = feet.iter().find(|f| f.0 == *k) {
                    // sulle punte si sposta di poco
                    let d = (*at - *old).with_y(0.0).length();
                    slid += d;
                    slip = slip.max(d);
                    if d > 0.02 {
                        *bad.entry(format!("{:?} {k}", w.bellows[0].act)).or_insert(0.0) += d;
                    }
                }
            }
            feet = now;
            for (k, b) in w.bellows[0].bodies().enumerate() {
                let far = b.pose.translation.distance(b.prev.translation);
                // la spallata è una frustata: là il limite è più largo
                let far = if matches!(w.bellows[0].act, Act::Slam | Act::Blast) { far * 0.6 } else { far };
                if far > worst {
                    (worst, deep) = (far, k as f32);
                    when = (w.bellows[0].act, w.bellows[0].t);
                }
            }
        }
        println!("MANTICE salto massimo {worst:.2} m, pezzo {deep}, {when:?}");
        println!("MANTICE piede staccato al massimo di {loose:.2} m");
        println!("MANTICE un piede a terra scivola al massimo di {slip:.3} m in un istante, {slid:.2} m in tutto; {bad:?}");
        assert!(worst < 0.6 && loose < 0.05 && slid < 3.0);
    }
    #[test]
    fn mantice_trascina_e_risputa() {
        let mut w = field(-24.0);
        until(&mut w, 12.0, act(Act::Suck));
        for k in 0..4 {
            w.spawn_flea(vec3(k as f32 - 1.5, 0.0, -6.0), 0.0, Mode::Dummy);
        }
        let from = w.players[0].pos;
        until(&mut w, 8.0, act(Act::Hold));
        let near = w.players[0].pos.distance(from);
        println!("MANTICE trascina chi sta fermo di {near:.1} m, ha ingoiato {}", w.bellows[0].eaten);
        assert!(near > 5.0);
        assert!(w.bellows[0].eaten > 0);
        until(&mut w, 3.0, act(Act::Blast));
        assert!(!w.fleas.is_empty(), "non risputa chi ha ingoiato");
        assert!(w.bellows[0].eaten == 0);
        until(&mut w, 14.0, act(Act::Suck)); // e poi ricomincia
    }
    #[test]
    fn mantice_da_lontano_si_scappa() {
        let mut w = field(-24.0);
        until(&mut w, 12.0, act(Act::Suck));
        let from = w.players[0].pos.distance(w.bellows[0].pos);
        for _ in 0..(3.5 / DT) as usize {
            // spalle a lui, di corsa
            step(&mut w, Input { mv: Vec2::new(0.0, 1.0), sprint: true, yaw: std::f32::consts::PI, ..Default::default() });
        }
        let to = w.players[0].pos.distance(w.bellows[0].pos);
        println!("MANTICE scappando da {from:.1} a {to:.1} m");
        assert!(to > from + 2.0);
    }
    #[test]
    fn mantice_strappa_il_muro_di_chi_si_ripara() {
        let mut w = field(-22.0);
        w.bellows[0].wind = 6.0;
        let g = flora::Kind::House(0).grid(0);
        let half = (g.dims.as_vec3() * g.size * 0.5 + g.origin).with_y(0.0);
        w.add(vec3(0.0, 0.0, -5.0) - half, 0.0, g);
        w.players[0].pos = w.soil.on(vec3(0.0, 0.0, 3.0));
        until(&mut w, 25.0, act(Act::Suck));
        let (from, mut most) = (w.players[0].pos, 0.0f32);
        for _ in 0..(1.0 / DT) as usize {
            step(&mut w, Input::default());
        }
        assert!(w.players[0].pos.distance(from) < 0.5, "il muro non ripara");
        while w.bellows[0].act == Act::Suck {
            w.players[0].hp = 100.0;
            let t = std::time::Instant::now();
            step(&mut w, Input::default());
            most = most.max(t.elapsed().as_secs_f32() * 1000.0);
        }
        println!("MANTICE strappa {} pezzi di muro, chi si ripara scivola di {:.1} m, passo più lungo {most:.1} ms", w.bellows[0].rubble, w.players[0].pos.distance(from));
        assert!(w.bellows[0].rubble > 2);
    }
    #[test]
    fn mantice_solo_un_miracolo_in_gola_lo_uccide() {
        let mut w = field(-24.0);
        // le armi no, neanche in gola
        until(&mut w, 12.0, act(Act::Suck));
        hit(&mut w, Hit::Gut, 400);
        hit(&mut w, Hit::Shell(0), 400);
        assert!(w.bellows[0].alive && w.bellows[0].pool == 1.0);
        let at = w.bellows[0].gola();
        let foe = w.foes().into_iter().find(|f| f.id == w.bellows[0].id).unwrap();
        assert!(foe.at.distance(at) < 0.1);
        smite(&mut w, 1.2);
        assert_eq!(w.bellows[0].act, Act::Dying);
        until(&mut w, 4.0, |w| w.bellows.is_empty());
        let high = |w: &World| w.chunks.iter().map(|c| c.body.pose.translation.y).fold(0.0, f32::max);
        let (first, mut top) = (high(&w), 0.0f32);
        for k in 0..240 {
            top = top.max(high(&w));
            if [0, 1, 5, 30, 120].contains(&k) {
                let far = w.links.iter().map(|l| {
                    let [a, b] = l.ends.map(|e| w.chunk(e.0).map(|i| w.chunks[i].body.pose.transform_point(e.1)));
                    a.zip(b).map_or(-1.0, |(a, b)| a.distance(b))
                });
                println!("MANTICE dopo {k}: {} pezzi, {} giunture, la più aperta {:.2}", w.chunks.len(), w.links.len(), far.fold(0.0, f32::max));
            }
            w.step(&[Input::default()]);
        }
        println!("MANTICE carcassa: il pezzo più alto da {first:.1} m sale a {top:.1} m, poi sta a {:.1} m", high(&w));
        assert!(top < first + 0.4, "la carcassa salta");
        assert!(w.links.len() > 15, "la carcassa va a pezzi");
        let low = w.chunks.iter().map(|c| c.body.pose.translation.y).fold(f32::MAX, f32::min);
        println!("MANTICE morto: {} pezzi, il più basso a {low:.1} m", w.chunks.len());
        assert!(w.chunks.len() > 10 && low > -4.0);
    }
    /// Gli strappi: quanto cambia di colpo la velocità di ogni pezzo, atto per atto.
    #[test]
    fn mantice_si_muove_senza_strappi() {
        let mut w = field(-48.0);
        let mut past: Vec<[Vec3; 2]> = vec![];
        let mut by = std::collections::BTreeMap::<String, (f32, f32, usize, f32, u32, f32)>::new();
        for _ in 0..3000 {
            w.players[0].hp = 100.0;
            step(&mut w, Input::default());
            let m = &w.bellows[0];
            // punte lontane dallo snodo: lì si vede anche lo strappo di rotazione
            let now: Vec<Vec3> = m.bodies().flat_map(|b| [b.pose.translation, b.pose.transform_point(vec3(0.0, -1.5, -1.5))]).collect();
            if past.len() == now.len() {
                for (k, p) in now.iter().enumerate() {
                    let vel = (*p - past[k][0]) / DT;
                    let acc = (vel - past[k][1]).length();
                    let e = by.entry(format!("{:?}", m.act)).or_default();
                    e.3 += acc;
                    e.4 += 1;
                    e.5 = e.5.max(vel.length());
                    if acc > e.0 {
                        (e.0, e.1, e.2) = (acc, m.t, k);
                    }
                }
            }
            past = now.iter().enumerate().map(|(k, p)| [*p, past.get(k).map_or(Vec3::ZERO, |q| (*p - q[0]) / DT)]).collect();
        }
        for (act, (most, t, k, sum, n, fast)) in &by {
            println!("STRAPPI {act}: il peggiore {most:.1} m/s in un istante ({t:.2} s, pezzo {} {}), in media {:.3}; corre al massimo a {fast:.1} m/s", k / 2, k % 2, sum / *n as f32);
        }
        // erano 63: un piede si piegava di mezzo radiante in un istante, a ogni passo
        assert!(by.values().all(|e| e.0 < 12.0));
    }
    /// Per tutto il respiro il polmone e le pustole non entrano nelle coste, nel petto o nelle zampe.
    #[test]
    fn mantice_i_polmoni_non_attraversano_le_ossa() {
        let mut w = field(-24.0);
        until(&mut w, 25.0, act(Act::Suck));
        let root = vec3(1.45, 5.7, 0.4);
        let g = crate::sim::mantice::mould(5);
        let skin = |i: &usize| {
            let c = g.cell_of(*i);
            [IVec3::X, IVec3::NEG_X, IVec3::Y, IVec3::NEG_Y, IVec3::Z, IVec3::NEG_Z].iter().any(|d| g.get(c + *d) == 0)
        };
        // dove nasce è giusto che stia dentro la carne
        let spots: Vec<(Vec3, bool)> = g.solid().filter(skin).map(|i| (g.center(g.cell_of(i)) + root, g.cells[i] == mat::HEART)).filter(|p| p.0.x > 1.7).collect();
        let mut most = std::collections::BTreeMap::<usize, (usize, f32, Vec3, usize)>::new();
        for n in 0..420 {
            step(&mut w, Input::default());
            let Some(m) = w.bellows.first() else { break };
            if n % 12 != 0 {
                continue;
            }
            let how = m.respiro();
            let lung = m.lung(0);
            let mut hits = std::collections::BTreeMap::<usize, (usize, Vec3, usize)>::new();
            for (c, sore) in &spots {
                let at = lung.transform_point(how.shift(*c) - root);
                // tronco, fermaglio, e il suo lato
                for k in 0..11 {
                    let Some(b) = m.part(k) else { continue };
                    let mut q = b.pose.inverse_transform_point(at);
                    if k == 4 {
                        q = how.unfan(q);
                    }
                    if b.grid.get(((q - b.grid.origin) / b.grid.size).floor().as_ivec3()) != 0 {
                        let e = hits.entry(k).or_insert((0, *c, 0));
                        e.0 += 1;
                        e.2 += *sore as usize;
                    }
                }
            }
            for (k, (many, c, sores)) in hits {
                let e = most.entry(k).or_insert((0, 0.0, c, 0));
                if many > e.0 {
                    *e = (many, how.full, c, sores);
                }
            }
        }
        for (k, (many, full, c, sores)) in &most {
            println!("OSSA pezzo {k}: {many} punti su {} dentro, pieno {full:.2}, per esempio {c:?}, di pustola {sores}", spots.len());
        }
        // coste, metà del petto, spalla, coscia
        assert!([2, 4, 5, 8].iter().all(|k| most.get(k).is_none_or(|e| e.0 < 20)));
    }
    /// Da guardare con un programma: i punti di pelle del polmone e delle ossa che gli stanno attorno, nelle coordinate del modello.
    #[test]
    #[ignore]
    fn mantice_punti_da_guardare() {
        use std::io::Write;
        let skin = |kind: usize, at: Vec3| {
            let g = crate::sim::mantice::mould(kind);
            let mut f = std::fs::File::create(format!("/tmp/punti-{kind}.txt")).unwrap();
            for i in g.solid() {
                let c = g.cell_of(i);
                if [IVec3::X, IVec3::NEG_X, IVec3::Y, IVec3::NEG_Y, IVec3::Z, IVec3::NEG_Z].iter().any(|d| g.get(c + *d) == 0) {
                    let p = g.center(c) + at;
                    writeln!(f, "{} {} {} {}", p.x, p.y, p.z, g.cells[i]).unwrap();
                }
            }
        };
        skin(0, Vec3::ZERO);
        skin(5, vec3(1.45, 5.7, 0.4));
        skin(7, vec3(0.35, 7.1, 0.6));
        skin(1, vec3(0.0, 0.0, 0.0));
    }
    /// Il respiro è continuo: nessun punto della pelle salta, le pustole stanno dove la formula dice, e gli shader la ripetono.
    #[test]
    fn mantice_i_polmoni_si_gonfiano_senza_gradini() {
        use crate::sim::mantice::{Breath, mould};
        let g = mould(5);
        for (k, want) in crate::sim::mantice::SORES.into_iter().enumerate() {
            let (mut sum, mut n) = (Vec3::ZERO, 0.0);
            for i in g.solid().filter(|i| g.cells[*i] == mat::HEART) {
                let c = g.center(g.cell_of(i));
                if (c.z > 1.55) == (k == 1) {
                    (sum, n) = (sum + c, n + 1.0);
                }
            }
            let at = sum / n + vec3(1.45, 5.7, 0.4);
            println!("RESPIRO pustola {k}: {at:?} invece di {want:?}");
            assert!(at.distance(want) < 0.25);
        }
        // un giro intero: inspira, trattiene, soffia
        let mut w = field(-24.0);
        until(&mut w, 25.0, act(Act::Suck));
        let spots: Vec<Vec3> = g.solid().step_by(97).map(|i| g.center(g.cell_of(i)) + vec3(1.45, 5.7, 0.4)).collect();
        let (mut past, mut worst, mut low, mut high) = (vec![], 0.0f32, f32::MAX, 0.0f32);
        let mut same = 0;
        for _ in 0..330 {
            step(&mut w, Input::default());
            let Some(b) = w.bellows.first() else { break };
            let how: Breath = b.respiro();
            let now: Vec<Vec3> = spots.iter().map(|c| how.shift(*c)).collect();
            let wide = now.iter().map(|p| p.x).fold(0.0, f32::max);
            (low, high) = (low.min(wide), high.max(wide));
            let far = now.iter().zip(&past).map(|(a, b): (&Vec3, &Vec3)| a.distance(*b)).fold(0.0, f32::max);
            if b.act == Act::Suck {
                worst = worst.max(far);
                same += (!past.is_empty() && far < 0.0005) as usize;
            }
            past = now;
        }
        println!("RESPIRO largo da {low:.2} a {high:.2} m, in un fotogramma al massimo {worst:.3} m, fermi {same}");
        assert!(high > low * 1.6 && worst < 0.09 && same < 5);
        let how = Breath { full: 0.5, beat: 0.3, gust: 1.0 };
        let off = spots.iter().map(|c| how.undo(how.shift(*c)).distance(*c)).fold(0.0, f32::max);
        println!("RESPIRO a ritroso sbaglia di {off:.3} m");
        let part = |s: &'static str| s.split("// ---- il respiro del Mantice").nth(1).and_then(|s| s.split("// ---- fine del respiro").next()).unwrap();
        let [a, b, c] = [include_str!("../view/skin.wesl"), include_str!("../view/early.wesl"), include_str!("../view/ink.wesl")].map(part);
        assert!(a == b && b == c);
    }
    /// Con qualunque ginocchio perso va giù e ci resta: niente mezze carcasse in piedi.
    #[test]
    fn mantice_la_carcassa_resta_giu() {
        let mut bad = 0;
        for gone in 0..6 {
            let mut w = field(-24.0);
            until(&mut w, 12.0, act(Act::Stalk));
            match gone {
                0 => {}
                5 => [(0, 0), (1, 0)].into_iter().for_each(|(i, l)| hit(&mut w, Hit::Knee(i, l, 0), 100)),
                n => hit(&mut w, Hit::Knee((n - 1) / 2, (n - 1) % 2, 0), 100),
            }
            until(&mut w, 25.0, act(Act::Suck));
            let more = (gone * 23) as u32;
            (0..more).for_each(|_| step(&mut w, Input::default()));
            smite(&mut w, 1.2);
            until(&mut w, 4.0, |w| w.bellows.is_empty());
            // il tronco è il pezzo più pesante
            let body = |w: &World| w.chunks.iter().max_by_key(|c| c.body.grid.count).map(|c| c.body.pose).unwrap();
            let (from, n) = (body(&w), w.links.len());
            let mut top = 0.0f32;
            (0..900).for_each(|_| {
                w.step(&[Input::default()]);
                top = top.max(body(&w).translation.y - from.translation.y);
            });
            let to = body(&w);
            let lean = (to.rotation * from.rotation.inverse() * Vec3::Y).y.clamp(-1.0, 1.0).acos().to_degrees();
            println!("MANTICE caso {gone}: tronco storto di {lean:.0} gradi, sale di {top:.2} m, scende di {:.2} m, giunture {n} poi {}, svegli {}", from.translation.y - to.translation.y, w.links.len(), w.chunks.iter().filter(|c| !w.phys.bodies[c.rb].is_sleeping()).count());
            // chi era sotto quando è caduto ne esce camminando, da almeno due parti
            let nose = from.translation + (from.rotation * Vec3::NEG_Z).with_y(0.0).normalize() * 5.0;
            let ways = (0..4).filter(|q| {
                w.players[0].pos = w.soil.on(nose);
                w.players[0].vel = Vec3::ZERO;
                let inp = Input { mv: bevy::math::Vec2::Y, yaw: *q as f32 * 1.571, ..Default::default() };
                (0..240).for_each(|_| w.step(&[inp]));
                w.players[0].pos.distance(nose) > 6.0
            });
            let ways = ways.count();
            println!("MANTICE caso {gone}: si esce da sotto per {ways} parti su 4, giunture {}", w.links.len());
            bad += (ways < 2) as usize;
            // una botta la risveglia: si riassesta e torna a dormire, senza saltare
            let id = w.chunks[0].body.id;
            let rb = w.chunks[w.chunk(id).unwrap()].rb;
            w.phys.bodies[rb].set_linvel(vec3(3.0, 1.0, 0.0), true);
            let mut hop = 0.0f32;
            (0..400).for_each(|_| {
                w.step(&[Input::default()]);
                hop = hop.max(body(&w).translation.y - from.translation.y);
            });
            let moved = body(&w).translation.distance(from.translation);
            let up = w.chunks.iter().filter(|c| !w.phys.bodies[c.rb].is_sleeping()).count();
            println!("MANTICE caso {gone}: urtata sale di {hop:.2} m, si sposta di {moved:.2} m, svegli {up}");
            bad += (hop > 0.8 || up > 0) as usize;
            bad += (lean > 40.0 || top > 0.5 || w.links.len() < n || w.chunks.iter().any(|c| !w.phys.bodies[c.rb].is_sleeping())) as usize;
        }
        assert_eq!(bad, 0);
    }
    #[test]
    fn mantice_chiuso_un_miracolo_lo_apre() {
        let mut w = field(-40.0);
        (0..60).for_each(|_| step(&mut w, Input::default()));
        smite(&mut w, 1.2);
        assert_eq!(w.bellows[0].act, Act::Gasp);
        assert!(w.bellows[0].pool == 1.0);
        until(&mut w, 1.0, |w| w.bellows[0].bare());
        smite(&mut w, 1.2);
        assert_eq!(w.bellows[0].act, Act::Dying);
    }
    #[test]
    fn mantice_ogni_pezzo_perso_cambia_qualcosa() {
        let mut w = field(-40.0);
        (0..60).for_each(|_| step(&mut w, Input::default()));
        // da quante parti si vede una pustola, fra quelle che la guardano dal suo lato
        let m = &w.bellows[0];
        let (ahead, right) = (m.ahead(), m.ahead().cross(Vec3::Y));
        let views = |w: &World, s: usize, k: usize| {
            let at = w.bellows[0].on_boil(s, k);
            let out = if s == 0 { right } else { -right };
            let from = (0..60).map(|i| {
                let a = (i % 12) as f32 / 11.0 * 2.6 - 1.3;
                (out * a.cos() + ahead * a.sin()).normalize() * 14.0 + Vec3::Y * ((i / 12) as f32 * 2.0 - 5.0)
            });
            let seen = from.filter(|v| matches!(w.bellows[0].raycast(at + *v, -v.normalize(), 20.0), Some((_, Hit::Boil(a, b), ..)) if (a, b) == (s, k)));
            seen.count()
        };
        let all = [(1, 0), (1, 1), (0, 0), (0, 1)].map(|(s, k)| views(&w, s, k));
        println!("PUSTOLE viste da {all:?} punti su 60");
        assert!(all.iter().all(|n| *n > 15));
        for (s, k) in [(1, 0), (1, 1), (0, 0), (0, 1)] {
            hit(&mut w, Hit::Boil(s, k), 100);
        }
        assert_eq!(views(&w, 1, 0), 0);
        assert_eq!((w.bellows[0].breath(), w.bellows[0].act), (0.0, Act::Gasp));
        until(&mut w, 12.0, act(Act::Stalk));
        (0..60).for_each(|_| step(&mut w, Input::default()));
        assert!(w.bellows[0].bare(), "coi polmoni sgonfi resta aperto");

        let mut w = field(-40.0);
        (0..120).for_each(|_| step(&mut w, Input::default()));
        let quick = w.bellows[0].speed;
        assert!(!w.bellows[0].bare());
        hit(&mut w, Hit::Door(0), 300);
        assert!(w.bellows[0].bare());
        hit(&mut w, Hit::Knee(0, 0, 6), 300);
        hit(&mut w, Hit::Knee(1, 1, 19), 300);
        hit(&mut w, Hit::Knee(1, 0, 16), 300);
        (0..180).for_each(|_| step(&mut w, Input::default()));
        let lost = w.bellows[0].knee.iter().flatten().filter(|k| **k <= 0.0).count();
        println!("MANTICE va a {quick:.1} m/s, zoppo a {:.1}, ginocchia perse {lost}", w.bellows[0].speed);
        assert!(lost == 2 && w.bellows[0].speed < quick * 0.5);
        assert!(w.bellows[0].pool == 1.0);
    }
    #[test]
    fn mantice_pesa_poco() {
        let mut w = field(-46.0);
        (0..30).for_each(|_| w.step(&[Input::default()]));
        let time = |w: &mut World| {
            let t = std::time::Instant::now();
            (0..300).for_each(|_| w.step(&[Input::default()]));
            t.elapsed().as_secs_f32() / 300.0 * 1000.0
        };
        let with = time(&mut w);
        w.bellows.clear();
        let without = time(&mut w);
        println!("MANTICE passo con {with:.3} ms, senza {without:.3} ms");
        assert!(with - without < 1.0);
    }
}

// ------------------------------------------------------------------ crolli

/// Disegna di lato ciò che c'è nel mondo, senza scheda video: un fotogramma ogni `each` passi, in un foglio solo.
struct Strip {
    wide: usize,
    high: usize,
    from: Vec3,
    zoom: f32,
    shots: Vec<Vec<[u8; 3]>>,
    turn: f32,
}
impl Strip {
    fn shot(&mut self, w: &World) {
        let n = self.wide * self.high;
        let (mut px, mut far) = (vec![[205u8, 215, 225]; n], vec![f32::MIN; n]);
        // tre quarti, così si vedono due facce
        let turn = bevy::math::Quat::from_rotation_y(self.turn);
        let bodies = w.props.iter().map(|p| (&p.body, 1.0)).chain(w.chunks.iter().map(|c| (&c.body, 0.75)));
        for (b, tone) in bodies {
            let g = &b.grid;
            let r = (g.size * self.zoom * 0.7).ceil() as i32;
            for i in g.solid() {
                let p = turn * (b.pose.transform_point(g.center(g.cell_of(i))) - self.from);
                let (x, y) = ((p.x * self.zoom) as i32 + self.wide as i32 / 2, self.high as i32 - 8 - (p.y * self.zoom) as i32);
                let m = g.cells[i] as u32;
                let edge = if tone < 1.0 && (b.id + i as u32 / 7) % 2 == 0 { 0.9 } else { 1.0 };
                let k = tone * edge * (0.8 + 0.2 * ((p.x * 0.7).sin()));
                let tint = [90 + (m * 37 % 120) as u8, 80 + (m * 61 % 110) as u8, 60 + (m * 23 % 100) as u8].map(|c| (c as f32 * k) as u8);
                for dy in 0..r {
                    for dx in 0..r {
                        let (x, y) = (x + dx, y - dy);
                        if x >= 0 && y >= 0 && (x as usize) < self.wide && (y as usize) < self.high {
                            let j = x as usize + self.wide * y as usize;
                            if p.z > far[j] {
                                (far[j], px[j]) = (p.z, tint);
                            }
                        }
                    }
                }
            }
        }
        self.shots.push(px);
    }
    fn save(&self, name: &str, cols: usize) {
        let rows = self.shots.len().div_ceil(cols);
        let mut out = format!("P6 {} {} 255\n", self.wide * cols, self.high * rows).into_bytes();
        for y in 0..self.high * rows {
            for x in 0..self.wide * cols {
                let s = self.shots.get(x / self.wide + cols * (y / self.high));
                out.extend(s.map_or([0; 3], |s| s[x % self.wide + self.wide * (y % self.high)]));
            }
        }
        std::fs::write(format!("/tmp/{name}.ppm"), out).unwrap();
    }
}

/// Marco: "sembra che aspetti". Dall'ultima carica la torre si muove subito, e nessuno la spinge: 5 metri li scende col suo peso,
/// girando sul piede e schiacciandolo.
#[test]
fn la_torre_non_aspetta() {
    let mut w = prairie();
    w.players[0].pos = vec3(40.0, 0.0, 40.0);
    let g = flora::Kind::Belfry(0).grid(0);
    let half = (g.dims.as_vec3() * g.size * 0.5).with_y(0.0);
    let from = (g.origin + half).with_y(0.0);
    let i = w.add(vec3(0.0, -0.3, 0.0) - from, 0.0, g);
    let (whole, tall) = (w.props[i].body.grid.count, w.props[i].body.grid.dims.y as f32 * w.props[i].body.grid.size - 0.3);
    let mut down = vec![];
    for t in 0..200 {
        if t % 14 == 0 && t < 70 {
            let mut out = Out::default();
            let from = vec3(half.x * (0.7 - 0.175 * (t / 14) as f32), 0.9, half.z + 4.0);
            let far = w.raycast(from, Vec3::NEG_Z, 20.0).0;
            w.blast(from + Vec3::NEG_Z * (far - 0.1), &mut out);
            w.absorb(&mut out);
        }
        w.step(&[idle()]);
        // si piega e si spezza mentre cade: conta quanto è scesa la cima
        let top = |c: &Chunk| c.body.pose.transform_point(c.body.grid.origin + c.body.grid.dims.as_vec3() * c.body.grid.size).y;
        let big = w.chunks.iter().filter(|c| c.body.grid.count * 9 > whole).map(top).fold(0.0, f32::max);
        down.push((t, if big > 0.0 { tall - big } else { 0.0 }));
    }
    let when = |m: f32| down.iter().find(|b| b.1 > m).map_or(999, |b| b.0 - 56);
    println!("dall'ultima carica: la cima scende di 20 cm a {}, di 1 m a {}, di 5 m a {}", when(0.2), when(1.0), when(5.0));
    assert!(when(0.2) <= 30 && when(1.0) <= 40 && when(5.0) <= 130, "la torre aspetta");
}

/// Marco: "la casa per un attimo era retta sul niente, poi si è tipo ricordata che doveva cadere". Un pezzo grosso che si è
/// staccato o sta giù, o sta scendendo: non può fermarsi a metà mezzo secondo e poi ripartire da solo.
#[test]
fn nessun_edificio_ci_ripensa() {
    use flora::Kind::*;
    let mut wrong = vec![];
    for (name, kind, hits, round) in [("torre", Belfry(0), 5, false), ("casa", House(2), 9, false), ("casa tutt'attorno", House(2), 9, true), ("altra casa", House(7), 9, false), ("rudere", House(4), 20, true)] {
        let mut w = prairie();
        w.players[0].pos = vec3(40.0, 0.0, 40.0);
        let g = kind.grid(0);
        let half = (g.dims.as_vec3() * g.size * 0.5).with_y(0.0);
        let from = (g.origin + half).with_y(0.0);
        w.add(-from, 0.0, g);
        // dove si è fermato il pezzo più grosso, e da quanti passi
        let (mut at, mut still, mut stop) = (0.0f32, 0, None::<f32>);
        for t in 0..14 * hits + 300 {
            if t < 14 * hits && t % 14 == 0 {
                let k = (t / 14) as f32;
                let turn = bevy::math::Quat::from_rotation_y(if round { k / hits as f32 * TAU } else { 0.0 });
                let from = if round { vec3(0.0, 0.9, half.length() + 4.0) } else { vec3(half.x * (0.7 - 1.4 * k / (hits - 1) as f32), 0.9, half.z + 4.0) };
                let (from, dir) = (turn * from, turn * Vec3::NEG_Z);
                let mut out = Out::default();
                let far = w.raycast(from, dir, 40.0).0;
                w.blast(from + dir * (far - 0.1), &mut out);
                w.absorb(&mut out);
            }
            w.step(&[idle()]);
            let big = w.chunks.iter().filter(|c| c.body.grid.count as f32 * c.body.grid.size.powi(3) > 20.0).max_by_key(|c| c.body.grid.count);
            let Some(c) = big else { continue };
            let y = c.body.pose.transform_point(c.body.grid.origin + c.body.grid.dims.as_vec3() * c.body.grid.size).y;
            still = if c.vel.length() < 0.4 && c.spin.length() < 0.1 { still + 1 } else { 0 };
            if still == 30 {
                stop = Some(y);
            }
            if still == 0 && stop.is_some_and(|s| y < s - 1.0) {
                wrong.push(format!("{name}: fermo a {:.1} m, riparte al passo {t}", stop.unwrap()));
                stop = None;
            }
            at = y;
        }
        println!("{name}: il pezzo più grosso finisce a {at:.1} m, fermo da {still} passi");
    }
    assert!(wrong.is_empty(), "{wrong:?}");
}

/// Un sasso fermo, o quasi, deve toccare davvero qualcosa: i pezzi che stanno sospesi, coi metri cubi e i passi di ciascuno.
fn hanging(w: &World, held: &mut std::collections::HashMap<u32, u32>, each: u32) -> Vec<(u32, f32, u32, Vec3)> {
    const CELL: f32 = 0.15;
    let cell = |p: Vec3| (p / CELL).floor().as_ivec3();
    let mut full = std::collections::HashMap::<IVec3, u32>::new();
    let all = w.props.iter().map(|p| (0, &p.body)).chain(w.chunks.iter().map(|c| (c.body.id, &c.body)));
    for (id, b) in all {
        for i in b.grid.solid() {
            let c = cell(b.pose.transform_point(b.grid.center(b.grid.cell_of(i))));
            full.entry(c).and_modify(|o| if *o != id { *o = u32::MAX }).or_insert(id);
        }
    }
    let near: Vec<IVec3> = (0..125).map(|k| IVec3::new(k % 5, k / 5 % 5, k / 25) - 2).collect();
    let mut wrong = vec![];
    for c in &w.chunks {
        let (g, id) = (&c.body.grid, c.body.id);
        let bulk = g.count as f32 * g.size.powi(3);
        let touch = || g.solid().any(|i| {
            let p = c.body.pose.transform_point(g.center(g.cell_of(i)));
            let k = cell(p);
            p.y < 0.35 || near.iter().any(|d| full.get(&(k + *d)).is_some_and(|o| *o != id))
        });
        let n = if bulk > 0.03 && !c.leafy && c.vel.length() < 1.5 && c.load.y > 4.0 && !touch() { held.get(&id).copied().unwrap_or(0) + each } else { 0 };
        held.insert(id, n);
        // un quarto di secondo: chi sta ancora rotolando giù può stare un attimo senza niente accanto
        if n >= 15 {
            wrong.push((id, bulk, n, c.body.pose.translation));
        }
    }
    wrong
}

/// Nel video 7 un masso stava a mezz'aria sulle macerie, agganciato a una crepa il cui muro non c'era più.
#[test]
fn nessun_sasso_resta_sospeso() {
    use flora::Kind::*;
    let mut wrong = vec![];
    for (name, kind, hits, last, off) in (0..6).map(|k| ("torre", Belfry(0), 5, 8, 0.07 * k as f32)).chain((0..3).map(|k| ("casa", House(2), 9, 8, 0.1 * k as f32))) {
        let mut w = empty();
        w.players[0].pos = vec3(40.0, 0.0, 40.0);
        let g = kind.grid(0);
        let half = (g.dims.as_vec3() * g.size * 0.5).with_y(0.0);
        let from = (g.origin + half).with_y(0.0);
        w.add(-from, 0.0, g);
        let (mut held, mut bad) = (std::collections::HashMap::new(), std::collections::BTreeMap::new());
        for t in 0..14 * hits + 400 {
            if t < 14 * hits && t % 14 == 0 {
                let mut out = Out::default();
                let from = vec3(half.x * (0.7 - 1.4 * (t / 14) as f32 / last as f32) + off, 0.9, half.z + 4.0);
                let far = w.raycast(from, Vec3::NEG_Z, 40.0).0;
                w.blast(from + Vec3::NEG_Z * (far - 0.1), &mut out);
                w.absorb(&mut out);
            }
            w.step(&[idle()]);
            if t % 5 == 0 {
                // in pieno crollo un sasso può restare stretto fra due che cadono: oltre mezzo secondo no
                for (id, bulk, n, at) in hanging(&w, &mut held, 5).into_iter().filter(|h| h.2 > 30) {
                    let c = w.chunks.iter().find(|c| c.body.id == id).unwrap();
                    bad.insert(id, (t, n, (bulk * 100.0) as i32, at.y, w.phys.bodies[c.rb].is_sleeping(), c.vel.length(), w.phys.bodies[c.rb].colliders().len()));
                }
            }
        }
        wrong.extend(bad.into_values().map(|b| format!("{name} {off}: {b:?}")));
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// Il conto di `bend` contro quello dei libri: una ciminiera che cade si spezza verso un terzo, aprendosi dal lato verso cui
/// cade, e più è lunga prima cede.
#[test]
fn una_ciminiera_si_spezza_verso_un_terzo() {
    let book = |tall: f32, wide: f32, lean: f32| {
        let at = |x: f32| {
            let load = 1800.0 * 9.81 * tall;
            let bent = load * lean.sin() * tall / wide * 1.5 * x * (1.0 - x).powi(2);
            let press = load * (1.0 - x) * (lean.cos() - 1.5 * (1.0 - lean.cos()));
            (bent - press) / (1.6e6 * crash::JOINT)
        };
        (10..90).map(|k| at(k as f32 / 100.0)).fold(f32::MIN, f32::max)
    };
    for (tall, wide, lean) in [(20.0, 2.0, 0.4), (20.0, 2.0, 0.7), (12.0, 1.0, 0.7)] {
        let (at, side, over) = crash::falling(tall, wide, lean);
        let right = book(tall, wide, lean);
        println!("alta {tall}, piegata {lean}: a {at:.2} dell'altezza, si apre verso {side:.2}, sforzo {over:.2}, dal libro {right:.2}");
        assert!((0.25..0.5).contains(&at) && side > 0.9 && (over / right - 1.0).abs() < 0.25);
    }
}

/// Da guardare, non da superare: `CHI=torre,casa cargo test --release crolli_da_guardare -- --ignored --nocapture`.
#[test]
#[ignore]
fn alberi_da_guardare() {
    use flora::Kind::*;
    let who = std::env::var("CHI").unwrap_or("quercia,faggio,piano".into());
    // quanto dista dal muro, in altezze dell'albero: l'ultimo ci si appoggia appena
    for (name, kind, home, far) in [("quercia", Oak, House(0), 0.55), ("faggio", Beech, House(2), 0.5), ("piano", Beech, House(0), 0.15)] {
        if !who.split(',').any(|w| w == name) {
            continue;
        }
        let g = (0..6).map(|k| kind.grid(k)).max_by_key(|g| g.dims.y).unwrap();
        let (h, tall) = (home.grid(0), g.dims.y as f32 * g.size);
        let z = h.origin.z + h.dims.z as f32 * h.size + tall * far;
        println!("{name}: alto {tall:.1}, casa alta {:.1}, legno {:.0} kg", h.dims.y as f32 * h.size, g.mass());
        let mut w = empty();
        w.players[0].pos = vec3(40.0, 0.0, 40.0);
        let house = w.add(vec3(0.0, -0.3, 0.0), 0.0, h);
        let i = w.add(vec3(0.0, -0.3, z), 0.0, g);
        fell(&mut w, i, vec3(0.0, 0.0, z), Vec3::NEG_Z);
        let mut s = Strip { wide: 420, high: 300, from: vec3(0.0, 0.0, 4.0), zoom: 18.0, shots: vec![], turn: -1.35 };
        let (mut worst, mut fast) = (0.0f64, 0.0f32);
        for t in 0..32 * 12 {
            let c = std::time::Instant::now();
            w.step(&[idle()]);
            worst = worst.max(c.elapsed().as_secs_f64() * 1e3);
            for c in w.chunks.iter().filter(|c| c.body.grid.count > 60) {
                fast = fast.max(w.phys.bodies[c.rb].linvel().length());
            }
            if t % 12 == 11 {
                s.shot(&w);
            }
        }
        let p = &w.props[house];
        println!("ALBERO {name}: casa {:.2}, velocità {fast:.1}, pezzi {}, peggiore {worst:.1} ms", p.body.grid.count as f32 / p.n0 as f32, w.chunks.len());
        s.save(name, 8);
    }
}
#[test]
#[ignore]
fn crolli_da_guardare() {
    use flora::Kind::*;
    let who = std::env::var("CHI").unwrap_or("torre,casa,alta,albero".into());
    let all = [("torre", Belfry(0), 24, 60.0), ("casa", House(2), 40, 60.0), ("alta", House(4), 40, 60.0), ("chiesa", Church(0), 24, 60.0)];
    for (name, kind, frames, _) in all.into_iter().filter(|a| who.split(',').any(|w| w == a.0)) {
        let mut w = if std::env::var_os("PRATO").is_some() { prairie() } else { empty() };
        w.players[0].pos = vec3(40.0, 0.0, 40.0);
        let g = kind.grid(0);
        let half = (g.dims.as_vec3() * g.size * 0.5).with_y(0.0);
        let tall = g.dims.y as f32 * g.size;
        let from = (g.origin + half).with_y(0.0);
        let i = w.add(-from, 0.0, g);
        assert!(w.props[i].check().loose.is_empty() && w.props[i].check().crushed.is_empty(), "{name} intera non regge: {} {}", w.props[i].check().loose.len(), w.props[i].check().crushed.len());
        let hits: usize = std::env::var("COLPI").map_or(5, |c| c.parse().unwrap());
        println!("  {name}: intera {:.2}", w.props[i].check().load);
        let mut s = Strip { wide: 300, high: 330, from: Vec3::ZERO, zoom: 300.0 / (tall * 1.15), shots: vec![], turn: -0.6 };
        s.shot(&w);
        let (mut worst, mut sum, mut most) = (0.0f64, 0.0f64, 0);
        // il pezzo più grosso: per quanto è in aria, e quanto risale (non dovrebbe mai)
        let (mut air, mut rise, mut last) = (0, 0.0f32, None::<f32>);
        for t in 0..frames * 12 {
            // cariche una dopo l'altra lungo la facciata, come chi ci spara sul serio
            if t < 14 * hits && t % 14 == 0 {
                let mut out = Out::default();
                let x = half.x * (0.7 - 1.4 * (t / 14) as f32 / (hits - 1) as f32);
                let from = vec3(x, 0.9, half.z + 4.0);
                // `GIRO=1`: tutt'attorno, per ciò che perdendo la facciata resta in piedi
                let round = std::env::var("GIRO").is_ok();
                let turn = bevy::math::Quat::from_rotation_y((t / 14) as f32 / hits as f32 * std::f32::consts::TAU);
                let from = if round { turn * vec3(0.0, 0.9, half.length() + 4.0) } else { from };
                let dir = if round { turn * Vec3::NEG_Z } else { Vec3::NEG_Z };
                let far = w.raycast(from, dir, 40.0).0;
                w.blast(from + dir * (far - 0.1), &mut out);
                w.absorb(&mut out);
                println!("  {name}: {} colpi, carico {:.2}", t / 12 + 1, w.props[i].check().load);
            }
            let c = std::time::Instant::now();
            w.step(&[idle()]);
            let ms = c.elapsed().as_secs_f64() * 1e3;
            let top = |c: &Chunk| c.body.pose.transform_point(c.body.grid.origin + c.body.grid.dims.as_vec3() * c.body.grid.size * 0.5).y;
            let huge = w.chunks.iter().filter(|c| c.body.grid.count > 3000).max_by_key(|c| c.body.grid.count).map(top);
            if let Some(y) = huge {
                air += 1;
                rise += last.map_or(0.0, |l| (y - l).clamp(0.0, 0.3));
            }
            last = huge;
            if std::env::var_os("ALTO").is_some() && t % 24 == 0 && !w.chunks.is_empty() {
                let (mut under, mut all, mut who) = (0.0, 0.0, (0.0, 0));
                for c in &w.chunks {
                    let g = &c.body.grid;
                    let n = g.solid().filter(|&i| c.body.pose.transform_point(g.center(g.cell_of(i))).y < -0.15).count() as f32 * g.size.powi(3);
                    (under, all) = (under + n, all + g.count as f32 * g.size.powi(3));
                    if n > who.0 {
                        who = (n, c.body.id);
                    }
                }
                let big = w.chunks.iter().max_by_key(|c| c.body.grid.count).unwrap();
                let b = &w.phys.bodies[big.rb];
                println!("  SOTTO {t}: {under:.1} di {all:.0} m3, il peggiore {:.1} ({}); il grosso {} {:.0} t a {:.1}, va {:.1}", who.0, who.1, big.body.id, b.mass() / 1e3, b.center_of_mass().y, b.linvel().y);
            }
            (worst, sum, most) = (worst.max(ms), sum + ms, most.max(w.chunks.len()));
            if t % 48 == 47 && !w.chunks.is_empty() {
                // quanti pezzi di ogni misura, e quanta parte dell'edificio sono: se finisce tutto nelle prime, si scioglie
                let mut size = [(0, 0.0f32); 6];
                for v in w.chunks.iter().map(|c| c.body.grid.count as f32 * c.body.grid.size.powi(3)) {
                    let k = [0.06, 0.25, 1.0, 4.0, 16.0].iter().filter(|m| v > **m).count();
                    size[k] = (size[k].0 + 1, size[k].1 + v);
                }
                let all = w.props[i].n0 as f32 * w.props[i].body.grid.size.powi(3);
                let says: Vec<String> = size.iter().map(|(n, v)| format!("{n} ({:.0}%)", 100.0 * v / all)).collect();
                println!("  {name} {:.1} s: {}", t as f32 / 60.0, says.join("  "));
            }
            // `PASSO=5`: un'immagine ogni tanti passi, per guardare da vicino il primo secondo
            let each = std::env::var("PASSO").map_or(12, |p| p.parse().unwrap());
            if t % each == each - 1 {
                s.shot(&w);
            }
        }
        // uguale prima e dopo un ritocco di velocità: i pezzi cadono nello stesso identico modo
        println!("IMPRONTA {name}: {:.6}", w.chunks.iter().map(|c| c.body.pose.translation.length() as f64).sum::<f64>());
        println!("CROLLO {name}: resta {:.2}, pezzi max {most} fine {}, passo medio {:.2} ms peggiore {worst:.1}, il grosso in aria {air} passi e risale {rise:.2} m", w.props[i].body.grid.count as f32 / w.props[i].n0 as f32, w.chunks.len(), sum / (frames * 12) as f64);
        s.save(name, 8);
    }
}
/// Le cose lasciate lungo le strade stanno su da sole: se no vengono giù intere al primo colpo di striscio.
#[test]
fn le_tracce_si_reggono() {
    for (name, many, _) in traces::TRACES {
        for seed in 0..many {
            let c = Prop::new(0, Vec3::ZERO, 0.0, traces::sample(name, seed).unwrap()).check();
            assert!(c.loose.is_empty() && c.crushed.is_empty(), "{name} {seed}: {} {}", c.loose.len(), c.crushed.len());
        }
    }
}

/// Ogni missione trova posto in ogni zona: i posti ci sono, sono diversi, e stanno nella pianta.
#[test]
fn obiettivi_in_ogni_zona() {
    use super::quest::{Brief, Goal};
    let mut seen = [0; 3];
    let mut cotes = 0;
    for seed in 0..200 {
        let mut z = shift::Zone::roll(seed * 7919 + 3);
        seen[Goal::ALL.iter().position(|g| *g == z.goal()).unwrap()] += 1;
        assert!(z.count(nest::Kind::Womb) > 0, "seme {seed}: nessun Grembo");
        for goal in Goal::ALL {
            z.brief = Brief::plain(goal);
            let mut at = z.stations();
            let want = if goal == Goal::Mother { 0 } else { goal.rule().many };
            assert_eq!(at.len(), want, "seme {seed}, {goal:?}");
            at.sort();
            at.dedup();
            assert!(at.len() == want && at.iter().all(|k| *k < z.yards.len()));
            if let Some(k) = z.cote() {
                cotes += (goal == Goal::Hold) as u32;
                assert!(!at.contains(&k));
            }
        }
    }
    println!("OBIETTIVI: {seen:?} su 200, gabbie di colombe {cotes}");
    assert!(seen.iter().all(|n| *n > 40) && (90..190).contains(&cotes));
}

/// Una zona qualsiasi con questa missione.
fn mission(goal: super::quest::Goal, f: impl FnOnce(&mut super::quest::Brief)) -> World {
    let mut z = shift::Zone::roll(7 * 7919 + 3);
    z.brief = super::quest::Brief::plain(goal);
    f(&mut z.brief);
    World::shift(z, 1, &false.into()).unwrap()
}
/// Fa tutti i posti di una missione, uno dopo l'altro, togliendo di mezzo chi arriva.
fn fulfil(goal: super::quest::Goal) {
    use super::quest::State;
    let mut w = mission(goal, |_| ());
    let r = goal.rule();
    let n = w.shift.as_ref().unwrap().quest.posts.len();
    assert_eq!(n, r.many);
    let idle = Input { arm: Arm::Scraper, ..Default::default() };
    let mut met = 0;
    for k in 0..n {
        let q = &w.shift.as_ref().unwrap().quest.posts[k];
        let (at, far) = (q.at, if q.work.is_some() { 6.0 } else { 2.2 });
        let stand = if goal == super::quest::Goal::Mother {
            w.clear_spot(at)
        } else {
            // dal lato dove c'è posto
            let all = (0..12).map(|i| Vec2::from_angle(i as f32 * TAU / 12.0) * far).map(|d| w.clear_spot(w.soil.on(at + vec3(d.x, 0.0, d.y))));
            all.min_by(|a, b| a.distance(at).total_cmp(&b.distance(at))).unwrap()
        };
        w.players[0].pos = stand;
        assert!(!w.won());
        w.step(&[Input { hand: true, ..idle }]);
        let state = |w: &World| w.shift.as_ref().unwrap().quest.posts[k].state;
        assert!(matches!(state(&w), State::Busy(_)), "{goal:?} {k}: {:?} a {:.1} m", state(&w), stand.distance(at));
        if r.far < 100.0 {
            // lontano si ferma
            w.players[0].pos = w.soil.on(at + vec3(60.0, 0.0, 0.0));
            let was = state(&w);
            w.step(&[idle]);
            assert_eq!(was, state(&w));
        }
        let mut t = 0;
        while !matches!(state(&w), State::Done | State::Lost) && t < 60 * 190 {
            w.players[0].pos = stand;
            w.players[0].hp = 100.0;
            w.step(&[idle]);
            met = met.max(w.pack.len() + w.fleas.len());
            if t % 40 == 0 {
                calm(&mut w);
            }
            t += 1;
        }
        println!("OBIETTIVO {goal:?} {k}: {:.0} s, fino a {met} nemici, rovina {:.2}", t as f32 * DT, w.shift.as_ref().unwrap().quest.doom);
        assert_eq!(state(&w), State::Done);
    }
    assert!(w.won() && met > 4);
}
#[test]
fn obiettivo_faro() {
    fulfil(super::quest::Goal::Hold);
}
#[test]
fn obiettivo_anime() {
    fulfil(super::quest::Goal::Souls);
}
#[test]
fn obiettivo_demolizione() {
    fulfil(super::quest::Goal::Raze);
}
#[test]
fn obiettivo_incursione() {
    fulfil(super::quest::Goal::Raid);
}
#[test]
fn obiettivo_cariche() {
    fulfil(super::quest::Goal::Plant);
}
#[test]
fn obiettivo_nido_madre() {
    fulfil(super::quest::Goal::Mother);
}
#[test]
fn obiettivo_campana() {
    fulfil(super::quest::Goal::Belfry);
}
/// Radere tutto: una struttura cade quando le si toglie abbastanza roba, e poi la missione è fatta.
#[test]
fn obiettivo_radere_al_suolo() {
    let mut w = mission(super::quest::Goal::Ashes, |_| ());
    let idle = Input { arm: Arm::Scraper, ..Default::default() };
    let spots: Vec<Vec3> = w.shift.as_ref().unwrap().quest.posts.iter().map(|p| p.at).collect();
    assert_eq!(spots.len(), 6);
    w.step(&[idle]);
    assert!(w.shift.as_ref().unwrap().quest.count() == 0);
    let mut blasts = 0;
    for (k, at) in spots.into_iter().enumerate() {
        for i in 0..40 {
            if w.shift.as_ref().unwrap().quest.posts[k].over() {
                break;
            }
            let mut out = Out::default();
            w.blast(at + vec3((i as f32 * 2.4).cos() * 2.0, 0.5 + (i % 8) as f32, (i as f32 * 2.4).sin() * 2.0), &mut out);
            blasts += 1;
            for _ in 0..21 {
                w.players[0].hp = 100.0;
                w.step(&[idle]);
            }
        }
        let p = &w.shift.as_ref().unwrap().quest.posts[k];
        let now = w.props.iter().find(|x| Some(x.body.id) == p.prop).map_or(0, |x| x.body.grid.count);
        println!("RADERE {k} {:?}: {blasts} esplosioni finora, vita {:.2}, cubi {now}", p.work, p.life);
        assert!(p.over(), "struttura {k}");
    }
    println!("RADERE: {blasts} esplosioni per sei strutture");
    assert!(w.won());
}
/// Ogni missione si può perdere, e quando succede ci tirano su.
#[test]
fn missioni_che_si_perdono() {
    use super::quest::{Goal, State};
    use super::shift::{End, Phase};
    let idle = Input { arm: Arm::Scraper, ..Default::default() };
    for goal in [Goal::Hold, Goal::Souls, Goal::Raze, Goal::Ashes] {
        let mut w = mission(goal, |_| ());
        let mut t = 0;
        let mut last = 0.0;
        let quick = |s: &mut shift::Shift, last: &mut f32| {
            // il tempo corre: qui conta che la barra salga da sola fino in fondo
            if matches!(goal, Goal::Raze | Goal::Ashes) && s.quest.lost.is_none() {
                assert!(s.quest.doom >= *last);
                s.quest.doom += 0.002;
                *last = s.quest.doom;
            }
        };
        while !matches!(w.shift.as_ref().unwrap().phase, Phase::Done(_)) && t < 60 * 200 {
            let s = w.shift.as_mut().unwrap();
            quick(s, &mut last);
            if matches!(goal, Goal::Hold | Goal::Souls) && s.quest.busy().is_none() && s.quest.lost.is_none() {
                let at = s.quest.posts.iter().find(|p| p.state == State::Shut).unwrap().at;
                w.players[0].pos = w.clear_spot(w.soil.on(at + vec3(0.0, 0.0, 2.2)));
                w.step(&[Input { hand: true, ..idle }]);
                // e la si abbandona
                w.players[0].pos = w.soil.on(at + vec3(80.0, 0.0, 0.0));
            }
            w.players[0].hp = 100.0;
            w.step(&[idle]);
            t += 1;
        }
        let s = w.shift.as_ref().unwrap();
        println!("PERSA {goal:?} in {:.0} s, rovina {:.2}, {:?}", t as f32 * DT, s.quest.doom, s.phase);
        assert!(s.phase == Phase::Done(End::Failed) && !w.won());
    }
}
/// Le strutture della guerra cambiano la zona, e la gabbia dà la sua colomba una volta sola.
#[test]
fn strutture_della_guerra_in_zona() {
    use super::war::Work;
    let idle = Input { arm: Arm::Scraper, ..Default::default() };
    let z = (1..60).map(|k| shift::Zone::roll(k * 7919 + 3)).find(|z| z.cote().is_some()).unwrap();
    let [plain, mut w] = [0, 0b11111].map(|works| {
        let mut z = z.clone();
        z.brief = super::quest::Brief::plain(super::quest::Goal::Purge);
        z.brief.works = works;
        World::shift(z, 1, &false.into()).unwrap()
    });
    let holes = |w: &World| w.nests.iter().map(|n| n.throats.len()).sum::<usize>();
    println!("STRUTTURE: gole {} e {}, cose {} e {}", holes(&plain), holes(&w), plain.props.len(), w.props.len());
    assert!(holes(&w) > holes(&plain) && w.props.len() > plain.props.len() + 5);
    assert!(w.shift.as_ref().unwrap().zone.brief.has(Work::Thorns) && w.curse == (true, true));
    assert!(super::breed::litter(3, true).iter().all(|k| k.gun.is_some()));
    let at = w.shift.as_ref().unwrap().cote.as_ref().expect("una gabbia").at;
    w.players[0].pos = w.clear_spot(w.soil.on(at + vec3(0.0, 0.0, 1.6)));
    for _ in 0..3 {
        w.step(&[Input { hand: true, ..idle }]);
        w.step(&[idle]);
    }
    assert_eq!(w.shift.as_ref().unwrap().eyes, 1);
}

/// Siepi e muretti in pendenza stanno fermi: fra la posa di prima e quella di adesso non c'è niente da percorrere.
#[test]
fn chi_segue_il_pendio_non_traballa() {
    let mut w = World::range(Mode::Dummy, 1);
    for (k, kind) in [flora::Kind::Hedge, flora::Kind::Drywall].into_iter().enumerate() {
        let i = w.add_leaning(vec3(20.0 + 5.0 * k as f32, 0.0, 20.0), 0.4, 0.2, kind.grid(1));
        w.step(&[Input::default()]);
        assert!(w.props[i].body.prev == w.props[i].body.pose, "{kind:?}");
    }
}

/// Sullo sporco sono più veloci e incassano di più; tolto lo sporco tornano come gli altri.
#[test]
fn sporco_nutre_i_nemici() {
    let (mut w, inp) = filthy();
    calm(&mut w);
    let p = w.players[0].pos;
    w.spawn_flayed(p + inp.ray_d.with_y(0.0).normalize() * 3.0, 0.0, Mode::Dummy);
    steps(&mut w, inp, 30);
    let fed = w.pack[0].fed;
    let mut out = Out::default();
    let at = w.pack[0].pos;
    w.wash(at, 4.0, &mut out);
    steps(&mut w, inp, 120);
    println!("SPORCO: nutrito {fed:.2}, dopo la pulizia {:.2}", w.pack[0].fed);
    assert!(fed > 0.5 && w.pack[0].fed < 0.1);
    let shot = &super::arms::PUNCH;
    assert!(nest::dulled(shot, 1.0).power < shot.power * 0.7 && nest::dulled(shot, 0.0).power == shot.power);
}

/// Più il livello è alto e più il turno dura, più gente arriva; mai più di quanta ne sta in campo.
#[test]
fn difficolta_che_sale() {
    let seed = 5;
    let mut w = World::shift(shift::Zone::roll(seed), 1, &false.into()).unwrap();
    let s = w.shift.as_mut().unwrap();
    let mut last = 0;
    for rank in 1..=9 {
        (s.zone.rank, s.time) = (rank, 0.0);
        let (a, b) = s.swell((4, 16));
        s.time = 1200.0;
        let (c, d) = s.swell((4, 16));
        println!("LIVELLO {rank}: {a}+{b}, dopo venti minuti {c}+{d}");
        assert!(a + b >= last && c + d >= a + b && c + d < 100);
        last = a + b;
    }
    s.zone.rank = 3;
    s.time = 0.0;
    assert_eq!(s.swell((4, 16)), (4, 16));
}

/// Quanto costano le forme uguali per ogni zona, e quanto i coperchi dei nidi di una.
#[test]
#[ignore]
fn misura_forme_dei_nidi() {
    let t = std::time::Instant::now();
    lair::warm(vec![]);
    println!("uguali {:.1} s", t.elapsed().as_secs_f32());
    let z = shift::Zone::of(4, scape::Biome::Fields);
    println!("pianta {:.1} s", t.elapsed().as_secs_f32());
    let lids: Vec<_> = z.nests.iter().flat_map(|n| n.kind.plan().turn(n.dir).lids()).map(|l| l.2).collect();
    println!("{} coperchi", lids.len());
    lair::warm(lids);
    println!("coperchi {:.1} s", t.elapsed().as_secs_f32());
}

/// Davanti a un nido appena svegliato: quanti nemici ci sono, quanti sanno di chi gioca, quanto è vicino il più vicino.
#[test]
#[ignore]
fn misura_chi_arriva_addosso() {
    let seed = std::env::var("SEME").ok().and_then(|v| v.parse().ok()).unwrap_or(4);
    let mut w = World::shift(shift::Zone::of(seed, scape::Biome::Fields), 1, &std::sync::atomic::AtomicBool::new(false)).unwrap();
    for k in 0..w.nests.len().min(3) {
        let (at, _) = w.doorstep(k);
        let p = &mut w.players[0];
        (p.pos, p.prev, p.vel, p.drop) = (at, at, Vec3::ZERO, false);
        for t in 0..60 * 40 {
            w.players[0].hp = 100.0;
            let inp = bot::play(&mut w, k, t, 1 + k as i32);
            w.step(&[inp]);
            if t % 240 == 239 {
                let me = w.players[0].pos;
                let all: Vec<(f32, bool)> = w.pack.iter().map(|f| (f.pos.distance(me), f.mind.aware())).chain(w.fleas.iter().map(|f| (f.pos.distance(me), f.mind.aware()))).collect();
                let near = all.iter().map(|a| a.0).fold(999.0, f32::min);
                println!("NIDO {k} a {} s: {} nemici, {} svegli, {} entro 30 m, il più vicino a {near:.0} m", t / 60, all.len(), all.iter().filter(|a| a.1).count(), all.iter().filter(|a| a.0 < 30.0).count());
            }
        }
        (w.pack, w.fleas) = (vec![], vec![]);
    }
}

/// Una marcia dall'atterraggio al primo nido: ogni dieci secondi quanti demoni si vedono, quanti gli stanno addosso, e quanto costa un passo.
#[test]
#[ignore]
fn misura_affollamento() {
    let seed = std::env::var("SEME").ok().and_then(|v| v.parse().ok()).unwrap_or(4);
    let mut w = World::shift(shift::Zone::of(seed, scape::Biome::Fields), 1, &std::sync::atomic::AtomicBool::new(false)).unwrap();
    crate::diary::notes().iter().for_each(|n| println!("{n}"));
    let land = w.shift.as_ref().unwrap().zone.land;
    let k = (0..w.nests.len()).filter(|k| !w.nests[*k].lone()).min_by(|a, b| w.nests[*a].at.distance(vec3(land.x, 0.0, land.y)).total_cmp(&w.nests[*b].at.distance(vec3(land.x, 0.0, land.y)))).unwrap();
    let at = w.soil.on(vec3(land.x, 0.0, land.y));
    let p = &mut w.players[0];
    (p.pos, p.prev, p.vel, p.drop) = (at, at, Vec3::ZERO, false);
    let (mut hurt, mut last, mut worst, mut t0) = (0.0, 100.0, 0.0f32, std::time::Instant::now());
    for t in 0..60 * 180 {
        hurt += (last - w.players[0].hp).max(0.0);
        w.players[0].hp = 100.0;
        last = 100.0;
        let inp = bot::play(&mut w, k, t, 2);
        let s = std::time::Instant::now();
        w.step(&[inp]);
        worst = worst.max(s.elapsed().as_secs_f32() * 1e3);
        if t % 600 == 599 {
            let me = w.players[0].pos;
            let all: Vec<(f32, bool)> = w.pack.iter().map(|f| (f.pos.distance(me), f.mind.aware())).chain(w.fleas.iter().map(|f| (f.pos.distance(me), f.mind.aware()))).collect();
            println!(
                "{:>3} s, al nido {:.0} m: {} nemici, {} entro 80 m, {} svegli entro 35 m; uccisi {}; danni {hurt:.0}; passo medio {:.1} ms, peggiore {worst:.0}",
                (t + 1) / 60, w.nests[k].at.distance(me), all.len(), all.iter().filter(|a| a.0 < 80.0).count(), all.iter().filter(|a| a.0 < 35.0 && a.1).count(), w.kills + w.squashed, t0.elapsed().as_secs_f32() * 1e3 / 600.0
            );
            (hurt, worst, t0) = (0.0, 0.0, std::time::Instant::now());
        }
    }
}

/// Le pattuglie senza un corpo sono sagome da lontano: a chi stava in un nido correvano addosso e gli restavano attaccate.
#[test]
fn le_sagome_non_arrivano_addosso() {
    let stop = std::sync::atomic::AtomicBool::new(false);
    let mut w = World::shift(shift::Zone::roll(1), 1, &stop).unwrap();
    let me = w.soil.on(w.nests[0].at);
    let mut born = 0;
    let s = w.shift.as_mut().unwrap();
    s.bands.truncate(2);
    for (b, x) in s.bands.iter_mut().zip([-1.0, 1.0]) {
        (b.at, b.called) = (Vec2::new(me.x, me.z) + Vec2::new(x * 90.0, 30.0), true);
    }
    for f in 0..60 * 25 {
        let had = w.shift.as_ref().unwrap().bands.len();
        let p = &mut w.players[0];
        (p.pos, p.prev, p.hp, p.drop, p.vel) = (me, me, 100.0, false, Vec3::ZERO);
        w.step(&[Input::default()]);
        let s = w.shift.as_ref().unwrap();
        for b in s.bands.iter().filter(|b| b.called) {
            let d = b.at.distance(Vec2::new(me.x, me.z));
            assert!(d > 40.0, "una sagoma a {d:.0} m");
        }
        born += had.saturating_sub(s.bands.len());
        if f % 150 == 0 {
            let all: Vec<_> = s.bands.iter().map(|b| (b.at.distance(Vec2::new(me.x, me.z)) as i32, b.called, w.in_nest(w.soil.on(Vec3::new(b.at.x, 0.0, b.at.y))))).collect();
            println!("{f}: {all:?} vivi {} attesa {}", w.alive(), w.due.len());
        }
    }
    assert!(born > 0, "nessuna ha preso corpo");
}
/// Si arriva dentro la zona, non sul suo confine.
#[test]
fn si_atterra_lontano_dal_buio() {
    for seed in 1..=40 {
        let z = shift::Zone::roll(seed);
        for p in [z.land, z.lift] {
            assert!(gloom::depth(p) < -100.0, "seme {seed}: a {:.0} m dal buio", -gloom::depth(p));
        }
    }
}

/// Marco: "finché c'è anche solo un mattone collegato il piano sopra non cadrà". Un edificio tagliato tutto attorno a un metro da
/// terra, che tocca ancora solo con un angolo di muro: su un terreno piano o storto, il piano sopra viene giù.
#[test]
fn un_angolo_di_muro_non_regge_un_piano() {
    use flora::Kind::*;
    for kind in [Belfry(0), House(2), House(7), Farm(3), Church(0), Barn(1)] {
        for (sunk, keep) in [(false, 0.3f32), (true, 0.3), (true, 0.8)] {
            let mut p = Prop::new(0, Vec3::ZERO, 0.0, kind.grid(0));
            if sunk {
                p.root(|q| if q.x < 0.0 { 0.5 } else { -0.5 }, false);
            }
            let g = &mut p.body.grid;
            let lo = g.solid().map(|i| g.cell_of(i)).filter(|c| c.y == 3).fold(IVec3::MAX, |a, c| a.min(c));
            let dead: Vec<usize> = g.solid().filter(|&i| {
                let c = g.cell_of(i);
                let d = (c - lo).as_vec3() * g.size;
                (1.0..1.6).contains(&((c.y as f32 + 0.5) * g.size)) && !(d.x < keep && d.z < keep)
            }).collect();
            let high = |g: &Grid| g.solid().filter(|&i| g.cell_of(i).y as f32 * g.size > 2.2).count() as f32;
            let all = high(g);
            dead.iter().for_each(|&i| _ = g.remove(i));
            for _ in 0..20 {
                let c = p.check();
                if c.loose.is_empty() && c.crushed.is_empty() {
                    break;
                }
                c.loose.into_iter().chain(c.crushed).for_each(|i| _ = p.body.grid.remove(i));
            }
            let left = high(&p.body.grid) / all;
            assert!(left < 0.05, "{kind:?}, terreno storto {sunk}: su {keep} m di muro resta su il {:.0}%", left * 100.0);
        }
    }
}

/// Ogni struttura del gioco, intatta: quanto lavora l'unione messa peggio. Da 1 in su cadrebbe da sola.
#[test]
#[ignore]
fn misura_sforzi_tutto() {
    let mut all: Vec<(String, Vec<Prop>)> = vec![];
    use flora::Kind::*;
    let kinds: Vec<_> = (0..40u32).map(|n| House(n * 977 + n)).chain((0..14).map(|n| Farm(n * 977 + n))).chain((0..8).map(Belfry)).chain((0..8).map(Church)).chain((0..10).map(Barn)).chain([Fountain, Well, Stall, Drywall, Scarecrow, Bale]).collect();
    all.extend(kinds.into_iter().map(|k| (format!("{k:?}"), vec![Prop::new(0, Vec3::ZERO, 0.0, k.grid(0))])));
    let only = scape::Biome::ALL.into_iter().flat_map(places::Place::of).map(|p| (outpost::Spot::Only(p), 1));
    for (spot, n) in outpost::MIX.into_iter().chain(only) {
        for k in 0..n {
            let spot = if let outpost::Spot::Yard(_) = spot { outpost::Spot::Yard(k) } else { spot };
            all.push((format!("{spot:?}"), spot.build(k as u32).into_iter().map(|(_, yaw, g)| Prop::new(0, Vec3::ZERO, yaw, g)).collect()));
        }
    }
    for (name, many, _) in traces::TRACES {
        all.push((name.into(), (0..many).map(|s| Prop::new(0, Vec3::ZERO, 0.0, traces::sample(name, s).unwrap())).collect()));
    }
    if let Ok(w) = std::env::var("CHI") {
        all.retain(|a| w.split(',').any(|w| a.0.contains(w)));
    }
    for kind in if std::env::var("CHI").is_ok() { vec![] } else { KINDS.to_vec() } {
        all.push((format!("nido {kind:?}"), nest(kind).props.iter().map(|p| p.copy()).collect()));
    }
    let mut peak = std::collections::BTreeMap::<String, f32>::new();
    for (name, props) in all {
        for (n, p) in props.iter().enumerate() {
            let t = std::time::Instant::now();
            let c = p.check();
            let ms = t.elapsed().as_secs_f32() * 1e3;
            let g = &p.body.grid;
            if !c.loose.is_empty() || !c.crushed.is_empty() || c.more {
                let at = c.loose.iter().chain(&c.crushed).next().map(|&i| (matter::of(g.cells[i]).name, g.center(g.cell_of(i))));
                println!("CADE {name} {n}: {} + {} di {} cubetti da {}, {ms:.0} ms, carico {:.2}, ancora {}, {at:.1?}", c.loose.len(), c.crushed.len(), g.count, g.size, c.load, c.more);
            } else if ms > 80.0 {
                println!("LENTO {name} {n}: {} cubetti, {ms:.0} ms, carico {:.2}", g.count, c.load);
            }
            let e = peak.entry(name.clone()).or_default();
            *e = e.max(c.load);
        }
    }
    peak.into_iter().filter(|p| p.1 > 1.0).for_each(|(n, k)| println!("{n}: {k:.2}"));
}

/// Le unioni troppo cariche di una struttura intera: `CHI=Mill`.
#[test]
#[ignore]
fn vedi_sforzi() {
    let who = std::env::var("CHI").unwrap();
    for p in scape::Biome::ALL.into_iter().flat_map(places::Place::of).filter(|p| who.split(',').any(|w| w == format!("{p:?}"))) {
        for (n, (_, yaw, g)) in outpost::Spot::Only(p).build(0).into_iter().enumerate() {
            let p = Prop::new(0, Vec3::ZERO, yaw, g);
            if p.check().load < 1.0 {
                continue;
            }
            let mut s = truss::Truss::new(&p, &[]);
            s.solve();
            let g = &p.body.grid;
            println!("{who} {n}: cubetti da {}, {:?}, origine {:.1}", g.size, g.dims, g.origin);
            let mut all: Vec<usize> = (0..s.bonds.len()).filter(|&k| s.strain(k) > 1.0).collect();
            all.sort_by(|a, b| s.strain(*b).total_cmp(&s.strain(*a)));
            for k in all.into_iter().take(14) {
                let b = &s.bonds[k];
                let c = b.cells[0] as usize;
                println!("   {:.2} {} {:?} t/m2, {} cubetti, a {:.1}", s.strain(k), matter::of(g.cells[c]).name, b.now.map(|v| (v / 1e3).round()), b.cells.len(), g.center(g.cell_of(c)));
            }
        }
    }
}

/// Quante cariche al piede, tutt'attorno, servono a far venire giù il grosso di un edificio, e quanto muro resta in quel momento.
#[test]
#[ignore]
fn misura_cariche() {
    use flora::Kind::*;
    let kinds = [Belfry(0), Belfry(3), House(2), House(7), House(4), House(978), House(4890), Farm(3), Church(1), Barn(1)];
    let next = std::sync::atomic::AtomicUsize::new(0);
    std::thread::scope(|s| (0..2).for_each(|_| _ = s.spawn(|| while let Some(kind) = kinds.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
        let g = kind.grid(0);
        let half = (g.dims.as_vec3() * g.size * 0.5).with_y(0.0);
        let from = (g.origin + half).with_y(0.0);
        let mut w = empty();
        w.players[0].pos = vec3(60.0, 0.0, 60.0);
        let i = w.add(-from, 0.0, g);
        let foot = |w: &World| w.props[i].body.grid.solid().filter(|&c| (1..6).contains(&w.props[i].body.grid.cell_of(c).y)).count() as f32;
        let (all, wall) = (w.props[i].body.grid.count, foot(&w));
        let hits = 20;
        let (mut says, mut slow) = (String::from("mai"), 0.0f32);
        'on: for k in 0..hits {
            let turn = bevy::math::Quat::from_rotation_y((k * 7 % hits) as f32 / hits as f32 * TAU);
            let (from, dir) = (turn * vec3(0.0, 0.9, half.length() + 4.0), turn * Vec3::NEG_Z);
            let mut out = Out::default();
            let far = w.raycast(from, dir, 40.0).0;
            w.blast(from + dir * (far - 0.1), &mut out);
            w.absorb(&mut out);
            let had = foot(&w);
            for _ in 0..40 {
                let t = std::time::Instant::now();
                w.step(&[idle()]);
                slow = slow.max(t.elapsed().as_secs_f32() * 1e3);
                if w.props[i].body.grid.count < all * 7 / 10 {
                    says = format!("alla carica {} col {:.0}% del muro di base", k + 1, 100.0 * had / wall);
                    break 'on;
                }
            }
        }
        println!("{kind:?}: {says}, passo peggiore {slow:.0} ms");
    })));
}

/// Chi trema: quanta strada fa la punta più lontana di ogni pezzo in mezzo secondo, tolta quella che la porta da qualche parte.
fn trembling(w: &mut World) -> Vec<(u32, f32, usize, bool)> {
    let tip = |c: &Chunk| {
        let g = &c.body.grid;
        (0..8).map(|k| c.body.pose.transform_point(g.origin + g.dims.as_vec3() * g.size * vec3((k & 1) as f32, (k >> 1 & 1) as f32, (k >> 2) as f32))).collect::<Vec<_>>()
    };
    let first: std::collections::HashMap<u32, Vec<Vec3>> = w.chunks.iter().map(|c| (c.body.id, tip(c))).collect();
    let mut last = first.clone();
    let mut path = std::collections::HashMap::<u32, f32>::new();
    for _ in 0..30 {
        w.step(&[idle()]);
        for c in &w.chunks {
            let Some(l) = last.get_mut(&c.body.id) else { continue };
            let now = tip(c);
            *path.entry(c.body.id).or_default() += now.iter().zip(&*l).map(|(a, b)| a.distance(*b)).fold(0.0, f32::max);
            *l = now;
        }
    }
    let mut all: Vec<_> = w.chunks.iter().filter_map(|c| {
        let net = tip(c).iter().zip(first.get(&c.body.id)?).map(|(a, b)| a.distance(*b)).fold(0.0, f32::max);
        Some((c.body.id, path.get(&c.body.id)? - net, c.body.grid.count, w.phys.bodies[c.rb].is_sleeping()))
    }).collect();
    all.sort_by(|a, b| b.1.total_cmp(&a.1));
    all
}
/// Marco: "alcune strutture quando cadono sopra ad altre vibrano". Una torre tagliata dal lato di un altro edificio ci cade sopra:
/// dopo un po' le macerie sono ferme, e nessuna si rifà di continuo. `TUTTE=1` guarda anche gli altri casi.
#[test]
fn le_macerie_addosso_a_un_edificio_si_fermano() {
    use flora::Kind::*;
    let all = [("torre su casa", Belfry(0), House(4)), ("torre su fienile", Belfry(1), Barn(1)), ("casa su casa", House(4), House(7)), ("campanile su torre", Belfry(3), Belfry(2))];
    let many = if std::env::var("TUTTE").is_ok() { all.len() } else { 2 };
    std::thread::scope(|s| all.iter().take(many).for_each(|&(name, top, under)| _ = s.spawn(move || {
        let mut w = prairie();
        w.players[0].pos = vec3(60.0, 0.0, 60.0);
        let put = |w: &mut World, k: flora::Kind, at: Vec3| {
            let g = k.grid(0);
            let half = (g.dims.as_vec3() * g.size * 0.5).with_y(0.0);
            let from = (g.origin + half).with_y(0.0);
            (w.add(at - from, 0.0, g), half)
        };
        let (_, a) = put(&mut w, top, Vec3::ZERO);
        let b = under.grid(0);
        let gap: f32 = std::env::var("VICOLO").map_or(5.0, |v| v.parse().unwrap());
        put(&mut w, under, vec3(0.0, 0.0, a.z + b.dims.z as f32 * b.size * 0.5 + gap));
        let mut says = vec![];
        let mut last = (0.0, 0);
        let (mut fell, mut over) = (None, false);
        for t in 0..1000 {
            // si mina finché non parte
            if fell.is_none() && w.chunks.iter().any(|c| c.body.grid.count > 3000) {
                fell = Some(t);
            }
            if fell.is_none() && t % 14 == 0 {
                // solo il muro verso la casa, da tutte e due le parti insieme: dove non c'è più, il colpo scaverebbe quello dietro, e cadrebbe di là
                let spots = (0..16).map(|k| vec3(a.x * [0.7, -0.7, 0.5, -0.5, 0.3, -0.3, 0.1, -0.1][k % 8], 0.9 + 0.7 * (k / 8) as f32, a.z + 0.9));
                if let Some((from, hit)) = spots.map(|p| (p, w.raycast(p, Vec3::NEG_Z, 40.0).0)).find(|s| s.1 < 2.2) {
                    let mut out = Out::default();
                    w.blast(from + Vec3::NEG_Z * (hit - 0.1), &mut out);
                    w.absorb(&mut out);
                }
            }
            over |= t > 200 && w.chunks.iter().any(|c| c.body.grid.count > 200 && w.phys.bodies[c.rb].center_of_mass().z > a.z + 2.0);
            w.step(&[idle()]);
            if t >= 240 && t % 120 == 0 {
                let was: std::collections::HashSet<u32> = w.chunks.iter().map(|c| c.body.id).collect();
                let all = trembling(&mut w);
                last = (all.iter().map(|a| a.1).sum::<f32>(), w.chunks.iter().filter(|c| !was.contains(&c.body.id)).count());
                says.push(format!("{} s {:.1} m, {} svegli, {} nuovi", t / 60, last.0, all.iter().filter(|a| !a.3).count(), last.1));
            }
        }
        // il suo peso conta: ciò che le sta sotto cede
        let left = w.props[1].body.grid.count as f32 / w.props[1].n0 as f32;
        println!("{name}: cade a {fell:?}; di sotto resta {left:.2}; {}", says.join("; "));
        assert!(fell.is_some_and(|t| t < 400) && over, "{name}: non ci cade sopra");
        assert!(many > 2 || left < 0.8, "{name}: centinaia di tonnellate addosso, e resta in piedi {left:.2}");
        assert!(last.0 < 5.0 && last.1 < 8, "{name}: le macerie tremano ancora: {last:?}");
    })));
}

/// Quante case a caso hanno bisogno di una muratura migliore per stare su da intatte, e quanto.
#[test]
#[ignore]
fn misura_muratura() {
    use flora::Kind::*;
    let kinds: Vec<_> = (0..40u32).flat_map(|n| [Belfry(n), Barn(n * 7919 + 15), Church(n * 7919 + 15), House(n * 7919 + 15), Farm(n * 7919 + 15)]).chain([Belfry(15), Barn(236142)]).collect();
    let next = std::sync::atomic::AtomicUsize::new(0);
    std::thread::scope(|s| (0..3).for_each(|_| _ = s.spawn(|| while let Some(k) = kinds.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
        let f = flora::firm(&k.grid(0));
        if f > 1.0 {
            println!("{k:?}: {f}");
        }
    })));
}

/// Dove va una torre minata da un lato: `YAW` 0 o 1 gira la porta, `SOTTO=1` mette una casa davanti.
#[test]
#[ignore]
fn vedi_la_torre_andare() {
    use flora::Kind::*;
    let yaw = std::env::var("YAW").map_or(0.0, |v| v.parse::<f32>().unwrap()) * std::f32::consts::PI;
    for kind in [Belfry(0), Belfry(1), Belfry(3)] {
        let mut w = empty();
        w.players[0].pos = vec3(60.0, 0.0, 60.0);
        let g = kind.grid(0);
        let a = (g.dims.as_vec3() * g.size * 0.5).with_y(0.0);
        let from = (g.origin + a).with_y(0.0);
        w.add(-(bevy::math::Quat::from_rotation_y(yaw) * from), yaw, g);
        let mut fell = None;
        for t in 0..700 {
            if fell.is_none() && w.chunks.iter().any(|c| c.body.grid.count > 3000) {
                fell = Some(t);
            }
            if fell.is_none() && t % 14 == 0 {
                let spots = (0..16).map(|k| vec3(a.x * [0.7, -0.7, 0.5, -0.5, 0.3, -0.3, 0.1, -0.1][k % 8], 0.9 + 0.7 * (k / 8) as f32, a.z + 0.9));
                if let Some((from, hit)) = spots.map(|p| (p, w.raycast(p, Vec3::NEG_Z, 40.0).0)).find(|s| s.1 < 2.2) {
                    let mut out = Out::default();
                    w.blast(from + Vec3::NEG_Z * (hit - 0.1), &mut out);
                    w.absorb(&mut out);
                }
            }
            w.step(&[idle()]);
            if let Some(f) = fell && (t - f) % 12 == 0 && t < f + 200 {
                // tutto ciò che è caduto, pesato: se va da una parte sola la torre si è ribaltata di là
                let (mut mid, mut vel, mut mass) = (Vec3::ZERO, Vec3::ZERO, 0.0);
                for c in &w.chunks {
                    let b = &w.phys.bodies[c.rb];
                    (mid, vel, mass) = (mid + b.center_of_mass() * b.mass(), vel + b.linvel() * b.mass(), mass + b.mass());
                }
                let c = w.chunks.iter().max_by_key(|c| c.body.grid.count).unwrap();
                println!("  {kind:?} {t}: tutto a {:.1} va {:.1}; il grosso {} a {:.1} va {:.1}, alto {:.2}", mid / mass, vel / mass, c.body.grid.count, w.phys.bodies[c.rb].center_of_mass(), c.vel, c.body.pose.rotation * Vec3::Y);
            }
        }
        println!("{kind:?} caduta a {fell:?}");
    }
}

/// Mezza casa staccata non resta in bilico su un pilastro: minata tutt'attorno da angoli diversi, ogni pezzo grosso finisce a
/// terra, o posa su abbastanza muro. Torna chi è fermo e alto da più di un secondo: quando, quante tonnellate, quanta parte ne
/// dovrebbe cadere, quanto è carico, su quanti metri quadri posa.
fn perched(kind: flora::Kind, turn: f32, many: usize, sunk: f32) -> Vec<(usize, f32, (f32, f32, f32))> {
    let mut w = if sunk > 0.0 { prairie() } else { empty() };
    w.players[0].pos = vec3(40.0, 0.0, 40.0);
    let g = kind.grid(0);
    let half = (g.dims.as_vec3() * g.size * 0.5).with_y(0.0);
    let from = (g.origin + half).with_y(0.0);
    w.add(-from - Vec3::Y * sunk, 0.0, g);
    let (mut still, mut bad) = (std::collections::HashMap::<u32, u32>::new(), vec![]);
    for t in 0..14 * many + 240 {
        if t < 14 * many && t % 14 == 0 {
            let turn = bevy::math::Quat::from_rotation_y(turn + (t / 14) as f32 / many as f32 * std::f32::consts::TAU);
            let (from, dir) = (turn * vec3(0.0, 0.9, half.length() + 4.0), turn * Vec3::NEG_Z);
            let far = w.raycast(from, dir, 40.0).0;
            if far < 2.0 * half.length() + 5.0 {
                let mut out = Out::default();
                w.blast(from + dir * (far - 0.1), &mut out);
                w.absorb(&mut out);
            }
        }
        // lo stesso punto del muro, prima e dopo: a chi perde il piede il baricentro sale, ma lui non si è mosso
        let was: std::collections::HashMap<u32, (Vec3, f32)> = w.chunks.iter().map(|c| {
            let mid = w.phys.bodies[c.rb].center_of_mass();
            (c.body.id, (c.body.pose.inverse_transform_point(mid), mid.y))
        }).collect();
        w.step(&[idle()]);
        for c in &w.chunks {
            let b = &w.phys.bodies[c.rb];
            let up = was.get(&c.body.id).map_or(f32::MIN, |p| c.body.pose.transform_point(p.0).y - p.1);
            // una vecchia regola riportava su di colpo chi aveva il piede sotto terra, e mezza casa risaliva di un metro
            assert!(b.mass() < 20e3 || up < 0.1, "{kind:?} {turn:.2} {t}: {:.0} t risalgono di {up:.2}", b.mass() / 1e3);
        }
        for c in &w.chunks {
            let b = &w.phys.bodies[c.rb];
            if b.mass() < 20e3 || b.linvel().length() > 0.3 || !crash::tall_wall(c) {
                still.remove(&c.body.id);
                continue;
            }
            let n = still.entry(c.body.id).or_default();
            *n += 1;
            if *n == 80 {
                bad.push((t, b.mass() / 1e3, w.teeters(c)));
            }
        }
    }
    bad
}

#[test]
fn mezza_casa_non_resta_in_bilico() {
    use flora::Kind::*;
    // `TUTTI=1`: il giro largo, per quando si cambiano i conti
    let all: Vec<_> = match std::env::var_os("TUTTI") {
        Some(_) => [House(4), House(2), House(7), House(978), Belfry(0), Farm(3)].into_iter().flat_map(|k| (0..4).map(move |t| (k, t))).collect(),
        None if std::env::var_os("UNA").is_some() => vec![(House(4), std::env::var("UNA").unwrap().parse().unwrap())],
        None => vec![(House(978), 1), (House(978), 2), (House(978), 3), (House(4), 0), (House(4), 3), (House(7), 1), (House(7), 3), (Farm(3), 0), (Farm(3), 1)],
    };
    let (next, wrong) = (std::sync::atomic::AtomicUsize::new(0), std::sync::Mutex::new(vec![]));
    std::thread::scope(|s| (0..4).for_each(|_| _ = s.spawn(|| while let Some(&(k, t)) = all.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
        // metà piantate un po' sotto terra, come su un prato storto
        let all = perched(k, t as f32 * 0.17, 20, if t % 2 == 0 { 0.0 } else { 0.6 });
        println!("{k:?} {t}: {all:.1?}");
        // non regge, o non posa su niente: è appeso
        wrong.lock().unwrap().extend(all.into_iter().filter(|(_, _, (falls, _, area))| *falls > 0.5 || *area == 0.0).map(|a| (k, t, a)));
    })));
    let wrong = wrong.into_inner().unwrap();
    assert!(wrong.is_empty(), "{wrong:.1?}");
}

// ------------------------------------------------------------------ miracoli trasformati

/// Un campo largo di nemici fermi davanti a chi gioca, che lancia e tiene la mira su `at` girando `turn` radianti al secondo.
fn field(wonder: Wonder, plus: bool, secs: f32, turn: f32) -> World {
    let mut w = chapel(wonder);
    if plus {
        w.players[0].halo.gifts.give(wonder);
    }
    for k in 0..40 {
        let (x, z) = ((k % 8) as f32 * 3.0 - 10.5, -6.0 - (k / 8) as f32 * 3.2);
        w.spawn_flayed(vec3(x, 0.0, z), PI, Mode::Dummy);
    }
    // altri addosso, e altri lontani: c'è chi lavora attorno a sé e chi cerca
    for k in 0..6 {
        let a = Vec2::from_angle(k as f32 * 1.05 + 0.5) * 3.9;
        w.spawn_flayed(vec3(a.x, 0.0, a.y), PI, Mode::Dummy);
    }
    for k in 0..10 {
        let a = Vec2::from_angle(k as f32 * 0.63) * 32.0;
        w.spawn_flayed(vec3(a.x - 1.5, 0.0, a.y - 12.4), PI, Mode::Dummy);
    }
    let at = vec3(-1.5, 0.3, -12.4);
    beat(&mut w, 1, at);
    for n in 0..(secs * 60.0) as usize {
        let yaw = turn * n as f32 / 60.0;
        w.step(&[facing(idle(), yaw, -0.18)]);
    }
    w
}
/// Trasformato, ogni miracolo che uccide da solo uccide di più; tutti partono, finiscono e non lasciano niente a metà.
#[test]
fn trasformati_partono_finiscono_e_fanno_di_piu() {
    let more = [Wonder::Star, Wonder::Hand, Wonder::Pillar, Wonder::Ray, Wonder::Rubble, Wonder::Locusts, Wonder::Organ, Wonder::Chariot, Wonder::Swap, Wonder::Dive, Wonder::Wall];
    std::thread::scope(|s| {
        let jobs: Vec<_> = (0..3)
            .map(|lane| {
                s.spawn(move || {
                    for wonder in built().enumerate().filter(|b| b.0 % 3 == lane).map(|b| b.1) {
                        let secs = match wonder {
                            Wonder::Wall => 22.5,
                            Wonder::Locusts => 24.0,
                            Wonder::Dive => 23.0,
                            _ => 16.0,
                        };
                        let t = std::time::Instant::now();
                        let (a, b) = (field(wonder, false, secs, 0.0), field(wonder, true, secs, 0.12));
                        println!("{:<20} {:>2} -> {:>2} uccisi, {:.1} s", wonder.card().name, a.kills, b.kills, t.elapsed().as_secs_f32());
                        assert!(b.miracles.casts.is_empty() && b.hurled.is_empty() && b.balls.is_empty() && b.miracles.wards.is_empty(), "{wonder:?} non finisce");
                        assert!(b.players[0].leap.is_none() && b.players[0].pos.is_finite() && b.players[0].hp > 0.0, "{wonder:?}");
                        assert!(!more.contains(&wonder) || b.kills > a.kills, "{wonder:?}: {} contro {}", b.kills, a.kills);
                    }
                })
            })
            .collect();
        jobs.into_iter().for_each(|j| j.join().unwrap());
    });
}
#[test]
fn trasformati_ognuno_a_modo_suo() {
    let blest = |wonder| {
        let mut w = chapel(wonder);
        w.players[0].halo.gifts.give(wonder);
        w
    };
    // lo Slancio ne regala due: un solo prezzo, tre corse
    let mut w = blest(Wonder::Rush);
    beat(&mut w, 1, vec3(0.0, 0.0, -20.0));
    let grace = w.players[0].halo.grace;
    for _ in 0..2 {
        run(&mut w, 0.7);
        let inp = sight(&w, w.players[0].pos + vec3(0.0, 0.0, -20.0));
        w.step(&[Input { fire: true, ..inp }]);
    }
    run(&mut w, 1.0);
    assert!(w.players[0].pos.z < -28.0 && w.players[0].halo.grace >= grace, "{}", w.players[0].pos);
    assert!(w.players[0].halo.open.is_none() && w.players[0].halo.left(0) > 0.0);
    // il Cerchio va dietro a chi l'ha aperto
    let mut w = blest(Wonder::Circle);
    beat(&mut w, 1, vec3(0.0, 0.0, -9.0));
    walk(&mut w, 3.0, Vec2::Y, false);
    assert!(w.players[0].pos.length() > 7.0 && w.miracles.wards[0].at.distance(w.players[0].pos) < 1.0);
    // lo Scudo tiene i colpi e li rende
    let mut w = blest(Wonder::Shield);
    for k in 0..6 {
        let a = Vec2::from_angle(k as f32 * 1.05) * 2.2;
        w.spawn_flayed(vec3(a.x, 0.0, a.y), PI, Mode::Fight);
    }
    beat(&mut w, 1, vec3(0.0, 0.0, -9.0));
    run(&mut w, 4.5);
    let (held, before) = (w.miracles.wards[0].store, w.kills);
    run(&mut w, 1.2);
    println!("Scudo: tenuti {held:.0}, uccisi {before} poi {}", w.kills);
    assert!(held > 0.0 && w.kills > before);
    // l'Indulgenza a vita piena diventa corteccia
    let mut w = blest(Wonder::Blood);
    (0..4).for_each(|k| _ = dummy(&mut w, k as f32 - 1.5, -3.0));
    cast(&mut w, vec3(0.0, 0.3, -3.0), 6.0);
    println!("Indulgenza: corteccia {:.0}", w.players[0].bark);
    assert!(w.players[0].bark > 20.0 && w.players[0].bark <= 100.0);
    // le Stigmate: uno muore, gli altri perdono metà
    let mut w = blest(Wonder::Stigmata);
    (0..5).for_each(|k| _ = dummy(&mut w, k as f32 * 1.6 - 3.2, -6.0));
    cast(&mut w, vec3(0.0, 0.3, -6.0), 0.5);
    w.cull(vec3(-3.2, 0.5, -6.0), 0.9);
    run(&mut w, 0.5);
    let pools: Vec<f32> = w.pack.iter().filter(|f| f.alive).map(|f| f.pool).collect();
    println!("Stigmate: {pools:?}");
    assert!(pools.len() >= 3 && pools.iter().all(|p| *p < 0.55), "{pools:?}");
    // il tornado va a prenderseli da solo, anche se chi l'ha chiamato guarda altrove
    let mut w = blest(Wonder::Pillar);
    _ = dummy(&mut w, 14.0, -12.0);
    cast(&mut w, vec3(0.0, 0.3, -12.0), 1.0);
    w.players[0].yaw = PI;
    run(&mut w, 5.0);
    assert!(w.kills == 1, "il tornado non ci è arrivato");
    // dieci secondi interi, poi si spegne
    run(&mut w, 3.8);
    assert!(w.miracles.casts[0].burning().is_some_and(|b| b.0 > 9.0 && b.0 < 10.0), "{:?}", w.miracles.casts[0].burning());
    run(&mut w, 3.0);
    assert!(w.miracles.casts.is_empty());
    // il Raggio tiene occupate le mani per cinque secondi, e gira meno in fretta di chi lo tiene
    let mut w = blest(Wonder::Ray);
    cast(&mut w, vec3(0.0, 1.0, -12.0), 1.2);
    assert!(w.players[0].halo.beam > 3.0 && w.players[0].halo.busy());
    let way = |w: &World| match &w.miracles.casts[0].acts[0].form {
        miracle::Form::Ray { from, to, .. } => (*to - *from).normalize(),
        _ => unreachable!(),
    };
    let was = way(&w);
    for _ in 0..60 {
        let eye = w.players[0].pos + Vec3::Y * 1.62;
        w.step(&[Input { yaw: 1.5, ray_o: eye, ray_d: bevy::math::Quat::from_rotation_y(1.5) * Vec3::NEG_Z, ..idle() }]);
    }
    let turn = way(&w).angle_between(was);
    assert!((0.4..0.9).contains(&turn), "{turn}");
    // le Macerie diventano una palla sola, che apre ciò che incontra e cresce
    let mut w = blest(Wonder::Rubble);
    cast(&mut w, vec3(0.0, 0.3, -14.0), 2.0);
    assert!(w.balls.len() == 1);
    let (r, from) = (w.balls[0].r, w.balls[0].at);
    run(&mut w, 3.0);
    let b = &w.balls[0];
    println!("Valanga: raggio {r} -> {}, {} m", b.r, b.at.distance(from));
    assert!(b.r > r && b.at.distance(from) > 20.0);
    run(&mut w, 4.5);
    assert!(w.balls.is_empty());
    // e non torna addosso a chi l'ha chiamata, nemmeno se i nemici gli stanno attorno
    let mut w = blest(Wonder::Rubble);
    for k in 0..16 {
        let d = Vec2::from_angle(k as f32 * 0.39) * (6.0 + 5.0 * (k % 3) as f32);
        _ = dummy(&mut w, d.x, d.y);
    }
    cast(&mut w, vec3(0.0, 0.3, -14.0), 1.6);
    while let Some(b) = w.balls.first() {
        let off = (b.at - w.players[0].pos).with_y(0.0).length() - b.r;
        assert!(off > 1.5 || !b.rolling(), "{off}");
        w.step(&[idle()]);
    }
    // la Zizzania si attacca
    let mut w = blest(Wonder::Tares);
    for k in 0..14 {
        w.spawn_flayed(vec3((k % 7) as f32 * 1.8 - 5.4, 0.0, -8.0 - (k / 7) as f32 * 3.0), PI, Mode::Fight);
    }
    w.players[0].hp = 1e6;
    cast(&mut w, vec3(-5.4, 0.3, -8.0), 0.5);
    let first: Vec<u32> = w.miracles.marks.keys().copied().collect();
    let mut caught = std::collections::BTreeSet::new();
    for _ in 0..360 {
        w.step(&[idle()]);
        caught.extend(w.miracles.marks.iter().filter(|m| m.1.tares > 0.0 && !first.contains(m.0)).map(|m| *m.0));
    }
    println!("Zizzania: {} poi altri {}, uccisi {}", first.len(), caught.len(), w.kills);
    assert!(!caught.is_empty(), "nessuno contagiato");
}
/// Chiuso il nido dorato si sceglie alla stazione; il dono passa da una missione all'altra e si salva.
#[test]
fn nido_dorato_trasforma_un_miracolo() {
    use super::plus::Gifts;
    let mut w = chapel(Wonder::Hand);
    let mut out = Out::default();
    // chi porta solo miracoli non ancora approvati non sceglie, ma li riha pronti
    w.players[0].halo.deck.0 = [Wonder::Star, Wonder::Wire, Wonder::Shield, Wonder::Rush];
    w.players[0].halo.wait = [9.0; 4];
    w.bestow(77, &mut out);
    assert!(w.players[0].halo.gifts.offer.is_none() && w.players[0].halo.wait == [0.0; 4]);
    w.players[0].halo.deck.0 = [Wonder::Hand, Wonder::Pillar, Wonder::Ray, Wonder::Dive];
    w.bestow(77, &mut out);
    let offer = w.players[0].halo.gifts.offer.expect("nessuna scelta");
    let deck = w.players[0].halo.deck;
    assert!(offer.iter().flatten().count() == 3 && offer.iter().flatten().all(|o| deck.seat(*o).is_some()));
    assert!(w.choosing(0).is_none(), "si sceglie solo alla stazione");
    w.boxes.push(super::supply::Crate { at: vec3(1.0, 0.0, 0.0), open: true, station: true, yaw: 0.0, prop: 0 });
    let saved = Gifts::load(&w.players[0].halo.gifts.save());
    assert_eq!(saved, w.players[0].halo.gifts);
    assert!(w.choose(0, &Input { digit: 2, ..idle() }, &mut out));
    let g = w.players[0].halo.gifts;
    assert!(g.offer.is_none() && g.has(offer[1].unwrap()) && !g.has(offer[0].unwrap()));
    assert_eq!(Gifts::load(&g.save()), g);
    // ai successivi restano sempre meno, poi niente
    for _ in 0..3 {
        w.bestow(5, &mut out);
        assert!(w.choose(0, &Input { digit: 1, ..idle() }, &mut out));
    }
    w.bestow(5, &mut out);
    assert!(w.players[0].halo.gifts.offer.is_none() && deck.0.iter().all(|d| w.players[0].halo.blest(*d)));
}
/// La Valanga passa da un muro: se lo mangia, e cresce più di quanto crescerebbe su un prato.
#[test]
fn valanga_mangia_i_muri() {
    let go = |wall: bool| {
        let mut w = chapel(Wonder::Rubble);
        w.players[0].halo.gifts.give(Wonder::Rubble);
        if wall {
            w.add(vec3(0.0, 0.0, -20.0), 0.0, prop::brick_wall(8.0, 4.0, &[], 8));
        }
        cast(&mut w, vec3(0.0, 1.0, -16.0), 1.6);
        let mut big = 0.0;
        while let Some(b) = w.balls.first() {
            big = b.r.max(big);
            w.step(&[idle()]);
        }
        run(&mut w, 2.0);
        check(&w);
        (big, w)
    };
    let ((a, _), (b, w)) = (go(false), go(true));
    let left = w.props.first().map_or(0.0, |p| p.body.grid.count as f32 / p.n0 as f32);
    println!("VALANGA: raggio {a} sul prato, {b} col muro; muro rimasto {left}");
    assert!(b > a + 0.05 && left < 0.75);
    assert!(w.players[0].hp > 90.0);
}
/// Dalla terza persona il mirino sta di lato: il Raggio va dove punta lui.
#[test]
fn raggio_va_al_mirino() {
    let mut w = chapel(Wonder::Ray);
    w.players[0].halo.gifts.give(Wonder::Ray);
    cast(&mut w, vec3(0.0, 1.5, -30.0), 1.0);
    let (eye, d) = (w.players[0].pos + vec3(1.5, 2.1, 3.7), vec3(0.3, -0.04, -1.0).normalize());
    for _ in 0..90 {
        w.step(&[Input { ray_o: eye, ray_d: d, ..idle() }]);
    }
    let miracle::Form::Ray { from, to, .. } = &w.miracles.casts[0].acts[0].form else { unreachable!() };
    let far = eye + d * 40.0;
    let off = (*to - *from).normalize().angle_between(far - *from);
    assert!(off < 0.02, "{off}");
}
