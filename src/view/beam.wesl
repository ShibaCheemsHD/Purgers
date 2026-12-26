// Fascio di luce: cono additivo, più denso al centro e vicino al faro, con polvere che scorre.
import bevy_pbr::render::{forward_io::VertexOutput, mesh_view_bindings::view, mesh_view_bindings::globals};
struct Beam { color: vec4<f32> }
@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> beam: Beam;

fn hash(p: vec2<f32>) -> f32 {
    let q = vec2<u32>(vec2<i32>(floor(p)) + vec2<i32>(100000));
    var h = (q.x * 374761393u) ^ (q.y * 668265263u);
    h = (h ^ (h >> 13u)) * 1274126177u;
    h = h ^ (h >> 16u);
    return f32(h & 65535u) / 65535.0;
}
// La pioggia: righe che cadono su un cilindro attorno a chi guarda. In w quante colonne fa il giro.
fn rain(in: VertexOutput) -> vec4<f32> {
    let p = in.world_position.xyz;
    let col = in.uv.x * beam.color.w + p.y * 0.35;
    let id = floor(col);
    let speed = 15.0 + 7.0 * hash(vec2<f32>(id, 3.0));
    let run = (p.y + globals.time * speed) / 5.0 + 30.0 * hash(vec2<f32>(id, 9.0));
    let drop = hash(vec2<f32>(id, floor(run)));
    let long = smoothstep(0.0, 0.03, fract(run)) * (1.0 - smoothstep(0.05, 0.10 + 0.16 * drop, fract(run)));
    let thin = 1.0 - smoothstep(0.03, 0.15, abs(fract(col) - 0.5));
    let d = normalize(p - view.world_position);
    return vec4<f32>(beam.color.rgb * long * thin * step(0.35, drop) * (1.0 - smoothstep(0.55, 0.9, abs(d.y))), 0.0);
}

// Moscerini e cenere: puntini che girano a vuoto nell'afa, scuri e qualcuno chiaro. In x quanto è lontano il velo, in y
// quanto sono grandi, in w le colonne col segno meno.
fn motes(in: VertexOutput) -> vec4<f32> {
    let p = in.world_position.xyz;
    let r = beam.color.x;
    let side = 6.2832 * r / -beam.color.w;
    let q = vec2<f32>(in.uv.x * -beam.color.w, (p.y + globals.time * 0.06) / side);
    let id = floor(q);
    let h = hash(id);
    let t = globals.time * (0.7 + 1.6 * hash(id + 3.0)) + h * 40.0;
    let at = vec2<f32>(0.5) + 0.32 * vec2<f32>(sin(t) * cos(t * 0.37), sin(t * 1.31 + h * 9.0));
    let size = beam.color.y * (0.5 + hash(id + 7.0));
    let on = step(0.94, hash(id + 11.0)) * step(distance(fract(q), at) * side, size);
    let d = normalize(p - view.world_position);
    let seen = on * (1.0 - smoothstep(0.5, 0.8, abs(d.y)));
    // uno su quattro è polline che prende il sole
    let fair = step(0.75, hash(id + 17.0));
    return vec4<f32>(vec3<f32>(0.60, 0.50, 0.30) * fair * 0.45, mix(0.62, 0.40, fair)) * seen;
}

// color.w: quanto il bordo sfuma in più, per gli aloni tondi; oltre venti è un velo di pioggia
@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    if (beam.color.w > 20.0) { return rain(in); }
    if (beam.color.w < -20.0) { return motes(in); }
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
