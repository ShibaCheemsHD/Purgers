//! L'angelo: una caldaia che cammina, vestita per la bonifica. Dentro la corazza non c'è un corpo ma il fuoco: lo sportello
//! sul petto lo mostra, le canne d'organo sulla schiena sfogano il vapore. Attorno, la tenuta da lavoro: stola, grembiule
//! spaccato, guantoni, gambali, turibolo. Al posto della testa un occhio in mezzo alle ruote. Poche forme grandi: si devono
//! leggere da dietro, da lontano e in corsa. Ogni pezzo ha l'origine nella sua giuntura; le pose sono in `angel.rs`.
use super::angel::Limb::{self, *};
use crate::sim::model::{add, band, blend, both, bx, cap, disc, ell, folds, groove, hoop, tube};
use crate::sim::voxel::{Grid, mat};
use bevy::prelude::*;

/// Quanto è massiccio l'angelo: le forme sono disegnate asciutte e poi ingrossate, senza cambiare statura.
/// Busto in larghezza e profondità, braccia intere, gambe solo in grossezza.
const GIRTH: Vec3 = vec3(1.13, 1.0, 1.10);
const BRAWN: f32 = 1.14;
const STOUT: f32 = 1.16;

// Lo scheletro. Tutto nello spazio del busto (origine in vita, z negativa in avanti), lato destro; il sinistro è lo specchio.
/// Attacco del braccio.
pub const SHOULDER: Vec3 = vec3(0.500, 0.430, 0.0);
/// Dalla spalla al gomito e dal gomito al polso.
pub const ARM: (f32, f32) = (0.370, 0.340);
/// Dove passa l'impugnatura dentro la mano chiusa, dal polso.
pub const PALM: Vec3 = vec3(0.0, -0.108 * BRAWN, 0.0);
/// Attacco della gamba, dal suolo.
pub const HIP: Vec3 = vec3(0.200, 0.860, 0.0);
/// Dall'anca al ginocchio e dal ginocchio alla caviglia.
pub const LEG: (f32, f32) = (0.390, 0.345);
/// Altezza della caviglia quando la suola tocca terra.
pub const ANKLE: f32 = 0.125;
/// Il centro dell'occhio, dell'aureola e delle ruote.
pub const HUB: Vec3 = vec3(0.0, 0.86, 0.01);
/// Raggio più grande, vestito compreso: braccio sotto lo spallaccio, gomito e manica del guanto, polso, coscia.
pub const THICK: (f32, f32, f32, f32) = (0.125, 0.145, 0.100, 0.190);
/// Dal disegno asciutto al busto vero.
const fn wide(p: Vec3) -> Vec3 {
    vec3(p.x * GIRTH.x, p.y, p.z * GIRTH.z)
}
/// Quanto un punto del busto è lontano dal corpo vestito (corazza, stola, cintura): negativo se è dentro. Le ali, le canne
/// d'organo e gli spallacci non contano. È appena abbondante: serve a tenere fuori braccia e mani.
pub fn clear(p: Vec3) -> f32 {
    trunk(p / GIRTH) - 0.075
}

/// La distanza dalla corazza disegnata, pezzo per pezzo: lenta, serve ai test per dire se qualcosa ci entra davvero.
#[cfg(test)]
pub fn hull(p: Vec3) -> f32 {
    let s = body(p / GIRTH);
    if s.0 == mat::AIR { 9.0 } else { s.1 }
}

type Shape = (u8, f32);
const NONE: Shape = (mat::AIR, 9.0);

fn mir(p: Vec3) -> Vec3 {
    vec3(p.x.abs(), p.y, p.z)
}
/// Lastra che segue una forma: va da `a` a `b` fuori dalla superficie.
fn shell(d: f32, a: f32, b: f32) -> f32 {
    both(d - b, a - d)
}
/// Occhio incassato in una palpebra di metallo, centro `c`, rivolto verso `n`, mezza larghezza `r`.
fn eye(mut o: Shape, p: Vec3, c: Vec3, n: Vec3, r: f32) -> Shape {
    let q = p - c;
    if q.length() > r * 2.6 {
        return o;
    }
    let side = Vec3::Y.cross(n).normalize_or(Vec3::X);
    let e = vec3(q.dot(side), q.dot(n.cross(side)), q.dot(n));
    // mandorla: due archi che si toccano agli angoli
    let slit = e.y.abs() - r * 0.62 * (1.0 - (e.x / (r * 1.12)).powi(2)).max(-0.5);
    let lid = both(ell(e, Vec3::ZERO, vec3(r * 1.42, r * 1.05, r * 0.72)), -e.z - r * 0.5);
    o = add(o, mat::STEEL, lid.max(-slit * 0.8));
    if slit < 0.0 && lid < 0.02 {
        let ball = e.length() - r * 0.60;
        let l = e.xy().length();
        let m = if l < r * 0.17 {
            mat::DARK
        } else if l < r * 0.40 {
            mat::VISOR
        } else {
            mat::TAPE
        };
        o = (if ball < 0.0 { m } else { mat::AIR }, ball.max(slit * 0.8).max(-0.02));
    }
    o
}

/// Il corpo sotto la corazza: petto enorme, vita stretta.
fn trunk(p: Vec3) -> f32 {
    let chest = ell(p, vec3(0.0, 0.31, 0.0), vec3(0.330, 0.265, 0.235));
    let yoke = cap(p, vec3(-0.25, 0.43, 0.01), vec3(0.25, 0.43, 0.01), 0.140, 0.140);
    let belly = ell(p, vec3(0.0, 0.05, -0.005), vec3(0.225, 0.20, 0.185));
    let hip = ell(p, vec3(0.0, -0.11, 0.0), vec3(0.255, 0.135, 0.190));
    blend(blend(blend(chest, yoke, 0.09), belly, 0.09), hip, 0.06)
}

/// Sesto acuto largo `w` per parte, dalla soglia `low` in su; le due curve partono da `y`.
fn arch(x: f32, v: f32, low: f32, y: f32, w: f32) -> f32 {
    let side = if v > y { vec2(x.abs() + w * 0.6, v - y).length() - w * 1.6 } else { x.abs() - w };
    side.max(low - v)
}
/// Sporco rappreso: vero sotto un orlo irregolare attorno all'altezza `y`.
fn caked(p: Vec3, y: f32) -> bool {
    let n = (p.x * 31.0 + 1.0).sin() + (p.z * 27.0 + p.x * 11.0).sin() + 0.6 * (p.x * 67.0 - p.z * 53.0).sin();
    p.y < y + 0.022 * n
}

fn body(p: Vec3) -> Shape {
    let q = mir(p);
    let t = trunk(p);
    let front = p.z < 0.0;
    // lo sportello della fornace: un arco a sesto acuto, con la brace in fondo
    let door = if front { arch(p.x, p.y, 0.070, 0.215, 0.112) } else { 9.0 };
    let mut o = if door < 0.0 { add(NONE, mat::VISOR, t + 0.022) } else { add(NONE, mat::FIRE, t) };
    // la caldaia: ghisa scura, tre cerchi di ferro
    let hole = vec2(q.x - 0.415, p.y - 0.43).length() - 0.125;
    let open = (-hole).max(-door);
    o = add(o, mat::CAST, both(both(shell(t, -0.03, 0.030), -0.030 - p.y), open));
    for y in [0.010, 0.135] {
        o = add(o, mat::STEEL, both(both(shell(t, 0.0, 0.050), (p.y - y).abs() - 0.020), 0.012 - door));
    }
    // cornice d'ottone e grata: una croce sola
    if front {
        o = add(o, mat::BRASS, both(shell(t, -0.02, 0.066), (door - 0.012).abs() - 0.020));
        let cross = (p.x.abs() - 0.015).min(both((p.y - 0.235).abs() - 0.015, p.x.abs() - 0.112));
        o = add(o, mat::CAST, both(shell(t, -0.030, 0.034), cross.max(door)));
    }
    // giogo di smalto sulle spalle: una piastra sola, col labbro spesso
    let low = 0.345 + 0.10 * (1.0 - (q.x / 0.24).min(1.0)) - p.y;
    let low = if front { low } else { 0.415 - p.y };
    o = add(o, mat::ARMOR, both(both(shell(t, 0.0, 0.052), low), -hole));
    // stola: due strisce che scendono ai lati dello sportello, dietro si fermano al giogo
    let strip = (q.x - 0.178).abs() - 0.044;
    let stole = both(both(shell(t, 0.02, 0.072), strip), if front { -0.03 - p.y } else { 0.36 - p.y });
    o = add(o, mat::SUIT, stole);
    o = add(o, mat::TAPE, both(stole - 0.006, (p.y - if front { 0.045 } else { 0.41 }).abs() - 0.020));
    // il collo della caldaia: largo, svasato, aperto; ne esce la fiamma
    let r = vec2(p.x, (p.z + 0.02) * 0.98).length();
    let top = 0.600 + 0.30 * (p.z + 0.02);
    let wall = (r - 0.188 - 0.40 * (p.y - 0.47)) * 0.93;
    o = add(o, mat::CAST, both(both(wall.abs() - 0.018, p.y - top), 0.40 - p.y));
    o = add(o, mat::BRASS, both(wall.abs() - 0.034, (p.y - top).abs() - 0.021));
    // canne d'organo sulla schiena: gli scarichi del vapore. Le due esterne salgono ai lati dell'occhio, come attorno a un
    // rosone; ogni canna ha il piede a cono e la bocca accesa
    if !front {
        let k = (p.x / 0.066).round().clamp(-2.0, 2.0);
        let high = [0.155, 0.180, 0.420][k.abs() as usize];
        let c = vec3(k * 0.066, 0.030, 0.262);
        let foot = 0.55 + 0.45 * ((p.y + 0.055) / 0.075).clamp(0.0, 1.0);
        let pipe = (vec2(p.x - c.x, p.z - c.z).length() - 0.0275 * foot) * 0.9;
        o = add(o, mat::BRASS, both(pipe, (p.y - (high - 0.055) * 0.5).abs() - (high + 0.055) * 0.5));
        if bx(p, c + Vec3::Z * 0.018, vec3(0.016, 0.015, 0.018), 0.003) < 0.0 {
            o = (mat::VISOR, (p.z - 0.277).max(-0.02));
            if o.1 >= 0.0 {
                o.0 = mat::AIR;
            }
        }
        o = add(o, mat::CAST, bx(p, vec3(0.0, -0.040, 0.250), vec3(0.170, 0.014, 0.048), 0.007));
    }
    // la palpebra dell'occhio che si muove (`Eye`)
    let e = p - SOCKET_0;
    let slit = e.y.abs() - 0.056 * (1.0 - (e.x / 0.098).powi(2)).max(-0.5);
    let lid = ell(e, vec3(0.0, 0.0, -0.004), vec3(0.122, 0.090, 0.050));
    o = add(o, mat::STEEL, lid.max(-slit * 0.8));
    o = add(o, mat::BRASS, both(hoop(e, Vec3::ZERO, Vec3::Z, 0.100, 0.018), -e.z - 0.05));
    if slit < 0.0 && lid < 0.0 {
        o = (mat::DARK, (e.z + 0.030).max(slit * 0.8));
        if o.1 >= 0.0 {
            o.0 = mat::AIR;
        }
    }
    // rotaie sulla schiena: ognuna porta i cardini di tre ali
    o = add(o, mat::CAST, bx(q, vec3(0.205, 0.265, 0.235), vec3(0.030, 0.255, 0.050), 0.014));
    for (hub, w) in [(CREST_0, 0.030), (WING_0, 0.038), (HEM_0, 0.030)] {
        let root = vec3(0.205, hub.y.clamp(0.03, 0.50), 0.235);
        o = add(o, mat::DARK, cap(q, root, hub, w + 0.004, w));
        o = add(o, mat::STEEL, disc(q, hub, Vec3::Z, w + 0.014, 0.020, 0.006));
    }
    // cinturone alto da fatica, con una fibbia tonda
    o = add(o, mat::LEATHER, band(t, p.y + 0.080, 0.052, 0.036));
    let b = vec3(0.0, -0.080, -0.228);
    o = add(o, mat::BRASS, disc(p, b, Vec3::Z, 0.066, 0.026, 0.010));
    let sign = bx(p, b, vec3(0.011, 0.044, 0.034), 0.004).min(bx(p, b, vec3(0.044, 0.011, 0.034), 0.004));
    o = add(o, mat::CAST, sign);
    // appesa a sinistra, la spazzola: è pur sempre una squadra di pulizie
    let e = p - vec3(-0.302, -0.185, 0.020);
    o = add(o, mat::WOOD, bx(e, Vec3::ZERO, vec3(0.016, 0.085, 0.040), 0.010));
    o = add(o, mat::BONE, bx(e, vec3(-0.026, 0.0, 0.0), vec3(0.016, 0.070, 0.030), 0.004));
    o = add(o, mat::LEATHER, bx(e, vec3(0.0, 0.092, 0.0), vec3(0.009, 0.030, 0.010), 0.004));
    // il gancio del turibolo
    add(o, mat::BRASS, hoop(p, vec3(CENSER_0.x - 0.012, CENSER_0.y + 0.004, CENSER_0.z), Vec3::Z, 0.026, 0.010))
}
/// Dove pende il turibolo e dove nascono i due teli del grembiule (quello di destra).
const CENSER_0: Vec3 = vec3(0.300, -0.100, 0.075);
pub const CENSER: Vec3 = wide(CENSER_0);
const APRON_0: Vec3 = vec3(0.118, -0.085, -0.225);
pub const APRON: Vec3 = wide(APRON_0);

/// Turibolo appeso alla cintura: tre catene e una coppa traforata con la brace dentro.
fn censer(p: Vec3) -> Shape {
    let c = vec3(0.0, -0.235, 0.0);
    let e = p - c;
    let l = e.xz().length();
    let mut o = add(NONE, mat::BRASS, hoop(p, Vec3::ZERO, Vec3::X, 0.016, 0.008));
    let turn = std::f32::consts::TAU / 3.0;
    let a = e.z.atan2(e.x);
    let k = (a / turn).round() * turn;
    let foot = c + vec3(k.cos() * 0.066, 0.0, k.sin() * 0.066);
    let chain = cap(p, vec3(0.0, -0.014, 0.0), foot, 0.0085, 0.0085);
    o = add(o, mat::STEEL, chain + 0.003 * (p.y * 260.0).sin());
    let bowl = ell(e, Vec3::ZERO, vec3(0.074, 0.070, 0.074));
    // sei finestre ad arco: dietro si vede il fuoco
    let six = std::f32::consts::TAU / 6.0;
    let b = a - (a / six).round() * six;
    let gap = if e.y > 0.0 { arch(b * l, e.y, 0.012, 0.026, 0.017) } else { 9.0 };
    o = add(o, mat::VISOR, bowl + 0.014);
    o = add(o, mat::BRASS, both(bowl, -gap));
    o = add(o, mat::BRASS, disc(e, Vec3::ZERO, Vec3::Y, 0.083, 0.010, 0.005));
    o = add(o, mat::BRASS, cap(e, Vec3::Y * 0.064, Vec3::Y * 0.098, 0.020, 0.006));
    add(o, mat::BRASS, cap(e, Vec3::NEG_Y * 0.066, Vec3::NEG_Y * 0.090, 0.020, 0.040))
}

/// Quanto è lunga la falda di sopra del grembiule: lì sotto si piega.
pub const FOLD: f32 = 0.180;
/// Mezzo grembiule da maniscalco: cuoio spesso, un telo per gamba. Da pulito finisce nella sozzura.
fn apron(p: Vec3, s: f32, low: bool) -> Shape {
    let p = if low { p - Vec3::Y * FOLD } else { p };
    let x = p.x * s;
    let u = (-p.y / 0.44).clamp(0.0, 1.0);
    // si piega attorno alla coscia, e in fondo si allarga
    let z = p.z - 1.9 * (x + 0.02).max(0.0).powi(2) - 0.010 * (x * 38.0 + 0.6).sin() * u;
    let (a, b) = (-0.108 - 0.004 * u, 0.112 + 0.052 * u);
    let hem = -0.440 + 0.022 * (x * 21.0).sin() + 0.012 * (x * 57.0).sin();
    let edge = (x - b).max(a - x).max(hem - p.y).max(p.y - 0.010);
    // due falde: quella di sotto spunta da dietro quella di sopra
    let z = if low { z - 0.012 } else { z };
    let edge = if low { edge.max(p.y + FOLD - 0.030) } else { edge.max(-FOLD - 0.012 - p.y) };
    let sheet = both((z.abs() - 0.015) * 0.85, edge);
    let mut o = add(NONE, if caked(p, -0.325) { mat::GRIME } else { mat::HIDE }, sheet);
    // un bordo ripiegato, e una toppa cucita solo da una parte
    let fold = both((z.abs() - 0.024) * 0.85, both(edge, -0.022 - edge));
    o = add(o, if caked(p, -0.360) { mat::GRIME } else { mat::LEATHER }, fold);
    if s < 0.0 && low {
        let e = Vec2::from_angle(0.14).rotate(vec2(x - 0.015, p.y + 0.268));
        o = add(o, mat::LEATHER, both((z + 0.012).abs() - 0.014, both(e.x.abs() - 0.052, e.y.abs() - 0.046)));
    }
    o
}

/// Centro dell'occhio sulla schiena.
const SOCKET_0: Vec3 = vec3(0.0, 0.300, 0.292);
pub const SOCKET: Vec3 = wide(SOCKET_0);
/// Cardini delle tre ali di destra, sul busto.
const CREST_0: Vec3 = vec3(0.250, 0.525, 0.300);
pub const CREST: Vec3 = wide(CREST_0);
const WING_0: Vec3 = vec3(0.235, 0.400, 0.330);
pub const WING: Vec3 = wide(WING_0);
const HEM_0: Vec3 = vec3(0.215, 0.040, 0.300);
pub const HEM: Vec3 = wide(HEM_0);

/// Il globo dell'occhio dietro: guarda +z.
fn ball(p: Vec3) -> Shape {
    let d = p.length() - 0.060;
    let l = p.xy().length();
    // iride a raggi, pupilla verticale
    let ray = 0.003 * (p.y.atan2(p.x) * 9.0).sin();
    let pupil = (p.xy() / vec2(0.55, 1.35)).length();
    let m = if p.z < 0.0 || l > 0.040 + ray {
        mat::TAPE
    } else if pupil < 0.0155 || l > 0.035 + ray {
        mat::DARK
    } else {
        mat::VISOR
    };
    add(NONE, m, d)
}

/// Al posto della testa: un globo corazzato "pieno d'occhi davanti e dietro". L'occhio grande guarda -z, la pupilla è una croce.
fn head(p: Vec3) -> Shape {
    const R: f32 = 0.172;
    let d = p.length() - R;
    // spicchi di corazza, separati da fessure da cui esce la luce
    let a = p.x.atan2(p.y);
    let l = p.xy().length();
    let sector = (a * 4.0 / std::f32::consts::PI).rem_euclid(1.0) - 0.5;
    let seam = (0.5 - sector.abs()) * l * std::f32::consts::PI / 4.0;
    let belt = (p.z - 0.030).abs();
    let mut o = add(NONE, mat::FIRE, d + 0.020);
    o = add(o, mat::ARMOR, both(shell(d, -0.03, 0.0), (0.010 - seam).max(0.012 - belt)));
    o = add(o, mat::STEEL, both(shell(d, -0.03, 0.008), ((p.z - 0.030).abs() - 0.024).max(0.012 - belt)));
    // l'occhio grande: palpebre spesse, sclera, iride a raggi
    let slit = p.y.abs() - 0.098 * (1.0 - (p.x / 0.142).powi(2)).max(-0.4);
    let front = p.z < 0.0;
    if front {
        o = add(o, mat::STEEL, both(shell(d, -0.03, 0.022), (slit - 0.012).abs() - 0.016));
        if slit < 0.0 {
            let turn = p.y.atan2(p.x);
            let ray = 0.005 * (turn * 11.0).sin();
            let cross = (p.x.abs() - 0.011).max(p.y.abs() - 0.056).min((p.y.abs() - 0.010).max(p.x.abs() - 0.036));
            let m = if cross < 0.0 {
                mat::DARK
            } else if l < 0.068 + ray {
                mat::VISOR
            } else if l < 0.076 + ray {
                mat::DARK
            } else {
                mat::TAPE
            };
            // l'iride sporge un poco, come una lente
            let bulge = 0.010 * (1.0 - (l / 0.080).powi(2)).max(0.0);
            let ball = d + 0.012 - bulge;
            o = (if ball < 0.0 { m } else { mat::AIR }, ball.max(slit * 0.8).max(-0.02));
        }
    }
    // gli altri occhi: uno grande dietro, che chi gioca vede sempre, e una corona attorno
    o = eye(o, p, Vec3::Z * (R - 0.004), Vec3::Z, 0.074);
    for k in 0..8 {
        let b = (k as f32 + 0.5) * std::f32::consts::FRAC_PI_4;
        let n = vec3(b.sin() * 0.86, b.cos() * 0.86, 0.51).normalize();
        o = eye(o, p, n * (R - 0.002), n, 0.036);
    }
    o
}
/// Il fuoco che esce dal collo vuoto. Si allunga verso l'alto; in `angel.rs` tremola.
fn flame(p: Vec3) -> Shape {
    let u = (p.y / 0.32).clamp(0.0, 1.0);
    let twist = Vec2::from_angle(u * 2.4).rotate(p.xz());
    let r = twist.length();
    let tongue = 1.0 + 0.24 * (twist.y.atan2(twist.x) * 5.0).sin() * u.sqrt();
    let wide = 0.150 * (1.0 - u).powf(0.55) * tongue;
    let d = ((r - wide) * 0.6).max(-0.05 - p.y).max(p.y - 0.32);
    add(NONE, mat::FIRE, d)
}

/// Occhio, aureola e ruote sono disegnati grandi e rimpiccioliti tutti insieme di questo fattore.
const CROWN: f32 = 0.66;
const HOOP: f32 = 0.255;
/// Raggio dell'aureola in testa.
pub const RIM: f32 = HOOP * CROWN;
fn halo(p: Vec3) -> Shape {
    // aureola-caricatore: quattro cartucce montate sull'anello
    let mut o = add(NONE, mat::HALO, hoop(p, Vec3::ZERO, Vec3::Y, HOOP, 0.017));
    let a = p.z.atan2(p.x);
    let st = std::f32::consts::FRAC_PI_2;
    let b = a - ((a / st - 0.5).round() + 0.5) * st;
    let l = p.xz().length();
    let e = vec3(l * b.cos() - HOOP, p.y, l * b.sin());
    o = add(o, mat::STEEL, bx(e, Vec3::ZERO, vec3(0.030, 0.030, 0.050), 0.009));
    o = add(o, mat::STEEL, bx(e, vec3(0.0, 0.0, 0.0), vec3(0.035, 0.035, 0.014), 0.008));
    add(o, mat::DARK, cap(e, vec3(0.026, 0.0, -0.032), vec3(0.026, 0.0, 0.032), 0.020, 0.020))
}
/// Le ruote attorno all'aureola: "una ruota in mezzo a un'altra ruota", coi cerchioni pieni d'occhi. `r` raggio, `n` occhi.
fn wheel(p: Vec3, r: f32, n: f32, size: f32) -> Shape {
    let a = p.z.atan2(p.x);
    let l = p.xz().length();
    let rim = both((l - r).abs() - 0.014, p.y.abs() - 0.047);
    let mut o = add(NONE, mat::STEEL, rim + groove(p.y.abs() - 0.034, 0.005, 0.006));
    let st = std::f32::consts::TAU / n;
    let k = (a / st).round() * st;
    let out = vec3(k.cos(), 0.0, k.sin());
    // un occhio fuori e uno dentro, schiena contro schiena
    o = eye(o, p, out * (r + 0.006), out, size);
    o = eye(o, p, out * (r - 0.006), -out, size * 0.8);
    let b = a - ((a / st - 0.5).round() + 0.5) * st;
    add(o, mat::ARMOR, bx(vec3(l * b.cos() - r, p.y, l * b.sin()), Vec3::ZERO, vec3(0.021, 0.054, 0.012), 0.005))
}

/// Coda del telo, appesa sotto il cinturone, con la croce e una riga di scrittura sull'orlo.
fn tail(p: Vec3) -> Shape {
    let q = mir(p);
    let u = (-p.y / 0.52).clamp(0.0, 1.0);
    let w = 0.150 + 0.050 * u;
    let wave = 0.012 * (p.x * 24.0).sin() * u;
    let z = p.z - 0.03 * u * u + 0.32 * p.x * p.x - wave;
    let hem = 0.040 * (q.x / w - 0.5).abs() + 0.006 * (p.x * 60.0).sin();
    let sheet = bx(vec3(p.x, p.y, z), vec3(0.0, -0.265, 0.0), vec3(w, 0.265, 0.013), 0.008);
    let d = both(sheet, -(p.y + 0.520 - hem));
    let dirty = caked(p, -0.455);
    let mut o = add(NONE, if dirty { mat::GRIME } else { mat::SUIT }, d);
    o = add(o, if dirty { mat::GRIME } else { mat::LEATHER }, both(d - 0.007, (q.x - w).abs() - 0.014));
    o = add(o, mat::TAPE, both(d - 0.006, both(q.x - 0.025, p.y + 0.02)));
    let bar = both(d - 0.006, both((p.y + 0.405).abs() - 0.036, q.x - w + 0.018));
    // due righe di caratteri: aste, pance, spazi
    let ink = |y: f32, seed: f32| {
        let c = p.x * 62.0 + seed;
        let f = c.rem_euclid(1.0) - 0.5;
        let g = ((c.floor() * 12.99 + seed).sin() * 437.6).rem_euclid(1.0);
        let v = (p.y - y) / 0.011;
        g > 0.16 && v.abs() < 1.0 && (f.abs() - 0.10 < 0.0 || ((v - (g - 0.5) * 1.6).abs() < 0.34 && f.abs() < 0.40))
    };
    let word = ink(-0.391, 3.0) || ink(-0.420, 8.0);
    o = add(o, if word && q.x < w - 0.030 { mat::DARK } else { mat::TAPE }, bar);
    add(o, mat::STEEL, bx(p, vec3(0.0, -0.004, 0.0), vec3(0.120, 0.016, 0.022), 0.008))
}

fn upper(p: Vec3, s: f32) -> Shape {
    let q = vec3(p.x * s, p.y, p.z);
    let sl = blend(p.length() - 0.108, cap(p, Vec3::ZERO, vec3(0.0, -ARM.0 / BRAWN, 0.0), 0.104, 0.088), 0.03);
    let mut o = add(NONE, mat::FIRE, sl - folds(p.y, -0.262, 0.09, 78.0, 0.0, 0.010));
    // spallaccio: una cupola enorme sopra una seconda lama scura
    let c = vec3(0.045, -0.015, 0.0);
    let inner = -0.090 - q.x;
    let under = ell(q, c, vec3(0.170, 0.200, 0.190));
    let low = -0.185 - p.y + q.x * 0.25;
    o = add(o, mat::CAST, both(both(shell(under, -0.026, 0.0), low), inner));
    let d = ell(q, c, vec3(0.185, 0.215, 0.205));
    let cut = -0.085 - p.y + q.x * 0.25;
    let dome = both(both(shell(d, -0.030, 0.0), cut), inner);
    if s > 0.0 {
        // spalla destra, quella che chi gioca ha sempre davanti: l'occhio
        let gaze = vec3(0.80, 0.10, 0.60).normalize();
        o = add(o, mat::ARMOR, dome);
        o = eye(o, q, c + gaze * 0.184, gaze, 0.098);
    } else {
        // sinistra: arancio, con la targa di smalto del reparto, il settimo
        o = add(o, mat::SUIT, dome);
        let e = Quat::from_rotation_arc(vec3(0.86, 0.30, 0.42).normalize(), Vec3::Z) * (q - c);
        let e = vec3(-e.x, e.y, e.z);
        let plate = |w: f32, h: f32| both(both(e.x.abs() - w, e.y.abs() - h), -e.z);
        o = add(o, mat::BRASS, both(shell(d, -0.01, 0.016), plate(0.112, 0.078)));
        o = add(o, mat::ARMOR, both(shell(d, -0.01, 0.022), plate(0.098, 0.064)));
        let v = ((e.x + 0.046).abs() - 0.034 * ((e.y + 0.044) / 0.088).clamp(0.0, 1.0)).abs() - 0.0105;
        let num = v.min((e.x - 0.022).abs() - 0.0105).min((e.x - 0.058).abs() - 0.0105);
        o = add(o, mat::DARK, both(shell(d, -0.01, 0.027), num.max(e.y.abs() - 0.044).max(-e.z)));
    }
    let edge = both(both(shell(d, -0.028, 0.016), (cut + 0.020).abs() - 0.023), inner);
    add(o, mat::BRASS, edge)
}

fn fore(p: Vec3, s: f32) -> Shape {
    let a = p.z.atan2(p.x);
    let q = vec3(p.x * s, p.y, p.z);
    let sl = cap(p, Vec3::ZERO, vec3(0.0, -0.12, 0.0), 0.080, 0.080);
    let mut o = add(NONE, mat::FIRE, sl - folds(p.y, 0.0, 0.07, 80.0, 0.0, 0.009));
    // gomito: una coppa
    let cop = ell(p, vec3(0.0, 0.0, 0.040), vec3(0.074, 0.078, 0.070));
    o = add(o, mat::ARMOR, both(shell(cop, -0.03, 0.0), 0.030 - p.z));
    // guantone da bonifica: una manica svasata di cuoio spesso, col risvolto; sopra una sola piastra di smalto
    let arm = cap(p, vec3(0.0, -0.075, 0.0), vec3(0.0, -0.293, 0.0), 0.110, 0.072);
    let arm = both(both(arm, p.y + 0.070), -0.290 - p.y) - 0.005 * (p.y * 46.0 + (a * 2.0).sin()).sin();
    o = add(o, mat::HIDE, arm);
    o = add(o, mat::LEATHER, both(shell(arm, -0.03, 0.015), (p.y + 0.092).abs() - 0.025));
    o = add(o, mat::LEATHER, both(shell(arm, -0.02, 0.012), (p.y + 0.272).abs() - 0.016));
    let pl = both(shell(arm, 0.0, 0.028), both((p.y + 0.190).abs() - 0.048, q.z.abs() - 0.050).max(0.02 - q.x));
    add(o, mat::ARMOR, pl)
}

/// Mano chiusa attorno a un'impugnatura che le corre dentro lungo z, a y = -0,090. `s` = da che parte sta il palmo.
fn hand(p: Vec3, s: f32) -> Shape {
    const BIG: f32 = 1.20;
    let q = vec3(p.x * s, p.y, p.z) / BIG;
    let palm = blend(
        cap(q, vec3(0.0, 0.010, 0.0), vec3(0.014, -0.030, 0.0), 0.046, 0.042),
        bx(q, vec3(0.036, -0.062, 0.004), vec3(0.021, 0.042, 0.050), 0.018),
        0.02,
    );
    let mut o = add(NONE, mat::LEATHER, palm);
    for k in 0..4 {
        let z = -0.039 + 0.028 * k as f32;
        let long = [0.0, 0.004, 0.003, -0.004][k];
        let (a, b) = (vec3(0.038, -0.088, z), vec3(0.036, -0.136 - long, z));
        let c = vec3(-0.012, -0.122 - long, z);
        o = add(o, mat::LEATHER, tube(q, a, b, c, 0.0165, 0.0155).0);
        o = add(o, mat::LEATHER, cap(q, c, vec3(-0.038, -0.082, z), 0.0155, 0.0140));
        // dita corazzate, falange per falange
        o = add(o, mat::STEEL, bx(q, vec3(0.048, -0.106, z), vec3(0.010, 0.013, 0.0115), 0.004));
        o = add(o, mat::STEEL, bx(q, vec3(0.022, -0.146 - long, z), vec3(0.015, 0.008, 0.0115), 0.004));
    }
    // dorso: una piastra con le nocche
    o = add(
        o,
        mat::ARMOR,
        bx(q, vec3(0.054, -0.055, 0.003), vec3(0.011, 0.034, 0.050), 0.008) + groove(q.y + 0.040, 0.004, 0.005),
    );
    for k in 0..4 {
        o = add(o, mat::STEEL, q.distance(vec3(0.060, -0.088, -0.039 + 0.028 * k as f32)) - 0.0115);
    }
    let joint = vec3(-0.036, -0.058, -0.050);
    let thumb = cap(q, vec3(0.010, -0.030, -0.040), joint, 0.019, 0.0165);
    let o = add(o, mat::LEATHER, thumb.min(cap(q, joint, vec3(-0.038, -0.098, -0.046), 0.0165, 0.0145)));
    (o.0, o.1 * BIG)
}

fn thigh(p: Vec3, s: f32) -> Shape {
    let q = vec3(p.x * s, p.y, p.z);
    let leg = blend(
        cap(p, Vec3::ZERO, vec3(0.0, -0.39, 0.0), 0.132, 0.094),
        ell(p, vec3(0.0, -0.17, 0.010), vec3(0.138, 0.21, 0.145)),
        0.03,
    );
    let mut o = add(NONE, mat::FIRE, leg - folds(p.y, -0.36, 0.07, 80.0, 0.0, 0.010));
    // cosciale di ghisa: avvolge fuori e davanti, lascia scoperto il cavallo; il grembiule copre il resto
    let gap = -0.060 - q.x.max(p.z.abs() * 0.95 - 0.115);
    let edge = (p.y + 0.030 - 0.35 * q.x).max(-0.325 - p.y - 0.30 * p.z.max(-0.1)).max(gap);
    o = add(o, mat::CAST, both(shell(leg, -0.005, 0.026), edge));
    o = add(o, mat::STEEL, both(shell(leg, 0.0, 0.036), (edge + 0.012).abs() - 0.014));
    // a sinistra un'ampolla d'acqua santa, legata alla coscia
    if s < 0.0 {
        let c = vec3(0.176, -0.175, 0.010);
        o = add(o, mat::LEATHER, both(band(leg, p.y + 0.175, 0.020, 0.036), edge - 0.05));
        o = add(o, mat::GLASS, cap(q, c + Vec3::Y * 0.040, c - Vec3::Y * 0.050, 0.036, 0.036));
        o = add(o, mat::BRASS, disc(q, c + Vec3::Y * 0.066, Vec3::Y, 0.041, 0.016, 0.006));
        o = add(o, mat::BRASS, disc(q, c - Vec3::Y * 0.076, Vec3::Y, 0.041, 0.014, 0.006));
        o = add(o, mat::BRASS, disc(q, c, Vec3::Y, 0.042, 0.011, 0.004));
    }
    o
}

fn shin(p: Vec3) -> Shape {
    let a = p.z.atan2(p.x);
    let leg = cap(p, Vec3::ZERO, vec3(0.0, -0.20, 0.0), 0.094, 0.090);
    let mut o = add(NONE, mat::FIRE, leg - folds(p.y, 0.0, 0.10, 78.0, 0.0, 0.009));
    // gambale da fango: gomma spessa col risvolto largo in cima, incrostata in basso
    let calf = ell(p, vec3(0.0, -0.165, 0.022), vec3(0.126, 0.150, 0.122));
    let flare = cap(p, vec3(0.0, -0.10, 0.0), vec3(0.0, -0.36, 0.0), 0.106, 0.122);
    let g = both(both(blend(calf, flare, 0.04), p.y + 0.070), -0.345 - p.y);
    let g = g - 0.006 * (p.y * 44.0 + (a + 0.7).sin() * 1.4).sin() * ((p.y + 0.36) / 0.1).clamp(0.0, 1.0);
    let dirty = caked(p, -0.225);
    o = add(o, if dirty { mat::GRIME } else { mat::HIDE }, g - if dirty { 0.005 } else { 0.0 });
    o = add(o, mat::LEATHER, both(shell(g, -0.03, 0.017), (p.y + 0.094).abs() - 0.029));
    // parastinchi: una lastra di smalto a sesto acuto
    if p.z < 0.0 {
        let plate = arch(p.x, p.y, -0.330, -0.235, 0.072);
        o = add(o, mat::STEEL, both(shell(g, 0.0, 0.024), plate));
        o = add(o, if caked(p, -0.275) { mat::GRIME } else { mat::ARMOR }, both(shell(g, 0.0, 0.032), plate + 0.014));
    }
    // ginocchio: una coppa liscia col bordo
    let knee = ell(p, vec3(0.0, 0.008, -0.052), vec3(0.098, 0.102, 0.086));
    o = add(o, mat::ARMOR, both(shell(knee, -0.04, 0.0), p.z + 0.040));
    let l = vec2(p.x, p.y - 0.008).length();
    add(o, mat::BRASS, both(both(shell(knee, -0.03, 0.011), (l - 0.076).abs() - 0.012), p.z + 0.040))
}

/// Il piede, con l'origine nella caviglia: stivale, puntale, suola a carrarmato.
fn foot(p: Vec3) -> Shape {
    let last = bx(p, vec3(0.0, -0.045, -0.050), vec3(0.102, 0.058, 0.168), 0.050);
    let toe = ell(p, vec3(0.0, -0.030, -0.105), vec3(0.108, 0.080, 0.128));
    let upper = both(blend(last, toe, 0.03), -0.105 - p.y);
    let mut o = add(NONE, mat::LEATHER, both(blend(p.length() - 0.088, upper, 0.05), -0.105 - p.y));
    // stivale da cantiere: puntale di ferro consumato e tallone, il resto è fango
    let dirty = caked(p, -0.030);
    o = add(o, if dirty { mat::GRIME } else { mat::HIDE }, both(upper - 0.010, -0.100 - p.y));
    o = add(o, mat::STEEL, both(both(shell(upper, -0.015, 0.022), p.z + 0.125 + 0.25 * p.y), -0.095 - p.y));
    o = add(o, mat::STEEL, both(both(shell(upper, -0.015, 0.020), 0.055 - p.z), (p.y + 0.055).abs() - 0.034));
    let tread = 0.011 * ((p.z * 80.0).sin() > 0.1) as i32 as f32;
    let sole = bx(p, vec3(0.0, -0.103, -0.050), vec3(0.114, 0.026, 0.186), 0.012);
    add(o, mat::DARK, both(sole, -(p.y + 0.125 - tread)))
}

/// Una lama dell'ala: rachide in mezzo, filo dritto, punta tagliata in diagonale, più spessa da un lato così ognuna fa
/// gradino sulla vicina.
fn feather(p: Vec3, at: Vec2, dir: Vec2, len: f32, w: f32, thick: f32) -> f32 {
    let e = p.xy() - at;
    let (u, v) = (e.dot(dir), e.dot(vec2(-dir.y, dir.x)));
    if u < -0.10 || u > len + 0.10 || v.abs() > w + 0.10 {
        return (u - len).max(-u).max(v.abs() - w).max(0.03);
    }
    let t = (u / len).clamp(0.0, 1.0);
    let half = w * (0.60 + 0.40 * (t * 4.0).min(1.0)) * (1.0 - t.powi(6)).sqrt();
    let quill = 0.007 * (1.0 - v.abs() / 0.012).max(0.0);
    // tacche sul filo: lame usate
    let nick = 0.007 * ((u * 41.0 + at.x * 90.0).sin() - 0.86).max(0.0) * 7.0;
    let th = thick * (1.0 - 0.45 * t) + v * 0.16 + quill;
    ((v.abs() - half + nick) * 0.9).max(-u).max(u - len + (v + w) * 0.7).max(p.z.abs() - th.max(0.005))
}
/// Lama con la punta chiara e un rivetto alla radice.
fn blade(o: Shape, p: Vec3, at: Vec2, dir: Vec2, len: f32, w: f32) -> Shape {
    let u = (p.xy() - at).dot(dir);
    let m = if u > len - 0.20 * len.min(0.6) { mat::ARMOR } else { mat::STEEL };
    add(o, m, feather(p, at, dir, len, w, 0.013))
}

/// Dal cardine al polso dell'ala grande, dove si piega.
pub const WRIST: Vec2 = vec2(0.28, 0.13);
fn wing(p: Vec3, s: f32) -> Shape {
    let p = vec3(p.x * s, p.y, p.z);
    let mut o = NONE;
    for k in 0..5 {
        let t = (k as f32 + 0.6) / 5.0;
        o = blade(o, p, WRIST * t, Vec2::from_angle(-1.68 + 0.16 * t), 0.36 + 0.16 * t, 0.052);
    }
    for k in 0..6 {
        let t = (k as f32 + 0.3) / 6.0;
        o = add(o, mat::ARMOR, feather(p, WRIST * t, Vec2::from_angle(-1.66 + 0.14 * t), 0.21, 0.044, 0.024));
    }
    // braccio: trave, pistone, piastra
    let end = WRIST.extend(0.0);
    o = add(o, mat::STEEL, cap(p, Vec3::ZERO, end, 0.038, 0.032));
    let n = vec3(-0.42, 0.907, 0.0);
    o = add(o, mat::DARK, cap(p, n * 0.052, end * 0.6 + n * 0.050, 0.019, 0.019));
    o = add(o, mat::STEEL, cap(p, end * 0.5 + n * 0.050, end * 0.94 + n * 0.046, 0.010, 0.010));
    let l = p.dot(vec3(0.907, 0.42, 0.0));
    let plate = bx(vec3(l, p.dot(n), p.z), vec3(0.150, -0.006, 0.0), vec3(0.085, 0.030, 0.046), 0.010);
    o = add(o, mat::ARMOR, plate + groove(l - 0.150, 0.005, 0.006));
    // il polso è un occhio
    o = add(o, mat::STEEL, disc(p, end, Vec3::Z, 0.078, 0.040, 0.010));
    o = eye(o, p, end + Vec3::Z * 0.042, Vec3::Z, 0.058);
    add(o, mat::STEEL, disc(p, Vec3::ZERO, Vec3::Z, 0.056, 0.042, 0.010))
}
/// La mano dell'ala: lame lunghe a ventaglio, dal polso in fuori.
fn tip(p: Vec3, s: f32) -> Shape {
    let p = vec3(p.x * s, p.y, p.z + 0.054);
    let bone = vec2(0.34, -0.02);
    let mut o = NONE;
    for k in 0..9 {
        let t = (k as f32 + 0.2) / 9.0;
        o = blade(o, p, bone * t, Vec2::from_angle(-0.92 + 0.80 * t), 0.50 + 0.30 * t, 0.050);
    }
    for k in 0..9 {
        let t = (k as f32 + 0.1) / 9.0;
        o = add(o, mat::ARMOR, feather(p, bone * t, Vec2::from_angle(-0.98 + 0.72 * t), 0.23, 0.042, 0.026));
    }
    o = add(o, mat::STEEL, cap(p, Vec3::ZERO, bone.extend(0.0), 0.030, 0.022));
    o
}
/// Ala piccola in un pezzo solo: `n` lame a ventaglio, la più lunga `len`, che nascono da un mozzo. Punta in alto.
fn fan(p: Vec3, s: f32, n: usize, len: f32, spread: f32) -> Shape {
    let p = vec3(p.x * s, p.y, p.z);
    let mut o = NONE;
    let dir = |t: f32| Vec2::from_angle(std::f32::consts::FRAC_PI_2 - spread * (t - 0.12));
    for k in 0..n {
        let t = (k as f32 + 0.5) / n as f32;
        o = blade(o, p, dir(t) * 0.03, dir(t), len * (1.0 - 0.45 * t * t), 0.040);
    }
    for k in 0..n {
        let t = (k as f32 + 0.3) / n as f32;
        o = add(o, mat::ARMOR, feather(p, dir(t) * 0.02, dir(t), len * 0.42 * (1.0 - 0.3 * t), 0.036, 0.024));
    }
    o = add(o, mat::STEEL, disc(p, Vec3::ZERO, Vec3::Z, 0.060, 0.034, 0.010));
    eye(o, p, Vec3::Z * 0.034, Vec3::Z, 0.042)
}

/// Di quanto ogni pezzo è ingrossato rispetto al disegno.
fn girth(l: Limb) -> Vec3 {
    match l {
        Body => GIRTH,
        Eye | Tail => vec3(GIRTH.x, 1.0, 1.0),
        ArmL | ArmR | ForeL | ForeR | HandL | HandR => Vec3::splat(BRAWN),
        LegL | LegR | ShinL | ShinR | FootL | FootR => vec3(STOUT, 1.0, STOUT),
        ApronL | ApronR | FlapL | FlapR => vec3(STOUT, 1.0, 1.0),
        _ => Vec3::ONE,
    }
}
fn shape(l: Limb, p: Vec3) -> Shape {
    let k = girth(l);
    let o = slim(l, p / k);
    // la distanza resta per difetto, come serve a chi scolpisce
    (o.0, o.1 * k.min_element())
}
fn slim(l: Limb, p: Vec3) -> Shape {
    match l {
        Body => body(p),
        Head | Halo | Wheel | Rim => {
            let q = p / CROWN;
            let o = match l {
                Head => head(q),
                Halo => halo(q),
                Wheel => wheel(q, 0.335, 8.0, 0.045),
                _ => wheel(q, 0.420, 10.0, 0.047),
            };
            (o.0, o.1 * CROWN)
        }
        Eye => ball(p),
        Flame => flame(p),
        Tail => tail(p),
        ApronL => apron(p, -1.0, false),
        ApronR => apron(p, 1.0, false),
        FlapL => apron(p, -1.0, true),
        FlapR => apron(p, 1.0, true),
        Censer => censer(p),
        ArmL => upper(p, -1.0),
        ArmR => upper(p, 1.0),
        ForeL => fore(p, -1.0),
        ForeR => fore(p, 1.0),
        HandL => hand(p, -1.0),
        HandR => hand(p, 1.0),
        LegL => thigh(p, -1.0),
        LegR => thigh(p, 1.0),
        ShinL => shin(p),
        ShinR => shin(p),
        FootL | FootR => foot(p),
        WingL => wing(p, -1.0),
        WingR => wing(p, 1.0),
        TipL => tip(p, -1.0),
        TipR => tip(p, 1.0),
        CrestL => fan(p, -1.0, 6, 0.44, 0.95),
        CrestR => fan(p, 1.0, 6, 0.44, 0.95),
        HemL => fan(p, -1.0, 6, 0.66, 0.70),
        HemR => fan(p, 1.0, 6, 0.66, 0.70),
    }
}
/// Scatola che contiene il pezzo e lato del cubetto.
fn bounds(l: Limb) -> (Vec3, Vec3, f32) {
    // i pezzi di sinistra sono lo specchio di quelli di destra
    let side = |lo: Vec3, hi: Vec3, v: f32, left: bool| {
        if left { (vec3(-hi.x, lo.y, lo.z), vec3(-lo.x, hi.y, hi.z), v) } else { (lo, hi, v) }
    };
    let (lo, hi, v) = match l {
        Body => (vec3(-0.42, -0.30, -0.36), vec3(0.42, 0.74, 0.40), 0.0150),
        Head => (vec3(-0.145, -0.145, -0.145), vec3(0.145, 0.145, 0.158), 0.0085),
        Eye => (vec3(-0.08, -0.08, -0.08), vec3(0.08, 0.08, 0.08), 0.008),
        Halo => (vec3(-0.218, -0.033, -0.218), vec3(0.218, 0.033, 0.218), 0.0080),
        Wheel => (vec3(-0.264, -0.046, -0.264), vec3(0.264, 0.046, 0.264), 0.0115),
        Rim => (vec3(-0.323, -0.053, -0.323), vec3(0.323, 0.053, 0.323), 0.0118),
        Flame => (vec3(-0.23, -0.08, -0.23), vec3(0.23, 0.41, 0.23), 0.018),
        Tail => (vec3(-0.24, -0.58, -0.10), vec3(0.24, 0.04, 0.10), 0.012),
        ApronL | ApronR | FlapL | FlapR => {
            side(vec3(-0.14, -0.56, -0.05), vec3(0.19, 0.04, 0.13), 0.0125, matches!(l, ApronL | FlapL))
        }
        Censer => (vec3(-0.10, -0.38, -0.10), vec3(0.10, 0.04, 0.10), 0.0095),
        ArmL | ArmR => side(vec3(-0.15, -0.44, -0.24), vec3(0.29, 0.23, 0.25), 0.013, l == ArmL),
        ForeL | ForeR => (vec3(-0.15, -0.32, -0.15), vec3(0.15, 0.11, 0.18), 0.011),
        HandL | HandR => (vec3(-0.10, -0.21, -0.11), vec3(0.10, 0.09, 0.10), 0.009),
        LegL | LegR => side(vec3(-0.18, -0.51, -0.20), vec3(0.23, 0.16, 0.19), 0.0135, l == LegL),
        ShinL | ShinR => (vec3(-0.17, -0.45, -0.18), vec3(0.17, 0.13, 0.19), 0.0125),
        FootL | FootR => (vec3(-0.14, -0.15, -0.27), vec3(0.14, 0.11, 0.16), 0.012),
        WingL | WingR => side(vec3(-0.12, -0.54, -0.07), vec3(0.42, 0.24, 0.11), 0.013, l == WingL),
        TipL | TipR => side(vec3(-0.08, -0.72, -0.12), vec3(1.18, 0.11, 0.03), 0.0155, l == TipL),
        CrestL | CrestR => side(vec3(-0.14, -0.10, -0.06), vec3(0.42, 0.58, 0.06), 0.012, l == CrestL),
        HemL | HemR => side(vec3(-0.14, -0.10, -0.06), vec3(0.42, 0.74, 0.06), 0.013, l == HemL),
    };
    let k = girth(l);
    (lo * k, hi * k, v * k.max_element().sqrt())
}
/// Di quanto si può spostare la superficie alleggerendola, in metri.
pub const SLACK: f32 = 0.0016;
/// Modello di un pezzo.
pub fn limb(l: Limb) -> Grid {
    let (lo, hi, v) = bounds(l);
    Grid::sculpt(lo, hi, v, |p| shape(l, p))
}

#[test]
fn ogni_pezzo_e_intero_e_ci_sta() {
    for (l, _) in super::angel::LIMBS {
        let g = limb(l);
        let parts = g.components();
        assert!(parts[0].len() * 100 > g.count * 97, "{l:?}: {} pezzi", parts.len());
        // niente tagliato dal bordo della scatola
        let (lo, hi, v) = bounds(l);
        for k in 0..60 {
            for j in 0..60 {
                let t = vec3(k as f32, j as f32, 0.0) / 59.0;
                for a in 0..3 {
                    let w = [t, t.zxy(), t.yzx()][a];
                    for side in [Vec3::ZERO, Vec3::AXES[(a + 2) % 3]] {
                        let p = lo + (hi - lo) * (w + side);
                        assert!(shape(l, p).1 > -v * 0.5, "{l:?} esce dalla scatola in {p}");
                    }
                }
            }
        }
    }
}

#[test]
fn peso_del_modello() {
    let t = std::time::Instant::now();
    let (mut before, mut sum, mut verts) = (0, 0, 0);
    for (l, _) in super::angel::LIMBS {
        let m = super::mesh::build(&limb(l), false).unwrap();
        let a = m.indices().unwrap().len() / 3;
        let m = super::lighten::lighten(m, SLACK);
        let b = m.indices().unwrap().len() / 3;
        println!("{l:?} {a} -> {b}");
        before += a;
        sum += b;
        verts += m.count_vertices();
    }
    println!("in tutto {before} -> {sum} triangoli, {verts} vertici, {:?}", t.elapsed());
    assert!(sum < 500_000, "{sum} triangoli");
}
