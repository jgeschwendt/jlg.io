//! Fullscreen animated shader background rendered into the `#bevy-bg` canvas.

mod pointer;

use bevy::{
    asset::embedded_asset,
    camera::{RenderTarget, visibility::RenderLayers},
    image::ImageSampler,
    prelude::*,
    render::render_resource::{AsBindGroup, ShaderType, TextureFormat},
    shader::ShaderRef,
    sprite_render::{Material2d, Material2dPlugin},
};

use crate::pointer::{Pointer, PointerPlugin};

const SIM_LAYER: usize = 1;
const SIM_RESOLUTION: Vec2 = Vec2::new(480.0, 270.0);

#[derive(Asset, AsBindGroup, Clone, TypePath)]
struct BackgroundMaterial {
    #[texture(1)]
    #[sampler(2)]
    fluid: Handle<Image>,
    #[uniform(0)]
    tint: LinearRgba,
}

impl Material2d for BackgroundMaterial {
    fn fragment_shader() -> ShaderRef {
        "embedded://background/background.wgsl".into()
    }
}

#[derive(Asset, AsBindGroup, Clone, TypePath)]
struct SimMaterial {
    #[uniform(0)]
    params: SimParams,
    #[texture(1)]
    state: Handle<Image>,
}

impl Material2d for SimMaterial {
    fn fragment_shader() -> ShaderRef {
        "embedded://background/sim.wgsl".into()
    }
}

#[derive(Clone, Default, ShaderType)]
#[expect(
    clippy::arbitrary_source_item_ordering,
    reason = "field order is the uniform's memory layout"
)]
struct SimParams {
    mouse: Vec4,
    resolution: Vec2,
    mouse_active: f32,
}

#[derive(Component)]
struct Backdrop;

#[derive(Component)]
struct SimCamera;

/// The ping-pong pair (`[write, read]` for the coming frame, swapped after each), the two
/// materials that reference it, and the history the sim shader needs each frame.
#[derive(Resource)]
struct SimState {
    backdrop: Handle<BackgroundMaterial>,
    images: [Handle<Image>; 2],
    pointer: Option<Vec2>,
    quad: Handle<SimMaterial>,
}

struct BackgroundPlugin;

impl Plugin for BackgroundPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "background.wgsl");
        embedded_asset!(app, "sim.wgsl");
        app.insert_resource(ClearColor(Color::BLACK))
            .add_plugins((
                Material2dPlugin::<BackgroundMaterial>::default(),
                Material2dPlugin::<SimMaterial>::default(),
                PointerPlugin,
            ))
            .add_systems(Startup, setup)
            .add_systems(Update, (advance_sim, fit_to_window));
    }
}

fn main() {
    App::new()
        .add_plugins((
            DefaultPlugins.set(WindowPlugin {
                primary_window: Some(Window {
                    canvas: Some("#bevy-bg".into()),
                    fit_canvas_to_parent: true,
                    prevent_default_event_handling: false,
                    ..default()
                }),
                ..default()
            }),
            BackgroundPlugin,
        ))
        .run();
}

// Rgba16Float carries signed velocity and pressure; WebGL2 renders to it through
// EXT_color_buffer_float and filters half-float linearly in core.
fn sim_target(images: &mut Assets<Image>) -> Handle<Image> {
    let size = SIM_RESOLUTION.as_uvec2();
    let mut image = Image::new_target_texture(size.x, size.y, TextureFormat::Rgba16Float, None);
    image.sampler = ImageSampler::linear();
    images.add(image)
}

#[expect(clippy::single_call_fn, reason = "registered as a Startup system")]
fn setup(
    mut backgrounds: ResMut<'_, Assets<BackgroundMaterial>>,
    mut commands: Commands<'_, '_>,
    mut images: ResMut<'_, Assets<Image>>,
    mut meshes: ResMut<'_, Assets<Mesh>>,
    mut sims: ResMut<'_, Assets<SimMaterial>>,
) {
    let targets = [sim_target(&mut images), sim_target(&mut images)];
    let backdrop = backgrounds.add(BackgroundMaterial {
        fluid: targets[1].clone(),
        // Deep blue anchor for thin wash; the shader ramps it toward violet as the
        // ink thickens.
        tint: LinearRgba::new(0.06, 0.10, 0.34, 1.0),
    });
    let quad = sims.add(SimMaterial {
        params: SimParams {
            resolution: SIM_RESOLUTION,
            ..default()
        },
        state: targets[0].clone(),
    });

    commands.spawn(Camera2d);
    commands.spawn((
        Backdrop,
        Mesh2d(meshes.add(Rectangle::default())),
        MeshMaterial2d(backdrop.clone()),
    ));

    // WebGL2 has no compute shaders, so the fluid steps as a fragment ping-pong: an
    // offscreen camera on its own render layer redraws the whole state texture.
    commands.spawn((
        Camera2d,
        Camera {
            order: -1,
            ..default()
        },
        // Srgb compositing would swap the intermediate target for Rgba8Unorm and gamma
        // the blit, clamping away the signed velocity and pressure the state carries.
        CompositingSpace::Linear,
        Msaa::Off,
        RenderLayers::layer(SIM_LAYER),
        RenderTarget::Image(targets[1].clone().into()),
        SimCamera,
    ));
    commands.spawn((
        Mesh2d(meshes.add(Rectangle::default())),
        MeshMaterial2d(quad.clone()),
        RenderLayers::layer(SIM_LAYER),
        Transform::from_scale(SIM_RESOLUTION.extend(1.0)),
    ));

    commands.insert_resource(SimState {
        backdrop,
        images: targets,
        pointer: None,
        quad,
    });
}

// Swap the ping-pong pair and refresh the sim uniforms. The backdrop samples the
// texture written this frame; the sim camera (order -1) has already filled it.
#[expect(
    clippy::arithmetic_side_effects,
    reason = "`Vec2` operators are componentwise float math and cannot overflow"
)]
#[expect(
    clippy::needless_pass_by_value,
    reason = "Bevy extracts system params by value"
)]
#[expect(clippy::single_call_fn, reason = "registered as an Update system")]
fn advance_sim(
    mut backgrounds: ResMut<'_, Assets<BackgroundMaterial>>,
    mut sims: ResMut<'_, Assets<SimMaterial>>,
    mut state: ResMut<'_, SimState>,
    mut target: Single<'_, '_, &mut RenderTarget, With<SimCamera>>,
    pointer: Res<'_, Pointer>,
    window: Single<'_, '_, &Window>,
) {
    let [write, read] = state.images.clone();
    state.images.swap(0, 1);

    // Client CSS pixels are y-down and so is the sim's texel space, so this is a
    // plain rescale. A pointer that just woke up has no meaningful previous position.
    let viewport = window.size().max(Vec2::ONE);
    let current = pointer.position * SIM_RESOLUTION / viewport;
    let prior = state.pointer.unwrap_or(current);
    state.pointer = pointer.active.then_some(current);

    if let Some(mut material) = sims.get_mut(&state.quad) {
        material.params.mouse = Vec4::new(current.x, current.y, prior.x, prior.y);
        material.params.mouse_active = f32::from(pointer.active);
        material.state = read;
    }
    if let Some(mut material) = backgrounds.get_mut(&state.backdrop) {
        material.fluid = write.clone();
    }
    **target = RenderTarget::Image(write.into());
}

// Keep the unit quad stretched across the window; Camera2d maps 1 world unit to 1 px.
// The 2px overscan hides logical/physical rounding slivers at the viewport edges.
#[expect(
    clippy::arithmetic_side_effects,
    reason = "`Vec2` operators are componentwise float math and cannot overflow"
)]
#[expect(
    clippy::needless_pass_by_value,
    reason = "Bevy extracts system params by value"
)]
#[expect(clippy::single_call_fn, reason = "registered as an Update system")]
fn fit_to_window(
    window: Single<'_, '_, &Window>,
    mut backdrops: Query<'_, '_, &mut Transform, With<Backdrop>>,
) {
    let scale = (window.size() + Vec2::splat(2.0)).extend(1.0);
    for mut transform in &mut backdrops {
        if transform.scale != scale {
            transform.scale = scale;
        }
    }
}
