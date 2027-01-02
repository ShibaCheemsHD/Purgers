// Il mondo disegnato con un po' meno punti della finestra, riportato a misura intera. Curva di Catmull e Rom: tiene i bordi
// netti, dove la media semplice li impasterebbe. Il risultato non esce mai dai quattro punti attorno, o accanto al tratto
// nero nascerebbe un filo chiaro.
import bevy_ui_render::ui_vertex_output::UiVertexOutput;
@group(1) @binding(0) var img: texture_2d<f32>;
@group(1) @binding(1) var smp: sampler;

@fragment
fn fragment(in: UiVertexOutput) -> @location(0) vec4<f32> {
    let size = vec2<f32>(textureDimensions(img));
    let at = in.uv * size;
    let mid = floor(at - 0.5) + 0.5;
    let f = at - mid;
    let w0 = f * (-0.5 + f * (1.0 - 0.5 * f));
    let w1 = 1.0 + f * f * (-2.5 + 1.5 * f);
    let w2 = f * (0.5 + f * (2.0 - 1.5 * f));
    let w3 = f * f * (-0.5 + 0.5 * f);
    let w12 = w1 + w2;
    let p0 = (mid - 1.0) / size;
    let p3 = (mid + 2.0) / size;
    let p12 = (mid + w2 / w12) / size;
    // i quattro angoli pesano quasi niente: bastano cinque letture
    let a = vec3<f32>(w12.x * w0.y, w0.x * w12.y, w12.x * w12.y);
    let b = vec2<f32>(w3.x * w12.y, w12.x * w3.y);
    let sum = textureSampleLevel(img, smp, vec2<f32>(p12.x, p0.y), 0.0).rgb * a.x
        + textureSampleLevel(img, smp, vec2<f32>(p0.x, p12.y), 0.0).rgb * a.y
        + textureSampleLevel(img, smp, p12, 0.0).rgb * a.z
        + textureSampleLevel(img, smp, vec2<f32>(p3.x, p12.y), 0.0).rgb * b.x
        + textureSampleLevel(img, smp, vec2<f32>(p12.x, p3.y), 0.0).rgb * b.y;
    let c = sum / (a.x + a.y + a.z + b.x + b.y);
    let last = vec2<i32>(size) - 1;
    let k = vec2<i32>(mid);
    var low = vec3<f32>(1e9);
    var high = vec3<f32>(-1e9);
    for (var j = 0; j < 4; j++) {
        let s = textureLoad(img, clamp(k + vec2<i32>(j % 2, j / 2), vec2<i32>(0), last), 0).rgb;
        low = min(low, s);
        high = max(high, s);
    }
    return vec4<f32>(clamp(c, low, high), 1.0);
}
