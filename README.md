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
Once everyone is ready the formation dives into the canyon. At green
each pilot takes control at their fighter’s cruise speed. Esc / Start pauses. F11 toggles
fullscreen. Results offer a rematch or return to the main menu.

| Pilot | Bank / climb / dive | Boost | Guns | Missile | Chaff |
| --- | --- | --- | --- | --- | --- |
| 1 | A D / W S | Left Shift | Space | E | Q |
| 2 | Arrows | Right Shift | Right Ctrl | / | . |
| 3 | J L / I K | U | O | P | H |
| 4 (keypad) | 4 6 / 8 5 | 7 | 0 | 9 | 1 |
| Controller | Left stick | RT / RB | A | X | B |

Controllers take slots in first-button order. For a mixed setup ready the
keyboard players in the hangar before pressing a button on a new controller.
Keyboard input stays active for each slot. Keyboard rollover varies by device.
Disconnecting a claimed controller pauses the race.

## Flying

Thrust is automatic. The hangar shows level cruise and afterburner speeds,
full-bank turn rate at cruise and commanded climb speed. Drag and canyon
headroom limit the actual climb. Arrow sets the baseline at 1,000 km/h and
Mach 2 (2,470 km/h). Volt has the highest boost and climb, Comet the fastest
cruise and Swift the quickest turn. Tune FLIGHT in src/sim.rs.
Race progress follows distance along the authored route.

Tap to bank and release before reaching your desired
heading. Level wings hold that heading, so steer back to straighten out.
There is no course steering for humans. Release boost to recharge.
Wingtip vapour builds with the lift and trim force perpendicular to flight.
Width and opacity follow the load at emission and fade along the wake.
Use W/S or left stick up/down to climb or dive. The small winged circle
marks the cannon bore at 100 m. Race position and speed sit above the
action, with boost and ammunition below. Hull appears after damage and
CHAFF shows the number of bursts left. Watch for PULL UP within 8 m of the terrain,
solid scenery or liquid below you and CANYON RIM near the ceiling.

Climb authority tapers off near the level ceiling. The river is a crash hazard.

The lower left gauge turns amber while burning. Each cartridge at lower
right holds ten rounds. Amber means partly used. Each finned symbol is one
missile. The cannon fires 1,000 m/s rounds at 3,000 rpm straight along the
airframe from its muzzle. Lead crossing targets manually. A full 80 rounds lasts 1.6 seconds. Each gun hit costs ten hull.
Nonlethal shots leave speed, steering and boost unchanged.

An amber square marks the nearest unobstructed missile target in the lock
cone within 210 m. A powered missile travels at Mach 2.5 (3,087 km/h).
Without a lock the missile flies straight. Guided missiles
steer towards a predicted intercept. After four seconds the motor cuts out
and missiles coast for up to two more seconds under gravity and drag.
MISSILE appears only while a guided missile is tracking you. Each chaff
burst has a 70% chance of breaking all incoming locks and preventing new
ones for 1.2 seconds. Each pilot starts with four bursts. Press once per burst.
Ammo pickups replenish chaff along with missiles and gun rounds.
AI pilots need 0.2 seconds of continuous lock to fire a missile. They
can deploy chaff within 90 m after a 0.2 second reaction time.
One missile or ten cannon hits deplete full hull. A wall, pillar
or river strike destroys even a full-hull jet. A wingtip counts. Aircraft
can still knock one another off course.

On destruction, you lose control and spin down until you hit the river
or terrain. Progress freezes at the point of destruction. One second
after impact you return above the course there, at cruise speed with full
hull and remaining ammunition and boost.

Fly through the green cross for
repairs or the amber cartridges to refill both weapons. First across the
chequered banner wins. Crossing locks your time. Your aircraft climbs away for
2.5 seconds, then your viewport switches to a HUD-free overhead camera.
It follows the leading unfinished racer and cycles through the remaining
pilots every four seconds or when the subject finishes. Results wait for
all racers (including solo AI) to cross and all human pilots to climb out.

## Development

1. The 120 Hz simulation in src/sim.rs integrates velocity under banked lift,
   thrust, quadratic drag, gravity and active vertical trim. It is an arcade
   model. The simulation sweeps cage nodes against the full base grid and
   solid placed triangles using a bounding volume hierarchy. Fine shader
   relief and cutout foliage do not participate in collision.
2. One winit window and glutin context serve all cameras. src/render.rs bins
   up to 32 nearby lights per view into an 8 x 5 x 12 logarithmic grid for
   the glow forward shader with GGX highlights. Cameras share the terrain texture and index buffers.
   Race hardware uses static indexed meshes and streams one 80-byte
   instance record per placement per view. The material gallery uses one
   instanced draw with a dedicated shader and no world passes. A depth map
   handles sun shadows. A lower-resolution mirrored pass provides water
   reflections where enabled. Each viewport renders in linear HDR (R11G11B10F).
   Four progressively smaller images spread bright highlights before tone mapping.
   The HUD and menus draw after that pass. Terrain materials reference the Albedo, Height,
   NormalGL and ORM files in `assets/textures/`. Each fighter carries
   its own PBR maps in its GLB. First-pass limitations include simple
   AI and no controller remapping. Menus support mouse, keyboard and gamepad.
3. Each model in art/ has its own editable Blender master. Keep geometry in
   mesh objects with material slots, X right, Y forward and Z up. Save the
   .blend, then regenerate the corresponding asset, for example
   `blender -b art/arrow.blend --python-exit-code 1 -P art/export.py`.
   Commit the master and its self-contained binary glTF 2.0 file together.
   Align the exhaust and tip empties in Blender when moving those parts.
4. Run `cargo test`, `cargo fmt --check` and
   `cargo clippy --all-targets -- -D warnings`. With a graphical display,
   `cargo run -- --capture` saves deterministic screen checks to captures/.
   `cargo run -- --smoke` drives four-player menu input and renders 120
   timed race frames in a hidden window after five warm-up frames, without
   presenting. The results screenshot uses example finish times.
5. The UI uses DejaVu Sans Bold. See assets/font-license.txt.

## Shared race assets

Run art/export.py on the edited asset and rebuild embedded assets. After
editing a fighter or its cage, run the exporter on the fighter master.
Each entry in `FLEET` in `src/sim.rs` defines the display name, model key
and flight stats together. The four player slots are independent of roster size.
Each fighter GLB includes both visual LODs and a shared Physics line mesh.
The game reads fighter GLBs from assets/models/ and embeds the smaller assets.

The Rust loader supports the layout produced by art/export.py. Each scene
has flat root nodes and indexed triangles grouped by material. Geometry
with the same transform is batched into one mesh. Blender objects remain
editable in the master. Each fighter has two scenes, near (default) and far.
To inspect a GLB in Blender, enable **Import Scene as Collection** and hide
one collection. Otherwise both LODs can appear on top of each other.
The game reads standard PBR maps and named extras for controls and effects.
An ordinary viewer won't reproduce the game's custom shaders.

```sh
blender -b art/flight_marker.blend --python-exit-code 1 -P art/export.py
blender -b art/swift.blend --python-exit-code 1 -P art/export.py
cargo run --locked -- --capture
```

1. The front view of each UI mesh is the artwork. X points right and Z up.
   The unit `panel` supplies menu backgrounds, selection bars and dividers.
   `cartridge`, `missile_icon`, `flight_marker`, `lock`, `bracket`,
   `bracket_open` and `gauge` use their local origin as the placement point.
   A positive material `glow` sets fixed keyline opacity. Other faces receive
   the live tint. Only these tinted faces scale with gauge fill.
2. `selection_ring` sits under the hangar jet. Each course places the same
   `chevron`, `timing_pylon`, `start` and `finish` files. `hold` and `go`
   are interchangeable lamp assemblies in the start beam's coordinates.
3. In `tracer`, `wake` and `spark`, X spans the width from −1 to +1 and Z
   runs along the strip from 0 to 1. `contrail` and `chaff` use crossed
   planes along negative Blender Y. `shard` and `fire_slice` supply the debris
   and volume profiles. For `nozzle` and `missile_glow`, material `glow_radius` stores
   the reference half width and `glow` sets intensity. The missile shell
   remains in `missile.blend`.
4. Tune colours, widths, chaff and explosions in `art/vfx/presets.txt`.
   The volume field is a 64³ single-channel byte texture in `density.r8`.
   The same directory contains the plume and burst materials. Rust still
   handles animation, placement, simulation and camera-facing geometry.
5. The four `art/shore_*.blend` files contain the sandstone, basalt,
   ice and lichen meshes with packed textures. Export them with
   `art/export.py`. Each bank cluster is an ordinary placement that
   you can move or remove in Objects mode.
6. Check `captures/cages.png`, `start.png`, `launch.png`, `finish.png`,
   `hangar.png`, `combat.png` and `split.png` after edits.

## Physics cages

Each `art/<ship>_cage.blend` contains an independent edge mesh named
`Physics`. Keep it connected. The fighter exporter reads its vertices
and edges into one indexed glTF LINES primitive with POSITION only.

1. Nodes have equal mass and share a 0.28 m sweep radius. Beam stiffness,
   yield and break thresholds are shared constants in src/cage.rs.
2. At impact the solver breaks overstressed beams and walks the remaining
   links. The component containing the node nearest the origin stays with
   the wreck. Each disconnected component becomes one fragment.
3. Each render triangle follows its nearest cage node's component. The
   solver fits one affine deformation per component at impact. Pieces
   then fly rigidly. Broken edges follow triangle boundaries and can expose
   open skin. There are no interior fracture caps.

## Shaders

The shaders live in `src/shaders/`. The world, terrain, liquid and shadow
programs share `world.vert`. See `src/render.rs` for the world program and
`src/lighting.rs` for the terrain, liquid and shadow programs. The first
three share lighting and fog. Terrain and liquid use `field.glsl` for the
material palette and parallax search.

In `src/post.rs`, `down.frag` extracts and downsamples highlights.
`post.frag` combines the four glow levels with the frame, smooths edges
and shades contact areas before calling the tone mapper in `display.glsl`.
The material gallery uses the same tone mapper.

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
   as two scenes in `arrow.glb`. It embeds the 2048 × 1024 base, ORM and normal maps.
   The exporter uses Pillow and NumPy to composite the master’s `Arrow detail`
   lettering and fasteners into base and normal. If rewrapping the wings,
   update `wing_texture` in `art/export.py`. The master retains its 4K maps.

   LOD 1 is used for shadows, reflections and opponents below 120 pixels
   estimated span. Return to LOD 0 above 150 pixels. Wrecks use LOD 0
   to preserve their panel indices.
   Base colour uses sRGB. Occlusion, roughness and metalness occupy R, G
   and B in the linear ORM map. The tangent normal map is linear. The
   fragment shader derives its frame from position and UV derivatives.
   Canopy transparency uses a separate blended pass. Reflections use an
   approximation of the sky and ground.
4. The Rust loader assigns surface tags 4 for opaque skin and 5 for glass.
   Negative radiance marks steady position lights. Arrow uses the same
   control node layout as the other jets. The intact mesh and the individual
   cage node groups share GPU vertices.

## Volt, Comet and Swift workshop

1. Toggle the LAYOUT collection in each master to see the space reserved
   for systems and access. These volumes stay hidden during export.
   Work on the high resolution master first, then carry changes to both
   editable LOD scenes. The exporter copies evaluated geometry from
   `game_lod` 0 and 1 into `<ship>.glb`. It performs
   no mesh reduction. The same 120/150 pixel thresholds apply to all jets,
   using the full span of each close mesh. Your own aircraft stays at LOD 0
   in the main view.
2. Rotate each surface around its local X axis, except for Comet's
   rudders, which use local Z. Save at neutral. Each control node stores its pivot in
   `translation`, with its role and unit axis in `extras.control` and
   `extras.axis`. Each pair is stored left then right, in the order elevons,
   rudders, then root flaps where fitted. The vertex shader uses auxiliary
   values 11 through 16 to select these rotations. Rudders use differential
   input and Volt's root flaps follow pitch. These are visual responses.
   Match each moving object's origin and axis to its master and set
   `hinge_name` to the original control name (e.g. `Elevon L`). Both LODs
   share the packed PNGs named for the aircraft followed by ` game base`,
   ` game orm` or ` game normal`, e.g. `Swift game base`.
3. Keep the empties named `Gun exit`, `Inner R`, `Inner L`, `Outer R`,
   `Outer L`, `Exhaust R` and `Tip R` on the airframe. Both scenes share
   these seven named attachment nodes in game coordinates. The last two points
   are mirrored to place the opposite exhaust and wingtip trail.
4. The clearance check reads the solid triangles from `assets/models/missile.glb`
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

The race menu discovers JSON files with a playable route in `art/terrain/`.
It sorts by optional unsigned `course.menu_order`, then by filename.
Unnumbered maps follow numbered maps. The flyby recorder uses this order.
Caldera Fault follows Caldera’s main race line between tilted basalt plates.
At the first split take the right channel for extra pickups, or stay left
with the AI. The late detour goes left. Both rejoin the main line. Timing,
respawns and AI still use the single route. All six race maps use level-wide liquid surfaces and terrain flow maps.
Run `cargo test --locked flight_path` to check the central flight corridors,
pickup clearance, both Caldera Fault detours and AI completion.

The aqueduct, arch, tower, ice and spire have packed textures in their
Blender masters. Export with e.g. `blender -b art/aqueduct.blend -P art/export.py`.
Materials marked `scenery_pbr` use image nodes named `base`, `normal` and
`orm` (occlusion, roughness, metalness), one UV set and the point colour
attribute `Albedo`. Keep normal and ORM images in Non-Color space.
GLB material extras accept `surface` ("foliage", "liquid" or ordinary PBR
by default) and an independent `collision` boolean (true by default).
For example, a decorative bush uses `{"surface":"foliage","collision":false}`.
The Blender exporter copies both custom properties.
Run these checks from the checkout on a graphical display.

1. `CANYON_VIEWS=1 cargo run --locked -- --capture` writes five repeatable
   chase views per course to `captures/view*.png`. The samples cover an
   open stretch, an elevated approach, a bend, a low pass and a close wall.
2. `CANYON_COURSE=2 cargo run --release --locked -- --blast-test` runs the
   four-player crash benchmark on Canopy. Change the index to compare
   courses. The reported time is an average over 120 frames with audio
   and presentation disabled. It excludes five warm-up frames. Use
   `--smoke` for normal combat, add `--solo` for a single viewport with
   three CPU opponents, or add `--1080p` for a 1920×1080 window.
3. `cargo run --release --locked -- --benchmark --all-layouts >frames.csv`
   runs each course in all four player layouts at 1920×1080. Omit
   `--all-layouts` for one and four views, or use `--solo` for one.
   Set `CANYON_COURSE` to test a single course. The AI drives all pilots.
   Each row times a fixed 1/60 s game update, drawing all views and the HUD,
   and a GPU finish. The summary goes to stderr. Loading, eight warmup draws,
   audio, presentation and writing the CSV are outside the timer.
4. The following records a silent 7.5-second Redrock flight. Set
   `CANYON_SPLIT=1` alongside the course to record all four players with
   the HUD. The default is the trailing player's camera. The
   `CANYON_BOOKENDS=1` option instead shows the solo countdown and cuts
   to a staged finish approach. The recorder writes bottom-up RGBA to standard output at 1280×720.
   Add `--1080p` to the game command and change the encoder input to 1920×1080
   to record at full HD. It advances the game by two 120 Hz ticks per frame, independently
   of the time taken to encode the video.

```sh
cargo build --release --locked
CANYON_COURSE=0 target/release/canyonrun --flyby | \
  ffmpeg -f rawvideo -pixel_format rgba -video_size 1280x720 -framerate 60 \
  -i - -vf vflip -c:v libx264 -pix_fmt yuv420p -crf 17 redrock.mp4
```

Each course in `art/terrain/` pairs a JSON level with a displacement EXR.
The four original courses were converted once. Edit their terrain directly
and move water, arches, towers and plants as placed GLBs. Edit the shared
models in their individual Blender masters under `art/`.

### Map editor

Choose **Map editor** on the home screen. The editor uses the game renderer
and winit. File dialogs use Zenity on Linux. Click menu rows and the buttons
above each player viewport to choose a course and ready each fighter.
Right-click to go back or pause a race.

The game and editor share `assets/textures/` (PNG and JPEG) and
`assets/models/` (GLB). Choose Terrain or Objects from Mode to rescan the relevant library.
Choosing an external file links it in place. The Blender export script
writes GLBs into the shared model folder.

The picker offers **New level**, **Open level** and **Open a copy**.
While editing, use **File** for these commands and saving. **Close level**
returns to the picker. **Exit editor** returns to the main menu. Closing or
replacing a modified level offers Save, Discard and Cancel. **Edit** holds
Undo and Redo. Terrain strokes retain only touched 32 × 32 blocks. History holds up to 64 edits within a 128 MiB terrain budget, always keeping the latest edit. Escape dismisses a menu or panel and toggles the tools
when editing. Hiding tools leaves the active tool available in the viewport.

1. **Open level** reads any level JSON. **Open a copy** opens it for editing
   under a new name. **New level** takes X metres, Y metres and pixels per
   metre. Each dimension rounds to a whole number of intervals plus one
   endpoint. The default 1024 × 8192 samples at 2 m per pixel span
   2046 × 16382 m between the outermost vertices.
2. **Save as** writes a JSON document and a matching `.terrain.exr` with
   half-float XYZ offsets and material coordinates. On reopening after an interrupted overwrite, the editor restores the previous terrain if the new JSON was never installed. Keep hidden `.canyonrun-*` recovery files next to the map until then. Save also records the
   current camera. Keep external textures and GLBs with the map when moving
   it. They are linked by relative paths. Use **Save as** to keep an
   existing map unchanged.
3. Fly with WASD, Q/E and Shift. Right-drag to look. Scroll to dolly.
   In **Terrain → Sculpt**, left-drag to raise, lower, smooth, grab, twist,
   pinch, flatten or slide. **Slide** drags vertices over the surface frozen at
   stroke start. Drag from a dense patch into a stretched one. Use wireframe
   to check the spacing on both sides. The perimeter stays fixed and the
   brush limits motion at sharp folds. Painted material boundaries are
   resampled and can shift by part of a cell. Grab holds the original patch throughout the drag.
   View follows the screen. Depth moves along the camera axis. Normal
   follows the initial surface normal. X, Y and Z constrain the drag to
   a world axis. **Texture** uses image brightness times alpha as a brush
   mask. White gives full strength. **View** toggles wireframe and the ceiling overlay in all modes, and resets the camera.
   The ceiling overlay draws a 20 m grid and colours terrain above it orange.
   **Mode → Level → Environment** sets the flight ceiling and sky. The sky accepts a panoramic image (ideally a 2:1 equirectangular map).
   Shift-click Sky to restore the procedural background. The Light dropdown
   selects controls for fog colour and density per km, sun colour and angles,
   ambient light, sky colour and cloud colour and coverage. Colours use linear
   RGB. Azimuth is measured from −Z towards +X. Transparent pixels in a background reveal the procedural sky.
   Both Caldera maps use `Plume.png` for the distant volcano.
   **Mode → Level → Liquid** controls the level surface and shoreline.
   With **Flood entire level** off, Y offset moves the placed sheets and
   their collisions vertically. Keep reflective tiles flat at local Y = 0
   before the offset since they share one mirror plane. Flooding replaces
   those tiles with one horizontal surface at Level Y, including collision.
   Turning flooding off restores any placed sheets. Check your flight
   path after raising the level.
   Under **Liquid → Surface** and **Edge**, click the square or sphere
   to choose a shared material or create one with **+**. Colour, Height,
   Normal and ORM use the same formats and parallax controls as terrain.
   Edits affect every use of the selected material. In either slot,
   **Procedural water** clears the assignment. Choose lava through the
   same palette as any other material. Earlier maps with
   a single liquid texture import it as a Surface material.
   **Flow → Edge depth m** sets the vertical gap at which the edge fades
   completely into the surface. Zero disables the edge. A shallow bank
   gets a wider band than a steep one. Zero flow freezes animation.
   Negative flow reverses it. Reflections use the level mirror plane.
   **Flow → Terrain flow map** is available with **Flood entire level**.
   **Heading (deg)** sets the current direction. Zero points along +Z,
   90 along +X. The flow map diverts it around sculpted islands and slows
   it in shallow margins.
   The surface moves while the edge material stays attached to the banks.
   The map is shared across cameras and recalculated after terrain or
   level-height or heading edits. It uses the submerged mesh. It cannot see placed
   models or parallax details, and narrow channels can fall below the map
   resolution.
   Foam, roughness and ripples supply procedural material channels.
   Low-flying racers disturb the flooded surface along their recent path.
   Ripples controls the strength of this visual effect.
   The shader blends the two materials before lighting. Both use the
   same normal-based reflection distortion and roughness attenuation.
   For textured materials ORM green controls
   roughness and blue controls metalness. Emission comes from the
   material’s packed red channel. It does not illuminate nearby terrain.
   The shoreline uses the camera-visible parallax hit on terrain, including
   submerged ridges. It assumes horizontal sheets and excludes props.
   Hidden geometry and mesh silhouettes still limit the effect.
   These values live in `course.environment`. Older maps import the numeric
   biome once on load. Saving writes the explicit settings.
4. Choose **Terrain → Paint** to preview, edit and paint the selected
   layer. Click the sphere to open the level’s material gallery. Pick a
   preview to paint with it, or use **+ New material** at the bottom to
   start with a PNG or JPEG. Scroll or use the arrows to change pages.
   **Colour** changes the active material’s base colour map. Add optional height, normal and packed ORM images. Green
   supplies roughness directly and blue supplies metallic. Without ORM the
   surface is fully rough and nonmetallic. All terrain ORM maps use
   **AO + glow** in red. Byte values 0–128 encode ambient occlusion
   and 128–255 encode emission in the albedo colour. Red 128 means
   full ambient light and zero emission. To import ordinary ORM textures,
   remap the red byte to `round(red * 128 / 255)` before use. Leave green
   and blue unchanged. This applies only to terrain. Normal maps perturb lighting.
   **Fine normal** adds a second copy of the normal map at one eighth of
   the tile size. Drag it to zero for the original normal map alone.
   Assign a height map to enable parallax occlusion mapping. Relief sets
   the full black-to-white depth range in metres, centred on the mesh.
   A raised ridge can hide a crack within the texture. The liquid pass
   uses the apparent height. The outer silhouette stays fixed. Height also affects
   layer blending. Direct sunlight checks for relief blocking the light
   within the material. Cast shadows and collision use the base vector terrain. Height never generates a normal map. Drag a value
   or scroll over it to change the tile size or relief.
5. **Objects → Place** previews assets and pickups. Click terrain to place an item
   at the selected offset. This switches to **Select**.
   Click a marker and drag an axis, or Shift-click to relocate it.
   The same widget has rotation rings and a gold uniform scale handle. Static
   triangle meshes use node transforms, vertex colours, base colour textures
   and scalar roughness and metallic factors.
6. **Route** edits one ordered path. Select a node and choose **Set start**
   or **Set finish**. Nodes before the start define the approach, nodes
   after the finish define the departure. Finish follows the last node
   until you pin it. Older maps with separate paths convert on load.
   Saved start and finish indices count from zero. The UI counts from one.
7. **Preview → Fly route** runs four AI pilots on the current level, including
   unsaved edits. It uses race physics, combat, audio, HUD and cameras.
   Click the speed button to change playback speed or **Stop preview** to
   resume editing. Save a level with a valid route in `art/terrain/` to
   make it available in course selection.

### Vector terrain and free camera

From the project root, try either scene.

```sh
cargo run --release --locked -- --terrain art/terrain/highland.json
cargo run --release --locked -- --terrain art/terrain/redrock.json
```

W/S fly forward and back, A/D strafe, Q/E descend and rise. Arrow keys
look around. Hold left Shift for fast travel. R restores the file camera,
F11 toggles fullscreen and Escape closes the viewer. Append
`--capture --1080p` to save `captures/terrain.png` from the file camera.
The viewer opens the files at launch. Edit the JSON, EXR or textures and
relaunch without rebuilding. It shows the surface alone, including parts
normally covered by water.

1. Copy a JSON file and set `map` to an RGB or RGBA OpenEXR. All paths are
   relative to that JSON. Each sample is a vertex. For pixel (u,v), the
   position in metres is `origin + spacing × (u,0,−v) + RGB`. The grid can
   be rectangular and its edges need not align with tile boundaries.
   Write raw data with colour transforms and alpha premultiplication off.
   The minimum is 2 × 2. Both dimensions must fit GL_MAX_TEXTURE_SIZE.
   Races and Fly Route mirror the terrain beyond each displaced edge.
   These copies are scenery only. Collision, props, pickups, editing and
   the route all stay on the original sheet.
2. Set `camera.eye` and `camera.target` in world metres, or omit the camera
   to start above the middle sample. The two positions must be distinct.
   Camera travel is unrestricted. Terrain drawing and picking reach 6,000 m.
3. Add one or more entries to `materials`, up to GL_MAX_ARRAY_TEXTURE_LAYERS.
   A material uses a PNG or JPEG `color`, optional greyscale `height`
   map, tile period `metres`, parallax
   depth `relief` in metres and optional `normal` and `orm` maps.
   Optional `fine_normal` ranges from 0 to 1 and defaults to zero.
   Old tint and roughness multipliers are ignored and dropped on save.
   Textures are resampled to a common square resolution
   up to 1024. Colour, height, normal and ORM use the same UVs, computed
   as (column, row) × grid spacing / tile period. Sculpting stretches the
   texture with the lattice, including on vertical faces and undercuts.
4. Alpha is a zero-based palette coordinate. A value of 1.25 gives 75%
   of layer 1 and 25% of layer 2 before height blending. Height maps
   bias painted weights toward raised features. With no height maps
   the weights stay linear. Missing alpha selects layer 0.
   The shader searches 5–20 intervals along the view direction, then
   refines the first crossing three times. It fades the effect below two
   projected pixels and limits the full search to 45% of a tile to avoid
   runaway offsets on compressed or grazing surfaces.
   The pixel shader mixes decoded corners, so adjacent IDs 0 and 3 do
   not introduce 1 and 2. One scalar cannot paint arbitrary independent
   weights across all layers at a single vertex.
5. Geometry uses 32 × 32 cell tiles and grid steps of 1, 2, 4, 8 or 16.
   Each view estimates pixel spacing between terrain vertices using
   `focal length in pixels × nominal grid spacing × step / depth`.
   The viewport height and vertical field of view determine focal length.
   Depth comes from the nearest displaced bounds, limited by the viewing
   angle for offscreen tiles. The calculation uses the regular cell width
   even on steep or stretched surfaces. A 960 × 540 solo view and a
   960 × 540 quadrant at the same pose and FOV select identical detail.
   Reflections use their own render height and mirrored camera.
   Main, shadow and reflection views cull tiles independently.
   The transition starts when the coarser spacing drops to 12 pixels
   and completes at 8 pixels, subject to neighbour balancing.
   Before a switch the GPU slides
   vertices onto the next coarser grid, blending positions, surface normals,
   texture coordinates and tangent frames. Neighbours agree on the shared
   edge and keep the last row and column even on partial tiles. The morph
   reverses as the camera approaches. The editor and race use the same renderer.
6. The vertex shader reads an RGBA16F texture containing XYZ offsets and
   the material coordinate. It reconstructs the surface and samples
   adjacent texels at full resolution for the normal. The CPU keeps the
   editable world-space grid for picking and physics. A brush update
   uploads the changed rectangle. Tiles with the same dimensions and LOD
   share an index list and draw in groups of up to 128.

## Firing and audio

Shots use integer ticks on a 48 kHz clock, with 400 ticks per physics step
and 960 between rounds. Sweep the travelled segment against moving ships
and against terrain and solid scenery. Tracers cover the distance since the last draw
through the last impact, with opacity reduced for longer stretches.

CPAL plays the Sound-generated cannon.wav, burst.wav and wreck.wav in art/audio/ (48 kHz stereo PCM16).
The matching .dat files are the source latents. A 35 ms scheduling buffer absorbs
render jitter. Late voices start partway into the sample. The game continues
silently if no supported output opens. Capture and smoke modes are silent.

Engine and afterburner are independent looping WAVs in `art/audio/`.
Use 48 kHz mono PCM16 with a standard 44-byte header and a seamless loop.
Gunfire, blasts and engine loops attenuate with distance and pan relative
to each viewport. Each split contributes equally to shared stereo speakers,
biased toward its side of the screen. The full-width view stays centred.
Engine loops share a playback clock and fade out when paused. All WAVs are embedded at build time.

## Missile art

Edit `art/missile.blend` and export with
`blender -b art/missile.blend --python-exit-code 1 -P art/export.py`.
Pack the updated **Missile paint** image before saving. The exporter copies
its packed PNG into `assets/models/missile.glb`. The PNG alpha channel masks
team colour on the stripe and fin tips. Keep it in Channel Packed mode. Player slots 1 through 4 use orange-red, cyan, lime and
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

At 120 Hz, src/wreck.rs sweeps the 33 nodes of the chosen cage. The first wall
contact applies normal and friction impulses at the contact point.
On a direct missile hit, an expanding pressure pulse crosses those probes
in the victim’s frame. Each impulse changes linear and angular momentum.
Surviving wings contribute lift and drag. Wrecks use accelerated fall
(100 m/s²) to keep the race penalty short.

The first lethal hit deforms the airframe and can shed sections of the mesh. Each section starts
with the velocity of its pivot, including rotation about the aircraft
centre. Final impact compresses the cage along the contact normal. The
blast can break further links. Pieces rebound away from the surface
and the camera follows the rebound. A direct river hit goes straight to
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
