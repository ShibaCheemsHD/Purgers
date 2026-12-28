// La sagoma di ciò che sta per nascere: pietra d'ambra, scura dentro e accesa sui bordi, così si legge sull'erba come contro
// il cielo. Tinte piatte e spigoli segnati, come il resto del gioco.
import bevy_pbr::render::{forward_io::VertexOutput, mesh_view_bindings::view, mesh_view_bindings::globals};
struct Phantom {
    // rgb il colore della luce; w quanto è fitto
    glow: vec4<f32>,
    // rgb il colore dentro; w l'onda che sale: 0 a terra, 1 in cima
    deep: vec4<f32>,
    // x quota del piede, y altezza, z 0..1 quanto è uscito da terra
    foot: vec4<f32>,
}
@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> ghost: Phantom;

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let p = in.world_position.xyz;
    let n = normalize(in.world_normal);
    let v = normalize(view.world_position - p);
    // gli spigoli: dove la faccia cambia verso di colpo
    let bend = length(fwidth(n));
    let edge = smoothstep(0.45, 0.85, bend);
    let rim = 1.0 - abs(dot(n, v));
    let line = max(edge, smoothstep(0.74, 0.86, rim));
    let up = (p.y - ghost.foot.x) / ghost.foot.y;
    // tre tinte piatte
    let sun = dot(n, normalize(vec3<f32>(0.45, 0.75, 0.35)));
    let face = 0.55 + 0.30 * step(0.05, sun) + 0.35 * step(0.55, sun);
    // un'onda di luce che sale dalla crepa alla cima, con la coda dietro
    let gap = ghost.deep.w * 1.35 - up;
    let wave = step(0.0, gap) * exp(-gap * 7.0);
    // la luce viene dalla terra
    let root = exp(-max(up, 0.0) * 5.0);
    let vein = smoothstep(0.86, 0.97, sin(p.x * 5.1 + p.z * 4.3 + 1.7 * sin(p.y * 3.4)) ) * (1.0 - smoothstep(0.35, 0.75, up));
    let light = clamp(line * 1.0 + wave * 0.45 + root * 0.40 + vein * 0.7, 0.0, 1.2);
    let rgb = ghost.deep.rgb * face + ghost.glow.rgb * light;
    let thick = clamp(ghost.glow.w * (0.62 + 0.10 * face) + line * 0.30 + wave * 0.15 + root * 0.10 + vein * 0.3, 0.0, 0.95);
    let shown = ghost.foot.z * step(-0.02, up);
    return vec4<f32>(rgb * thick, thick) * shown;
}
