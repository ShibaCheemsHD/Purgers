// Le superfici dell'interfaccia. Tutto è fatto come l'attrezzatura dell'angelo: ferro smaltato col contorno nero più
// grosso in basso a destra, e il fuoco dentro. Acceso = si può usare, spento = no.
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
// dal nero alla brace al bianco
fn heat(x: f32) -> vec3<f32> {
    let k = clamp(x, 0.0, 1.0);
    return vec3<f32>(smoothstep(0.0, 0.45, k), smoothstep(0.25, 0.95, k) * 0.86, smoothstep(0.62, 1.15, k) * 0.72);
}

// ---- la targa di ferro smaltato. more.x: 1 = si riempie dal basso, 2 = da sinistra, fino a dial.y
fn plate(p: vec2<f32>, size: vec2<f32>, u: f32) -> vec4<f32> {
    let seed = panel.dial.w;
    // tagliata a mano: i lati non sono mai del tutto dritti
    let slow = p / (70.0 * u) + seed * 7.3;
    let wave = (vec2<f32>(soft(slow), soft(slow + 31.0)) - 0.5) * 2.6 * u;
    let q = p + wave;
    let mid = size * 0.5;
    let half = mid - vec2<f32>(4.5, 4.5) * u;
    let c = mid - vec2<f32>(1.2, 1.2) * u;
    let body = slab(q, c, half, 5.0 * u);
    let ink = min(body - 1.5 * u, slab(q, c + vec2<f32>(2.2, 2.6) * u, half, 5.0 * u) - 1.2 * u);

    let lit = panel.glow.w;
    let deep = -body;
    // smalto: più chiaro in alto, con le sbeccature lungo il bordo da cui si vede il ferro
    let grain = soft(p / (2.6 * u) + seed * 19.0) * 0.6 + soft(p / (9.0 * u) + seed) * 0.4;
    let chip = smoothstep(0.0, 1.0, (0.40 * exp(-deep / (3.4 * u)) + grain - 0.93) * 14.0)
        // sulle targhette piccole mangerebbe la scritta, su quelle spente non c'è smalto da rovinare
        * smoothstep(30.0, 60.0, min(size.x, size.y) / u) * max(panel.base.a, panel.glow.w);
    var col = panel.base.rgb * (1.18 - 0.36 * p.y / size.y) * (0.94 + 0.12 * grain);
    var hot = lit;
    if panel.more.x > 0.5 {
        let up = select(p.x / size.x, 1.0 - p.y / size.y, panel.more.x < 1.5);
        let edge = panel.dial.y + (soft(vec2<f32>(p.x / (11.0 * u) + seed * 3.0, globals.time * 1.4)) - 0.5) * 0.05
            * step(0.001, panel.dial.y) * step(panel.dial.y, 0.999);
        hot = max(hot, panel.more.y * smoothstep(0.0, 0.012, edge - up));
    }
    let bright = panel.glow.rgb * (1.10 - 0.30 * p.y / size.y) * (0.95 + 0.10 * grain);
    col = mix(col, bright, hot);
    // filo di luce sul bordo in alto a sinistra
    let rim = on(abs(body + 2.4 * u) / u - 0.6) * smoothstep(0.75, 0.10, (p.x / size.x + p.y / size.y) * 0.5);
    col += rim * mix(vec3<f32>(0.10), vec3<f32>(0.30), hot);
    col = mix(col, vec3<f32>(0.030, 0.022, 0.018), chip * 0.85);
    let face = vec4<f32>(col, on(body) * mix(panel.base.a, 1.0, max(hot * 0.9, chip)));
    return over(vec4<f32>(INK, on(ink) * max(panel.base.a, lit) * step(0.001, panel.base.a + lit)), face);
}

// ---- lo sportello della fornace: a sesto acuto, con la grata; il fuoco arriva fin dove arriva la vita
fn ogive(p: vec2<f32>, w: f32, low: f32, spring: f32) -> f32 {
    let q = vec2<f32>(abs(p.x), p.y);
    let r = w * 2.0;
    let arc = length(q - vec2<f32>(-w, spring)) - r;
    let box = max(q.x - w, q.y - low);
    return select(box, arc, p.y < spring);
}
fn furnace(p: vec2<f32>, size: vec2<f32>, u: f32) -> vec4<f32> {
    let s = size.x * 0.5;
    let q = p - vec2<f32>(s - 1.0 * u, 0.0);
    let w = s - 7.0 * u;
    // l'arco parte dove la punta tocca il bordo in alto
    let spring = 5.0 * u + w * 1.732;
    let low = size.y - 7.0 * u;
    let door = ogive(q, w, low, spring);
    let ink = min(door - 1.6 * u, ogive(q - vec2<f32>(2.4, 2.8) * u, w, low, spring) - 1.4 * u);
    var out = vec4<f32>(INK, on(ink));
    let grain = soft(p / (3.0 * u));
    out = over(out, vec4<f32>(panel.base.rgb * (1.25 - 0.5 * p.y / size.y) * (0.9 + 0.2 * grain), on(door)));
    let k = w - 6.5 * u;
    let hole = ogive(q, k, low - 6.5 * u, spring);
    let hollow = on(hole);
    // il fuoco
    let life = panel.dial.y;
    let t = globals.time;
    let top = 5.0 * u + 11.0 * u;
    let h = (low - 6.5 * u - p.y) / (low - 6.5 * u - top);
    let lick = soft(vec2<f32>(q.x / (8.0 * u), p.y / (15.0 * u) + t * 2.6)) * 0.62
        + soft(vec2<f32>(q.x / (3.6 * u) + 9.0, p.y / (8.0 * u) + t * 4.4)) * 0.38;
    let reach = life * 1.06 + (lick - 0.55) * 0.34 * smoothstep(0.0, 0.25, life);
    let body = smoothstep(0.0, 0.16, reach - h);
    let core = clamp((reach - h) * 1.25 + (lick - 0.5) * 0.7, 0.0, 1.0);
    // le braci in fondo restano sempre, più fioche
    let ember = smoothstep(0.16, 0.0, h) * (0.35 + 0.4 * lick);
    let fire = heat(max(body * (0.42 + 0.62 * core), ember)) * mix(vec3<f32>(1.0), vec3<f32>(1.0, 0.45, 0.40), smoothstep(0.4, 0.15, life));
    // la vita persa da poco resta un attimo come brace
    let ghost = step(h, panel.dial.z) * step(reach, h) * 0.55;
    let dark = vec3<f32>(0.012, 0.010, 0.010) + vec3<f32>(0.45, 0.06, 0.03) * ghost;
    out = over(out, vec4<f32>(max(dark, fire) + panel.more.x * vec3<f32>(0.6, 0.55, 0.45), hollow));
    // la grata
    let bar = min(abs(q.x), abs(abs(q.x) - k * 0.66)) - 1.7 * u;
    let cross = abs(p.y - (spring + 4.0 * u)) - 1.7 * u;
    out = over(out, vec4<f32>(INK, on(min(bar, cross)) * hollow * 0.94));
    return out;
}

// ---- l'aureola della Grazia: gira in senso orario da in alto. dial.z = quanta ne serve per ciò che si sta scegliendo
fn halo(p: vec2<f32>, size: vec2<f32>, u: f32) -> vec4<f32> {
    let q = p - size * 0.5;
    let r = size.x * 0.5 - 9.0 * u;
    let l = length(q);
    let wide = 5.5 * u;
    let ring = abs(l - r) - wide;
    let under = abs(length(q - vec2<f32>(1.8, 2.2) * u) - r) - wide - 1.4 * u;
    var out = vec4<f32>(INK, max(on(min(ring - 1.6 * u, under)) * 0.96, on(l - r) * 0.55));
    let a = fract(atan2(q.x, -q.y) / TAU + 1.0);
    let v = panel.dial.y;
    let full = smoothstep(0.0, 0.004, v - a);
    let flick = 0.93 + 0.07 * soft(vec2<f32>(a * 40.0, globals.time * 3.0));
    var col = mix(panel.base.rgb, panel.glow.rgb * flick, full);
    // tacche ogni decimo
    let tick = abs(fract(a * 10.0 + 0.5) - 0.5) / 10.0 * TAU * r - 0.8 * u;
    col = mix(col, INK, on(tick) * 0.75);
    out = over(out, vec4<f32>(col, on(ring)));
    // bagliore di ciò che c'è
    let near = exp(-max(ring, 0.0) / (5.0 * u)) * full * 0.30;
    return over(vec4<f32>(panel.glow.rgb, near * step(0.0, ring)), out);
}

// ---- il manometro della Caldaia: quadrante di smalto chiaro, zona rossa, lancetta
fn gauge(p: vec2<f32>, size: vec2<f32>, u: f32) -> vec4<f32> {
    let c = size * 0.5 - vec2<f32>(1.0, 1.0) * u;
    let q = p - c;
    let r = size.x * 0.5 - 5.0 * u;
    let l = length(q);
    var out = vec4<f32>(INK, on(min(l - r - 1.4 * u, length(q - vec2<f32>(2.0, 2.4) * u) - r - 1.2 * u)));
    out = over(out, vec4<f32>(panel.base.rgb, on(l - r)));
    let v = panel.dial.y;
    let worn = soft(p / (3.0 * u)) * 0.10;
    let face = vec3<f32>(0.80, 0.74, 0.62) * (1.0 - worn) * (1.0 - 0.22 * l / r);
    out = over(out, vec4<f32>(mix(face, vec3<f32>(1.0, 0.36, 0.14), smoothstep(0.72, 1.0, v) * 0.55), on(l - r + 4.0 * u)));
    // da -135 a +135 gradi
    let a = atan2(q.x, -q.y) / (TAU * 0.75) + 0.5;
    let inside = step(0.0, a) * step(a, 1.0);
    let band = on(abs(l - r + 9.0 * u) - 2.6 * u) * inside;
    out = over(out, vec4<f32>(mix(vec3<f32>(0.10), vec3<f32>(0.72, 0.03, 0.02), step(0.72, a)), band * select(0.0, 1.0, a > 0.72)));
    let tick = abs(fract(a * 8.0 + 0.5) - 0.5) / 8.0 * TAU * 0.75 * l - 0.8 * u;
    out = over(out, vec4<f32>(INK, on(max(tick, abs(l - r + 9.0 * u) - 3.2 * u)) * inside));
    // la lancetta trema quando la pressione è alta
    let shake = (soft(vec2<f32>(globals.time * 24.0, 3.0)) - 0.5) * 0.10 * smoothstep(0.6, 1.0, v);
    let t = (v + shake - 0.5) * TAU * 0.75;
    let d = vec2<f32>(sin(t), -cos(t));
    let along = clamp(dot(q, d), -6.0 * u, r - 8.0 * u);
    let hand = length(q - d * along) - mix(2.6, 0.9, clamp(along / (r - 8.0 * u), 0.0, 1.0)) * u;
    out = over(out, vec4<f32>(vec3<f32>(0.02), on(hand)));
    return over(out, vec4<f32>(vec3<f32>(0.10, 0.08, 0.06), on(l - 4.2 * u)));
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
    let hurt = smoothstep(0.80, 1.26, far) * panel.dial.y;
    // uno spicchio di anello attorno al mirino, dal lato giusto
    let c = p - size * 0.5;
    let l = length(c);
    let side = dot(c / max(l, 1.0), panel.more.xy);
    let wide = 13.0 * u * smoothstep(0.80, 1.0, side);
    let arc = on(abs(l - 150.0 * u) - wide) * step(0.80, side) * panel.more.z;
    let halo = on(abs(l - 150.0 * u) - wide - 2.5 * u) * step(0.79, side) * panel.more.z;
    let red = vec4<f32>(0.42, 0.012, 0.010, clamp(low * 0.80 + hurt * 0.75, 0.0, 0.85));
    return over(over(red, vec4<f32>(INK, halo * 0.7)), vec4<f32>(1.0, 0.22, 0.08, arc));
}

// ---- il nastro della bussola: dial.y dove si guarda in giri, dial.z quanti giri si vedono
fn compass(p: vec2<f32>, size: vec2<f32>, u: f32) -> vec4<f32> {
    let x = p.x / size.x - 0.5;
    let fade = smoothstep(0.5, 0.36, abs(x));
    let turn = panel.dial.y + x * panel.dial.z;
    let px = size.x / panel.dial.z;
    let small = abs(fract(turn * 24.0 + 0.5) - 0.5) / 24.0 * px;
    let big = abs(fract(turn * 8.0 + 0.5) - 0.5) / 8.0 * px;
    let y = size.y - p.y;
    let base = on(abs(y - 3.0 * u) - 1.0 * u);
    let marks = max(on(max(small - 0.9 * u, y - 9.0 * u)), on(max(big - 1.3 * u, y - 15.0 * u)));
    let line = max(base, marks);
    let shade = 0.50 * fade * smoothstep(0.0, 0.9, p.y / size.y);
    return over(vec4<f32>(INK, shade), vec4<f32>(panel.glow.rgb, line * fade * 0.85));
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
        case 0: { out = plate(p, size, u); }
        case 1: { out = furnace(p, size, u); }
        case 2: { out = halo(p, size, u); }
        case 3: { out = gauge(p, size, u); }
        case 4: { out = bar(p, size, u); }
        case 5: { out = edges(p, size, u); }
        default: { out = compass(p, size, u); }
    }
    return out;
}
