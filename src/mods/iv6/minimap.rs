//! The 3D minimap — a port of Project IV6's `VIMinimap`, drawn the mod's own
//! way rather than as a live camera on the world: the mod's baked ground
//! tiles (its GTA 6 palette — light streets, teal water, dark navy at night)
//! on flat planes in world space, its baked building footprints extruded into
//! the 3D blocks that stand up off the ground, all of it on a render layer
//! only the map's camera sees. The camera slants down the heading like the
//! mod's, and the picture lands in the radar's slot.
//!
//! The mod's data is the zip's `VIMinimap\` folder — its tiles and geometry
//! bins are its author's work, so nothing is committed: the folder sits next
//! to the exe (`VIMinimap\tiles_g6`, `tiles_g6n`, `buildings.bin`, `ui.png`)
//! and the map reads it at runtime. With no folder the map simply doesn't
//! show.
//!
//! The show rule is the original's: always while driving; on foot only with
//! `MinimapFoot = 1`, while wanted, with a waypoint set, or for six seconds
//! after a tap of Z (holding Z sees twice as far).
//!
//! Still the .asi's, not yet ours: blips and the GPS route on the slant, the
//! red/blue wanted flood, interior floor plans, the lane guidance and the
//! frosted-glass frame (the box is rounded but plain).

use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat, TextureUsages};
use bevy::camera::{visibility::RenderLayers, RenderTarget};
use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use std::collections::HashMap;
use std::time::{Duration, Instant};

use crate::{frontend::Frontend, vehicle::{Car, Driving}, weapons::HudLayout, MainCamera, Walking};

use super::cfg;

/// The minimap scene's render layer — the map's tiles and buildings live in
/// the world at real coordinates but only the map's camera renders them (the
/// main camera is layers 0/1/24, the hudport 21).
const LAYER: usize = 22;
/// The render target — the mod's panel is 302 x 168 at 1080p; twice that here
/// so the slant stays sharp, then the UI stretches it onto the radar's box.
const PXW: u32 = 604;
const PXH: u32 = 336;
/// The tile grid (`tiles.txt`): the tiles are north-up 1024 px images, each
/// covering 512 m of the map, the grid's south-west corner at (-2320, -1200).
const OX: f32 = -2320.0;
const OY: f32 = -1200.0;
const TILE: f32 = 512.0;
const COLS: i32 = 11;
const ROWS: i32 = 7;
/// Camera placement (metres): the slant comes from sitting high and a way
/// back along the heading, looking at a point ahead of the player.
const HEIGHT: f32 = 125.0;
const BACK: f32 = 40.0;
const LEAD: f32 = 22.0;
/// The vertical view (GTA VI's map is a narrow, long view).
const FOV: f32 = 0.42;
/// How long the on-foot Z peek keeps the map up (the ini's six seconds).
const PEEK: Duration = Duration::from_secs(6);
/// How many tiles out from the player's to keep loaded (5 x 5 covers the view
/// even zoomed out at speed).
const TILE_REACH: i32 = 2;

/// The offscreen map camera.
#[derive(Component)]
pub struct MiniCam;
/// The UI image it feeds (over the radar's slot — it hides the game's own
/// radar by simply drawing on top of it).
#[derive(Component)]
pub struct MiniNode;
/// A piece of the map scene (a tile plane, the buildings, the arrow).
#[derive(Component)]
pub struct MiniScene;
/// The player arrow's UI image riding the panel.
#[derive(Component)]
pub struct MiniArrow;
/// The north badge orbiting the panel's edge as the view turns.
#[derive(Component)]
pub struct MiniNorth;

/// The mod's baked city (`buildings.bin`): the ground-level footprint mesh
/// each building's roof triangulation refers to, and the extrusion heights.
struct Bake {
    /// The footprint vertices, GTA space (z is the corner's ground height).
    verts: Vec<[f32; 3]>,
    buildings: Vec<BakeBuilding>,
}

struct BakeBuilding {
    zmax: f32,
    /// The roof triangulation: indices into `Bake::verts` (the baked mesh is
    /// the flat footprint — the plugin raises it to the roof).
    idx_off: usize,
    idx_cnt: usize,
}

/// Everything the map has spawned or loaded — one per game.
#[derive(Resource, Default)]
pub struct Mini {
    cam: Option<Entity>,
    node: Option<Entity>,
    /// The last usable heading (survives a straight-up/down camera frame).
    dir: Vec2,
    /// The Z-on-foot peek's end.
    peek: Option<Instant>,
    /// The data folder next to the exe, once found (None paths mean "tried,
    /// not there" — don't look every frame).
    folder: Option<Option<std::path::PathBuf>>,
    /// The merged static meshes once built.
    scene: bool,
    /// The tile planes currently up, by grid square.
    tiles: HashMap<(i32, i32), Entity>,
    /// Tile materials once decoded, by grid square and day/night.
    tile_mats: HashMap<(i32, i32, bool), Handle<StandardMaterial>>,
    /// The shared tile quad.
    tile_mesh: Option<Handle<Mesh>>,
    /// Night tiles up right now (a switch rebuilds the planes).
    night: bool,
    logged: bool,
    arrow: Option<Entity>,
}

/// The folder the map reads, next to the exe (or the current dir as a fallback).
fn data_folder() -> Option<std::path::PathBuf> {
    let mut roots = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            roots.push(dir.to_path_buf());
        }
    }
    if let Ok(dir) = std::env::current_dir() {
        roots.push(dir);
    }
    for root in roots {
        let f = root.join("VIMinimap");
        if f.join("buildings.bin").is_file() && f.join("tiles_g6").is_dir() {
            return Some(f);
        }
    }
    None
}

/// `buildings.bin` (`VIMB` v2): header, then per-building records of 11 u32s
/// (bbox x0 y0 x1 y1, zmin, zmax, part offset/count, index offset/count and a
/// facade key), the parts, the footprint vertices and the roof indices.
fn read_bake(path: &std::path::Path) -> Option<(Bake, Vec<u32>)> {
    let b = std::fs::read(path).ok()?;
    let u32at = |o: usize| -> Option<usize> { Some(u32::from_le_bytes(b.get(o..o + 4)?.try_into().ok()?) as usize) };
    let f32at = |o: usize| -> Option<f32> { Some(f32::from_le_bytes(b.get(o..o + 4)?.try_into().ok()?)) };
    if b.get(0..4)? != b"VIMB" {
        return None;
    }
    let (nb, np, nv, ni) = (u32at(8)?, u32at(12)?, u32at(16)?, u32at(20)?);
    let recs = 44;
    let parts_base = recs + nb * 44;
    let verts_base = parts_base + np * 12;
    let idx_base = verts_base + nv * 12;
    if idx_base + ni * 4 > b.len() {
        return None;
    }
    let mut verts = Vec::with_capacity(nv);
    for v in 0..nv {
        let o = verts_base + v * 12;
        verts.push([f32at(o)?, f32at(o + 4)?, f32at(o + 8)?]);
    }
    let mut indices = Vec::with_capacity(ni);
    for i in 0..ni {
        indices.push(u32at(idx_base + i * 4)? as u32);
    }
    let mut buildings = Vec::with_capacity(nb);
    for k in 0..nb {
        let o = recs + k * 44;
        buildings.push(BakeBuilding {
            zmax: f32at(o + 20)?,
            idx_off: u32at(o + 32)?,
            idx_cnt: u32at(o + 36)?,
        });
    }
    Some((Bake { verts, buildings }, indices))
}

/// The two merged meshes (roofs, walls) the mod's bake becomes, in Bevy
/// space. The bake is each building's sculpted surface as a heightfield: its
/// outer ring sits at zero and mansard slopes and setbacks rise through it,
/// but never vertical faces — a heightfield can't hold them. So the surface
/// is shifted up until its tallest point reaches the building's zmax (the
/// flat buildings are all-zero, rising whole to their roof) and the ring's
/// boundary edges drop vertical walls to the ground: a plain block extrudes
/// whole, a mansard keeps its slope over a vertical storey or two. Unlit flat
/// colours — the GTA 6 look is light roofs over shaded walls.
fn build_meshes(bake: &Bake, indices: &[u32], night: bool) -> (Mesh, Mesh) {
    let (mut rp, mut rn, mut ri) = (Vec::new(), Vec::new(), Vec::new());
    let (mut wp, mut wn, mut wi) = (Vec::new(), Vec::new(), Vec::new());
    let bevy = |v: [f32; 3]| crate::to_bevy(Vec3::new(v[0], v[1], v[2]));
    for bd in &bake.buildings {
        let tris = &indices[bd.idx_off..(bd.idx_off + bd.idx_cnt).min(indices.len())];
        // The surface: the baked triangles with every corner lifted by the
        // shift that brings the bake's tallest point to zmax. The remap is
        // per-building but the positions one global buffer, so the mapped
        // indices are absolute.
        let maxz = tris.iter().map(|&vi| bake.verts[vi as usize][2]).fold(0.0f32, f32::max);
        let shift = (bd.zmax - maxz).max(0.0);
        let mut remap: HashMap<u32, u32> = HashMap::new();
        let vert = |vi: u32, rp: &mut Vec<[f32; 3]>, rn: &mut Vec<[f32; 3]>, remap: &mut HashMap<u32, u32>| {
            *remap.entry(vi).or_insert_with(|| {
                let v = bake.verts[vi as usize];
                let p = bevy([v[0], v[1], v[2] + shift]);
                rp.push([p.x, p.y, p.z]);
                rn.push([0.0, 1.0, 0.0]);
                rp.len() as u32 - 1
            })
        };
        for t in tris.chunks_exact(3) {
            let (a, b, c) = (vert(t[0], &mut rp, &mut rn, &mut remap), vert(t[1], &mut rp, &mut rn, &mut remap), vert(t[2], &mut rp, &mut rn, &mut remap));
            ri.extend_from_slice(&[a, b, c]);
        }
        // The walls: the edges only one triangle uses — the footprint's outline.
        let mut edges: HashMap<(u32, u32), (u32, u32, u32)> = HashMap::new();
        for t in tris.chunks_exact(3) {
            for e in 0..3 {
                let (a, b) = (t[e], t[(e + 1) % 3]);
                let key = if a < b { (a, b) } else { (b, a) };
                edges.entry(key).or_insert((a, b, 0)).2 += 1;
            }
        }
        for (&_, &(a, b, n)) in &edges {
            if n != 1 {
                continue;
            }
            let (va, vb) = (bake.verts[a as usize], bake.verts[b as usize]);
            // The wall runs the ring's shifted height down to the ground;
            // a ring already at zero (the slope starts at the pavement) has none.
            let (ta, tb) = (va[2] + shift, vb[2] + shift);
            if ta.max(tb) < 0.3 {
                continue;
            }
            let (at, bt) = (bevy([va[0], va[1], ta]), bevy([vb[0], vb[1], tb]));
            let (ab, bb) = (bevy([va[0], va[1], 0.0]), bevy([vb[0], vb[1], 0.0]));
            let first = wp.len() as u32;
            for p in [at, bt, bb, ab] {
                wp.push([p.x, p.y, p.z]);
                wn.push([0.0, 1.0, 0.0]);
            }
            wi.extend_from_slice(&[first, first + 1, first + 2, first, first + 2, first + 3]);
        }
    }
    let mesh = |pos: Vec<[f32; 3]>, nrm: Vec<[f32; 3]>, idx: Vec<u32>| {
        let mut m = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
        let n = pos.len();
        m.insert_attribute(Mesh::ATTRIBUTE_POSITION, pos);
        m.insert_attribute(Mesh::ATTRIBUTE_NORMAL, nrm);
        m.insert_attribute(Mesh::ATTRIBUTE_UV_0, vec![[0.0f32, 0.0]; n]);
        m.insert_indices(Indices::U32(idx));
        m
    };
    let _ = night;
    (mesh(rp, rn, ri), mesh(wp, wn, wi))
}

/// A tile plane's mesh: the 512 m square in Bevy space, UVs for the north-up
/// images (image top is the tile's north edge — GTA's +y, Bevy's -z).
fn tile_mesh() -> Mesh {
    let mut m = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    // x0,y0 at the tile's south-west corner, world units; centred on origin here
    // so the entity's transform places it. Bevy: GTA y is -z.
    let h = TILE / 2.0;
    let pos = vec![
        [-h, 0.0, h],   // sw (x0, y0) — bevy z = -y0 relative
        [h, 0.0, h],    // se
        [h, 0.0, -h],   // ne
        [-h, 0.0, -h],  // nw
    ];
    let uvs = vec![
        [0.0f32, 1.0],  // sw: left, bottom row of the image
        [1.0, 1.0],     // se
        [1.0, 0.0],     // ne: right, top row (north)
        [0.0, 0.0],     // nw
    ];
    m.insert_attribute(Mesh::ATTRIBUTE_POSITION, pos);
    m.insert_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0f32, 1.0, 0.0]; 4]);
    m.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
    m.insert_indices(Indices::U32(vec![0, 2, 1, 0, 3, 2]));
    m
}

/// A sprite cut out of the mod's `ui.png` atlas (the rows of `ui.txt`: the
/// player `arrow` at x 256, the `badge_n` north badge at x 512, both 128 x 128
/// in the first row).
fn ui_sprite(img: &image::RgbaImage, x: u32) -> Image {
    let cut = image::imageops::crop_imm(img, x, 0, 128, 128).to_image();
    Image::new(
        Extent3d { width: 128, height: 128, depth_or_array_layers: 1 },
        TextureDimension::D2,
        cut.into_raw(),
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    )
}

/// Decode one of the mod's tile PNGs into a texture.
fn tile_image(path: &std::path::Path) -> Option<Image> {
    let img = image::open(path).ok()?.to_rgba8();
    let (w, h) = img.dimensions();
    Some(Image::new(
        Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        TextureDimension::D2,
        img.into_raw(),
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    ))
}

/// The tick's inputs, bundled — a bare system parameter list overflows the
/// schedule's arity limit.
#[derive(bevy::ecs::system::SystemParam)]
pub struct MiniRead<'w, 's> {
    layout: Option<Res<'w, HudLayout>>,
    windows: Query<'w, 's, &'static Window>,
    walking: Res<'w, Walking>,
    cars: Query<'w, 's, (Entity, &'static Car)>,
    driving: Res<'w, Driving>,
    wanted: Option<Res<'w, crate::wanted::Wanted>>,
    radar: Option<Res<'w, crate::radar::RadarState>>,
    env: Option<Res<'w, crate::environment::Environment>>,
    game_cam: Query<'w, 's, &'static Transform, With<MainCamera>>,
    keys: Res<'w, ButtonInput<KeyCode>>,
    fe: Option<Res<'w, Frontend>>,
}

/// The map each frame: keep the scene built, stream the tiles around the
/// player, place the slanted camera along the game's camera heading and flip
/// it and the UI on with the show rule.
pub fn tick(
    mut commands: Commands,
    mut mini: ResMut<Mini>,
    mut images: ResMut<Assets<Image>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    read: MiniRead,
    mut map_cam: Query<(&mut Transform, &mut Camera), (With<MiniCam>, Without<MainCamera>)>,
    mut vis: ParamSet<(
        Query<&mut Visibility, With<MiniNode>>,
        Query<&mut Visibility, Or<(With<crate::radar::RadarNode>, With<crate::weapons::RadarPart>, With<crate::radar::RadarBlips>)>>,
    )>,
    player: Query<&crate::player::Player>,
    mut arrow_ui: Query<&mut bevy::ui::UiTransform, With<MiniArrow>>,
    mut north_ui: Query<&mut Node, With<MiniNorth>>,
) {
    let MiniRead {
        layout, windows, walking, cars, driving, wanted, radar, env, game_cam, keys, fe,
    } = read;
    let c = cfg();
    if !c.enabled || !c.minimap {
        if let Some(e) = mini.cam.take() {
            commands.entity(e).despawn();
        }
        if let Some(e) = mini.node.take() {
            commands.entity(e).despawn();
        }
        return;
    }

    // The data folder next to the exe, once looked for.
    if mini.folder.is_none() {
        mini.folder = Some(data_folder());
    }
    let folder = mini.folder.clone().flatten();

    // First frame: the render target, its camera and the UI image on the radar's box.
    if mini.cam.is_none() {
        let mut image = Image::new_fill(
            Extent3d { width: PXW, height: PXH, depth_or_array_layers: 1 },
            TextureDimension::D2,
            &[0, 0, 0, 0],
            TextureFormat::Bgra8UnormSrgb,
            RenderAssetUsages::default(),
        );
        image.texture_descriptor.usage = TextureUsages::TEXTURE_BINDING | TextureUsages::RENDER_ATTACHMENT;
        let handle = images.add(image);
        mini.cam = Some(commands.spawn((
            MiniCam,
            Camera3d {
                depth_texture_usages: (TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING).into(),
                ..default()
            },
            Camera {
                is_active: false,
                order: -1,
                // The teal of the palette's water, so the map runs off the tiles' edges in it.
                clear_color: ClearColorConfig::Custom(Color::srgb(86.0 / 255.0, 168.0 / 255.0, 182.0 / 255.0)),
                ..default()
            },
            RenderTarget::Image(handle.clone().into()),
            Projection::Perspective(PerspectiveProjection { fov: FOV, near: 5.0, far: 4000.0, ..default() }),
            RenderLayers::layer(LAYER),
            Msaa::Off,
            // The water reflection camera's own set (water.rs): HDR, no tone
            // mapping and no postfx — this scene is all unlit, the lighting
            // pass has nothing to do for it.
            bevy::render::view::Hdr,
            bevy::core_pipeline::tonemapping::Tonemapping::None,
        )).id());
        // The panel is the mod's own shape, not the radar slot's: its ini lays
        // out 302 x 168 pixels at 1920 x 1080, left edge 32, bottom edge 28 up
        // — wider and lower than the game's round radar.
        let node = Node {
            position_type: PositionType::Absolute,
            left: percent(32.0 / 19.20),
            top: percent(884.0 / 10.80),
            width: percent(302.0 / 19.20),
            height: percent(168.0 / 10.80),
            border_radius: BorderRadius::all(percent(8.0)),
            overflow: Overflow::clip(),
            ..default()
        };
        // Opacity = 0.9 in the mod's ini: a hint of the game shows through.
        let img_node = ImageNode { color: Color::srgba(1.0, 1.0, 1.0, 0.9), image: handle, ..default() };
        let panel = commands.spawn((
            MiniNode, img_node, node, GlobalZIndex(4), Pickable::IGNORE, Visibility::Hidden,
        )).id();
        mini.node = Some(panel);
        // The player arrow, the mod's own sprite off its atlas, riding the
        // panel where the slant puts the player (the camera geometry keeps it
        // a fixed spot); rotated by the player's heading against the camera's.
        if let Some(atlas) = folder.as_ref().and_then(|f| image::open(f.join("ui.png")).ok()).map(|i| i.to_rgba8()) {
            let child = commands.spawn((
                MiniArrow, ImageNode::new(images.add(ui_sprite(&atlas, 256))),
                Node {
                    position_type: PositionType::Absolute,
                    left: percent(50.0 - 7.0), top: percent(66.0 - 11.0),
                    width: percent(14.0), height: percent(22.0),
                    ..default()
                },
                bevy::ui::UiTransform::IDENTITY,
                Pickable::IGNORE,
            )).id();
            commands.entity(panel).add_child(child);
            mini.arrow = Some(child);
            // The N badge rides the frame where north is (North = 1 in the
            // mod's ini); its spot orbits as the view turns.
            let north = commands.spawn((
                MiniNorth, ImageNode::new(images.add(ui_sprite(&atlas, 512))),
                Node {
                    position_type: PositionType::Absolute,
                    left: percent(50.0 - 3.5), top: percent(-5.0),
                    width: percent(7.0), height: percent(12.0),
                    ..default()
                },
                Pickable::IGNORE,
            )).id();
            commands.entity(panel).add_child(north);
        }
        return;
    }

    // The show rule: pause hides it; on foot it's GTA 6's — only with a route,
    // a wanted level, `MinimapFoot` on, or the Z peek still running.
    let menu = fe.as_deref().is_some_and(|fe| fe.open);
    let keys = crate::gamecontrols::gate(&keys);
    if !driving.0 && keys.just_pressed(KeyCode::KeyZ) {
        mini.peek = Some(Instant::now() + PEEK);
    }
    let wanted = wanted.as_deref().is_some_and(|w| w.level > 0);
    let routed = radar.as_deref().is_some_and(|r| r.waypoint.is_some());
    let peeked = mini.peek.is_some_and(|t| Instant::now() < t);
    let on_foot = !driving.0;
    let show = !menu && (!on_foot || c.minimap_foot || wanted || routed || peeked);
    for mut v in &mut vis.p0() {
        *v = if show { Visibility::Inherited } else { Visibility::Hidden };
    }
    // The mod's panel replaces the game's radar outright — hiding it matters
    // because the panel is wider and lower than the round radar's slot.
    for mut v in &mut vis.p1() {
        *v = if show { Visibility::Hidden } else { Visibility::Inherited };
    }
    let Ok((mut t, mut cam)) = map_cam.single_mut() else { return };
    cam.is_active = show;
    if !show {
        return;
    }

    // Where the player is (GTA space) and which way is up-map.
    let Some(at) = (if driving.0 {
        cars.iter().find(|(_, car)| car.player).map(|(_, car)| car.pos)
    } else {
        walking.0.as_ref().map(|w| w.feet)
    }) else { return };

    // The scene, once the data folder is there: the merged buildings and the
    // shared tile quad. Reading the bake is a few dozen ms — done once on the
    // first shown frame.
    let Some(folder) = folder else {
        // No data next to the exe: hide the box rather than show an empty one.
        cam.is_active = false;
        for mut v in &mut vis.p0() {
            *v = Visibility::Hidden;
        }
        return;
    };
    if !mini.scene {
        let bake_read = read_bake(&folder.join("buildings.bin"));
        if bake_read.is_none() {
            info!("minimap: buildings.bin unreadable at {}", folder.join("buildings.bin").display());
        }
        if let Some((bake, indices)) = bake_read {
            info!("minimap: bake {} buildings, {} verts, {} indices", bake.buildings.len(), bake.verts.len(), indices.len());
            let (roof_mesh, wall_mesh) = build_meshes(&bake, &indices, false);
            // The GTA 6 look: near-white flat roofs, walls a shaded blue-grey.
            let roof_mat = materials.add(StandardMaterial {
                base_color: Color::srgb(0.90, 0.90, 0.93),
                unlit: true,
                cull_mode: None,
                ..default()
            });
            let wall_mat = materials.add(StandardMaterial {
                base_color: Color::srgb(0.60, 0.63, 0.72),
                unlit: true,
                cull_mode: None,
                ..default()
            });
            commands.spawn((MiniScene, Mesh3d(meshes.add(roof_mesh)), MeshMaterial3d(roof_mat),
                            Transform::IDENTITY, RenderLayers::layer(LAYER), bevy::light::NotShadowCaster));
            commands.spawn((MiniScene, Mesh3d(meshes.add(wall_mesh)), MeshMaterial3d(wall_mat),
                            Transform::IDENTITY, RenderLayers::layer(LAYER), bevy::light::NotShadowCaster));
            mini.tile_mesh = Some(meshes.add(tile_mesh()));
            mini.scene = true;
        }
    }

    // The tiles around the player, in the day or night set as the clock says.
    let hour = env.as_deref().map_or(12.0, |e| e.hour);
    let night = !(6.5..20.5).contains(&hour);
    if night != mini.night {
        for (_, e) in mini.tiles.drain() {
            commands.entity(e).despawn();
        }
        mini.night = night;
    }
    if let Some(tile_mesh) = mini.tile_mesh.clone() {
        let col0 = ((at.x - OX) / TILE).floor() as i32;
        let row0 = ((at.y - OY) / TILE).floor() as i32;
        let mut keep = Vec::new();
        for dc in -TILE_REACH..=TILE_REACH {
            for dr in -TILE_REACH..=TILE_REACH {
                let (col, row) = (col0 + dc, row0 + dr);
                if !(0..COLS).contains(&col) || !(0..ROWS).contains(&row) {
                    continue;
                }
                keep.push((col, row));
                if mini.tiles.contains_key(&(col, row)) {
                    continue;
                }
                let set = if night { "tiles_g6n" } else { "tiles_g6" };
                let key = (col, row, night);
                let Some(mat) = mini.tile_mats.get(&key).cloned().or_else(|| {
                    let img = tile_image(&folder.join(set).join(format!("t_{col}_{row}.png")))?;
                    let tex = images.add(img);
                    let mat = materials.add(StandardMaterial {
                        base_color_texture: Some(tex),
                        unlit: true,
                        cull_mode: None,
                        ..default()
                    });
                    mini.tile_mats.insert(key, mat.clone());
                    Some(mat)
                }) else { continue };
                // The plane is centred: the tile's middle in Bevy space.
                let cx = OX + (col as f32 + 0.5) * TILE;
                let cy = OY + (row as f32 + 0.5) * TILE;
                let e = commands.spawn((
                    MiniScene, Mesh3d(tile_mesh.clone()), MeshMaterial3d(mat),
                    Transform::from_translation(crate::to_bevy(Vec3::new(cx, cy, -0.5))),
                    RenderLayers::layer(LAYER),
                )).id();
                mini.tiles.insert((col, row), e);
                if mini.tiles.len() == 1 {
                    info!("minimap: first tile t_{col}_{row} of {set} at ({cx}, {cy})");
                }
            }
        }
        mini.tiles.retain(|k, e| {
            if keep.contains(k) {
                true
            } else {
                commands.entity(*e).despawn();
                false
            }
        });
    }

    // The slanted camera over the player along the game's camera heading,
    // zooming out with speed the way GTA 6's does (the ini's Zoom multiplies).
    if let Ok(gt) = game_cam.single() {
        let f = crate::to_gta(*gt.forward());
        let d = Vec2::new(f.x, f.y).normalize_or_zero();
        if d.length_squared() > 0.25 {
            mini.dir = d;
        }
    }
    let speed = if driving.0 {
        cars.iter().find(|(_, car)| car.player).map_or(0.0, |(_, car)| car.vel.length())
    } else {
        0.0
    };
    let see_far = on_foot && keys.pressed(KeyCode::KeyZ);
    let spd = 1.0 + (speed / 24.0).min(1.3);
    let (h, back) = (HEIGHT * c.minimap_zoom * spd, BACK * c.minimap_zoom * spd);
    let (h, back) = if see_far { (h * 2.0, back * 2.0) } else { (h, back) };
    let dir = Vec3::new(mini.dir.x, mini.dir.y, 0.0);
    *t = Transform::from_translation(crate::to_bevy(at + Vec3::Z * h - dir * back))
        .looking_at(crate::to_bevy(at + dir * LEAD), Vec3::Y);
    if !mini.logged {
        mini.logged = true;
        info!("minimap: shown at ({}, {}) tiles {} cam y {}", at.x, at.y, mini.tiles.len(), h);
    }

    // The compass: the camera's yaw in GTA terms (0 = north, clockwise), the
    // arrow turned by the player's heading against it, the badge orbiting the
    // frame where north falls. UiTransform's positive rotation is clockwise,
    // the same way the headings count.
    let cam_yaw = mini.dir.x.atan2(mini.dir.y);
    let heading = if driving.0 {
        cars.iter().find(|(_, car)| car.player).map_or(cam_yaw, |(_, car)| {
            let f = car.rot * Vec3::Y;
            f.x.atan2(f.y)
        })
    } else {
        player.single().map_or(cam_yaw, |p| p.heading)
    };
    for mut ui in &mut arrow_ui {
        ui.rotation = Rot2::radians(heading - cam_yaw);
    }
    // North is compass zero: on screen it sits -cam_yaw clockwise from the
    // panel's top. The badge rides the frame's edge in that direction, held
    // just inside the rounded corners.
    let a = -cam_yaw;
    let (dx, dy) = (a.sin(), -a.cos());
    // The orbit is true north's screen direction, so it has to be worked out
    // in the panel's pixels (302 x 168), not in percent space — percents
    // aren't square. The badge's centre pushed out to the frame, held just
    // inside it, then back to percents for the layout.
    let (hw, hh) = (151.0f32 - 14.0, 84.0f32 - 14.0);
    let scale = 1.0 / (dx.abs() / hw).max(dy.abs() / hh).max(1e-6);
    let (cx, cy) = (151.0 + dx * scale, 84.0 + dy * scale);
    for mut node in &mut north_ui {
        node.left = percent((cx / 302.0) * 100.0 - 3.5);
        node.top = percent((cy / 168.0) * 100.0 - 6.0);
    }
}
