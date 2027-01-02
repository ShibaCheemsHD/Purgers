// Le superfici dell'interfaccia. Sono pezzi dell'attrezzatura dell'angelo, scolpiti in `forge.rs` e cotti nel foglio
// `assets/ferri.png`; qui si tagliano a misura e ci si accende il fuoco. Smalto = si legge, stola arancio = adesso,
// cuoio = fondo, ottone e fuoco = ciò che si consuma.
import bevy_render::{view::View, globals::Globals};
import bevy_ui_render::ui_vertex_output::UiVertexOutput;

struct Panel {
    // smalto; w opacità
    base: vec4<f32>,
    // colore di quando è acceso; w quanto è acceso
    glow: vec4<f32>,
    // x forma, y e z valori, w seme
    dial: vec4<f32>,
    // altri quattro numeri, diversi per forma
    more: vec4<f32>,
}
@group(0) @binding(0) var<uniform> view: View;
@group(0) @binding(1) var<uniform> globals: Globals;
@group(1) @binding(0) var<uniform> panel: Panel;
@group(1) @binding(1) var ferri: texture_2d<f32>;
@group(1) @binding(2) var smp: sampler;
@group(1) @binding(3) var segni: texture_2d<f32>;

// dove sta ogni pezzo nel foglio: angolo e misura in pixel, due per ogni unità di schermo (li stampa `tools/ferri.py`)
const SHEET: vec2<f32> = vec2<f32>(2048.0, 1468.0);
const CUOIO: vec4<f32> = vec4<f32>(0.0, 0.0, 824.0, 744.0);
const CINGHIA: vec4<f32> = vec4<f32>(622.0, 748.0, 664.0, 184.0);
const TARGA: vec4<f32> = vec4<f32>(828.0, 0.0, 664.0, 464.0);
const CARTELLINO: vec4<f32> = vec4<f32>(0.0, 748.0, 302.0, 344.0);
const FASCIA: vec4<f32> = vec4<f32>(0.0, 1096.0, 904.0, 172.0);
const SEDE: vec4<f32> = vec4<f32>(394.0, 748.0, 224.0, 224.0);
// la prima delle quattro penne in fila, che le mette lì `tools/penne.py`
const PENNA: vec4<f32> = vec4<f32>(832.0, 468.0, 56.0, 160.0);
const STECCA: vec4<f32> = vec4<f32>(0.0, 1384.0, 1004.0, 84.0);
const ROTAIA: vec4<f32> = vec4<f32>(0.0, 1272.0, 1224.0, 108.0);

const INK: vec3<f32> = vec3<f32>(0.004, 0.005, 0.004);
const TAU: f32 = 6.2831853;

fn hash(p: vec2<f32>) -> f32 {
    let q = vec2<u32>(vec2<i32>(floor(p)) + vec2<i32>(100000));
    var h = (q.x * 374761393u) ^ (q.y * 668265263u);
    h = (h ^ (h >> 13u)) * 1274126177u;
    h = h ^ (h >> 16u);
    return f32(h & 65535u) / 65535.0;
}
fn soft(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = smoothstep(vec2<f32>(0.0), vec2<f32>(1.0), p - i);
    return mix(
        mix(hash(i), hash(i + vec2<f32>(1.0, 0.0)), f.x),
        mix(hash(i + vec2<f32>(0.0, 1.0)), hash(i + vec2<f32>(1.0, 1.0)), f.x), f.y);
}
fn on(d: f32) -> f32 {
    return clamp(0.5 - d, 0.0, 1.0);
}
fn slab(p: vec2<f32>, c: vec2<f32>, h: vec2<f32>, r: f32) -> f32 {
    let q = abs(p - c) - h + r;
    return length(max(q, vec2<f32>(0.0))) + min(max(q.x, q.y), 0.0) - r;
}
fn over(a: vec4<f32>, b: vec4<f32>) -> vec4<f32> {
    // b sopra a, colori non premoltiplicati
    let w = b.a + a.a * (1.0 - b.a);
    return vec4<f32>((b.rgb * b.a + a.rgb * a.a * (1.0 - b.a)) / max(w, 0.0001), w);
}

// ---- i pezzi del foglio
fn take(r: vec4<f32>, q: vec2<f32>) -> vec4<f32> {
    return textureSampleLevel(ferri, smp, (r.xy + clamp(q, vec2<f32>(0.5), r.zw - 0.5)) / SHEET, 0.0);
}
// Avanti e indietro tra `a` e `b`: il mezzo di un pezzo si ripete senza giunte.
fn pong(x: f32, a: f32, b: f32) -> f32 {
    if (x < a) { return x; }
    let w = b - a;
    let t = (x - a) % (2.0 * w);
    return a + select(t, 2.0 * w - t, t > w);
}
// Un pezzo tagliato a misura: gli orli `lo` e `hi` restano com'erano, il mezzo si ripete. `k` = pixel del foglio per
// pixel di schermo. Da un lato si conta dall'inizio, dall'altro dalla fine, e in mezzo i due si fondono.
fn slice(r: vec4<f32>, p: vec2<f32>, size: vec2<f32>, k: f32, lo: vec2<f32>, hi: vec2<f32>) -> vec4<f32> {
    let q = p * k;
    let s = size * k;
    let near = min(lo, s * 0.5);
    let far = min(hi, s * 0.5);
    let a = vec2<f32>(pong(q.x, lo.x, r.z - hi.x), pong(q.y, lo.y, r.w - hi.y));
    let b = r.zw - vec2<f32>(pong(s.x - q.x, hi.x, r.z - lo.x), pong(s.y - q.y, hi.y, r.w - lo.y));
    let mid = s * 0.5;
    let soft_ = min(vec2<f32>(60.0), max(mid - max(near, far), vec2<f32>(0.0))) + 0.5;
    let w = smoothstep(mid - soft_, mid + soft_, q);
    let top = mix(take(r, a), take(r, vec2<f32>(b.x, a.y)), w.x);
    let low = mix(take(r, vec2<f32>(a.x, b.y)), take(r, b), w.x);
    return mix(top, low, w.y);
}
fn tinted(c: vec4<f32>, t: vec3<f32>) -> vec4<f32> {
    return vec4<f32>(c.rgb * t, c.a);
}
// La stola: alta quanto il posto, la coda sempre intera. `v` = quanta se n'è srotolata.
fn sash(p: vec2<f32>, size: vec2<f32>, v: f32) -> vec4<f32> {
    let k = FASCIA.w / size.y;
    let long = size.x * v;
    if (p.x > long) { return vec4<f32>(0.0); }
    return slice(FASCIA, p, vec2<f32>(long, size.y), k, vec2<f32>(20.0, 60.0), vec2<f32>(130.0, 60.0));
}
// Smalto color osso, con le viti quando c'è posto.
fn enamel(p: vec2<f32>, size: vec2<f32>, u: f32) -> vec4<f32> {
    let k = 2.0 / u;
    let least = min(size.x, size.y) / u;
    if (least > 101.0) { return slice(TARGA, p, size, k, vec2<f32>(74.0), vec2<f32>(74.0)); }
    // sulle targhette il labbro si assottiglia con loro
    return slice(CARTELLINO, p, size, k * clamp(46.0 / least, 1.0, 1.7), vec2<f32>(34.0), vec2<f32>(34.0));
}
// Ciò che è scelto: una voce senza fondo diventa stola, un cartello diventa di smalto arancio.
fn chosen(p: vec2<f32>, size: vec2<f32>, u: f32, under: vec4<f32>, v: f32) -> vec4<f32> {
    if (v < 0.004) { return under; }
    if (panel.base.a < 0.01) {
        let s = sash(p, size, mix(0.35, 1.0, v));
        return over(vec4<f32>(under.rgb, under.a * (1.0 - v)), vec4<f32>(s.rgb, s.a * smoothstep(0.0, 0.3, v)));
    }
    let e = enamel(p, size, u);
    let warm = pow(vec3<f32>(1.55, 0.55, 0.10), vec3<f32>(v));
    return over(under, vec4<f32>(e.rgb * warm, e.a * smoothstep(0.0, 0.1, v)));
}

// ---- il fondo: cuoio, col bordo cucito quando è un foglio
fn hide(p: vec2<f32>, size: vec2<f32>, u: f32) -> vec4<f32> {
    let k = 2.0 / u;
    var c: vec4<f32>;
    if (min(size.x, size.y) > 190.0 * u) {
        c = tinted(slice(CUOIO, p, size, k, vec2<f32>(100.0, 60.0), vec2<f32>(100.0, 130.0)), vec3<f32>(0.40, 0.37, 0.36));
    } else {
        c = slice(CINGHIA, p, size, k, vec2<f32>(28.0), vec2<f32>(28.0));
        c.a *= smoothstep(0.0, 0.6, panel.base.a);
    }
    return chosen(p, size, u, c, panel.glow.w);
}
fn sign(p: vec2<f32>, size: vec2<f32>, u: f32) -> vec4<f32> {
    var c = enamel(p, size, u);
    c.a *= panel.base.a;
    return chosen(p, size, u, c, panel.glow.w);
}

// ---- la sede di un miracolo. dial.y quanto è carica, glow.w pronta o no, more.x un lampo quando torna
fn socket(p: vec2<f32>, size: vec2<f32>, u: f32) -> vec4<f32> {
    let out = take(SEDE, p / size * SEDE.zw);
    let q = p / size - 0.5;
    let l = length(q) / 0.375;
    let a = fract(atan2(q.x, -q.y) / TAU + 1.0);
    let edge = 0.03;
    let rim = smoothstep(0.55, 1.0, l);
    let ready = mix(vec3<f32>(0.22, 0.020, 0.002), vec3<f32>(1.0, 0.30, 0.03), rim * rim);
    let slow = vec3<f32>(0.26, 0.036, 0.006) * step(a, panel.dial.y) * step(panel.dial.y, 0.999);
    let col = mix(vec3<f32>(0.006, 0.005, 0.004) + slow, ready, panel.glow.w) + panel.more.x * vec3<f32>(1.0, 0.7, 0.3);
    return over(out, vec4<f32>(col, smoothstep(1.0, 1.0 - edge, l)));
}

// ---- la Grazia: more.x tubi in fila, dial.y quanti accesi, dial.z quanto costa il miracolo scelto
fn tubes(p: vec2<f32>, size: vec2<f32>, u: f32) -> vec4<f32> {
    let n = panel.more.x;
    let wide = size / u - vec2<f32>(8.0);
    let t = (p.x / u - 4.0) / wide.x * n;
    let k = clamp(floor(t), 0.0, n - 1.0);
    let full = panel.dial.y * n;
    var lit = step(k + 0.5, full);
    // ciò che si spenderebbe lampeggia
    lit *= 1.0 - 0.6 * step(full - panel.dial.z * n, k + 0.5) * step(0.001, panel.dial.z) * (0.5 + 0.5 * sin(globals.time * 9.0));
    return tube((t - k - 0.5) * wide.x / n, (p.y - size.y * 0.5) / u, wide.x / n, wide.y * 0.5, lit, u);
}

// ---- i tubi al neon dell'aureola: `x` lungo l'arco e `y` di traverso, in unità; `on_` acceso o no
fn tube(x: f32, y: f32, long: f32, wide: f32, lit: f32, u: f32) -> vec4<f32> {
    let gap = 1.6;
    let body = max(abs(x) - long * 0.5 + gap, abs(y) - wide);
    let ink = min(body - 1.6, max(abs(x - 1.0) - long * 0.5 + gap, abs(y - 1.6) - wide) - 1.8);
    var c = vec4<f32>(INK, on(ink * u));
    let core = smoothstep(wide * 0.75, wide * 0.35, abs(y));
    let hot = mix(panel.glow.rgb * vec3<f32>(1.0, 0.70, 0.36), vec3<f32>(1.0, 0.94, 0.78), core);
    let cold = mix(vec3<f32>(0.055, 0.066, 0.058), vec3<f32>(0.17, 0.20, 0.17), smoothstep(-wide, -wide * 0.4, y) * smoothstep(0.2, -wide * 0.4, y));
    c = over(c, vec4<f32>(mix(cold, hot, lit), on(body * u)));
    let glow = exp(-max(body, 0.0) / 6.0) * 0.32 * lit * step(0.0, body);
    return over(vec4<f32>(panel.glow.rgb * vec3<f32>(1.0, 0.55, 0.20), glow), c);
}
// ---- l'aureola aperta ad arco sopra i posti. more: x segmenti, y raggio, z mezza apertura, w quanto spazio resta sopra
fn arc(p: vec2<f32>, size: vec2<f32>, u: f32) -> vec4<f32> {
    let r = panel.more.y;
    let c = vec2<f32>(size.x * 0.5, (panel.more.w + r) * u);
    let q = (p - c) / u;
    let l = length(q);
    let n = panel.more.x;
    let t = (atan2(q.x, -q.y) / panel.more.z * 0.5 + 0.5) * n;
    let k = clamp(floor(t), 0.0, n - 1.0);
    let long = panel.more.z * 2.0 * r / n;
    let full = panel.dial.y * n;
    var lit = step(k + 0.5, full);
    // ciò che costa il miracolo che si sta scegliendo lampeggia
    lit *= 1.0 - 0.55 * step(full - panel.dial.z * n, k + 0.5) * step(0.001, panel.dial.z) * (0.5 + 0.5 * sin(globals.time * 9.0));
    return tube((t - k - 0.5) * long, r - l, long, 6.5, lit, u);
}

// ---- il corpo di chi gioca: quattro parti (more: gambe, braccia, torso, testa; a uno sono rotte) e a fianco le garze
// (dial.z quante, dial.w a che punto è quella che si sta avvolgendo). dial.y = la botta appena presa
fn limb(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>, ra: f32, rb: f32) -> f32 {
    let d = b - a;
    let t = clamp(dot(p - a, d) / dot(d, d), 0.0, 1.0);
    return length(p - a - d * t) - mix(ra, rb, t);
}
fn flesh(k: f32, p: vec2<f32>) -> vec3<f32> {
    let pulse = 0.72 + 0.28 * sin(globals.time * 7.0);
    let sore = mix(panel.base.rgb, vec3<f32>(1.0, 0.42, 0.05), smoothstep(0.10, 0.65, k));
    if k < 0.995 {
        // la ferita sale dal basso a tratteggio, come in una xilografia
        let line = abs(fract((p.x + p.y) / 5.0) - 0.5) * 2.0;
        return mix(sore, sore * 0.25, step(line, k * 0.75) * step(0.12, k));
    }
    // rotta: brace con le crepe nere
    let crack = abs(p.x + 5.0 * sin(p.y * 0.42) + 3.0 * sin(p.y * 1.1) - 44.0);
    return vec3<f32>(1.0, 0.075, 0.03) * pulse * step(1.3, crack);
}
fn quills(q: vec2<f32>, u: f32) -> vec4<f32> {
    let p = q / u;
    let m = vec2<f32>(44.0 + abs(p.x - 44.0), p.y);
    // elmo, busto largo in alto, spallacci e braccia, falde e stivali: un'armatura, non un omino
    let head = max(slab(m, vec2<f32>(44.0, 14.0), vec2<f32>(7.5, 9.0), 6.0), -slab(m, vec2<f32>(44.0, 13.5), vec2<f32>(5.0, 1.2), 0.5));
    let torso = max(slab(m, vec2<f32>(44.0, 38.0), vec2<f32>(15.0, 13.0), 4.0), (m.x - 44.0) * 0.93 + (m.y - 25.0) * 0.36 - 15.0);
    let arms = min(limb(m, vec2<f32>(64.0, 30.0), vec2<f32>(65.0, 32.0), 6.5, 6.0), limb(m, vec2<f32>(66.0, 40.0), vec2<f32>(69.0, 58.0), 4.4, 4.8));
    let legs = min(limb(m, vec2<f32>(51.0, 56.0), vec2<f32>(53.0, 82.0), 6.2, 4.6), slab(m, vec2<f32>(54.5, 87.0), vec2<f32>(6.5, 3.5), 2.0));
    var o = vec4<f32>(0.0);
    // l'aureola e le ali chiuse dietro le spalle dicono che è lui; non si feriscono
    let ring = abs(length(p - vec2<f32>(44.0, 16.8)) - 12.4) - 1.5;
    var wing = 99.0;
    for (var k = 0; k < 3; k++) {
        let f = f32(k);
        wing = min(wing, limb(m, vec2<f32>(60.0, 22.0), vec2<f32>(83.0 - 3.0 * f, 28.0 + 17.0 * f), 3.4, 2.6));
    }
    o = over(o, vec4<f32>(INK, 0.88 * on((min(ring, wing) - 2.4) * u)));
    o = over(o, vec4<f32>(panel.glow.rgb, on(ring * u)));
    o = over(o, vec4<f32>(panel.base.rgb * 0.62, on(wing * u)));
    // inchiostro attorno
    let all = min(min(head, torso), min(arms, legs));
    o = over(o, vec4<f32>(INK, 0.88 * on((all - 2.8) * u)));
    o = over(o, vec4<f32>(flesh(panel.more.x, p), on(legs * u)));
    o = over(o, vec4<f32>(flesh(panel.more.y, p), on(arms * u)));
    o = over(o, vec4<f32>(flesh(panel.more.z, p), on(torso * u)));
    o = over(o, vec4<f32>(flesh(panel.more.w, p), on(head * u)));
    o = vec4<f32>(mix(o.rgb, vec3<f32>(1.0, 0.3, 0.12), panel.dial.y * 0.7), o.a);
    // cinque rotoli
    for (var k = 0; k < 5; k++) {
        let c = vec2<f32>(104.0 + 23.0 * f32(k), 78.0);
        let r = length(p - c);
        let have = f32(k) < panel.dial.z - 0.5;
        let wound = r - 8.5;
        o = over(o, vec4<f32>(INK, 0.80 * on((wound - 2.6) * u)));
        if have {
            let a = atan2(p.y - c.y, p.x - c.x) / TAU;
            let coil = abs(fract(r / 3.6 - a) - 0.5) * 2.0;
            o = over(o, vec4<f32>(mix(panel.base.rgb, INK, step(coil, 0.26)), on(wound * u)));
            // quello che si sta usando si srotola
            if f32(k) > panel.dial.z - 1.5 && panel.dial.w > 0.0 {
                let gone = step(fract(a + 0.25), panel.dial.w);
                o = over(o, vec4<f32>(panel.glow.rgb, gone * on(wound * u)));
            }
        }
    }
    return o;
}

// ---- due archi attorno al mirino, che si vedono quando cambiano: a sinistra la vita (dial.z, visibile more.y), a destra
// i colpi o la ricarica (dial.y, visibile more.x)
fn sight(p: vec2<f32>, size: vec2<f32>, u: f32) -> vec4<f32> {
    let q = (p - size * 0.5) / u;
    let r = size.x / u * 0.5 - 5.0;
    let right = q.x > 0.0;
    let half = radians(38.0);
    // da sotto in su
    let a = atan2(-q.y, abs(q.x));
    let body = max(abs(length(q) - r) - 2.4, (abs(a) - half) * r);
    let v = select(panel.dial.z, panel.dial.y, right);
    let c = select(panel.base.rgb, panel.glow.rgb, right);
    let full = on(((a + half) / (2.0 * half) - v) * 2.0 * half * r * u);
    let see = select(panel.more.y, panel.more.x, right);
    let ink = vec4<f32>(INK, on((body - 1.6) * u) * 0.75 * see);
    return over(ink, vec4<f32>(mix(vec3<f32>(0.03), c, full), on(body * u) * see * mix(0.6, 1.0, full)));
}


// ---- l'aureola della Grazia: gira in senso orario da in alto. dial.z = quanta ne serve per ciò che si sta scegliendo
fn halo(p: vec2<f32>, size: vec2<f32>, u: f32) -> vec4<f32> {
    let q = (p - size * 0.5) / u;
    let r = size.x * 0.5 / u - 16.0;
    let n = max(floor(r / 5.0), 12.0);
    let t = fract(atan2(q.x, -q.y) / TAU + 1.0) * n;
    let k = floor(t);
    let long = TAU * r / n;
    return tube((t - k - 0.5) * long, r - length(q), long, clamp(r * 0.045, 4.0, 8.0), step(k + 0.5, panel.dial.y * n), u);
}

// ---- una barra: dial.y quanto è piena, dial.z com'era un attimo fa, more.x tacche, more.y dove sta il segno da passare
fn bar(p: vec2<f32>, size: vec2<f32>, u: f32) -> vec4<f32> {
    let half = size * 0.5 - vec2<f32>(3.0, 3.0) * u;
    let c = size * 0.5 - vec2<f32>(0.8, 0.8) * u;
    let r = min(2.5 * u, half.y);
    let body = slab(p, c, half, r);
    var out = vec4<f32>(INK, on(min(body - 1.3 * u, slab(p, c + vec2<f32>(1.4, 1.8) * u, half, r) - 0.8 * u)) * 0.95);
    let x = (p.x - c.x + half.x) / (2.0 * half.x);
    var col = panel.base.rgb;
    col = mix(col, vec3<f32>(0.55, 0.10, 0.05), step(x, panel.dial.z));
    let fill = panel.glow.rgb * (1.12 - 0.35 * p.y / size.y) * (0.93 + 0.12 * soft(p / (3.0 * u) + panel.dial.w));
    col = mix(col, fill, on((x - panel.dial.y) * 2.0 * half.x));
    if panel.more.x > 0.5 {
        let k = abs(fract(x * panel.more.x + 0.5) - 0.5) / panel.more.x * 2.0 * half.x - 0.9 * u;
        col = mix(col, INK, on(k) * step(0.5 / panel.more.x, x) * step(x, 1.0 - 0.5 / panel.more.x));
    }
    if panel.more.y > 0.0 {
        col = mix(col, vec3<f32>(0.95, 0.91, 0.82), on(abs(x - panel.more.y) * 2.0 * half.x - 1.0 * u));
    }
    return over(out, vec4<f32>(col, on(body)));
}

// ---- i bordi dello schermo: ferita recente (dial.y), vita bassa (dial.z), da che parte è arrivato il colpo (more.xy)
fn edges(p: vec2<f32>, size: vec2<f32>, u: f32) -> vec4<f32> {
    let q = (p / size - 0.5) * 2.0;
    let far = pow(pow(abs(q.x), 3.2) + pow(abs(q.y), 3.2), 1.0 / 3.2);
    let lick = soft(vec2<f32>(p.x + p.y, p.y - p.x) / (60.0 * u) + vec2<f32>(0.0, globals.time * 0.9));
    let pulse = 0.72 + 0.28 * sin(globals.time * 5.0);
    let low = smoothstep(0.86, 1.26, far + 0.12 * (lick - 0.5)) * panel.dial.z * pulse;
    // il rosso viene dal lato del colpo, e ci arriva più dentro
    let lean = dot(q / max(length(q), 0.01), panel.more.xy);
    let hurt = smoothstep(0.86 - 0.42 * max(lean, 0.0), 1.30, far) * panel.dial.y * (0.65 + 0.35 * lean);
    // uno spicchio di anello attorno al mirino, dal lato giusto
    let c = p - size * 0.5;
    let l = length(c);
    let side = dot(c / max(l, 1.0), panel.more.xy);
    let wide = (6.0 + 9.0 * panel.more.w) * u * smoothstep(0.80, 1.0, side);
    let arc = on(abs(l - 112.0 * u) - wide) * step(0.80, side) * panel.more.z;
    let halo = on(abs(l - 112.0 * u) - wide - 2.0 * u) * step(0.79, side) * panel.more.z;
    let red = vec4<f32>(0.42, 0.012, 0.010, clamp(low * 0.80 + hurt * 0.95, 0.0, 0.88));
    return over(over(red, vec4<f32>(INK, halo * 0.7)), vec4<f32>(1.0, 0.22, 0.08, arc));
}

// ---- il nastro della bussola: dial.y dove si guarda in giri, dial.z quanti giri si vedono
fn compass(p: vec2<f32>, size: vec2<f32>, u: f32) -> vec4<f32> {
    let k = ROTAIA.w / size.y;
    let rail = slice(ROTAIA, p, size, k, vec2<f32>(60.0, 50.0), vec2<f32>(60.0, 50.0));
    let x = p.x / size.x - 0.5;
    let turn = panel.dial.y + x * panel.dial.z;
    let px = size.x / panel.dial.z;
    let small = abs(fract(turn * 24.0 + 0.5) - 0.5) / 24.0 * px;
    let big = abs(fract(turn * 8.0 + 0.5) - 0.5) / 8.0 * px;
    let y = p.y - size.y * 0.24;
    let tick = max(on(max(small - 1.1 * u, max(y - 7.0 * u, -y))), 0.0) * step(2.5 * u, big);
    let inside = step(20.0 * u, p.x) * step(p.x, size.x - 20.0 * u);
    // la tacca di dove si guarda
    let nib = on(abs(p.x - size.x * 0.5) + p.y - 10.0 * u);
    let ink = on(abs(p.x - size.x * 0.5 - 1.0 * u) + p.y - 14.0 * u);
    var out = over(rail, vec4<f32>(panel.glow.rgb * 0.6, tick * inside));
    out = over(out, vec4<f32>(INK, ink));
    return over(out, vec4<f32>(1.0, 0.42, 0.05, nib));
}

// ---- la figura di un miracolo: rosso = la sagoma, verde = la forza
fn figure(p: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    // sette per riga, tre righe: nella metà sopra quelle con le ombre a tratti, sotto quelle per le misure piccole
    let nth = i32(panel.dial.y + 0.5);
    let cell = vec2<f32>(f32(nth % 7), f32(nth / 7) + select(3.0, 0.0, size.x > 88.0));
    // l'immagine dice quanto dista il bordo, in caselle da 448 punti e fino a 8 (`SIDE` e `REACH` in tools/segni.py)
    let k = 16.0 * size.x / 448.0;
    var ink = vec2<f32>(0.0);
    for (var i = 0; i < 4; i++) {
        let o = vec2<f32>(f32(i % 2), f32(i / 2)) * 0.5 - 0.25;
        let q = clamp((p + o) / size, vec2<f32>(0.004), vec2<f32>(0.996));
        let far = (0.5 - textureSampleLevel(segni, smp, (cell + q) / vec2<f32>(7.0, 6.0), 0.0).rg) * k;
        ink += clamp(0.5 - far * 2.0, vec2<f32>(0.0), vec2<f32>(1.0)) * 0.25;
    }
    ink *= panel.base.a;
    return over(vec4<f32>(panel.base.rgb, ink.x), vec4<f32>(panel.glow.rgb, ink.y));
}

// la scala del segno a terra: dieci metri
fn measure(p: vec2<f32>, size: vec2<f32>, u: f32, m: f32) -> vec4<f32> {
    let k = p - vec2<f32>(size.x - 10.0 / m - 8.0 * u, size.y - 9.0 * u);
    let long = 10.0 / m;
    let bar = max(max(-k.x, k.x - long), min(abs(k.y), max(min(abs(k.x), abs(k.x - long)), abs(k.y) - 5.0 * u))) - 1.2 * u;
    return vec4<f32>(panel.glow.rgb, on(bar));
}
// ---- il segno a terra visto dall'alto, a inchiostro: dial.y che forma, dial.z e dial.w le sue misure in metri
fn footprint(p: vec2<f32>, size: vec2<f32>, u: f32) -> vec4<f32> {
    // sempre 48 metri di zona nel riquadro: si confrontano a occhio l'uno con l'altro
    let m = 48.0 / size.x;
    let q = (p - size * vec2<f32>(0.5, 0.46)) * m;
    let a = panel.dial.z;
    let b = panel.dial.w;
    let kind = panel.dial.y;
    let c = 0.819;
    let s = 0.574;
    // di sbieco: gli assi del segno
    let r = vec2<f32>(q.x * c - q.y * s, q.x * s + q.y * c);
    var d = 0.0;
    var lines = 0.0;
    if (kind < 0.5) {
        let bend = r.y - sin(r.x * 0.13) * 1.6;
        d = length(vec2<f32>(max(abs(r.x) - a * 0.5 + b * 0.5, 0.0), bend)) - b * 0.5;
        lines = bend / 1.3;
    } else if (kind < 1.5) {
        d = length(q) - a * 0.5 + 0.5 * sin(atan2(q.y, q.x) * 7.0);
        lines = length(q) / 2.1;
    } else if (kind < 2.5) {
        let x = r.x + a * 0.5;
        d = max(max(length(vec2<f32>(x, r.y)) - a, abs(r.y) - 0.8 - x / a * b * 0.5), -x);
        lines = length(vec2<f32>(x, r.y)) / 3.0;
    } else if (kind < 3.5) {
        d = max(abs(r.x) - a * 0.5, abs(r.y) - b * 0.5 * (1.0 - 0.55 * (r.x / a + 0.5)));
        lines = r.x / 1.6;
    } else if (kind < 4.5) {
        let w = vec2<f32>(max(abs(r.x), abs(r.y)), min(abs(r.x), abs(r.y)));
        d = max(w.x - a * 0.5, w.y - 0.5 - w.x * 0.09);
        lines = w.x / 2.4;
    } else {
        // gocce sparse, e l'orlo a tratti: qui il terreno resta com'era
        d = length(q) - a * 0.5;
        let cell = vec2<f32>(r.x / 2.6 + 0.5 * floor(fract(floor(r.y / 2.6) * 0.5) * 2.0), r.y / 2.6);
        let f = fract(cell) - 0.5;
        let drop = length(vec2<f32>(f.x, f.y * select(1.0, 0.62, f.y < 0.0))) - 0.17;
        var w = vec4<f32>(panel.base.rgb, 0.10 * on(d / m));
        w = over(w, vec4<f32>(panel.base.rgb, 0.75 * on(drop * 2.6 / m) * step(d, -0.8)));
        let dash = step(0.38, fract(atan2(q.y, q.x) / TAU * 30.0));
        return over(over(w, vec4<f32>(panel.base.rgb, dash * on((abs(d) - m * 1.3 * u) / m))), measure(p, size, u, m));
    }
    let edge = m * 1.3 * u;
    var o = vec4<f32>(panel.base.rgb, 0.16 * on(d / m));
    let stripe = abs(fract(lines) - 0.5) * 2.0;
    o = over(o, vec4<f32>(panel.base.rgb, 0.62 * on(d / m) * smoothstep(0.62, 0.78, stripe)));
    o = over(o, vec4<f32>(panel.base.rgb, on((abs(d) - edge) / m)));
    return over(o, measure(p, size, u, m));
}

@fragment
fn fragment(in: UiVertexOutput) -> @location(0) vec4<f32> {
    // un'unità è un pixel su una finestra alta 900
    let u = max(view.viewport.w / 900.0, 0.5);
    let size = in.size;
    let p = in.uv * size;
    let kind = i32(panel.dial.x + 0.5);
    var out = vec4<f32>(0.0);
    switch kind {
        case 0: { out = hide(p, size, u); }
        case 1: { out = quills(p, u); }
        case 2: { out = halo(p, size, u); }
        case 3: { out = tubes(p, size, u); }
        case 4: { out = bar(p, size, u); }
        case 5: { out = edges(p, size, u); }
        case 6: { out = compass(p, size, u); }
        case 7: { out = sign(p, size, u); }
        case 8: { out = socket(p, size, u); }
        case 9: { out = arc(p, size, u); }
        case 10: { out = sight(p, size, u); }
        case 11: { out = slice(STECCA, p, size, STECCA.w / size.y, vec2<f32>(90.0, 40.0), vec2<f32>(90.0, 40.0)); }
        case 12: { out = sash(p, size, panel.dial.y); }
        case 13: { out = figure(p, size); }
        default: { out = footprint(p, size, u); }
    }
    return out;
}
