// Il mare di luce dell'Onda (`tide.rs`). Tinte piatte come tutto il resto: schiuma quasi bianca sulla cresta, oro pieno sul
// dorso, e dietro un velo d'ambra con la rete di luce che fa l'acqua bassa. Esce colore già moltiplicato per la copertura.
import bevy_pbr::render::{mesh_view_bindings::view, view_transformations::position_world_to_clip};

struct Sea {
    at: vec4<f32>,
    how: vec4<f32>,
    stop: array<vec4<f32>, 12>,
}
@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> sea: Sea;

struct In {
    @location(0) position: vec3<f32>,
    @location(1) uv: vec2<f32>,
}
struct Out {
    @builtin(position) position: vec4<f32>,
    @location(0) world: vec3<f32>,
    // quanto sta dietro la cresta, quanto è alta qui 0..1, distanza dal centro, oltre il muro
    @location(1) tide: vec4<f32>,
    @location(2) flat_at: vec2<f32>,
}

fn reach(s: f32) -> f32 {
    let k = i32(floor(s)) % 48;
    let j = (k + 1) % 48;
    // uno spicchio vale attorno al suo verso
    return mix(sea.stop[k / 4][k % 4], sea.stop[j / 4][j % 4], smoothstep(0.35, 0.65, fract(s)));
}
fn lift(d: f32, s: f32) -> vec2<f32> {
    let x = sea.at.w - d;
    let a = s / 48.0 * 6.2831853;
    // la cresta non è un cerchio perfetto: avanza a lingue
    let y = x + 0.55 * sin(a * 7.0 + sea.how.w * 9.0) + 0.35 * sin(a * 17.0 + sea.how.y * 5.0);
    let crest = smoothstep(-0.15, 0.75, y) * exp(-max(y - 0.75, 0.0) * 0.62);
    let chop = 0.5 + 0.25 * sin(d * 2.3 - sea.how.y * 11.0 + sin(a * 9.0) * 1.3) + 0.25 * sin(a * 13.0 + d * 1.2 + sea.how.y * 4.0);
    let low = smoothstep(0.3, 2.0, y) * exp(-max(y, 0.0) * 0.16) * chop * 0.22;
    return vec2<f32>(crest + low * 0.9, y);
}

@vertex
fn vertex(in: In) -> Out {
    var out: Out;
    let h = lift(in.uv.x, in.uv.y);
    let off = in.position.xz - sea.at.xz;
    let dir = off / max(length(off), 0.01);
    var p = in.position;
    p.y += 0.05 + h.x * sea.how.x;
    // la cresta si piega in avanti
    let lean = h.x * h.x * sea.how.x * 0.55;
    p.x += dir.x * lean;
    p.z += dir.y * lean;
    out.position = position_world_to_clip(p);
    out.world = p;
    out.tide = vec4<f32>(h.y, h.x, in.uv.x, in.uv.x - reach(in.uv.y));
    out.flat_at = in.position.xz;
    return out;
}

fn hash(p: vec2<f32>) -> vec2<f32> {
    let q = vec2<f32>(dot(p, vec2<f32>(127.1, 311.7)), dot(p, vec2<f32>(269.5, 183.3)));
    return fract(sin(q) * 43758.5453);
}
// distanza dal bordo fra due celle: la rete di luce sul fondo
fn net(p: vec2<f32>, t: f32) -> f32 {
    let c = floor(p);
    let f = fract(p);
    var a = 9.0;
    var b = 9.0;
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let o = vec2<f32>(f32(x), f32(y));
            let r = o + 0.5 + 0.40 * sin(t + 6.2831 * hash(c + o)) - f;
            let d = dot(r, r);
            if (d < a) { b = a; a = d; } else if (d < b) { b = d; }
        }
    }
    return sqrt(b) - sqrt(a);
}

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    let y = in.tide.x;
    if (y < -0.1 || in.tide.w > 0.0) { discard; }
    let t = sea.how.y;
    let off = in.flat_at - sea.at.xz;
    let dir = off / max(length(off), 0.01);
    // l'acqua scorre in fuori più piano della cresta
    let q = in.flat_at - dir * t * 2.6;
    let wide = net(q * 0.62, t * 3.0);
    let thin = net(q * 1.7 + 7.0, t * 4.0);
    let web = max(1.0 - smoothstep(0.05, 0.10, wide), 0.55 * (1.0 - smoothstep(0.05, 0.11, thin)));
    let high = in.tide.y;
    // tre tinte: velo, oro, schiuma
    let gold = smoothstep(0.34, 0.38, high + web * 0.10);
    let foam = smoothstep(0.80, 0.84, high + web * 0.16 + 0.10 * (thin - 0.3));
    // strie che salgono sul dorso della cresta
    let a = atan2(off.y, off.x);
    let comb = step(0.72, sin(a * 90.0 + 2.0 * sin(y * 3.0 + a * 11.0))) * gold * (1.0 - foam);
    var rgb = mix(vec3<f32>(1.25, 0.55, 0.10), vec3<f32>(1.9, 1.05, 0.26), gold);
    rgb = mix(rgb, vec3<f32>(3.6, 2.5, 1.05), max(web * (1.0 - gold) * 0.85, comb * 0.7));
    rgb = mix(rgb, vec3<f32>(3.9, 2.75, 1.15), foam);
    var cover = mix(0.26, 0.66, gold);
    cover = max(cover, max(web * 0.62, max(comb * 0.75, foam * 0.92)));
    // dietro si fa bassa; quando si ritira si rompe in chiazze
    let age = clamp(y / 15.0, 0.0, 1.0) * 0.55 + sea.how.z;
    let holes = smoothstep(age - 0.05, age + 0.05, 0.15 + wide * 0.9 + 0.25 * thin);
    cover *= mix(1.0, holes, step(0.02, age)) * (1.0 - smoothstep(0.7, 1.0, sea.how.z));
    // addosso a chi guarda non deve fare un muro
    cover *= smoothstep(0.6, 2.2, distance(in.world, view.world_position));
    if (cover < 0.01) { discard; }
    return vec4<f32>(rgb * cover, cover);
}
