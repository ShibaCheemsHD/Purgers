//! La passata finale col ricordo del fotogramma prima. Serve ai bordi a quadretti: un quadretto tiene il suo colore
//! finché quel colore è ancora lì dentro, quindi non lampeggia tra due tinte quando un bordo gli passa vicino.
use super::style::Finish;
use bevy::core_pipeline::tonemapping::tonemapping;
use bevy::core_pipeline::{Core3dSystems, FullscreenShader, schedule::Core3d};
use bevy::post_process::bloom::bloom;
use bevy::prelude::*;
use bevy::render::diagnostic::RecordDiagnostics;
use bevy::render::extract_component::{ComponentUniforms, DynamicUniformIndex, ExtractComponentPlugin, UniformComponentPlugin};
use bevy::render::render_resource::binding_types::{sampler, texture_2d, texture_depth_2d, texture_depth_2d_multisampled, uniform_buffer};
use bevy::render::render_resource::*;
use bevy::render::renderer::{RenderContext, RenderDevice, ViewQuery};
use bevy::render::view::{ExtractedView, ViewDepthStencilTexture, ViewTarget};
use bevy::render::{Render, RenderApp, RenderStartup, RenderSystems};

const KEPT: TextureFormat = TextureFormat::Rgba16Float;

/// Un punto dello schermo su `n` per lato, e che cosa ci sta scritto.
const AWAY: TextureFormat = TextureFormat::Rg32Float;
const FAR: TextureFormat = TextureFormat::R32Float;
const RAYS: TextureFormat = TextureFormat::R16Float;

/// I conti fatti una volta per tutti i punti a cui servono, nell'ordine; l'ultima passata li raccoglie.
/// Rifarli per ogni punto prendeva da solo 6 ms dei 19 di un fotogramma, su una RTX 4070 a 1440 righe.
#[derive(Clone, Copy, PartialEq)]
enum Step {
    BigBlocks,
    SmallBlocks,
    Halve,
    Rays,
    Last,
}
const STEPS: [(Step, &str); 5] = [
    (Step::BigBlocks, "big_blocks"),
    (Step::SmallBlocks, "small_blocks"),
    (Step::Halve, "halve"),
    (Step::Rays, "rays"),
    (Step::Last, "fragment"),
];

#[derive(Resource)]
struct Pass {
    layout: BindGroupLayoutDescriptor,
    /// Ciò che serve a chi prepara, e a chi raccoglie.
    one: BindGroupLayoutDescriptor,
    /// Come `one`, con in più la distanza esatta: per i quadretti, a un campione per punto e a quattro.
    near: [BindGroupLayoutDescriptor; 2],
    all: BindGroupLayoutDescriptor,
    sampler: Sampler,
    smooth: Sampler,
    desc: RenderPipelineDescriptor,
}
/// Il ricordo di una camera: si legge da uno e si scrive sull'altro, a turno.
#[derive(Component)]
struct Past {
    size: UVec2,
    /// Lato di un quadretto grande, in punti; 0 = niente quadretti.
    cell: u32,
    /// Quattro campioni per punto.
    four: bool,
    keep: [TextureView; 2],
    turn: usize,
    format: TextureFormat,
    pipelines: [CachedRenderPipelineId; 5],
    /// Quadretti grandi e piccoli: colore, ricordo, distanza.
    blocks: [[TextureView; 3]; 2],
    half: TextureView,
    rays: TextureView,
}

pub fn plugin(app: &mut App) {
    app.add_plugins((ExtractComponentPlugin::<Finish>::default(), UniformComponentPlugin::<Finish>::default()));
    let Some(app) = app.get_sub_app_mut(RenderApp) else { return };
    app.add_systems(RenderStartup, setup)
        .add_systems(Render, prepare.in_set(RenderSystems::Prepare))
        .add_systems(Core3d, draw.in_set(Core3dSystems::PostProcess).before(bloom).before(tonemapping));
}

fn setup(mut cmd: Commands, device: Res<RenderDevice>, assets: Res<AssetServer>, full: Res<FullscreenShader>) {
    let picture = || texture_2d(TextureSampleType::Float { filterable: true });
    let layout = BindGroupLayoutDescriptor::new(
        "finish",
        &BindGroupLayoutEntries::sequential(
            ShaderStages::FRAGMENT,
            (picture(), sampler(SamplerBindingType::NonFiltering), uniform_buffer::<Finish>(true), picture()),
        ),
    );
    let one = BindGroupLayoutDescriptor::new(
        "finish one",
        &BindGroupLayoutEntries::single(ShaderStages::FRAGMENT, texture_2d(TextureSampleType::Float { filterable: false })),
    );
    let near = [texture_depth_2d(), texture_depth_2d_multisampled()].map(|depth| {
        let first = texture_2d(TextureSampleType::Float { filterable: false });
        BindGroupLayoutDescriptor::new("finish near", &BindGroupLayoutEntries::with_indices(ShaderStages::FRAGMENT, ((0, first), (10, depth))))
    });
    let exact = || texture_2d(TextureSampleType::Float { filterable: false });
    let all = BindGroupLayoutDescriptor::new(
        "finish all",
        &BindGroupLayoutEntries::with_indices(
            ShaderStages::FRAGMENT,
            (
                (1, exact()),
                (2, exact()),
                (3, exact()),
                (4, exact()),
                (5, exact()),
                (6, exact()),
                (7, exact()),
                (8, picture()),
                (9, sampler(SamplerBindingType::Filtering)),
            ),
        ),
    );
    let target = |format| Some(ColorTargetState { format, blend: None, write_mask: ColorWrites::ALL });
    let desc = RenderPipelineDescriptor {
        label: Some("finish".into()),
        layout: vec![layout.clone()],
        vertex: full.to_vertex_state(),
        fragment: Some(FragmentState {
            shader: assets.load("embedded://purgers/view/finish.wesl"),
            targets: vec![target(KEPT), target(KEPT)],
            ..default()
        }),
        ..default()
    };
    let sampler = device.create_sampler(&SamplerDescriptor::default());
    let smooth = device.create_sampler(&SamplerDescriptor { mag_filter: FilterMode::Linear, min_filter: FilterMode::Linear, ..default() });
    cmd.insert_resource(Pass { layout, one, near, all, sampler, smooth, desc });
}

/// Rifà il ricordo quando cambia la finestra.
fn prepare(
    mut cmd: Commands,
    device: Res<RenderDevice>,
    pass: Res<Pass>,
    cache: Res<PipelineCache>,
    views: Query<(Entity, &ExtractedView, &ViewTarget, &Finish, &Msaa, Option<&Past>)>,
) {
    for (e, view, target, fin, msaa, past) in &views {
        let full = target.main_texture().size();
        let size = uvec2(full.width, full.height);
        let format = view.target_format;
        let cell = if fin.cell.x > 0.5 { fin.cell.x as u32 } else { 0 };
        let four = *msaa != Msaa::Off;
        if past.is_some_and(|p| p.size == size && p.format == format && p.cell == cell && p.four == four) {
            continue;
        }
        let sheet = |label, each: u32, format| {
            let t = device.create_texture(&TextureDescriptor {
                label: Some(label),
                size: Extent3d { width: full.width.div_ceil(each), height: full.height.div_ceil(each), depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: TextureDimension::D2,
                format,
                usage: TextureUsages::TEXTURE_BINDING | TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
            });
            t.create_view(&default())
        };
        let keep = std::array::from_fn(|_| sheet("finish past", 1, KEPT));
        // senza quadretti basta un punto solo, che nessuno legge
        let small = |each: u32| if cell > 0 { each } else { full.width.max(full.height) };
        let blocks = [small(cell), small(cell.saturating_sub(1).max(1))].map(|n| [KEPT, KEPT, AWAY].map(|f| sheet("finish blocks", n, f)));
        let pipelines = STEPS.map(|(step, name)| {
            let mut desc = pass.desc.clone();
            desc.label = Some(format!("finish {name}").into());
            match step {
                Step::BigBlocks | Step::SmallBlocks => desc.layout.push(pass.near[four as usize].clone()),
                Step::Rays => desc.layout.push(pass.one.clone()),
                Step::Last => desc.layout.push(pass.all.clone()),
                Step::Halve => {}
            }
            let f = desc.fragment.as_mut().unwrap();
            f.entry_point = Some(name.into());
            if four {
                f.shader_defs.push("QUATTRO".into());
            }
            let onto: &[TextureFormat] = match step {
                Step::BigBlocks | Step::SmallBlocks => &[KEPT, KEPT, AWAY],
                Step::Halve => &[FAR],
                Step::Rays => &[RAYS],
                Step::Last => &[format, KEPT],
            };
            f.targets = onto.iter().map(|f| Some(ColorTargetState { format: *f, blend: None, write_mask: ColorWrites::ALL })).collect();
            cache.queue_render_pipeline(desc)
        });
        let (half, rays) = (sheet("finish half", 2, FAR), sheet("finish rays", 2, RAYS));
        cmd.entity(e).insert(Past { size, cell, four, keep, turn: 0, format, pipelines, blocks, half, rays });
    }
}

fn draw(
    view: ViewQuery<(&ViewTarget, &DynamicUniformIndex<Finish>, &Finish, &ViewDepthStencilTexture, &mut Past)>,
    pass: Res<Pass>,
    cache: Res<PipelineCache>,
    data: Res<ComponentUniforms<Finish>>,
    device: Res<RenderDevice>,
    mut ctx: RenderContext,
) {
    let (target, index, fin, depth, mut past) = view.into_inner();
    let Some(data) = data.uniforms().binding() else { return };
    let ready = past.pipelines.map(|p| cache.get_render_pipeline(p));
    if ready.iter().any(|p| p.is_none()) {
        return;
    }
    let (old, new) = (past.turn, 1 - past.turn);
    let post = target.post_process_write();
    let group = device.create_bind_group(
        "finish",
        &cache.get_bind_group_layout(&pass.layout),
        &BindGroupEntries::sequential((post.source, &pass.sampler, data, &past.keep[old])),
    );
    let one = |view: &TextureView| device.create_bind_group("finish one", &cache.get_bind_group_layout(&pass.one), &BindGroupEntries::single(view));
    let [big, small] = &past.blocks;
    let deep = depth.texture().create_view(&TextureViewDescriptor { aspect: TextureAspect::DepthOnly, ..default() });
    let near = |view: &TextureView| {
        let layout = cache.get_bind_group_layout(&pass.near[past.four as usize]);
        device.create_bind_group("finish near", &layout, &BindGroupEntries::with_indices(((0, view), (10, &deep))))
    };
    let all = device.create_bind_group(
        "finish all",
        &cache.get_bind_group_layout(&pass.all),
        &BindGroupEntries::with_indices((
            (1, &big[0]),
            (2, &big[1]),
            (3, &big[2]),
            (4, &small[0]),
            (5, &small[1]),
            (6, &small[2]),
            (7, &past.half),
            (8, &past.rays),
            (9, &pass.smooth),
        )),
    );
    let gauge = ctx.diagnostic_recorder();
    let gauge = gauge.as_deref();
    for ((step, name), pipeline) in STEPS.into_iter().zip(ready) {
        let (onto, more): (Vec<&TextureView>, _) = match step {
            Step::BigBlocks if past.cell > 0 => (big.iter().collect(), Some(near(&small[2]))), // `one` qui non si legge: basta che non sia dove si scrive
            Step::SmallBlocks if past.cell > 0 => (small.iter().collect(), Some(near(&big[2]))),
            Step::Halve if fin.art.y > 0.0 || fin.art.w > 0.0 => (vec![&past.half], None),
            Step::Rays if fin.art.y > 0.0 => (vec![&past.rays], Some(one(&past.half))),
            Step::Last => (vec![post.destination, &past.keep[new]], Some(all.clone())),
            _ => continue,
        };
        let onto: Vec<_> = onto.into_iter().map(|view| Some(RenderPassColorAttachment { view, depth_slice: None, resolve_target: None, ops: default() })).collect();
        let mut p = ctx.command_encoder().begin_render_pass(&RenderPassDescriptor {
            label: Some("finish"),
            color_attachments: &onto,
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        let span = gauge.pass_span(&mut p, if step == Step::Last { "finish" } else { name });
        p.set_pipeline(pipeline.unwrap());
        p.set_bind_group(0, &group, &[index.index()]);
        if let Some(g) = &more {
            p.set_bind_group(1, g, &[]);
        }
        p.draw(0..3, 0..1);
        span.end(&mut p);
    }
    past.turn = new;
}
