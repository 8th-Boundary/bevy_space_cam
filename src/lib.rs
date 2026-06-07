//! Six-degree-of-freedom space camera controls for Bevy.
//!
//! `SpaceCam` stores a forward direction, stable base-up hint, explicit roll,
//! and speed. Mouse motion changes only the forward direction, `Q`/`E` change
//! only explicit roll, and mouse wheel input changes only speed.

#![forbid(unsafe_code)]

use bevy::{
    ecs::message::MessageReader,
    input::mouse::{MouseMotion, MouseWheel},
    prelude::*,
};
#[cfg(test)]
use std::f32::consts::FRAC_PI_2;
use std::f32::consts::{PI, TAU};

/// Adds [`space_cam_system`] to Bevy's [`Update`] schedule.
pub struct SpaceCamPlugin;

impl Plugin for SpaceCamPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, space_cam_system);
    }
}

#[derive(Component, Debug, Clone)]
pub struct SpaceCam {
    /// Direction the camera looks toward. Zero values are treated as [`Vec3::NEG_Z`].
    pub forward: Vec3,
    /// Stable unrolled up hint used to rebuild the camera frame without pole flips.
    pub base_up: Vec3,
    /// Explicit twist around [`forward`](Self::forward), in radians.
    pub roll: f32,

    /// Movement speed in world units per second.
    pub speed: f32,
    /// Lower bound for scroll-adjusted [`speed`](Self::speed).
    pub min_speed: f32,
    /// Upper bound for scroll-adjusted [`speed`](Self::speed).
    pub max_speed: f32,

    /// Mouse-look sensitivity in radians per logical pixel.
    pub look_sensitivity: f32,
    /// Roll speed in radians per second.
    pub roll_speed: f32,
    /// Exponential mouse-wheel speed adjustment.
    pub scroll_sensitivity: f32,
    /// Preferred no-roll up direction. For planet cameras, set this to radial up.
    pub reference_up: Vec3,
    /// Disables all controls without removing the component.
    pub enabled: bool,
}

impl Default for SpaceCam {
    fn default() -> Self {
        Self {
            forward: Vec3::NEG_Z,
            base_up: Vec3::Y,
            roll: 0.0,

            speed: 25.0,
            min_speed: 0.01,
            max_speed: 1_000_000.0,

            look_sensitivity: 0.002,
            roll_speed: 1.8,
            scroll_sensitivity: 0.15,
            reference_up: Vec3::Y,
            enabled: true,
        }
    }
}

impl SpaceCam {
    /// Creates a controller from yaw, pitch, and roll angles.
    ///
    /// This helper is intended for setup/reset code, not per-frame Euler
    /// extraction. The runtime controller does not store yaw or pitch.
    #[must_use]
    pub fn from_yaw_pitch_roll(yaw: f32, pitch: f32, roll: f32) -> Self {
        let look = Quat::from_rotation_y(yaw) * Quat::from_rotation_x(pitch);

        Self {
            forward: look * Vec3::NEG_Z,
            base_up: look * Vec3::Y,
            roll,
            ..Default::default()
        }
    }

    /// Creates a controller from an existing camera rotation and explicit roll.
    ///
    /// The rotation supplies the initial forward and base-up directions. `roll`
    /// remains explicit so mouse look cannot create hidden roll state.
    #[must_use]
    pub fn from_rotation(rotation: Quat, roll: f32) -> Self {
        let rotation = rotation.normalize();

        Self {
            forward: rotation * Vec3::NEG_Z,
            base_up: rotation * Vec3::Y,
            roll,
            ..Default::default()
        }
    }

    /// Rebuilds the camera rotation from the controller state.
    #[must_use]
    pub fn rotation(&self) -> Quat {
        build_space_cam_rotation(self.forward, self.base_up, self.reference_up, self.roll).0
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
    mut query: Query<(&mut Transform, &mut SpaceCam)>,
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

    for (mut transform, mut controller) in &mut query {
        if !controller.enabled {
            continue;
        }

        apply_mouse_look(&mut controller, look_delta);

        let mut roll_delta = 0.0;
        if keys.pressed(KeyCode::KeyQ) {
            roll_delta -= 1.0;
        }
        if keys.pressed(KeyCode::KeyE) {
            roll_delta += 1.0;
        }

        controller.roll += roll_delta * controller.roll_speed * dt;
        controller.roll = wrap_angle(controller.roll);

        if scroll != 0.0 {
            controller.speed *= (scroll * controller.scroll_sensitivity).exp();
            controller.speed = controller
                .speed
                .clamp(controller.min_speed, controller.max_speed);
        }

        let (rotation, base_up) = build_space_cam_rotation(
            controller.forward,
            controller.base_up,
            controller.reference_up,
            controller.roll,
        );
        controller.base_up = base_up;
        transform.rotation = rotation;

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

fn apply_mouse_look(controller: &mut SpaceCam, look_delta: Vec2) {
    let (current_rotation, current_base_up) = build_space_cam_rotation(
        controller.forward,
        controller.base_up,
        controller.reference_up,
        controller.roll,
    );
    controller.base_up = current_base_up;
    controller.forward = current_rotation * Vec3::NEG_Z;

    if look_delta != Vec2::ZERO {
        let right = current_rotation * Vec3::X;
        let up = current_rotation * Vec3::Y;
        let yaw = Quat::from_axis_angle(up, -look_delta.x * controller.look_sensitivity);
        let pitch = Quat::from_axis_angle(right, -look_delta.y * controller.look_sensitivity);

        let forward = (yaw * pitch * controller.forward).normalize_or_zero();
        controller.forward = if forward == Vec3::ZERO {
            Vec3::NEG_Z
        } else {
            forward
        };
    }

    let (_, base_up) = build_space_cam_rotation(
        controller.forward,
        controller.base_up,
        controller.reference_up,
        controller.roll,
    );
    controller.base_up = base_up;
}

fn build_space_cam_rotation(
    forward: Vec3,
    previous_base_up: Vec3,
    reference_up: Vec3,
    roll: f32,
) -> (Quat, Vec3) {
    let forward = forward.normalize_or_zero();
    let forward = if forward == Vec3::ZERO {
        Vec3::NEG_Z
    } else {
        forward
    };

    let fallback_up = reject(previous_base_up, forward);
    let reference_up = reject(reference_up.normalize_or_zero(), forward);

    let mut base_up = if reference_up.length_squared() > 0.000_001 {
        let mut up = reference_up.normalize();

        if fallback_up.length_squared() > 0.000_001 {
            let fallback = fallback_up.normalize();

            if up.dot(fallback) < 0.0 {
                up = -up;
            }
        }

        up
    } else if fallback_up.length_squared() > 0.000_001 {
        fallback_up.normalize()
    } else {
        fallback_perpendicular(forward)
    };

    let right = forward.cross(base_up).normalize();
    base_up = right.cross(forward).normalize();

    let roll = Quat::from_axis_angle(forward, roll);
    let final_right = roll * right;
    let final_up = roll * base_up;
    let final_back = -forward;

    let rotation = Quat::from_mat3(&Mat3::from_cols(final_right, final_up, final_back)).normalize();

    (rotation, base_up)
}

fn reject(v: Vec3, normal: Vec3) -> Vec3 {
    v - normal * v.dot(normal)
}

fn fallback_perpendicular(forward: Vec3) -> Vec3 {
    let axis = if forward.y.abs() < 0.9 {
        Vec3::Y
    } else {
        Vec3::X
    };

    reject(axis, forward).normalize()
}

fn wrap_angle(angle: f32) -> f32 {
    (angle + PI).rem_euclid(TAU) - PI
}

#[cfg(test)]
mod tests {
    use super::*;

    const EPSILON: f32 = 0.0001;

    #[test]
    fn mouse_motion_does_not_change_explicit_roll() {
        let mut controller = SpaceCam::from_yaw_pitch_roll(0.25, -0.4, 0.8);
        controller.look_sensitivity = 1.0;

        let initial_roll = controller.roll;

        for _ in 0..100 {
            for look_delta in [
                Vec2::new(0.1, 0.0),
                Vec2::new(0.0, 0.1),
                Vec2::new(-0.1, 0.0),
                Vec2::new(0.0, -0.1),
            ] {
                apply_mouse_look(&mut controller, look_delta);
            }
        }

        assert!((controller.roll - initial_roll).abs() < EPSILON);
        assert!((controller.forward.length() - 1.0).abs() < EPSILON);
        assert_basis_orthonormal(controller.rotation());
    }

    #[test]
    fn rolled_horizontal_mouse_can_rotate_full_circle_without_changing_roll() {
        let mut controller = SpaceCam::from_yaw_pitch_roll(0.0, 0.0, -FRAC_PI_2);
        controller.look_sensitivity = 1.0;

        let start = controller.rotation();
        let initial_roll = controller.roll;
        let step = TAU / 720.0;

        for _ in 0..720 {
            apply_mouse_look(&mut controller, Vec2::new(-step, 0.0));
        }

        let end = controller.rotation();

        assert!((controller.roll - initial_roll).abs() < EPSILON);
        assert!(((start * Vec3::NEG_Z).distance(end * Vec3::NEG_Z)) < EPSILON);
        assert!(((start * Vec3::X).distance(end * Vec3::X)) < EPSILON);
        assert!(((start * Vec3::Y).distance(end * Vec3::Y)) < EPSILON);
    }

    #[test]
    fn rolled_basis_stays_orthonormal_near_straight_up_or_down() {
        let mut controller = SpaceCam::from_yaw_pitch_roll(0.0, -1.2, -FRAC_PI_2);
        controller.look_sensitivity = 1.0;

        let step = -0.01;

        for _ in 0..120 {
            apply_mouse_look(&mut controller, Vec2::new(step, 0.0));
            assert_basis_orthonormal(controller.rotation());
        }
    }

    #[test]
    fn unrolled_basis_stays_orthonormal_near_straight_up_or_down() {
        let mut controller = SpaceCam::from_yaw_pitch_roll(0.0, -1.2, 0.0);
        controller.look_sensitivity = 1.0;

        let step = -0.01;

        for _ in 0..120 {
            apply_mouse_look(&mut controller, Vec2::new(step, 0.0));
            assert_basis_orthonormal(controller.rotation());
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
}
