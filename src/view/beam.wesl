// Fascio di luce: cono additivo, più denso al centro e vicino al faro, con polvere che scorre.
import bevy_pbr::render::{forward_io::VertexOutput, mesh_view_bindings::view, mesh_view_bindings::globals};
struct Beam { color: vec4<f32> }
@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> beam: Beam;

// color.w: quanto il bordo sfuma in più, per gli aloni tondi
@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let v = normalize(view.world_position - in.world_position.xyz);
    let n = normalize(in.world_normal);
    let core = pow(abs(dot(v, n)), 2.2 + beam.color.w);
    let p = in.world_position.xyz;
    let dust = 0.8 + 0.2 * sin(p.x * 0.9 + p.y * 0.6 + globals.time * 0.35) * sin(p.z * 0.8 - p.y * 0.5 + globals.time * 0.22);
    // uv.y: 0 in alto al faro, 1 a terra
    let fall = mix(1.0, 0.10, smoothstep(0.0, 1.0, in.uv.y)) * smoothstep(0.0, 0.05, p.y);
    // davanti agli occhi si spegne, altrimenti acceca
    let near = smoothstep(0.5, 6.0, distance(p, view.world_position));
    return vec4<f32>(beam.color.rgb * core * dust * fall * near, 0.0);
}
