//! Six-degree-of-freedom space camera controls for Bevy.
//!
//! `SpaceCam` stores movement and input tuning. Mouse displacement is mapped
//! from a short-lived local orientation anchor, while `Q` / `E` control roll
//! explicitly.

#![forbid(unsafe_code)]

use bevy::{
    ecs::message::MessageReader,
    input::mouse::{MouseMotion, MouseWheel},
    prelude::*,
};
use std::f32::consts::{PI, TAU};

/// Adds [`space_cam_system`] to Bevy's [`Update`] schedule.
pub struct SpaceCamPlugin;

impl Plugin for SpaceCamPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, space_cam_system);
    }
}

#[derive(Component, Debug, Clone)]
#[require(SpaceCamOrientation)]
pub struct SpaceCam {
    /// Movement speed in world units per second.
    pub speed: f32,
    /// Lower bound for scroll-adjusted [`speed`](Self::speed).
    pub min_speed: f32,
    /// Upper bound for scroll-adjusted [`speed`](Self::speed).
    pub max_speed: f32,

    /// Mouse-look sensitivity in radians per logical pixel.
    pub look_sensitivity: f32,
    /// Maximum accumulated mouse-look angle before the local input chart is re-anchored.
    pub look_reanchor_angle: f32,
    /// Roll speed in radians per second.
    pub roll_speed: f32,
    /// Exponential mouse-wheel speed adjustment.
    pub scroll_sensitivity: f32,
    /// Disables all controls without removing the component.
    pub enabled: bool,
}

impl Default for SpaceCam {
    fn default() -> Self {
        Self {
            speed: 25.0,
            min_speed: 0.01,
            max_speed: 1_000_000.0,

            look_sensitivity: 0.002,
            look_reanchor_angle: 90.0_f32.to_radians(),
            roll_speed: 1.8,
            scroll_sensitivity: 0.15,
            enabled: true,
        }
    }
}

#[derive(Component, Debug, Clone)]
#[doc(hidden)]
pub struct SpaceCamOrientation {
    base_rotation: Quat,
    look_anchor_rotation: Quat,
    look_offset: Vec2,
    roll: f32,
    looking: bool,
    initialized: bool,
}

impl Default for SpaceCamOrientation {
    fn default() -> Self {
        Self {
            base_rotation: Quat::IDENTITY,
            look_anchor_rotation: Quat::IDENTITY,
            look_offset: Vec2::ZERO,
            roll: 0.0,
            looking: false,
            initialized: false,
        }
    }
}

/// Applies mouse look, explicit roll, scroll speed changes, and local movement.
///
/// Controls:
///
/// - `W` / `S`: forward / backward
/// - `A` / `D`: left / right
/// - `Space` / `Left Shift`: up / down
/// - `Q` / `E`: counter-clockwise / clockwise roll
/// - mouse motion: look
/// - mouse wheel: speed
pub fn space_cam_system(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    mut mouse_motion: MessageReader<MouseMotion>,
    mut mouse_wheel: MessageReader<MouseWheel>,
    mut query: Query<(&mut Transform, &mut SpaceCam, &mut SpaceCamOrientation)>,
) {
    let dt = time.delta_secs();

    let mut look_delta = Vec2::ZERO;
    for event in mouse_motion.read() {
        look_delta += event.delta;
    }

    let mut scroll = 0.0;
    for event in mouse_wheel.read() {
        scroll += event.y;
    }

    for (mut transform, mut controller, mut orientation) in &mut query {
        if !controller.enabled {
            continue;
        }

        let mut roll_input = 0.0;
        if keys.pressed(KeyCode::KeyQ) {
            roll_input += 1.0;
        }
        if keys.pressed(KeyCode::KeyE) {
            roll_input -= 1.0;
        }

        apply_6dof_rotations(
            &mut transform,
            &mut orientation,
            look_delta,
            roll_input * controller.roll_speed * dt,
            controller.look_sensitivity,
            controller.look_reanchor_angle,
        );

        if scroll != 0.0 {
            controller.speed *= (scroll * controller.scroll_sensitivity).exp();
            controller.speed = controller
                .speed
                .clamp(controller.min_speed, controller.max_speed);
        }

        let forward = transform.rotation * Vec3::NEG_Z;
        let right = transform.rotation * Vec3::X;
        let up = transform.rotation * Vec3::Y;

        let mut movement = Vec3::ZERO;

        if keys.pressed(KeyCode::KeyW) {
            movement += forward;
        }
        if keys.pressed(KeyCode::KeyS) {
            movement -= forward;
        }
        if keys.pressed(KeyCode::KeyD) {
            movement += right;
        }
        if keys.pressed(KeyCode::KeyA) {
            movement -= right;
        }
        if keys.pressed(KeyCode::Space) {
            movement += up;
        }
        if keys.pressed(KeyCode::ShiftLeft) {
            movement -= up;
        }

        if movement != Vec3::ZERO {
            transform.translation += movement.normalize() * controller.speed * dt;
        }
    }
}

fn apply_6dof_rotations(
    transform: &mut Transform,
    orientation: &mut SpaceCamOrientation,
    look_delta: Vec2,
    roll_delta: f32,
    look_sensitivity: f32,
    look_reanchor_angle: f32,
) {
    if !orientation.initialized {
        initialize_orientation(orientation, transform.rotation);
    }

    let yaw = -look_delta.x * look_sensitivity;
    let pitch = -look_delta.y * look_sensitivity;

    if yaw != 0.0 || pitch != 0.0 {
        if !orientation.looking {
            orientation.look_anchor_rotation = transform.rotation;
            orientation.look_offset = Vec2::ZERO;
            orientation.looking = true;
        }

        orientation.look_offset += Vec2::new(pitch, yaw);
        let look_rotation = quat_from_scaled_axis(orientation.look_offset.extend(0.0));
        let looked_rotation = (orientation.look_anchor_rotation * look_rotation).normalize();
        orientation.base_rotation =
            (looked_rotation * Quat::from_rotation_z(-orientation.roll)).normalize();
        transform.rotation = looked_rotation;

        let reanchor_angle = look_reanchor_angle.max(0.0);
        if reanchor_angle > 0.0 && orientation.look_offset.length() >= reanchor_angle {
            orientation.look_anchor_rotation = looked_rotation;
            orientation.look_offset = Vec2::ZERO;
        }
    } else {
        orientation.looking = false;
        orientation.look_offset = Vec2::ZERO;
    }

    if roll_delta != 0.0 {
        orientation.roll = wrap_angle(orientation.roll + roll_delta);
        transform.rotation =
            (orientation.base_rotation * Quat::from_rotation_z(orientation.roll)).normalize();
        orientation.looking = false;
        orientation.look_offset = Vec2::ZERO;
    }
}

fn initialize_orientation(orientation: &mut SpaceCamOrientation, rotation: Quat) {
    let rotation = rotation.normalize();

    orientation.base_rotation = rotation;
    orientation.look_anchor_rotation = rotation;
    orientation.look_offset = Vec2::ZERO;
    orientation.roll = 0.0;
    orientation.looking = false;
    orientation.initialized = true;
}

fn quat_from_scaled_axis(scaled_axis: Vec3) -> Quat {
    let angle = scaled_axis.length();

    if angle <= f32::EPSILON {
        Quat::IDENTITY
    } else {
        Quat::from_axis_angle(scaled_axis / angle, angle)
    }
}

fn wrap_angle(angle: f32) -> f32 {
    (angle + PI).rem_euclid(TAU) - PI
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::{FRAC_PI_2, TAU};

    const EPSILON: f32 = 0.0001;
    const TEST_REANCHOR_ANGLE: f32 = PI;

    #[test]
    fn first_yaw_uses_the_current_rolled_local_up_axis() {
        let mut transform = Transform::from_rotation(Quat::from_rotation_z(FRAC_PI_2));
        let mut orientation = SpaceCamOrientation::default();
        let start_forward = transform.rotation * Vec3::NEG_Z;
        let local_up = transform.rotation * Vec3::Y;
        let yaw = 0.35;

        apply_6dof_rotations(
            &mut transform,
            &mut orientation,
            Vec2::new(-yaw, 0.0),
            0.0,
            1.0,
            TEST_REANCHOR_ANGLE,
        );

        let expected_forward = Quat::from_axis_angle(local_up, yaw) * start_forward;
        let actual_forward = transform.rotation * Vec3::NEG_Z;

        assert!(actual_forward.distance(expected_forward) < EPSILON);
        assert_basis_orthonormal(transform.rotation);
    }

    #[test]
    fn explicit_roll_rotates_around_forward_without_changing_forward() {
        let mut transform =
            Transform::from_rotation(Quat::from_euler(EulerRot::YXZ, 0.7, -0.6, 0.3));
        let mut orientation = SpaceCamOrientation::default();
        let start_forward = transform.rotation * Vec3::NEG_Z;
        let start_up = transform.rotation * Vec3::Y;

        apply_6dof_rotations(
            &mut transform,
            &mut orientation,
            Vec2::ZERO,
            1.25,
            1.0,
            TEST_REANCHOR_ANGLE,
        );

        let end_forward = transform.rotation * Vec3::NEG_Z;
        let end_up = transform.rotation * Vec3::Y;

        assert!(end_forward.distance(start_forward) < EPSILON);
        assert!(end_up.distance(start_up) > 0.1);
        assert!((orientation.roll - 1.25).abs() < EPSILON);
        assert_basis_orthonormal(transform.rotation);
    }

    #[test]
    fn closed_mouse_circle_returns_to_the_input_anchor() {
        let mut transform = Transform::IDENTITY;
        let mut orientation = SpaceCamOrientation::default();
        let reanchor_angle = SpaceCam::default().look_reanchor_angle;

        for _ in 0..20 {
            apply_mouse_circle(&mut transform, &mut orientation, 0.4, 180, reanchor_angle);
            assert_same_basis(Quat::IDENTITY, transform.rotation);
        }

        assert!(orientation.roll.abs() < EPSILON);
        assert_basis_orthonormal(transform.rotation);
    }

    #[test]
    fn closed_mouse_circle_preserves_explicit_roll() {
        let mut transform = Transform::IDENTITY;
        let mut orientation = SpaceCamOrientation::default();
        let explicit_roll = 0.8;

        apply_6dof_rotations(
            &mut transform,
            &mut orientation,
            Vec2::ZERO,
            explicit_roll,
            1.0,
            TEST_REANCHOR_ANGLE,
        );

        let rolled_start = transform.rotation;

        for _ in 0..10 {
            apply_mouse_circle(
                &mut transform,
                &mut orientation,
                0.2,
                180,
                TEST_REANCHOR_ANGLE,
            );
        }

        assert_same_basis(rolled_start, transform.rotation);
        assert!((orientation.roll - explicit_roll).abs() < EPSILON);
        assert_basis_orthonormal(transform.rotation);
    }

    #[test]
    fn looking_through_a_pole_stays_smooth_and_does_not_move_when_idle() {
        let mut transform = Transform::IDENTITY;
        let mut orientation = SpaceCamOrientation::default();
        let pitch_step = 1.0_f32.to_radians();

        for _ in 0..120 {
            let previous_up = transform.rotation * Vec3::Y;

            apply_6dof_rotations(
                &mut transform,
                &mut orientation,
                Vec2::new(0.0, -pitch_step),
                0.0,
                1.0,
                30.0_f32.to_radians(),
            );

            let current_up = transform.rotation * Vec3::Y;
            assert!(previous_up.angle_between(current_up) < 0.15);
            assert_basis_orthonormal(transform.rotation);
        }

        let stopped_rotation = transform.rotation;

        for _ in 0..240 {
            apply_6dof_rotations(
                &mut transform,
                &mut orientation,
                Vec2::ZERO,
                0.0,
                1.0,
                TEST_REANCHOR_ANGLE,
            );
        }

        assert_same_basis(stopped_rotation, transform.rotation);
    }

    #[test]
    fn input_chart_reanchoring_does_not_jump() {
        let mut transform = Transform::IDENTITY;
        let mut orientation = SpaceCamOrientation::default();
        let pitch_step = 1.0_f32.to_radians();
        let reanchor_angle = 10.0_f32.to_radians();

        for _ in 0..360 {
            let previous_rotation = transform.rotation;

            apply_6dof_rotations(
                &mut transform,
                &mut orientation,
                Vec2::new(0.0, -pitch_step),
                0.0,
                1.0,
                reanchor_angle,
            );

            assert!(basis_max_distance(previous_rotation, transform.rotation) < 0.03);
            assert_basis_orthonormal(transform.rotation);
        }
    }

    fn apply_mouse_circle(
        transform: &mut Transform,
        orientation: &mut SpaceCamOrientation,
        radius: f32,
        steps: usize,
        reanchor_angle: f32,
    ) {
        let mut previous = Vec2::new(radius, 0.0);

        for step in 1..=steps {
            let angle = TAU * step as f32 / steps as f32;
            let current = Vec2::new(angle.cos(), angle.sin()) * radius;
            let delta = current - previous;

            apply_6dof_rotations(transform, orientation, delta, 0.0, 1.0, reanchor_angle);
            previous = current;
        }
    }

    fn assert_basis_orthonormal(rotation: Quat) {
        let right = rotation * Vec3::X;
        let up = rotation * Vec3::Y;
        let forward = rotation * Vec3::NEG_Z;

        assert!((right.length() - 1.0).abs() < EPSILON);
        assert!((up.length() - 1.0).abs() < EPSILON);
        assert!((forward.length() - 1.0).abs() < EPSILON);
        assert!(right.dot(up).abs() < EPSILON);
        assert!(right.dot(forward).abs() < EPSILON);
        assert!(up.dot(forward).abs() < EPSILON);
    }

    fn assert_same_basis(a: Quat, b: Quat) {
        assert!(((a * Vec3::X).distance(b * Vec3::X)) < EPSILON);
        assert!(((a * Vec3::Y).distance(b * Vec3::Y)) < EPSILON);
        assert!(((a * Vec3::NEG_Z).distance(b * Vec3::NEG_Z)) < EPSILON);
    }

    fn basis_max_distance(a: Quat, b: Quat) -> f32 {
        (a * Vec3::X)
            .distance(b * Vec3::X)
            .max((a * Vec3::Y).distance(b * Vec3::Y))
            .max((a * Vec3::NEG_Z).distance(b * Vec3::NEG_Z))
    }
}
