# CanyonRun

A local, single-screen combat racer in Rust. Run from this checkout with a
desktop OpenGL 3.3 driver and a current stable Rust toolchain. On Linux install
the usual winit, libudev and ALSA development libraries.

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

Thrust is automatic. Level flight settles at 1,000 km/h. Afterburner
reaches Mach 2 (2,470 km/h), with a fixed reference of 343 m/s for Mach 1.
Courses span 10.8–14.4 km along the race axis.

Tap to bank and release before reaching your desired
heading. Level wings hold that heading, so steer back to straighten out.
There is no course steering for humans. Release boost to recharge.
Use W/S or left stick up/down to climb or dive. The small winged circle
marks your direction of travel. Race position and speed sit above the
action, with boost and ammunition below. Hull appears after damage and
chaff shows its cooldown while recharging. Watch for PULL UP near the
river and CANYON RIM near the ceiling.

Climb authority tapers off near the rim. The flight envelope
leaves 5 m for banked wings and follows falling terrain. You can clear
the 32 m pillars by climbing or bank around them. The river is a crash hazard.
Recover places you slightly back above the course with a speed penalty.

The lower left gauge turns amber while burning. Each cartridge at lower
right holds ten rounds. Amber means partly used. Each finned symbol is one
missile. The cannon fires 1,000 m/s rounds at 3,000 rpm with narrow aim
assistance. A full 80 rounds lasts 1.6 seconds. Each gun hit costs ten hull.
Nonlethal shots leave speed, steering and boost unchanged.

An amber square marks the nearest unobstructed missile target in the wider
cone within 210 m. A powered missile travels at Mach 2.5 (3,087 km/h).
Without a lock the missile flies straight. Guided missiles
steer towards a predicted intercept. After four seconds the motor cuts out
and missiles coast for up to two more seconds under gravity and drag.
Chaff defeats a lock for 1.2 seconds on a five-second
cooldown. One missile or ten cannon hits deplete full hull. A wall, pillar
or river strike destroys even a full-hull jet. A wingtip counts. Aircraft
can still knock one another off course.

On destruction, you lose control and spin down until you hit the river
or terrain. Progress freezes at the point of destruction. One second
after impact you return above the course there, at cruise speed with full
hull and remaining ammunition and boost. Manual recovery is disabled
throughout the spin and countdown.

Fly through the green cross for
repairs or the amber cartridges to refill both weapons. First across the
chequered banner wins. Solo ends when the human finishes, local multiplayer
when all humans finish.

## Development

1. The 120 Hz simulation in src/sim.rs integrates velocity under banked lift,
   thrust, quadratic drag, gravity and active vertical trim. It is an arcade
   model. The corridor uses a longitudinal finish coordinate and analytic
   walls with seven swept airframe probes. Bank and boulder heights come
   from the same triangles used for drawing. The main walls and pillars
   retain simplified collision shapes. Surface relief, foliage, ice floes
   and signs have no separate collision. Terrain and props are procedural.
2. One winit window and glutin context serve all cameras. src/render.rs bins
   up to 32 nearby lights per view into an 8 x 5 x 12 logarithmic grid for
   the glow forward shader with GGX highlights. Cameras share static
   terrain buffers. Dynamic geometry is streamed per view. A depth map
   handles sun shadows. A lower-resolution mirrored pass provides water
   reflections on the three water courses. Generated sandstone and aircraft skin maps
   in assets/ supply surface detail. First-pass limitations include simple
   AI, audio limited to guns and explosions and no controller remapping. Menus use keyboard or gamepad.
3. Each model in art/ has its own editable Blender master. Keep geometry in
   mesh objects with material slots, X right, Y forward and Z up. Save the
   .blend, then regenerate the corresponding asset, for example
   `blender -b art/arrow.blend --python-exit-code 1 -P art/export.py`.
   Commit the master, mesh and any exported texture maps together. The
   exporter writes triangle lists with 11 little-endian floats per vertex.
   The default layout is position, normal, RGB, metallic and glow. Exhaust and
   wingtip offsets in src/scene.rs should follow edits to the geometry.
4. Run `cargo test`, `cargo fmt --check` and
   `cargo clippy --all-targets -- -D warnings`. With a graphical display,
   `cargo run -- --capture` saves deterministic screen checks to captures/.
   `cargo run -- --smoke` drives four-player menu input and renders 120
   timed race frames in a hidden window after five warm-up frames, without
   presenting. The results screenshot uses example finish times.
5. The UI uses DejaVu Sans Bold. See assets/font-license.txt.

## Arrow workshop

1. Edit `art/arrow.blend`. Its hidden LAYOUT collection contains the volume
   study and proposed access points. Toggle the Outliner eye to see them.
   Boolean tools and layout shapes are hidden from export with `hide_render`.
   Keep render and viewport modifier settings in sync for the game export.
2. In Blender, rotate **Hinged retaining hoop** on local X to lift the glazing,
   and **Rudder L/R** on local Z to turn a rudder. The doors, louvres, inlet
   lips, exhaust leaves and covers are separate parts. Save in the flight
   pose. Only the elevons move under flight controls. Their local X axes
   pass through the hinge pins. Both respond to pitch and oppose one
   another for bank. This is a visual response to the existing controls.
3. In the Blender scene selector, start with **Arrow • Master**. Make design
   changes there first, then carry them into **Arrow • LOD 0** and
   **Arrow • LOD 1**. Each game scene has its own editable topology.
   The fixed wing and body share a continuous skin. Flush cover profiles
   and fastener placements are baked into base, normal and ORM maps.
   Preserve the elevon origins, control tags and custom normals. Keep
   Game diagonals last in the modifier stack to inspect the underlying
   loops in Edit Mode and the game triangles in Object Mode.
   The mounting empties are shared. Update both game meshes and rebake
   affected images in Blender before exporting.

   Run `blender -b art/arrow.blend --python-exit-code 1 -P art/check_arrow.py`
   to check tip coverage, collapsed game triangles and both elevons
   against fixed meshes in each scene at one-degree intervals. This checks
   the fitted forks and pins. It does not attach optional missile stores.

   The exporter finds scenes by their integer `game_lod` property (0 or 1)
   regardless of which scene is open. It writes their render-visible meshes
   as `arrow.mesh` and `arrow_far.mesh`. It copies the packed 2048 × 1024
   `Arrow game base`, `Arrow game orm`, `Arrow game normal` and shared
   1024 × 1024 `Arrow detail` PNGs verbatim. The master retains its 4K maps.
   The detail atlas stores mirrored lettering in R/G and seam slopes in B/A.
   If rewrapping, update the material and world.frag coordinates together.

   LOD 1 is used for shadows, reflections and opponents below 120 pixels
   estimated span. Return to LOD 0 above 150 pixels. Wrecks use LOD 0
   to preserve their panel indices.
   Base colour uses sRGB. Occlusion, roughness and metalness occupy R, G
   and B in the linear ORM map. The tangent normal map is linear. The
   fragment shader derives its frame from position and UV derivatives.
   Canopy transparency uses a separate blended pass. Reflections use an
   approximation of the sky and ground.
4. Textured vertices reuse the last five floats for UV, emission, surface
   tag and auxiliary data. Tag 4 identifies opaque skin and 5 glazing.
   Negative emission marks steady position lights. For tags 4.1 and 4.2
   (left and right elevons), the emission and auxiliary slots instead hold
   the Blender Z and Y coordinates of the hinge. Changing the origin moves
   the pivot after export. The draw path indexes the intact mesh once and
   reuses the same vertices for the individual breakaway regions.

## Volt, Comet and Swift workshop

1. Toggle the LAYOUT collection in each master to see the space reserved
   for systems and access. These volumes stay hidden during export.
   Work on the high resolution master first, then carry changes to both
   editable LOD scenes. The exporter copies evaluated geometry from
   `game_lod` 0 and 1 into `<ship>.mesh` and `<ship>_far.mesh`. It performs
   no mesh reduction. The same 120/150 pixel thresholds apply to all jets,
   using the full span of each close mesh. Your own aircraft stays at LOD 0
   in the main view.
2. Rotate each surface around its local X axis, except for Comet's
   rudders, which use local Z. Save at neutral. Export writes each pivot and unit axis in
   game coordinates to the corresponding `.hinges` file. Commit it with
   the mesh. Each pair is stored left then right, in the order elevons,
   rudders, then root flaps where fitted. The vertex shader uses auxiliary
   values 11 through 16 to select these rotations. Rudders use differential
   input and Volt's root flaps follow pitch. These are visual responses.
   Match each moving object's origin and axis to its master and set
   `hinge_name` to the original control name (e.g. `Elevon L`). Both LODs
   share the packed PNGs named for the aircraft followed by ` game base`,
   ` game orm` or ` game normal`, e.g. `Swift game base`.
3. Keep the empties named `Gun exit`, `Inner R`, `Inner L`, `Outer R`,
   `Outer L`, `Exhaust R` and `Tip R` on the airframe. The exporter writes
   their positions to `.mounts.rs` using game axes. The last two points
   are mirrored to place the opposite exhaust and wingtip trail.
4. The clearance check reads the solid triangles from `assets/missile.mesh`
   and checks all four stores against each other, the skin and the moving
   surfaces. It also casts a ray forward from the muzzle.
   Run the following from the repository root to check for intersections
   at one-degree increments on all three scenes, including pairs of
   independently moving parts. This also checks pivots against the master
   and rejects zero-area game triangles.

   ```sh
   for ship in volt comet swift; do
       blender -b "art/$ship.blend" --python-exit-code 1 -P art/check_controls.py || exit 1
   done
   ```

| Aircraft | Elevons | Rudders | Root flaps |
| --- | --- | --- | --- |
| Volt | ±24° | ±23° | ±28° |
| Comet | ±24° | ±22° | — |
| Swift | ±30° | ±30° | — |

The test checks surface intersections at the sampled positions. Review
hinge placement and gaps in the reopened master as well. Detached parts
can pass an intersection test.

## Landscape checks

Course indices run from 0 to 3 in menu order (Redrock, Glacier, Canopy,
Caldera). Run these checks from the checkout on a graphical display.

1. `CANYON_VIEWS=1 cargo run --locked -- --capture` writes five repeatable
   chase views per course to `captures/view*.png`. The samples cover an
   open stretch, an elevated approach, a bend, a low pass and a close wall.
2. `CANYON_COURSE=2 cargo run --release --locked -- --blast-test` runs the
   four-player crash benchmark on Canopy. Change the index to compare
   courses. The reported time is an average over 120 frames with audio
   and presentation disabled. It excludes five warm-up frames.
3. The following records a silent 7.5-second Redrock flight. Set
   `CANYON_SPLIT=1` alongside the course to record all four players with
   the HUD. The default is the trailing player's camera. The
   recorder writes bottom-up RGBA to standard output at 1280×720.
   It advances the game by two 120 Hz ticks per frame, independently
   of the time taken to encode the video.

```sh
cargo build --release --locked
CANYON_COURSE=0 target/release/canyonrun --flyby | \
  ffmpeg -f rawvideo -pixel_format rgba -video_size 1280x720 -framerate 60 \
  -i - -vf vflip -c:v libx264 -pix_fmt yuv420p -crf 17 redrock.mp4
```

The terrain cache groups eight 12 m stations into each 96 m strip.
Absolute station indices keep the procedural geometry aligned for
separated players. Distant strips omit foliage and small rocks and
preserve the silhouette of large bridges. Redrock and Canopy use the
sandstone texture as a height proxy for 12-step parallax occlusion up
close. This fades out between 36 and 119 m. The final camera pass uses
current-frame colour and depth for contact shading and edge
smoothing. Each viewport has its own sampling bounds. The HUD is drawn
after the camera pass.

## Firing and audio

Shots use integer ticks on a 48 kHz clock, with 400 ticks per physics step
and 960 between rounds. Sweep the travelled segment against moving ships
and sample the procedural canyon at intervals of at most 1.5 m, refining
the first terrain crossing. Tracers cover the distance since the last draw
through the last impact, with opacity reduced for longer stretches.

CPAL plays the Sound-generated cannon.wav, burst.wav and wreck.wav in art/audio/ (48 kHz stereo PCM16).
The matching .dat files are the source latents. A 35 ms scheduling buffer absorbs
render jitter. Late voices start partway into the sample. The game continues
silently if no supported output opens. Capture and smoke modes are silent.

## Missile art

Edit `art/missile.blend` and export with
`blender -b art/missile.blend --python-exit-code 1 -P art/export.py`.
Pack the updated **Missile paint** image before saving. The exporter copies
its packed PNG to `assets/missile.png`. The red stripe and fin tips are the
team-colour mask. Player slots 1 through 4 use orange-red, cyan, lime and
magenta, independent of ship choice. The missile vertex stream uses the
three colour fields for UV and the material's flare flag. The engine draws
the flagged geometry additively while the motor burns.

The export has 800 solid triangles and 120 flare triangles. Two soft glow quads add four triangles. The wake adds
up to 30 camera-facing quads, for 984 triangles total per burning missile.
Use `--capture` to check all four liveries in `captures/missiles.png`.

## Explosions

Missile impacts, missile expiry and terrain crashes create short-lived burst
records shared across cameras. Hull depletion replaces the impact with a
larger burst and fire at the engine or torn tail until the wreck hits terrain.

At 120 Hz, src/wreck.rs sweeps seven airframe probes. The first wall
contact applies normal and friction impulses at the contact point.
On a direct missile hit, an expanding pressure pulse crosses those probes
in the victim’s frame. Each impulse changes linear and angular momentum.
Surviving wings contribute lift and drag. Wrecks use accelerated fall
(100 m/s²) to keep the race penalty short.

The first hit sheds sections of the original mesh. Each section starts
with the velocity of its pivot, including rotation about the aircraft
centre. At final impact the renderer scatters the remaining sections
around a second, heavier explosion. A direct river hit goes straight to
breakup. Fire, smoke, sparks and debris have no collision or damage effects.

Following the Nightshift example, src/effects.rs draws depth-tested slices
through a 3D noise field. The burst shader combines light emission with
premultiplied smoke, using fewer slices at distance and near the camera.
A short-lived clustered light illuminates the nearby terrain. Smoke from
your own engine is thinner in your viewport.

Run `cargo run --release --locked -- --blast-test` for the four-player smoke
benchmark with four simultaneous aircraft bursts on the first timed frame.
The timed run excludes buffer swaps and audio. The `--capture` option also
saves two-player impact and hull depletion frames.
