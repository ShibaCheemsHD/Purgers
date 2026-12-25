// Passata finale sull'immagine: contorni dalla profondità (che i materiali scrivono nell'alfa), toni, bordo, grana.
import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput;

struct Finish {
    // colore del contorno; w forza
    ink: vec4<f32>,
    // tinta delle ombre; w contrasto
    low: vec4<f32>,
    // tinta delle luci; w saturazione
    high: vec4<f32>,
    // x spessore del contorno in pixel a 900 righe, y bordo scuro, z grana, w stile
    dial: vec4<f32>,
    // x quanto riflette il terreno, y onde, z quanto è bagnato, w 1 = pozze come nella pelle
    wet: vec4<f32>,
    eye: vec4<f32>,
    // tratto a pennino, in pixel a 900 righe: x lato in ombra, y lato in luce; 0 = contorno uguale ovunque;
    // z quanto si sente la mano. In eye.w il numero del ridisegno
    pen: vec4<f32>,
    clip_from_world: mat4x4<f32>,
    world_from_clip: mat4x4<f32>,
}
@group(0) @binding(0) var img: texture_2d<f32>;
@group(0) @binding(1) var smp: sampler;
@group(0) @binding(2) var<uniform> fin: Finish;

// Distanza dalla telecamera; negativa dove non si sa (materiali senza la nostra tabella).
fn far(uv: vec2<f32>) -> f32 {
    let a = textureSampleLevel(img, smp, uv, 0.0).a;
    return select(a - 2.0, -1.0, a <= 1.001);
}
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
    return mix(mix(hash(i), hash(i + vec2<f32>(1.0, 0.0)), f.x), mix(hash(i + vec2<f32>(0.0, 1.0)), hash(i + vec2<f32>(1.0, 1.0)), f.x), f.y);
}

fn shown(p: vec3<f32>) -> vec3<f32> {
    let c = fin.clip_from_world * vec4<f32>(p, 1.0);
    return vec3<f32>(c.x / c.w * 0.5 + 0.5, 0.5 - c.y / c.w * 0.5, c.w);
}
// Il terreno riflette davvero ciò che si vede: dal punto a terra si segue il raggio rimbalzato sull'immagine.
fn mirror(uv: vec2<f32>, d: f32) -> vec4<f32> {
    let clip = vec4<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, 0.5, 1.0);
    let w = fin.world_from_clip * clip;
    let ray = normalize(w.xyz / w.w - fin.eye.xyz);
    let at = fin.eye.xyz + ray * d;
    if (abs(at.y) > 0.012 + d * 0.002 || ray.y > -0.01) { return vec4<f32>(0.0); }
    let q = at.xz;
    let pool = smoothstep(0.49, 0.50, soft(q * 0.30 + 3.0) * 0.7 + soft(q * 1.1) * 0.3);
    let wet = mix(1.0, pool, fin.wet.w) * fin.wet.z;
    if (wet <= 0.01) { return vec4<f32>(0.0); }
    let wave = (vec2<f32>(soft(q * 1.6), soft(q * 1.6 + 40.0)) - 0.5) * fin.wet.y;
    let n = normalize(vec3<f32>(wave.x, 1.0, wave.y));
    let r = reflect(ray, n);
    let fresnel = 0.22 + 0.78 * pow(1.0 - max(-ray.y, 0.0), 3.0);
    var hop = 0.05;
    var gone = 0.02;
    var got = vec3<f32>(0.0);
    var found = 0.0;
    for (var k = 0; k < 64; k++) {
        let last = gone;
        gone += hop;
        hop *= 1.09;
        var v = shown(at + r * gone);
        if (v.z <= 0.05 || v.x < 0.0 || v.x > 1.0 || v.y < 0.0 || v.y > 1.0) { break; }
        var here = far(v.xy);
        if (here < 0.0) { continue; }
        let deep = distance(at + r * gone, fin.eye.xyz) - here;
        let sky = k > 56 && here > 600.0;
        if (!sky && (deep < 0.0 || deep > hop * 2.0 + 0.9)) { continue; }
        if (!sky) {
            // si stringe sul punto esatto, così i bordi riflessi sono netti
            var a = last;
            var b = gone;
            for (var j = 0; j < 5; j++) {
                let h = (a + b) * 0.5;
                v = shown(at + r * h);
                here = far(v.xy);
                if (here > 0.0 && distance(at + r * h, fin.eye.xyz) > here) { b = h; } else { a = h; }
            }
            v = shown(at + r * b);
            // passato dietro a qualcosa senza toccarlo: si va avanti
            if (abs(distance(at + r * b, fin.eye.xyz) - far(v.xy)) > 0.10 + 0.02 * here) { continue; }
        }
        let edge = min(min(v.x, 1.0 - v.x), min(v.y, 1.0 - v.y));
        got = min(textureSampleLevel(img, smp, v.xy, 0.0).rgb, vec3<f32>(6.0));
        found = smoothstep(0.0, 0.06, edge);
        break;
    }
    return vec4<f32>(got, found * wet * fresnel * fin.wet.x);
}

// Verso l'ombra sullo schermo: in basso a destra, sempre lo stesso come in una tavola a fumetti.
const HEAVY: vec2<f32> = vec2<f32>(0.62, 0.785);
// Quanto inchiostro cade qui. Il nero è la sagoma di chi sta davanti, ingrossata da un disco spostato verso l'ombra:
// così il tratto passa da sottile a grosso senza scalini. `pen.z` è quanto si sente la mano: il tratto trema,
// preme e si alleggerisce, a volte si stacca, e il pennello mezzo asciutto lascia righe scoperte.
fn nib(uv0: vec2<f32>, size: vec2<f32>, d0: f32) -> vec2<f32> {
    let unit = size.y / 900.0;
    let px = vec2<f32>(1.0) / size;
    let hand = fin.pen.z;
    // chi c'è davanti qui attorno?
    let wide = (1.6 + 0.6 * hand) * unit;
    var front = d0;
    var back = d0;
    for (var k = 0; k < 17; k++) {
        let t = f32(k) * 0.7854;
        let o = HEAVY * (fin.pen.x - fin.pen.y) * 0.5 + vec2<f32>(cos(t), sin(t)) * (fin.pen.x + fin.pen.y) * 0.5 * (1.0 - 0.5 * f32(k / 8));
        let a = far(uv0 - o * wide * px);
        if (a > 0.0) {
            front = min(front, a);
            back = max(back, a);
        }
    }
    // lontano da ogni bordo si esce subito: è la maggior parte dell'immagine
    if (front > d0 * 0.97 && (hand <= 0.0 || back < d0 * 1.10)) { return vec2<f32>(0.0, d0); }
    var uv = uv0;
    var d = d0;
    var press = 1.0;
    var feather = 1.0;
    var lift = 1.0;
    var dry = 0.0;
    if (hand > 0.0) {
        // la mano segue le cose nel mondo, non lo schermo: se si gira la telecamera il tratto non scivola
        let clip = fin.world_from_clip * vec4<f32>(uv0.x * 2.0 - 1.0, 1.0 - uv0.y * 2.0, 0.5, 1.0);
        let at = fin.eye.xyz + normalize(clip.xyz / clip.w - fin.eye.xyz) * front;
        let q = vec2<f32>(at.x + at.z * 0.71, at.y + at.z * 0.43) / exp2(floor(log2(max(front, 0.5) * 0.10)));
        // ridisegnato poche volte al secondo, come un'animazione a mano
        let redo = fin.eye.w * vec2<f32>(17.3, 9.1);
        let shake = (vec2<f32>(soft(q * 1.7), soft(q * 1.7 + 40.0)) - 0.5) * 5.0
            + (vec2<f32>(soft(q * 5.0 + redo), soft(q * 5.0 + redo + 70.0)) - 0.5) * 2.2;
        uv += shake * hand * unit * px * clamp(6.0 / front, 0.35, 1.0);
        d = far(uv);
        if (d < 0.0) { return vec2<f32>(0.0, d0); }
        press = mix(1.0, 0.35 + 1.45 * soft(q * 1.15 + 9.0), hand);
        lift = smoothstep(0.24, 0.34, soft(q * 1.5 + 50.0));
        // setole: righe lunghe nel verso della pennellata
        let s = uv0 * size / unit + redo * 31.0;
        let hair = vec2<f32>(dot(s, vec2<f32>(HEAVY.y, -HEAVY.x)) / 2.3, dot(s, HEAVY) / 17.0);
        // solo a tratti: dove il pennello è carico il bordo è netto
        let worn = smoothstep(0.42, 0.72, soft(q * 1.9 + 120.0));
        feather = 1.0 + (soft(hair) * 0.6 + soft(hair * vec2<f32>(0.37, 0.6) + 33.0) * 0.4 - 0.5) * mix(0.10, 0.85, worn) * hand;
        dry = smoothstep(0.66, 0.80, soft(hair * vec2<f32>(0.8, 0.55) + 90.0)) * worn * hand;
    }
    // più è lontano, più la penna è fine
    let thick = clamp(8.0 / front, 0.28, 1.6) * unit;
    let light = max(fin.pen.y * thick * mix(1.0, press, 0.6), 0.9 * unit);
    let heavy = max(fin.pen.x * thick * press * feather, light);
    let mid = HEAVY * (heavy - light) * 0.5;
    let round = (heavy + light) * 0.5;
    var out = 0.0;
    var rim = 0.0;
    var core = 0.0;
    for (var k = 0; k < 16; k++) {
        let t = f32(k) * 0.3927;
        let u = vec2<f32>(cos(t), sin(t));
        // il terreno che si allontana non è un bordo: conta solo un salto rispetto alla sua pendenza
        let past = far(uv + (mid + u * round) * px);
        let slope = select(d, min(past, d * 1.15), past > 0.0);
        let limit = min(d * 0.965, 2.0 * d - slope - 0.02 * d);
        // le schegge sottili prendono solo il filo leggero, o sparirebbero sotto il loro nero
        let body = far(uv - (mid + u * round + HEAVY * heavy * 0.8) * px);
        let solid = body > 0.0 && body < limit;
        let a = far(uv - u * light * px);
        let in2 = far(uv - u * light * 2.4 * px);
        if (a > 0.0 && a < limit) {
            core = 1.0;
            if (in2 > 0.0 && in2 < limit) { rim = 1.0; }
        }
        if (!solid) { continue; }
        let b = far(uv - (mid + u * (round + 0.4 * unit)) * px);
        let c = far(uv - (mid + u * (round - 0.4 * unit)) * px);
        let e = far(uv - (mid + u * round * 0.55) * px);
        if (b > 0.0 && b < limit) { out = max(out, 0.5); }
        if ((c > 0.0 && c < limit) || (e > 0.0 && e < limit)) { out = 1.0; }
    }
    // il pennello si asciuga lontano dal bordo, mai a filo della forma
    out *= 1.0 - dry * (1.0 - core);
    return vec2<f32>(max(out, rim * lift), front);
}

@fragment
fn fragment(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let size = vec2<f32>(textureDimensions(img));
    let raw = textureSampleLevel(img, smp, in.uv, 0.0);
    var c = raw.rgb;
    if (fin.wet.x > 0.0 && raw.a > 2.0 && raw.a < 80.0) {
        let m = mirror(in.uv, raw.a - 2.0);
        c = mix(c, m.rgb, m.a);
    }
    if (fin.pen.x > 0.0) {
        let d = far(in.uv);
        if (d > 0.0) {
            let k = nib(in.uv, size, d);
            // ciò che brucia di luce propria resta scoperto: il punto debole si deve vedere
            let lamp = 1.0 - 0.9 * smoothstep(0.7, 1.6, max(raw.r, max(raw.g, raw.b)));
            // nella nebbia l'inchiostro sbiadisce con ciò che contorna
            c = mix(c, fin.ink.rgb, k.x * fin.ink.a * lamp * (1.0 - 0.85 * smoothstep(12.0, 45.0, k.y)));
        }
    } else if (fin.dial.x > 0.0) {
        // il tratto si gonfia e si assottiglia come fatto a pennello
        // lontano la penna è più fine, o i dettagli diventano macchie
        let thin = clamp(9.0 / max(raw.a - 2.0, 1.0), 0.40, 1.5);
        let hand = 0.55 + 0.9 * soft(in.uv * size / 46.0);
        let px = vec2<f32>(1.0) / size * (size.y / 900.0) * fin.dial.x * hand * thin;
        var d = far(in.uv);
        if (d > 0.0) {
            // sul bordo il pixel mescola vicino e lontano: conta come vicino, o resta un filo chiaro nel tratto
            let e = vec2<f32>(1.0) / size;
            let u = vec4<f32>(far(in.uv + vec2<f32>(e.x, 0.0)), far(in.uv - vec2<f32>(e.x, 0.0)), far(in.uv + vec2<f32>(0.0, e.y)), far(in.uv - vec2<f32>(0.0, e.y)));
            let least = min(min(u.x, u.y), min(u.z, u.w));
            let most = max(max(u.x, u.y), max(u.z, u.w));
            if (least > 0.0 && most - least > 0.05 * d + 0.004 * d * d) { d = min(d, least); }
            var line = 0.0;
            // otto coppie di punti opposti su due raggi: quante vedono un salto dà un bordo morbido
            for (var k = 0; k < 8; k++) {
                let t = f32(k) * 0.3927;
                let o = vec2<f32>(cos(t), sin(t)) * select(1.0, 0.5, k % 2 == 1);
                let a = far(in.uv + o * px);
                let b = far(in.uv - o * px);
                if (a < 0.0 || b < 0.0) { continue; }
                // l'inclinazione della superficie non conta, conta il salto
                let jump = (a + b - 2.0 * d) / d;
                // il nero sta fuori dalla sagoma: i pezzi piccoli tengono il loro colore
                line += smoothstep(0.018, 0.060, abs(jump)) * select(1.0, 0.45, jump > 0.0);
            }
            line = smoothstep(0.08, 0.62, line / 8.0);
            // lontano il tratto si perde
            let near = 1.0 - smoothstep(40.0, 180.0, d);
            c = mix(c, fin.ink.rgb, line * fin.ink.a * mix(0.35, 1.0, near));
        }
    }
    // contrasto attorno al grigio medio, poi ombre e luci tinte in modo diverso
    let grey = 0.18;
    let l0 = max(dot(c, vec3<f32>(0.2126, 0.7152, 0.0722)), 0.00001);
    c *= pow(l0 / grey, fin.low.w - 1.0);
    let l = max(dot(c, vec3<f32>(0.2126, 0.7152, 0.0722)), 0.00001);
    c = max(mix(vec3<f32>(l), c, fin.high.w), vec3<f32>(0.0));
    c *= mix(fin.low.rgb, fin.high.rgb, smoothstep(0.02, 0.9, l));
    let q = in.uv - 0.5;
    c *= 1.0 - fin.dial.y * smoothstep(0.18, 0.62, dot(q, q) * 1.6);
    c *= 1.0 + (hash(in.uv * size) - 0.5) * fin.dial.z;
    return vec4<f32>(c, 1.0);
}
