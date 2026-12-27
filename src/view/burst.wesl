// Ogni foglietto è disegnato qui da zero: forme piene con l'orlo d'inchiostro, niente immagini.
// Esce colore già moltiplicato per la copertura: copertura zero = luce che si somma, uno = materia che copre.
import bevy_pbr::render::{
    mesh_view_bindings::{view, fog, globals},
    view_transformations::position_world_to_clip,
};
struct Sheet { ink: vec4<f32> }
@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> sheet: Sheet;

struct In {
    @location(0) position: vec3<f32>,
    @location(1) color: vec4<f32>,
    // u, v, che cosa, età 0..1
    @location(2) card: vec4<f32>,
    // seme, calore o lunghezza, altezza del terreno
    @location(3) more: vec4<f32>,
}
struct Out {
    @builtin(position) position: vec4<f32>,
    @location(0) color: vec4<f32>,
    @location(1) card: vec4<f32>,
    @location(2) more: vec4<f32>,
    @location(3) world: vec3<f32>,
}
@vertex
fn vertex(in: In) -> Out {
    var out: Out;
    out.position = position_world_to_clip(in.position);
    out.color = in.color;
    out.card = in.card;
    out.more = in.more;
    out.world = in.position;
    return out;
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
    let f = p - i;
    let s = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash(i), hash(i + vec2<f32>(1.0, 0.0)), s.x), mix(hash(i + vec2<f32>(0.0, 1.0)), hash(i + vec2<f32>(1.0, 1.0)), s.x), s.y);
}
fn fbm(p: vec2<f32>) -> f32 {
    return soft(p) * 0.55 + soft(p * 2.1 + 17.0) * 0.29 + soft(p * 4.3 + 5.0) * 0.16;
}
// Quanto un punto è dentro una nuvola fatta di gobbe: positivo dentro.
fn puff(uv: vec2<f32>, seed: f32, wild: f32) -> f32 {
    return 1.0 - length(uv) + (fbm(uv * 1.7 + seed * 91.0) - 0.5) * wild;
}
// Dal bordo scuro al cuore bianco, passando per il colore dell'elemento.
fn heat(t: f32, c: vec3<f32>) -> vec3<f32> {
    let deep = c * c * 0.35;
    let hot = mix(c, vec3<f32>(dot(c, vec3<f32>(0.45, 0.45, 0.25))), 0.22) * 1.5 + 0.12 * c;
    let white = hot * 1.4 + vec3<f32>(0.55, 0.50, 0.40) * dot(c, vec3<f32>(0.30));
    var o = mix(deep, c, smoothstep(0.05, 0.35, t));
    o = mix(o, hot, smoothstep(0.35, 0.65, t));
    return mix(o, white, smoothstep(0.68, 0.95, t));
}
// Linea spezzata di un fulmine: di quanto si scosta dall'asse nel punto x.
fn jag(x: f32, seed: f32) -> f32 {
    let i = floor(x);
    let f = x - i;
    let a = hash(vec2<f32>(i, seed));
    let b = hash(vec2<f32>(i + 1.0, seed));
    return mix(a, b, f) - 0.5;
}
fn fork(uv: vec2<f32>, long: f32, seed: f32) -> f32 {
    let ends = smoothstep(0.0, 0.12, 1.0 - abs(uv.x));
    let x = (uv.x + 1.0) * long;
    let o = (jag(x * 0.55, seed) * 0.95 + jag(x * 1.7, seed + 9.0) * 0.45 + jag(x * 4.7, seed + 21.0) * 0.16) * ends;
    return abs(uv.y - o);
}

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    let uv = in.card.xy;
    let kind = i32(in.card.z + 0.5);
    let age = in.card.w;
    let seed = in.more.x;
    let extra = in.more.y;
    let c = in.color.rgb;
    let ink = sheet.ink.rgb;
    let d = length(uv);
    let far = distance(in.world, view.world_position);
    // rgb e copertura
    var o = vec4<f32>(0.0);
    var glow = vec3<f32>(0.0);
    switch kind {
        case 0: { // fumo
            if (d > 1.0) { discard; }
            let body = puff(uv + vec2<f32>(0.0, -0.10 * age), seed, 1.15);
            let cut = mix(0.24, 0.98, pow(age, 1.35));
            let a = smoothstep(cut, cut + 0.13, body) * smoothstep(1.0, 0.86, d);
            // gobbe illuminate dall'alto
            let up = puff(uv + vec2<f32>(-0.10, 0.16), seed, 1.15);
            let lit = clamp(0.55 + (body - up) * 1.5 + uv.y * 0.20, 0.0, 1.0);
            let line = 1.0 - smoothstep(cut + 0.10, cut + 0.24, body);
            var s = c * mix(0.34, 1.20, lit);
            s = mix(s, ink, line * 0.70 * (1.0 - age * 0.6));
            let hot = max(extra, 0.0) * pow(1.0 - age, 3.0) * smoothstep(0.25, 0.95, body - cut * 0.4);
            let near = smoothstep(0.35, 1.5, far);
            let alpha = a * in.color.a * near * (1.0 - smoothstep(0.65, 1.0, age));
            o = vec4<f32>(s * alpha, alpha);
            glow = vec3<f32>(3.4, 1.05, 0.18) * hot * alpha;
        }
        case 1: { // fuoco
            if (d > 1.0) { discard; }
            let q = uv + vec2<f32>(0.0, 0.25 * age);
            let body = puff(q, seed, 1.35) - 0.10 * abs(uv.x);
            let cut = mix(0.16, 1.0, pow(age, 1.1));
            let a = smoothstep(cut, cut + 0.07, body) * smoothstep(1.0, 0.85, d);
            let t = clamp((body - cut) / mix(0.55, 0.95, age), 0.0, 1.0);
            let near = smoothstep(0.30, 1.1, far);
            let line = 1.0 - smoothstep(0.03, 0.13, t);
            let alpha = a * in.color.a * near;
            o = vec4<f32>(mix(heat(t, c), ink, line * 0.85) * alpha, alpha * mix(0.95, 0.55, t));
        }
        case 2: { // striscia
            let w = 1.0 - abs(uv.y);
            let l = smoothstep(-1.0, 0.7, uv.x) * smoothstep(1.0, 0.75, uv.x);
            let k = w * l * (1.0 - age * age);
            glow = mix(c, vec3<f32>(dot(c, vec3<f32>(0.5))), smoothstep(0.45, 0.95, k)) * smoothstep(0.05, 0.6, k);
            o = vec4<f32>(0.0, 0.0, 0.0, 0.35 * smoothstep(0.1, 0.5, k));
        }
        case 3: { // stella
            let a = atan2(uv.y, uv.x);
            let n = 5.0 + floor(seed * 4.0);
            let s = pow(abs(cos(a * n * 0.5 + seed * 40.0)), 5.0);
            let r = (0.24 + 0.74 * s * mix(0.45, 1.0, hash(vec2<f32>(floor((a * n * 0.5 + seed * 40.0) / 3.14159 + 0.5), seed * 99.0)))) * (1.0 - age * 0.35);
            let in_ = 1.0 - smoothstep(r * 0.86, r, d);
            let edge = 1.0 - smoothstep(r, r + 0.07, d);
            let t = clamp(1.0 - d / max(r, 0.01), 0.0, 1.0);
            let live = 1.0 - smoothstep(0.55, 1.0, age);
            o = vec4<f32>(mix(ink, heat(0.40 + t * 0.9, c), in_) * edge * live, edge * live);
        }
        case 4: { // onda
            let wide = mix(0.16, 0.035, age);
            let r = 1.0 - wide;
            let tear = 0.55 + 0.9 * soft(vec2<f32>(atan2(uv.y, uv.x) * 5.0, seed * 50.0 + age * 3.0));
            let band = smoothstep(r - wide, r, d) * (1.0 - smoothstep(r + wide * 0.6, 1.0, d));
            let k = band * tear * pow(1.0 - age, 1.3) * in.color.a;
            glow = c * k * 1.1;
            o = vec4<f32>(0.0, 0.0, 0.0, 0.18 * min(k, 1.0));
        }
        case 5: { // goccia
            let x = uv.x * 0.5 + 0.5;
            let w = sqrt(max(x, 0.0)) * smoothstep(1.0, 0.72, x);
            let e = w - abs(uv.y) * 0.92;
            let a = smoothstep(0.0, 0.10, e);
            let line = 1.0 - smoothstep(0.10, 0.34, e);
            let shine = smoothstep(0.30, 0.05, distance(vec2<f32>(x, uv.y), vec2<f32>(0.68, 0.22)));
            o = vec4<f32>(mix(c, ink, line * 0.75) + vec3<f32>(0.30, 0.22, 0.20) * shine, 1.0) * a;
        }
        case 6: { // macchia
            let a0 = atan2(uv.y, uv.x);
            let ray = pow(soft(vec2<f32>(cos(a0) * 3.2, sin(a0) * 3.2) + seed * 71.0), 1.6);
            let r = 0.34 + 0.62 * ray;
            var e = r - d;
            // gli schizzi attorno
            let g = uv * 5.0 + seed * 33.0;
            let cell = floor(g);
            let dot_ = 0.42 * hash(cell + 7.0) - distance(fract(g), vec2<f32>(0.5)) ;
            if (hash(cell) > 0.72 && d < 0.95) { e = max(e, dot_ * 0.3); }
            if (e < 0.0) { discard; }
            let dry = smoothstep(0.0, 0.8, age);
            let line = 1.0 - smoothstep(0.015, 0.075, e);
            let wet = smoothstep(0.60, 0.72, fbm(uv * 3.0 + seed * 12.0)) * smoothstep(0.05, 0.2, e) * (1.0 - dry);
            let alpha = smoothstep(0.0, 0.025, e) * (1.0 - smoothstep(0.82, 1.0, age)) * 0.94;
            o = vec4<f32>((mix(c * mix(0.9, 0.45, dry), ink, line * 0.6) + vec3<f32>(0.10, 0.07, 0.06) * wet) * alpha, alpha);
        }
        case 7: { // bruciatura
            let n = fbm(uv * 2.6 + seed * 50.0);
            let body = 1.0 - d + (n - 0.5) * 0.9;
            let a = smoothstep(0.12, 0.62, body) * (1.0 - smoothstep(0.75, 1.0, age));
            let vein = 1.0 - abs(soft(uv * 7.0 + seed * 20.0) * 2.0 - 1.0);
            let ember = smoothstep(0.80, 0.97, vein) * smoothstep(0.35, 0.8, body) * pow(1.0 - age, 7.0);
            o = vec4<f32>(ink * a, a * 0.88);
            glow = c * ember * 2.0;
        }
        case 8: { // raggio
            let ends = smoothstep(1.0, 0.985, abs(uv.x));
            let x = (uv.x + 1.0) * extra * 0.5;
            let run = fbm(vec2<f32>(x * 0.35 - globals.time * 14.0, uv.y * 1.6 + seed * 30.0));
            // la testa del raggio è tonda, il piede no: parte da terra o dall'arma
            let tip = clamp((1.0 - uv.x) * extra * 0.5, 0.0, 1.0);
            let y = abs(uv.y) * mix(1.0, 1.0 + run, 0.6) / max(sqrt(tip), 0.05);
            let live = 1.0 - age;
            let core = 1.0 - smoothstep(0.10, 0.26, y);
            let body = 1.0 - smoothstep(0.30, 0.62, y);
            let halo = pow(max(1.0 - abs(uv.y) / max(sqrt(tip), 0.05), 0.0), 2.5);
            glow = (heat(0.95, c) * core + c * body * 0.8 + c * halo * 0.35) * ends * live * in.color.a;
            o = vec4<f32>(0.0, 0.0, 0.0, 0.55 * body * ends * live);
        }
        case 9: { // alone
            let k = pow(max(1.0 - d, 0.0), 2.4) * (1.0 - age);
            glow = c * k * in.color.a;
        }
        case 10: { // scarica
            let beat = floor(globals.time * 24.0) + seed * 511.0;
            let a = fork(uv, extra * 0.5, beat);
            // il ramo parte dallo stesso asse e si perde prima
            let b = fork(vec2<f32>(uv.x * 1.25 + 0.2, uv.y), extra * 0.5, beat + 77.0) + smoothstep(0.2, 1.0, uv.x) * 0.3;
            let live = (1.0 - age) * smoothstep(1.0, 0.95, abs(uv.y));
            let core = (1.0 - smoothstep(0.018, 0.055, a)) + 0.6 * (1.0 - smoothstep(0.006, 0.030, b));
            let halo = 0.030 / (a + 0.035) * 0.55 + 0.010 / (b + 0.03) * 0.35;
            glow = (heat(1.0, c) * core * 1.6 + c * halo * smoothstep(1.0, 0.4, abs(uv.y))) * live * in.color.a;
            o = vec4<f32>(0.0, 0.0, 0.0, 0.6 * min(core, 1.0) * live);
        }
        case 11: { // crepe
            let a0 = atan2(uv.y, uv.x) / 6.28318;
            let n = 9.0;
            let bend = (soft(vec2<f32>(d * 5.0, seed * 60.0 + floor(a0 * n))) - 0.5) * 0.45 * d;
            let f = fract((a0 + bend * 0.25) * n + seed) - 0.5;
            let id = floor((a0 + bend * 0.25) * n + seed);
            let reach = 0.45 + 0.55 * hash(vec2<f32>(id, seed * 77.0));
            let w = 0.10 * (1.0 - d / reach);
            let line = (1.0 - smoothstep(w * 0.6, w, abs(f) * max(d, 0.08))) * step(d, reach);
            let pit = smoothstep(0.26, 0.10, d + 0.08 * soft(uv * 9.0));
            let a = max(line, pit) * (1.0 - smoothstep(0.8, 1.0, age));
            o = vec4<f32>(ink * a, a * 0.92);
            glow = c * a * pow(1.0 - age, 24.0) * 1.6;
        }
        case 12: { // fiamma alta
            let h = uv.x * 0.5 + 0.5;
            let x = uv.y / mix(1.0, 0.55, h);
            let n = fbm(vec2<f32>(x * 1.7 + seed * 40.0, h * extra * 0.9 - globals.time * 5.5));
            let body = (1.0 - abs(x)) + (n - 0.5) * 1.5 - h * h * 0.85;
            let cut = mix(0.22, 1.1, age);
            let a = smoothstep(cut, cut + 0.08, body) * smoothstep(1.0, 0.9, abs(uv.y)) * smoothstep(0.0, 0.03, h);
            let t = clamp((body - cut) / 0.95, 0.0, 1.0);
            let line = 1.0 - smoothstep(0.02, 0.10, t);
            o = vec4<f32>(mix(heat(t, c), ink, line * 0.8) * a, a * mix(0.95, 0.5, t)) * in.color.a;
        }
        case 13: { // getto
            let x = (uv.x + 1.0) * extra * 0.5;
            let n = fbm(vec2<f32>(x * 0.55 - globals.time * 9.0, uv.y * 2.4 + seed * 40.0));
            let y = abs(uv.y) + (n - 0.5) * 0.55;
            // i getti corti finiscono a lingua, le cascate restano larghe
            let tongue = smoothstep(1.0, -0.2, uv.x) * smoothstep(-1.0, -0.7, uv.x);
            let cut = mix(0.78, 0.0, age) * select(1.0, tongue, extra < 9.0);
            let e = cut - y * select(1.0, 0.8, extra < 9.0);
            // una colonna in piedi si sfrangia in cima; le cascate toccano terra e finiscono di netto
            let head = select(0.0, (0.5 - n) * 0.5 + 0.18 * y, extra >= 9.0 && age <= 0.0);
            let a = smoothstep(0.0, 0.06, e) * smoothstep(1.0, 0.97, max(-uv.x, uv.x + max(head, 0.0)));
            let line = 1.0 - smoothstep(0.03, 0.12, e);
            // la schiuma corre in fili chiari
            let foam = smoothstep(0.62, 0.74, n) + (1.0 - smoothstep(0.10, 0.20, e)) * smoothstep(0.05, 0.10, e);
            let s = mix(c * mix(0.35, 0.9, n), c * 0.5 + vec3<f32>(0.55), min(foam, 1.0) * 0.75);
            let alpha = a * mix(0.72, 0.95, line) * in.color.a;
            o = vec4<f32>(mix(s, ink, line * 0.7) * alpha, alpha);
        }
        case 15: { // vortice: x sale, y attraversa; è un tubo che gira, si vede anche la parete dietro
            let h = uv.x * 0.5 + 0.5;
            let w = select(mix(0.24, 0.95, h * h * 0.5 + h * 0.5), 0.85, seed > 0.5) * (1.0 + 0.06 * sin(h * 17.0 - globals.time * 9.0));
            let y = uv.y / w;
            if (abs(y) > 1.0) { discard; }
            let a = asin(y);
            let rise = h * extra * 0.55;
            let spin = globals.time * 10.0;
            // strisce lunghe avvolte a vite: dense di traverso, tirate lungo il giro
            let front = fbm(vec2<f32>((rise * 1.5 + a * 0.62) * 2.3 - spin * 0.55, a * 0.45 - spin * 0.25));
            let back = fbm(vec2<f32>((rise * 1.5 - a * 0.62) * 2.3 - spin * 0.55 + 40.0, a * 0.45 + spin * 0.25));
            let lost = mix(0.46, 0.80, age);
            let f = smoothstep(lost, lost + 0.05, front);
            let b = smoothstep(lost + 0.04, lost + 0.10, back) * 0.45;
            let line = f * (1.0 - smoothstep(lost + 0.03, lost + 0.09, front));
            let ends = smoothstep(0.0, 0.06, h) * smoothstep(1.0, 0.75, h) * (1.0 - age * age);
            let lit = 0.45 + 0.65 * cos(a - 0.5);
            let alpha = max(f * 0.80, b) * ends * in.color.a;
            o = vec4<f32>(mix(c * lit, ink, line * 0.75) * alpha, alpha);
        }
        case 17: { // aria staccata dalla punta di un'ala
            let k = mix(age, extra, uv.x * 0.5 + 0.5);
            let y = uv.y * 0.5 + 0.5;
            // sfilacciata: fili lunghi che si aprono andando indietro
            let hair = fbm(vec2<f32>(k * 5.0 + seed * 40.0, y * 9.0));
            let line = smoothstep(0.80 - 0.12 * k, 0.90, y) * smoothstep(1.0, 0.96, y);
            let sheer = y * y * smoothstep(0.42 + 0.35 * k, 0.75 + 0.2 * k, hair) * 0.34;
            // vicino agli occhi si dirada, o taglia lo schermo in due
            let live = pow(1.0 - k, 1.4) * smoothstep(0.7, 2.6, far) * in.color.a;
            glow = c * (line + sheer) * live;
            o = vec4<f32>(0.0, 0.0, 0.0, 0.30 * line * live);
        }
        case 16: { // scia della lama
            let t = mix(age, extra, uv.x * 0.5 + 0.5);
            let r = uv.y * 0.5 + 0.5;
            // più ci si allontana dal filo più la scia si assottiglia e si strappa in fili
            let low = mix(0.10, 0.93, pow(t, 0.7));
            let wire = soft(vec2<f32>(r * 26.0, t * 2.2 + seed * 40.0)) * 0.6 + soft(vec2<f32>(r * 61.0, t * 3.0)) * 0.4;
            let body = smoothstep(low, 1.0, r) * smoothstep(1.0, 0.985, r);
            let torn = smoothstep(t * 0.75, t * 0.75 + 0.22, wire);
            let k = body * torn * (1.0 - t) * in.color.a;
            let edge = smoothstep(0.90, 0.965, r) * smoothstep(1.0, 0.985, r) * pow(1.0 - t, 1.5) * in.color.a;
            glow = c * (k * 0.42 + edge * 0.9);
            o = vec4<f32>(0.0, 0.0, 0.0, min(k * 0.35 + edge * 0.4, 0.8));
        }
        default: { // vento
            let x = (uv.x + 1.0) * extra * 0.5;
            let n = fbm(vec2<f32>(x * 0.35 - globals.time * 7.0, uv.y * 3.5 + seed * 40.0));
            let k = smoothstep(0.50, 0.68, n) * smoothstep(1.0, 0.55, abs(uv.y)) * smoothstep(1.0, 0.6, abs(uv.x)) * (1.0 - age);
            let alpha = k * 0.60 * in.color.a;
            o = vec4<f32>(c * 0.9 * alpha, alpha);
            glow = c * 0.18 * k;
        }
    }
    // chi tocca terra si scioglie invece di tagliarsi di netto
    if (in.more.z > -900.0) {
        let k = smoothstep(-0.02, 0.22, in.world.y - in.more.z);
        o *= k;
        glow *= k;
    }
    // la nebbia copre la materia e spegne la luce
    let x = far * fog.be.x;
    let clear = exp(-x * x);
    let rgb = mix(fog.base_color.rgb * o.a, o.rgb, clear) + glow * clear;
    if (o.a + dot(rgb, vec3<f32>(1.0)) < 0.002) { discard; }
    return vec4<f32>(rgb, o.a);
}
