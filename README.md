# bevy_space_cam

A small Bevy 0.18 space camera controller crate.

Mouse displacement is accumulated from a short-lived local orientation anchor and mapped to one quaternion, while Q/E roll is tracked separately. Returning the mouse to the start of a gesture returns the camera to the same orientation instead of accumulating roll.

The input chart is re-anchored when mouse input stops or exceeds `SpaceCam::look_reanchor_angle`, without changing the visible orientation. Lower values feel closer to incremental local rotation; higher values allow larger closed mouse paths to cancel exactly. The default is 90 degrees.

It does not manage cursor grabbing or visibility; keep that policy in your app or example code.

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
