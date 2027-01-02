// Superfici realistiche: tre materiali al massimo per punto, con trame proiettate dai tre lati
// nello spazio del pezzo, così restano ferme mentre il pezzo si muove.
import bevy_pbr::render::{
    mesh_view_bindings::view,
    mesh_view_bindings::globals,
    mesh_view_bindings::fog,
    forward_io::{Vertex, VertexOutput, FragmentOutput, decompress_vertex},
    view_transformations::position_world_to_clip,
    mesh_functions,
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
};
import bevy_pbr::render::{
    mesh_view_bindings::{lights, clustered_lights},
    mesh_view_types,
    mesh_types::MESH_FLAGS_SHADOW_RECEIVER_BIT,
    clustered_forward,
    shadows,
    pbr_types::PbrInput,
    pbr_lighting::F_AB,
};
import bevy_render::maths::quat_rotate;

@if(ENVIRONMENT_MAP && MULTIPLE_LIGHT_PROBES_IN_ARRAY) import bevy_pbr::render::mesh_view_bindings::{light_probes, environment_map_sampler, diffuse_environment_maps};
@if(ENVIRONMENT_MAP && !MULTIPLE_LIGHT_PROBES_IN_ARRAY) import bevy_pbr::render::mesh_view_bindings::{light_probes, environment_map_sampler, diffuse_environment_map};

struct Row {
    color: vec4<f32>,
    dirt: vec4<f32>,
    glow: vec4<f32>,
    detail: vec4<f32>,
    // tinta dell'ombra più fonda e della luce piena
    deep: vec4<f32>,
    high: vec4<f32>,
}
struct Mood {
    // x stile, y quanto conta la trama, z durezza del passaggio luce-ombra, w soglia
    dial: vec4<f32>,
    // colore per cui si moltiplica dove è in ombra; w quanta tinta piena si aggiunge
    shade: vec4<f32>,
    // lo stesso dove è in luce; w quanto resta della luce vera.
    // Turno sporco: x scala di tinte, y filo di luce, z nebbia a fasce, w luce di troppo: sotto il sole pieno
    // scala un poco i gradini (oltre 1 è notte, e il terreno prende tutto il colore della luna), o dossi e ombre delle nuvole finirebbero tutti nello stesso
    lit: vec4<f32>,
    // il tempo: x forza del vento (1 è una brezza che si vede), y quanto è bagnato, zw verso dove tira
    air: vec4<f32>,
}
@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> table: array<Row, 79>;
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var grain: texture_2d_array<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(102) var grain_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(103) var<storage, read> mood: Mood;
@group(constants::MATERIAL_BIND_GROUP) @binding(104) var<storage, read> dents: Dents;
@group(constants::MATERIAL_BIND_GROUP) @binding(105) var paint: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(106) var wake: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(107) var wake_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(108) var floor_tex: texture_2d_array<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(111) var cause: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(112) var land: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(113) var foot: texture_2d<f32>;

// ---- la carne che rientra: le stesse righe in skin.wesl e ink.wesl, o il tratto si stacca dalla pelle
struct Dents {
    count: vec4<f32>,
    at: array<vec4<f32>, 12>,
    dir: array<vec4<f32>, 12>,
    // per ogni onda: centro, raggio, altezza; larghezza, verso, seme, quota; fin dove arriva ogni spicchio
    waves: array<vec4<f32>, 42>,
}
// 1 carne, 0 pietra e metallo; l'osso segue appena, perché ci sta piantato dentro
fn soft(m: f32) -> f32 {
    let k = u32(m + 0.5);
    if (k == 1u || k == 4u) { return 0.35; }
    return select(0.0, 1.0, k == 2u || k == 3u || k == 6u || k == 8u || (k >= 32u && k <= 38u) || (k >= 76u && k <= 78u));
}
// Quanto si sposta il punto p, sommando tutte le botte recenti.
fn give(p: vec3<f32>) -> vec3<f32> {
    var sum = vec3<f32>(0.0);
    for (var k = 0; k < i32(dents.count.x); k++) {
        let at = dents.at[k];
        let deep = dents.dir[k].w;
        let d = distance(p, at.xyz);
        let wide = 0.10 + deep * 1.7;
        if (d > wide * 5.0) { continue; }
        let t = at.w;
        // rientra subito, poi rimbalza in fuori e si spegne
        let hole = exp(-d * d / (wide * wide)) * exp(-7.0 * t) * cos(t * 24.0) * smoothstep(-0.01, 0.02, t);
        // l'onda parte dal bordo e si allarga
        let run = d - t * 2.6;
        let ring = sin(run * 5.0 / wide) * exp(-run * run / (wide * wide * 1.4)) * exp(-5.0 * t) * smoothstep(0.0, wide, d) * 0.55;
        sum += deep * (dents.dir[k].xyz * hole + normalize(p - at.xyz + vec3<f32>(0.0001)) * ring);
    }
    return sum;
}

// La terra che si alza davanti a un'onda dell'aureola (`dent.rs`): un tappeto battuto, rotto in zolle. Le stesse righe in
// skin.wesl e early.wesl, o la profondità non torna.
fn heave(p: vec3<f32>) -> vec3<f32> {
    var sum = vec3<f32>(0.0);
    for (var w = 0; w < i32(dents.count.y); w++) {
        let a = dents.waves[w * 14];
        let b = dents.waves[w * 14 + 1];
        let off = p.xz - a.xy;
        let d = length(off);
        // 0 sul fronte, 1 in coda
        let x = (a.z - d) * b.y / b.x;
        if (x < -0.12 || x > 1.0 || d < 0.05 || abs(p.y - b.w) > 7.0) { continue; }
        let s = fract(atan2(off.y, off.x) / 6.2831853 + 1.0) * 48.0;
        let k = i32(s);
        let j = (k + 1) % 48;
        let m = 1.0 - smoothstep(-0.7, 0.1, d - dents.waves[w * 14 + 2 + k / 4][k % 4]);
        let n = 1.0 - smoothstep(-0.7, 0.1, d - dents.waves[w * 14 + 2 + j / 4][j % 4]);
        let cell = floor(p.xz / 0.62 + b.z);
        let clod = fract(sin(dot(cell, vec2<f32>(12.9898, 78.233))) * 43758.547);
        let h = a.w * smoothstep(-0.12, 0.20, x) * (1.0 - smoothstep(0.22, 1.0, x)) * (0.66 + 0.68 * clod) * mix(m, n, fract(s));
        let out = off / d * b.y;
        sum += vec3<f32>(out.x * h * 0.5, h, out.y * h * 0.5);
    }
    return sum;
}

const STONE: u32 = 9u;
const GROUND: u32 = 20u;
const CONCRETE: u32 = 23u;
const IRON: u32 = 28u;
const WOOD_X: u32 = 25u;
const WOOD_Z: u32 = 26u;
const EMBER: u32 = 30u;
const MUSCLE: u32 = 32u;
const MUSCLE_Z: u32 = 33u;
const SINEW: u32 = 34u;
const TRACK: u32 = 60u;
const PLOW: u32 = 61u;
const LITTER: u32 = 62u;
const COBBLE: u32 = 63u;
const GRASS: u32 = 64u;
const WATER: u32 = 65u;
const ASH: u32 = 66u;
// nel terzo materiale di un vertice, a peso zero (vedi `real.rs`): foglie e penne vere, muro di sassi sotto l'intonaco
const LEAFY: u32 = 200u;
const RUBBLE: u32 = 201u;
const BARK: u32 = 202u;

fn hash(p: vec2<f32>) -> f32 {
    let q = vec2<u32>(vec2<i32>(floor(p)) + vec2<i32>(100000));
    var h = (q.x * 374761393u) ^ (q.y * 668265263u);
    h = (h ^ (h >> 13u)) * 1274126177u;
    h = h ^ (h >> 16u);
    return f32(h & 65535u) / 65535.0;
}
// Il resto di `hash`, coi due prodotti già fatti: nei punti vicini di una griglia basta sommare la costante, non rifarli.
// I numeri che escono sono gli stessi di `hash`, moltiplicati per 65535.
const PRIME_X: u32 = 374761393u;
const PRIME_Y: u32 = 668265263u;
fn stir(x: vec4<u32>, y: vec4<u32>) -> vec4<f32> {
    var h = x ^ y;
    h = (h ^ (h >> vec4<u32>(13u))) * 1274126177u;
    h = h ^ (h >> vec4<u32>(16u));
    return vec4<f32>(h & vec4<u32>(65535u));
}
fn noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = smoothstep(vec2<f32>(0.0), vec2<f32>(1.0), p - i);
    let q = vec2<u32>(vec2<i32>(i) + vec2<i32>(100000)) * vec2<u32>(PRIME_X, PRIME_Y);
    let h = stir(vec4<u32>(q.x, q.x + PRIME_X, q.x, q.x + PRIME_X), vec4<u32>(q.y, q.y, q.y + PRIME_Y, q.y + PRIME_Y));
    let r = mix(h.xy, h.zw, f.y);
    return mix(r.x, r.y, f.x) / 65535.0;
}

// Rumore nello spazio, con la sua pendenza: x il valore, yzw da che parte cresce.
fn hash3(i: vec3<i32>) -> f32 {
    let q = vec3<u32>(i + vec3<i32>(100000));
    var h = (q.x * 374761393u) ^ (q.y * 668265263u) ^ (q.z * 2246822519u);
    h = (h ^ (h >> 13u)) * 1274126177u;
    h = h ^ (h >> 16u);
    return f32(h & 65535u) / 65535.0;
}
fn slope(p: vec3<f32>) -> vec4<f32> {
    let i = vec3<i32>(floor(p));
    let f = p - floor(p);
    let u = f * f * (3.0 - 2.0 * f);
    let d = 6.0 * f * (1.0 - f);
    // come `hash3` negli otto angoli, coi prodotti fatti una volta sola
    let q = vec3<u32>(i + vec3<i32>(100000)) * vec3<u32>(PRIME_X, PRIME_Y, 2246822519u);
    let qx = vec4<u32>(q.x, q.x + PRIME_X, q.x, q.x + PRIME_X);
    let qy = vec4<u32>(q.y, q.y, q.y + PRIME_Y, q.y + PRIME_Y);
    let h0 = stir(qx, qy ^ vec4<u32>(q.z)) / 65535.0;
    let h1 = stir(qx, qy ^ vec4<u32>(q.z + 2246822519u)) / 65535.0;
    let a = h0.x; let b = h0.y; let c = h0.z; let e = h0.w;
    let g = h1.x; let h = h1.y; let k = h1.z; let l = h1.w;
    let x = mix(mix(b - a, e - c, u.y), mix(h - g, l - k, u.y), u.z);
    let ab = mix(a, b, u.x);
    let ce = mix(c, e, u.x);
    let gh = mix(g, h, u.x);
    let kl = mix(k, l, u.x);
    let y = mix(ce - ab, kl - gh, u.z);
    let lo = mix(ab, ce, u.y);
    let hi = mix(gh, kl, u.y);
    return vec4<f32>(mix(lo, hi, u.z), vec3<f32>(x, y, hi - lo) * d);
}

// Metri oltre la linea del buio al bordo della zona: la stessa formula di `gloom.rs`.
fn gloom(p: vec2<f32>) -> f32 {
    let a = abs(p) / 768.0;
    let b = a * a * a * a;
    let r = pow(dot(b, b), 0.125) * 768.0;
    return r - 698.0 + 5.0 * sin(p.x * 0.031 + 1.0) + 5.0 * sin(p.y * 0.027 + 2.0) + 3.0 * sin((p.x - p.y) * 0.06);
}

// La nebbia fino a venti metri è quella di sempre; più in là si infittisce sempre meno, così a centinaia di metri le cose
// sbiadiscono ma si riconoscono ancora. La stessa formula in skin.wesl e ink.wesl.
fn veiled(d: f32) -> f32 { return 33.0 * d / (d + 115.0) * (1.0 + pow(d / 1050.0, 3.0)); }

fn lum(c: vec3<f32>) -> f32 { return dot(c, vec3<f32>(0.2126, 0.7152, 0.0722)); }
// Tratto fatto a mano: spessore e forza cambiano lungo la linea.
fn stroke(d: f32, w: f32, p: vec2<f32>) -> f32 {
    let hand = 0.55 + 0.8 * noise(p * 1.7);
    let soft = max(fwidth(d), w * 0.35);
    return (1.0 - smoothstep(w * hand - soft * 0.5, w * hand + soft * 0.5, abs(d))) * smoothstep(0.15, 0.45, noise(p * 0.6 + 40.0));
}
// Celle irregolari: distanza dal confine e numero della cella.
fn cells(p: vec2<f32>) -> vec2<f32> {
    let i = floor(p);
    let f = p - i;
    // tre righe di tre caselle: per ognuna le stesse due sorti di `hash(c)` e `hash(c + 57)`
    let q = vec2<u32>(vec2<i32>(i) + vec2<i32>(99999)) * vec2<u32>(PRIME_X, PRIME_Y);
    let x = vec4<u32>(q.x, q.x + PRIME_X, q.x + 2u * PRIME_X, 0u);
    var a = 81.0;
    var b = 81.0;
    var at = vec2<f32>(0.0);
    for (var k = 0u; k < 3u; k++) {
        let y = vec4<u32>(q.y + k * PRIME_Y);
        let u = stir(x, y) / 65535.0 + vec4<f32>(-1.0, 0.0, 1.0, 0.0) - f.x;
        let v = stir(x + 4181530217u, y + 3731381623u) / 65535.0 + f32(k) - 1.0 - f.y;
        let d = u * u + v * v;
        for (var j = 0; j < 3; j++) {
            if (d[j] < a) { b = a; a = d[j]; at = vec2<f32>(f32(j) - 1.0, f32(k) - 1.0); } else if (d[j] < b) { b = d[j]; }
        }
    }
    return vec2<f32>(sqrt(b) - sqrt(a), hash(i + at + 91.0));
}
// Smussa in piani netti, come intagliato: quante facce lo dice k.
fn facet(n: vec3<f32>, k: f32) -> vec3<f32> { return normalize(round(n * k)); }
fn vivid(c: vec3<f32>, k: f32) -> vec3<f32> { return max(mix(vec3<f32>(lum(c)), c, k), vec3<f32>(0.0)); }
// I colori della resa naturale: chi è spento si accende di più, chi è già carico appena, così niente diventa finto. La carne
// e l'osso restano com'erano: la prima è secca apposta, perché si leggano le ferite, il secondo diventerebbe giallo,
// e con lui lo smalto chiaro della corazza e le penne (13).
fn rich(c: vec3<f32>, m: u32) -> vec3<f32> {
    // le trame del terreno nascono già coi loro colori
    // il prato al sole diventava acido: solo il verde si calma
    if (m == GROUND) { return vivid(c, mix(0.92, 0.72, smoothstep(0.02, 0.25, (c.g - max(c.r, c.b)) / max(c.g, 0.001)))); }
    if (m == 58u) { return vivid(c, 1.12); }
    if (m == 1u || m == 3u || m == 4u || m == 8u || m == 13u || m >= 76u || (m >= 32u && m <= 34u)) { return c; }
    let top = max(c.r, max(c.g, c.b));
    let full = (top - min(c.r, min(c.g, c.b))) / max(top, 0.001);
    // il verde è quello che scappa per primo
    return vivid(c, mix(1.75, 1.20, smoothstep(0.35, 0.90, full)) - select(0.0, 0.32, c.g > max(c.r, c.b)));
}
// Ciò che la lacca riflette: orizzonte acceso, taglio nero, pannelli di luce in alto.
fn studio(r: vec3<f32>) -> vec3<f32> {
    let e = r.y;
    var c = mix(vec3<f32>(2.0, 1.15, 0.30), vec3<f32>(0.42, 0.16, 0.030), smoothstep(0.03, 0.30, e));
    c = mix(c, vec3<f32>(0.012, 0.008, 0.010), smoothstep(0.30, 0.34, e));
    let a = atan2(r.z, r.x) / 6.2831853 * 5.0;
    let pane = smoothstep(0.10, 0.12, fract(a)) * (1.0 - smoothstep(0.60, 0.62, fract(a))) * smoothstep(0.46, 0.48, e) * (1.0 - smoothstep(0.80, 0.82, e));
    c += vec3<f32>(3.4, 3.3, 3.0) * pane;
    let low = mix(vec3<f32>(0.10, 0.045, 0.02), vec3<f32>(0.006, 0.005, 0.008), smoothstep(0.0, -0.5, e));
    return mix(low, c, smoothstep(-0.015, 0.0, e));
}

// La scala di tinte di una materia: cinque gradini netti, dall'ombra fonda alla luce piena.
fn scale(x: f32, hand: f32, color: vec3<f32>, plain: vec3<f32>, deep: vec3<f32>, high: vec3<f32>, hue: vec3<f32>, far: f32) -> vec3<f32> {
    let u = clamp((x + 5.0) * 0.60, 0.0, 5.0);
    let e = clamp(fwidth(u), 0.03, 0.5);
    let k = floor(u) + smoothstep(0.5 - e, 0.5 + e, fract(u));
    // le trame restano, ma come segni: più larghe in luce che in ombra
    // e da lontano si spengono, o brulicherebbero
    let mark = mix(clamp(lum(color) / max(lum(plain), 0.002), 0.35, 1.6), 1.0, far);
    let own = mix(vivid(color, 1.25) * mix(1.0, 1.0 / mark, 0.3), vivid(plain, 1.25), far);
    var c = deep * 0.16;
    c = mix(c, deep * 0.42, clamp(k, 0.0, 1.0));
    c = mix(c, mix(deep, own, 0.45) * 0.62, clamp(k - 1.0, 0.0, 1.0));
    c = mix(c, own * 0.95, clamp(k - 2.0, 0.0, 1.0));
    c = mix(c, mix(own, high, 0.30) * 1.25, clamp(k - 3.0, 0.0, 1.0));
    c = mix(c, mix(own, high, 0.65) * 1.55, clamp(k - 4.0, 0.0, 1.0));
    let lit = clamp((k - 1.0) / 2.0, 0.0, 1.0);
    return c * mix(1.0, mark, mix(0.45, 0.25, lit)) * mix(vec3<f32>(1.0), hue, mix(0.25, 0.55, lit)) * (1.0 + 0.10 * hand);
}

// Al dettaglio basso serve solo quanta luce arriva e di che colore: niente riflessi, che qui nessuno userebbe.
@if(SEMPLICE)
fn plain_light(pbr: PbrInput) -> vec4<f32> {
    let at = pbr.world_position;
    let n = pbr.N;
    let depth = dot(vec4<f32>(view.view_from_world[0].z, view.view_from_world[1].z, view.view_from_world[2].z, view.view_from_world[3].z), at);
    let ranges = clustered_forward::unpack_clusterable_object_index_ranges(clustered_forward::view_fragment_cluster_index(pbr.frag_coord.xy, depth, pbr.is_orthographic));
    let takes = (pbr.flags & MESH_FLAGS_SHADOW_RECEIVER_BIT) != 0u;
    var sum = vec3<f32>(0.0);
    for (var i = ranges.first_point_light_index_offset; i < ranges.first_rect_light_index_offset; i++) {
        let id = clustered_forward::get_clusterable_object_id(i);
        let light = &clustered_lights.data[id];
        let off = (*light).position_radius.xyz - at.xyz;
        let d2 = dot(off, off);
        let l = off * inverseSqrt(max(d2, 0.0001));
        let reach = d2 * (*light).color_inverse_square_range.w;
        let edge = saturate(1.0 - reach * reach);
        var much = max(dot(n, l), 0.0) * edge * edge / max(d2, 0.0001);
        let spot = i >= ranges.first_spot_light_index_offset;
        if (spot) {
            var dir = vec3<f32>((*light).light_custom_data.x, 0.0, (*light).light_custom_data.y);
            dir.y = sqrt(max(0.0, 1.0 - dir.x * dir.x - dir.z * dir.z));
            if (((*light).flags & mesh_view_types::POINT_LIGHT_FLAGS_SPOT_LIGHT_Y_NEGATIVE) != 0u) { dir.y = -dir.y; }
            let cone = saturate(dot(-dir, l) * (*light).light_custom_data.z + (*light).light_custom_data.w);
            much *= cone * cone;
        }
        if (much <= 0.0) { continue; }
        if (takes && ((*light).flags & mesh_view_types::POINT_LIGHT_FLAGS_SHADOWS_ENABLED_BIT) != 0u) {
            if (spot) {
                much *= shadows::fetch_spot_shadow(id, at, pbr.world_normal, (*light).shadow_map_near_z, pbr.frag_coord.xy);
            } else {
                much *= shadows::fetch_point_shadow(id, at, pbr.world_normal, pbr.frag_coord.xy);
            }
        }
        sum += (*light).color_inverse_square_range.rgb * much;
    }
    for (var i = 0u; i < lights.n_directional_lights; i++) {
        let light = &lights.directional_lights[i];
        var much = max(dot(n, (*light).direction_to_light.xyz), 0.0);
        if (much <= 0.0) { continue; }
        if (takes && ((*light).flags & mesh_view_types::DIRECTIONAL_LIGHT_FLAGS_SHADOWS_ENABLED_BIT) != 0u) {
            much *= shadows::fetch_directional_shadow(i, at, pbr.world_normal, depth, pbr.frag_coord.xy);
        }
        sum += (*light).color.rgb * much;
    }
    var air = lights.ambient_color.rgb;
    @if(ENVIRONMENT_MAP) {
        let up = vec3<f32>(n.xy, -n.z);
        let id = light_probes.view_cubemap_index;
        @if(MULTIPLE_LIGHT_PROBES_IN_ARRAY)
        if (id >= 0) { air += textureSampleLevel(diffuse_environment_maps[id], environment_map_sampler, up, 0.0).rgb * light_probes.intensity_for_view; }
        @if(!MULTIPLE_LIGHT_PROBES_IN_ARRAY)
        if (id >= 0) { air += textureSampleLevel(diffuse_environment_map, environment_map_sampler, up, 0.0).rgb * light_probes.intensity_for_view; }
    }
    // metà della luce torna indietro, come nel materiale grigio del calcolo intero
    return vec4<f32>((sum * 0.159 + air * pbr.diffuse_occlusion * 0.5) * view.exposure, 1.0);
}

// La stessa luce di `apply_pbr_lighting` per il solo caso che serve qui: grigio a metà, ruvidezza piena, niente metallo.
// Con la ruvidezza a uno quasi tutte le formule si riducono, e del cielo basta una lettura: riflesso e diffuso sono la stessa.
@if(!SEMPLICE)
fn whole_light(pbr: PbrInput) -> vec4<f32> {
    let at = pbr.world_position;
    let n = pbr.N;
    let v = pbr.V;
    let nv = max(dot(n, v), 0.0001);
    let depth = dot(vec4<f32>(view.view_from_world[0].z, view.view_from_world[1].z, view.view_from_world[2].z, view.view_from_world[3].z), at);
    let takes = (pbr.flags & MESH_FLAGS_SHADOW_RECEIVER_BIT) != 0u;
    let ab = F_AB(1.0, nv);
    let many = 1.0 + 0.04 * (1.0 / (ab.x + ab.y) - 1.0);
    let edge_v = pow(1.0 - nv, 5.0);
    var sum = vec3<f32>(0.0);
    let ranges = clustered_forward::unpack_clusterable_object_index_ranges(clustered_forward::view_fragment_cluster_index(pbr.frag_coord.xy, depth, pbr.is_orthographic));
    for (var i = ranges.first_point_light_index_offset; i < ranges.first_rect_light_index_offset; i++) {
        let id = clustered_forward::get_clusterable_object_id(i);
        let light = &clustered_lights.data[id];
        let off = (*light).position_radius.xyz - at.xyz;
        let d2 = dot(off, off);
        let l = off * inverseSqrt(max(d2, 0.0000001));
        let nl = saturate(dot(n, l));
        let reach = d2 * (*light).color_inverse_square_range.w;
        let fall = saturate(1.0 - reach * reach);
        var much = nl * fall * fall / max(d2, 0.0001);
        let spot = i >= ranges.first_spot_light_index_offset;
        if (spot) {
            var dir = vec3<f32>((*light).light_custom_data.x, 0.0, (*light).light_custom_data.y);
            dir.y = sqrt(max(0.0, 1.0 - dir.x * dir.x - dir.z * dir.z));
            if (((*light).flags & mesh_view_types::POINT_LIGHT_FLAGS_SPOT_LIGHT_Y_NEGATIVE) != 0u) { dir.y = -dir.y; }
            let cone = saturate(dot(-dir, l) * (*light).light_custom_data.z + (*light).light_custom_data.w);
            much *= cone * cone;
        }
        if (much <= 0.0) { continue; }
        if (takes && ((*light).flags & mesh_view_types::POINT_LIGHT_FLAGS_SHADOWS_ENABLED_BIT) != 0u) {
            if (spot) {
                much *= shadows::fetch_spot_shadow(id, at, pbr.world_normal, (*light).shadow_map_near_z, pbr.frag_coord.xy);
            } else {
                much *= shadows::fetch_point_shadow(id, at, pbr.world_normal, pbr.frag_coord.xy);
            }
        }
        sum += (*light).color_inverse_square_range.rgb * much * dull(nl, nv, edge_v, many, l, v);
    }
    for (var i = 0u; i < lights.n_directional_lights; i++) {
        let light = &lights.directional_lights[i];
        let l = (*light).direction_to_light.xyz;
        let nl = saturate(dot(n, l));
        if (nl <= 0.0) { continue; }
        var much = nl;
        if (takes && ((*light).flags & mesh_view_types::DIRECTIONAL_LIGHT_FLAGS_SHADOWS_ENABLED_BIT) != 0u) {
            much *= shadows::fetch_directional_shadow(i, at, pbr.world_normal, depth, pbr.frag_coord.xy);
        }
        if (much <= 0.0) { continue; }
        sum += (*light).color.rgb * much * dull(nl, nv, edge_v, many, l, v);
    }
    // aria e cielo
    sum += lights.ambient_color.rgb * ambient_part(ab) * pbr.diffuse_occlusion;
    @if(ENVIRONMENT_MAP) {
        if (light_probes.view_cubemap_index >= 0) {
            var up = quat_rotate(light_probes.view_rotation, n);
            up.z = -up.z;
            @if(MULTIPLE_LIGHT_PROBES_IN_ARRAY) let air = textureSampleLevel(diffuse_environment_maps[light_probes.view_cubemap_index], environment_map_sampler, up, 0.0).rgb * light_probes.intensity_for_view;
            @if(!MULTIPLE_LIGHT_PROBES_IN_ARRAY) let air = textureSampleLevel(diffuse_environment_map, environment_map_sampler, up, 0.0).rgb * light_probes.intensity_for_view;
            let ems = 1.0 - (ab.x + ab.y);
            let one = (0.04 * ab.x + ab.y) * HALO;
            let mean = 0.04 + 0.96 / 21.0;
            let two = one * mean / (1.0 - ems * mean) * ems;
            sum += air * ((two + 0.5 * (1.0 - one - two)) * pbr.diffuse_occlusion + one * pbr.specular_occlusion);
        }
    }
    return vec4<f32>(sum * view.exposure, 1.0);
}
// 0,04 per 50 per 0,33 per tre canali: quanto conta il riflesso di taglio nelle formule di Bevy, fermo a uno
const HALO: f32 = 1.0;
fn ambient_part(ab: vec2<f32>) -> f32 { return (0.5 * ab.x + ab.y) + (0.04 * ab.x + ab.y) * HALO; }
// Diffuso di Burley e riflesso, con la ruvidezza a uno.
fn dull(nl: f32, nv: f32, edge_v: f32, many: f32, l: vec3<f32>, v: vec3<f32>) -> f32 {
    let lh = saturate(dot(l, normalize(l + v)));
    let f90 = 0.5 + 2.0 * lh * lh;
    let diffuse = 0.5 * (1.0 + (f90 - 1.0) * pow(1.0 - nl, 5.0)) * (1.0 + (f90 - 1.0) * edge_v);
    let shine = 0.5 / (nl + nv) * (0.04 + (HALO - 0.04) * pow(1.0 - lh, 5.0)) * many;
    return (diffuse + shine) * 0.31830989;
}

struct Tex {
    // spinta della normale, nello spazio del pezzo
    push: vec3<f32>,
    height: f32,
    tint: f32,
}

// Una trama vista dai tre lati, pesati su dove guarda la superficie.
@if(LONTANO)
fn sample(p: vec3<f32>, dx: vec3<f32>, dy: vec3<f32>, w: vec3<f32>, layer: i32) -> Tex { return Tex(vec3<f32>(0.0), 0.5, 0.5); }
@if(!LONTANO)
fn sample(p: vec3<f32>, dx: vec3<f32>, dy: vec3<f32>, w: vec3<f32>, layer: i32) -> Tex {
    var t: Tex;
    if (w.x > 0.02) {
        let s = textureSampleGrad(grain, grain_sampler, p.zy, layer, dx.zy, dy.zy);
        let d = s.xy * 2.0 - 1.0;
        t.push += vec3<f32>(0.0, d.y, d.x) * w.x;
        t.height += s.z * w.x;
        t.tint += s.w * w.x;
    }
    if (w.y > 0.02) {
        let s = textureSampleGrad(grain, grain_sampler, p.xz, layer, dx.xz, dy.xz);
        let d = s.xy * 2.0 - 1.0;
        t.push += vec3<f32>(d.x, 0.0, d.y) * w.y;
        t.height += s.z * w.y;
        t.tint += s.w * w.y;
    }
    if (w.z > 0.02) {
        let s = textureSampleGrad(grain, grain_sampler, p.xy, layer, dx.xy, dy.xy);
        let d = s.xy * 2.0 - 1.0;
        t.push += vec3<f32>(d.x, d.y, 0.0) * w.z;
        t.height += s.z * w.z;
        t.tint += s.w * w.z;
    }
    return t;
}

// Mattoni: 80 x 40 cm, a file sfalsate, con bordi storti. Restituisce la profondità del giunto e il numero del mattone.
fn brick(p: vec2<f32>) -> vec3<f32> {
    let q = p + (vec2<f32>(noise(p * 5.0), noise(p * 5.0 + 40.0)) - 0.5) * 0.035;
    let row = floor(q.y / 0.4);
    let x = q.x / 0.8 + 0.5 * (row - 2.0 * floor(row * 0.5));
    let col = floor(x);
    let e = min(min(x - col, col + 1.0 - x) * 0.8, min(q.y / 0.4 - row, row + 1.0 - q.y / 0.4) * 0.4);
    return vec3<f32>(smoothstep(0.006, 0.040, e), col, row);
}

// Le proprie braccia (`OWN` in style.rs) stanno davanti a tutto: la loro profondità si schiaccia nel poco spazio accanto agli occhi.
fn before(clip: vec4<f32>, tag: u32) -> vec4<f32> {
    return select(clip, vec4<f32>(clip.xy, mix(clip.z, clip.w, 0.35), clip.w), (tag & 32u) != 0u && clip.w > 0.0);
}

// ---- il respiro del Mantice: le stesse righe in skin.wesl, early.wesl e ink.wesl, e la stessa formula in `mantice::Breath`
const PIVOT: vec3<f32> = vec3<f32>(0.35, 7.6, 0.5);
fn breath(c: vec3<f32>, how: vec3<f32>) -> vec3<f32> {
    let z = c.z - 0.42 * max(7.6 - c.y, 0.0);
    let u = clamp((z + 2.25) / 5.6, 0.0, 1.0);
    let g = clamp(how.x * 1.35 - 0.35 * u, 0.0, 1.0);
    return vec3<f32>(z, g, how.z * (sin(6.2831853 * (how.y - 0.8 * u)) - 1.0));
}
fn bulk(b: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(0.47 + 0.53 * b.y + 0.06 * b.z, 0.82 + 0.18 * b.y + 0.02 * b.z, 0.97 + 0.03 * b.y);
}
fn membrane(c: vec3<f32>, how: vec3<f32>) -> vec3<f32> {
    let b = breath(c, how);
    let near = 0.5 - 0.5 * cos(6.2831853 * (b.x + 1.95) / 1.25);
    let off = smoothstep(0.0, 1.0, (c.x - 0.35) / 2.2);
    return PIVOT + (c - PIVOT) * bulk(b) + vec3<f32>(-0.26 * off * near * (1.0 - b.y), -0.55 * (1.0 - b.y) * off, 0.0);
}
fn lung(c: vec3<f32>, how: vec3<f32>) -> vec3<f32> {
    var to = membrane(c, how);
    var sores = array<vec3<f32>, 2>(vec3<f32>(3.411, 6.785, 0.312), vec3<f32>(2.242, 5.402, 2.912));
    for (var k = 0; k < 2; k++) {
        let s = sores[k];
        let b = breath(s, how);
        to = mix(membrane(s, how) + (c - s) * (0.85 + 0.20 * b.y + 0.10 * b.z), to, smoothstep(0.50, 1.0, distance(c, s)));
    }
    return to;
}
fn how_full(tag: u32) -> vec3<f32> {
    return vec3<f32>(f32((tag >> 8u) & 1023u) / 1023.0, f32((tag >> 18u) & 255u) / 256.0, f32((tag >> 26u) & 15u) / 15.0);
}
// Dove va il punto `p` di un pezzo che respira: 1 e 2 i polmoni, 3 la gerla, che si apre una costa dopo l'altra.
fn swell(p: vec3<f32>, tag: u32) -> vec3<f32> {
    let kind = tag >> 30u;
    let how = how_full(tag);
    if (kind == 3u) {
        let s = select(-1.0, 1.0, p.x >= 0.0);
        let q = vec3<f32>(p.x * s, p.yz);
        let b = breath(vec3<f32>(q.x, q.y + 7.1, q.z + 0.6), how);
        let a = 0.50 * (b.y - how.x) + 0.02 * b.z;
        return vec3<f32>((q.x * cos(a) - q.y * sin(a)) * s, q.x * sin(a) + q.y * cos(a), q.z);
    }
    let s = vec3<f32>(select(1.0, -1.0, kind == 2u), 1.0, 1.0);
    let root = vec3<f32>(1.45, 5.7, 0.4);
    return (lung(p * s + root, how) - root) * s;
}
fn swell_turn(p: vec3<f32>, n: vec3<f32>, tag: u32) -> vec3<f32> {
    let a = normalize(cross(n, select(vec3<f32>(0.0, 1.0, 0.0), vec3<f32>(1.0, 0.0, 0.0), abs(n.y) > 0.8)));
    let b = cross(n, a);
    let at = swell(p, tag);
    let c = cross(swell(p + a * 0.03, tag) - at, swell(p + b * 0.03, tag) - at);
    return normalize(c * sign(dot(cross(a, b), n)) + n * 1e-7);
}
// ---- fine del respiro

@vertex
fn vertex(packed: Vertex) -> VertexOutput {
    var v = decompress_vertex(packed, packed.instance_index);
    let puff = mesh_functions::get_tag(packed.instance_index);
    if ((puff >> 30u) != 0u) {
        v.normal = swell_turn(v.position, v.normal, puff);
        v.position = swell(v.position, puff);
    }
    let m = mesh_functions::get_world_from_local(packed.instance_index);
    var out: VertexOutput;
    var world = mesh_functions::mesh_position_local_to_world(m, vec4<f32>(v.position, 1.0));
    var n = mesh_functions::mesh_normal_local_to_world(v.normal, packed.instance_index);
    var fold = 0.0;
    if (dents.count.x > 0.0) {
        let much = soft(v.color.r * 255.0);
        if (much > 0.0) {
            // la luce deve vedere l'onda: la normale si rifà da due punti vicini
            let a = normalize(cross(n, select(vec3<f32>(0.0, 1.0, 0.0), vec3<f32>(1.0, 0.0, 0.0), abs(n.y) > 0.8)));
            let b = cross(n, a);
            let g = give(world.xyz) * much;
            let e = 0.02;
            let ta = a * e + give(world.xyz + a * e) * much - g;
            let tb = b * e + give(world.xyz + b * e) * much - g;
            let c = cross(ta, tb);
            n = normalize(c * sign(dot(c, n)) + n * 1e-6);
            world += vec4<f32>(g, 0.0);
        }
    }
    var torn = 0.0;
    if (dents.count.y > 0.0 && (abs(v.color.r * 255.0 - 20.0) < 0.5 || abs(v.color.g * 255.0 - 57.0) < 0.5)) {
        let g = heave(world.xyz);
        if (g.y > 0.001) {
            if (abs(v.color.r * 255.0 - 20.0) < 0.5) {
                let e = 0.45;
                let ta = vec3<f32>(e, 0.0, 0.0) + heave(world.xyz + vec3<f32>(e, 0.0, 0.0)) - g;
                let tb = vec3<f32>(0.0, 0.0, e) + heave(world.xyz + vec3<f32>(0.0, 0.0, e)) - g;
                n = normalize(n + normalize(cross(tb, ta)) * 1.6);
                // dove si spacca si vede la terra viva
                torn = smoothstep(0.10, 0.55, g.y) * 0.75;
            }
            world += vec4<f32>(g, 0.0);
        }
    }
    if (abs(v.color.g * 255.0 - 57.0) < 0.5) {
        // spighe e steli: il vento passa a onde larghe, e muove solo le cime
        let at = world.xz;
        let gust = sin(at.x * 0.11 + at.y * 0.07 - globals.time * 1.1) * 0.5 + 0.5;
        let wave = sin(at.x * 0.55 + at.y * 0.35 - globals.time * 2.3);
        let bend = v.uv_b.y * v.uv_b.y * (0.05 + 0.10 * gust + 0.045 * wave);
        // il vento della partita: più è forte più le piega, e da che parte tira si legge sui campi
        let blow = bend * min(0.35 + mood.air.x, 3.0);
        world += vec4<f32>(mood.air.z * blow, -blow * 0.25 * min(mood.air.x + 0.4, 1.6), mood.air.w * blow, 0.0);
        // chi passa le piega e le fa tremare: la mappa copre 96 metri attorno a chi guarda e si ripete (vedi `wake.rs`)
        let away = abs(at - view.world_position.xz);
        if (v.uv_b.y > 0.0 && max(away.x, away.y) < 47.0) {
            let w = textureSampleLevel(wake, wake_sampler, at / 96.0, 0.0);
            let tall = min(v.uv_b.y, 1.2);
            let way = (w.xy - vec2<f32>(0.502)) * 2.0;
            let jolt = sin(globals.time * 17.0 + at.x * 2.3 + at.y * 1.7) * w.a * 0.16 * tall;
            let push = way * w.b * tall * 0.55 + vec2<f32>(jolt, jolt * 0.7);
            world += vec4<f32>(push.x, -w.b * tall * 0.62, push.y, 0.0);
            // piegate mostrano gli steli in ombra: la scia scura si legge nel giallo anche da lontano
            fold = clamp(w.b * 1.25 + max(w.a - 0.35, 0.0) * 0.5, 0.0, 1.0) * smoothstep(0.1, 0.5, tall);
        }
    }
    @if(!LONTANO)
    if (mood.shade.z > 0.5 && abs(v.color.b * 255.0 - 200.0) < 0.5 && v.color.r * 255.0 > 52.5 && v.color.r * 255.0 < 55.5) {
        // le chiome respirano: una folata larga che le piega tutte insieme e un tremito di ogni ciuffo
        let at = world.xyz;
        let gust = sin(at.x * 0.09 + at.z * 0.06 - globals.time * 1.0) * 0.5 + 0.5;
        let sway = sin(at.x * 0.45 + at.z * 0.38 + at.y * 0.30 - globals.time * 1.9);
        let leaf = sin(at.x * 5.1 + at.z * 4.3 + at.y * 6.0 + globals.time * 6.3);
        let blow = min(0.35 + mood.air.x, 3.0);
        let much = ((0.05 + 0.11 * gust) * sway + 0.10 * gust) * blow;
        let shiver = leaf * 0.020 * (0.4 + gust) * min(blow, 1.8);
        world += vec4<f32>(much * mood.air.z + shiver, leaf * 0.012, much * mood.air.w, 0.0);
    }
    out.world_position = world;
    out.world_normal = n;
    out.position = before(position_world_to_clip(world.xyz), mesh_functions::get_tag(packed.instance_index));
    out.uv = vec2<f32>(max(v.uv.x, torn), v.uv.y);
    out.uv_b = v.uv_b;
    out.color = vec4<f32>(v.color.rgb, mix(v.color.a, 0.84, fold));
    out.instance_index = packed.instance_index;
    return out;
}

/// Rumore guardato dal lato verso cui la superficie è girata: sulle curve non fa venature.
fn round_noise(p: vec3<f32>, w: vec3<f32>) -> f32 {
    return noise(p.zy) * w.x + noise(p.xz + 19.0) * w.y + noise(p.xy + 43.0) * w.z;
}

// Quanto si vede ancora di una trama che si ripete `f` volte al metro, se un punto dello schermo copre `foot` metri.
fn kept(f: f32, foot: f32) -> f32 { return 1.0 - smoothstep(0.25, 0.9, f * foot); }

// ---- il terreno vero: le trame di `ground.rs`, scelte e mescolate in base alla mappa e a macchie di ogni misura
const LUSH: i32 = 0;
const DRY: i32 = 1;
const DIRT: i32 = 2;
const GRAVEL: i32 = 3;
const PAVED: i32 = 4;
const LEAVES: i32 = 5;
const CLODS: i32 = 6;
const MUD: i32 = 7;
const CRAG: i32 = 8;
const PEBBLES: i32 = 9;
const BEDS: i32 = 10;
// metri di un riquadro, e quanto è alto il rilievo di ogni trama: le stesse righe in ground.rs
const BED_WIDE: f32 = 2.5;
const BED_TALL: array<f32, 10> = array<f32, 10>(0.060, 0.035, 0.022, 0.030, 0.040, 0.035, 0.075, 0.034, 0.080, 0.045);

struct Bed { color: vec3<f32>, height: f32, lean: vec2<f32>, open: f32, rough: f32 }
struct Floor { color: vec3<f32>, lean: vec2<f32>, height: f32, open: f32, rough: f32, sun: f32, water: f32 }

// Il riquadro si ripeterebbe a vista d'occhio: a zone se ne prende un pezzo diverso, e dove due zone si toccano vince chi
// sta più in alto. x e y le due zone, z quanto conta la seconda.
fn zone(q: vec2<f32>) -> vec3<f32> {
    let v = noise(q * 0.55 + 7.0) * 5.0;
    return vec3<f32>(floor(v), floor(v) + 1.0, fract(v));
}
fn slip(z: f32) -> vec2<f32> { return vec2<f32>(hash(vec2<f32>(z, 3.0)), hash(vec2<f32>(z, 11.0))); }
fn bed_of(a: vec4<f32>, b: vec4<f32>) -> Bed { return Bed(a.rgb * a.rgb, a.a, b.xy * 2.0 - 1.0, b.z, b.w); }
fn bed(l: i32, q: vec2<f32>, z: vec3<f32>, dx: vec2<f32>, dy: vec2<f32>) -> Bed {
    @if(SEMPLICE || LONTANO) {
        return bed_of(textureSampleGrad(floor_tex, grain_sampler, q, l * 2, dx, dy), vec4<f32>(0.5, 0.5, 0.9, 0.9));
    }
    @if(!SEMPLICE && !LONTANO) {
        // il selciato no: un ciottolo a cavallo di due zone verrebbe doppio
        if (l == PAVED || (l > BEDS && l != 12 && l != 14)) { return bed_of(textureSampleGrad(floor_tex, grain_sampler, q, l * 2, dx, dy), textureSampleGrad(floor_tex, grain_sampler, q, l * 2 + 1, dx, dy)); }
        let one = q + slip(z.x);
        let two = q + slip(z.y);
        if (z.z < 0.25) { return bed_of(textureSampleGrad(floor_tex, grain_sampler, one, l * 2, dx, dy), textureSampleGrad(floor_tex, grain_sampler, one, l * 2 + 1, dx, dy)); }
        if (z.z > 0.75) { return bed_of(textureSampleGrad(floor_tex, grain_sampler, two, l * 2, dx, dy), textureSampleGrad(floor_tex, grain_sampler, two, l * 2 + 1, dx, dy)); }
        let a = textureSampleGrad(floor_tex, grain_sampler, one, l * 2, dx, dy);
        let b = textureSampleGrad(floor_tex, grain_sampler, two, l * 2, dx, dy);
        let t = smoothstep(0.35, 0.65, mix(0.25, 0.75, (z.z - 0.25) * 2.0) + (b.a - a.a) * 0.35 * (1.0 - abs(z.z - 0.5) * 4.0));
        return bed_of(mix(a, b, t), mix(textureSampleGrad(floor_tex, grain_sampler, one, l * 2 + 1, dx, dy), textureSampleGrad(floor_tex, grain_sampler, two, l * 2 + 1, dx, dy), t));
    }
}
// Il solo rilievo di `bed`: lo stesso numero, con metà delle letture.
fn bed_high(l: i32, q: vec2<f32>, z: vec3<f32>, dx: vec2<f32>, dy: vec2<f32>) -> f32 {
    @if(SEMPLICE || LONTANO) { return textureSampleGrad(floor_tex, grain_sampler, q, l * 2, dx, dy).a; }
    @if(!SEMPLICE && !LONTANO) {
        if (l == PAVED || (l > BEDS && l != 12 && l != 14)) { return textureSampleGrad(floor_tex, grain_sampler, q, l * 2, dx, dy).a; }
        if (z.z < 0.25 || z.z > 0.75) { return textureSampleGrad(floor_tex, grain_sampler, q + slip(select(z.x, z.y, z.z > 0.5)), l * 2, dx, dy).a; }
        let a = textureSampleGrad(floor_tex, grain_sampler, q + slip(z.x), l * 2, dx, dy).a;
        let b = textureSampleGrad(floor_tex, grain_sampler, q + slip(z.y), l * 2, dx, dy).a;
        return mix(a, b, smoothstep(0.35, 0.65, mix(0.25, 0.75, (z.z - 0.25) * 2.0) + (b - a) * 0.35 * (1.0 - abs(z.z - 0.5) * 4.0)));
    }
}
fn tall(l: i32, q: vec2<f32>, z: vec3<f32>, lod: f32) -> f32 {
    if (l == PAVED) { return textureSampleLevel(floor_tex, grain_sampler, q, l * 2, lod).a; }
    return textureSampleLevel(floor_tex, grain_sampler, q + slip(select(z.x, z.y, z.z > 0.5)), l * 2, lod).a;
}

// La superficie vera di tutto ciò che non è terreno (vedi wall.rs): quale trama per quale materia, o -1.
fn coat_of(id: u32, kind: u32, k: i32) -> i32 {
    if ((kind == BARK || kind == 203u) && k == 0) { return 15; }
    if (kind == RUBBLE && id == 10u) { return 11; }
    if (kind == LEAFY || (kind == 200u)) { return -1; }
    // massi e sassi sono della stessa roccia che affiora dal terreno
    if (id == 21u) { return CRAG; }
    if ((id >= 49u && id <= 51u) || (id >= 70u && id <= 72u)) { return 10; }
    if ((id >= 9u && id <= 11u) || id == CONCRETE || id == 69u) { return 12; }
    if ((id >= 24u && id <= 26u) || id == 68u || id == 73u || id == 74u) { return 13; }
    if (id == 52u) { return 14; }
    if (id == 3u || id == 76u || (id >= 32u && id <= 34u)) { return 16; }
    if (id == 1u || id == 4u) { return 17; }
    return -1;
}
// Le materie su cui la terra si deposita: pietra, muri, legno, tegole, corteccia, ferro. Non la carne, non le chiome.
fn earthy(ids: vec3<u32>) -> bool {
    let l = coat_of(ids.x, ids.z, 0);
    return ids.x == IRON || (l >= CRAG && l <= 15 && l != PEBBLES);
}
// metri di un riquadro
fn coat_wide(l: i32) -> f32 {
    if (l <= 11) { return 2.5; }
    if (l == 12) { return 1.6; }
    if (l == 15) { return 1.2; }
    if (l >= 16) { return 0.5; }
    return 1.0;
}
struct Coat { color: vec3<f32>, push: vec3<f32>, height: f32, open: f32, rough: f32 }
fn coat(p0: vec3<f32>, dx0: vec3<f32>, dy0: vec3<f32>, w: vec3<f32>, l: i32) -> Coat {
    let many = 1.0 / coat_wide(l);
    let p = p0 * many;
    let dx = dx0 * many;
    let dy = dy0 * many;
    var c = Coat(vec3<f32>(0.0), vec3<f32>(0.0), 0.0, 0.0, 0.0);
    // i lati che contano poco si saltano, e gli altri tornano a fare uno
    let v = select(vec3<f32>(0.0), w, w > vec3<f32>(0.12)) / max(dot(select(vec3<f32>(0.0), w, w > vec3<f32>(0.12)), vec3<f32>(1.0)), 0.001);
    if (v.x > 0.0) {
        let b = bed(l, p.zy, zone(p0.zy), dx.zy, dy.zy);
        c = Coat(c.color + b.color * v.x, c.push + vec3<f32>(0.0, b.lean.y, b.lean.x) * v.x, c.height + b.height * v.x, c.open + b.open * v.x, c.rough + b.rough * v.x);
    }
    if (v.y > 0.0) {
        let b = bed(l, p.xz, zone(p0.xz), dx.xz, dy.xz);
        c = Coat(c.color + b.color * v.y, c.push + vec3<f32>(b.lean.x, 0.0, b.lean.y) * v.y, c.height + b.height * v.y, c.open + b.open * v.y, c.rough + b.rough * v.y);
    }
    if (v.z > 0.0) {
        let b = bed(l, p.xy, zone(p0.xy), dx.xy, dy.xy);
        c = Coat(c.color + b.color * v.z, c.push + vec3<f32>(b.lean.x, b.lean.y, 0.0) * v.z, c.height + b.height * v.z, c.open + b.open * v.z, c.rough + b.rough * v.z);
    }
    return c;
}

// Che trame ci sono in una casella della mappa: ogni terreno è un miscuglio, mai una tinta sola.
fn mixed(all: ptr<function, array<f32, 10>>, id: u32, much: f32, dry: f32, worn: f32, stony: f32) {
    if (much <= 0.0) { return; }
    if (id == TRACK) {
        (*all)[GRAVEL] += much * mix(0.45, 1.0, stony);
        (*all)[DIRT] += much * mix(0.75, 0.10, stony);
        (*all)[DRY] += much * 0.55 * smoothstep(0.55, 0.9, worn);
    } else if (id == PLOW) {
        (*all)[CLODS] += much;
    } else if (id == LITTER) {
        // le foglie sono il fondo; il muschio e l'erba solo dove arriva luce
        let moss = (1.0 - smoothstep(0.0, 0.25, dry)) * smoothstep(0.45, 0.95, stony);
        (*all)[LEAVES] += much * (1.0 - 0.75 * moss);
        (*all)[LUSH] += much * 0.85 * moss;
        (*all)[DIRT] += much * 0.75 * worn;
    } else if (id == COBBLE) {
        (*all)[PAVED] += much;
        // dove non si passa la terra ha coperto i ciottoli, e sopra ci è cresciuta l'erba
        (*all)[DIRT] += much * 1.05 * smoothstep(0.10, 0.9, worn);
        (*all)[LUSH] += much * 0.95 * (1.0 - smoothstep(0.05, 0.5, dry)) * smoothstep(0.3, 0.9, stony) * (1.0 - worn);
    } else if (id == WATER) {
        (*all)[PEBBLES] += much * mix(0.55, 1.0, stony);
        (*all)[MUD] += much * mix(0.80, 0.35, stony);
    } else if (id == ASH) {
        // attorno ai nidi: terra riarsa, zolle e stoppie morte
        (*all)[DIRT] += much * mix(1.0, 0.55, stony);
        (*all)[CLODS] += much * 0.75 * smoothstep(0.2, 0.8, stony);
        (*all)[DRY] += much * 0.70 * (1.0 - worn) * smoothstep(0.3, 0.9, dry);
    } else if (id == 0u || id == GRASS) {
        (*all)[LUSH] += much * (1.0 - dry) * (1.0 - worn);
        (*all)[DRY] += much * dry * (1.0 - worn);
        (*all)[DIRT] += much * worn * (1.0 - 0.6 * stony);
        (*all)[GRAVEL] += much * worn * 0.6 * stony;
    } else {
        (*all)[DIRT] += much;
    }
}

// Perché la terra è fatta così (vedi erode.rs): x umida, y roccia, z calpestata, w fertile. Un valore al metro, sfumato.
fn cause_at(g: vec2<f32>) -> vec4<f32> {
    let size = vec2<i32>(textureDimensions(cause));
    if (size.x < 2) { return vec4<f32>(0.0); }
    let at = g - 0.5;
    let i = vec2<i32>(floor(at)) + size / 2;
    let f = fract(at);
    let top = size - 1;
    let a = mix(textureLoad(cause, clamp(i, vec2<i32>(0), top), 0), textureLoad(cause, clamp(i + vec2<i32>(1, 0), vec2<i32>(0), top), 0), f.x);
    let b = mix(textureLoad(cause, clamp(i + vec2<i32>(0, 1), vec2<i32>(0), top), 0), textureLoad(cause, clamp(i + 1, vec2<i32>(0), top), 0), f.x);
    return mix(a, b, f.y);
}

// Quota di un nodo del terreno: due byte su due canali, gli stessi numeri di `SPAN` in soil.rs.
fn land_node(i: vec2<i32>, top: vec2<i32>) -> f32 {
    let c = textureLoad(land, clamp(i, vec2<i32>(0), top), 0).rg;
    return (c.r * 65280.0 + c.g * 255.0) / 65535.0 * 128.0 - 64.0;
}
// Metri sopra il suolo, buche scavate comprese. Fuori dalla zona, e dove non c'è una zona, il suolo è a zero.
fn lift(p: vec3<f32>) -> f32 {
    let size = vec2<i32>(textureDimensions(land));
    let at = p.xz * 2.0 + f32(size.x / 2);
    if (size.x < 2 || any(at < vec2<f32>(0.0)) || any(at >= vec2<f32>(size - 1))) { return p.y; }
    let i = vec2<i32>(floor(at));
    let f = fract(at);
    let top = size - 1;
    let a = mix(land_node(i, top), land_node(i + vec2<i32>(1, 0), top), f.x);
    let b = mix(land_node(i + vec2<i32>(0, 1), top), land_node(i + 1, top), f.x);
    return p.y - mix(a, b, f.y);
}
// Quanto si è scavato in un punto, in metri, e quanto la terra è rivoltata (gli altri due canali di `land`).
fn dug_at(g: vec2<f32>) -> vec2<f32> {
    let size = vec2<i32>(textureDimensions(land));
    let at = g * 2.0 + f32(size.x / 2);
    if (size.x < 2 || any(at < vec2<f32>(0.0)) || any(at >= vec2<f32>(size - 1))) { return vec2<f32>(0.0); }
    let i = vec2<i32>(floor(at));
    let f = fract(at);
    let a = mix(textureLoad(land, i, 0).ba, textureLoad(land, i + vec2<i32>(1, 0), 0).ba, f.x);
    let b = mix(textureLoad(land, i + vec2<i32>(0, 1), 0).ba, textureLoad(land, i + 1, 0).ba, f.x);
    return mix(a, b, f.y) * vec2<f32>(255.0 / 32.0, 1.0);
}
// Che cosa c'è vicino (vedi foot.rs): x muro, 1 a contatto e 0 a un metro e mezzo; y tronco, 0 a due metri; z sotto una chioma.
fn foot_at(g: vec2<f32>) -> vec4<f32> {
    let size = vec2<i32>(textureDimensions(foot));
    if (size.x < 2) { return vec4<f32>(0.0); }
    let at = g * 2.0 - 0.5;
    let i = vec2<i32>(floor(at)) + size / 2;
    let f = fract(at);
    let top = size - 1;
    let a = mix(textureLoad(foot, clamp(i, vec2<i32>(0), top), 0), textureLoad(foot, clamp(i + vec2<i32>(1, 0), vec2<i32>(0), top), 0), f.x);
    let b = mix(textureLoad(foot, clamp(i + vec2<i32>(0, 1), vec2<i32>(0), top), 0), textureLoad(foot, clamp(i + 1, vec2<i32>(0), top), 0), f.x);
    return mix(a, b, f.y);
}

// Da dove viene la luce più forte: nell'elenco il sole può stare dopo la lampada che schiarisce le ombre.
fn brightest() -> vec3<f32> {
    var best = 0.0;
    var to = vec3<f32>(0.0, 1.0, 0.0);
    for (var i = 0u; i < lights.n_directional_lights; i++) {
        let much = lum(lights.directional_lights[i].color.rgb);
        if (much > best) {
            best = much;
            to = lights.directional_lights[i].direction_to_light.xyz;
        }
    }
    return to;
}
// Oltre le ombre vere: da un punto si risale verso il sole, e a ogni passo si guarda se la collina o ciò che ci sta sopra
// (quarto canale di `foot`, vedi land.rs) è più alto del raggio. Così le case e gli alberi lontani allungano l'ombra, e gira col sole.
fn long_shade(at: vec3<f32>, to: vec3<f32>, bias: f32) -> f32 {
    let size = vec2<i32>(textureDimensions(foot));
    let flat = length(to.xz);
    if (size.x < 2 || flat < 0.05 || to.y < 0.0) { return 0.0; }
    let dir = to.xz / flat;
    let climb = max(to.y / flat, 0.06);
    var dark = 0.0;
    var t = 1.6;
    for (var k = 0; k < 14; k++) {
        let q = vec3<f32>(at.x + dir.x * t, at.y + climb * t, at.z + dir.y * t);
        let i = vec2<i32>(floor(q.xz * 2.0)) + size / 2;
        if (any(i < vec2<i32>(0)) || any(i >= size)) { break; }
        let over = textureLoad(foot, i, 0).a * 25.5 - lift(q) - bias;
        // più è lontano ciò che fa ombra, più il bordo è morbido
        dark = max(dark, clamp(over / (0.4 + t * 0.05), 0.0, 1.0));
        if (dark > 0.98) { break; }
        t += 1.6 + t * 0.16;
    }
    return dark;
}

// La roccia si vede su pareti grandi: da lontano la trama si ripeterebbe a quadretti. Resta il suo colore medio, con strati
// larghi e macchie che non si ripetono.
fn crag_afar(b0: Bed, q: vec2<f32>, world: vec3<f32>, away: f32, foot: f32) -> Bed {
    var b = b0;
    let g = world.xz;
    let mean = textureSampleLevel(floor_tex, grain_sampler, q, CRAG * 2, 10.0).rgb;
    let y = world.y + dot(g, vec2<f32>(0.16, -0.10)) + 1.6 * noise(g * 0.09);
    let layer = noise(vec2<f32>(y * 0.7, 4.0));
    let blot = noise(g * 0.10 + 13.0) * 0.65 + mix(0.5, noise(g * 0.37 + 5.0), kept(0.37, foot)) * 0.35;
    // quattro tinte piatte, come da vicino
    let t = clamp(layer * 0.5 + blot * 0.5, 0.0, 0.999) * 6.0 - 1.0;
    let e = clamp(foot * 4.0, 0.02, 0.5);
    let tone = clamp(floor(t) + smoothstep(1.0 - e, 1.0, fract(t)), 0.0, 3.0) / 3.0;
    let much = smoothstep(14.0, 45.0, away) * 0.85;
    b.color = mix(b.color, mean * mean * (0.72 + 0.56 * tone), much);
    b.lean *= 1.0 - 0.6 * much;
    b.height = mix(b.height, 0.25 + 0.5 * blot, much);
    return b;
}

// `q` metri sulla superficie, `side` e `up` i suoi due versi nel mondo.
fn floor_at(world: vec3<f32>, n: vec3<f32>, q0: vec2<f32>, side: vec3<f32>, up: vec3<f32>, dx: vec2<f32>, dy: vec2<f32>, run: vec2<f32>) -> Floor {
    let g = world.xz;
    let off = view.world_position - world;
    let away = length(off);
    let foot = max(length(dx), length(dy));
    // le stesse righe in meadow.rs (`bare`), coi ciuffi. Il bordo di una chiazza è sfrangiato fino alla misura di un ciuffo
    let rag = (noise(g * 1.9 + 9.0) - 0.5) * 0.17 * kept(1.9, foot) + (noise(g * 6.1 + 27.0) - 0.5) * 0.15 * kept(6.1, foot);
    let wide = noise(g * 0.021 + 40.0) * 0.45 + noise(g * 0.083 + 3.0) * 0.33 + noise(g * 0.41 + 14.0) * 0.22 + rag;
    let some = noise(g * 0.13 + 70.0) * 0.55 + noise(g * 0.52 + 8.0) * 0.45 + rag;
    let stony = smoothstep(0.35, 0.65, noise(g * 0.19 + 21.0) * 0.6 + noise(g * 0.9 + 33.0) * 0.4);
    var all: array<f32, 10>;
    var burnt = 0.0;
    var river = 0.0;
    // la mappa ha caselle di mezzo metro: si sfumano tra loro, e dove si toccano decide il rilievo
    let size = vec2<i32>(textureDimensions(paint));
    if (size.x > 1) {
        let hand = (vec2<f32>(noise(g * 1.3), noise(g * 1.3 + 31.0)) - 0.5) * 0.8;
        let at = (g + hand) * 2.0 - 0.5;
        let i = vec2<i32>(floor(at)) + size / 2;
        let f = fract(at);
        for (var k = 0; k < 4; k++) {
            let o = vec2<i32>(k & 1, k >> 1u);
            let much = select(1.0 - f.x, f.x, o.x == 1) * select(1.0 - f.y, f.y, o.y == 1);
            let id = u32(textureLoad(paint, clamp(i + o, vec2<i32>(0), size - 1), 0).r * 255.0 + 0.5);
            let lush = select(0.0, 0.08, id == GRASS);
            burnt += select(0.0, much, id == ASH);
            river += select(0.0, much, id == WATER);
            mixed(&all, id, much, smoothstep(0.42, 0.66, wide - lush), smoothstep(0.57, 0.70, some - lush), stony);
        }
    } else {
        mixed(&all, 0u, 1.0, smoothstep(0.42, 0.66, wide), smoothstep(0.57, 0.70, some), stony);
    }
    // le cause: dove si passa l'erba sparisce, dove l'acqua si ferma è verde e poi fango, dove è ripido affiora la roccia
    var why = cause_at(g);
    why = clamp(why + vec4<f32>(rag * 1.2, rag * 1.8, rag * 2.0, 0.0) * smoothstep(vec4<f32>(0.0), vec4<f32>(0.25), why), vec4<f32>(0.0), vec4<f32>(1.0));
    let soft = 1.0 - min(all[PAVED] + burnt, 1.0);
    let lush = smoothstep(0.15, 0.60, max(why.x, why.w)) * soft;
    all[LUSH] += all[DRY] * lush;
    all[DRY] *= 1.0 - lush;
    let trod = smoothstep(0.30, 0.75, why.z) * soft * 0.9;
    let mud = smoothstep(0.62, 0.86, why.x) * soft * (1.0 - river);
    for (var k = 0; k < BEDS; k++) { all[k] *= 1.0 - max(select(trod, trod * 0.2, k == GRAVEL || k == PEBBLES), mud); }
    all[DIRT] += trod * (1.0 - mud) * mix(1.0, 0.5, stony);
    all[GRAVEL] += trod * (1.0 - mud) * 0.6 * stony;
    all[MUD] += mud;
    // al piede di un muro gocciola e non si taglia: una striscia di terra battuta coi calcinacci, poi l'erba più grassa.
    // Attorno ai tronchi e sotto le chiome foglie cadute e terra ombrosa
    var by = foot_at(g);
    by = clamp(by + vec4<f32>(rag * 1.1, rag * 1.1, rag * 1.4, 0.0) * smoothstep(vec4<f32>(0.0), vec4<f32>(0.2), by), vec4<f32>(0.0), vec4<f32>(1.0));
    let sill = smoothstep(0.70, 0.90, by.x) * (1.0 - river);
    // le foglie si diradano a mucchietti, senza un bordo netto
    let strewn = noise(g * 2.7 + 5.0) * 0.55 + noise(g * 8.3 + 19.0) * 0.45;
    let shade = max(smoothstep(0.30, 1.05, by.y + (strewn - 0.5) * 1.1 * smoothstep(0.05, 0.4, by.y)), smoothstep(0.35, 0.95, by.z) * 0.55 * smoothstep(0.35, 0.65, some)) * (1.0 - river);
    for (var k = 0; k < BEDS; k++) { all[k] *= (1.0 - sill * select(0.92, 0.45, k == PAVED)) * (1.0 - shade * select(0.80, 0.2, k == LEAVES || k == PAVED)); }
    all[DIRT] += sill * mix(0.85, 0.45, stony) + shade * 0.40;
    all[GRAVEL] += sill * 0.55 * stony;
    all[LEAVES] += shade * 0.75;
    let fat = smoothstep(0.15, 0.55, by.x) * (1.0 - sill) * soft * (1.0 - trod);
    all[LUSH] += all[DRY] * fat;
    all[DRY] *= 1.0 - fat;
    // sulle pareti ripide l'erba non regge: resta la terra tagliata, o gli strati di roccia. Ai piedi, i sassi caduti
    let steep = 1.0 - smoothstep(0.62, 0.82, n.y + (some - 0.5) * 0.2);
    let rock = max(smoothstep(0.38, 0.62, why.y), steep * smoothstep(0.10, 0.35, why.y)) * soft;
    let scree = smoothstep(0.12, 0.34, why.y) * (1.0 - rock) * soft * smoothstep(0.35, 0.65, stony);
    let cut = max(steep, rock);
    for (var k = 0; k < BEDS; k++) { all[k] *= (1.0 - cut) * (1.0 - 0.7 * scree); }
    all[GRAVEL] += scree * 0.9 * (1.0 - cut);
    all[DIRT] += steep * (1.0 - rock) * 0.55;
    all[CLODS] += steep * (1.0 - rock) * 0.60;
    all[CRAG] += rock;
    // dove si è scavato, e sulle pareti delle gallerie, si vede com'è fatta la terra: in alto humus scuro, poi zolle, poi
    // ghiaia, e sotto la crosta la roccia. Gli strati ondeggiano, e non c'è mai una riga dritta
    let got = dug_at(g);
    let down = got.x + max(-lift(world) - 0.12, 0.0);
    let torn = max(smoothstep(0.03, 0.22, down), smoothstep(0.30, 0.62, got.y + rag * 1.4));
    if (torn > 0.01) {
        let level = down + (noise(vec2<f32>(g.x + g.y, world.y * 1.7) * 0.55) - 0.5) * 0.9 * smoothstep(0.2, 1.0, down) + rag * 1.6;
        let loam = 1.0 - smoothstep(0.25, 0.75, level);
        let stone = smoothstep(2.15, 2.75, level);
        let grit = smoothstep(1.15, 1.75, level) * (1.0 - stone);
        for (var k = 0; k < BEDS; k++) { all[k] *= 1.0 - torn; }
        all[DIRT] += torn * (loam * 0.75 + (1.0 - loam) * (1.0 - stone) * 0.42);
        all[CLODS] += torn * (loam * 0.30 + (1.0 - loam) * (1.0 - grit) * (1.0 - stone) * 0.80);
        all[GRAVEL] += torn * (grit * 0.85 + stone * 0.25 * smoothstep(0.75, 0.95, n.y));
        all[CRAG] += torn * stone * (1.0 - 0.45 * smoothstep(0.75, 0.95, n.y));
    }
    var first = 0;
    for (var k = 1; k < BEDS; k++) { if (all[k] > all[first]) { first = k; } }

    var q = q0 / BED_WIDE;
    let ddx = dx / BED_WIDE;
    let ddy = dy / BED_WIDE;
    let z = zone(q);
    var sun = 1.0;
    @if(!SEMPLICE && !LONTANO) {
        let near = 1.0 - smoothstep(6.0, 11.0, away);
        if (near > 0.0) {
            // lo sguardo scende nel rilievo finché non tocca: sassi e zolle coprono quello che hanno dietro
            let lod = log2(max(max(length(ddx), length(ddy)) * 1024.0, 1.0));
            let eye = off / away;
            let deep = BED_TALL[first] / BED_WIDE * near;
            let slide = -vec2<f32>(dot(eye, side), dot(eye, up)) / max(dot(eye, n), 0.30) * deep;
            var h = 1.0;
            var was = 0.0;
            for (var k = 0; k < 8; k++) {
                let gap = h - tall(first, q + slide * (1.0 - h), z, lod);
                if (gap <= 0.0) { h += 0.125 * gap / min(gap - was, -0.0001); break; }
                was = gap;
                h -= 0.125;
            }
            h = clamp(h, 0.0, 1.0);
            q += slide * (1.0 - h);
            // e il sole fa l'ombra di un filo d'erba sull'altro
            if (lights.n_directional_lights > 0u) {
                let to = lights.directional_lights[0].direction_to_light.xyz;
                let go = vec2<f32>(dot(to, side), dot(to, up)) / max(dot(to, n), 0.25) * deep;
                let mine = tall(first, q, z, lod);
                var hid = 0.0;
                for (var k = 1; k <= 4; k++) {
                    let rise = f32(k) * 0.13;
                    hid = max(hid, tall(first, q + go * rise, z, lod) - mine - rise);
                }
                sun = 1.0 - 0.62 * smoothstep(0.02, 0.22, hid) * near;
            }
        }
    }

    // si sommano solo le trame che contano, e dove due si contendono il posto vince la più alta, con un bordo netto
    var out = Floor(vec3<f32>(0.0), vec2<f32>(0.0), 0.0, 0.0, 0.0, sun, 0.0);
    @if(SEMPLICE) {
        var b = bed(first, q, z, ddx, ddy);
        if (first == CRAG && away > 14.0) { b = crag_afar(b, q, world, away, foot); }
        out = Floor(b.color, vec2<f32>(0.0), b.height, 0.6 + 0.4 * b.height, b.rough, 1.0, 0.0);
    }
    @if(!SEMPLICE) {
        var sum = 0.0;
        var top = 0.0;
        @if(TERRA_PRIMA) {
            var beds: array<Bed, 10>;
            for (var k = 0; k < BEDS; k++) {
                if (all[k] < 0.06) { all[k] = 0.0; continue; }
                beds[k] = bed(k, q, z, ddx, ddy);
                if (k == CRAG && away > 14.0) { beds[k] = crag_afar(beds[k], q, world, away, foot); }
                all[k] += beds[k].height * 0.35 * smoothstep(0.06, 0.30, all[k]);
                top = max(top, all[k]);
            }
            for (var k = 0; k < BEDS; k++) {
                let much = max(all[k] - top + 0.06, 0.0);
                if (all[k] <= 0.0 || much <= 0.0) { continue; }
                let b = beds[k];
                out.color += b.color * much;
                out.lean += b.lean * much;
                out.height += b.height * much;
                out.open += b.open * much;
                out.rough += b.rough * much;
                sum += much;
            }
        }
        // Prima solo quanto è alta ognuna, poi tutto il resto delle sole che si vedono: tenerle tutte e dieci in mano
        // costa alla scheda molto più dei conti
        @if(!TERRA_PRIMA) {
            var crag: Bed;
            for (var k = 0; k < BEDS; k++) {
                if (all[k] < 0.06) { all[k] = 0.0; continue; }
                var h = 0.0;
                if (k == CRAG) {
                    crag = bed(k, q, z, ddx, ddy);
                    if (away > 14.0) { crag = crag_afar(crag, q, world, away, foot); }
                    h = crag.height;
                } else {
                    h = bed_high(k, q, z, ddx, ddy);
                }
                all[k] += h * 0.35 * smoothstep(0.06, 0.30, all[k]);
                top = max(top, all[k]);
            }
            for (var k = 0; k < BEDS; k++) {
                let much = max(all[k] - top + 0.06, 0.0);
                if (all[k] <= 0.0 || much <= 0.0) { continue; }
                var b = crag;
                if (k != CRAG) { b = bed(k, q, z, ddx, ddy); }
                out.color += b.color * much;
                out.lean += b.lean * much;
                out.height += b.height * much;
                out.open += b.open * much;
                out.rough += b.rough * much;
                sum += much;
            }
        }
        out.color /= sum;
        out.lean /= sum;
        out.height /= sum;
        out.open /= sum;
        out.rough /= sum;
    }
    // solchi dell'aratro: creste alla luce, fondo umido
    let furrow = all[CLODS] * (1.0 - steep) * (1.0 - torn) * kept(1.25, foot);
    if (furrow > 0.05) {
        let across = vec2<f32>(-run.y, run.x);
        let u = (dot(g, across) / 0.8 + (noise(g * 0.7) - 0.5) * 0.25) * 6.2831853;
        out.color *= mix(1.0, 1.08 + 0.24 * cos(u), min(furrow, 1.0));
        out.lean += vec2<f32>(dot(vec3<f32>(across.x, 0.0, across.y), side), dot(vec3<f32>(across.x, 0.0, across.y), up)) * sin(u) * 0.34 * min(furrow, 1.0);
    }
    // macchie larghe di tinta: un prato non è mai tutto dello stesso verde
    let mood_a = noise(g * 0.047 + 90.0) * 0.6 + noise(g * 0.23 + 55.0) * 0.4;
    out.color *= mix(vec3<f32>(0.80, 0.84, 0.86), vec3<f32>(1.16, 1.08, 1.02), smoothstep(0.25, 0.75, mood_a));
    // la terra appena aperta è umida e scura in cima, e si schiarisce scendendo
    if (torn > 0.01) {
        let dark = mix(vec3<f32>(0.62, 0.54, 0.46), vec3<f32>(1.02, 0.95, 0.86), smoothstep(0.1, 1.9, down));
        out.color *= mix(vec3<f32>(1.0), dark, torn);
    }
    // dove si vede davvero l'acqua: nel letto dei fossi, e in mezzo al fango nelle impronte più fonde. La riva la fa il
    // rilievo, così i sassi alti restano fuori
    let low = 0.5 - out.height;
    let pool = smoothstep(0.80, 0.98, why.x) * soft * smoothstep(0.955, 0.985, n.y) * (1.0 - cut) * (1.0 - torn);
    // dove il letto scende ripido l'acqua non sta ferma a specchio: passa in rivoli fra i sassi
    let level = smoothstep(0.93, 0.985, n.y);
    let deep = max(river - mix(1.02, 0.52, level) + low * mix(1.3, 0.28, level), (pool - 0.72 + low * 1.1 + (some - 0.5) * 0.5) * 0.5 * step(0.02, pool));
    out.water = smoothstep(0.0, 0.05, deep);
    // la terra bagnata è scura e lucida, e il rilievo si chiude
    let wet = max(smoothstep(0.45, 0.92, why.x) * (1.0 - 0.7 * smoothstep(0.3, 0.9, all[LUSH])) * soft, smoothstep(0.05, 0.45, river)) * (1.0 - torn);
    out.color *= mix(vec3<f32>(1.0), vec3<f32>(0.58, 0.55, 0.52), wet);
    out.rough = mix(out.rough, 0.30 + 0.35 * out.height, wet);
    if (out.water > 0.0) {
        // più è fonda meno si vede il letto
        let murk = mix(0.25, 0.93, smoothstep(0.0, 0.34, deep));
        out.color = mix(out.color, mix(out.color * vec3<f32>(0.80, 0.84, 0.72), vec3<f32>(0.020, 0.026, 0.015), murk), out.water);
        out.lean *= 1.0 - out.water;
        out.open = mix(out.open, 1.0, out.water);
        out.sun = mix(out.sun, 1.0, out.water);
        out.rough = mix(out.rough, 1.0, out.water);
    }
    // contro un muro o un tronco arriva meno cielo
    out.color *= 1.0 - 0.42 * max(smoothstep(0.62, 1.0, by.x), 0.8 * smoothstep(0.60, 1.0, by.y));
    // il nido guasta la terra: più scura e spenta, ma si legge ancora
    let gray = dot(out.color, vec3<f32>(0.30, 0.59, 0.11));
    out.color = mix(out.color, mix(vec3<f32>(gray), out.color, 0.55) * vec3<f32>(0.66, 0.53, 0.48), burnt);
    return out;
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    @if(NUDA) {
        var flat_out: FragmentOutput;
        flat_out.color = vec4<f32>(0.2, 0.2, 0.2, 2.0 + distance(in.world_position.xyz, view.world_position));
        return flat_out;
    }
    var pbr = pbr_input_from_standard_material(in, is_front);

    // dallo spazio del mondo a quello del pezzo
    let m = mesh_functions::get_world_from_local(in.instance_index);
    let scale2 = dot(m[0].xyz, m[0].xyz);
    let back = transpose(mat3x3<f32>(m[0].xyz, m[1].xyz, m[2].xyz));
    var p = back * (in.world_position.xyz - m[3].xyz) / scale2;
    // la trama sta sulla membrana e si tende con lei: si risale al punto del polmone pieno
    let puff = mesh_functions::get_tag(in.instance_index);
    if ((puff >> 30u) == 1u || (puff >> 30u) == 2u) {
        let to = p;
        for (var k = 0; k < 4; k++) {
            let s = vec3<f32>(select(1.0, -1.0, (puff >> 30u) == 2u), 1.0, 1.0);
            p += (to - swell(p, puff)) / bulk(breath(p * s + vec3<f32>(1.45, 5.7, 0.4), how_full(puff))) * 0.85;
        }
    }
    let n = normalize(back * normalize(in.world_normal));
    @if(TURNO) let look = 7;
    @if(!TURNO) let look = i32(mood.dial.x + 0.5);
    let dx = dpdx(p);
    let dy = dpdy(p);
    let wdx = dpdx(in.world_position.xyz);
    let wdy = dpdy(in.world_position.xyz);
    let fluid = p;
    var w = pow(abs(n), vec3<f32>(5.0));
    w /= w.x + w.y + w.z;
    // la trama da un lato solo, e un materiale solo per punto
    @if(SEMPLICE) { w = select(select(vec3<f32>(0.0, 0.0, 1.0), vec3<f32>(0.0, 1.0, 0.0), w.y >= w.z), vec3<f32>(1.0, 0.0, 0.0), w.x > max(w.y, w.z)); }

    let ids = vec3<u32>(round(in.color.rgb * 255.0));
    var share = vec3<f32>(1.0 - in.uv.x - in.uv.y, in.uv.x, in.uv.y);
    @if(SEMPLICE) { share = select(select(vec3<f32>(0.0, 0.0, 1.0), vec3<f32>(0.0, 1.0, 0.0), share.y >= share.z), vec3<f32>(1.0, 0.0, 0.0), share.x >= max(share.y, share.z)); }
    let occl = in.color.a;
    let giant = mesh_functions::get_tag(in.instance_index) == 2u;

    // da vicino si aggiunge una grana più fine; le rotture hanno in più la loro
    let near = 1.0 - smoothstep(7.0, 16.0, distance(in.world_position.xyz, view.world_position));
    // sopra uno è una ferita: due sul taglio, e scende allontanandosi (vedi `exact` in mesh.rs)
    let cut = clamp(in.uv_b.x - 1.0, 0.0, 1.0);
    let torn = select(max(in.uv_b.x, 0.0), smoothstep(0.55, 0.95, cut), in.uv_b.x > 1.0);
    var crack: Tex;
    if (torn > 0.02) { crack = sample(p * 2.1 + 0.37, dx * 2.1, dy * 2.1, w, 2); }

    // che cosa c'è per terra qui: strada, solchi, foglie, acqua. I bordi sono mossi, mai a quadretti
    var patch_id = 0u;
    var run = vec2<f32>(1.0, 0.0);
    if (ids.x == GROUND) {
        let size = vec2<i32>(textureDimensions(paint));
        if (size.x > 1) {
            let q = in.world_position.xz;
            let hand = (vec2<f32>(noise(q * 1.3), noise(q * 1.3 + 31.0)) - 0.5) * 0.9 + (vec2<f32>(noise(q * 5.0), noise(q * 5.0 + 17.0)) - 0.5) * 0.4;
            let at = vec2<i32>(floor((q + hand) * 2.0)) + size / 2;
            if (all(at >= vec2<i32>(0)) && all(at < size)) {
                let got = textureLoad(paint, at, 0).rg * 255.0;
                patch_id = u32(got.r + 0.5);
                run = vec2<f32>(cos(got.g * 0.01227185), sin(got.g * 0.01227185));
            }
        }
    }

    // nella resa naturale il terreno ha le sue trame
    let real_floor = look == 7 && mood.shade.w > 1.5 && ids.x == GROUND && patch_id <= ASH;
    var ground: Floor;
    var side = vec3<f32>(1.0, 0.0, 0.0);
    var up = vec3<f32>(0.0, 0.0, 1.0);
    if (real_floor) {
        let wn = normalize(in.world_normal);
        // sulle pareti la trama si guarda di fronte, o si stirerebbe
        if (abs(wn.y) < 0.55) {
            up = vec3<f32>(0.0, 1.0, 0.0);
            if (abs(wn.x) > abs(wn.z)) { side = vec3<f32>(0.0, 0.0, 1.0); }
        }
        let at = in.world_position.xyz;
        ground = floor_at(at, wn, vec2<f32>(dot(at, side), dot(at, up)), side, up, vec2<f32>(dot(wdx, side), dot(wdx, up)), vec2<f32>(dot(wdy, side), dot(wdy, up)), run);
    }

    // laggiù la roccia la mette già `floor_at`: quella dei vertici sarebbe una lastra liscia col bordo a triangoli
    @if(LONTANO)
    if (real_floor && ids.y == 21u) { share.x += share.y; share.y = 0.0; }

    var wound = 0.0;
    var tex: array<Tex, 3>;
    var coats: array<Coat, 3>;
    var dressed = vec3<bool>(false);
    // solo i nemici di carne: i nidi hanno il loro aspetto
    let beast = look == 7 && mood.shade.w > 1.5 && table[3].deep.w < 0.5 && (mesh_functions::get_tag(in.instance_index) & 31u) == 1u;
    // una bestia alta come una casa: le chiazze sono grandi come lei, e si vedono da più lontano
    let huge = beast && (mesh_functions::get_tag(in.instance_index) & 128u) != 0u;
    let far_ = select(1.0, 2.2, huge);
    // quanto ci si trova sul confine fra due materie: 1 a metà strada
    let seam = clamp((1.0 - max(share.x, max(share.y, share.z))) * 2.2, 0.0, 1.0);
    var damp_ = 0.0;
    for (var k = 0; k < 3; k++) {
        if (share[k] < 0.01) { share[k] = 0.0; continue; }
        if (real_floor && ids[k] == GROUND) {
            tex[k] = Tex(vec3<f32>(0.0), ground.height, 0.5);
            share[k] = share[k] + (ground.height - 0.5) * 0.55 * smoothstep(0.0, 0.3, share[k]);
            continue;
        }
        @if(!LONTANO)
        if (look == 7 && mood.shade.w > 1.5) {
            let l = coat_of(ids[k], ids.z, k);
            if (l >= 0) {
                // vena del legno e fibre seguono il verso del pezzo
                if (ids[k] == WOOD_X) {
                    coats[k] = coat(p.yxz, dx.yxz, dy.yxz, w.yxz, l);
                    coats[k].push = coats[k].push.yxz;
                } else if (ids[k] == WOOD_Z || ids[k] == MUSCLE_Z) {
                    coats[k] = coat(p.xzy, dx.xzy, dy.xzy, w.xzy, l);
                    coats[k].push = coats[k].push.xzy;
                } else if (ids.z == 203u) {
                    // tronchi larghi metri: placche tre volte più grandi
                    coats[k] = coat(p / 3.0, dx / 3.0, dy / 3.0, w, l);
                } else {
                    coats[k] = coat(p, dx, dy, w, l);
                }
                dressed[k] = true;
                tex[k] = Tex(vec3<f32>(0.0), 0.5, 0.5);
                share[k] = share[k] + (coats[k].height - 0.5) * 0.55 * smoothstep(0.0, 0.3, share[k]);
                if (beast && ids[k] == 76u) {
                    // la pelle finisce a brandelli, non con un orlo tondo
                    share[k] += ((slope(p * 21.0 + 5.0).x - 0.5) * 1.1 + (slope(p * 52.0).x - 0.5) * 0.5) * smoothstep(0.0, 0.3, share[k]);
                }
                continue;
            }
        }
        if (ids.z == LEAFY && ((ids[k] >= 53u && ids[k] <= 55u) || (ids[k] >= 57u && ids[k] <= 59u))) {
            // una foglia vera è già piegata e sagomata: la trama del cuoio ci farebbe crepe a ragnatela
            tex[k] = Tex(vec3<f32>(0.0), 0.5, 0.5);
            continue;
        }
        let d = table[ids[k]].detail;
        // la vena del legno segue il verso della trave
        if (ids[k] == WOOD_X) {
            tex[k] = sample(p.yxz * d.y, dx.yxz * d.y, dy.yxz * d.y, w.yxz, i32(d.x));
            tex[k].push = tex[k].push.yxz;
        } else if (ids[k] == WOOD_Z || ids[k] == MUSCLE_Z) {
            tex[k] = sample(p.xzy * d.y, dx.xzy * d.y, dy.xzy * d.y, w.xzy, i32(d.x));
            tex[k].push = tex[k].push.xzy;
        } else {
            tex[k] = sample(p * d.y, dx * d.y, dy * d.y, w, i32(d.x));
        }
        if (near > 0.01 && (look < 5 || mood.shade.w > 1.5) && ids[k] != GROUND && d.x != 8.0) {
            let f = d.y * 3.3;
            let fine = sample(p.zxy * f, dx.zxy * f, dy.zxy * f, w.zxy, i32(d.x));
            tex[k].push += fine.push.yzx * 0.55 * near;
            tex[k].height += (fine.height - 0.5) * 0.45 * near;
            tex[k].tint += (fine.tint - 0.5) * 0.30 * near;
        }
        // il confine tra due materiali segue il rilievo invece della griglia
        share[k] = share[k] + (tex[k].height - 0.5) * 0.55 * smoothstep(0.0, 0.3, share[k]);
    }
    // sulla creatura una carne sfuma nell'altra, senza bordi da mimetica
    let top = max(share.x, max(share.y, share.z)) - select(0.13, 0.55, giant && mood.shade.w > 1.5);
    share = max(share - top, vec3<f32>(0.0));
    share /= share.x + share.y + share.z;

    var color = vec3<f32>(0.0);
    var shadow = vec3<f32>(0.0);
    var high = vec3<f32>(0.0);
    var plain = vec3<f32>(0.0);
    var glow = vec3<f32>(0.0);
    var push = vec3<f32>(0.0);
    var rough = 0.0;
    var metal = 0.0;
    var cavity = 0.0;
    var swell = 0.0;
    // quanto la terra ha coperto la materia sotto
    var settled = 0.0;
    for (var k = 0; k < 3; k++) {
        if (share[k] <= 0.0) { continue; }
        if (real_floor && ids[k] == GROUND) {
            // le zolle smosse dagli scavi scuriscono appena
            color += ground.color * 1.25 * mix(0.60, 1.0, ground.open) * ground.sun * mix(1.0, 0.72, torn) * share[k];
            plain += table[GROUND].color.rgb * share[k];
            rough += ground.rough * share[k];
            cavity += ground.open * share[k];
            continue;
        }
        var row_id = ids[k];
        if (row_id == GROUND && patch_id != 0u) { row_id = patch_id; }
        let r = table[row_id];
        var t = tex[k];
        var c = r.color.rgb * mix(1.0, 0.62 + 0.76 * t.tint, mood.dial.y);
        var ro = r.color.a + (0.5 - t.height) * 0.25;
        var me = r.dirt.a;
        var pit = 1.0;
        if (dressed[k]) {
            let s = coats[k];
            // il muro di sassi ha i colori suoi, le altre trame prendono quello della materia
            c = select(r.color.rgb * s.color * 4.0, s.color * 1.15, (ids.z == RUBBLE && ids[k] == 10u) || ids[k] == 21u);
            ro = clamp(s.rough + (r.color.a - 0.9) * 0.25, 0.1, 1.0);
            t.push = s.push * 2.3 / max(r.detail.z, 0.05);
            pit = mix(0.45, 1.0, s.open);
            c *= mix(0.72, 1.0, s.open);
            // il tempo: macchie larghe metri, e l'acqua che scende lascia righe scure
            let q = vec2<f32>(p.x + p.z * 0.83, p.y);
            if (r.detail.x == 2.0) {
                let wide = noise(q * 0.55 + 3.0) * 0.6 + noise(q * 1.7 + 19.0) * 0.4;
                let run = noise(vec2<f32>(q.x * 3.1, q.y * 0.28)) * 0.6 + noise(vec2<f32>(q.x * 9.0, q.y * 0.6 + 7.0)) * 0.4;
                c *= mix(0.86, 1.10, wide);
                c = mix(c, c * vec3<f32>(0.62, 0.60, 0.54), smoothstep(0.56, 0.80, run) * 0.60);
            }
        }

        if (ids[k] == STONE) {
            let b = brick(p.xy);
            let e = 0.006;
            let slope = vec2<f32>(brick(p.xy + vec2<f32>(e, 0.0)).x, brick(p.xy + vec2<f32>(0.0, e)).x) - b.x;
            t.push -= vec3<f32>(slope / e * 0.018, 0.0);
            // ogni blocco ha la sua tinta e la sua inclinazione
            let id = b.yz;
            c *= mix(vec3<f32>(0.72, 0.74, 0.78), vec3<f32>(1.18, 1.10, 0.96), hash(id + 3.0));
            t.push += (vec3<f32>(hash(id + 11.0), hash(id + 17.0), hash(id + 23.0)) - 0.5) * 0.12;
            c = mix(r.dirt.rgb * 1.6, c, b.x);
            pit = mix(0.55, 1.0, b.x);
            // colature e muschio secco
            let stain = smoothstep(0.50, 0.75, noise(vec2<f32>(p.x * 2.2 + p.z * 3.0, p.y * 0.7)));
            c = mix(c, c * vec3<f32>(0.62, 0.56, 0.44), stain * 0.7);
        }
        if (look == 7 && ids[k] == IRON) {
            // vernice vecchia: salta a chiazze, sotto è ruggine, e la ruggine cola
            let q = vec2<f32>(p.x + p.z * 0.8, p.y);
            let run = noise(vec2<f32>(q.x * 7.0, q.y * 0.9));
            let eaten = noise(q * 1.7 + p.z) * 0.55 + noise(q * 6.5 + 20.0) * 0.25 + run * 0.20;
            var rust = smoothstep(0.50, 0.58, eaten + (0.5 - t.height) * 0.18);
            var edge = smoothstep(0.45, 0.50, eaten) * (1.0 - rust);
            var ferric = mix(vec3<f32>(0.115, 0.040, 0.018), vec3<f32>(0.30, 0.115, 0.036), noise(q * 11.0) * 0.6 + t.tint * 0.4);
            if (mood.shade.w > 1.5) {
                // lamiera zincata: la ruggine è a grana fine e lascia un alone lungo dove cola
                let grain = noise(q * 24.0 + 9.0);
                let speck = noise(q * 67.0 + 2.0);
                let gone = eaten * 0.62 + grain * 0.22 + speck * 0.16;
                rust = smoothstep(0.545, 0.60, gone) * mix(0.75, 1.0, speck);
                edge = 0.0;
                ferric = mix(vec3<f32>(0.052, 0.027, 0.018), vec3<f32>(0.135, 0.062, 0.031), grain * 0.6 + speck * 0.4);
                let halo = smoothstep(0.44, 0.58, gone) * 0.45 + smoothstep(0.55, 0.80, noise(vec2<f32>(q.x * 16.0, q.y * 0.6))) * 0.40;
                c = mix(c * mix(0.85, 1.12, noise(q * 9.0)), vec3<f32>(0.110, 0.076, 0.052), halo);
            }
            c = mix(c * mix(1.0, 0.72, smoothstep(0.52, 0.78, run)), ferric, rust) * (1.0 - 0.35 * edge);
            ro = mix(ro, 0.93, rust);
            me = mix(me, 0.0, rust);
        }
        if (look == 7 && ids[k] == CONCRETE && !dressed[k]) {
            // acqua che cola, basi umide e muffa
            let q = vec2<f32>(p.x + p.z * 0.8, p.y);
            let run = noise(vec2<f32>(q.x * 5.0, q.y * 0.5)) * 0.7 + noise(q * 2.1 + 5.0) * 0.3;
            let blot = noise(q * 0.8 + 31.0);
            c *= mix(vec3<f32>(1.10, 1.06, 0.98), vec3<f32>(0.80, 0.84, 0.78), blot);
            c = mix(c, c * vec3<f32>(0.44, 0.45, 0.38), smoothstep(0.54, 0.74, run) * 0.85);
        }
        if (ids[k] == GROUND) {
            // macchie larghe e dune basse, per non vedere la ripetizione
            let big = noise(p.xz * 0.13) * 0.6 + noise(p.xz * 0.47 + 9.0) * 0.4;
            @if(!SEMPLICE) let far = sample(p * 0.07, dx * 0.07, dy * 0.07, w, 2);
            @if(SEMPLICE) let far = Tex(vec3<f32>(0.0), 0.5, 0.5);
            c *= mix(vec3<f32>(0.62, 0.60, 0.60), vec3<f32>(1.22, 1.14, 1.02), big) * (0.75 + 0.5 * far.tint);
            t.push = t.push * 0.75 + far.push * 0.8;
            let world = in.world_position.xyz;
            if (look == 1 || look == 4) {
                // pezze di terra dipinta; dove mancano restano intonaco e disegno
                let q = world.xz;
                let day = cells((q + (vec2<f32>(noise(q * 0.5), noise(q * 0.5 + 30.0)) - 0.5) * 2.2) * 0.105);
                let gone = day.y + 0.16 * (noise(q * 0.9) - 0.5) + 0.05 * (noise(q * 5.0) - 0.5);
                let laid = smoothstep(0.30, 0.325, gone);
                // giuntura tra le pezze: solco più scuro
                c *= mix(0.55, 1.0, smoothstep(0.004, 0.016, day.x));
                let bare = vec3<f32>(0.46, 0.38, 0.28) * (0.70 + 0.45 * t.tint) * (0.85 + 0.3 * noise(q * 2.3));
                let o = q + vec2<f32>(3.0, 4.0);
                let ring = length(o);
                var line = max(stroke(ring - 9.0, 0.035, q), max(stroke(ring - 9.45, 0.018, q + 5.0), stroke(ring - 19.0, 0.045, q + 9.0)));
                line = max(line, max(stroke(o.x, 0.028, q + 3.0), stroke(o.y, 0.028, q + 13.0)));
                line = max(line, max(stroke((o.x + o.y) * 0.7071, 0.020, q + 23.0), stroke((o.x - o.y) * 0.7071, 0.020, q + 33.0)));
                let grid = (fract((o + 0.5) * 0.5) - 0.5) * 2.0;
                line = max(line, 0.55 * max(stroke(grid.x, 0.012, q + 7.0), stroke(grid.y, 0.012, q + 17.0)));
                // ogni pezza ha la sua terra: ocra, bruciata, verde
                c *= mix(vec3<f32>(1.08, 0.88, 0.74), vec3<f32>(0.72, 0.86, 0.80), smoothstep(0.35, 0.95, day.y));
                c *= 0.72 + 0.55 * noise(vec2<f32>(q.x * 1.3 + q.y * 0.5, q.y * 7.0 - q.x * 2.5));
                c = mix(mix(bare, vec3<f32>(0.34, 0.065, 0.030), line * 0.85), c, laid);
                c = mix(c, c * vec3<f32>(0.70, 0.50, 0.46), line * laid * 0.45);
                if (look == 4) {
                    // secchiate d'acqua: poche pozze che riflettono i fari
                    let wet = smoothstep(0.60, 0.68, noise(q * 0.30 + 3.0) * 0.7 + noise(q * 1.1) * 0.3);
                    c *= mix(1.0, 0.45, wet);
                    ro = mix(ro, 0.13, wet);
                    t.push *= mix(1.0, 0.12, wet);
                }
            } else if (look == 2) {
                // chiazze lavate: scure e lucide, prendono la luce dei fari
                let wet = smoothstep(0.46, 0.60, noise(world.xz * 0.22 + 3.0) * 0.65 + noise(world.xz * 0.9) * 0.35);
                c *= mix(1.0, 0.42, wet);
                ro = mix(ro, 0.16, wet);
                t.push *= mix(1.0, 0.16, wet);
            } else if (look == 5) {
                // vernice colata a chiazze: opaca o a specchio
                let q = world.xz;
                let pool = smoothstep(0.49, 0.50, noise(q * 0.30 + 3.0) * 0.7 + noise(q * 1.1) * 0.3);
                c = r.color.rgb * mix(1.0, 0.5, pool) * mix(0.75, 1.0, smoothstep(0.50, 0.52, big));
                // polvere d'oro soffiata sulla lacca ancora fresca
                let cloud = noise(q * 0.45 + 60.0) * 0.65 + noise(q * 1.7 + 9.0) * 0.35;
                let many = smoothstep(0.52, 0.85, cloud);
                var g = vec2<f32>(0.0);
                var fleck = 0.0;
                for (var j = 0; j < 2; j++) {
                    // due misure di scaglia, ognuna un ritaglio storto girato a caso
                    let u = q * (9.0 + 11.0 * f32(j)) + f32(j) * 31.0;
                    let id = floor(u);
                    let turn = hash(id + 5.0) * 6.283;
                    let o = fract(u) - 0.35 - 0.3 * vec2<f32>(hash(id), hash(id + 9.0));
                    let v = vec2<f32>(o.x * cos(turn) + o.y * sin(turn), o.y * cos(turn) - o.x * sin(turn));
                    let shape = max(abs(v.x) * (1.0 + hash(id + 13.0)), abs(v.y + v.x * 0.6)) - 0.06 - 0.20 * hash(id + 21.0);
                    let on = step(shape, 0.0) * step(1.0 - 0.75 * many, hash(id + 3.0));
                    if (on > fleck) { fleck = on; g = id; }
                }
                fleck *= 1.0 - smoothstep(22.0, 40.0, distance(world, view.world_position));
                c = mix(c, vec3<f32>(0.80, 0.42, 0.08) * (0.5 + hash(g + 7.0)), fleck);
                ro = mix(0.90, 0.10, pool);
                t.push *= 1.0 - pool;
            } else if (look == 6) {
                // sporco che non si vedeva: schizzi, strisciate, impronte di chi ha pulito male
                let q = world.xz;
                let blot = noise(q * 0.55 + 7.0) * 0.6 + noise(q * 1.9) * 0.3 + noise(q * 6.0) * 0.1;
                let stain = smoothstep(0.60, 0.66, blot);
                let ring = stain * (1.0 - 0.75 * smoothstep(0.66, 0.74, blot));
                let g = floor(q * 5.0);
                let drop = 1.0 - smoothstep(0.10, 0.16 + 0.1 * hash(g + 5.0), distance(fract(q * 5.0), vec2<f32>(0.3 + 0.4 * hash(g), 0.3 + 0.4 * hash(g + 9.0))));
                let spray = drop * step(0.80, hash(g + 3.0) * 0.6 + blot * 0.75);
                let wipe = smoothstep(0.62, 0.70, noise(vec2<f32>(q.x * 0.7 + q.y * 0.5, q.y * 6.0 - q.x * 7.0))) * smoothstep(0.52, 0.60, noise(q * 0.35 + 20.0));
                let which = noise(q * 0.12 + 50.0);
                let paint = mix(vec3<f32>(0.10, 0.75, 0.32), vec3<f32>(1.0, 0.22, 0.03), smoothstep(0.45, 0.55, which));
                c = r.color.rgb * (0.6 + 0.8 * t.tint) + paint * (ring * 0.55 + spray * 0.8 + wipe * 0.16);
                ro = 0.25;
            } else if (look == 3) {
                // terreno a campitura, con poche pennellate secche
                let q = world.xz;
                let dry = noise(vec2<f32>(q.x * 0.5 + q.y * 0.25, q.y * 4.2 - q.x * 1.4));
                c = r.color.rgb * mix(1.0, 0.70, smoothstep(0.66, 0.69, dry)) * mix(1.0, 0.80, smoothstep(0.52, 0.54, big));
            } else if (look == 7 && patch_id >= PLOW) {
                let q = world.xz;
                let side = vec2<f32>(-run.y, run.x);
                let away = distance(world, view.world_position);
                let close = 1.0 - smoothstep(9.0, 26.0, away);
                // le onde della sabbia righerebbero di scuro strade e prati
                t.push *= 0.25;
                t.height = mix(0.52, t.height, 0.25);
                if (patch_id == PLOW) {
                    // solchi: creste chiare, fondo umido, zolle
                    let u = dot(q, side) / 0.8 + (noise(q * 0.7) - 0.5) * 0.25;
                    let h = abs(fract(u) - 0.5) * 2.0;
                    var dirt = vec2<f32>(0.0);
                    if (close > 0.0) { dirt = cells(q * 3.7); }
                    let lift = smoothstep(0.20, 0.75, h) * (0.75 + 0.35 * dirt.y);
                    c *= mix(0.80, mix(0.50, 1.20, lift), close);
                    let lean = sign(fract(u) - 0.5) * smoothstep(0.08, 0.4, h) * (1.0 - smoothstep(0.7, 0.95, h));
                    t.push += vec3<f32>(side.x, 0.0, side.y) * lean * 0.7 * close;
                } else if (patch_id == LITTER) {
                    // foglie cadute: ognuna una scheggia di colore, a chiazze il muschio
                    var a = vec2<f32>(0.0);
                    if (close > 0.0) { a = cells(q * 3.1 + noise(q * 0.9) * 2.0); }
                    let b = cells(q * 5.3 + 40.0);
                    let hue = mix(vec3<f32>(0.62, 0.50, 0.42), vec3<f32>(1.45, 1.10, 0.62), step(0.5, a.y));
                    let leaf = mix(vec3<f32>(1.0), hue * (0.7 + 0.6 * b.y) * mix(0.55, 1.0, smoothstep(0.02, 0.16, a.x)), close);
                    c *= leaf;
                    let moss = smoothstep(0.54, 0.62, noise(q * 0.21 + 11.0) * 0.7 + noise(q * 1.7) * 0.3);
                    c = mix(c, table[GRASS].color.rgb * (0.55 + 0.5 * t.tint) * (0.8 + 0.4 * b.y), moss * 0.8);
                } else if (patch_id == COBBLE && close <= 0.0) {
                    c *= 0.82;
                } else if (patch_id == COBBLE) {
                    // ciottoli tondi, ognuno con la sua tinta; tra l'uno e l'altro terra scura
                    let s = cells(q * 3.3);
                    let round = smoothstep(0.05, 0.24, s.x);
                    c = mix(c * 0.82, mix(r.dirt.rgb * 0.9, c * (0.70 + 0.62 * s.y), round), close);
                    ro = mix(ro, 0.55, round * close);
                    // bombati: il bordo di ogni ciottolo prende o perde il sole
                    let e = 0.03;
                    let dome = vec2<f32>(cells((q + vec2<f32>(e, 0.0)) * 3.3).x, cells((q + vec2<f32>(0.0, e)) * 3.3).x) - s.x;
                    t.push -= vec3<f32>(dome.x, 0.0, dome.y) / e * 0.10 * (1.0 - round) * close;
                } else if (patch_id == GRASS) {
                    // ciuffi stesi, e larghe zone bruciate dal sole
                    let blade = noise(vec2<f32>(q.x * 7.0 + q.y * 2.0, q.y * 2.6 - q.x * 1.2));
                    let tuft = smoothstep(0.40, 0.62, noise(q * 1.5 + 5.0) * 0.6 + blade * 0.4);
                    c *= mix(1.0, mix(0.70, 1.22, tuft), close);
                    c = mix(c, c * vec3<f32>(1.55, 1.12, 0.72), smoothstep(0.45, 0.65, noise(q * 0.07 + 20.0) * 0.7 + noise(q * 0.6) * 0.3));
                } else if (patch_id == WATER) {
                    // l'acqua scorre nel verso del letto: strisce lunghe e nette, schiuma dove si stringe
                    let along = dot(q, run);
                    let over = dot(q, side);
                    let w1 = noise(vec2<f32>(along * 0.55 - globals.time * 0.7, over * 3.2));
                    let w2 = noise(vec2<f32>(along * 1.3 - globals.time * 1.1, over * 5.5 + 9.0));
                    let line = w1 * 0.65 + w2 * 0.35;
                    c = r.color.rgb * mix(0.55, 1.0, smoothstep(0.42, 0.46, line));
                    c = mix(c, r.high.rgb * 0.8, smoothstep(0.68, 0.71, line) * mix(0.35, 0.9, close));
                    ro = 0.05;
                    t.push = vec3<f32>(0.0);
                } else {
                    c *= 0.6 + 0.7 * noise(q * 2.3);
                }
            } else if (look == 7) {
                // terra vera: fango secco che si crepa, ghiaia, e nelle conche pozze scure
                let q = world.xz;
                let damp = noise(q * 0.085 + 3.0) * 0.65 + noise(q * 0.37 + 14.0) * 0.27 + noise(q * 1.9) * 0.08;
                let flat = smoothstep(0.90, 0.97, normalize(in.world_normal).y);
                let close = 1.0 - smoothstep(18.0, 42.0, distance(world, view.world_position));
                c *= mix(vec3<f32>(1.16, 0.98, 0.78), vec3<f32>(0.84, 0.90, 0.96), smoothstep(0.35, 0.65, noise(q * 0.055 + 40.0)));
                // ghiaia: ogni sasso ha la sua tinta
                let bed = smoothstep(0.52, 0.66, noise(q * 0.21 + 70.0) * 0.7 + noise(q * 1.3 + 8.0) * 0.3) * close;
                if (bed > 0.0) {
                    let s = cells(q * 5.5);
                    let round = smoothstep(0.02, 0.22, s.x);
                    c = mix(c, c * (0.45 + 0.95 * round * (0.55 + 0.75 * s.y)), bed);
                }
                // crepe sul bordo delle pozze, dove il fango si ritira
                let shore = smoothstep(0.47, 0.53, damp) * (1.0 - smoothstep(0.60, 0.63, damp)) * flat * close * select(1.0, 0.0, mood.shade.w > 1.5);
                if (shore > 0.0) {
                    let s = cells((q + vec2<f32>(noise(q * 1.1), noise(q * 1.1 + 17.0)) * 1.1 + noise(q * 5.0) * 0.12) * 0.95);
                    let split = 0.010 + 0.030 * noise(q * 0.8 + 50.0);
                    // solo qualche crepa si apre: le altre sono appena segnate
                    let lip = smoothstep(split, split * 2.6, s.x + 0.05 * smoothstep(0.42, 0.60, noise(q * 0.55 + 90.0)));
                    c *= mix(1.0, mix(0.58, 1.0, lip), shore * smoothstep(0.40, 0.62, noise(q * 0.33 + 33.0)));
                }
                let mud = smoothstep(0.55, 0.61, damp) * flat;
                let pool = smoothstep(0.625, 0.640, damp) * flat;
                c *= mix(1.0, 0.62, mud) * mix(1.0, 0.55, pool);
                ro = mix(mix(ro, 0.48, mud), select(0.09, 0.42, mood.shade.w > 2.5), pool);
                t.push *= mix(1.0, 0.55, mud) * mix(1.0, 0.06, pool);
            }
        }

        if (ids[k] != STONE && ids[k] != GROUND && !dressed[k]) {
            // velo di polvere sulle facce rivolte in alto, macchie larghe ovunque
            let spot = noise(p.xy * 6.0 + p.z * 5.0) * 0.6 + noise(p.zy * 2.3 + p.x * 2.0 + 31.0) * 0.4;
            // un intonaco vero ha macchie larghe e leggere
            let plastered = mood.shade.w > 1.5 && ((ids[k] >= 49u && ids[k] <= 52u) || (ids[k] >= 70u && ids[k] <= 72u));
            c *= mix(1.0, select(0.62 + 0.70 * spot, 0.90 + 0.16 * noise(p.xy * 0.9 + p.z * 0.7) + 0.06 * spot, plastered), mood.dial.y);
            // osso e corazza ingialliti e bruciati a chiazze
            if (r.detail.x == 0.0) {
                c = mix(c, c * vec3<f32>(0.50, 0.36, 0.27), smoothstep(0.52, 0.78, spot + (0.5 - t.height) * 0.35));
            }
        }
        if (giant && mood.shade.w > 1.5) {
            // la creatura è lunga trecento metri: servono anche macchie e fibre grandi quanto lei
            let big = round_noise(p * 0.09 + 5.0, w) * 0.6 + round_noise(p * 0.31 + 40.0, w) * 0.4;
            let away = smoothstep(6.0, 30.0, distance(in.world_position.xyz, view.world_position));
            if (r.detail.x == 0.0) {
                // osso vecchio: sbiancato dove prende il sole, bruno a chiazze, sporco di sangue secco vicino alla carne
                let blot = round_noise(p * 0.55 + 20.0, w) * 0.5 + round_noise(p * 1.7, w) * 0.3 + round_noise(p * 5.0, w) * 0.2;
                c *= mix(vec3<f32>(1.16, 1.12, 1.04), vec3<f32>(0.52, 0.41, 0.31), smoothstep(0.42, 0.70, blot * 0.65 + (1.0 - big) * 0.35));
                c = mix(c, vec3<f32>(0.15, 0.035, 0.022), smoothstep(0.58, 0.74, round_noise(p * 0.21 + 77.0, w)) * smoothstep(0.40, 0.62, blot) * 0.5);
            } else if (ids[k] != MUSCLE && ids[k] != MUSCLE_Z && ids[k] != SINEW) {
                // mucosa: lividi larghi e capillari sottili
                let blot = round_noise(p * 0.8 + 20.0, w) * 0.6 + round_noise(p * 2.7, w) * 0.4;
                c *= mix(vec3<f32>(0.66, 0.56, 0.66), vec3<f32>(1.32, 1.22, 1.10), big * 0.5 + blot * 0.5);
                let thin = abs(round_noise(p * 0.9 + 31.0, w) - 0.5) + 0.35 * abs(round_noise(p * 3.1 + 11.0, w) - 0.5);
                c = mix(c, vec3<f32>(0.10, 0.016, 0.030), (1.0 - smoothstep(0.012, 0.050, thin)) * 0.55);
            } else {
                // fibre lunghe nel verso del muscolo, grasso tra un fascio e l'altro, lividi larghi
                let lay = select(vec3<f32>(1.0, 0.06, 1.0), vec3<f32>(1.0, 1.0, 0.06), ids[k] == MUSCLE_Z);
                let bent_p = p + (round_noise(p * 0.35 + 13.0, w) - 0.5) * 1.6;
                let thread = round_noise(bent_p * 2.4 * lay, w) * 0.55 + round_noise(bent_p * 6.5 * lay + 7.0, w) * 0.45;
                c *= mix(vec3<f32>(0.62, 0.55, 0.60), vec3<f32>(1.30, 1.24, 1.16), big) * mix(1.0, 0.50 + 1.0 * thread, mix(0.4, 1.0, away));
                let fat = smoothstep(0.60, 0.74, thread) * smoothstep(0.50, 0.72, round_noise(p * 0.27 + 60.0, w));
                c = mix(c, vec3<f32>(0.44, 0.31, 0.20), fat * 0.5);
            }
        }
        @if(!LONTANO)
        if (mood.shade.w > 1.5 && table[3].deep.w < 0.5 && (ids[k] == 3u || ids[k] == 8u || ids[k] == 76u || (ids[k] >= 32u && ids[k] <= 34u))) {
            // la carne non è mai una tinta sola: chiazze livide e di grasso, pori, umido
            let away = distance(in.world_position.xyz, view.world_position);
            let seen = 1.0 - smoothstep(18.0, 42.0, away / far_);
            if (seen > 0.0) {
                let p = p * select(1.0, 0.42, huge);
                let skin = ids[k] == 76u;
                let bed = slope(p * 2.6 + 11.0);
                let blot = slope(p * 7.0 + 40.0);
                if (skin) {
                    // pelle tesa, non fibra: la trama del muscolo lì sembrerebbe legno
                    c = mix(c, r.color.rgb * 0.95, 0.80 * seen);
                    t.push *= 1.0 - 0.75 * seen;
                }
                let livid = smoothstep(0.48, 0.66, bed.x * 0.65 + blot.x * 0.35);
                let fat = smoothstep(0.54, 0.62, (1.0 - bed.x) * 0.60 + (1.0 - blot.x) * 0.40);
                c *= mix(vec3<f32>(1.0), vec3<f32>(0.52, 0.34, 0.44), livid * select(0.45, 0.85, skin) * seen);
                if (skin) {
                    c = mix(c, vec3<f32>(0.46, 0.25, 0.135) * (0.65 + 0.7 * t.tint), fat * 0.55 * seen);
                }
                // il grasso è a noduli
                t.push -= blot.yzw * 0.55 * fat * select(0.0, 1.0, skin) * seen;
                let wet = smoothstep(0.45, 0.65, blot.x) * 0.7;
                @if(!SEMPLICE) {
                    let close = 1.0 - smoothstep(8.0, 18.0, away);
                    if (close > 0.0) {
                        // pori e bozzi della pelle
                        let grit = slope(p * 34.0 + 90.0);
                        c *= 1.0 + (grit.x - 0.5) * select(0.25, 0.55, skin) * close;
                        t.push -= grit.yzw * select(0.10, 0.28, skin) * close;
                    }
                }
                ro = mix(ro, 0.20, wet * seen);
            }
        }
        @if(!LONTANO)
        if (beast && ((huge && ids[k] == 75u) || ids[k] == 3u || ids[k] == 8u || ids[k] == 76u || ids[k] == 1u || ids[k] == 4u || (ids[k] >= 32u && ids[k] <= 34u))) {
            let away = distance(in.world_position.xyz, view.world_position);
            let seen = 1.0 - smoothstep(14.0, 34.0, away / far_);
            if (seen > 0.0) {
                let p0 = p;
                let p = p * select(1.0, 0.42, huge);
                let wide = slope(p * 4.3 + 71.0);
                let mid = slope(p * 13.0 + 23.0);
                let hollow = clamp((occl - 0.46) * 4.0, 0.0, 1.0);
                if (ids[k] == 1u || ids[k] == 4u) {
                    // osso vivo: bruno e unto dove esce dalla carne e negli incavi, chiaro dove si consuma, mai una linea disegnata
                    let grease = clamp(smoothstep(0.36, 0.64, wide.x * 0.6 + mid.x * 0.4) * select(0.75, 0.32, huge) + hollow * 0.8, 0.0, 1.0);
                    c = mix(c, c * vec3<f32>(0.40, 0.29, 0.21), grease * 0.95 * seen);
                    ro = mix(ro, 0.42, grease * 0.6 * seen);
                    damp_ += share[k] * 0.22 * grease * seen;
                } else if (ids[k] == 75u) {
                    // un polmone: membrana bagnata, livida dove è spessa, sangue scuro dove traspare
                    let thin = smoothstep(0.40, 0.66, wide.x * 0.6 + mid.x * 0.4);
                    c = mix(c * vec3<f32>(0.78, 0.62, 0.62), vec3<f32>(0.150, 0.026, 0.022) * (0.6 + 0.8 * mid.x), thin * 0.80 * seen);
                    let pale = smoothstep(0.54, 0.68, (1.0 - wide.x) * 0.55 + (1.0 - mid.x) * 0.45);
                    c = mix(c, vec3<f32>(0.400, 0.215, 0.150) * (0.6 + 0.8 * mid.x), pale * 0.60 * seen);
                    // tesa si assottiglia: la luce la passa, e le vene restano in vista
                    if ((puff >> 30u) != 0u) {
                        let s = vec3<f32>(select(1.0, -1.0, (puff >> 30u) == 2u), 1.0, 1.0);
                        let taut = breath(p0 * s + vec3<f32>(1.45, 5.7, 0.4), how_full(puff)).y;
                        c = mix(c * 0.70, c * vec3<f32>(1.10, 0.95, 0.90), taut);
                        // vene: rami scuri che si allargano con la pelle, e capillari attorno
                        let v1 = slope(p0 * 0.95 + wide.yzw * 0.10 + 11.0);
                        let v2 = slope(p0 * 2.7 + mid.yzw * 0.05 + 47.0);
                        let vein = max(1.0 - smoothstep(0.012, 0.045, abs(v1.x - 0.5)), 0.65 * (1.0 - smoothstep(0.015, 0.05, abs(v2.x - 0.5))));
                        c = mix(c, vec3<f32>(0.085, 0.010, 0.016), vein * (0.35 + 0.50 * taut) * seen);
                        t.push += v1.yzw * sign(v1.x - 0.5) * vein * 0.25 * seen;
                    }
                    t.push -= mid.yzw * 0.30 * seen;
                    c = mix(c, vec3<f32>(0.040, 0.006, 0.006), hollow * 0.85 * seen);
                    ro = mix(ro, 0.24, 0.8 * seen);
                    damp_ += share[k] * (0.45 + 0.50 * thin) * seen;
                } else if (ids[k] == 76u) {
                    // pelle sottile: grinze fitte che si incrociano, giallastra e spenta, rossa dove la carne sotto traspare
                    let bent_p = p + wide.yzw * 0.018;
                    let g1 = slope(vec3<f32>(bent_p.x * 46.0, bent_p.y * 15.0, bent_p.z * 46.0));
                    let g2 = slope(vec3<f32>(bent_p.x * 19.0, bent_p.y * 58.0, bent_p.z * 24.0) + 33.0);
                    let r1 = 1.0 - smoothstep(0.0, 0.16, abs(g1.x - 0.5));
                    let r2 = 1.0 - smoothstep(0.0, 0.13, abs(g2.x - 0.5));
                    let near = seen * (1.0 - smoothstep(7.0, 17.0, away));
                    c *= 1.0 - (0.10 * r1 + 0.08 * r2) * near;
                    t.push += (g1.yzw * sign(g1.x - 0.5) * r1 + g2.yzw * sign(g2.x - 0.5) * r2) * -0.26 * near;
                    c *= mix(vec3<f32>(1.0), vec3<f32>(0.98, 1.10, 1.04), seen);
                    // tre pelli in una: grasso giallo dove è spessa, livida, e quasi trasparente sul sangue
                    let kind = slope(p * 6.1 + 140.0);
                    let lard = smoothstep(0.52, 0.66, kind.x * 0.6 + (1.0 - mid.x) * 0.4);
                    c = mix(c, vec3<f32>(0.340, 0.215, 0.105) * (0.55 + 0.8 * mid.x), lard * 0.62 * seen);
                    let bruise = smoothstep(0.50, 0.64, (1.0 - kind.x) * 0.6 + (1.0 - wide.x) * 0.4);
                    c = mix(c, vec3<f32>(0.120, 0.050, 0.062) * (0.6 + 0.8 * mid.x), bruise * 0.60 * seen);
                    let thin = smoothstep(0.46, 0.64, wide.x * 0.55 + mid.x * 0.45);
                    c = mix(c, vec3<f32>(0.135, 0.024, 0.019) * (0.6 + 0.8 * mid.x), thin * 0.66 * seen);
                    c = mix(c, vec3<f32>(0.050, 0.010, 0.010), hollow * 0.85 * seen);
                    damp_ += share[k] * (0.22 + 0.60 * thin) * (0.4 + 1.2 * mid.x) * seen;
                } else {
                    // muscolo: velo opalino di fascia sul colmo dei fasci, sangue scuro fra uno e l'altro
                    let film = smoothstep(0.50, 0.68, wide.x * 0.62 + mid.x * 0.38) * (1.0 - hollow);
                    c = mix(c, vec3<f32>(0.225, 0.095, 0.078) * (0.55 + 0.9 * mid.x), film * 0.42 * seen);
                    c *= mix(1.0, (0.62 + 0.70 * slope(p * 9.0 + 3.0).x) * (0.80 + 0.42 * smoothstep(0.15, 0.85, coats[k].height)), seen);
                    // le fibre sono in rilievo, e prendono la luce una per una
                    t.push *= 1.0 + 0.15 * seen;
                    c = mix(c, vec3<f32>(0.030, 0.003, 0.004), hollow * 0.80 * seen);
                    damp_ += share[k] * (0.55 + 0.45 * film) * seen;
                }
                // sul confine fra due materie c'è sempre sangue rappreso, mai un taglio netto fra due tinte
                let ooze = smoothstep(0.18, 0.75, seam + (mid.x - 0.5) * 0.9);
                c = mix(c, vec3<f32>(0.062, 0.006, 0.006), ooze * select(0.72, 0.50, ids[k] == 1u || ids[k] == 4u) * seen);
                damp_ += share[k] * ooze * 0.5 * seen;
            }
        }
        // frattura fresca: più chiara e ruvida nelle materie dure, solo più mossa in quelle molli
        let hard = select(1.0, 0.0, r.detail.x == 1.0 || r.detail.x == 6.0 || r.detail.x == 8.0);
        t.push += crack.push * torn * mix(0.5, 1.7, hard);
        c *= 1.0 + torn * hard * (crack.tint - 0.32) * 0.9;
        ro = mix(ro, 0.95, torn * hard * 0.6);
        if (mood.shade.w > 1.5 && cut > 0.0 && (ids[k] == 3u || ids[k] == 8u || ids[k] == 76u || (ids[k] >= 32u && ids[k] <= 34u))) {
            // tutto il corpo è carne: una ferita si legge solo se quella intatta è secca e scura e quella aperta è viva.
            // Dal fuori al dentro: sangue che cola, un orlo chiaro di grasso strappato, polpa fresca e bagnata
            let rag = (noise(p.xy * 24.0 + p.z * 17.0) - 0.5) * 0.24 + (t.height - 0.5) * 0.08;
            let e = cut + rag * smoothstep(0.02, 0.20, cut);
            let blood = smoothstep(0.05, 0.30, e);
            c = mix(c, vec3<f32>(0.100, 0.004, 0.004), blood * 0.9);
            let lip = smoothstep(0.40, 0.50, e) * (1.0 - smoothstep(0.56, 0.68, e));
            c = mix(c, vec3<f32>(0.52, 0.27, 0.15) * (0.70 + 0.6 * t.tint), lip);
            wound = max(wound, smoothstep(0.58, 0.70, e) * share[k]);
            let pulp = mix(vec3<f32>(0.36, 0.020, 0.014), vec3<f32>(0.11, 0.004, 0.004), smoothstep(0.40, 0.75, noise(p.xy * 15.0 + p.z * 11.0) * 0.5 + (1.0 - t.height) * 0.5));
            c = mix(c, pulp, smoothstep(0.58, 0.70, e));
            ro = mix(ro, 0.22, blood);
        }
        if (look == 4 && torn * hard > 0.02) {
            // rotto, il colore salta: sotto c'è l'intonaco col disegno
            let bare = vec3<f32>(0.60, 0.51, 0.39) * (0.60 + 0.65 * crack.tint);
            let hatch = stroke(fract((p.x + p.y * 0.8 + p.z * 0.6) * 7.0) - 0.5, 0.075, p.xy * 4.0 + p.z * 3.0);
            c = mix(c, mix(bare, vec3<f32>(0.40, 0.055, 0.025), hatch * 0.85), smoothstep(0.15, 0.6, torn) * hard * 0.9);
        }
        if (ids.z == RUBBLE && ids[k] == 10u && !dressed[k]) {
            // sassi di ogni misura, murati a calce: ognuno col suo colore, tondo, e la calce rientra
            let q = select(p.xy, p.zy, w.x > w.z) * vec2<f32>(2.6, 4.2);
            let s = cells(q + noise(q * 1.3) * 0.35);
            let round = smoothstep(0.03, 0.20, s.x);
            c = mix(vec3<f32>(0.42, 0.37, 0.29) * (0.7 + 0.5 * t.tint), c * mix(vec3<f32>(0.62, 0.60, 0.60), vec3<f32>(1.35, 1.24, 1.05), s.y), round);
            let e = 0.05;
            let lean = vec2<f32>(cells(q + vec2<f32>(e, 0.0) + noise(q * 1.3) * 0.35).x, cells(q + vec2<f32>(0.0, e) + noise(q * 1.3) * 0.35).x) - s.x;
            let far_off = 1.0 - smoothstep(14.0, 40.0, distance(in.world_position.xyz, view.world_position));
            t.push -= select(vec3<f32>(lean, 0.0), vec3<f32>(0.0, lean.y, lean.x), w.x > w.z) / e * 0.35 * (1.0 - round) * far_off;
        }
        if (ids.z == BARK && k == 0 && !dressed[k]) {
            // corteccia di quercia: placche lunghe e strette, con spacchi scuri in mezzo
            let q = vec2<f32>(select(p.x, p.z, w.x > w.z) + 0.10 * noise(vec2<f32>(p.y * 2.3, 4.0)), p.y * 0.26) * 11.0;
            let bent_q = q + noise(q * 0.8) * 0.5;
            let s = cells(bent_q);
            let plate = smoothstep(0.02, 0.26, s.x);
            let away = 1.0 - smoothstep(10.0, 30.0, distance(in.world_position.xyz, view.world_position));
            c *= mix(1.0, mix(0.34, 1.0, plate) * (0.78 + 0.44 * s.y), away);
            let e = 0.06;
            let lean = vec2<f32>(cells(bent_q + vec2<f32>(e, 0.0)).x, cells(bent_q + vec2<f32>(0.0, e)).x) - s.x;
            t.push -= select(vec3<f32>(lean.x, lean.y * 0.3, 0.0), vec3<f32>(0.0, lean.y * 0.3, lean.x), w.x > w.z) / e * 0.30 * (1.0 - plate) * away;
        }
        if (ids[k] >= 53u && ids[k] <= 55u && ids.z != LEAFY) {
            // fogliame: ciocche che si accavallano, ognuna girata a modo suo. Da lontano resta la massa
            let near = 1.0 - smoothstep(12.0, 30.0, distance(in.world_position.xyz, view.world_position));
            if (near > 0.0) {
            var q = p.xy;
            if (w.x > w.y && w.x > w.z) { q = p.zy; } else if (w.y > w.z) { q = p.xz; }
            // come muschio, sopra un'altra materia, i cuscini sono piccoli
            if (k > 0 && (ids[0] < 53u || ids[0] > 55u)) { q *= 4.5; }
            let big = cells(q * 1.5 + noise(q * 2.1) * 0.7);
            let small = cells(q * 4.2 + noise(q * 5.0) * 0.6);
            c *= mix(1.0, (0.70 + 0.55 * big.y) * (0.78 + 0.45 * small.y) * mix(0.55, 1.0, smoothstep(0.02, 0.20, small.x)), near);
            t.push += (vec3<f32>(hash(vec2<f32>(small.y * 991.0, 3.0)), small.y, big.y) - 0.5) * 1.5 * near;
            }
        }
        // (le penne hanno 200 come terzo materiale, e restano pulite)
        // il metallo dell'angelo e delle armi ha lavorato: vernice che salta, unto che cola, ottone annerito
        @if(!SEMPLICE)
        if (look == 7 && mood.shade.w > 1.5 && ids.z != 200u && (ids[k] == 13u || ids[k] == 14u || ids[k] == 16u || ids[k] == 43u || ids[k] == 44u || ids[k] == 67u)) {
            let away = 1.0 - smoothstep(9.0, 24.0, distance(in.world_position.xyz, view.world_position));
            if (away > 0.0) {
                let q = vec2<f32>(p.x + p.z * 0.83, p.y - p.z * 0.37);
                let broad = noise(q * 7.0 + 3.0);
                let mid = noise(q * 23.0 + 11.0);
                let fine = noise(q * 71.0 + 5.0);
                let rubbed = clamp((0.47 - occl) * 5.0, 0.0, 1.0);
                // l'unto scende: strisce strette e lunghe
                let run = noise(vec2<f32>(q.x * 38.0, p.y * 4.5));
                c *= mix(1.0, mix(0.62, 1.10, broad * 0.6 + mid * 0.4), away);
                c = mix(c, r.dirt.rgb * 1.3, smoothstep(0.58, 0.82, run) * 0.50 * away);
                if (ids[k] == 67u || ids[k] == 13u || ids[k] == 14u) {
                    // sotto la vernice c'è il ferro, attorno alla scheggia un filo di fondo chiaro
                    let gone = broad * 0.34 + mid * 0.36 + fine * 0.30 + rubbed * 0.22 - select(0.0, 0.035, ids[k] == 13u);
                    let chip = smoothstep(0.600, 0.625, gone);
                    let lip = smoothstep(0.575, 0.598, gone) * (1.0 - chip);
                    c = mix(c, r.color.rgb * 1.25 + 0.02, lip * 0.6 * away);
                    c = mix(c, mix(vec3<f32>(0.060, 0.052, 0.046), vec3<f32>(0.092, 0.048, 0.028), smoothstep(0.45, 0.7, fine)), chip * away);
                    ro = mix(ro, 0.75, chip * away);
                    t.push *= 1.0 + chip * away;
                } else if (ids[k] == 44u) {
                    let patina = smoothstep(0.42, 0.66, broad * 0.5 + mid * 0.3 + t.height * 0.3 - rubbed * 0.4);
                    c = mix(c, mix(vec3<f32>(0.052, 0.036, 0.018), vec3<f32>(0.060, 0.082, 0.056), smoothstep(0.55, 0.75, mid)), patina * 0.75 * away);
                    ro = mix(ro, 0.7, patina * away);
                } else {
                    // graffi sottili in due versi e qualche fiore di ruggine
                    let s1 = smoothstep(0.80, 0.92, noise(vec2<f32>(q.x * 9.0 + q.y * 5.0, q.y * 260.0 - q.x * 190.0)));
                    let s2 = smoothstep(0.84, 0.94, noise(vec2<f32>(q.x * 240.0 + q.y * 210.0, q.y * 11.0 - q.x * 6.0)));
                    c = mix(c, r.color.rgb * 1.7 + 0.03, max(s1, s2) * 0.26 * away);
                    let rust = smoothstep(0.60, 0.72, broad * 0.45 + fine * 0.30 + mid * 0.25);
                    c = mix(c, vec3<f32>(0.100, 0.052, 0.030), rust * 0.42 * away);
                    ro = mix(ro, 0.85, rust * away);
                }
            }
        }
        let pus = ids[k] == 35u;
        if (pus) {
            swell += share[k];
            // pustola: rosso infiammato alla base, giallo sul gonfio, testa quasi bianca
            let head = clamp((0.60 - occl) * 3.0, 0.0, 1.0);
            c = mix(vec3<f32>(0.34, 0.018, 0.008), r.color.rgb * (0.8 + 0.4 * t.tint), smoothstep(0.12, 0.50, head));
            c = mix(c, vec3<f32>(1.0, 0.80, 0.22), smoothstep(0.80, 1.0, head));
        }
        // sporco negli incavi, bordi consumati e più chiari
        let deep = clamp((occl - 0.56) * 3.2 + (0.42 - t.height) * 1.1, 0.0, 1.0);
        c = mix(c, r.dirt.rgb, deep * select(0.85, 0.35, pus));
        let edge = clamp((0.44 - occl) * 7.0, 0.0, 1.0) * smoothstep(0.35, 0.65, t.height + (0.44 - occl));
        c = mix(c, r.color.rgb * 1.45 + 0.03, edge * r.detail.w);
        ro = mix(ro, ro * 0.8, edge * r.detail.w);
        me *= 1.0 - deep * 0.7;

        color += c * share[k];
        // le vene in ombra restano sangue scuro, non viola
        let blood = ids[k] == 3u && mood.shade.w > 1.5 && table[3].deep.w < 0.5;
        shadow += select(r.deep.rgb, vec3<f32>(0.030, 0.002, 0.008), blood) * share[k];
        high += r.high.rgb * share[k];
        plain += r.color.rgb * share[k];
        // la carne luminosa pulsa nelle vene, gli occhi e le lampade bruciano pieni
        glow += r.glow.rgb * select(0.7, 0.08 + 1.8 * pow(t.height, 3.0), r.detail.x == 1.0) * share[k] * select(1.0, 0.40, ids[k] == 75u && (puff >> 30u) != 0u);
        // la luce dentro l'angelo: brace negli incavi, arancio vivo dove la trama sporge
        if (ids[k] == 42u) {
            let hot = smoothstep(0.32, 0.80, t.height);
            glow += mix(vec3<f32>(0.28, 0.022, 0.0), vec3<f32>(2.9, 0.95, 0.10), hot * hot) * share[k];
        }
        push += t.push * r.detail.z * share[k];
        rough += ro * share[k];
        metal += me * share[k];
        cavity += pit * mix(0.45, 1.0, smoothstep(0.15, 0.55, t.height)) * share[k];
    }

    // Ciò che sta fermo sul terreno ne porta addosso un po': schizzi di fango in basso, muschio dove è umido o in ombra, polvere
    // e terra su ciò che guarda in alto. È la terra di quel punto, con la stessa trama: così muri, tronchi e massi nascono da lì
    @if(!LONTANO)
    if (look == 7 && mood.shade.w > 1.5 && (mesh_functions::get_tag(in.instance_index) & 15u) == 0u && !real_floor && ids.y != 57u && earthy(ids)) {
        let at = in.world_position.xyz;
        let h = lift(at);
        if (h > -0.6 && h < 2.6) {
            let wn = normalize(in.world_normal);
            let why = cause_at(at.xz);
            let by = foot_at(at.xz);
            let u = vec2<f32>(at.x + at.z * 0.83, at.y);
            let rag = noise(u * vec2<f32>(0.9, 0.5)) * 0.50 + noise(u * vec2<f32>(3.7, 2.3) + 9.0) * 0.32 + noise(u * vec2<f32>(13.0, 9.0) + 31.0) * 0.18;
            // l'acqua del terreno umido fa salire il segno
            let high = mix(0.16, 0.85, smoothstep(0.25, 0.80, rag)) * mix(0.75, 1.35, why.x);
            let wall = 1.0 - smoothstep(high * 0.35, high, h);
            let stain = 1.0 - smoothstep(high * 0.8, high * 2.3, h);
            let flat = smoothstep(0.55, 0.90, wn.y);
            let sheet = flat * smoothstep(0.35, 0.60, rag) * (1.0 - smoothstep(0.6, 2.2, h));
            var ww = pow(abs(wn), vec3<f32>(4.0));
            ww /= ww.x + ww.y + ww.z;
            let soaked = why.x > 0.66;
            // il rilievo della materia trattiene lo sporco: prima negli incavi, poi ovunque
            let hold = clamp((max(wall, sheet * 0.8) - (cavity - 0.62) * 0.5 - 0.30) * 2.6, 0.0, 1.0);
            color *= mix(vec3<f32>(1.0), vec3<f32>(0.70, 0.64, 0.56), stain * 0.75);
            if (hold > 0.01) {
                let s = coat(at, wdx, wdy, ww, select(DIRT, MUD, soaked));
                color = mix(color, s.color * 1.25 * mix(0.60, 1.0, s.open), hold);
                push = mix(push, back * s.push, hold);
                rough = mix(rough, s.rough, hold);
            }
            // il muschio vuole umido, ombra o una chioma sopra; sta sulle facce che guardano in alto e in basso contro terra
            var green = 0.0;
            @if(!SEMPLICE) {
            let damp = max(why.x * 0.9, max(by.z * 0.75, why.w * 0.55)) + select(0.0, 0.16, ids.z == BARK || ids.z == 203u || ids.x == 21u);
            let where_ = max(1.0 - smoothstep(0.10, 1.0, h / max(high * 1.6, 0.1)), flat * 0.75);
            green = clamp((damp + where_ * 0.55 + (rag - 0.5) * 1.5 - 0.98 - (cavity - 0.62) * 0.3) * 3.5, 0.0, 1.0) * 0.85;
            if (green > 0.01) {
                let s = coat(at * 1.7, wdx * 1.7, wdy * 1.7, ww, LUSH);
                color = mix(color, s.color * vec3<f32>(0.80, 0.86, 0.72) * mix(0.55, 1.0, s.open), green);
                push = mix(push, back * s.push * 1.2, green);
                rough = mix(rough, 0.95, green);
            }
            }
            // nell'ultimo palmo la luce passa piano da quella del muro a quella del suolo
            let seam = (1.0 - smoothstep(0.0, 0.16, h)) * (1.0 - abs(wn.y));
            push += back * vec3<f32>(0.0, 1.0, 0.0) * seam * 0.7;
            cavity *= 1.0 - 0.30 * (1.0 - smoothstep(0.0, 0.35, h));
            settled = max(hold, green);
        }
    }

    // la spinta agisce solo lungo la superficie
    push -= n * dot(push, n);
    var bent = normalize(n + push);
    if (look == 5) { bent = normalize(facet(n + push * 0.10, 3.2) + n * 0.25 + push * 0.22); }
    if (look == 6) { bent = normalize(n + push * 0.7); }
    if (look == 7) {
        // a fasce nette anche un rilievo minuscolo cambia colore: da lontano si spiana
        let calm = mix(1.0, select(0.45, 0.03, ids.x == GROUND) * (1.0 - smoothstep(6.0, 22.0, distance(in.world_position.xyz, view.world_position))), step(0.9, mood.lit.x));
        let ground_calm = select(1.0, 0.5, mood.shade.w > 1.5 && ids.x == GROUND);
        bent = normalize(n + push * 0.55 * (1.0 - swell) * calm * ground_calm);
    }
    pbr.N = normalize(mat3x3<f32>(m[0].xyz, m[1].xyz, m[2].xyz) * bent);
    if (real_floor) {
        let much = select(0.0, share.x, ids.x == GROUND) + select(0.0, share.y, ids.y == GROUND) + select(0.0, share.z, ids.z == GROUND);
        pbr.N = normalize(pbr.N + (side * ground.lean.x + up * ground.lean.y) * 1.25 * much);
    }
    pbr.material.base_color = vec4<f32>(color, 1.0);
    pbr.material.perceptual_roughness = clamp(rough, 0.06, 1.0);
    pbr.material.metallic = clamp(metal, 0.0, 1.0);
    pbr.material.emissive = vec4<f32>(0.0);
    var open = clamp(1.0 - (occl - 0.50) * 2.6, 0.12, 1.0) * cavity;
    if (ids.y == 57u && ids.x >= 57u && ids.x <= 59u) {
        // un filo d'erba lontano è più sottile di un punto: acceso in cima e scuro sotto sfarfalla. Prende la luce del prato
        // su cui sta, e il suo colore
        let lay = smoothstep(7.0, 28.0, distance(in.world_position.xyz, view.world_position));
        pbr.N = normalize(mix(pbr.N, vec3<f32>(0.0, 1.0, 0.0), lay * 0.9));
        open = mix(open, 0.74, lay * 0.9);
        if (ids.x == 58u) { color = mix(color, table[GRASS].color.rgb * vec3<f32>(0.92, 0.84, 0.90), lay * 0.85); }
    }
    // la carne è fitta di pieghe: nei solchi la luce non arriva
    if (beast) { open *= mix(1.0, open, 0.65); }
    // sotto terra il cielo non arriva: resta quel poco che rimbalza dalle bocche, e le luci di chi ci abita
    open *= 1.0 - 0.78 * smoothstep(0.6, 4.2, -lift(in.world_position.xyz));
    pbr.diffuse_occlusion = vec3<f32>(open);
    pbr.specular_occlusion = open * open;

    var out: FragmentOutput;
    if (look >= 5 && mood.shade.w < 2.5) {
        // qui serve solo quanta luce arriva: il colore lo mette lo stile
        pbr.material.base_color = vec4<f32>(0.5, 0.5, 0.5, 1.0);
        pbr.material.metallic = 0.0;
        pbr.material.perceptual_roughness = 1.0;
    }
    // una foglia è sottile: chi guarda il rovescio vede la luce che ci passa, non il nero
    let thin_leaf = (ids.z == LEAFY && ids.x >= 53u && ids.x <= 55u) || (ids.y == 57u && ids.x >= 57u && ids.x <= 59u);
    var across = 0.0;
    if ((thin_leaf || ids.y == 57u) && lights.n_directional_lights > 0u) {
        // la luce rimbalza fra le foglie e le attraversa: di taglio o da dietro ne arriva comunque una buona parte
        let to = brightest();
        let facing = dot(pbr.N, to);
        across = smoothstep(0.10, -0.10, facing);
        // una chioma intera è spessa: ne passa molto meno che da una foglia sola
        let crown = ids.x >= 53u && ids.x <= 55u && ids.y != 57u;
        let much = select(max(abs(facing), 0.29 + 0.34 * abs(facing)), max(facing, 0.10 + 0.10 * max(-facing, 0.0)), crown);
        let rest = pbr.N - facing * to;
        pbr.N = normalize(rest * sqrt(1.0 - much * much) / max(length(rest), 0.01) + to * much);
    }
    @if(SPENTA) let real = vec4<f32>(0.4, 0.4, 0.4, 1.0);
    @if(SEMPLICE && !SPENTA) let real = plain_light(pbr);
    // dove la superficie volta le spalle al sole la luce è già zero: l'ombra (nove letture) non cambierebbe nulla
    @if(!SEMPLICE && !SPENTA && LUCE_PRIMA) {
        var turned = true;
        for (var i = 0u; i < lights.n_directional_lights; i++) {
            let light = &lights.directional_lights[i];
            if (((*light).flags & mesh_view_types::DIRECTIONAL_LIGHT_FLAGS_SHADOWS_ENABLED_BIT) != 0u && dot(pbr.N, (*light).direction_to_light.xyz) > 0.0) { turned = false; }
        }
        if (turned) {
            let at = pbr.world_position;
            let depth = dot(vec4<f32>(view.view_from_world[0].z, view.view_from_world[1].z, view.view_from_world[2].z, view.view_from_world[3].z), at);
            let ranges = clustered_forward::unpack_clusterable_object_index_ranges(clustered_forward::view_fragment_cluster_index(pbr.frag_coord.xy, depth, pbr.is_orthographic));
            // le lampade con l'ombra sono tutte a cono: se qui ce n'è una si lascia com'è
            if (ranges.first_spot_light_index_offset == ranges.first_rect_light_index_offset) { pbr.flags &= ~MESH_FLAGS_SHADOW_RECEIVER_BIT; }
        }
    }
    @if(!SEMPLICE && !SPENTA && LUCE_PRIMA) let real = apply_pbr_lighting(pbr);
    @if(!SEMPLICE && !SPENTA && !LUCE_PRIMA) let real = whole_light(pbr);
    var c = real.rgb * select(1.0, 0.78, mood.shade.w > 2.5);
    if (look == 1 || look == 3) {
        // si tiene quanta luce arriva, si butta come: due tinte scelte e un passaggio deciso
        let base = max(color, vec3<f32>(0.004));
        let got = lum(c) / max(lum(base), 0.012);
        let hand = (tex[0].tint - 0.5) * 0.9 * (1.0 - smoothstep(20.0, 45.0, distance(in.world_position.xyz, view.world_position))) + (noise(in.position.xy * 0.045 + p.xy * 3.0) - 0.5) * 0.35;
        let x = log2(max(got, 0.02)) + hand * mood.lit.w;
        let t = smoothstep(mood.dial.w - mood.dial.z, mood.dial.w + mood.dial.z, x);
        let dark = (base * mood.shade.rgb + mood.shade.rgb * mood.shade.w) * mix(0.55, 1.0, open);
        // dentro la luce resta un po' di modellato vero
        let bright = base * mood.lit.rgb * mix(1.0, clamp(got / 3.6, 0.45, 1.35), select(0.0, 0.7, look == 1));
        c = mix(dark, bright, t);
        // il lucido resta: è ciò che fa sembrare bagnata la carne
        c += max(real.rgb - base * 4.6, vec3<f32>(0.0)) * 0.55;
        // luci colorate vicine, fuoco e portale: si sommano a parte
        let grey = real.rgb / max(lum(real.rgb), 0.0001);
        let own = base / max(lum(base), 0.0001);
        c *= mix(vec3<f32>(1.0), clamp(grey / own, vec3<f32>(0.35), vec3<f32>(2.2)), 0.35);
    }
    if (look >= 5 && mood.shade.w < 2.5) {
        let eye = normalize(view.world_position - in.world_position.xyz);
        let side = max(dot(pbr.N, eye), 0.0);
        let gloss = 1.0 - smoothstep(0.12, 0.95, rough);
        let got = lum(real.rgb) * 2.0;
        let hue = real.rgb / max(lum(real.rgb), 0.0001);
        if (look == 5) {
            // LACCA: tre toni tagliati netti, ombra blu, poi la vernice sopra
            let base = vivid(color, 1.35);
            let x = log2(max(got, 0.004));
            let e = max(fwidth(x), 0.04);
            let t1 = smoothstep(-1.5 - e, -1.5 + e, x);
            let t2 = smoothstep(0.35 - e, 0.35 + e, x);
            let dark = vivid(base, 1.2) * vec3<f32>(0.13, 0.10, 0.15) + vec3<f32>(0.004, 0.003, 0.006);
            c = mix(dark, base * mix(vec3<f32>(1.0), hue, 0.45) * 0.62, t1);
            c = mix(c, base * mix(vec3<f32>(1.0), hue, 0.35) * 1.45 + 0.02, t2);
            let shiny = facet(n + push * 0.05, 3.2) * 0.75 + n * 0.5 + push * 0.10;
            let r = reflect(-eye, normalize(mat3x3<f32>(m[0].xyz, m[1].xyz, m[2].xyz) * shiny));
            let f = 0.06 + 0.94 * pow(1.0 - side, 4.0);
            let env = studio(r);
            c += env * mix(vec3<f32>(1.0), base * 2.5, metal) * mix(0.03, 1.0, gloss) * (f + 0.20 + 0.5 * metal) * mix(0.35, 1.0, t1) * open * (1.0 - step(19.5, f32(ids.x)) * step(f32(ids.x), 20.5));
        } else if (look == 6) {
            // LUCE NERA: la lampada non si vede, si vede ciò che accende
            let fire = pow(clamp(cavity * 1.15, 0.0, 1.0), 2.2);
            let uv = got / (1.0 + got * 0.35);
            c = vivid(color, 1.25) * uv * mix(0.35, 1.9, fire) * mix(1.0, 1.35, 1.0 - side);
            // velo viola della lampada stessa, più forte di taglio e sul lucido
            c += vec3<f32>(0.045, 0.040, 0.36) * uv * (0.10 + 0.9 * pow(1.0 - side, 2.0) * mix(0.4, 1.0, gloss));
            let r = reflect(-eye, pbr.N);
            c += vec3<f32>(0.42, 0.25, 1.4) * smoothstep(0.80, 0.86, r.y) * gloss * uv * 0.8;
        } else {
            // TURNO SPORCO: toni larghi stesi a mano, che sfumano uno nell'altro; niente quadretti né facce
            let lie = vec2<f32>(fluid.x + fluid.z * 0.73, fluid.y - fluid.z * 0.41);
            let hand = noise(lie * 3.1) * 0.65 + noise(lie * 9.0 + 17.0) * 0.35 - 0.5;
            let x = log2(max(got, 0.01)) * 1.25 + hand * 0.35;
            let tone = floor(x) + smoothstep(0.22, 0.78, fract(x));
            // nel campione realista la luce scorre quasi continua, e il chiaro non brucia
            let soft_light = mood.shade.w > 1.5;
            var steps = exp2(mix(x, tone, select(0.75, 0.18, soft_light)) / 1.25);
            if (soft_light) { steps = steps * 0.86 / (1.0 + 0.20 * steps); }
            var paint = color;
            // le trame di muri, legno e tetti hanno già le tinte delle cose vere: appena un velo in più
            if (soft_light) { 
                // intonaci e tegole restano caldi, ma nella stessa gamma di terra e legno: accesi di più sembravano incollati
                let painted = ((ids.x >= 49u && ids.x <= 52u) || (ids.x >= 70u && ids.x <= 72u)) && ids.z != RUBBLE;
                paint = mix(rich(color, ids.x), vivid(color, select(select(0.96, 0.84, painted), 0.78, ids.z == RUBBLE)), select(0.0, 0.8, any(dressed)));
                // la creatura ha già le tinte giuste per la sua misura: accese di più, trecento metri di rosso coprono tutto
                if (giant) { paint = color; }
                if (settled > 0.0) { paint = mix(paint, rich(color, GROUND), settled); }
            }
            c = paint * steps * mix(vec3<f32>(1.0), hue, select(0.8, 0.40, soft_light)) * (1.0 + 0.16 * hand);
            // i solchi fra i muscoli restano scuri anche controluce, o la creatura sembra liscia
            if (giant && soft_light) { c *= mix(0.38, 1.0, smoothstep(0.35, 0.95, open)); }
            // all'aperto l'ombra prende il freddo del cielo: con la luce calda accanto, le due tinte si accendono a vicenda
            if (soft_light) { c *= mix(vec3<f32>(0.84, 0.97, 1.20), vec3<f32>(1.0), smoothstep(0.10, 0.75, steps)); }
            @if(!SEMPLICE || OMBRE) {
                if (soft_light && lights.n_directional_lights > 0u) {
                    let to = brightest();
                    let away = distance(in.world_position.xyz, view.world_position);
                    if (away > 62.0 && (real_floor || thin_leaf || (ids.y == 0u && in.world_normal.y > 0.5))) {
                        let dark = long_shade(in.world_position.xyz, to, select(1.2, 0.15, real_floor)) * smoothstep(62.0, 88.0, away) * smoothstep(0.0, 0.10, to.y);
                        c *= mix(vec3<f32>(1.0), vec3<f32>(0.30, 0.40, 0.66), dark * smoothstep(0.03, 0.25, dot(pbr.N, to) + 0.12));
                    }
                    if (thin_leaf) {
                        // contro il sole si accende di giallo, dal lato del sole no
                        c *= mix(vec3<f32>(1.0), vec3<f32>(1.02, 0.98, 0.55), across * 0.7);
                        let through = pow(max(dot(-eye, to), 0.0), 3.0) * smoothstep(0.02, 0.30, steps) * open * select(1.0, 0.12 + 1.1 * pow(1.0 - side, 2.5), ids.y != 57u);
                        c += vivid(paint, 1.25) * vec3<f32>(1.25, 1.05, 0.45) * mix(vec3<f32>(1.0), hue, 0.5) * through * 0.9;
                    }
                }
            }
            if (mood.lit.x > 0.9) { c = scale(x - mood.lit.w * select(0.3, 1.0, ids.x == GROUND), hand, color, plain, shadow, high, select(hue, mix(vec3<f32>(1.0), hue, mix(0.45, 1.0, smoothstep(1.0, 1.4, mood.lit.w))), ids.x == GROUND), select(0.9, 0.75, ids.x == GROUND) * smoothstep(8.0, 26.0, distance(in.world_position.xyz, view.world_position))); }
            let r = reflect(-eye, pbr.N);
            if (mood.lit.x > 0.9) {
                // il lucido è una macchia netta della tinta chiara di quella materia, mai bianca; a terra appena un segno
                let shine = smoothstep(0.86, 0.90, r.y) * gloss * mix(1.0, 0.25, smoothstep(0.6, 0.85, abs(normalize(in.world_normal).y)));
                c = mix(c, high * clamp(steps, 0.0, 0.7), shine * 0.55);
            } else {
                c += select(hue, mix(hue * 0.35, color * 2.2, 0.6), soft_light) * smoothstep(select(0.70, 0.84, soft_light), select(0.92, 0.99, soft_light), r.y) * gloss * steps * mood.lit.x * select(1.0, 0.45, soft_light) * select(1.0, 0.15, beast);
            }
            if (real_floor && ground.water > 0.0) {
                // l'acqua è quasi nera vista dall'alto e uno specchio di taglio: il cielo, e in basso la riva di fronte
                let q = in.world_position.xz;
                let away = distance(in.world_position.xyz, view.world_position);
                let calm = 1.0 - smoothstep(6.0, 40.0, away) * 0.8;
                let a = q * 1.7 - run * globals.time * 0.45;
                let b = q * 5.3 + vec2<f32>(run.y, -run.x) * 3.0 - run * globals.time * 0.9;
                let na = noise(a);
                let nb = noise(b);
                let tip = vec2<f32>(noise(a + vec2<f32>(0.12, 0.0)) - na, noise(a + vec2<f32>(0.0, 0.12)) - na) * 0.95 + vec2<f32>(noise(b + vec2<f32>(0.15, 0.0)) - nb, noise(b + vec2<f32>(0.0, 0.15)) - nb) * 0.55;
                let wn = normalize(vec3<f32>(-tip.x * calm, 1.0, -tip.y * calm));
                let back = reflect(-eye, wn);
                let mirror = 0.05 + 0.95 * pow(1.0 - max(dot(eye, wn), 0.0), 5.0);
                let sky = fog.base_color.rgb * mix(vec3<f32>(0.17, 0.18, 0.12), vec3<f32>(0.70, 0.73, 0.74), smoothstep(0.06, 0.34, back.y + (na - 0.5) * 0.10));
                c = mix(c, sky, clamp(mirror, 0.0, 0.85) * ground.water);
                @if(!SEMPLICE) {
                    if (lights.n_directional_lights > 0u) {
                        let hot = pow(max(dot(back, brightest()), 0.0), 220.0);
                        c += hue * hot * 0.8 * ground.water * min(steps, 1.0);
                    }
                }
            }
            if (mood.shade.x > 0.0 && ids.x != GROUND) {
                // ombra piena sul fianco del tratto grosso: scura ma del suo colore, così la forma si legge
                let turned = dot((view.view_from_world * vec4<f32>(normalize(in.world_normal), 0.0)).xy, vec2<f32>(0.62, -0.785)) + hand * 0.16;
                let full = 1.0 - mood.shade.x * (1.0 - 0.7 * swell);
                let e = max(fwidth(turned), 0.05);
                let away = distance(in.world_position.xyz, view.world_position);
                let ink = smoothstep(full - e, full + e, turned) * mix(1.0, 0.55, smoothstep(5.0, 16.0, away));
                c = mix(c, vivid(c, 1.3) * 0.16, ink);
                // la pelle tesa della pustola luccica
                c += vec3<f32>(1.6, 1.4, 0.9) * swell * smoothstep(0.945, 0.965, dot(normalize(vec3<f32>(-0.45, 0.60, 0.66)), normalize((view.view_from_world * vec4<f32>(normalize(in.world_normal), 0.0)).xyz)));
            }
            if (mood.lit.y > 0.0 && ids.x != GROUND) {
                // filo di luce dal lato opposto al tratto grosso, largo uguale su ogni pezzo
                let seen = (view.view_from_world * vec4<f32>(normalize(in.world_normal), 0.0)).xyz;
                let facing = dot(seen.xy, vec2<f32>(-0.62, 0.785));
                let e = max(fwidth(facing), 0.03);
                let line = smoothstep(0.80 - e, 0.80 + e, facing) * (1.0 - smoothstep(0.50, 0.56, abs(seen.z)))
                    // i piani visti di striscio non sono un bordo
                    * (1.0 - smoothstep(0.80, 0.90, normalize(in.world_normal).y))
                    // foglie, paglia, intonaco ed erba non luccicano
                    * (1.0 - step(48.5, f32(ids.x)) * step(f32(ids.x), 59.5));
                // su una gobba larga un metro non sarebbe più un filo ma una chiazza: conta quanto curva
                let thin = smoothstep(1.5, 3.0, fwidth(facing) / max(length(fwidth(in.world_position.xyz)), 0.0001));
                let away = distance(in.world_position.xyz, view.world_position);
                // prende il colore della luce che c'è lì, più acceso; al buio resta un filo appena
                let lamp = vivid(hue, 1.2) * clamp(steps * 1.6, 0.10, 1.6);
                c = mix(c, mix(high, vec3<f32>(1.0), 0.25) * lamp, line * thin * mood.lit.y * select(1.0, 0.25, beast) * (1.0 - smoothstep(18.0, 40.0, away)) * (1.0 - swell));
            }
        }
    }
    if (mood.lit.x > 0.9 && ids.y == 57u && ids.x != 57u && ids.x != 59u) {
        // l'erba è lo sfondo dei nemici: da qualche metro in là si spegne e si accosta alla terra, così stacca chi ci cammina sopra
        c = mix(c, vivid(c, 0.92) * 0.66, smoothstep(5.0, 16.0, distance(in.world_position.xyz, view.world_position)));
    }
    if (look == 7 && mood.lit.x > 0.9 && (mesh_functions::get_tag(in.instance_index) & 15u) == 1u) {
        // i nemici sono rossi come la carne dei nidi: non affondano mai nel buio, e hanno un filo caldo lungo tutto l'orlo,
        // che nient'altro nel gioco ha. Col contorno nero fa un doppio bordo, che stacca anche rosso su rosso
        c = max(c, vivid(color, 1.25) * 0.26);
        let rim = 1.0 - max(dot(normalize(in.world_normal), normalize(view.world_position - in.world_position.xyz)), 0.0);
        let e = max(fwidth(rim), 0.03);
        let away = distance(in.world_position.xyz, view.world_position);
        c = mix(c, vec3<f32>(1.0, 0.46, 0.16) * 0.95, smoothstep(0.66 - e, 0.66 + e, rim) * 0.85 * (1.0 - smoothstep(25.0, 45.0, away)));
    }
    if (look == 7 && mood.shade.y > 0.5) {
        let who = (mesh_functions::get_tag(in.instance_index) & 15u);
        if (who == 1u || who == 3u) {
            if (who == 1u) { c = max(c, vivid(color, 1.15) * 0.46 * (0.6 + 0.4 * open)); }
            // chi si muove ha sempre un orlo del colore del sole dalla parte del sole, e dall'altra uno freddo appena accennato:
            // si stacca anche quando tutto attorno è in ombra. Nient'altro nel mondo lo ha
            let eye = normalize(view.world_position - in.world_position.xyz);
            let wn = normalize(in.world_normal);
            let rim = 1.0 - max(dot(wn, eye), 0.0);
            var warm = vec3<f32>(1.0, 0.72, 0.34);
            var to = vec3<f32>(0.0, 1.0, 0.0);
            @if(!SEMPLICE) {
                if (lights.n_directional_lights > 0u) {
                    to = lights.directional_lights[0].direction_to_light.xyz;
                    let l = lights.directional_lights[0].color.rgb;
                    warm = l / max(max(l.r, max(l.g, l.b)), 0.0001);
                }
            }
            // stoffe, cuoio e penne sono piene di pieghe: lì l'orlo si spezzerebbe in puntini
            let hard = select(1.0, 0.0, ids.z == LEAFY || (who == 3u && (ids.x == 12u || ids.x == 14u || ids.x == 41u || ids.x == 45u)));
            let side = smoothstep(-0.35, 0.65, dot(wn, to));
            let off = distance(in.world_position.xyz, view.world_position);
            // sulla carne il filo si spezza e nei solchi non c'è: uguale dappertutto la faceva sembrare plastica
            var whole = 1.0;
            var cold = vec3<f32>(0.058, 0.066, 0.076);
            if (beast && damp_ > 0.0) {
                whole = mix(0.18, 0.85, smoothstep(0.38, 0.70, slope(p * 6.0 + 7.0).x)) * smoothstep(0.30, 0.75, open);
                cold = vec3<f32>(0.026, 0.014, 0.014);
                let l = normalize(to);
                let half = normalize(l + eye);
                let facing = smoothstep(0.0, 0.25, dot(wn, l));
                let lit_by = clamp(lum(real.rgb) * 2.0, 0.0, 1.2);
                let tight = pow(max(dot(pbr.N, half), 0.0), 130.0);
                let broad = pow(max(dot(pbr.N, half), 0.0), 18.0);
                let sky = smoothstep(0.55, 1.0, reflect(-eye, pbr.N).y);
                c += (warm * (tight * 0.95 + broad * 0.10) * facing * lit_by + vec3<f32>(0.042, 0.034, 0.030) * sky * open) * damp_ * (1.0 - smoothstep(16.0, 38.0, distance(in.world_position.xyz, view.world_position) / far_));
            }
            let line = whole * smoothstep(0.50, 0.82, rim) * (1.0 - 0.6 * smoothstep(40.0, 90.0, off)) * (1.0 - min(wound, 1.0));
            c += (warm * vec3<f32>(1.0, 0.86, 0.62) * side * select(0.75, 0.62, who == 1u) + cold * (1.0 - side)) * line * hard;
        }
    }
    // bagnato: più scuro, e di sbieco rimanda un poco di cielo. Il tratto e la carne viva restano come sono
    if (look == 7 && mood.air.y > 0.01 && in.world_normal.y > 0.25) {
        let gaze = normalize(view.world_position - in.world_position.xyz);
        let slant = pow(1.0 - max(dot(normalize(in.world_normal), gaze), 0.0), 4.0);
        c = mix(c, c * 0.66 + fog.base_color.rgb * 0.16 * slant, mood.air.y * smoothstep(0.25, 0.7, in.world_normal.y));
    }
    // la polpa viva non affonda mai nell'ombra: è il segno che il colpo è andato a segno
    if (wound > 0.0) { c = max(c, color * 0.55 * wound); }
    if ((mesh_functions::get_tag(in.instance_index) & 64u) != 0u) {
        // il petto spaccato: crepe a zigzag che partono dallo sportello, col fuoco della caldaia dentro
        let q = p - vec3<f32>(0.10, 0.30, 0.0);
        let far = length(q.xy);
        let turn = atan2(q.y, q.x) + (noise(p.xy * 14.0) - 0.5) * 1.1 + (noise(p.xy * 41.0) - 0.5) * 0.35;
        let ray = abs(fract(turn * 1.1141) - 0.5) * far * 0.9;
        let ring = abs(far - 0.13 - (noise(p.xy * 11.0 + 5.0) - 0.5) * 0.09) * 1.3;
        let line = min(0.45 * far - ray, ring + 0.006);
        let wide = 0.013 * (1.0 - smoothstep(0.10, 0.34, far));
        let on = select(0.0, 1.0, p.z < 0.05 && p.y < 0.58);
        let beat = 0.80 + 0.20 * sin(globals.time * 7.0 + p.y * 9.0);
        c = mix(c, vec3<f32>(0.012, 0.007, 0.006), on * (1.0 - smoothstep(wide * 1.5, wide * 2.1 + 0.001, line)));
        glow += vec3<f32>(2.6, 0.62, 0.05) * beat * on * (1.0 - smoothstep(wide * 0.6, wide + 0.001, line));
    }
    c += glow * 900.0 * view.exposure;
    if (look == 7 && mood.lit.z > 0.0) {
        // la nebbia sale a gradini: ogni fascia di distanza è una quinta piatta
        let off = in.world_position.xyz - view.world_position;
        let far = length(off);
        // ristagna in basso e sale a banchi che si spostano piano: le cose alte ne escono come sagome
        let bank = noise(in.world_position.xz * 0.030 + vec2<f32>(globals.time * 0.035, globals.time * 0.02));
        let thick = mix(1.0, 0.50, smoothstep(3.0, 30.0, in.world_position.y)) * mix(0.72, 1.28, bank);
        var d = mix(far, far * thick, smoothstep(5.0, 25.0, far));
        // chi attacca si deve vedere arrivare: la nebbia lo copre meno, e di giorno da lontano è una sagoma scura
        if ((mesh_functions::get_tag(in.instance_index) & 15u) == 1u) {
            d *= mix(1.0, 0.45, smoothstep(12.0, 60.0, far));
            // da lontano il corpo è una tinta sola e accesa: luci e ombre dentro pochi punti lo mimetizzerebbero
            let day = smoothstep(0.05, 0.45, lum(fog.base_color.rgb));
            if (mood.shade.w > 1.5) {
                // coi colori naturali la carne è scura quanto un tronco: da lontano diventa carne viva, che in un bosco, in
                // un campo o fra le case non c'è. Un po' d'ombra resta, o sarebbe una macchia piatta
                let form = clamp(lum(c) / max(lum(color) * 0.6, 0.004), 0.35, 1.15);
                c = mix(c, vec3<f32>(0.235, 0.048, 0.036) * mix(0.85, 1.0, day) * form, 0.60 * (1.0 - 0.80 * dot(share, vec3<f32>(ids == vec3<u32>(1u)))) * (1.0 - min(wound, 1.0)) * smoothstep(8.0, 40.0, far));
                // (le placche d'osso, materia 1, restano chiare: chi porta uno scudo deve dire da lontano da che parte lo tiene)
                // e un orlo di luce bagnata, che la stacca anche da vicino
                let rim = 1.0 - max(dot(normalize(in.world_normal), normalize(-off)), 0.0);
                c += vec3<f32>(1.0, 0.52, 0.34) * mix(0.10, 0.34, day) * pow(rim, 3.0) * (1.0 - smoothstep(30.0, 60.0, far)) * (1.0 - min(wound, 1.0));
            } else {
                c = mix(c, vivid(color, 1.35) * mix(0.75, 1.05, day), 0.85 * smoothstep(14.0, 45.0, far));
            }
        }
        // la creatura enorme esce dalla nebbia come una quinta scura: si vede da mezza zona
        if (mesh_functions::get_tag(in.instance_index) == 2u) {
            d = min(d, 14.0 + max(far - 14.0, 0.0) * 0.045);
            c *= mix(1.0, 0.50, smoothstep(30.0, 150.0, far) * smoothstep(0.08, 0.30, lum(fog.base_color.rgb)));
        }
        let wave = noise(in.world_position.xz * 0.16) * 1.6 + noise(in.world_position.xy * 0.21 + 9.0) * 0.9;
        // fasce via via più larghe: a trecento metri una ogni sei metri sarebbe una riga per punto
        let q = log2(1.0 + max(d + wave - 4.0, 0.0) / 24.0) * 4.5;
        let f = fract(q);
        let e = clamp(fwidth(q), 0.02, 0.5);
        let shelf = (exp2((floor(q) + smoothstep(1.0 - e, 1.0, f)) / 4.5) - 1.0) * 24.0 + 4.0;
        let at = veiled(select(d, mix(d, shelf, mood.lit.z), d > 4.0));
        pbr.world_position = vec4<f32>(view.world_position + off * (at / max(far, 0.001)), 1.0);
    }
    out.color = main_pass_post_lighting_processing(pbr, vec4<f32>(c, 1.0));
    // il buio al bordo: annerisce ciò che ci sta dentro, e stringe attorno a chi ci entra
    let me = gloom(view.world_position.xz);
    if (me > -480.0) {
        let far = distance(in.world_position.xyz, view.world_position);
        let there = gloom(in.world_position.xz) + (noise(in.world_position.xz * 0.35) - 0.5) * 6.0 - max(in.world_position.y - 2.0, 0.0) * 0.5;
        let shut = smoothstep(0.0, 24.0, there) * exp(-pow(far / 260.0, 2.0));
        let round = smoothstep(2.0, 24.0, me) * smoothstep(2.5, 13.0, far);
        // a gradini, come il resto della resa
        let k = floor((1.0 - (1.0 - shut) * (1.0 - round)) * 6.0 + noise(in.world_position.xz * 1.9) * 0.7) / 6.0;
        out.color = vec4<f32>(mix(out.color.rgb, vec3<f32>(0.007, 0.003, 0.008), clamp(k, 0.0, 1.0)), 1.0);
    }
    // la distanza viaggia nell'alfa: la passata finale ci disegna i contorni
    // un lume appoggiato al metallo darebbe un numero infinito, e il bagliore ne farebbe un quadrato
    out.color = vec4<f32>(min(max(out.color.rgb, vec3<f32>(0.0)), vec3<f32>(600.0)), 2.0 + distance(in.world_position.xyz, view.world_position));
    return out;
}
