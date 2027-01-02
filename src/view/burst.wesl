// Ogni foglietto è disegnato qui da zero: forme piene con l'orlo d'inchiostro, niente immagini.
// Esce colore già moltiplicato per la copertura: copertura zero = luce che si somma, uno = materia che copre.
import bevy_pbr::render::{
    mesh_view_bindings::{view, fog, globals},
    view_transformations::position_world_to_clip,
};
// Inchiostro; poi il sole (verso e colore) e la luce del cielo, come li usa volume.wesl
struct Sheet { ink: vec4<f32>, sun: vec4<f32>, gold: vec4<f32>, air: vec4<f32> }
@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> sheet: Sheet;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var billow: texture_3d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var tile: sampler;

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

// Impronta della Mano dall'alto, dita verso -y: le stesse misure di `print` in sim/hand.rs.
fn digit(p: vec2<f32>, a: vec2<f32>, to: vec2<f32>, r: f32) -> f32 {
    let t = clamp(dot(p - a, to) / dot(to, to), 0.0, 1.0);
    return distance(p, a + to * t) - r;
}
fn print(p: vec2<f32>) -> f32 {
    let q = abs(p - vec2<f32>(0.0, 0.05)) - vec2<f32>(2.2, 2.1);
    var d = length(max(q, vec2<f32>(0.0))) + min(max(q.x, q.y), 0.0) - 0.5;
    d = min(d, digit(p, vec2<f32>(-2.02, -2.1), vec2<f32>(-0.63, -3.65), 0.6));
    d = min(d, digit(p, vec2<f32>(-0.7, -2.45), vec2<f32>(-0.23, -4.69), 0.68));
    d = min(d, digit(p, vec2<f32>(0.68, -2.5), vec2<f32>(0.25, -4.99), 0.7));
    d = min(d, digit(p, vec2<f32>(2.02, -2.25), vec2<f32>(0.73, -4.24), 0.66));
    d = min(d, digit(p, vec2<f32>(2.35, 1.05), vec2<f32>(2.93, -2.57), 0.76));
    return d;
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
// Quanto si è lontani dalla linea dove il rumore vale metà.
fn thread(p: vec2<f32>) -> f32 {
    let v = soft(p) - 0.5;
    let g = vec2<f32>(soft(p + vec2<f32>(0.02, 0.0)) - 0.5 - v, soft(p + vec2<f32>(0.0, 0.02)) - 0.5 - v) * 50.0;
    return abs(v) / max(length(g), 0.35);
}
// Quanto un punto è dentro una nuvola fatta di gobbe: positivo dentro.
fn puff(uv: vec2<f32>, seed: f32, wild: f32) -> f32 {
    return 1.0 - length(uv) + (fbm(uv * 1.7 + seed * 91.0) - 0.5) * wild;
}
// Dal bordo scuro al cuore bianco, passando per il colore dell'elemento.
fn heat(t: f32, c: vec3<f32>) -> vec3<f32> {
    let deep = c * c * 0.35;
    var hot = mix(c, vec3<f32>(dot(c, vec3<f32>(0.45, 0.45, 0.25))), 0.22) * 1.5 + 0.12 * c;
    var white = hot * 1.4 + vec3<f32>(0.55, 0.50, 0.40) * dot(c, vec3<f32>(0.30));
    // l'acido scalda verso il giallo: sbiancando sembrava ghiaccio
    if (c.g > 1.7 * c.r && c.g > 3.0 * c.b) {
        hot = c * 1.15 + vec3<f32>(0.30, 0.06, 0.0) * c.g;
        white = c * 1.20 + vec3<f32>(0.80, 0.32, 0.02) * c.g;
    }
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
        case 0: { // fumo: una gobba tonda col rilievo della trama, il sole da una parte e l'ombra dall'altra
            if (d > 1.0) { discard; }
            let q = vec3<f32>(uv * 0.30, age * 0.10) + seed * vec3<f32>(37.1, 13.7, 5.3);
            let n = textureSampleLevel(billow, tile, q, 0.0).r;
            let f = textureSampleLevel(billow, tile, q * 2.7 + vec3<f32>(0.0, -age * 0.14, 0.0), 0.0).g;
            let body = 1.0 - d - (1.0 - n) * 0.62 - (1.0 - f) * mix(0.18, 0.34, age);
            // la faccia girata verso chi guarda, mossa dalle gobbe
            let e = 0.05;
            let nx = textureSampleLevel(billow, tile, q + vec3<f32>(e, 0.0, 0.0), 0.0).r - n;
            let ny = textureSampleLevel(billow, tile, q + vec3<f32>(0.0, e, 0.0), 0.0).r - n;
            let bump = normalize(vec3<f32>(uv - vec2<f32>(nx, ny) * 2.4, sqrt(max(1.0 - d * d, 0.02))));
            let face = (view.world_from_view * vec4<f32>(bump, 0.0)).xyz;
            // come i volumi: tinte piatte, orlo netto, e per sparire si consuma invece di sbiadire
            let rim = body + 0.06 - mix(-0.06, 0.95, pow(age, 1.4)) - (1.0 - min(in.color.a, 1.0)) * 0.16;
            let near = step(0.7, far);
            // davanti agli occhi si consuma: uno sbuffo da solo riempiva lo schermo
            let a = smoothstep(0.0, 0.03, rim - 0.75 * smoothstep(4.5, 1.2, far)) * near;
            if (a <= 0.0) { discard; }
            let side = dot(face, sheet.sun.xyz) * 0.5 + 0.5;
            let lit = 0.42 * step(0.36, side) + 0.58 * step(0.62, side);
            var s = c * (sheet.gold.rgb * lit + sheet.air.rgb * 0.8);
            let hot = abs(extra) * pow(max(1.0 - age, 0.0), 2.0) + (0.55 - n) * step(0.05, abs(extra));
            let own = select(vec3<f32>(3.0, 0.62, 0.05), c / max(max(c.r, max(c.g, c.b)), 0.01) * 2.2, extra < 0.0);
            s = mix(s, own, step(0.62, hot));
            let line = 1.0 - smoothstep(0.035, 0.055, rim);
            let airy = step(in.color.a, 0.85) * step(abs(extra), 0.05);
            let k = a * mix(1.0, 0.62 * (1.0 - age * 0.7), airy);
            o = vec4<f32>(mix(s, s * 0.30, line * (1.0 - airy)) * k, k);
        }
        case 1: { // fuoco: il cuore è chiaro, il bordo si sfilaccia e si fa rosso
            if (d > 1.0) { discard; }
            let q = vec3<f32>(uv * 0.34 + vec2<f32>(0.0, -0.16 * age), age * 0.20) + seed * vec3<f32>(37.1, 13.7, 5.3);
            let n = textureSampleLevel(billow, tile, q, 0.0).r;
            let f = textureSampleLevel(billow, tile, q * 2.9, 0.0).g;
            let body = 1.0 - d - (1.0 - n) * 0.60 - (1.0 - f) * 0.30;
            let cut = mix(-0.16, 0.42, pow(age, 1.1));
            let t = clamp((body - cut) / mix(0.55, 0.95, age) + (f - 0.5) * 0.25, 0.0, 1.0);
            let near = smoothstep(0.30, 1.1, far);
            // tre tinte piatte: orlo cupo, corpo, cuore
            let k = smoothstep(cut + 0.04, cut + 0.07, body) * step(0.6, near) * step(0.1, in.color.a);
            let v = 0.12 + 0.30 * step(0.16, t) + 0.28 * step(0.36, t) + 0.28 * step(0.60, t);
            o = vec4<f32>(heat(v, c) * k, k * mix(0.95, 0.75, v));
        }
        case 2: { // striscia
            let w = 1.0 - abs(uv.y);
            let l = smoothstep(-1.0, 0.7, uv.x) * smoothstep(1.0, 0.75, uv.x);
            let k = w * l * (1.0 - age * age);
            // nasce quasi bianca e spegnendosi si fa cupa, della sua tinta
            let cold = c * c / max(max(c.r, max(c.g, c.b)), 0.01);
            let now = mix(c, cold * 0.8, smoothstep(0.25, 0.9, age));
            glow = mix(now, vec3<f32>(dot(c, vec3<f32>(0.5))), smoothstep(0.45, 0.95, k) * (1.0 - age)) * smoothstep(0.05, 0.6, k);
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
            let k = band * tear * pow(max(1.0 - age, 0.0), 1.3) * in.color.a;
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
            let ember = smoothstep(0.86, 0.99, vein) * smoothstep(0.35, 0.8, body) * pow(max(1.0 - age, 0.0), 22.0) * n;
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
            glow = c * a * pow(max(1.0 - age, 0.0), 24.0) * 1.6;
        }
        case 12: { // fiamma alta
            let h = uv.x * 0.5 + 0.5;
            let x = uv.y / mix(1.0, 0.55, h);
            let n = fbm(vec2<f32>(x * 1.7 + seed * 40.0, h * extra * 0.9 - globals.time * 5.5));
            // a goccia: stretta al piede, larga a un quarto, sfrangiata in cima; il piede sfuma, se no sembra un cono posato
            let wide = mix(0.42, 1.05, smoothstep(0.0, 0.28, h));
            let body = wide - abs(x) + (n - 0.5) * (1.1 + 0.9 * h) - h * h * 0.80;
            let cut = mix(0.22, 1.1, age);
            let root = smoothstep(0.02, 0.24, h + (n - 0.5) * 0.22);
            let a = smoothstep(cut, cut + 0.08, body) * smoothstep(1.0, 0.9, abs(uv.y)) * root;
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
            let live = pow(max(1.0 - k, 0.0), 1.4) * smoothstep(0.7, 2.6, far) * in.color.a;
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
            let edge = smoothstep(0.90, 0.965, r) * smoothstep(1.0, 0.985, r) * pow(max(1.0 - t, 0.0), 1.5) * in.color.a;
            glow = c * (k * 0.42 + edge * 0.9);
            o = vec4<f32>(0.0, 0.0, 0.0, min(k * 0.35 + edge * 0.4, 0.8));
        }
        case 18: { // colonna di fuoco: x sale, y attraversa
            let h = uv.x * 0.5 + 0.5;
            let long = h * extra * 0.5;
            let run = globals.time * 7.0;
            let wide = mix(0.92, 0.60, smoothstep(0.0, 0.22, h)) + 0.05 * sin(long * 2.3 - run * 1.3 + seed * 9.0);
            let n = fbm(vec2<f32>(uv.y * 2.6 + seed * 40.0, long * 1.5 - run));
            let lick = soft(vec2<f32>(uv.y * 8.0 + seed * 17.0, long * 3.6 - run * 1.7));
            // in basso finisce a lingue tonde, non di netto
            let foot_ = max(1.0 - long / 0.60, 0.0);
            let body = wide - abs(uv.y) * (1.0 + 0.6 * foot_) + (n - 0.5) * 0.72 + (lick - 0.5) * 0.34 - foot_ * foot_ * 0.85;
            let cut = age * 1.05;
            let a = smoothstep(cut, cut + 0.05, body) * smoothstep(1.0, 0.94, abs(uv.y)) * smoothstep(1.0, 0.70, h);
            // le fiamme si avvitano salendo
            let round = asin(clamp(uv.y / max(wide, 0.1), -1.0, 1.0));
            let band = fbm(vec2<f32>((long * 0.8 + round * 0.55) * 1.7 - run * 0.8, round * 0.7 + seed * 11.0));
            let t = clamp((body - cut) / 0.85, 0.0, 1.0) * (0.10 + 1.45 * band);
            let line = 1.0 - smoothstep(0.02, 0.10, body - cut);
            let vein = smoothstep(0.45, 0.35, band) * 0.78;
            o = vec4<f32>(mix(heat(t, c), ink, max(line * 0.85, vein)) * a, a * mix(1.0, 0.86, t)) * in.color.a;
        }
        case 19: { // onda che avanza: x di traverso, y in alto
            let h = uv.y * 0.5 + 0.5;
            let x = uv.x * extra;
            let n = fbm(vec2<f32>(x * 1.6 + seed * 40.0, globals.time * 2.6 + seed * 7.0));
            let fine = soft(vec2<f32>(x * 6.5 + seed * 13.0, globals.time * 5.0));
            let top = (0.52 + 0.40 * n + 0.12 * fine) * pow(max(1.0 - uv.x * uv.x, 0.0), 0.40) * (1.0 - age);
            let e = top - h;
            let a = smoothstep(0.0, 0.025, e);
            let line = 1.0 - smoothstep(0.018, 0.060, e);
            // l'acido cola giù in fili e la cresta schiuma
            let drip = fbm(vec2<f32>(x * 5.0 + seed * 23.0, h * 2.4 + globals.time * 2.2));
            let foam = smoothstep(0.24, 0.10, e) * smoothstep(0.40, 0.55, drip);
            let g = vec2<f32>(x * 3.2, h * 4.0 - globals.time * 1.3) + seed * 31.0;
            let hole = distance(fract(g), vec2<f32>(0.5)) - 0.38 * hash(floor(g));
            let bubble = step(0.55, hash(floor(g) + 9.0)) * (1.0 - smoothstep(0.02, 0.07, abs(hole)));
            var s = c * mix(0.16, 0.85, smoothstep(0.0, 0.9, h)) * (0.55 + 0.9 * drip);
            s = mix(s, c * 1.6 + vec3<f32>(0.25, 0.28, 0.10), max(foam, bubble * 0.7));
            o = vec4<f32>(mix(s, ink, line * 0.85) * a, a * 0.96) * in.color.a;
        }
        case 20: { // pozza che ribolle
            let n = fbm(uv * 2.2 + seed * 71.0);
            let dry = smoothstep(0.45, 1.0, age);
            let e = 0.92 - d + (n - 0.5) * 0.75 - dry * 0.75;
            if (e < 0.0) { discard; }
            let line = 1.0 - smoothstep(0.02, 0.09, e);
            let sway = fbm(uv * 3.4 + vec2<f32>(globals.time * 0.35, seed * 20.0));
            let shine = smoothstep(0.62, 0.70, sway);
            var s = c * mix(0.22, 0.60, sway);
            s = s + (c * 0.8 + vec3<f32>(0.22)) * shine * 0.55;
            // bolle che crescono e scoppiano
            let g = uv * 5.0 + seed * 19.0;
            let beat = globals.time * 1.4 + hash(floor(g)) * 7.0;
            let big = fract(beat) * 0.42 * step(0.45, hash(floor(g) + floor(beat)));
            let b = distance(fract(g), vec2<f32>(0.5)) - big;
            s = mix(s, c * 1.7 + vec3<f32>(0.16), (1.0 - smoothstep(0.02, 0.08, abs(b))) * step(0.04, big));
            let a = smoothstep(0.0, 0.03, e) * in.color.a;
            o = vec4<f32>(mix(s, ink, line * 0.80) * a, a * 0.93);
        }
        case 21: { // sciame: ogni casella è un insetto che vibra
            if (d > 1.0) { discard; }
            let many = max(extra, 3.0);
            let g = uv * many + seed * 57.0 + vec2<f32>(sin(globals.time * 3.0 + seed * 40.0), cos(globals.time * 2.3 + seed * 90.0)) * 0.9;
            let id = floor(g);
            let k = hash(id);
            // più fitto in mezzo, sfrangiato ai bordi
            // dietro, il bruno di quelli che non si distinguono
            let mass = smoothstep(0.35, 0.80, puff(uv, seed + floor(globals.time * 8.0) * 0.013, 1.2)) * 0.62 * (1.0 - age);
            let here = step(hash(id + 31.0), (1.10 - d) * 1.8 * (1.0 - age));
            let t = globals.time * (11.0 + 9.0 * k) + k * 60.0;
            let p = fract(g) - 0.5 - vec2<f32>(sin(t), cos(t * 1.31)) * 0.20;
            let turn = k * 6.28 + sin(t * 0.5) * 0.8;
            let q = vec2<f32>(p.x * cos(turn) + p.y * sin(turn), p.y * cos(turn) - p.x * sin(turn));
            let body = 1.0 - length(q / vec2<f32>(0.25, 0.10));
            let wing = 1.0 - length((abs(q) - vec2<f32>(0.02, 0.15)) / vec2<f32>(0.10, 0.17));
            let a = smoothstep(0.0, 0.25, body) * here;
            let w = smoothstep(0.0, 0.2, wing) * (0.35 + 0.30 * sin(t * 9.0)) * (1.0 - a) * here;
            let s = mix(ink, c, smoothstep(0.20, 0.55, body) * (0.55 + 0.75 * k));
            let top = vec4<f32>(s * a + (c * 0.8 + vec3<f32>(0.10)) * w, a + w);
            o = (top + vec4<f32>(c * 0.16 * mass, mass) * (1.0 - top.a)) * in.color.a;
        }
        case 22: { // ala d'uccello o penna: x dal corpo alla punta, y in avanti
            let h = uv.x * 0.5 + 0.5;
            let lead = 0.30 + 0.62 * sin(min(h * 1.9, 1.571)) - 0.75 * h * h * h;
            // le remiganti: dita larghe verso la punta
            let f = abs(fract(h * 6.0) - 0.5) * 2.0;
            let trail = -0.62 - 0.30 * sin(h * 2.6) + 1.15 * h * h * h + (1.0 - f) * mix(0.08, 0.55, h * h);
            let e = min(lead - uv.y, uv.y - trail);
            let a = smoothstep(0.0, 0.06, e) * smoothstep(1.0, 0.97, h);
            if (a < 0.02) { discard; }
            let rib = smoothstep(0.12, 0.0, abs(f - 0.06)) * smoothstep(0.35, -0.2, uv.y);
            let lit = 0.75 + 0.5 * uv.y;
            let line = 1.0 - smoothstep(0.05, 0.16, e);
            let s = mix(c * lit, ink, max(line * 0.8, rib * 0.6));
            o = vec4<f32>(s * a, a) * in.color.a * (1.0 - age);
        }
        case 23: { // corpo d'uccello: x in avanti
            let x = uv.x;
            // becco, testa, petto, coda a ventaglio
            let head = 1.0 - length((uv - vec2<f32>(0.55, 0.05)) / vec2<f32>(0.24, 0.42));
            let beak = min(0.98 - x, (1.0 - (x - 0.6) / 0.4) * 0.20 - abs(uv.y - 0.02)) * step(0.6, x);
            let chest = 1.0 - length((uv - vec2<f32>(0.08, 0.0)) / vec2<f32>(0.62, 0.62));
            let tail = min(0.35 - 0.55 * x - abs(uv.y) - 0.25, x + 0.98) * step(x, -0.2);
            let e = max(max(head, chest) * 0.5, max(beak, tail));
            let a = smoothstep(0.0, 0.05, e);
            if (a < 0.02) { discard; }
            let eye_ = 1.0 - smoothstep(0.05, 0.09, distance(uv * vec2<f32>(1.0, 0.45), vec2<f32>(0.62, 0.05)));
            let s = mix(ink, c * (0.8 + 0.5 * uv.y), smoothstep(0.05, 0.16, e));
            o = vec4<f32>(s * a, a) * in.color.a;
            glow = vec3<f32>(2.6, 0.5, 0.1) * eye_ * a;
        }
        case 24: { // sigillo: un disegno solo su tante piastrelle; seme e calore sono il centro, la trasparenza il raggio
            let big = in.color.a;
            let p = (in.world.xz - vec2<f32>(in.more.x, in.more.y)) / big;
            let r = length(p);
            if (r > 1.04) { discard; }
            let a0 = atan2(p.y, p.x);
            let w = 0.045 / big;
            var k = 1.0 - smoothstep(w * 1.6, w * 2.6, abs(r - 0.965));
            k = max(k, 1.0 - smoothstep(w * 0.6, w * 1.2, abs(r - 0.895)));
            k = max(k, 1.0 - smoothstep(w * 0.8, w * 1.4, abs(r - 0.735)));
            // lettere che girano fra due cerchi
            let turn = a0 / 6.28318 * 28.0 + globals.time * 0.55;
            let id = floor(turn);
            let g = vec2<f32>((fract(turn) - 0.5) * 2.0, (r - 0.815) / 0.060);
            if (abs(g.x) < 0.66 && abs(g.y) < 1.0) {
                let q = vec2<f32>(abs(g.x), g.y);
                let i = i32(hash(vec2<f32>(id, 5.0)) * 4.0);
                var s = 1.0 - smoothstep(0.16, 0.26, abs(q.x - 0.44));
                s = select(s, 1.0 - smoothstep(0.16, 0.26, abs(g.x)), i == 1);
                s = select(s, 1.0 - smoothstep(0.14, 0.24, abs(length(vec2<f32>(q.x, g.y)) - 0.50)), i == 2);
                let bar = 1.0 - smoothstep(0.10, 0.20, abs(g.y - (hash(vec2<f32>(id, 8.0)) - 0.5) * 1.3));
                k = max(k, max(s, bar * step(q.x, 0.6)));
            }
            // stella a otto punte, due quadrati che girano piano
            let spin = globals.time * -0.16;
            for (var i = 0; i < 2; i++) {
                let t = spin + f32(i) * 0.7854;
                let q = abs(vec2<f32>(p.x * cos(t) + p.y * sin(t), p.y * cos(t) - p.x * sin(t)));
                k = max(k, 1.0 - smoothstep(w * 0.7, w * 1.3, abs(max(q.x, q.y) - 0.515)));
            }
            k = max(k, 1.0 - smoothstep(w * 0.8, w * 1.4, abs(r - 0.33)));
            let ray = abs(fract((a0 / 6.28318 - globals.time * 0.03) * 16.0) - 0.5);
            k = max(k, (1.0 - smoothstep(0.10, 0.18, ray)) * step(r, 0.27) * step(0.12, r));
            // si disegna dal centro in fuori, e il fondo tiene un velo di luce
            let open_ = smoothstep(r, r + 0.10, (1.0 - age) * 1.15);
            let beat = 0.86 + 0.14 * sin(globals.time * 2.4 - r * 7.0);
            let veil = 0.10 * smoothstep(1.0, 0.90, r) + 0.10 * smoothstep(0.35, 0.0, r);
            let edge = 1.0 - smoothstep(w * 3.0, w * 6.0, abs(r - 0.965));
            glow = c * (k * 0.95 * beat + veil) * open_;
            // l'ombra sotto le righe le fa leggere anche sull'erba chiara
            o = vec4<f32>(0.0, 0.0, 0.0, clamp(k * 0.75 + edge * 0.30, 0.0, 0.8) * open_);
        }
        case 25: { // bolla di tempesta
            if (d > 1.0) { discard; }
            let z = sqrt(max(1.0 - d * d, 0.0));
            let rim = pow(1.0 - z, 2.6);
            let live = 1.0 - age;
            let t = globals.time;
            // fulmini che strisciano sulla pelle della bolla, davanti e dietro
            let sp = vec2<f32>(atan2(uv.x, z), uv.y);
            let bend = vec2<f32>(fbm(sp * 2.2 + t * 0.9), fbm(sp * 2.2 + 40.0 - t * 0.8)) * 1.3;
            let p1 = sp * 2.6 + bend + vec2<f32>(t * 0.8, floor(t * 9.0) * 3.7);
            let p2 = sp * 4.4 - bend - vec2<f32>(t * 1.1, floor(t * 13.0) * 5.1);
            // divise per la pendenza: dove il rumore è piatto il fulmine non diventa una macchia
            let v1 = thread(p1);
            let v2 = thread(p2);
            let arc_ = (1.0 - smoothstep(0.012, 0.045, v1)) + 0.55 * (1.0 - smoothstep(0.010, 0.040, v2));
            let flare = extra;
            let line = smoothstep(0.950, 0.975, d) * smoothstep(1.0, 0.985, d);
            let cloud_ = fbm(sp * 1.8 + vec2<f32>(t * 0.5, -t * 0.25));
            glow = (c * rim * (0.75 + 0.6 * cloud_) + heat(1.0, c) * arc_ * mix(0.35, 1.0, rim + 0.3) * 0.75 + c * flare * (0.25 + rim)) * live * in.color.a * smoothstep(1.0, 0.985, d);
            o = vec4<f32>(0.0, 0.0, 0.0, clamp(line * 0.85 + rim * 0.35 + arc_ * 0.25, 0.0, 0.9) * live);
        }
        case 26: { // lo spazio rotto come un vetro: x in alto; ogni scheggia o c'è o è già caduta
            let t = globals.time;
            let q = vec2<f32>(uv.y, uv.x * extra * 0.5);
            let tall = extra * 0.5;
            let g = q * 2.7 + seed * 40.0;
            let g0 = floor(g);
            var d1 = 9.0;
            var d2 = 9.0;
            var c1 = vec2<f32>(0.0);
            var c2 = vec2<f32>(0.0);
            for (var i = -1; i <= 1; i++) {
                for (var j = -1; j <= 1; j++) {
                    let id = g0 + vec2<f32>(f32(i), f32(j));
                    let p = id + 0.5 + (vec2<f32>(hash(id), hash(id + 53.0)) - 0.5) * 0.95;
                    let l = distance(g, p);
                    if (l < d1) { d2 = d1; c2 = c1; d1 = l; c1 = p; } else if (l < d2) { d2 = l; c2 = p; }
                }
            }
            let edge = (d2 - d1) * 0.5;
            let round = vec2<f32>(0.66, tall * 0.80);
            let open_ = 1.0 - age;
            let m1 = length((c1 - seed * 40.0) / 2.7 / round) + (hash(floor(c1 * 9.0)) - 0.5) * 0.30;
            let m2 = length((c2 - seed * 40.0) / 2.7 / round) + (hash(floor(c2 * 9.0)) - 0.5) * 0.30;
            let gone = step(m1, open_ * 0.98);
            let next = step(m2, open_ * 0.98);
            let reach = smoothstep(1.55, 0.95, length(q / round) / max(open_, 0.05)) * smoothstep(1.0, 0.90, abs(uv.y)) * smoothstep(1.0, 0.93, abs(uv.x));
            // il bordo del buco arde, le crepe attorno sono fili
            let rim = (1.0 - smoothstep(0.030, 0.085, edge)) * abs(gone - next);
            let line = (1.0 - smoothstep(0.012, 0.035, edge)) * (1.0 - gone) * (1.0 - next) * reach;
            // dentro: buio, nebbia viola che gira e stelle che scappano verso il fondo
            let r = length(q);
            let turn = atan2(q.y, q.x) + 1.6 / (r + 0.35) + t * 1.1;
            let sw = vec2<f32>(cos(turn), sin(turn)) * r;
            let mist = fbm(sw * 2.6 + seed * 9.0);
            let deep = 1.0 / (r + 0.25);
            let star = smoothstep(0.90, 0.98, soft(vec2<f32>(atan2(q.y, q.x) * 7.0, deep * 5.0 + t * 7.0)));
            let sky = vec3<f32>(0.006, 0.008, 0.035) + vec3<f32>(0.55, 0.16, 1.25) * smoothstep(0.46, 0.78, mist) + vec3<f32>(0.10, 0.50, 1.30) * smoothstep(0.56, 0.90, fbm(sw * 4.1 + 31.0));
            let glass = (1.0 - gone) * reach * (0.05 + 0.22 * hash(floor(c1 * 9.0) + 3.0));
            o = vec4<f32>(sky * gone, max(gone, max(rim * 0.9, line * 0.75))) * in.color.a;
            glow = (heat(1.0, c) * rim * 0.95 + c * star * 1.5 * gone + heat(0.8, c) * line * 0.75 + c * glass * 0.35) * in.color.a;
        }
        case 27: { // sangue che scorre in un filo: x è il verso
            let x = (uv.x + 1.0) * extra * 0.5;
            let run = x * 0.55 - globals.time * 7.0;
            let lump = soft(vec2<f32>(run, seed * 90.0));
            let sway = (soft(vec2<f32>(run * 0.5, seed * 50.0 + 7.0)) - 0.5) * 0.7;
            let ends = pow(max(1.0 - uv.x * uv.x * uv.x * uv.x, 0.0), 0.5);
            let e = (0.16 + 0.42 * lump * lump) * ends * (1.0 - age) - abs(uv.y - sway * (1.0 - uv.x * uv.x));
            let a = smoothstep(0.0, 0.05, e);
            if (a < 0.02) { discard; }
            let line = 1.0 - smoothstep(0.05, 0.13, e);
            let wet = smoothstep(0.10, 0.02, abs(uv.y - sway * (1.0 - uv.x * uv.x) - 0.10)) * smoothstep(0.45, 0.65, lump);
            o = vec4<f32>((mix(c, ink, line * 0.8) + vec3<f32>(0.24, 0.12, 0.11) * wet) * a, a) * in.color.a;
        }
        case 28: { // rovo: x dalla radice alla punta, l'età è quanto manca ancora
            let h = uv.x * 0.5 + 0.5;
            let x = h * extra * 0.5;
            let left_ = 1.0 - age - h;
            if (left_ < 0.0) { discard; }
            let thin = min(left_ * 3.0, 1.0);
            let bend = (soft(vec2<f32>(x * 0.9, seed * 77.0)) - 0.5) * 0.30;
            let y = uv.y - bend * sin(h * 3.1416);
            let stem = 0.26 * thin - abs(y);
            // spine alternate, curve all'indietro
            let g = x * 1.15 + select(0.0, 0.5, y < 0.0) + seed * 7.0;
            let f = fract(g);
            let spine = (0.95 * thin) * (1.0 - f * 1.9) - abs(y) ;
            let thorn = min(spine, f * 1.6 - max(abs(y) - 0.2, 0.0) * 0.45) * 0.55;
            let e = max(stem, select(-1.0, thorn, f < 0.52));
            let a = smoothstep(0.0, 0.05, e);
            if (a < 0.02) { discard; }
            let line = 1.0 - smoothstep(0.05, 0.13, e);
            let bark = soft(vec2<f32>(x * 2.0, y * 12.0 + seed * 9.0));
            let lit = 0.55 + 0.6 * bark + 0.7 * smoothstep(0.0, 0.22, y) * step(abs(y), 0.26);
            let red = smoothstep(0.35, 0.95, abs(y)) * 1.0;
            o = vec4<f32>(mix(mix(c * lit, vec3<f32>(0.30, 0.05, 0.10), red), ink, line * 0.75) * a, a) * in.color.a;
        }
        case 29: { // lancia di luce: x è il verso
            let x = (uv.x + 1.0) * extra * 0.5;
            let tip = clamp((1.0 - uv.x) * extra * 0.32, 0.0, 1.0);
            let root = smoothstep(0.0, 0.8, x);
            let run = globals.time * 26.0;
            let n = fbm(vec2<f32>(x * 0.45 - run, uv.y * 1.3 + seed * 30.0));
            let fine = soft(vec2<f32>(x * 1.7 - run * 1.6, uv.y * 7.0));
            let wide = sqrt(root) * sqrt(tip) * (1.0 - age);
            let y = abs(uv.y);
            let body = wide * (0.50 + 0.22 * n + 0.10 * fine) - y;
            // due nastri che le si avvitano attorno
            var wrap = 0.0;
            for (var i = 0; i < 2; i++) {
                let w = x * 1.25 - globals.time * 21.0 + f32(i) * 3.1416;
                let front = 0.35 + 0.65 * smoothstep(-0.4, 0.5, cos(w));
                wrap = max(wrap, (1.0 - smoothstep(0.030, 0.070, abs(uv.y - sin(w) * wide * 0.80))) * front);
            }
            let a = smoothstep(0.0, 0.03, body);
            let t = clamp(body / max(wide * 0.45, 0.02), 0.0, 1.0);
            let line = 1.0 - smoothstep(0.03, 0.10, body);
            let halo = pow(max(1.0 - y, 0.0), 2.2) * wide;
            var s = heat(0.22 + 0.80 * t * (0.72 + 0.45 * n), c);
            s = mix(s, ink, line * 0.70);
            o = vec4<f32>(s * a, a) * in.color.a;
            glow = (c * halo * 0.40 + heat(0.9, c) * wrap * 0.9 * step(0.02, wide)) * in.color.a * (1.0 - a * 0.7);
            o.a = max(o.a, wrap * 0.5 * step(0.02, wide) * in.color.a);
        }
        case 30: { // luce che scende dal cielo: x in alto
            let h = uv.x * 0.5 + 0.5;
            let side = 1.0 - smoothstep(0.55, 1.0, abs(uv.y));
            let ray = soft(vec2<f32>(uv.y * 5.0 + seed * 30.0, globals.time * 0.35)) * 0.6 + soft(vec2<f32>(uv.y * 13.0, globals.time * 0.5 + 9.0)) * 0.4;
            let k = side * smoothstep(0.30, 0.75, ray) * smoothstep(1.0, 0.15, h) * (1.0 - age) * in.color.a * smoothstep(1.5, 5.0, far);
            glow = c * k;
            o = vec4<f32>(0.0, 0.0, 0.0, 0.10 * k);
        }
        case 31: { // ombra della Mano che scende: il colore porta verso delle dita, misura e quanto è vicina
            let w = in.world.xz - vec2<f32>(in.more.x, in.more.y);
            let k = in.color.a;
            // da lontano è più larga e sfocata
            let p = vec2<f32>(-w.x * in.color.y + w.y * in.color.x, -dot(w, in.color.xy)) / (in.color.z * mix(1.45, 1.0, k));
            let e = print(p) * in.color.z;
            let blur = mix(1.6, 0.10, k);
            let a = (1.0 - smoothstep(-blur, blur, e)) * mix(0.34, 0.80, k) * (1.0 - age);
            // l'orlo si accende quando sta per arrivare
            let edge = (1.0 - smoothstep(0.05, 0.16 + blur * 0.5, abs(e))) * k * k * (0.75 + 0.25 * sin(globals.time * 26.0));
            glow = vec3<f32>(3.0, 1.75, 0.55) * edge * (1.0 - age);
            o = vec4<f32>(vec3<f32>(0.035, 0.022, 0.030) * a, a);
        }
        case 32: { // lampo: tanti raggi sottili e disuguali attorno a un cuore accecante
            let a_ = atan2(uv.y, uv.x) / 6.2832 + 0.5;
            let r = d;
            if (r > 1.0) { discard; }
            // due giri di raggi, larghi e fini, ognuno lungo a modo suo
            let k1 = a_ * 13.0 + seed * 7.0; let k2 = a_ * 29.0 + seed * 17.0;
            let l1 = 0.45 + 0.55 * hash(vec2<f32>(floor(k1) % 13.0, seed * 31.0));
            let l2 = 0.25 + 0.55 * hash(vec2<f32>(floor(k2) % 29.0, seed * 53.0));
            let w1 = (1.0 - abs(fract(k1) * 2.0 - 1.0)) - r / l1 * 0.9;
            let w2 = (1.0 - abs(fract(k2) * 2.0 - 1.0)) - r / l2 * 0.9;
            let ray = max(smoothstep(0.0, 0.25, w1) * (1.0 - r / l1), smoothstep(0.0, 0.3, w2) * (1.0 - r / l2) * 0.8);
            let core = exp(-r * r * 26.0) * 1.6 + exp(-r * 4.5) * 0.55 * (1.0 - r);
            let v = (max(ray, 0.0) + core) * (1.0 - age * age);
            o = vec4<f32>(mix(c, vec3<f32>(max(c.r, max(c.g, c.b))), min(core, 1.0) * 0.6) * v, 0.0);
        }
        case 33: { // bolla d'acido, si tende prima di scoppiare
            let wob = 1.0 + 0.05 * sin(atan2(uv.y, uv.x) * 3.0 + globals.time * 13.0 + seed * 9.0);
            let r = d * 1.06 * wob;
            if (r > 1.0) { discard; }
            let e = 1.0 - r;
            let line = 1.0 - smoothstep(0.05, 0.12, e);
            let rim = smoothstep(0.45, 0.08, e);
            let shine = smoothstep(0.20, 0.10, distance(uv, vec2<f32>(-0.36, 0.42))) + 0.6 * smoothstep(0.10, 0.04, distance(uv, vec2<f32>(0.30, -0.40)));
            let s = mix(c * (0.45 + 0.9 * rim), vec3<f32>(1.5, 1.8, 0.4), smoothstep(0.6, 1.0, age) * 0.7) + vec3<f32>(1.1) * shine;
            let a = smoothstep(0.0, 0.04, e);
            o = vec4<f32>(mix(s, ink, line * 0.88), 1.0) * a * mix(0.72, 1.0, max(rim, line));
        }
        case 34: { // spaccatura rovente: x è il verso, si raffredda con l'età
            let x = uv.x * extra;
            let way = jag(x * 1.1 + seed * 30.0, seed * 77.0) * 0.55 + jag(x * 3.1, seed * 31.0 + 5.0) * 0.28;
            let gap = (0.20 + 0.30 * soft(vec2<f32>(x * 1.6, seed * 50.0))) * pow(max(1.0 - uv.x * uv.x, 0.0), 0.5) * (1.0 - 0.35 * age);
            let e = gap - abs(uv.y - way * (1.0 - uv.x * uv.x * 0.5));
            let near_ = smoothstep(-0.42, 0.0, e) * smoothstep(1.0, 0.7, abs(uv.y));
            let in_ = smoothstep(0.0, 0.05, e);
            let flow = fbm(vec2<f32>(x * 1.8 + globals.time * 0.9, uv.y * 3.0 + seed * 9.0));
            let hot = pow(max(1.0 - age, 0.0), 1.6);
            let line = 1.0 - smoothstep(0.02, 0.10, e);
            let lava = heat(clamp((0.35 + 0.75 * flow) * (0.35 + 0.75 * hot) + e * 0.6, 0.0, 1.0), c) * hot;
            o = vec4<f32>(mix(lava, ink, line * 0.8) * in_, max(in_, near_ * 0.55) * (1.0 - smoothstep(0.85, 1.0, age)));
            glow = c * near_ * (1.0 - in_) * 0.45 * hot;
        }
        case 35: { // scheggia di vetro che gira
            let flip = cos(age * (13.0 + 9.0 * seed) + seed * 40.0);
            let p = vec2<f32>(uv.x, uv.y / max(abs(flip), 0.12));
            let a1 = seed * 6.28;
            var e = 0.62 - dot(p, vec2<f32>(cos(a1), sin(a1)));
            e = min(e, (0.30 + 0.35 * hash(vec2<f32>(seed * 991.0, 1.0))) - dot(p, vec2<f32>(cos(a1 + 1.9), sin(a1 + 1.9))));
            e = min(e, (0.26 + 0.40 * hash(vec2<f32>(seed * 991.0, 2.0))) - dot(p, vec2<f32>(cos(a1 + 4.1), sin(a1 + 4.1))));
            e = min(e, 0.95 - max(abs(p.x), abs(p.y)));
            if (e < 0.0) { discard; }
            // davanti agli occhi sparisce, o copre tutto
            let live = (1.0 - smoothstep(0.70, 1.0, age)) * smoothstep(1.6, 4.2, far);
            let rim = 1.0 - smoothstep(0.04, 0.13, e);
            // ogni tanto prende la luce in pieno
            let flash_ = smoothstep(0.86, 1.0, abs(flip));
            o = vec4<f32>(vec3<f32>(0.05, 0.10, 0.24) * (1.0 - rim), 0.82) * live;
            glow = (heat(0.9, c) * rim * 0.75 + c * flash_ * 0.8 + c * 0.10) * live;
        }
        case 37: { // lingua di fuoco: nasce chiara e liscia, invecchiando si arriccia, si scurisce e si strappa
            if (d > 1.0) { discard; }
            let q = vec3<f32>(uv.x * 0.26 - age * 0.55, uv.y * 0.34, age * 0.22) + seed * vec3<f32>(37.1, 13.7, 5.3);
            let n = textureSampleLevel(billow, tile, q, 0.0).r;
            let f = textureSampleLevel(billow, tile, q * 2.9, 0.0).g;
            let tail = 1.0 + 0.45 * max(-uv.x, 0.0);
            let body = 1.0 - length(vec2<f32>(uv.x, uv.y * tail)) - (1.0 - n) * 0.62 - (1.0 - f) * 0.34 * (0.35 + age);
            let cut = mix(-0.30, 0.46, pow(age, 1.5));
            let k = smoothstep(cut, cut + 0.03, body);
            if (k <= 0.0) { discard; }
            let t = clamp((body - cut) / 0.6, 0.0, 1.0);
            if (in.color.a < 0.9) {
                // vapore: due tinte piatte, senza segno nero, e si dirada
                let lit = 0.55 + 0.45 * step(0.34, t + uv.y * 0.25);
                let thin = k * in.color.a * (1.0 - age);
                o = vec4<f32>(c * (sheet.gold.rgb * 0.45 + sheet.air.rgb) * lit * thin, thin);
                break;
            }
            let warm = 1.0 - smoothstep(0.02, 0.50, age);
            let w = t * 0.62 + warm * 0.36 + (f - 0.5) * 0.34;
            let v = 0.10 + 0.28 * step(0.22, w) + 0.26 * step(0.46, w) + 0.30 * step(0.80, w);
            // il segno scuro solo sulle lingue vecchie: dentro il getto farebbe un cavolfiore
            let line = (1.0 - smoothstep(0.02, 0.055, body - cut)) * smoothstep(0.35, 0.60, age);
            o = vec4<f32>(mix(heat(v, c), c * c * 0.05, line * 0.85) * k, k);
        }
        case 36: { // penna: x dal calamo alla punta, il vessillo più largo da una parte e con qualche barba staccata
            let h = uv.x * 0.5 + 0.5;
            let mid = 0.10 * sin(h * 2.6 + seed * 2.0);
            let y = uv.y - mid;
            let side = select(0.20, 0.30, y > 0.0);
            let vane = side * smoothstep(0.10, 0.34, h) * sqrt(max(1.0 - h * h * h * h, 0.0));
            let barb = (h - abs(y) * 0.9) * 9.0 + seed * 9.0;
            let gap = step(0.80, hash(vec2<f32>(floor(barb), seed + step(0.0, y)))) * smoothstep(0.3, 1.0, abs(y) / max(vane, 0.01));
            let quill = 0.022 * step(0.01, h);
            let e = max(vane - abs(y) - gap * 0.12, quill - abs(y));
            let a = smoothstep(0.0, 0.012, e) * (1.0 - smoothstep(0.80, 1.0, age)) * smoothstep(1.4, 3.0, far);
            if (a < 0.02) { discard; }
            let lit = select(0.62, 1.0, y > 0.0) * (0.85 + 0.25 * sheet.gold.r / max(sheet.gold.r + 0.5, 0.1));
            let line = max(1.0 - smoothstep(0.018, 0.034, e), 0.45 * step(abs(y), 0.014));
            o = vec4<f32>(mix(c * lit, ink, line) * a, a);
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
    return vec4<f32>(min(rgb, vec3<f32>(600.0)), o.a);
}
