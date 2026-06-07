use bevy::prelude::*;
use bevy_space_cam::{SpaceCam, SpaceCamPlugin};

fn main() {
    App::new()
        .add_plugins(DefaultPlugins)
        .add_plugins(SpaceCamPlugin)
        .add_systems(Startup, setup)
        .run();
}

fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let camera_controller = SpaceCam::from_yaw_pitch_roll(0.0, -0.25, 0.0);
    let camera_rotation = camera_controller.rotation();

    let grid_mesh = meshes.add(Cuboid::default());
    let cube_mesh = meshes.add(Cuboid::from_length(2.0));
    let grid_material = materials.add(Color::srgb(0.18, 0.19, 0.20));
    let accent_material = materials.add(Color::srgb(0.78, 0.66, 0.28));
    let cube_materials = [
        materials.add(Color::srgb(0.20, 0.55, 0.86)),
        materials.add(Color::srgb(0.86, 0.31, 0.24)),
        materials.add(Color::srgb(0.34, 0.70, 0.42)),
    ];

    commands.spawn((
        Camera3d::default(),
        Transform::from_xyz(0.0, 8.0, 24.0).with_rotation(camera_rotation),
        camera_controller,
    ));

    commands.spawn((
        DirectionalLight {
            illuminance: 8000.0,
            shadows_enabled: true,
            ..default()
        },
        Transform::from_xyz(-12.0, 18.0, 10.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));

    for x in -8..=8 {
        for z in -8..=8 {
            let is_axis = x == 0 || z == 0;
            commands.spawn((
                Mesh3d(grid_mesh.clone()),
                MeshMaterial3d(if is_axis {
                    accent_material.clone()
                } else {
                    grid_material.clone()
                }),
                Transform::from_xyz(x as f32 * 4.0, -0.55, z as f32 * 4.0)
                    .with_scale(Vec3::new(3.7, 0.08, 3.7)),
            ));
        }
    }

    let positions = [
        Vec3::new(-10.0, 1.0, -8.0),
        Vec3::new(0.0, 2.0, 0.0),
        Vec3::new(8.0, 1.0, -12.0),
        Vec3::new(12.0, 3.0, 8.0),
        Vec3::new(-14.0, 2.0, 10.0),
    ];

    for (index, position) in positions.into_iter().enumerate() {
        commands.spawn((
            Mesh3d(cube_mesh.clone()),
            MeshMaterial3d(cube_materials[index % cube_materials.len()].clone()),
            Transform::from_translation(position),
        ));
    }
}
