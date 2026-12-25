// Pixel art dipinta: niente luce sfumata. Ogni cubetto ha una riga della tavolozza e un tono già dipinto;
// sole e ombra spostano il tono di un gradino intero.
import bevy_pbr::render::{
    forward_io::VertexOutput,
    mesh_view_bindings as view_bindings,
    shadows::fetch_directional_shadow,
};

struct Paint {
    ramps: array<vec4<f32>, 144>,
    // dal basso all'alto
    sky: array<vec4<f32>, 4>,
    // xyz posizione del lampo, w raggio
    flash: vec4<f32>,
    // x: grado di fusione, 0 pixel e 1 superficie unica
    mode: vec4<f32>,
}
@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> paint: Paint;

fn hash(p: vec2<f32>) -> f32 {
    let q = vec2<u32>(vec2<i32>(floor(p)) + vec2<i32>(100000));
    var h = (q.x * 374761393u) ^ (q.y * 668265263u);
    h = (h ^ (h >> 13u)) * 1274126177u;
    h = h ^ (h >> 16u);
    return f32(h & 65535u) / 65535.0;
}
fn noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = smoothstep(vec2<f32>(0.0), vec2<f32>(1.0), p - i);
    let a = mix(hash(i), hash(i + vec2<f32>(1.0, 0.0)), f.x);
    let b = mix(hash(i + vec2<f32>(0.0, 1.0)), hash(i + vec2<f32>(1.0, 1.0)), f.x);
    return mix(a, b, f.y);
}

fn hash3(p: vec3<f32>) -> f32 {
    let q = vec3<u32>(vec3<i32>(p) + vec3<i32>(100000));
    var h = (q.x * 374761393u) ^ (q.y * 668265263u) ^ (q.z * 2147483647u);
    h = (h ^ (h >> 13u)) * 1274126177u;
    h = h ^ (h >> 16u);
    return f32(h & 65535u) / 65535.0;
}
fn noise3(p: vec3<f32>) -> f32 {
    let i = floor(p);
    let f = smoothstep(vec3<f32>(0.0), vec3<f32>(1.0), p - i);
    let o = vec2<f32>(0.0, 1.0);
    let a = mix(mix(hash3(i), hash3(i + o.yxx), f.x), mix(hash3(i + o.xyx), hash3(i + o.yyx), f.x), f.y);
    let b = mix(mix(hash3(i + o.xxy), hash3(i + o.yxy), f.x), mix(hash3(i + o.xyy), hash3(i + o.yyy), f.x), f.y);
    return mix(a, b, f.z);
}

// Toni della tavolozza mescolati: più è alta la fusione, più il passaggio è morbido.
fn tone(row: f32, level: f32) -> vec3<f32> {
    let x = clamp(level - 0.5, 0.0, 5.0);
    let i = min(floor(x), 4.0);
    let w = mix(0.22, 0.5, paint.mode.x * 2.0 - 1.0);
    let f = smoothstep(0.5 - w, 0.5 + w, x - i);
    let k = u32(row + 0.5) * 6u + u32(i);
    return mix(paint.ramps[k].rgb, paint.ramps[k + 1u].rgb, f);
}

// Rilievo vero del terreno, solo per la luce: dune e crateri con orlo rialzato.
fn bowl(p: vec2<f32>, cell: f32, seed: f32) -> f32 {
    let id = floor(p / cell);
    if (hash(id + seed) < 0.45) { return 0.0; }
    let r = cell * (0.09 + 0.14 * hash(id + seed + 3.0));
    let ctr = (id + 0.3 + 0.4 * vec2<f32>(hash(id + seed + 5.0), hash(id + seed + 9.0))) * cell;
    let l = length(p - ctr) / r;
    if (l > 1.4) { return 0.0; }
    let rim = max(1.0 - abs(l - 1.0) / 0.4, 0.0);
    return r * (0.16 * rim * rim * (3.0 - 2.0 * rim) - 0.30 * smoothstep(1.0, 0.2, l));
}
fn relief(p: vec2<f32>, near: f32) -> f32 {
    return noise(p * 0.35) * 0.5 + noise(vec2<f32>(p.x * 1.1 + p.y * 0.8, (p.y - p.x) * 3.0)) * 0.035 * near
        + noise(p * 9.0) * 0.012 * near + bowl(p, 9.0, 0.0) + bowl(p + 40.0, 2.7, 50.0) * near;
}

fn fused(in: VertexOutput, dist: f32, px: f32, sun: vec3<f32>) -> vec3<f32> {
    let p = in.world_position.xyz;
    let v = normalize(view_bindings::view.world_position - p);
    let size = in.color.a;
    let row = in.color.r;
    var level = in.color.g;
    var n = normalize(in.world_normal);
    let ground = size == 0.0;

    if (ground) {
        let near = clamp(1.3 - dist / 22.0, 0.0, 1.0);
        let e = max(0.03, px * 1.5);
        let h = relief(p.xz, near);
        n = normalize(vec3<f32>(h - relief(p.xz + vec2<f32>(e, 0.0), near), e, h - relief(p.xz + vec2<f32>(0.0, e), near)));
        level = 3.1 + (noise(p.xz * 0.45) - 0.5) * 0.9 + (noise(p.xz * 22.0) - 0.5) * 0.9 * near * clamp(0.045 / px - 0.5, 0.0, 1.0);
    } else {
        // pennellate nello spazio del pezzo: strati orizzontali larghi e grana fine
        let q = vec3<f32>(in.uv, in.uv_b.x) * (0.04 / size);
        let far = clamp(0.017 * size / 0.04 / px - 0.6, 0.0, 1.0);
        level += (noise3(q * vec3<f32>(14.0, 55.0, 14.0)) - 0.5) * 1.1 * far;
        level += (noise3(q * 85.0) - 0.5) * 0.7 * clamp(0.012 * size / 0.04 / px - 0.6, 0.0, 1.0);
    }

    let ndv = max(dot(n, v), 0.0);
    if (level > 8.0) {
        // brilla: più chiaro al centro, più saturo ai bordi
        return tone(row, level - 10.0 + ndv * 1.6 - 0.5);
    }
    let view_z = dot(vec4<f32>(
        view_bindings::view.view_from_world[0].z,
        view_bindings::view.view_from_world[1].z,
        view_bindings::view.view_from_world[2].z,
        view_bindings::view.view_from_world[3].z), in.world_position);
    let lift = vec4<f32>(n * size * 0.8 + sun * size * 0.5, 0.0);
    let shade = fetch_directional_shadow(0u, in.world_position + lift, n, view_z, in.position.xy);
    let lit = smoothstep(-0.05, 0.85, dot(n, sun)) * shade;
    level += mix(-1.35, 0.75, lit);
    // luce del cielo dall'alto, buio negli incavi, filo di luce sui bordi
    level += n.y * 0.35;
    level -= clamp((in.uv_b.y - 0.52) * 5.0, 0.0, 1.6);
    if (!ground) {
        level += pow(1.0 - ndv, 3.0) * (0.45 + 0.45 * n.y);
        // riflesso: forte su metallo e placche, umido sul catrame
        let gloss = pow(max(dot(n, normalize(v + sun)), 0.0), 36.0);
        level += gloss * lit * 1.5;
    }
    let f = 1.0 - distance(p, paint.flash.xyz) / max(paint.flash.w, 0.001);
    level += 2.0 * clamp(f, 0.0, 1.0);
    return tone(row, max(level, 0.35));
}

// Un cratere: orlo in luce da una parte e in ombra dall'altra, fondo più chiaro.
fn crater(p: vec2<f32>, cell: f32, seed: f32, sun: vec2<f32>) -> f32 {
    let id = floor(p / cell);
    if (hash(id + seed) < 0.45) { return 0.0; }
    let r = cell * (0.09 + 0.14 * hash(id + seed + 3.0));
    let ctr = (id + 0.3 + 0.4 * vec2<f32>(hash(id + seed + 5.0), hash(id + seed + 9.0))) * cell;
    let d = p - ctr;
    let l = length(d) / r * (1.0 + 0.16 * (noise(p * 2.6 / cell * 4.0) - 0.5));
    if (l > 1.25) { return 0.0; }
    let side = dot(d / max(length(d), 0.001), sun);
    if (l > 1.0) { return select(-0.5, 0.9, side > -0.1); }
    if (l > 0.66) { return select(0.9, -1.9, side > 0.05) * select(0.6, 1.0, abs(side) > 0.35); }
    return 0.45;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let p = in.world_position.xyz;
    let eye = view_bindings::view.world_position;
    let dist = distance(p, eye);
    let n = normalize(in.world_normal);
    let sun = view_bindings::lights.directional_lights[0].direction_to_light;
    let size = in.color.a;
    let b = vec2<u32>(in.position.xy) % 4u;
    var bayer = array<f32, 16>(0., 8., 2., 10., 12., 4., 14., 6., 3., 11., 1., 9., 15., 7., 13., 5.);
    let dither = (bayer[b.y * 4u + b.x] + 0.5) / 16.0;

    if (size < -0.5) {
        // cielo a fasce, sfumate col retino
        let up = (p.y - eye.y) / dist;
        let k = clamp(sqrt(max(up, 0.0)) * 3.6 - 0.35, 0.0, 3.0);
        if (paint.mode.x > 0.0) {
            let i = u32(min(floor(k), 2.0));
            return vec4<f32>(mix(paint.sky[i].rgb, paint.sky[i + 1u].rgb, k - f32(i)), 1.0);
        }
        return vec4<f32>(paint.sky[u32(min(floor(k + 0.25 + dither * 0.5), 3.0))].rgb, 1.0);
    }

    // lato di un pixel dello schermo, in metri, a questa distanza
    let px = 2.0 * dist / (view_bindings::view.clip_from_view[1][1] * view_bindings::view.viewport.w);
    if (paint.mode.x > 0.0) {
        let k = clamp((dist - 16.0) / 60.0, 0.0, 1.0);
        return vec4<f32>(mix(fused(in, dist, px, sun), paint.sky[0].rgb, k * (2.0 - k)), 1.0);
    }
    let row = in.color.r;
    var level = in.color.g;
    let ground = size == 0.0;

    if (ground) {
        // terreno: granelli grandi quanto un pixel dello schermo, a gradini, anche lontano
        let cell = 0.03 * exp2(max(0.0, ceil(log2(px * 1.5 / 0.03))));
        let c = (floor(p.xz / cell) + 0.5) * cell;
        let g = hash(c / cell);
        let near = clamp(1.4 - dist / 26.0, 0.0, 1.0);
        level = 3.5 + (noise(c * 0.45) - 0.5) * 1.1;
        // striature oblique, come spazzate dal vento
        level += (noise(vec2<f32>(c.x * 1.1 + c.y * 0.8, (c.y - c.x) * 5.0)) - 0.5) * 1.0 * near;
        if (g < 0.07) { level -= near; } else if (g > 0.95) { level += near; }
        let s2 = normalize(sun.xz);
        level += crater(c, 9.0, 0.0, s2) + crater(c + 40.0, 2.7, 50.0, s2) * near;
        level = clamp(level, 1.6, 4.9);
    } else {
        // dettaglio fine solo finché un cubetto copre abbastanza schermo
        // (nello stesso canale: decine = smusso delle placche, che resiste più a lungo; unità = grana e strati)
        let edge = round(in.color.b / 10.0);
        let cover = size / px;
        level += (in.color.b - edge * 10.0) * clamp(cover - 0.75, 0.0, 1.0);
        level += edge * clamp(cover * 1.6 - 0.5, 0.0, 1.0);
    }

    if (level < 8.0) {
        let view_z = dot(vec4<f32>(
            view_bindings::view.view_from_world[0].z,
            view_bindings::view.view_from_world[1].z,
            view_bindings::view.view_from_world[2].z,
            view_bindings::view.view_from_world[3].z), in.world_position);
        // il punto si sposta fuori dalla superficie: le fette non devono farsi ombra tra loro
        let lift = vec4<f32>((n * 1.5 + sun) * size, 0.0);
        let shade = fetch_directional_shadow(0u, in.world_position + lift, n, view_z, in.position.xy);
        let ndl = dot(n, sun);
        if (!ground) {
            // tre piani netti: in luce piena, di taglio, in ombra
            var light = select(-1.1, 0.3, ndl > 0.05) + select(0.0, 0.9, ndl > 0.55) + select(0.0, 0.5, n.y > 0.8);
            if (shade < 0.5) { light = min(light, -1.1); }
            if (n.y < -0.4) { light -= 0.5; }
            // l'ombra non mangia il disegno: resta almeno il secondo tono
            level = max(level + light, min(level, 1.0));
        } else if (shade < 0.5) {
            level -= 2.0;
        }
        let f = distance(p, paint.flash.xyz);
        if (f < paint.flash.w) { level += select(1.0, 2.0, f < paint.flash.w * 0.5); }
    } else {
        level -= 10.0; // brilla: il tono non dipende dalla luce
    }
    let l = u32(clamp(floor(level), 0.0, 5.0));
    var col = paint.ramps[u32(row + 0.5) * 6u + l].rgb;

    // foschia a gradini, con retino
    let haze = clamp((dist - 20.0) / 45.0, 0.0, 1.0) * 5.0;
    col = mix(col, paint.sky[0].rgb, min(floor(haze + dither) / 5.0, 1.0));
    return vec4<f32>(col, 1.0);
}
