# CanyonRun

A local, single-screen combat racer in Rust. Run from this checkout with a
desktop OpenGL 3.3 driver and a current stable Rust toolchain. On Linux install
the usual winit development libraries and libudev development files for gilrs.

```sh
cargo run --locked
```

Choose solo against three CPU pilots or 2–4 local players. Use arrows or a
D-pad to choose a mode and course, then Enter or the south button to select.
Each pilot picks a fighter independently with their left/right controls.
Press the gun button to ready or unlock (P1 can also use Enter).
The countdown starts when everyone is ready. Esc / Start pauses. F11 toggles
fullscreen. Results offer a rematch or return to the main menu.

| Pilot | Bank / climb / dive | Boost | Guns | Missile | Chaff | Recover |
| --- | --- | --- | --- | --- | --- | --- |
| 1 | A D / W S | Left Shift | Space | E | Q | R |
| 2 | Arrows | Right Shift | Right Ctrl | / | . | Backspace |
| 3 | J L / I K | U | O | P | H | Y |
| 4 (keypad) | 4 6 / 8 5 | 7 | 0 | 9 | 1 | 2 |
| Controller | Left stick | RT / RB | A | X | B | Y |

Controllers take slots in first-button order. For a mixed setup ready the
keyboard players in the hangar before pressing a button on a new controller.
Keyboard input stays active for each slot. Keyboard rollover varies by device.
Disconnecting a claimed controller pauses the race.

## Flying

Thrust is automatic. Tap to bank and release before reaching your desired
heading. Level wings hold that heading, so steer back to straighten out.
There is no course steering for humans. Release boost to recharge.
Use W/S or left stick up/down to climb or dive. The left tape shows speed
in m/s. The right tape shows altitude above the river in metres, with the
local canyon ceiling below it (RIM). The winged circle marks the direction
of travel. The ladder rolls with bank and marks five-degree intervals,
with dashed lines for descent. Heading 000 points down the race axis.
FIN shows metres remaining along that axis. FUEL is the boost reserve
and changes to AB while burning.

Climb authority tapers off near the rim. The flight envelope
leaves 5 m for banked wings and follows falling terrain. You can clear
the 32 m pillars by climbing or bank around them. The river is a crash hazard.
Recover places you slightly back above the course with a speed penalty.

Aim at a rival ahead and fire. Guns have narrow aim assistance and missiles
track in a wider cone. Chaff defeats a lock for 1.2 seconds on a five-second
cooldown. Hits and collisions drain hull and slow the ship. Depleting hull
causes a longer slowdown and a hull reset. Fly through the green cross for
repairs or the amber cartridges to refill both weapons. First across the
chequered banner wins. Solo ends when the human finishes, local multiplayer
when all humans finish.

## Development

1. The 120 Hz simulation in src/sim.rs integrates velocity under banked lift,
   thrust, quadratic drag, gravity and active vertical trim. It is an arcade
   model. The corridor uses a longitudinal finish coordinate and analytic
   walls with wing probes. Decorative rock relief and signs have no separate
   collision. Terrain and props along the course are procedurally placed.
2. One winit window and glutin context serve all cameras. src/render.rs bins
   up to 32 nearby lights per view into an 8 x 5 x 12 logarithmic grid for
   the glow forward shader with GGX highlights. Geometry is streamed per
   view. A depth map handles sun shadows. A lower-resolution mirrored pass
   provides water reflections. Generated sandstone and aircraft skin maps
   in assets/ supply surface detail. First-pass limitations include simple
   AI, no audio and no controller remapping. Menus use keyboard or gamepad.
3. Each model in art/ has its own editable Blender master. Keep geometry in
   mesh objects with material slots, X right, Y forward and Z up. Save the
   .blend, then regenerate the corresponding asset, for example
   `blender -b art/arrow.blend --python-exit-code 1 -P art/export.py`.
   Commit both files. The exporter writes triangle lists with 11 little-endian
   floats per vertex (position, normal, RGB, metallic, glow). Exhaust and
   wingtip offsets in src/scene.rs should follow edits to the geometry.
4. Run `cargo test`, `cargo fmt --check` and
   `cargo clippy --all-targets -- -D warnings`. With a graphical display,
   `cargo run -- --capture` saves deterministic screen checks to captures/.
   `cargo run -- --smoke` drives four-player menu input and renders 120
   timed race frames in a hidden window after five warm-up frames, without
   presenting. The results screenshot uses example finish times.
5. The UI uses DejaVu Sans Bold. See assets/font-license.txt.
