# bevy_space_cam

A small Bevy 0.18 space camera controller crate.

The controller stores a forward direction, stable base-up hint, explicit roll, and speed as component state, then rebuilds a normalized camera quaternion each frame. Mouse input changes only the forward direction, Q/E changes only roll, and mouse wheel input changes only speed.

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
    let transform = Transform::from_xyz(0.0, 2.0, 10.0);
    let controller = SpaceCam::from_rotation(transform.rotation, 0.0);

    commands.spawn((
        Camera3d::default(),
        transform,
        controller,
    ));
}
```

For planet-relative cameras, update `SpaceCam::reference_up` to the radial up direction before the controller system runs.

Run the example:

```sh
cargo run -p bevy_space_cam --example basic
```
