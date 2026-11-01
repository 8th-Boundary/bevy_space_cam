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

/// Adds [`space_cam_system`] to Bevy's [`Update`] schedule.
pub struct SpaceCamPlugin;

impl Plugin for SpaceCamPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, space_cam_system);
    }
}

#[derive(Component, Debug, Clone)]
#[require(SpaceCamLookState)]
pub struct SpaceCam {
    /// Movement speed in world units per second.
    pub speed: f32,
    /// Lower bound for scroll-adjusted [`speed`](Self::speed).
    pub min_speed: f32,
    /// Upper bound for scroll-adjusted [`speed`](Self::speed).
    pub max_speed: f32,

    /// Mouse-look sensitivity in radians per logical pixel.
    pub look_sensitivity: f32,
    /// Maximum accumulated look-input magnitude before the gesture is re-anchored.
    ///
    /// Values less than or equal to zero disable angle-based re-anchoring.
    pub look_reanchor_angle: f32,
    /// Idle time before a mouse-look gesture is ended.
    ///
    /// This should be long enough to bridge empty `MouseMotion` frames.
    pub look_reanchor_delay: f32,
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
            look_reanchor_delay: 0.15,
            roll_speed: 1.8,
            scroll_sensitivity: 0.15,
            enabled: true,
        }
    }
}

/// Internal state for the active mouse-look gesture.
#[derive(Component, Debug, Clone, Default)]
#[doc(hidden)]
pub struct SpaceCamLookState {
    gesture: Option<LookGesture>,
    idle_secs: f32,
}

#[derive(Debug, Clone, Copy)]
struct LookGesture {
    anchor_rotation: Quat,
    offset: Vec2,
}

impl LookGesture {
    fn new(anchor_rotation: Quat) -> Self {
        Self {
            anchor_rotation,
            offset: Vec2::ZERO,
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct LookSettings {
    sensitivity: f32,
    reanchor_angle: f32,
    reanchor_delay: f32,
}

impl From<&SpaceCam> for LookSettings {
    fn from(controller: &SpaceCam) -> Self {
        Self {
            sensitivity: controller.look_sensitivity,
            reanchor_angle: controller.look_reanchor_angle,
            reanchor_delay: controller.look_reanchor_delay,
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
    mut query: Query<(&mut Transform, &mut SpaceCam, &mut SpaceCamLookState)>,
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

    for (mut transform, mut controller, mut look_state) in &mut query {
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

        apply_rotation_input(
            &mut transform,
            &mut look_state,
            look_delta,
            roll_input * controller.roll_speed * dt,
            LookSettings::from(&*controller),
            dt,
        );

        if scroll != 0.0 {
            controller.speed *= (scroll * controller.scroll_sensitivity).exp();
            controller.speed = controller
                .speed
                .clamp(controller.min_speed, controller.max_speed);
        }

        let forward = *transform.forward();
        let right = *transform.right();
        let up = *transform.up();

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

fn apply_rotation_input(
    transform: &mut Transform,
    look_state: &mut SpaceCamLookState,
    look_delta: Vec2,
    roll_delta: f32,
    settings: LookSettings,
    dt: f32,
) {
    let look_input = Vec2::new(-look_delta.y, -look_delta.x) * settings.sensitivity;

    if look_input != Vec2::ZERO {
        // Keep one anchor for the active gesture so reversed mouse motion cancels exactly.
        let gesture = look_state
            .gesture
            .get_or_insert_with(|| LookGesture::new(transform.rotation));
        look_state.idle_secs = 0.0;

        gesture.offset += look_input;
        let look_rotation = Quat::from_scaled_axis(gesture.offset.extend(0.0));
        transform.rotation = (gesture.anchor_rotation * look_rotation).normalize();

        let reanchor_angle = settings.reanchor_angle.max(0.0);
        if reanchor_angle > 0.0 && gesture.offset.length() >= reanchor_angle {
            *gesture = LookGesture::new(transform.rotation);
        }
    } else if look_state.gesture.is_some() {
        look_state.idle_secs += dt.max(0.0);

        if settings.reanchor_delay <= 0.0 || look_state.idle_secs >= settings.reanchor_delay {
            look_state.gesture = None;
            look_state.idle_secs = 0.0;
        }
    } else {
        look_state.gesture = None;
        look_state.idle_secs = 0.0;
    }

    if roll_delta != 0.0 {
        transform.rotate_local_z(roll_delta);
        transform.rotation = transform.rotation.normalize();
        look_state.gesture = None;
        look_state.idle_secs = 0.0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::{FRAC_PI_2, PI, TAU};

    const EPSILON: f32 = 0.0001;
    const TEST_REANCHOR_ANGLE: f32 = PI;
    const TEST_REANCHOR_DELAY: f32 = 0.15;
    const TEST_DT: f32 = 1.0 / 240.0;

    #[test]
    fn first_yaw_uses_the_current_rolled_local_up_axis() {
        let mut transform = Transform::from_rotation(Quat::from_rotation_z(FRAC_PI_2));
        let mut look_state = SpaceCamLookState::default();
        let start_forward = transform.rotation * Vec3::NEG_Z;
        let local_up = transform.rotation * Vec3::Y;
        let yaw = 0.35;

        apply_rotation_input(
            &mut transform,
            &mut look_state,
            Vec2::new(-yaw, 0.0),
            0.0,
            test_settings(TEST_REANCHOR_ANGLE),
            TEST_DT,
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
        let mut look_state = SpaceCamLookState::default();
        let start_forward = transform.rotation * Vec3::NEG_Z;
        let start_up = transform.rotation * Vec3::Y;

        apply_rotation_input(
            &mut transform,
            &mut look_state,
            Vec2::ZERO,
            1.25,
            test_settings(TEST_REANCHOR_ANGLE),
            TEST_DT,
        );

        let end_forward = transform.rotation * Vec3::NEG_Z;
        let end_up = transform.rotation * Vec3::Y;

        assert!(end_forward.distance(start_forward) < EPSILON);
        assert!(end_up.distance(start_up) > 0.1);
        assert!(look_state.gesture.is_none());
        assert_basis_orthonormal(transform.rotation);
    }

    #[test]
    fn closed_mouse_circle_returns_to_the_input_anchor() {
        let mut transform = Transform::IDENTITY;
        let mut look_state = SpaceCamLookState::default();
        let reanchor_angle = SpaceCam::default().look_reanchor_angle;

        for _ in 0..20 {
            apply_mouse_circle(&mut transform, &mut look_state, 0.4, 180, reanchor_angle);
            assert_same_basis(Quat::IDENTITY, transform.rotation);
        }

        assert_basis_orthonormal(transform.rotation);
    }

    #[test]
    fn mouse_event_gaps_do_not_break_a_closed_gesture() {
        let mut transform = Transform::IDENTITY;
        let mut look_state = SpaceCamLookState::default();
        let reanchor_angle = SpaceCam::default().look_reanchor_angle;

        for _ in 0..20 {
            apply_interrupted_mouse_circle(
                &mut transform,
                &mut look_state,
                0.4,
                180,
                reanchor_angle,
                1,
            );
            assert_same_basis(Quat::IDENTITY, transform.rotation);
        }

        assert_basis_orthonormal(transform.rotation);
    }

    #[test]
    fn look_gesture_expires_after_sustained_idle() {
        let mut transform = Transform::IDENTITY;
        let mut look_state = SpaceCamLookState::default();

        apply_rotation_input(
            &mut transform,
            &mut look_state,
            Vec2::new(-0.1, 0.0),
            0.0,
            test_settings(TEST_REANCHOR_ANGLE),
            TEST_DT,
        );

        assert!(look_state.gesture.is_some());

        for _ in 0..=36 {
            apply_rotation_input(
                &mut transform,
                &mut look_state,
                Vec2::ZERO,
                0.0,
                test_settings(TEST_REANCHOR_ANGLE),
                TEST_DT,
            );
        }

        assert!(look_state.gesture.is_none());
    }

    #[test]
    fn closed_mouse_circle_preserves_explicit_roll() {
        let mut transform = Transform::IDENTITY;
        let mut look_state = SpaceCamLookState::default();
        let explicit_roll = 0.8;

        apply_rotation_input(
            &mut transform,
            &mut look_state,
            Vec2::ZERO,
            explicit_roll,
            test_settings(TEST_REANCHOR_ANGLE),
            TEST_DT,
        );

        let rolled_start = transform.rotation;

        for _ in 0..10 {
            apply_mouse_circle(
                &mut transform,
                &mut look_state,
                0.2,
                180,
                TEST_REANCHOR_ANGLE,
            );
        }

        assert_same_basis(rolled_start, transform.rotation);
        assert_basis_orthonormal(transform.rotation);
    }

    #[test]
    fn looking_through_a_pole_stays_smooth_and_does_not_move_when_idle() {
        let mut transform = Transform::IDENTITY;
        let mut look_state = SpaceCamLookState::default();
        let pitch_step = 1.0_f32.to_radians();

        for _ in 0..120 {
            let previous_up = transform.rotation * Vec3::Y;

            apply_rotation_input(
                &mut transform,
                &mut look_state,
                Vec2::new(0.0, -pitch_step),
                0.0,
                test_settings(30.0_f32.to_radians()),
                TEST_DT,
            );

            let current_up = transform.rotation * Vec3::Y;
            assert!(previous_up.angle_between(current_up) < 0.15);
            assert_basis_orthonormal(transform.rotation);
        }

        let stopped_rotation = transform.rotation;

        for _ in 0..240 {
            apply_rotation_input(
                &mut transform,
                &mut look_state,
                Vec2::ZERO,
                0.0,
                test_settings(TEST_REANCHOR_ANGLE),
                TEST_DT,
            );
        }

        assert_same_basis(stopped_rotation, transform.rotation);
    }

    #[test]
    fn input_chart_reanchoring_does_not_jump() {
        let mut transform = Transform::IDENTITY;
        let mut look_state = SpaceCamLookState::default();
        let pitch_step = 1.0_f32.to_radians();
        let reanchor_angle = 10.0_f32.to_radians();

        for _ in 0..360 {
            let previous_rotation = transform.rotation;

            apply_rotation_input(
                &mut transform,
                &mut look_state,
                Vec2::new(0.0, -pitch_step),
                0.0,
                test_settings(reanchor_angle),
                TEST_DT,
            );

            assert!(basis_max_distance(previous_rotation, transform.rotation) < 0.03);
            assert_basis_orthonormal(transform.rotation);
        }
    }

    fn apply_mouse_circle(
        transform: &mut Transform,
        look_state: &mut SpaceCamLookState,
        radius: f32,
        steps: usize,
        reanchor_angle: f32,
    ) {
        let mut previous = Vec2::new(radius, 0.0);

        for step in 1..=steps {
            let angle = TAU * step as f32 / steps as f32;
            let current = Vec2::new(angle.cos(), angle.sin()) * radius;
            let delta = current - previous;

            apply_rotation_input(
                transform,
                look_state,
                delta,
                0.0,
                test_settings(reanchor_angle),
                TEST_DT,
            );
            previous = current;
        }
    }

    fn apply_interrupted_mouse_circle(
        transform: &mut Transform,
        look_state: &mut SpaceCamLookState,
        radius: f32,
        steps: usize,
        reanchor_angle: f32,
        idle_frames_between_samples: usize,
    ) {
        let mut previous = Vec2::new(radius, 0.0);

        for step in 1..=steps {
            let angle = TAU * step as f32 / steps as f32;
            let current = Vec2::new(angle.cos(), angle.sin()) * radius;
            let delta = current - previous;

            apply_rotation_input(
                transform,
                look_state,
                delta,
                0.0,
                test_settings(reanchor_angle),
                TEST_DT,
            );

            for _ in 0..idle_frames_between_samples {
                apply_rotation_input(
                    transform,
                    look_state,
                    Vec2::ZERO,
                    0.0,
                    test_settings(reanchor_angle),
                    TEST_DT,
                );
            }

            previous = current;
        }
    }

    fn test_settings(reanchor_angle: f32) -> LookSettings {
        LookSettings {
            sensitivity: 1.0,
            reanchor_angle,
            reanchor_delay: TEST_REANCHOR_DELAY,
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
