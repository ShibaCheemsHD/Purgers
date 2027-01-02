//! L'angelo: una caldaia che cammina, vestita per la bonifica. Dentro la corazza non c'è un corpo ma il fuoco: lo sportello
//! sul petto lo mostra, le canne d'organo sulla schiena sfogano il vapore. Attorno, la tenuta da lavoro: stola, grembiule
//! spaccato, guantoni, gambali, turibolo. Al posto della testa un occhio in mezzo alle ruote. Poche forme grandi: si devono
//! leggere da dietro, da lontano e in corsa. Ogni pezzo ha l'origine nella sua giuntura; le pose sono in `angel.rs`.
use super::angel::Limb::{self, *};
use crate::sim::model::{add, blend, both, bx, cap, disc, ell, groove, hoop, tube};
use crate::sim::voxel::{Grid, mat};
use bevy::prelude::*;

/// Quanto è massiccio l'angelo: le forme sono disegnate asciutte e poi ingrossate, senza cambiare statura.
/// Busto in larghezza e profondità, braccia intere, gambe solo in grossezza.
const GIRTH: Vec3 = vec3(1.13, 1.0, 1.10);
const BRAWN: f32 = 1.14;
const STOUT: f32 = 1.22;

// Lo scheletro. Tutto nello spazio del busto (origine in vita, z negativa in avanti), lato destro; il sinistro è lo specchio.
/// Attacco del braccio.
pub const SHOULDER: Vec3 = vec3(0.500, 0.430, 0.0);
/// Dalla spalla al gomito e dal gomito al polso.
pub const ARM: (f32, f32) = (0.370, 0.340);
/// Dove passa l'impugnatura dentro la mano chiusa, dal polso.
pub const PALM: Vec3 = vec3(0.0, -0.108 * BRAWN, 0.0);
/// Attacco della gamba, dal suolo.
pub const HIP: Vec3 = vec3(0.185, 0.985, 0.0);
/// Dall'anca al ginocchio e dal ginocchio alla caviglia.
pub const LEG: (f32, f32) = (0.450, 0.425);
/// Altezza della caviglia quando la suola tocca terra.
pub const ANKLE: f32 = 0.110;
/// Dalla caviglia al punto in cui il piede si piega sulle dita, e da lì alla punta.
pub const BALL: f32 = 0.120;
/// Altezza della vita dal suolo, e quanto più in basso sta il centro del bacino.
pub const WAIST: f32 = 1.145;
pub const PELVIS: f32 = 0.160;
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
    // petto, vita e bacino, come stanno da fermo
    let q = p / GIRTH;
    [slim(Body, q), slim(Waist, q), slim(Hips, q + Vec3::Y * PELVIS)].into_iter().filter(|s| s.0 != mat::AIR).map(|s| s.1).fold(9.0, f32::min)
}

pub(super) type Shape = (u8, f32);
pub(super) const NONE: Shape = (mat::AIR, 9.0);

fn mir(p: Vec3) -> Vec3 {
    vec3(p.x.abs(), p.y, p.z)
}
/// Lastra che segue una forma: va da `a` a `b` fuori dalla superficie.
pub(super) fn shell(d: f32, a: f32, b: f32) -> f32 {
    both(d - b, a - d)
}
/// Taglio netto con uno smusso di `c`: lo spigolo di una lastra d'acciaio, non di una saponetta.
pub(super) fn cut(a: f32, b: f32) -> f32 {
    a.max(b).max((a + b) * std::f32::consts::FRAC_1_SQRT_2 + 0.0035)
}
/// Solido a facce piane: ogni faccia col suo verso e quanto dista dall'origine.
fn facets(p: Vec3, faces: &[(Vec3, f32)]) -> f32 {
    faces.iter().fold(-9.0, |d, (n, h)| cut(d, n.normalize().dot(p) - h))
}
/// Raggio attorno a y di un ottagono: le lamiere piegate a pressa hanno otto facce, non sono tubi.
fn octagon(x: f32, z: f32) -> f32 {
    let (x, z) = (x.abs(), z.abs());
    x.max(z).max((x + z) * std::f32::consts::FRAC_1_SQRT_2)
}
/// Maglia di ferro: file di anelli fitti.
fn mail(p: Vec3, a: f32) -> f32 {
    0.0035 * ((p.y * 190.0).sin() + (a * 13.0 + (p.y * 95.0).floor() * 0.5).sin())
}

/// Occhio incassato in una palpebra di metallo, centro `c`, rivolto verso `n`, mezza larghezza `r`.
pub(super) fn eye(mut o: Shape, p: Vec3, c: Vec3, n: Vec3, r: f32) -> Shape {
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
pub(super) fn trunk(p: Vec3) -> f32 {
    let chest = ell(p, vec3(0.0, 0.31, 0.0), vec3(0.330, 0.265, 0.235));
    let yoke = cap(p, vec3(-0.25, 0.43, 0.01), vec3(0.25, 0.43, 0.01), 0.140, 0.140);
    let belly = ell(p, vec3(0.0, 0.05, -0.005), vec3(0.225, 0.20, 0.185));
    let hip = ell(p, vec3(0.0, -0.11, 0.0), vec3(0.255, 0.135, 0.190));
    blend(blend(blend(chest, yoke, 0.09), belly, 0.09), hip, 0.06)
}

/// Sesto acuto largo `w` per parte, dalla soglia `low` in su; le due curve partono da `y`.
pub(super) fn arch(x: f32, v: f32, low: f32, y: f32, w: f32) -> f32 {
    let side = if v > y { vec2(x.abs() + w * 0.6, v - y).length() - w * 1.6 } else { x.abs() - w };
    side.max(low - v)
}
/// Sporco rappreso: vero sotto un orlo irregolare attorno all'altezza `y`.
pub(super) fn caked(p: Vec3, y: f32) -> bool {
    let n = (p.x * 31.0 + 1.0).sin() + (p.z * 27.0 + p.x * 11.0).sin() + 0.6 * (p.x * 67.0 - p.z * 53.0).sin();
    p.y < y + 0.022 * n
}

/// Le facce della corazza del petto: una chiglia in mezzo, le spalle spioventi, il ventre che rientra.
fn cuirass(q: Vec3) -> f32 {
    facets(
        q,
        &[
            (vec3(0.36, 0.0, -1.0), 0.268),
            (vec3(0.25, 0.80, -0.90), 0.468),
            (vec3(0.30, -0.62, -1.0), 0.178),
            (vec3(1.0, 0.0, -0.30), 0.332),
            (vec3(1.0, -0.62, -0.10), 0.222),
            (vec3(0.45, 0.0, 1.0), 0.262),
            (vec3(0.15, 0.0, 1.0), 0.240),
            (vec3(0.45, 1.0, 0.10), 0.560),
        ],
    )
}
/// Il petto: la caldaia dentro una corazza a facce piane.
fn body(p: Vec3) -> Shape {
    let q = mir(p);
    let t = cuirass(q);
    let front = p.z < 0.0;
    // lo sportello della fornace: un arco a sesto acuto, con la brace in fondo
    let door = if front { arch(p.x, p.y, 0.060, 0.205, 0.104) } else { 9.0 };
    // il cavo delle braccia
    let hole = vec2(q.x - 0.430, p.y - 0.43).length() - 0.118;
    let open = (-hole).max(0.004 - p.y);
    let mut o = if door < 0.004 { add(NONE, mat::VISOR, cut(t + 0.050, -p.y)) } else { add(NONE, mat::CAST, cut(t, open)) };
    if door < 0.05 && door >= 0.0 {
        o = add(NONE, mat::CAST, cut(cut(t, open), -door));
    }
    // il labbro in fondo alla corazza, che copre le lame della vita
    o = add(o, mat::STEEL, cut(cut(shell(t, -0.02, 0.012), (p.y - 0.020).abs() - 0.017), -door));
    // due petti di smalto, uno per lato della stola, con l'orlo d'ottone
    let breast = cut(cut(0.262 - 0.30 * (q.x - 0.10) - p.y, q.y - 0.500), 0.012 - door);
    if front {
        o = add(o, mat::ARMOR, cut(cut(shell(t, -0.01, 0.018), breast), -hole + 0.004));
        o = add(o, mat::BRASS, cut(cut(shell(t, -0.01, 0.024), (breast + 0.008).abs() - 0.009), -hole + 0.004));
        // il ventre: due costole di smalto per lato
        for (y, w) in [(0.185, 0.026), (0.105, 0.024)] {
            let rib = cut((p.y - y + 0.22 * (q.x - 0.12)).abs() - w, 0.135 - q.x);
            o = add(o, mat::ARMOR, cut(cut(shell(t, -0.01, 0.013), rib), open));
        }
        // cornice d'ottone doppia e grata: una croce sola
        o = add(o, mat::BRASS, cut(shell(t, -0.03, 0.036), (door - 0.013).abs() - 0.013));
        o = add(o, mat::BRASS, cut(shell(t, -0.03, 0.022), (door - 0.032).abs() - 0.007));
        let cross = (p.x.abs() - 0.013).min(cut((p.y - 0.225).abs() - 0.013, p.x.abs() - 0.104));
        o = add(o, mat::CAST, cut(shell(t, -0.050, 0.010), cross.max(door)));
        // ribattini lungo la cornice
        for (x, y) in [(0.150, 0.075), (0.150, 0.205), (0.092, 0.352)] {
            o = add(o, mat::BRASS, vec3(q.x - x, p.y - y, 0.0).length().max(t - 0.017) - 0.0085);
        }
    }
    // dietro: una lastra di smalto alta, spezzata in tre
    if !front {
        let slab = cut(q.x - 0.300, 0.345 - p.y);
        o = add(o, mat::ARMOR, cut(cut(shell(t, -0.01, 0.014), slab), -hole + 0.004) + groove(q.x - 0.10, 0.004, 0.008));
    }
    // stola: due strisce pesanti che scavalcano le spalle e scendono ai lati dello sportello
    let strip = (q.x - 0.182).abs() - 0.036;
    let low = if front { 0.055 - p.y } else { 0.330 - p.y };
    let stole = cut(cut(shell(t, -0.01, 0.032), strip), low);
    o = add(o, mat::SUIT, stole);
    o = add(o, mat::BRASS, cut(cut(shell(t, -0.01, 0.036), (strip + 0.004).abs() - 0.004), low));
    o = add(o, mat::TAPE, cut(cut(shell(t, -0.01, 0.037), strip), (p.y - low - p.y - 0.0).abs().min((low + 0.030).abs()) - 0.012));
    // la gorgiera: un colletto alto a otto facce, aperto davanti; ne esce la fiamma
    let c = vec3(p.x, p.y, p.z + 0.015);
    let r = octagon(c.x, c.z);
    let top = 0.625 + 0.42 * c.z.max(-0.12) + 0.10 * (c.x.abs() - 0.10).max(0.0);
    let wall = (r - 0.176 - 0.30 * (p.y - 0.47)) * 0.95;
    let ring = |a: f32, b: f32| cut(cut(shell(wall, a, b), p.y - top), 0.42 - p.y);
    o = add(o, mat::CAST, ring(-0.016, 0.010));
    o = add(o, mat::ARMOR, cut(ring(0.0, 0.022), p.y - top + 0.040));
    o = add(o, mat::BRASS, cut(shell(wall, -0.024, 0.024), (p.y - top + 0.008).abs() - 0.013));
    rear(o, p)
}
/// La schiena: canne d'organo, l'occhio, le rotaie delle ali. Uguale nei due disegni.
pub(super) fn rear(mut o: Shape, p: Vec3) -> Shape {
    let q = mir(p);
    let front = p.z < 0.0;
    // canne d'organo sulla schiena: gli scarichi del vapore. Le due esterne salgono ai lati dell'occhio, come attorno a un
    // rosone; ogni canna ha il piede a cono e la bocca accesa
    if !front {
        let k = (p.x / 0.066).round().clamp(-2.0, 2.0);
        let high = [0.155, 0.180, 0.420][k.abs() as usize];
        let c = vec3(k * 0.066, 0.030, 0.275);
        let foot = 0.55 + 0.45 * ((p.y + 0.015) / 0.075).clamp(0.0, 1.0);
        let pipe = (vec2(p.x - c.x, p.z - c.z).length() - 0.0275 * foot) * 0.9;
        o = add(o, mat::BRASS, cut(pipe, (p.y - (high - 0.015) * 0.5).abs() - (high + 0.015) * 0.5));
        let collar = cut(pipe - 0.006, (p.y - high + 0.022).abs() - 0.007);
        o = add(o, mat::BRASS, collar);
        if bx(p, c + vec3(0.0, 0.030, 0.020), vec3(0.015, 0.013, 0.018), 0.003) < 0.0 {
            o = (mat::VISOR, (p.z - 0.290).max(-0.02));
            if o.1 >= 0.0 {
                o.0 = mat::AIR;
            }
        }
        o = add(o, mat::CAST, bx(p, vec3(0.0, 0.005, 0.255), vec3(0.170, 0.014, 0.052), 0.004));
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
    o = add(o, mat::CAST, bx(q, vec3(0.205, 0.275, 0.235), vec3(0.030, 0.250, 0.050), 0.004));
    for (hub, w) in [(CREST_0, 0.030), (WING_0, 0.038), (HEM_0, 0.030)] {
        let root = vec3(0.205, hub.y.clamp(0.04, 0.50), 0.235);
        o = add(o, mat::DARK, cap(q, root, hub, w + 0.004, w));
        o = add(o, mat::STEEL, disc(q, hub, Vec3::Z, w + 0.014, 0.020, 0.004));
    }
    o
}

/// La vita: tre lame di ferro una sull'altra. Quando il busto si piega si aprono, e in mezzo si vede il fuoco.
fn waist(p: Vec3) -> Shape {
    let t = trunk(p);
    let ends = (p.y - 0.045).max(-0.150 - p.y);
    let mut o = add(NONE, mat::FIRE, cut(t + 0.006, ends));
    for k in 0..3 {
        let y = 0.012 - 0.056 * k as f32;
        // ogni lama è un cono: larga sotto, infilata sotto quella di sopra
        let v = (p.y - y) / 0.030;
        let lame = shell(t, 0.0, 0.017 - 0.009 * v);
        o = add(o, if k == 1 { mat::CAST } else { mat::STEEL }, cut(lame, (p.y - y).abs() - 0.029));
        // un ribattino d'ottone sui fianchi e davanti
        for n in [vec3(1.0, 0.0, 0.0), vec3(0.62, 0.0, -0.78)] {
            let c = mir(p) - n * vec3(0.236, 0.0, 0.196) - Vec3::Y * (y - 0.008);
            o = add(o, mat::BRASS, c.length() - 0.0105);
        }
    }
    o
}

/// Il bacino: cinturone, due falde d'acciaio che si allargano, la maglia sotto. L'origine è tra le due anche.
fn hips(p: Vec3) -> Shape {
    let q = mir(p);
    let t = trunk(p - Vec3::Y * PELVIS);
    let a = p.z.atan2(p.x);
    // la maglia chiude sotto e lascia passare le cosce
    let mesh = ell(p, vec3(0.0, 0.010, 0.0), vec3(0.262, 0.150, 0.196));
    let mut o = add(NONE, mat::DARK, cut(mesh.min(t) - mail(p, a), p.y - 0.080));
    // falde: due anelli a cono, aperti davanti dove cade il grembiule
    for (k, (y, out)) in [(0.018, 0.040), (-0.040, 0.062)].into_iter().enumerate() {
        let cone = octagon(p.x / 1.26, p.z) - 0.182 - out - (y - p.y) * 0.42;
        let edge = cut((p.y - y).abs() - 0.036, if p.z < 0.0 { 0.085 - q.x } else { 0.075 - q.x });
        o = add(o, if k == 0 { mat::CAST } else { mat::ARMOR }, cut(shell(cone, -0.014, 0.0), edge));
        o = add(o, mat::BRASS, cut(shell(cone, -0.016, 0.006), cut(edge, p.y - y + 0.024)));
    }
    // cinturone alto da fatica, con una fibbia tonda
    o = add(o, mat::LEATHER, cut(shell(t, -0.02, 0.040), (p.y - 0.078).abs() - 0.036));
    o = add(o, mat::STEEL, cut(shell(t, -0.02, 0.045), ((p.y - 0.078).abs() - 0.034).abs() - 0.005));
    let b = vec3(0.0, 0.075, -0.232);
    o = add(o, mat::BRASS, disc(p, b, Vec3::Z, 0.070, 0.026, 0.006));
    let sign = bx(p, b, vec3(0.010, 0.046, 0.034), 0.002).min(bx(p, b, vec3(0.046, 0.010, 0.034), 0.002));
    o = add(o, mat::CAST, sign);
    hung(o, p)
}
/// Ciò che pende dalla cintura.
pub(super) fn hung(mut o: Shape, p: Vec3) -> Shape {
    // appesa a sinistra, la spazzola: è pur sempre una squadra di pulizie
    let e = p - vec3(-0.318, 0.000, 0.045);
    o = add(o, mat::WOOD, bx(e, Vec3::ZERO, vec3(0.016, 0.085, 0.040), 0.006));
    o = add(o, mat::BONE, bx(e, vec3(-0.026, 0.0, 0.0), vec3(0.016, 0.070, 0.030), 0.004));
    o = add(o, mat::LEATHER, bx(e, vec3(0.018, 0.092, 0.0), vec3(0.028, 0.012, 0.012), 0.004));
    // il gancio del turibolo
    let at = CENSER_0 + vec3(-0.012, 0.004, 0.0);
    o = add(o, mat::BRASS, cap(p, at - Vec3::X * 0.05, at - Vec3::X * 0.015, 0.012, 0.010));
    add(o, mat::BRASS, hoop(p, at, Vec3::Z, 0.026, 0.010))
}

/// Uno scarsellone: la lastra appesa alla cintura davanti alla coscia. L'origine è il cardine, la faccia guarda -z.
fn tasset(p: Vec3, s: f32) -> Shape {
    let x = p.x * s;
    // uno scudo stretto che finisce a punta, con una chiglia in mezzo
    let edge = cut(x.abs() - 0.098, cut((x.abs() * 0.85 - p.y - 0.385) * 0.76, p.y + 0.012));
    let z = p.z + 0.030 - 0.20 * x.abs() - 0.05 * (p.y + 0.18).max(-0.1);
    let mut o = add(NONE, mat::CAST, cut(z.abs() - 0.009, edge));
    // tre lastre di smalto una sull'altra, ognuna più bassa della vicina
    for (k, y) in [0.0f32, -0.115, -0.225].into_iter().enumerate() {
        let part = cut(cut(edge + 0.013, p.y - y + 0.026), y - 0.118 - p.y);
        let lift = 0.022 - 0.004 * k as f32;
        let m = if caked(p, -0.300) { mat::GRIME } else { mat::ARMOR };
        o = add(o, m, cut(z.abs() - lift + 0.05 * (p.y - y + 0.07).clamp(-0.06, 0.06), part));
    }
    o = add(o, mat::BRASS, cut(z.abs() - 0.021, (edge + 0.006).abs() - 0.0065));
    // due cinghie la tengono alla cintura
    let strap = cut(cut((x.abs() - 0.055).abs() - 0.016, z.abs() - 0.016), (p.y - 0.006).abs() - 0.030);
    o = add(o, mat::LEATHER, strap);
    add(o, mat::BRASS, vec2(x, p.y + 0.170).length().max(z.abs() - 0.026) - 0.012)
}
/// Dove pende il turibolo e dove nascono i due teli del grembiule (quello di destra), dal centro del bacino.
const CENSER_0: Vec3 = vec3(0.325, 0.060, 0.080);
pub const CENSER: Vec3 = wide(CENSER_0);
const APRON_0: Vec3 = vec3(0.052, 0.075, -0.252);
pub const APRON: Vec3 = wide(APRON_0);

/// Cardine dello scarsellone di destra, dal centro del bacino, e quanto la lastra guarda in fuori.
const TASSET_0: Vec3 = vec3(0.180, 0.040, -0.222);
pub const TASSET: Vec3 = wide(TASSET_0);
pub const SPLAY: f32 = 0.50;
/// Cardine dello spallaccio di destra, sul busto: in cima alla spalla, verso il collo.
pub const PAD: Vec3 = vec3(0.420, 0.545, 0.0);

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
    let (a, b) = (-0.046 - 0.004 * u, 0.062 + 0.034 * u);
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
        o = add(o, mat::LEATHER, both((z + 0.012).abs() - 0.014, both(e.x.abs() - 0.034, e.y.abs() - 0.040)));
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
            let ray = if crate::sim::model::real() > 0 { 0.0012 } else { 0.005 } * (turn * 11.0).sin();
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
pub(super) const CROWN: f32 = 0.66;
pub(super) const HOOP: f32 = 0.255;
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

/// Dove il telo dietro si piega, e quanto è lungo.
pub const TRAIN: f32 = 0.360;
const LONG: f32 = 0.780;
/// Il telo dietro, pesante come un piviale: appeso sotto il cinturone, con la croce e una riga di scrittura sull'orlo.
fn tail(p: Vec3, low: bool) -> Shape {
    let p = if low { p - Vec3::Y * TRAIN } else { p };
    let q = mir(p);
    let u = (-p.y / LONG).clamp(0.0, 1.0);
    let w = 0.160 + 0.075 * u;
    let wave = 0.012 * (p.x * 24.0).sin() * u;
    let z = p.z - 0.03 * u * u + 0.32 * p.x * p.x - wave;
    let hem = 0.040 * (q.x / w - 0.5).abs() + 0.006 * (p.x * 60.0).sin();
    let sheet = bx(vec3(p.x, p.y, z), vec3(0.0, -LONG * 0.5 - 0.005, 0.0), vec3(w, LONG * 0.5 + 0.005, 0.013), 0.008);
    let part = if low { p.y + TRAIN - 0.004 } else { -TRAIN - p.y };
    let d = both(sheet, -(p.y + LONG - hem)).max(part);
    let dirty = caked(p, 0.065 - LONG);
    let mut o = add(NONE, if dirty { mat::GRIME } else { mat::SUIT }, d);
    o = add(o, if dirty { mat::GRIME } else { mat::LEATHER }, both(d - 0.007, (q.x - w).abs() - 0.014));
    o = add(o, mat::TAPE, both(d - 0.006, both(q.x - 0.025, p.y + 0.02)));
    let bar = both(d - 0.006, both((p.y + LONG - 0.115).abs() - 0.036, q.x - w + 0.018));
    // due righe di caratteri: aste, pance, spazi
    let ink = |y: f32, seed: f32| {
        let c = p.x * 62.0 + seed;
        let f = c.rem_euclid(1.0) - 0.5;
        let g = ((c.floor() * 12.99 + seed).sin() * 437.6).rem_euclid(1.0);
        let v = (p.y - y) / 0.011;
        g > 0.16 && v.abs() < 1.0 && (f.abs() - 0.10 < 0.0 || ((v - (g - 0.5) * 1.6).abs() < 0.34 && f.abs() < 0.40))
    };
    let word = ink(0.129 - LONG, 3.0) || ink(0.100 - LONG, 8.0);
    o = add(o, if word && q.x < w - 0.030 { mat::DARK } else { mat::TAPE }, bar);
    if low { o } else { add(o, mat::STEEL, bx(p, vec3(0.0, -0.004, 0.0), vec3(0.120, 0.016, 0.022), 0.008)) }
}

/// Il braccio: maglia, e un manicotto di lamiera a otto facce.
fn upper(p: Vec3, s: f32) -> Shape {
    let q = vec3(p.x * s, p.y, p.z);
    let a = p.z.atan2(p.x);
    let sl = blend(p.length() - 0.104, cap(p, Vec3::ZERO, vec3(0.0, -ARM.0 / BRAWN, 0.0), 0.098, 0.080), 0.03);
    let mut o = add(NONE, mat::DARK, sl - mail(p, a));
    let tube = octagon(p.x, p.z) - 0.103 + 0.05 * (p.y + 0.12);
    let long = (p.y + 0.195).abs() - 0.068;
    o = add(o, mat::CAST, cut(shell(tube, -0.02, 0.0), long));
    o = add(o, mat::STEEL, cut(shell(tube, -0.02, 0.006), (long + 0.008).abs() - 0.007));
    // fuori, una lastra con la chiglia
    let plate = cut(cut((p.y + 0.195).abs() - 0.050, q.z.abs() - 0.052), 0.02 - q.x);
    add(o, mat::ARMOR, cut(shell(tube + 0.10 * q.z.abs(), 0.0, 0.018), plate))
}

/// Lo spallaccio: tre lastre a facce piane una sull'altra, e una cresta che ripara il collo. Sta appeso al busto con un
/// cardine suo (`PAD`): il braccio lo solleva, il peso lo fa ricadere. L'origine è quella del braccio.
fn pad(p: Vec3, s: f32) -> Shape {
    let q = vec3(p.x * s, p.y, p.z);
    let c = vec3(0.035, -0.010, 0.0);
    let e = vec3(q.x - c.x, q.y - c.y, q.z.abs());
    let form = facets(
        e,
        &[
            (vec3(0.93, 0.36, 0.0), 0.196),
            (vec3(0.72, 0.30, 0.62), 0.203),
            (vec3(0.40, 0.92, 0.0), 0.205),
            (vec3(0.30, 0.72, 0.62), 0.211),
            (vec3(1.0, -0.22, 0.0), 0.196),
            (vec3(0.70, -0.20, 0.68), 0.206),
            (vec3(0.0, 0.10, 1.0), 0.196),
            (vec3(-0.35, 1.0, 0.0), 0.215),
        ],
    );
    let inner = -0.110 - q.x;
    let base = if s > 0.0 { mat::ARMOR } else { mat::SUIT };
    let mut o = NONE;
    // dal basso: due lame scure che spuntano, poi la grande calotta
    for (k, (low, thin)) in [(-0.205f32, 0.030), (-0.150, 0.015)].into_iter().enumerate() {
        let brim = low + 0.30 * (q.x - 0.10) - p.y;
        o = add(o, if k == 0 { mat::CAST } else { mat::STEEL }, cut(cut(shell(form, -0.020 - thin, -thin), brim), inner));
        o = add(o, mat::BRASS, cut(cut(shell(form, -0.022 - thin, 0.005 - thin), (brim + 0.007).abs() - 0.007), inner));
    }
    let brim = -0.085 + 0.30 * (q.x - 0.10) - p.y;
    let dome = cut(cut(shell(form, -0.026, 0.0), brim), inner);
    o = add(o, base, dome);
    o = add(o, mat::BRASS, cut(cut(shell(form, -0.028, 0.010), (brim + 0.014).abs() - 0.014), inner));
    o = add(o, mat::BRASS, cut(cut(shell(form, -0.028, 0.008), (inner + 0.010).abs() - 0.010), brim));
    // la cresta: una lama dritta verso il collo
    let r = vec2(q.y - 0.130, q.z).length() - 0.150;
    let blade = cut(cut((q.x + 0.078 + 0.12 * (q.y - 0.2)).abs() - 0.010, r), 0.170 - q.y);
    o = add(o, mat::CAST, blade);
    o = add(o, mat::BRASS, cut(cut((q.x + 0.078 + 0.12 * (q.y - 0.2)).abs() - 0.016, (r + 0.006).abs() - 0.008), 0.170 - q.y));
    if s > 0.0 {
        // spalla destra, quella che chi gioca ha sempre davanti: l'occhio
        let gaze = vec3(0.80, 0.12, 0.58).normalize();
        o = eye(o, q, c + gaze * 0.200, gaze, 0.088);
    } else {
        // sinistra: arancio, con la targa di smalto del reparto, il settimo
        // sul fianco: x lungo il corpo, y in su
        let (u, v) = (q.z, (q.y - c.y - 0.015) * 1.05);
        let plate = |w: f32, h: f32| cut(cut(u.abs() - w, v.abs() - h), 0.05 - q.x);
        o = add(o, mat::BRASS, cut(shell(form, -0.01, 0.012), plate(0.092, 0.066)));
        o = add(o, mat::ARMOR, cut(shell(form, -0.01, 0.017), plate(0.082, 0.056)));
        let m = ((u + 0.040).abs() - 0.030 * ((v + 0.040) / 0.080).clamp(0.0, 1.0)).abs() - 0.0095;
        let num = m.min((u - 0.020).abs() - 0.0095).min((u - 0.052).abs() - 0.0095);
        o = add(o, mat::DARK, cut(shell(form, -0.01, 0.021), num.max(v.abs() - 0.040).max(0.05 - q.x)));
    }
    o
}

/// La gomitiera: una coppa a spigoli con l'aletta in fuori. Gira la metà del gomito.
fn elbow(p: Vec3, s: f32) -> Shape {
    let q = vec3(p.x * s, p.y, p.z);
    let cup = facets(
        vec3(q.x.abs(), q.y.abs(), q.z),
        &[(vec3(0.0, 0.62, 1.0), 0.088), (vec3(0.75, 0.0, 1.0), 0.096), (vec3(1.0, 0.0, 0.0), 0.092), (vec3(0.45, 0.9, 0.3), 0.092)],
    );
    let mut o = add(NONE, mat::ARMOR, cut(shell(cup, -0.022, 0.0), 0.004 - q.z));
    o = add(o, mat::BRASS, cut(shell(cup, -0.024, 0.006), (q.z - 0.012).abs() - 0.009));
    o = add(o, mat::STEEL, disc(q, vec3(0.092, 0.0, 0.0), Vec3::X, 0.052, 0.010, 0.004));
    add(o, mat::BRASS, disc(q, vec3(0.098, 0.0, 0.0), Vec3::X, 0.020, 0.014, 0.004))
}

fn fore(p: Vec3, s: f32) -> Shape {
    let a = p.z.atan2(p.x);
    let q = vec3(p.x * s, p.y, p.z);
    let sl = cap(p, Vec3::ZERO, vec3(0.0, -0.12, 0.0), 0.076, 0.076);
    let mut o = add(NONE, mat::DARK, sl - mail(p, a));
    // guantone da bonifica: una manica di cuoio spesso
    let arm = cap(p, vec3(0.0, -0.085, 0.0), vec3(0.0, -0.293, 0.0), 0.098, 0.070);
    let arm = both(both(arm, p.y + 0.066), -0.290 - p.y) - 0.004 * (p.y * 46.0 + (a * 2.0).sin()).sin();
    o = add(o, mat::HIDE, arm);
    o = add(o, mat::LEATHER, both(shell(arm, -0.03, 0.011), (p.y + 0.084).abs() - 0.018));
    o = add(o, mat::LEATHER, both(shell(arm, -0.02, 0.012), (p.y + 0.278).abs() - 0.012));
    // sopra, il bracciale: due gusci a otto facce, quello di fuori con la chiglia e il polsino svasato
    let form = octagon(p.x, p.z) - 0.104 - 0.17 * (p.y + 0.10) * ((p.y + 0.235) * 40.0).clamp(0.0, 1.0) + 0.022
        - 0.42 * (-p.y - 0.235).max(0.0);
    let long = cut(p.y + 0.108, -0.268 - p.y);
    let open = cut(long, 0.030 - q.x.max(q.z));
    o = add(o, mat::CAST, cut(shell(form, -0.012, 0.012), open));
    let plate = cut(cut(long + 0.012, 0.016 - q.x), q.z.abs() - 0.056);
    o = add(o, mat::ARMOR, cut(shell(form + 0.16 * q.z.abs() - 0.012, -0.01, 0.014), plate));
    add(o, mat::BRASS, cut(shell(form, -0.012, 0.018), cut((p.y + 0.262).abs() - 0.008, 0.030 - q.x.max(q.z))))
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

/// La mano aperta: le dita appena piegate e larghe, il pollice in fuori. Stesso guanto di `hand`.
fn palm(p: Vec3, s: f32) -> Shape {
    const BIG: f32 = 1.20;
    let q = vec3(p.x * s, p.y, p.z) / BIG;
    let flat = blend(
        cap(q, vec3(0.0, 0.010, 0.0), vec3(0.010, -0.030, 0.0), 0.046, 0.042),
        bx(q, vec3(0.022, -0.062, 0.004), vec3(0.021, 0.042, 0.050), 0.018),
        0.02,
    );
    let mut o = add(NONE, mat::LEATHER, flat);
    for k in 0..4 {
        let z = -0.039 + 0.028 * k as f32;
        let long = [-0.004, 0.010, 0.006, -0.012][k];
        let (a, b) = (vec3(0.024, -0.092, z), vec3(0.020, -0.146 - long, 0.004 + z * 1.18));
        let c = vec3(-0.004, -0.192 - long * 1.6, 0.007 + z * 1.36);
        o = add(o, mat::LEATHER, cap(q, a, b, 0.0168, 0.0158).min(cap(q, b, c, 0.0156, 0.0132)));
        // le stesse lamine del pugno, ora distese
        let (m, n) = (a.lerp(b, 0.55), b.lerp(c, 0.50));
        o = add(o, mat::STEEL, bx(q, m + Vec3::X * 0.013, vec3(0.007, 0.018, 0.0115), 0.004));
        o = add(o, mat::STEEL, bx(q, n + Vec3::X * 0.011, vec3(0.007, 0.015, 0.0105), 0.004));
    }
    o = add(
        o,
        mat::ARMOR,
        bx(q, vec3(0.041, -0.055, 0.003), vec3(0.011, 0.034, 0.050), 0.008) + groove(q.y + 0.040, 0.004, 0.005),
    );
    for k in 0..4 {
        o = add(o, mat::STEEL, q.distance(vec3(0.044, -0.090, -0.039 + 0.028 * k as f32)) - 0.0115);
    }
    let joint = vec3(-0.006, -0.066, -0.080);
    let thumb = cap(q, vec3(0.010, -0.030, -0.036), joint, 0.020, 0.0170);
    let o = add(o, mat::LEATHER, thumb.min(cap(q, joint, vec3(-0.014, -0.112, -0.098), 0.0165, 0.0140)));
    (o.0, o.1 * BIG)
}

fn thigh(p: Vec3, s: f32) -> Shape {
    let q = vec3(p.x * s, p.y, p.z);
    let a = p.z.atan2(p.x);
    let leg = blend(
        cap(p, Vec3::ZERO, vec3(0.0, -LEG.0, 0.0), 0.128, 0.080),
        ell(p, vec3(0.0, -0.17, 0.010), vec3(0.132, 0.23, 0.138)),
        0.03,
    );
    let mut o = add(NONE, mat::DARK, leg - mail(p, a));
    // cosciale: due lastre a otto facce che si stringono verso il ginocchio, con la chiglia davanti
    let form = octagon(p.x, p.z + 0.004) - 0.142 - 0.155 * (p.y + 0.10);
    let gap = -0.050 - q.x.max(p.z.abs() * 0.95 - 0.105);
    let top = p.y + 0.075 - 0.45 * q.x;
    let edge = cut(cut(top, -0.375 - p.y), gap);
    o = add(o, mat::CAST, cut(shell(form, -0.016, 0.0), edge));
    let keel = form + 0.14 * p.x.abs() - 0.010;
    let face = cut(cut(edge + 0.022, p.z + 0.030), p.x.abs() - 0.085);
    o = add(o, mat::ARMOR, cut(shell(keel, -0.02, 0.014), cut(face, -0.250 - p.y)));
    o = add(o, mat::ARMOR, cut(shell(keel, -0.02, 0.009), cut(face, p.y + 0.262)));
    o = add(o, mat::STEEL, cut(shell(form, -0.018, 0.007), (edge + 0.007).abs() - 0.007));
    // a sinistra un'ampolla d'acqua santa, legata alla coscia
    if s < 0.0 {
        let c = vec3(0.172, -0.205, 0.020);
        o = add(o, mat::LEATHER, cut(cut(shell(form, -0.01, 0.010), (p.y + 0.205).abs() - 0.017), edge - 0.05));
        o = add(o, mat::GLASS, cap(q, c + Vec3::Y * 0.040, c - Vec3::Y * 0.050, 0.034, 0.034));
        o = add(o, mat::BRASS, disc(q, c + Vec3::Y * 0.066, Vec3::Y, 0.039, 0.016, 0.004));
        o = add(o, mat::BRASS, disc(q, c - Vec3::Y * 0.076, Vec3::Y, 0.039, 0.014, 0.004));
        o = add(o, mat::BRASS, disc(q, c, Vec3::Y, 0.040, 0.011, 0.004));
    }
    o
}

/// La ginocchiera: una prua d'acciaio col bordo d'ottone, e l'aletta che ripara il fianco. Gira la metà del ginocchio.
fn knee(p: Vec3, s: f32) -> Shape {
    let q = vec3(p.x * s, p.y, p.z);
    let e = vec3(p.x.abs(), p.y, p.z);
    let form = facets(
        e,
        &[
            (vec3(0.62, 0.0, -1.0), 0.100),
            (vec3(0.30, 0.75, -0.80), 0.108),
            (vec3(0.30, -0.75, -0.80), 0.108),
            (vec3(1.0, 0.0, 0.0), 0.106),
            (vec3(0.5, 1.0, 0.0), 0.112),
            (vec3(0.5, -1.0, 0.0), 0.112),
        ],
    );
    let mut o = add(NONE, mat::ARMOR, cut(shell(form, -0.026, 0.0), p.z + 0.004));
    o = add(o, mat::BRASS, cut(shell(form, -0.028, 0.008), (p.z + 0.012).abs() - 0.010));
    o = add(o, mat::BRASS, cut(shell(form, -0.02, 0.007), cut(p.x.abs() - 0.008, p.z + 0.02)));
    // l'aletta: un ventaglio di tre punte
    let w = vec2(p.y, p.z + 0.005);
    let fan = w.length() - 0.074 - 0.012 * (w.y.atan2(w.x) * 6.0).cos();
    o = add(o, mat::STEEL, cut((q.x - 0.108).abs() - 0.008, fan));
    add(o, mat::BRASS, disc(q, vec3(0.112, 0.0, -0.005), Vec3::X, 0.022, 0.014, 0.004))
}

fn shin(p: Vec3) -> Shape {
    let a = p.z.atan2(p.x);
    let leg = cap(p, Vec3::ZERO, vec3(0.0, -LEG.1, 0.0), 0.080, 0.066);
    let mut o = add(NONE, mat::DARK, leg - mail(p, a));
    // schiniere: un guscio a otto facce col polpaccio, stretto alla caviglia, svasato sopra il piede
    let v = -p.y;
    let calf = 0.030 * (1.0 - ((v - 0.165) / 0.13).powi(2)).max(0.0);
    let r = 0.098 + calf - 0.055 * ((v - 0.13) / 0.24).clamp(0.0, 1.0) + 0.30 * (v - 0.365).max(0.0);
    let form = octagon(p.x, p.z - 0.55 * calf - 0.004) - r;
    let long = cut(p.y + 0.075, -0.418 - p.y);
    let dirty = caked(p, -0.250);
    o = add(o, if dirty { mat::GRIME } else { mat::HIDE }, cut(shell(form, -0.03, 0.0), long));
    // davanti la lastra con la prua, e tre cinghie dietro
    let keel = form + 0.22 * p.x.abs() - 0.018;
    let face = cut(cut(p.y + 0.090, -0.405 - p.y), p.z + 0.020 - 0.10 * (p.y + 0.09).abs());
    o = add(o, if caked(p, -0.290) { mat::GRIME } else { mat::ARMOR }, cut(shell(keel, -0.03, 0.010), face));
    o = add(o, mat::BRASS, cut(shell(keel, -0.03, 0.016), (face + 0.007).abs() - 0.0075));
    for y in [-0.135, -0.235, -0.325] {
        o = add(o, mat::LEATHER, cut(cut(shell(form, -0.01, 0.008), (p.y - y).abs() - 0.013), -p.z - 0.03));
    }
    // il risvolto di cuoio sotto il ginocchio
    add(o, mat::LEATHER, both(shell(form, -0.04, 0.012), (p.y + 0.082).abs() - 0.016))
}

/// Il piede, con l'origine nella caviglia, fino a dove si piega: tallone, collo a lame, suola a carrarmato.
fn foot(p: Vec3) -> Shape {
    let half = 0.074 + 0.10 * (-p.z).clamp(0.0, 0.12);
    // il dorso scende dalla caviglia verso le dita
    let top = (p.y - 0.030 + 0.52 * (-p.z - 0.035).max(0.0) + 0.55 * (p.z - 0.040).max(0.0)) * 0.88;
    let last = cut(cut(cut(p.x.abs() - half + 0.32 * (p.y + 0.06).max(0.0), top), -0.092 - p.y), cut(p.z - 0.098, -BALL - p.z));
    let dirty = caked(p, -0.045);
    let mut o = add(NONE, if dirty { mat::GRIME } else { mat::HIDE }, last);
    o = add(o, mat::DARK, cut(p.length() - 0.078, -0.09 - p.y));
    // tre lame sul collo del piede, una sull'altra
    for k in 0..3 {
        let z = -0.036 - 0.032 * k as f32;
        let lame = cut(shell(last.max(top), -0.02, 0.013 - 0.10 * (p.z - z)), cut((p.z - z).abs() - 0.020, -0.074 - p.y));
        o = add(o, if k == 1 { mat::CAST } else { mat::STEEL }, lame);
    }
    // tallone di ferro
    o = add(o, mat::STEEL, cut(cut(shell(last, -0.02, 0.012), 0.052 - p.z), (p.y + 0.058).abs() - 0.032));
    let tread = 0.010 * ((p.z * 80.0).sin() > 0.1) as i32 as f32;
    let sole = cut(cut(p.x.abs() - half - 0.010, (p.y + 0.096).abs() - 0.014), cut(p.z - 0.108, -BALL - p.z));
    add(o, mat::DARK, cut(sole, tread - 0.110 - p.y))
}
/// La punta, che resta a terra quando il tallone si stacca. L'origine è dove il piede si piega, all'altezza della caviglia.
fn toe(p: Vec3) -> Shape {
    let half = 0.086 - 1.4 * (-p.z - 0.030).max(0.0).powi(2) * 6.0;
    let top = (p.y + 0.020 + 0.42 * (-p.z)) * 0.92;
    let last = cut(cut(cut(p.x.abs() - half, top), -0.092 - p.y), cut(p.z - 0.004, -0.112 - p.z));
    // puntale consumato, col bordo
    let mut o = add(NONE, if caked(p, -0.062) { mat::GRIME } else { mat::STEEL }, last);
    o = add(o, mat::BRASS, cut(shell(last, -0.02, 0.006), (p.z + 0.014).abs() - 0.010));
    let tread = 0.010 * ((p.z * 80.0).sin() > 0.1) as i32 as f32;
    let sole = cut(cut(p.x.abs() - half - 0.010, (p.y + 0.096).abs() - 0.014), cut(p.z - 0.004, -0.122 - p.z));
    add(o, mat::DARK, cut(sole, tread - 0.110 - p.y))
}

/// Una lama dell'ala: rachide in mezzo, filo dritto, punta tagliata in diagonale, più spessa da un lato così ognuna fa
/// gradino sulla vicina.
fn feather(p: Vec3, at: Vec2, dir: Vec2, len: f32, w: f32, thick: f32) -> f32 {
    // nel campione realista le lame sono penne vere (vedi `real.rs`): qui resta il braccio che le regge
    if crate::sim::model::real() > 0 {
        return 9.0;
    }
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
        Body | Waist | Hips => GIRTH,
        Eye | Tail | Train => vec3(GIRTH.x, 1.0, 1.0),
        ArmL | ArmR | PadL | PadR | ElbowL | ElbowR | ForeL | ForeR | HandL | HandR | PalmL | PalmR | PointL => Vec3::splat(BRAWN),
        LegL | LegR | KneeL | KneeR | ShinL | ShinR | FootL | FootR | ToeL | ToeR => vec3(STOUT, 1.0, STOUT),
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
    if let Some(o) = (crate::sim::model::real() > 0).then(|| super::harness::slim(l, p)).flatten() {
        return o;
    }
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
        Tail => tail(p, false),
        Train => tail(p, true),
        Waist => waist(p),
        Hips => hips(p),
        TassetL => tasset(p, -1.0),
        TassetR => tasset(p, 1.0),
        PadL => pad(p, -1.0),
        PadR => pad(p, 1.0),
        ElbowL => elbow(p, -1.0),
        ElbowR => elbow(p, 1.0),
        KneeL => knee(p, -1.0),
        KneeR => knee(p, 1.0),
        ToeL | ToeR => toe(p),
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
        PalmL | PointL => palm(p, -1.0),
        PalmR => palm(p, 1.0),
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
        Body => (vec3(-0.40, -0.03, -0.35), vec3(0.40, 0.76, 0.40), 0.0130),
        Waist => (vec3(-0.30, -0.18, -0.26), vec3(0.30, 0.08, 0.26), 0.0120),
        Hips => (vec3(-0.42, -0.18, -0.34), vec3(0.42, 0.14, 0.34), 0.0120),
        TassetL | TassetR => (vec3(-0.13, -0.42, -0.09), vec3(0.13, 0.06, 0.06), 0.0105),
        PadL | PadR => side(vec3(-0.16, -0.26, -0.26), vec3(0.32, 0.34, 0.26), 0.0120, l == PadL),
        ElbowL | ElbowR => side(vec3(-0.12, -0.13, -0.08), vec3(0.14, 0.13, 0.13), 0.0095, l == ElbowL),
        KneeL | KneeR => side(vec3(-0.14, -0.15, -0.15), vec3(0.15, 0.15, 0.11), 0.0100, l == KneeL),
        Head => (vec3(-0.145, -0.145, -0.145), vec3(0.145, 0.145, 0.158), 0.0085),
        Eye => (vec3(-0.08, -0.08, -0.08), vec3(0.08, 0.08, 0.08), 0.008),
        Halo => (vec3(-0.218, -0.033, -0.218), vec3(0.218, 0.033, 0.218), 0.0080),
        Wheel => (vec3(-0.264, -0.046, -0.264), vec3(0.264, 0.046, 0.264), 0.0115),
        Rim => (vec3(-0.323, -0.053, -0.323), vec3(0.323, 0.053, 0.323), 0.0118),
        Flame => (vec3(-0.23, -0.08, -0.23), vec3(0.23, 0.41, 0.23), 0.018),
        Tail => (vec3(-0.25, -0.40, -0.10), vec3(0.25, 0.04, 0.10), 0.012),
        Train => (vec3(-0.28, -0.46, -0.11), vec3(0.28, 0.04, 0.12), 0.012),
        ApronL | ApronR | FlapL | FlapR => {
            side(vec3(-0.08, -0.56, -0.05), vec3(0.13, 0.04, 0.10), 0.0125, matches!(l, ApronL | FlapL))
        }
        Censer => (vec3(-0.10, -0.38, -0.10), vec3(0.10, 0.04, 0.10), 0.0095),
        ArmL | ArmR => (vec3(-0.15, -0.44, -0.15), vec3(0.15, 0.13, 0.15), 0.0125),
        ForeL | ForeR => (vec3(-0.15, -0.32, -0.15), vec3(0.15, 0.11, 0.18), 0.011),
        PalmL => (vec3(-0.12, -0.31, -0.17), vec3(0.10, 0.09, 0.13), 0.009),
        PalmR => (vec3(-0.10, -0.31, -0.17), vec3(0.12, 0.09, 0.13), 0.009),
        PointL => (vec3(-0.12, -0.31, -0.17), vec3(0.12, 0.09, 0.13), 0.009),
        HandL | HandR => (vec3(-0.10, -0.21, -0.11), vec3(0.10, 0.09, 0.10), 0.009),
        LegL | LegR => side(vec3(-0.18, -0.57, -0.19), vec3(0.24, 0.16, 0.18), 0.0140, l == LegL),
        ShinL | ShinR => (vec3(-0.16, -0.52, -0.17), vec3(0.16, 0.11, 0.19), 0.0128),
        FootL | FootR => (vec3(-0.13, -0.14, -0.16), vec3(0.13, 0.11, 0.14), 0.0100),
        ToeL | ToeR => (vec3(-0.12, -0.14, -0.15), vec3(0.12, 0.05, 0.04), 0.0090),
        WingL | WingR => side(vec3(-0.12, -0.54, -0.07), vec3(0.42, 0.24, 0.11), 0.013, l == WingL),
        TipL | TipR => side(vec3(-0.08, -0.72, -0.12), vec3(1.18, 0.11, 0.03), 0.0155, l == TipL),
        CrestL | CrestR => side(vec3(-0.14, -0.10, -0.06), vec3(0.42, 0.58, 0.06), 0.012, l == CrestL),
        HemL | HemR => side(vec3(-0.14, -0.10, -0.06), vec3(0.42, 0.74, 0.06), 0.013, l == HemL),
    };
    let k = girth(l);
    let fine = if crate::sim::model::real() > 0 { super::harness::finer(l) } else { 1.0 };
    // le lamiere nuove sporgono qualche millimetro in più
    let more = Vec3::splat(if fine != 1.0 { 0.016 } else { 0.0 });
    let (lo, hi) = (lo - more, hi + more);
    (lo * k, hi * k, v * fine * k.max_element().sqrt())
}
/// Di quanto si può spostare la superficie alleggerendola, in metri.
pub const SLACK: f32 = 0.0024;
/// Modello di un pezzo.
pub fn limb(l: Limb) -> Grid {
    let (lo, hi, v) = bounds(l);
    Grid::sculpt(lo, hi, v, |p| shape(l, p))
}
/// La forma grossa di un pezzo, a cubetti larghi: triangoli e materiale. Serve solo ai provini.
#[cfg(test)]
pub fn rough(l: Limb) -> Vec<(Vec3, Vec3, Vec3, u8)> {
    let (lo, hi, v) = bounds(l);
    coarse(lo, hi, v * 3.4, |p| shape(l, p))
}
#[cfg(test)]
pub fn coarse(lo: Vec3, hi: Vec3, v: f32, shape: impl Fn(Vec3) -> Shape + Sync) -> Vec<(Vec3, Vec3, Vec3, u8)> {
    let g = Grid::sculpt(lo, hi, v, &shape);
    let Some(m) = super::mesh::build(&g, false) else { return vec![] };
    let bevy::mesh::VertexAttributeValues::Float32x3(p) = m.attribute(Mesh::ATTRIBUTE_POSITION).unwrap() else { return vec![] };
    let at: Vec<usize> = m.indices().unwrap().iter().collect();
    at.chunks(3)
        .map(|t| {
            let [a, b, c] = [0, 1, 2].map(|k| Vec3::from(p[t[k]]));
            let n = (b - a).cross(c - a).normalize_or_zero();
            // il materiale appena sotto la faccia
            let k = [0.004, 0.012, 0.02].map(|d| shape((a + b + c) / 3.0 - n * d).0).into_iter().find(|m| *m != 0);
            (a, b, c, k.unwrap_or(0))
        })
        .collect()
}
/// Il pezzo pronto da disegnare: spigoli vivi dov'è lamiera, e metà dei triangoli.
pub fn made(l: Limb) -> Option<Mesh> {
    if let Some(m) = (crate::sim::model::real() > 0).then(|| super::harness::rings(l)).flatten() {
        return Some(m);
    }
    let g = limb(l);
    let soft = matches!(l, Flame | Tail | Train | ApronL | ApronR | FlapL | FlapR);
    let f = |p: Vec3| shape(l, p).1;
    let real = crate::sim::model::real() > 0;
    let slack = if real { SLACK * 1.38 } else { SLACK };
    let mut m = super::lighten::lighten(if soft { super::mesh::build(&g, false)? } else { super::mesh::forged(&g, &f)? }, slack);
    if let Some(extra) = real.then(|| super::harness::fittings(l, &f)).flatten() {
        m.merge(&extra).ok()?;
    }
    Some(m)
}

#[test]
fn ogni_pezzo_e_intero_e_ci_sta() {
    let mut bad = 0;
    for (l, _) in super::angel::LIMBS {
        let g = limb(l);
        let parts = g.components();
        assert!(parts[0].len() * 100 > g.count * 97, "{l:?}: {} pezzi", parts.len());
        // niente tagliato dal bordo della scatola
        let mut out = 0.0f32;
        let (lo, hi, v) = bounds(l);
        for k in 0..60 {
            for j in 0..60 {
                let t = vec3(k as f32, j as f32, 0.0) / 59.0;
                for a in 0..3 {
                    let w = [t, t.zxy(), t.yzx()][a];
                    for side in [Vec3::ZERO, Vec3::AXES[(a + 2) % 3]] {
                        let p = lo + (hi - lo) * (w + side);
                        let d = shape(l, p).1 + v * 0.5;
                        if d < out {
                            println!("{l:?} esce dalla scatola in {p}: {d}");
                            out = d;
                        }
                    }
                }
            }
        }
        bad += (out < 0.0) as usize;
    }
    assert_eq!(bad, 0);
}

#[test]
fn peso_del_modello() {
    let t = std::time::Instant::now();
    let (mut before, mut sum, mut verts) = (0, 0, 0);
    for (l, _) in super::angel::LIMBS {
        let a = super::mesh::build(&limb(l), false).unwrap().indices().unwrap().len() / 3;
        let m = made(l).unwrap();
        let b = m.indices().unwrap().len() / 3;
        println!("{l:?} {a} -> {b}");
        if l == Limb::PalmR {
            // sta al posto del pugno destro, mai insieme
            continue;
        }
        before += a;
        sum += b;
        verts += m.count_vertices();
    }
    println!("in tutto {before} -> {sum} triangoli, {verts} vertici, {:?}", t.elapsed());
    assert!(sum < 500_000, "{sum} triangoli");
}

/// Quanti triangoli restano fondendo ciò che cade nella stessa casella.
#[test]
#[ignore]
fn misura_peso_a_tolleranze() {
    let raw: Vec<Mesh> = super::angel::LIMBS.iter().filter_map(|(l, _)| made(*l)).collect();
    for cell in [0.0, 0.006, 0.009, 0.012, 0.018, 0.026, 0.05] {
        let n = |m: &Mesh| m.indices().unwrap().len() / 3;
        let all: Vec<usize> = raw.iter().map(|m| (cell > 0.0).then(|| super::thin::coarse(m, cell, true)).flatten().map_or(n(m), |m| n(&m))).collect();
        println!("PESO {:.0} mm: {} triangoli {:?}", cell * 1e3, all.iter().sum::<usize>(), if cell == 0.0 { all } else { vec![] });
    }
}
