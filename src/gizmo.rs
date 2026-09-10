//! Gizmo visualization for spatial audio.
//!
//! This module provides debug visualization for spatial audio emitters,
//! helping you visualize the distance attenuation properties of your
//! spatial audio nodes.
//!
//! # Usage
//!
//! Enable the `gizmo` feature in your `Cargo.toml`:
//!
//! ```toml
//! bevy_seedling = { version = "0.6.1", features = ["gizmos"] }
//! ```
//!
//! The gizmo plugin is automatically added when the feature is enabled.
//!
//! To visualize all spatial emitters, set `draw_all` to `true`:
//!
//! ```no_run
//! # use bevy::prelude::*;
//! # use bevy_seedling::prelude::*;
//! fn enable_spatial_gizmos(mut config_store: ResMut<GizmoConfigStore>) {
//!     let (_, config) = config_store.config_mut::<SpatialGizmoConfigGroup>();
//!     config.draw_all = true;
//! }
//! ```
//!
//! Or add [`ShowSpatialGizmo`] to specific entities:
//!
//! ```
//! # use bevy::prelude::*;
//! # use bevy_seedling::prelude::*;
//! fn spawn_spatial_with_gizmo(mut commands: Commands, server: Res<AssetServer>) {
//!     commands.spawn((
//!         SamplePlayer::new(server.load("my_sample.wav")),
//!         Transform::default(),
//!         sample_effects![SpatialBasicNode::default()],
//!         ShowSpatialGizmo::default(),
//!     ));
//! }
//! ```

use bevy_app::{Plugin, PostUpdate};
use bevy_color::{Color, palettes::tailwind::*};
use bevy_ecs::{
    component::Component,
    entity::Entity,
    query::Without,
    reflect::ReflectComponent,
    schedule::IntoScheduleConfigs,
    system::{Query, Res},
};
use bevy_gizmos::{
    AppGizmoBuilder,
    config::{GizmoConfigGroup, GizmoConfigStore},
    GizmoPlugin,
    gizmos::Gizmos,
};
use bevy_math::prelude::*;
use bevy_reflect::{Reflect, std_traits::ReflectDefault};
use bevy_transform::{TransformSystems, prelude::*};
use firewheel::nodes::spatial_basic::SpatialBasicNode;

use crate::pool::sample_effects::EffectOf;

/// A [`Plugin`] that provides visualization of spatial audio emitters for debugging.
pub struct SpatialGizmoPlugin;

impl Plugin for SpatialGizmoPlugin {
    fn build(&self, app: &mut bevy_app::App) {
        if !app.is_plugin_added::<GizmoPlugin>() {
            app.add_plugins(GizmoPlugin);
        }

        app.init_gizmo_group::<SpatialGizmoConfigGroup>()
            .add_systems(
                PostUpdate,
                (
                    draw_spatial_gizmos,
                    draw_all_spatial_gizmos.run_if(|config: Res<GizmoConfigStore>| {
                        config.config::<SpatialGizmoConfigGroup>().1.draw_all
                    }),
                )
                    .after(TransformSystems::Propagate),
            );
    }
}

/// Configures how a color is attributed to a spatial audio gizmo.
#[derive(Debug, Clone, Copy, Default, Reflect)]
#[reflect(Clone, Default)]
pub enum SpatialGizmoColor {
    /// User-specified color.
    Manual(Color),
    /// Use the default colors from [`SpatialGizmoConfigGroup`].
    #[default]
    Default,
}

/// The [`GizmoConfigGroup`] used to configure the visualization of spatial audio.
#[derive(Clone, Reflect, GizmoConfigGroup)]
#[reflect(Clone, Default)]
pub struct SpatialGizmoConfigGroup {
    /// Draw a gizmo for all spatial emitters if `true`.
    ///
    /// Defaults to `false`.
    pub draw_all: bool,

    /// Default color strategy for all spatial gizmos.
    ///
    /// Defaults to [`SpatialGizmoColor::Default`].
    pub color: SpatialGizmoColor,

    /// The color of the reference distance sphere.
    ///
    /// The reference distance is where the sound begins to attenuate.
    /// Sounds within this distance are at full volume.
    ///
    /// Defaults to a green color.
    pub reference_distance_color: Color,

    /// The color of the max distance sphere.
    ///
    /// For the `Linear` distance model, sounds beyond this distance
    /// are silent. For other models, this represents where attenuation
    /// becomes very significant.
    ///
    /// Defaults to a red color.
    pub max_distance_color: Color,

    /// The color for the direction indicator.
    ///
    /// Shows the forward direction of the emitter.
    ///
    /// Defaults to a blue color.
    pub direction_color: Color,

    /// The resolution of the spheres (number of line segments per circle).
    ///
    /// Higher values produce smoother spheres but cost more to render.
    ///
    /// Defaults to `32`.
    pub sphere_resolution: u32,
}

impl Default for SpatialGizmoConfigGroup {
    fn default() -> Self {
        Self {
            draw_all: false,
            color: SpatialGizmoColor::Default,
            reference_distance_color: GREEN_400.into(),
            max_distance_color: RED_400.into(),
            direction_color: BLUE_400.into(),
            sphere_resolution: 32,
        }
    }
}

/// Add this [`Component`] to an entity to draw its spatial audio gizmo.
///
/// The entity should have either:
/// - A [`SpatialBasicNode`] component directly, or
/// - Be a sample player with spatial effects (the effect entity will be visualized)
#[derive(Component, Reflect, Default, Debug)]
#[reflect(Component, Default, Debug)]
pub struct ShowSpatialGizmo {
    /// Override the default color strategy for this specific gizmo.
    /// If [`None`], uses the color from [`SpatialGizmoConfigGroup`].
    ///
    /// Defaults to [`None`].
    pub color: Option<SpatialGizmoColor>,
}

/// Draw a spatial emitter gizmo at the given position.
fn draw_spatial_emitter_gizmo(
    position: Vec3,
    spatial: &SpatialBasicNode,
    config: &SpatialGizmoConfigGroup,
    gizmos: &mut Gizmos<SpatialGizmoConfigGroup>,
) {
    let reference_distance = spatial.distance_attenuation.reference_distance;
    let max_distance = spatial.distance_attenuation.max_distance;

    // Draw reference distance sphere (inner sphere - full volume range)
    gizmos
        .sphere(
            position,
            reference_distance,
            config.reference_distance_color,
        )
        .resolution(config.sphere_resolution);

    // Draw max distance sphere (outer sphere - where sound becomes silent/very quiet)
    gizmos
        .sphere(position, max_distance, config.max_distance_color)
        .resolution(config.sphere_resolution);

    // Draw a small cross at the center to mark the exact emitter position
    let cross_size = reference_distance.min(0.5);
    gizmos.line(
        position - Vec3::X * cross_size,
        position + Vec3::X * cross_size,
        config.direction_color,
    );
    gizmos.line(
        position - Vec3::Y * cross_size,
        position + Vec3::Y * cross_size,
        config.direction_color,
    );
    gizmos.line(
        position - Vec3::Z * cross_size,
        position + Vec3::Z * cross_size,
        config.direction_color,
    );
}

/// Draw gizmos for entities with [`ShowSpatialGizmo`] component.
fn draw_spatial_gizmos(
    // Direct spatial nodes with transform
    direct_query: Query<(&SpatialBasicNode, &GlobalTransform, &ShowSpatialGizmo)>,
    // Effect-based spatial nodes (from sample_effects!)
    effect_query: Query<(&SpatialBasicNode, &EffectOf, &ShowSpatialGizmo)>,
    effect_parents: Query<&GlobalTransform>,
    mut gizmos: Gizmos<SpatialGizmoConfigGroup>,
) {
    // Draw direct spatial nodes
    for (spatial, transform, _show) in &direct_query {
        draw_spatial_emitter_gizmo(
            transform.translation(),
            spatial,
            gizmos.config_ext,
            &mut gizmos,
        );
    }

    // Draw effect-based spatial nodes
    for (spatial, effect_of, _show) in &effect_query {
        if let Ok(transform) = effect_parents.get(effect_of.0) {
            draw_spatial_emitter_gizmo(
                transform.translation(),
                spatial,
                gizmos.config_ext,
                &mut gizmos,
            );
        }
    }
}

/// Draw gizmos for all spatial emitters when `draw_all` is enabled.
fn draw_all_spatial_gizmos(
    // Direct spatial nodes with transform (without ShowSpatialGizmo to avoid duplicates)
    direct_query: Query<(&SpatialBasicNode, &GlobalTransform), Without<ShowSpatialGizmo>>,
    // Effect-based spatial nodes (without ShowSpatialGizmo to avoid duplicates)
    effect_query: Query<(&SpatialBasicNode, &EffectOf), Without<ShowSpatialGizmo>>,
    effect_parents: Query<&GlobalTransform>,
    mut gizmos: Gizmos<SpatialGizmoConfigGroup>,
) {
    // Draw direct spatial nodes
    for (spatial, transform) in &direct_query {
        draw_spatial_emitter_gizmo(
            transform.translation(),
            spatial,
            gizmos.config_ext,
            &mut gizmos,
        );
    }

    // Draw effect-based spatial nodes
    for (spatial, effect_of) in &effect_query {
        if let Ok(transform) = effect_parents.get(effect_of.0) {
            draw_spatial_emitter_gizmo(
                transform.translation(),
                spatial,
                gizmos.config_ext,
                &mut gizmos,
            );
        }
    }
}
