// La sola distanza, prima del colore: così `skin.wesl`, che costa, si calcola una volta sola per punto e mai dietro un muro.
// Chi sposta un vertice in `skin.wesl` lo sposta anche qui, o ciò che si muove sparisce a chiazze.
import bevy_render::globals::Globals;
import bevy_pbr::{
    prepass::io::{Vertex, UncompressedVertex, VertexOutput, decompress_vertex},
    render::{
        mesh_functions,
        mesh_view_bindings::view,
        view_transformations::position_world_to_clip,
    },
};
@group(0) @binding(1) var<uniform> globals: Globals;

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
struct Dents {
    count: vec4<f32>,
    at: array<vec4<f32>, 12>,
    dir: array<vec4<f32>, 12>,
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

@group(constants::MATERIAL_BIND_GROUP) @binding(103) var<storage, read> mood: Mood;
@group(constants::MATERIAL_BIND_GROUP) @binding(104) var<storage, read> dents: Dents;
@group(constants::MATERIAL_BIND_GROUP) @binding(106) var wake: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(107) var wake_sampler: sampler;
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
    if ((puff >> 30u) != 0u) { v.position = swell(v.position, puff); }
    let m = mesh_functions::get_world_from_local(packed.instance_index);
    var world = mesh_functions::mesh_position_local_to_world(m, vec4<f32>(v.position, 1.0));
    // le mappe d'ombra restano com'erano: ferme, senza vento né botte. La camera si riconosce dal suo piano vicino (`EYE` in mod.rs)
    if (abs(view.clip_from_view[3].z - 0.05) > 0.004) { return done(packed.instance_index, v, world, false); }
    if (dents.count.x > 0.0) { world += vec4<f32>(give(world.xyz) * soft(v.color.r * 255.0), 0.0); }
    if (dents.count.y > 0.0 && (abs(v.color.r * 255.0 - 20.0) < 0.5 || abs(v.color.g * 255.0 - 57.0) < 0.5)) { world += vec4<f32>(heave(world.xyz), 0.0); }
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
        }
    }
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
    return done(packed.instance_index, v, world, true);
}
fn done(who: u32, v: UncompressedVertex, world: vec4<f32>, eye: bool) -> VertexOutput {
    var out: VertexOutput;
    out.world_position = world;
    out.position = position_world_to_clip(world.xyz);
    if (eye) {
        out.position = before(out.position, mesh_functions::get_tag(who));
        // un soffio più indietro: chi disegna davvero rifà gli stessi conti con altri arrotondamenti, e non deve restare fuori
        out.position.z *= 0.9999;
    }
    @if(UNCLIPPED_DEPTH_ORTHO_EMULATION) {
        out.unclipped_depth = out.position.z;
        out.position.z = min(out.position.z, 1.0);
    }
    @if(VERTEX_UVS_A) out.uv = v.uv;
    @if(VERTEX_UVS_B) out.uv_b = v.uv_b;
    @if(VERTEX_COLORS) out.color = v.color;
    @if(VERTEX_OUTPUT_INSTANCE_INDEX) out.instance_index = who;
    return out;
}
