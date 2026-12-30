//! La passata finale col ricordo del fotogramma prima. Serve ai bordi a quadretti: un quadretto tiene il suo colore
//! finché quel colore è ancora lì dentro, quindi non lampeggia tra due tinte quando un bordo gli passa vicino.
use super::style::Finish;
use bevy::core_pipeline::tonemapping::tonemapping;
use bevy::core_pipeline::{Core3dSystems, FullscreenShader, schedule::Core3d};
use bevy::post_process::bloom::bloom;
use bevy::prelude::*;
use bevy::render::diagnostic::RecordDiagnostics;
use bevy::render::extract_component::{ComponentUniforms, DynamicUniformIndex, ExtractComponentPlugin, UniformComponentPlugin};
use bevy::render::render_resource::binding_types::{sampler, texture_2d, uniform_buffer};
use bevy::render::render_resource::*;
use bevy::render::renderer::{RenderContext, RenderDevice, ViewQuery};
use bevy::render::view::{ExtractedView, ViewTarget};
use bevy::render::{Render, RenderApp, RenderStartup, RenderSystems};

const KEPT: TextureFormat = TextureFormat::Rgba16Float;

#[derive(Resource)]
struct Pass {
    layout: BindGroupLayoutDescriptor,
    sampler: Sampler,
    desc: RenderPipelineDescriptor,
}
/// Il ricordo di una camera: si legge da uno e si scrive sull'altro, a turno.
#[derive(Component)]
struct Past {
    size: UVec2,
    keep: [TextureView; 2],
    turn: usize,
    format: TextureFormat,
    pipeline: CachedRenderPipelineId,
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
            (picture(), sampler(SamplerBindingType::Filtering), uniform_buffer::<Finish>(true), picture()),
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
    cmd.insert_resource(Pass { layout, sampler: device.create_sampler(&SamplerDescriptor::default()), desc });
}

/// Rifà il ricordo quando cambia la finestra.
fn prepare(
    mut cmd: Commands,
    device: Res<RenderDevice>,
    pass: Res<Pass>,
    cache: Res<PipelineCache>,
    views: Query<(Entity, &ExtractedView, &ViewTarget, Option<&Past>), With<Finish>>,
) {
    for (e, view, target, past) in &views {
        let full = target.main_texture().size();
        let size = uvec2(full.width, full.height);
        let format = view.target_format;
        if past.is_some_and(|p| p.size == size && p.format == format) {
            continue;
        }
        let keep = std::array::from_fn(|_| {
            let t = device.create_texture(&TextureDescriptor {
                label: Some("finish past"),
                size: full,
                mip_level_count: 1,
                sample_count: 1,
                dimension: TextureDimension::D2,
                format: KEPT,
                usage: TextureUsages::TEXTURE_BINDING | TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
            });
            t.create_view(&default())
        });
        let mut desc = pass.desc.clone();
        if let Some(Some(t)) = desc.fragment.as_mut().and_then(|f| f.targets.first_mut()) {
            t.format = format;
        }
        cmd.entity(e).insert(Past { size, keep, turn: 0, format, pipeline: cache.queue_render_pipeline(desc) });
    }
}

fn draw(
    view: ViewQuery<(&ViewTarget, &DynamicUniformIndex<Finish>, &mut Past)>,
    pass: Res<Pass>,
    cache: Res<PipelineCache>,
    data: Res<ComponentUniforms<Finish>>,
    device: Res<RenderDevice>,
    mut ctx: RenderContext,
) {
    let (target, index, mut past) = view.into_inner();
    let (Some(pipeline), Some(data)) = (cache.get_render_pipeline(past.pipeline), data.uniforms().binding()) else {
        return;
    };
    let (old, new) = (past.turn, 1 - past.turn);
    let post = target.post_process_write();
    let group = device.create_bind_group(
        "finish",
        &cache.get_bind_group_layout(&pass.layout),
        &BindGroupEntries::sequential((post.source, &pass.sampler, data, &past.keep[old])),
    );
    let gauge = ctx.diagnostic_recorder();
    let gauge = gauge.as_deref();
    let onto = |view| Some(RenderPassColorAttachment { view, depth_slice: None, resolve_target: None, ops: default() });
    {
        let mut p = ctx.command_encoder().begin_render_pass(&RenderPassDescriptor {
            label: Some("finish"),
            color_attachments: &[onto(post.destination), onto(&past.keep[new])],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        let span = gauge.pass_span(&mut p, "finish");
        p.set_pipeline(pipeline);
        p.set_bind_group(0, &group, &[index.index()]);
        p.draw(0..3, 0..1);
        span.end(&mut p);
    }
    past.turn = new;
}
