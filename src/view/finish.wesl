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
    // x effetto, y secondi, z quanto sei ferito, w fov in altezza
    fx: vec4<f32>,
    // scossoni dell'immagine: x y dove sullo schermo, z raggio in altezze di schermo, w età in sessantaquattresimi più mezza forza
    waves: array<vec4<f32>, 12>,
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

// L'immagine finita in un punto: contorno e toni compresi.
fn picture(uv: vec2<f32>) -> vec3<f32> {
    let size = vec2<f32>(textureDimensions(img));
    let raw = textureSampleLevel(img, smp, uv, 0.0);
    var c = raw.rgb;
    if (fin.dial.x > 0.0) {
        // il tratto si gonfia e si assottiglia come fatto a pennello
        let hand = 0.55 + 0.9 * soft(uv * size / 46.0);
        let px = vec2<f32>(1.0) / size * (size.y / 900.0) * fin.dial.x * hand;
        var d = far(uv);
        if (d > 0.0) {
            // sul bordo il pixel mescola vicino e lontano: conta come vicino, o resta un filo chiaro nel tratto
            let e = vec2<f32>(1.0) / size;
            let u = vec4<f32>(far(uv + vec2<f32>(e.x, 0.0)), far(uv - vec2<f32>(e.x, 0.0)), far(uv + vec2<f32>(0.0, e.y)), far(uv - vec2<f32>(0.0, e.y)));
            let least = min(min(u.x, u.y), min(u.z, u.w));
            let most = max(max(u.x, u.y), max(u.z, u.w));
            if (least > 0.0 && most - least > 0.05 * d + 0.004 * d * d) { d = min(d, least); }
            var line = 0.0;
            // otto coppie di punti opposti su due raggi: quante vedono un salto dà un bordo morbido
            for (var k = 0; k < 8; k++) {
                let t = f32(k) * 0.3927;
                let o = vec2<f32>(cos(t), sin(t)) * select(1.0, 0.5, k % 2 == 1);
                let a = far(uv + o * px);
                let b = far(uv - o * px);
                if (a < 0.0 || b < 0.0) { continue; }
                // l'inclinazione della superficie non conta, conta il salto
                line += smoothstep(0.018, 0.060, abs(a + b - 2.0 * d) / d);
            }
            line = smoothstep(0.08, 0.62, line / 8.0);
            // lontano il tratto si perde
            let near = 1.0 - smoothstep(40.0, 180.0, d);
            c = mix(c, fin.ink.rgb, line * fin.ink.a * mix(0.35, 1.0, near));
        }
    }
    return toned(c, uv, size);
}
fn toned(seen: vec3<f32>, uv: vec2<f32>, size: vec2<f32>) -> vec3<f32> {
    var c = seen;
    // contrasto attorno al grigio medio, poi ombre e luci tinte in modo diverso
    let grey = 0.18;
    let l0 = max(dot(c, vec3<f32>(0.2126, 0.7152, 0.0722)), 0.00001);
    c *= pow(l0 / grey, fin.low.w - 1.0);
    let l = max(dot(c, vec3<f32>(0.2126, 0.7152, 0.0722)), 0.00001);
    c = max(mix(vec3<f32>(l), c, fin.high.w), vec3<f32>(0.0));
    c *= mix(fin.low.rgb, fin.high.rgb, smoothstep(0.02, 0.9, l));
    let q = uv - 0.5;
    c *= 1.0 - fin.dial.y * smoothstep(0.18, 0.62, dot(q, q) * 1.6);
    c *= 1.0 + (hash(uv * size) - 0.5) * fin.dial.z;
    return c;
}

fn lum(c: vec3<f32>) -> f32 { return dot(c, vec3<f32>(0.2126, 0.7152, 0.0722)); }
// Media vera di un quadretto, sedici prese: così non sfarfalla quando ti muovi.
fn block(mid: vec2<f32>, wide: f32, size: vec2<f32>) -> vec3<f32> {
    var sum = vec3<f32>(0.0);
    for (var k = 0; k < 16; k++) {
        let o = (vec2<f32>(f32(k % 4), f32(k / 4)) - 1.5) * 0.25 * wide;
        // un puntino accecante non deve accendere tutto il quadro
        sum += min(textureSampleLevel(img, smp, (mid + o) / size, 0.0).rgb, vec3<f32>(4.0));
    }
    return toned(sum / 16.0, mid / size, size);
}
// Quanto trema l'immagine lì: x forza, yz verso in cui spinge, w raggio dello scossone più largo.
fn quake(uv: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    var sum = 0.0;
    var room = fin.fx.z * 0.2;
    var push = vec2<f32>(0.0);
    let wide = vec2<f32>(size.x / size.y, 1.0);
    for (var k = 0; k < 12; k++) {
        let w = fin.waves[k];
        if (w.w <= 0.0) { continue; }
        let d = (uv - w.xy) * wide;
        let r = length(d) / max(w.z, 0.001);
        // un fronte che si allarga: dentro torna subito pulito, fuori si sfrangia
        let age = floor(w.w) / 64.0;
        let hollow = mix(1.0, smoothstep(0.25, 0.8, r), min(age * 1.6, 1.0));
        let f = fract(w.w) * 2.0 * (1.0 - smoothstep(0.35, 1.15, r)) * (0.6 + 0.7 * smoothstep(0.1, 0.6, r)) * hollow;
        sum += f;
        if (f > 0.05) { room = max(room, w.z); }
        push += d / max(length(d), 0.001) * f;
    }
    // ferito: i bordi cedono
    let q = (uv - 0.5) * 2.0;
    let rim = smoothstep(0.75, 1.35, length(q * vec2<f32>(0.95, 1.0))) * fin.fx.z;
    return vec4<f32>(min(sum + rim * 0.8, 1.6), push, room);
}
// Mosaico vivo: quadri grandi che si dividono finché lì l'immagine è tranquilla. Restituisce centro e lato.
fn mosaic(p: vec2<f32>, size: vec2<f32>, floor_size: f32) -> vec4<f32> {
    let unit = size.y / 900.0;
    var side = 64.0 * unit;
    let beat = floor(fin.fx.y * 14.0);
    for (var k = 0; k < 5; k++) {
        let cell = floor(p / side);
        let mid = (cell + 0.5) * side;
        let q = quake(mid / size, size);
        let need = f32(4 - k) * 0.18 + 0.30;
        // un colpo piccolo fa quadri piccoli: la ferita sotto si deve vedere
        if (side < q.w * size.y * 0.32 && q.x * (0.15 + 1.35 * hash(cell + beat * 13.0 + f32(k) * 71.0)) > need) { return vec4<f32>(mid, side, q.x); }
        side *= 0.5;
        if (side < floor_size * unit) { break; }
    }
    return vec4<f32>(p, 0.0, 0.0);
}
fn near(uv: vec2<f32>) -> f32 {
    let a = textureSampleLevel(img, smp, uv, 0.0).a;
    return select(a - 2.0, 9.0, a <= 1.001);
}
fn bayer(p: vec2<f32>) -> f32 {
    let q = vec2<u32>(p) % vec2<u32>(4u);
    let m = array<f32, 16>(0.0, 8.0, 2.0, 10.0, 12.0, 4.0, 14.0, 6.0, 3.0, 11.0, 1.0, 9.0, 15.0, 7.0, 13.0, 5.0);
    return (m[q.y * 4u + q.x] + 0.5) / 16.0;
}
// Riduce i toni come li vede l'occhio, con la trama a scacchi tra un gradino e l'altro.
fn few(c: vec3<f32>, cell: vec2<f32>, steps: f32) -> vec3<f32> {
    let l = max(lum(c), 0.0001);
    let v = pow(l / (l + 0.35), 0.5) * steps;
    let q = (floor(v) + step(0.32 + 0.36 * bayer(cell), fract(v))) / steps;
    let back = min(q * q, 0.97);
    return c * (0.35 * back / (1.0 - back)) / l;
}
// Scoppio: i quadri si spostano e qualcuno, piccolo, cambia colore.
fn shatter(p: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let m = mosaic(p, size, 6.0);
    if (m.z <= 0.0) { return vec4<f32>(0.0); }
    let q = quake(m.xy / size, size);
    let id = floor(m.xy / m.z);
    let throwing = (0.35 + 1.3 * hash(id + 3.0)) * m.z * 0.6;
    let source = clamp(m.xy - q.yz * throwing, vec2<f32>(1.0), size - 1.0);
    var c = block(source, m.z, size);
    // qualche quadro va in negativo di colore, pochi e per un attimo
    let odd = hash(id + floor(fin.fx.y * 14.0) * 5.0 + 19.0);
    c = mix(c, c.gbr, step(0.90, odd) * step(m.z, 17.0 * size.y / 900.0) * min(q.x, 1.0));
    return vec4<f32>(c * (0.8 + 0.4 * hash(id + 41.0)), 1.0);
}

@fragment
fn fragment(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let size = vec2<f32>(textureDimensions(img));
    let unit = size.y / 900.0;
    let p = in.uv * size;
    let kind = i32(fin.fx.x + 0.5);
    var c: vec3<f32>;
    if (kind == 1) {
        // pixel fissi: schermo a 225 righe, pochi toni
        let hit = mosaic(p, size, 8.0);
        let side = max(4.0 * unit, hit.z);
        let cell = floor(p / side);
        c = few(block((cell + 0.5) * side, side, size), cell, 11.0);
    } else if (kind == 2) {
        // immagine pulita, si rompe solo dove succede qualcosa
        let s = shatter(p, size);
        c = select(picture(in.uv), s.rgb, s.a > 0.0);
    } else if (kind == 3) {
        // vicino è nitido, lontano il mondo è ancora a bassa risoluzione
        let s = shatter(p, size);
        if (s.a > 0.0) { c = s.rgb; } else {
            var side = 16.0 * unit;
            c = picture(in.uv);
            for (var k = 0; k < 3; k++) {
                let cell = floor(p / side);
                let mid = (cell + 0.5) * side;
                // conta il punto più vicino del quadro: niente quadri a cavallo di chi ti sta davanti
                var d = near(in.uv);
                for (var j = 0; j < 9; j++) {
                    let at = vec2<f32>(f32(j % 3) - 1.0, f32(j / 3) - 1.0) * side * 0.45;
                    d = min(d, near((mid + at) / size));
                }
                // il gradino cambia quadro per quadro, così il confine è sgranato
                let start = array<f32, 3>(90.0, 38.0, 17.0)[k] * (0.85 + 0.35 * hash(cell + 7.0));
                if (d > start) { c = block(mid, side, size); break; }
                side *= 0.5;
            }
        }
    } else if (kind == 4) {
        // retino: punti grandi quanto la luce, inclinati; negli scoppi si gonfiano
        let q = quake(in.uv, size);
        let pitch = 6.0 * unit;
        let turn = mat2x2<f32>(0.891, 0.454, -0.454, 0.891);
        let g = turn * p / pitch;
        let cell = floor(g);
        let mid = (transpose(turn) * (cell + 0.5)) * pitch;
        let here = picture(mid / size);
        let l = lum(here);
        let v = pow(l / (l + 0.30), 0.5);
        let r = length(fract(g) - 0.5);
        let dot_size = 0.12 + 0.62 * v * (1.0 - 0.45 * min(q.x, 1.0));
        let on = 1.0 - smoothstep(dot_size - 0.7 / pitch, dot_size + 0.7 / pitch, r);
        // sotto i punti resta l'immagine scura: forme e bersagli si leggono sempre
        let under = picture(in.uv);
        c = mix(under * (0.42 - 0.3 * min(q.x, 1.0)), here * 1.35, on);
    } else if (kind == 5) {
        // scie: le luci colano in colonne di pixel, molto dove c'è uno scoppio
        let col = 3.0 * unit;
        let cell = floor(p / col);
        let x = (cell.x + 0.5) * col;
        let q = quake(vec2<f32>(x, p.y) / size, size);
        let odd = hash(vec2<f32>(cell.x, floor(fin.fx.y * 9.0) * step(0.05, q.x)));
        let reach = (6.0 + 26.0 * odd + 190.0 * min(q.x, 1.0) * odd) * unit;
        c = picture(in.uv);
        let own = lum(c);
        var best = 0.0;
        for (var k = 1; k <= 14; k++) {
            let y = floor((p.y + reach * f32(k) / 14.0) / col + 0.5) * col;
            if (y >= size.y) { break; }
            let s = max(textureSampleLevel(img, smp, vec2<f32>(x, y) / size, 0.0).rgb, vec3<f32>(0.0));
            let l = lum(s) * (1.0 - 0.75 * f32(k) / 14.0);
            // parte solo da ciò che è acceso
            if (l > mix(3.0, 0.35, min(q.x * 2.0, 1.0)) && l > own * 1.25 && l > best) { best = l; c = s * (1.0 - 0.55 * f32(k) / 14.0); }
        }
        let s = shatter(p, size);
        c = mix(c, s.rgb, s.a * step(0.72, hash(cell + 9.0)));
    } else {
        c = picture(in.uv);
    }
    return vec4<f32>(c, 1.0);
}
