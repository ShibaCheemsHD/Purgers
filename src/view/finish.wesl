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

@fragment
fn fragment(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let size = vec2<f32>(textureDimensions(img));
    let raw = textureSampleLevel(img, smp, in.uv, 0.0);
    var c = raw.rgb;
    if (fin.dial.x > 0.0) {
        // il tratto si gonfia e si assottiglia come fatto a pennello
        let hand = 0.55 + 0.9 * soft(in.uv * size / 46.0);
        let px = vec2<f32>(1.0) / size * (size.y / 900.0) * fin.dial.x * hand;
        var d = far(in.uv);
        if (d > 0.0) {
            // sul bordo il pixel mescola vicino e lontano: conta come vicino, o resta un filo chiaro nel tratto
            let e = vec2<f32>(1.0) / size;
            let u = vec4<f32>(far(in.uv + vec2<f32>(e.x, 0.0)), far(in.uv - vec2<f32>(e.x, 0.0)), far(in.uv + vec2<f32>(0.0, e.y)), far(in.uv - vec2<f32>(0.0, e.y)));
            let least = min(min(u.x, u.y), min(u.z, u.w));
            let most = max(max(u.x, u.y), max(u.z, u.w));
            if (least > 0.0 && most - least > 0.05 * d + 0.004 * d * d) { d = min(d, least); }
            var line = 0.0;
            // otto coppie di punti opposti su due raggi: quante vedono un salto dà un bordo morbido
            for (var k = 0; k < 8; k++) {
                let t = f32(k) * 0.3927;
                let o = vec2<f32>(cos(t), sin(t)) * select(1.0, 0.5, k % 2 == 1);
                let a = far(in.uv + o * px);
                let b = far(in.uv - o * px);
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
    // contrasto attorno al grigio medio, poi ombre e luci tinte in modo diverso
    let grey = 0.18;
    let l0 = max(dot(c, vec3<f32>(0.2126, 0.7152, 0.0722)), 0.00001);
    c *= pow(l0 / grey, fin.low.w - 1.0);
    let l = max(dot(c, vec3<f32>(0.2126, 0.7152, 0.0722)), 0.00001);
    c = max(mix(vec3<f32>(l), c, fin.high.w), vec3<f32>(0.0));
    c *= mix(fin.low.rgb, fin.high.rgb, smoothstep(0.02, 0.9, l));
    let q = in.uv - 0.5;
    c *= 1.0 - fin.dial.y * smoothstep(0.18, 0.62, dot(q, q) * 1.6);
    c *= 1.0 + (hash(in.uv * size) - 0.5) * fin.dial.z;
    return vec4<f32>(c, 1.0);
}
