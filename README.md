# bevy_space_cam

## Bevy compatibility

| bevy_space_cam | Bevy |
|---|---|
| Workspace source | 0.20.x |

A small Bevy 0.20 space camera controller crate.

Mouse displacement is accumulated from a short-lived local orientation anchor and mapped to one quaternion, while Q/E roll is tracked separately. Returning the mouse to the start of a gesture returns the camera to the same orientation instead of accumulating roll.

The input chart is re-anchored after `SpaceCam::look_reanchor_delay` seconds without mouse input or when it exceeds `SpaceCam::look_reanchor_angle`, without changing the visible orientation. The idle delay bridges empty `MouseMotion` frames so one physical gesture is not accidentally split by differing mouse and render rates.

Lower angle values feel closer to incremental local rotation; higher values allow larger closed mouse paths to cancel exactly. The defaults are 90 degrees and 0.15 seconds.

It does not manage cursor grabbing or visibility; keep that policy in your app or example code.

The library enables Bevy's `std`, `keyboard`, and `mouse` features. Applications choose their own
rendering/window features; the standalone example enables Bevy's defaults.

## Design Summary

This controller went through two simpler rotation models first.

The fixed reference-up model rebuilt the camera from a preferred up direction, which prevented mouse circles from accumulating roll. The problem is that the reference-up projection becomes undefined when looking near that up direction, so the camera can spin around the pole or feel like it is correcting against the user.

The physics-style/local integration model applied mouse pitch/yaw and roll directly to the quaternion. That is smooth through every pole, but closed mouse paths naturally leave geometric roll because 3D rotations do not commute.

The current model treats mouse movement as a gesture. It records the camera orientation at the start of the gesture, accumulates mouse displacement in that local chart, and maps the total displacement to one quaternion. If the mouse returns to the start of the gesture, the camera returns to the same orientation; if the gesture gets large or remains idle beyond a short grace period, the chart is re-anchored without changing the visible transform. Q/E roll is applied separately, so intentional roll is preserved.

## Controls

- `W` / `S`: move forward / backward
- `A` / `D`: strafe left / right
- `Space` / `Left Shift`: move up / down
- `Q` / `E`: roll counter-clockwise / clockwise
- Mouse motion: look around
- Mouse wheel: speed up / down

## Usage

```rust
use bevy::prelude::*;
use bevy_space_cam::{SpaceCam, SpaceCamPlugin};

fn main() {
    App::new()
        .add_plugins(DefaultPlugins)
        .add_plugins(SpaceCamPlugin)
        .add_systems(Startup, setup)
        .run();
}

fn setup(mut commands: Commands) {
    let transform = Transform::from_xyz(0.0, 2.0, 10.0)
        .with_rotation(Quat::from_euler(EulerRot::YXZ, 0.0, -0.25, 0.0));

    commands.spawn((
        Camera3d::default(),
        transform,
        SpaceCam::default(),
    ));
}
```

Run the example:

```sh
cargo run -p bevy_space_cam --example basic
```
