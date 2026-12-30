// La terra del tavolo di guerra: il dipinto di `plat.rs`, e sopra ciò che cambia. La carne avanza e si ritira a chiazze dal
// punto in cui comincia, l'acqua si muove, passano le nuvole. Confini, zone scelte e frecce sono disegnati qui, aderenti
// al rilievo.
import bevy_pbr::render::{
    mesh_view_bindings::view,
    mesh_view_bindings::globals,
    forward_io::{VertexOutput, FragmentOutput},
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
};

struct Land {
    // per ogni contrada: da dove si allarga (xz), fin dove è arrivata, di che colore è accesa...
    tide: array<vec4<f32>, 14>,
    // x quanto era infestata, y quanto lo diventa, z riempimento, w 1 = a righe
    tone: array<vec4<f32>, 14>,
    glow: array<vec4<f32>, 14>,
    // le frecce: da xy a zw; colore e quanto sono cresciute
    path: array<vec4<f32>, 6>,
    dye: array<vec4<f32>, 6>,
    // xy mezza misura della terra, z fin dove si è alzata la nebbia, w quanto batte il Cuore
    size: vec4<f32>,
    // x quanto è notte, y quanto si vedono i confini, z quanto è aperto il Cuore
    dial: vec4<f32>,
}
@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> land: Land;
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var paint: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(102) var paint_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(103) var who: texture_2d<f32>;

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
    return mix(mix(hash(i), hash(i + vec2<f32>(1.0, 0.0)), f.x), mix(hash(i + vec2<f32>(0.0, 1.0)), hash(i + vec2<f32>(1.0, 1.0)), f.x), f.y);
}
fn fbm(p: vec2<f32>) -> f32 {
    return noise(p) * 0.55 + noise(p * 2.13 + 7.0) * 0.29 + noise(p * 4.4 + 3.0) * 0.16;
}
// Quanto è infestata la contrada `k` in un punto: la stessa riga sta in `board.rs`.
fn taint(k: u32, p: vec2<f32>) -> f32 {
    let t = land.tide[k];
    let gone = clamp((t.z - distance(p, t.xy)) / 7.0, 0.0, 1.0);
    return mix(land.tone[k].x, land.tone[k].y, gone);
}
struct Where { zone: u32, next: u32, edge: f32, rim: f32 }
fn place(p: vec2<f32>) -> Where {
    let n = vec2<f32>(textureDimensions(who));
    let at = (p / land.size.xy * 0.5 + 0.5) * n - 0.5;
    let i = vec2<i32>(floor(at));
    let f = at - floor(at);
    let top = vec2<i32>(n) - 1;
    let a = textureLoad(who, clamp(i, vec2<i32>(0), top), 0);
    let b = textureLoad(who, clamp(i + vec2<i32>(1, 0), vec2<i32>(0), top), 0);
    let c = textureLoad(who, clamp(i + vec2<i32>(0, 1), vec2<i32>(0), top), 0);
    let d = textureLoad(who, clamp(i + vec2<i32>(1, 1), vec2<i32>(0), top), 0);
    let near = textureLoad(who, clamp(vec2<i32>(round(at)), vec2<i32>(0), top), 0);
    // la distanza dal confine ha un segno solo se si sa da che parte si è
    let me = near.x;
    let s = vec4<f32>(select(-1.0, 1.0, a.x == me), select(-1.0, 1.0, b.x == me), select(-1.0, 1.0, c.x == me), select(-1.0, 1.0, d.x == me));
    let e = mix(mix(a.z * s.x, b.z * s.y, f.x), mix(c.z * s.z, d.z * s.w, f.x), f.y);
    let r = mix(mix(a.w, b.w, f.x), mix(c.w, d.w, f.x), f.y);
    var w: Where;
    w.zone = min(u32(near.x * 255.0 + 0.5), 13u);
    w.next = min(u32(near.y * 255.0 + 0.5), 13u);
    w.edge = max(e, 0.0) * 255.0 / 12.0;
    w.rim = (r * 255.0 - 128.0) / 4.0;
    return w;
}
// Quanta carne c'è: sopra 0,5 copre.
fn flesh(p: vec2<f32>, w: Where) -> f32 {
    let a = taint(w.zone, p);
    let b = taint(w.next, p);
    var f = mix(a, b, clamp(0.5 - w.edge / 9.0, 0.0, 0.5));
    // fuori dal fronte sfuma, tranne a oriente, da dove viene
    let rag = fbm(p * 0.10);
    f *= clamp(1.0 + (w.rim + rag * 14.0 - 3.0) / 16.0, 0.0, 1.0);
    let east = smoothstep(84.0, 108.0, p.x + (rag - 0.5) * 34.0) * max(taint(12u, p), taint(13u, p));
    return max(f, east);
}
// Il corpo della carne: alto dove è gonfia, basso nei solchi.
fn bulk(p: vec2<f32>) -> f32 {
    let warp = vec2<f32>(noise(p * 0.16), noise(p * 0.16 + 40.0)) * 5.0;
    let q = p + warp;
    let cord = 1.0 - abs(noise(q * 0.19) * 2.0 - 1.0);
    let fine = 1.0 - abs(noise(q * 0.52 + 11.0) * 2.0 - 1.0);
    let lump = fbm(q * 0.09 + 3.0);
    return pow(cord, 3.0) * 0.55 + pow(fine, 2.5) * 0.16 + lump * 0.7;
}
// Una freccia che striscia sul terreno: quanto si è dentro (negativo = dentro, in metri), e dove lungo il percorso.
fn arrow(k: i32, p: vec2<f32>) -> vec2<f32> {
    let a = land.path[k].xy;
    let b = land.path[k].zw;
    let long = max(distance(a, b), 0.1);
    let d = (b - a) / long;
    let r = p - a;
    let u = dot(r, d) / long;
    let bow = long * 0.16;
    let side = dot(r, vec2<f32>(-d.y, d.x)) - bow * 4.0 * clamp(u, 0.0, 1.0) * (1.0 - clamp(u, 0.0, 1.0));
    let grown = land.dye[k].w;
    let tip = grown;
    let head = 10.0 / long;
    var wide = mix(1.6, 3.4, clamp(u / max(tip, 0.01), 0.0, 1.0));
    if (u > tip - head) { wide = 7.6 * clamp((tip - u) / head, 0.0, 1.0); }
    let across = abs(side) - wide;
    return vec2<f32>(max(across, max(-u, u - tip) * long), u * long);
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var pbr = pbr_input_from_standard_material(in, is_front);
    let t = globals.time;
    let p = (in.uv * 2.0 - 1.0) * land.size.xy;
    let w = place(p);
    let base = textureSampleBias(paint, paint_sampler, in.uv, -0.5);
    var c = base.rgb;
    var rough = 0.92;
    var n = normalize(in.world_normal);
    var glow = vec3<f32>(0.0);
    let deep = base.a;

    // ---- l'acqua: increspature, luccichii e la schiuma che va e viene
    if (deep > 0.02) {
        let sea = step(p.x, -84.0);
        let run = select(vec2<f32>(0.0, t * 1.6), vec2<f32>(t * 0.5, t * 0.25), sea > 0.5);
        let a = noise(p * vec2<f32>(0.9, 0.55) - run);
        let b = noise(p * vec2<f32>(1.9, 1.3) - run * 1.7 + 9.0);
        n = normalize(n + vec3<f32>(a - 0.5, 0.0, b - 0.5) * 0.55 * smoothstep(0.02, 0.2, deep));
        rough = mix(0.5, 0.16, smoothstep(0.05, 0.3, deep));
        c *= 0.86 + 0.28 * a;
        let wash = deep * 26.0 + (noise(p * 0.25) - 0.5) * 5.0 - 3.4 - 1.5 * sin(t * 0.55 + p.y * 0.03);
        c = mix(c, vec3<f32>(0.80, 0.84, 0.78), sea * (1.0 - smoothstep(0.25, 0.75, abs(wash))) * (0.35 + 0.5 * b));
    }

    // ---- la carne
    let f = flesh(p, w);
    let h = bulk(p);
    // si allarga prima nei solchi e a macchie, coi filamenti davanti
    let much = f + (h - 0.55) * 0.75 * (1.0 - abs(f * 2.0 - 1.0)) + (noise(p * 0.8) - 0.5) * 0.22 * (1.0 - abs(f * 2.0 - 1.0));
    let over = smoothstep(0.47, 0.53, much) * (1.0 - smoothstep(0.35, 0.8, deep));
    let brim = smoothstep(0.30, 0.50, much) * (1.0 - over);
    // attorno la terra muore: scura e secca
    c *= mix(vec3<f32>(1.0), vec3<f32>(0.42, 0.30, 0.26), brim * 0.9);
    if (over > 0.0) {
        let e = 0.22;
        let g = vec2<f32>(bulk(p + vec2<f32>(e, 0.0)) - h, bulk(p + vec2<f32>(0.0, e)) - h) / e;
        // il bordo è un labbro spesso
        let lip = 1.0 - smoothstep(0.53, 0.70, much);
        let ff = vec2<f32>(dpdx(much), dpdy(much));
        let px = dpdx(p);
        let py = dpdy(p);
        let det = px.x * py.y - px.y * py.x;
        let slope = vec2<f32>(ff.x * py.y - ff.y * px.y, ff.y * px.x - ff.x * py.x) / select(det, 1.0, abs(det) < 1e-9);
        let lean = -g * 1.35 - clamp(slope * 5.0, vec2<f32>(-1.6), vec2<f32>(1.6)) * lip;
        let nf = normalize(n + vec3<f32>(lean.x, 0.0, lean.y));
        let beat = land.size.w;
        // il battito parte dal Cuore e corre nella carne
        let wave = max(sin(distance(p, vec2<f32>(74.0, 0.0)) * 0.09 - t * 3.0), 0.0);
        var meat = mix(vec3<f32>(0.090, 0.010, 0.012), vec3<f32>(0.36, 0.045, 0.035), smoothstep(0.30, 0.95, h));
        meat = mix(meat, vec3<f32>(0.50, 0.16, 0.11), smoothstep(0.92, 1.20, h) * 0.7);
        meat = mix(meat, vec3<f32>(0.19, 0.045, 0.075), smoothstep(0.55, 0.75, noise(p * 0.07 + 60.0)) * 0.55);
        // la terra presa muore e si arrossa, ma si riconosce ancora; la carne ci cresce sopra a cordoni e a chiazze,
        // rada vicino alla costa e sempre più fitta verso il Cuore
        let gray = dot(c, vec3<f32>(0.3, 0.55, 0.15));
        let dead = mix(vec3<f32>(gray), c, 0.35) * vec3<f32>(0.92, 0.34, 0.28);
        let gap = mix(0.80, 0.42, smoothstep(-70.0, 95.0, p.x)) - lip * 0.12;
        let grown = smoothstep(gap, gap + 0.07, h);
        let shade = smoothstep(gap - 0.14, gap, h);
        let vein = 1.0 - smoothstep(0.02, 0.10, abs(noise(p * 0.21 + vec2<f32>(noise(p * 0.5), noise(p * 0.5 + 9.0)) * 1.2 + 80.0) - 0.5));
        glow += vec3<f32>(1.0, 0.10, 0.03) * vein * over * (0.35 + 0.65 * grown) * (0.05 + 0.40 * wave * wave + 0.5 * land.dial.z) * (0.7 + 0.6 * beat);
        c = mix(c, mix(dead * mix(1.0, 0.45, shade), meat, grown), over);
        n = normalize(mix(n, nf, over * grown));
        rough = mix(rough, mix(0.42, 0.68, h), over * grown);
    }

    // ---- le nuvole passano, piano
    let sky = fbm(p * 0.016 + vec2<f32>(t * 0.012, t * 0.005) + 20.0);
    c *= mix(1.0, 0.62, smoothstep(0.50, 0.66, sky));

    // ---- confini
    let line = land.dial.y;
    let mine = taint(w.zone, p);
    let other = taint(w.next, p);
    let within = step(0.0, w.rim);
    let front = abs(mine - other);
    let px = clamp(length(fwidth(p)), 0.02, 2.0);
    let dash = step(0.42, fract(dot(p, vec2<f32>(0.31, 0.27))));
    let thin = (1.0 - smoothstep(0.28, 0.28 + px, w.edge)) * within;
    let soft = mix(vec3<f32>(0.95, 0.90, 0.72), vec3<f32>(0.03, 0.0, 0.0), mine);
    c = mix(c, soft, thin * (1.0 - front) * line * mix(0.75 * dash, 0.55, mine));
    // il bordo esterno di tutto il fronte
    let hem = 1.0 - smoothstep(0.30, 0.30 + px, abs(w.rim));
    c = mix(c, soft, hem * line * 0.55 * mix(dash, 1.0, mine));

    // ---- le zone accese: il bordo brilla verso l'interno, dentro resta un velo
    let lit = land.glow[w.zone];
    let tone = land.tone[w.zone];
    let inner = min(w.edge, max(w.rim, 0.0));
    if (lit.w > 0.001 && w.rim > 0.0) {
        let rim = 1.0 - smoothstep(0.75, 0.75 + px, inner);
        let halo = exp(-inner * 0.55);
        let hatch = smoothstep(0.42, 0.50, abs(fract((p.x + p.y) * 0.22 - t * 0.35 * tone.w) - 0.5) * 2.0) * tone.w;
        let veil = tone.z * mix(0.55, 1.0, hatch);
        // il rosso di chi attacca deve restare rosso anche sopra i campi verdi
        let foe = step(lit.g, 0.2);
        c = mix(c, c * vec3<f32>(0.80, 0.13, 0.10), foe * clamp(veil * 2.2, 0.0, 1.0) * min(lit.w, 1.0));
        c = mix(c, lit.rgb * mix(0.8, 0.35, foe), clamp(rim + veil * mix(0.45, 0.95, foe), 0.0, 1.0) * min(lit.w, 1.0));
        glow += lit.rgb * lit.w * (rim * 1.5 + halo * 0.45 + veil * 0.12);
    }
    // ---- la linea del fronte: brace viva, che corre
    let hot = front * within * line;
    if (hot > 0.01) {
        let core = 1.0 - smoothstep(0.55, 0.55 + px, w.edge);
        let run = 0.65 + 0.35 * sin(dot(p, vec2<f32>(0.5, 0.65)) - t * 2.4);
        c = mix(c, vec3<f32>(1.0, 0.42, 0.08), core * hot);
        glow += vec3<f32>(1.0, 0.36, 0.06) * hot * (core * 1.1 * run + exp(-w.edge * 0.75) * 0.20);
    }

    // ---- le frecce
    for (var k = 0; k < 6; k++) {
        let d = land.dye[k];
        if (d.w <= 0.02) { continue; }
        let a = arrow(k, p);
        let ink = 1.0 - smoothstep(1.1, 1.1 + px, a.x);
        let body = 1.0 - smoothstep(-px, 0.0, a.x);
        let chev = fract((a.y - t * 7.0) / 5.0);
        let run = smoothstep(0.0, 0.08, chev) * (1.0 - smoothstep(0.55, 0.62, chev));
        c = mix(c, vec3<f32>(0.02, 0.008, 0.005), ink * 0.85);
        c = mix(c, d.rgb * mix(0.10, 0.30, run), body);
        glow = mix(glow, d.rgb * mix(0.40, 1.10, run) * body, max(body, ink));
        rough = mix(rough, 0.9, ink);
    }

    pbr.material.base_color = vec4<f32>(c, 1.0);
    pbr.material.perceptual_roughness = rough;
    pbr.material.metallic = 0.0;
    pbr.material.reflectance = vec3<f32>(0.35);
    pbr.material.emissive = vec4<f32>(0.0);
    pbr.N = n;
    var out: FragmentOutput;
    var got = apply_pbr_lighting(pbr).rgb * 0.32;
    got += glow * 0.9;

    // ---- la nebbia di guerra, che si apre quando si stende la mappa
    let open = land.size.z;
    let bank = fbm(p * 0.035 + vec2<f32>(t * 0.05, 0.0));
    let fog = smoothstep(-8.0, 26.0, p.x + (bank - 0.5) * 70.0 - open);
    let puff = mix(vec3<f32>(0.10, 0.09, 0.085), vec3<f32>(0.34, 0.31, 0.28), fbm(p * 0.06 - vec2<f32>(t * 0.06, t * 0.02)));
    got = mix(got, puff, fog);
    // i lati si perdono nel buio
    let far = max(abs(p.x) - land.size.x + 26.0, abs(p.y) - land.size.y + 14.0);
    got *= 1.0 - 0.85 * smoothstep(0.0, 26.0, far);

    out.color = main_pass_post_lighting_processing(pbr, vec4<f32>(got, 1.0));
    // la distanza viaggia nell'alfa: la passata finale ci disegna i contorni
    out.color.a = 2.0 + distance(in.world_position.xyz, view.world_position);
    return out;
}
