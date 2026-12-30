//! I primi secondi. Una finestra appena aperta è bianca finché nessuno ci disegna, e la prima preparazione del gioco la
//! tiene ferma due secondi: qui resta nascosta finché non c'è pronta l'insegna, e l'insegna resta finché la scheda video non ha
//! preparato ciò che serve al menu.
use bevy::app::Main;
use bevy::asset::RenderAssetUsages;
use bevy::ecs::schedule::ScheduleLabel;
use bevy::prelude::*;
use bevy::render::render_resource::*;
use bevy::render::renderer::{RenderDevice, RenderGraph, RenderGraphSystems, RenderQueue};
use bevy::render::view::ExtractedWindow;
use bevy::render::{Render, RenderApp, RenderSystems};
use bevy::window::PrimaryWindow;
use bevy::winit::WINIT_WINDOWS;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::time::Instant;

/// Fotogrammi della sola insegna: a finestra nascosta, e poi in vista. Il gioco comincia a prepararsi dopo.
const DARK: u32 = 3;
const SHOWN: u32 = 7;
/// Oltre questi secondi l'insegna se ne va comunque.
const LONG: f32 = 16.0;
/// Quanti fotogrammi ha già fatto l'insegna da sola; oltre `SHOWN` sotto c'è il gioco.
static AGE: AtomicU32 = AtomicU32::new(0);

#[derive(ScheduleLabel, Clone, Debug, PartialEq, Eq, Hash)]
struct Dawn;

pub fn plugin(app: &mut App) {
    let mut first = Schedule::new(Dawn);
    first.add_systems(rise);
    app.add_schedule(first);
    app.main_mut().update_schedule = Some(Dawn.intern());
    let Some(render) = app.get_sub_app_mut(RenderApp) else { return };
    render.add_systems(Render, keep.after(RenderSystems::ExtractCommands).before(RenderSystems::PrepareViews));
    render.add_systems(RenderGraph, draw.after(RenderGraphSystems::Submit));
}

/// Prima solo l'insegna; poi, da qui in avanti, il giro normale.
fn rise(world: &mut World) {
    let age = AGE.load(Relaxed);
    if age <= SHOWN {
        // Bevy pretende dal primo fotogramma una sua forma di riserva: gliela si fa vedere, il resto aspetta il giro normale
        if age == 0 {
            let all: Vec<_> = world.resource::<Assets<Mesh>>().iter().filter(|m| m.1.asset_usage == RenderAssetUsages::all()).map(|m| AssetEvent::Added { id: m.0 }).collect();
            world.write_message_batch(all);
        }
        // l'orologio lo legge il giro normale: finché non c'è, chi disegna lo troverebbe pieno e si fermerebbe
        if let Some(clock) = world.get_resource::<bevy::time::TimeReceiver>() {
            while clock.0.try_recv().is_ok() {}
        }
        AGE.store(age + 1, Relaxed);
        if age == DARK {
            let Ok(e) = world.query_filtered::<Entity, With<PrimaryWindow>>().single(world) else { return };
            WINIT_WINDOWS.with_borrow(|all| _ = all.get_window(e).map(|w| w.set_visible(true)));
            world.get_mut::<Window>(e).unwrap().visible = true;
        }
        return;
    }
    world.run_schedule(Main);
}

const SHADER: &str = "
struct Out { @builtin(position) at: vec4<f32>, @location(0) uv: vec2<f32> }
@group(0) @binding(0) var sheet: texture_2d<f32>;
@vertex fn vertex(@builtin(vertex_index) k: u32) -> Out {
    let p = vec2<f32>(f32((k << 1u) & 2u), f32(k & 2u));
    return Out(vec4<f32>(p * vec2<f32>(2.0, -2.0) + vec2<f32>(-1.0, 1.0), 0.0, 1.0), p);
}
@fragment fn fragment(in: Out) -> @location(0) vec4<f32> {
    // punti interi, al centro: attorno continua la tinta del bordo
    let size = vec2<f32>(textureDimensions(sheet));
    let full = in.at.xy / max(in.uv, vec2<f32>(1e-6));
    let k = max(floor(min(full.x / size.x, full.y / size.y) + 0.05), 1.0);
    let q = (in.at.xy - full * 0.5) / k + size * 0.5;
    return vec4<f32>(textureLoad(sheet, clamp(vec2<i32>(floor(q)), vec2<i32>(0), vec2<i32>(size) - 1), 0).rgb, 1.0);
}";

/// L'insegna se n'è andata: comanda il gioco.
static GONE: AtomicBool = AtomicBool::new(false);
/// Senza una telecamera nella finestra Bevy non dà niente su cui disegnare, e non mostra ciò che c'è: finché c'è
/// l'insegna glielo si chiede a ogni fotogramma.
fn keep(mut windows: Query<&mut ExtractedWindow>) {
    if !GONE.load(Relaxed) {
        windows.iter_mut().for_each(|mut w| w.needs_initial_present = true);
    }
}

struct Sign {
    since: Instant,
    /// Fotogrammi di fila senza niente da preparare.
    calm: u32,
    pipe: Option<(RenderPipeline, BindGroup)>,
}

fn draw(
    windows: Query<&ExtractedWindow>,
    device: Res<RenderDevice>,
    queue: Res<RenderQueue>,
    cache: Res<PipelineCache>,
    mut sign: Local<Option<Sign>>,
) {
    if GONE.load(Relaxed) {
        return;
    }
    let s = sign.get_or_insert_with(|| Sign { since: Instant::now(), calm: 0, pipe: None });
    if AGE.load(Relaxed) > SHOWN {
        s.calm = if cache.waiting_pipelines().next().is_some() { 0 } else { s.calm + 1 };
        // i primi del gioco non contano: non ha ancora chiesto niente
        if s.calm > 12 || s.since.elapsed().as_secs_f32() > LONG {
            GONE.store(true, Relaxed);
            *sign = None;
            return;
        }
    }
    let Some((view, format)) = windows.iter().find_map(|w| Some((w.swap_chain_texture_view.as_ref()?, w.swap_chain_texture_view_format?))) else { return };
    let (pipe, group) = s.pipe.get_or_insert_with(|| ready(&device, &queue, format));
    let mut encoder = device.create_command_encoder(&default());
    {
        let mut p = encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("dawn"),
            color_attachments: &[Some(RenderPassColorAttachment { view, depth_slice: None, resolve_target: None, ops: default() })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        p.set_pipeline(pipe);
        p.set_bind_group(0, &**group, &[]);
        p.draw(0..3, 0..1);
    }
    queue.submit([encoder.finish()]);
}

fn ready(device: &RenderDevice, queue: &RenderQueue, format: TextureFormat) -> (RenderPipeline, BindGroup) {
    let (px, wide) = super::ui::open(include_bytes!("../../assets/alba.png"));
    let size = Extent3d { width: wide, height: px.len() as u32 / 4 / wide, depth_or_array_layers: 1 };
    let sheet = device.create_texture(&TextureDescriptor {
        label: Some("dawn"),
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: TextureDimension::D2,
        format: TextureFormat::Rgba8UnormSrgb,
        usage: TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST,
        view_formats: &[],
    });
    let rows = TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(wide * 4), rows_per_image: None };
    queue.write_texture(sheet.as_image_copy(), &px, rows, size);
    let view = sheet.create_view(&default());
    let code = ShaderModuleDescriptor { label: Some("dawn"), source: ShaderSource::Wgsl(SHADER.into()) };
    let code = device.create_and_validate_shader_module(code);
    let raw = device.wgpu_device();
    let pipe = raw.create_render_pipeline(&RawRenderPipelineDescriptor {
        label: Some("dawn"),
        layout: None,
        vertex: RawVertexState { module: &code, entry_point: Some("vertex"), buffers: &[], compilation_options: default() },
        fragment: Some(RawFragmentState { module: &code, entry_point: Some("fragment"), targets: &[Some(format.into())], compilation_options: default() }),
        primitive: default(),
        depth_stencil: None,
        multisample: default(),
        multiview_mask: None,
        cache: None,
    });
    let entries = [BindGroupEntry { binding: 0, resource: BindingResource::TextureView(&view) }];
    let group = device.create_bind_group("dawn", &pipe.get_bind_group_layout(0).into(), &entries);
    (pipe.into(), group)
}
