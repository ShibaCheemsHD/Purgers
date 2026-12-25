//! Tavolozza e materiale unico del gioco.
use crate::sim::voxel::mat;
use bevy::mesh::MeshVertexBufferLayoutRef;
use bevy::pbr::{MaterialPipeline, MaterialPipelineKey};
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError};
use bevy::shader::ShaderRef;

pub const ROWS: usize = 24;
pub const OCHRE: u8 = 20;
pub const GROUND: u8 = 21;
pub const RUST: u8 = 22;

/// Sei toni per materiale, dal più scuro al più chiaro. Le ombre virano al freddo, le luci al caldo.
fn ramp(m: u8) -> [u32; 6] {
    match m {
        mat::PLATE => [0x2a1c2e, 0x5b4048, 0x927060, 0xc7a67c, 0xead6a4, 0xfff6d8],
        mat::TAR => [0x08070f, 0x14111f, 0x241d33, 0x3a2e4b, 0x574769, 0x7f6d90],
        mat::FLESH => [0x26061a, 0x540c2a, 0x8e1837, 0xc93043, 0xf0634c, 0xffab78],
        mat::BONE => [0x4a3340, 0x86695f, 0xbd9f7c, 0xe6d09e, 0xfbeec4, 0xffffee],
        mat::CORE | mat::SAC => [0x3c0a48, 0x7d0f78, 0xc41a98, 0xf640b0, 0xff8fca, 0xffe2f2],
        mat::EYE => [0x4a0630, 0x8f0d4a, 0xe01f62, 0xff5a78, 0xffa394, 0xffeccc],
        mat::MAW => [0x0c0208, 0x1c0410, 0x34081a, 0x5c1024, 0x8a2030, 0xb84440],
        mat::STONE => [0x20233a, 0x3b3f56, 0x606273, 0x8b8784, 0xb6ac96, 0xddd2b2],
        mat::STONE_B => [0x1c2136, 0x33394f, 0x525868, 0x78797c, 0x9f9a8c, 0xc8bea2],
        mat::MORTAR => [0x171829, 0x2a2b3d, 0x434250, 0x625d61, 0x867c74, 0xaa9d88],
        mat::SUIT => [0x081527, 0x0d2c42, 0x144b5e, 0x24737c, 0x4fa79a, 0x9bdcbc],
        mat::ARMOR => [0x343653, 0x646a8a, 0x99a3b5, 0xcbd1cf, 0xefeede, 0xffffff],
        mat::STRIPE => [0x4a1420, 0x8e2c1c, 0xcf5418, 0xf58a22, 0xffc04a, 0xffeb9a],
        mat::LEATHER => [0x1c0e16, 0x3b1f1f, 0x643826, 0x925a30, 0xc08a48, 0xe6bd76],
        mat::STEEL => [0x14192b, 0x2d364d, 0x515e74, 0x7f8e9e, 0xb4c0c4, 0xe9eee6],
        mat::HALO => [0x7a3a10, 0xb8641a, 0xf09a20, 0xffc83c, 0xffe97a, 0xfffbd0],
        mat::VISOR => [0x7a2408, 0xc04a10, 0xf88420, 0xffb840, 0xffe080, 0xfffbe0],
        OCHRE => [0x2c1520, 0x59301f, 0x8f5622, 0xc28432, 0xe6b452, 0xffe08c],
        GROUND => [0x3a3547, 0x5e5661, 0x857b75, 0xaba190, 0xbdb39f, 0xdcd3bd],
        RUST => [0x24101c, 0x48202a, 0x743832, 0xa2583c, 0xc98352, 0xeab87c],
        _ => [0x0a0a12, 0x15161f, 0x242631, 0x383b46, 0x545862, 0x7a7e84],
    }
}

/// Fasce del cielo, dall'orizzonte in su.
pub const SKY: [u32; 4] = [0xb9ad9c, 0x8f96a3, 0x64788f, 0x47597a];

fn lin(hex: u32) -> Vec4 {
    let c = Color::srgb_u8((hex >> 16) as u8, (hex >> 8) as u8, hex as u8).to_linear();
    vec4(c.red, c.green, c.blue, 1.0)
}

#[derive(ShaderType, Clone, Debug)]
pub struct PaintData {
    ramps: [Vec4; ROWS * 6],
    sky: [Vec4; 4],
    pub flash: Vec4,
    /// x: grado di fusione, 0 pixel e 1 superficie unica.
    pub mode: Vec4,
}

#[derive(Asset, TypePath, AsBindGroup, Clone, Debug)]
pub struct Paint {
    #[uniform(0)]
    pub data: PaintData,
}

impl Paint {
    pub fn new() -> Paint {
        let mut ramps = [Vec4::ZERO; ROWS * 6];
        for r in 0..ROWS {
            for (i, c) in ramp(r as u8).into_iter().enumerate() {
                ramps[r * 6 + i] = lin(c);
            }
        }
        Paint { data: PaintData { ramps, sky: SKY.map(lin), flash: Vec4::ZERO, mode: Vec4::ZERO } }
    }
}

impl Material for Paint {
    fn fragment_shader() -> ShaderRef {
        "embedded://purgers/view/paint.wesl".into()
    }
    fn specialize(
        _: &MaterialPipeline,
        d: &mut RenderPipelineDescriptor,
        _: &MeshVertexBufferLayoutRef,
        _: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        d.primitive.cull_mode = None; // le fette si vedono da entrambi i lati
        Ok(())
    }
}
