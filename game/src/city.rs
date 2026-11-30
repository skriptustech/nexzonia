//! The city of Nex: an isometric diorama of Kenney tiles. Requests travel from Nex Square to the
//! service on shift, and every fixed service builds new homes around it.

use crate::{Arrived, Dispatch, Game, LogRow, Phase, Tool, panel::Fonts};
use bevy::{
    camera::ScalingMode, core_pipeline::tonemapping::Tonemapping, light::CascadeShadowConfigBuilder, prelude::*,
    window::PrimaryWindow,
};
use nex_levels::{
    DISTRICTS, LEVELS,
    city::{BUILDINGS, Placed},
};
use std::{
    collections::HashMap,
    f32::consts::{FRAC_PI_2, PI},
};

pub const PANEL_WIDTH: f32 = 460.0;
pub const NARROW: f32 = 760.0;
const HALF: i32 = 6;
const HOMES_PER_FIX: usize = 7;
/// Kenney's straight road runs along Z; this turns it to run along X.
const ROAD_ALONG_X: f32 = FRAC_PI_2;

/// A Kenney model: its file under assets/models/, the scale that fits it to the city's tiles, the
/// centre of its footprint (some kits don't centre their models) and its height once scaled.
#[derive(Clone, Copy)]
struct Model {
    path: &'static str,
    scale: f32,
    center: Vec2,
    height: f32,
    /// How far the model reaches below its origin, before scaling (so it can stand on the ground).
    sink: f32,
}

const fn m(path: &'static str, scale: f32, cx: f32, cz: f32, height: f32) -> Model {
    Model { path, scale, center: Vec2::new(cx, cz), height: height * scale, sink: 0.0 }
}

impl Model {
    const fn sunk(mut self, sink: f32) -> Model {
        self.sink = sink;
        self
    }
}

/// What each building in the catalogue (nex_levels::city::BUILDINGS) looks like, in its order.
const CATALOGUE: [Model; 6] = [
    m("suburban/tree-large", 1.8, 0.0, 0.0, 0.77),
    m("suburban/building-type-c", 0.7, 0.0, 0.0, 1.03),
    m("commercial/building-c", 0.9, 0.0, 0.0, 0.89),
    m("industrial/windmill", 0.8, 0.0, 0.0, 1.81).sunk(0.36),
    m("industrial/water-tower", 0.8, 0.0, 0.0, 2.14),
    m("commercial/building-skyscraper-a", 0.75, 0.0, 0.0, 2.88),
];

/// Each district's square (its centre tile) and the square's name, in DISTRICTS order. Districts
/// are islands of (2 * HALF + 1) tiles, joined by bridges along the main road.
const SQUARES: [(IVec2, &str); 2] = [(IVec2::new(0, 0), "Nex Square"), (IVec2::new(15, 0), "Harbor Square")];

/// Each service's tile, the road tile in front of it and its building, in LEVELS order.
const SERVICES: [(IVec2, IVec2, Model); 10] = [
    // Old Town: Nex Bank, Spaceport, Passport Office, City Records, Clock Tower.
    (IVec2::new(-2, -1), IVec2::new(-2, 0), m("commercial/building-skyscraper-e", 0.8, 0.0, 0.0, 4.08)),
    (IVec2::new(3, 1), IVec2::new(3, 0), m("industrial/building-j", 0.85, -0.435, 0.27, 0.86)),
    (IVec2::new(1, 3), IVec2::new(0, 3), m("commercial/building-n", 0.55, 0.0, 0.0, 2.48)),
    (IVec2::new(-1, -4), IVec2::new(0, -4), m("commercial/building-k", 0.6, 0.0, 0.0, 1.47)),
    (IVec2::new(-4, 1), IVec2::new(-4, 0), m("commercial/building-skyscraper-b", 0.8, 0.0, 0.0, 4.48)),
    // Harbor: Ferry Terminal, Harbor Radio, Customs House, Fish Market, Shipyard.
    (IVec2::new(16, -5), IVec2::new(15, -5), m("commercial/building-e", 0.7, 0.0, 0.0, 0.89)),
    (IVec2::new(12, -1), IVec2::new(12, 0), m("commercial/building-skyscraper-d", 0.75, 0.0, 0.0, 5.47)),
    (IVec2::new(14, -3), IVec2::new(15, -3), m("industrial/building-o", 0.85, -0.44, 0.62, 0.92)),
    (IVec2::new(16, 4), IVec2::new(15, 4), m("industrial/building-h", 0.8, -0.58, 0.275, 0.73)),
    (IVec2::new(19, -1), IVec2::new(19, 0), m("industrial/building-m", 0.7, 0.0, 0.0, 1.52)),
];

/// The top of service `i`.
fn top(i: usize) -> Vec3 {
    tile(SERVICES[i].0) + Vec3::Y * SERVICES[i].2.height
}

/// Homes each district builds as its services are fixed: suburban houses in Old Town, town blocks in Harbor.
const HOMES: [&[Model]; 2] = [
    &[
        m("suburban/building-type-a", 0.7, 0.0, 0.0, 0.83),
        m("suburban/building-type-c", 0.7, 0.0, 0.0, 1.03),
        m("suburban/building-type-e", 0.7, 0.0, 0.0, 1.14),
        m("suburban/building-type-f", 0.65, 0.0, 0.0, 1.14),
        m("suburban/building-type-k", 0.8, 0.0, 0.0, 1.15),
    ],
    &[
        m("commercial/building-a", 0.9, 0.0, 0.0, 1.29),
        m("commercial/building-c", 0.9, 0.0, 0.0, 0.89),
        m("commercial/building-f", 0.9, 0.0, 0.0, 1.69),
        m("commercial/building-g", 0.9, 0.0, 0.0, 1.69),
    ],
];
const CONTAINERS: [Model; 2] =
    [m("industrial/shipping-container-a", 0.8, 0.0, 0.0, 0.35), m("industrial/shipping-container-b", 0.8, 0.0, 0.0, 0.35)];

/// Boats on the sea: model, where, heading, and the radius they circle at (0 stays moored).
const BOATS: [(Model, Vec3, f32, f32); 5] = [
    (m("watercraft/ship-ocean-liner-small", 0.22, 0.0, 3.04, 8.93), Vec3::new(16.0, -0.66, -8.4), FRAC_PI_2, 0.0),
    (m("watercraft/boat-fishing-small", 0.3, 0.0, 0.0, 2.6), Vec3::new(16.6, -0.66, 8.0), 0.4, 0.0),
    (m("watercraft/boat-sail-a", 0.3, 0.0, 0.1, 3.87), Vec3::new(19.0, -0.66, 9.6), 0.0, 2.2),
    (m("watercraft/boat-tug-a", 0.3, 0.0, 0.0, 2.24), Vec3::new(23.4, -0.66, -2.0), 0.0, 1.4),
    (m("watercraft/boat-sail-a", 0.3, 0.0, 0.1, 3.87), Vec3::new(-3.0, -0.66, 9.0), 0.0, 2.6),
];

/// Cars commuting back and forth along the roads (never through a square's fountain).
const CARS: [(Model, Vec3, Vec3, f32); 5] = [
    (m("cars/taxi", 0.22, 0.0, 0.0, 1.65), Vec3::new(1.0, 0.0, 0.0), Vec3::new(14.0, 0.0, 0.0), 0.0),
    (m("cars/sedan", 0.22, 0.0, 0.0, 1.45), Vec3::new(14.0, 0.0, 0.0), Vec3::new(1.0, 0.0, 0.0), 0.5),
    (m("cars/sedan", 0.22, 0.0, 0.0, 1.45), Vec3::new(0.0, 0.0, 1.0), Vec3::new(0.0, 0.0, 6.0), 0.2),
    (m("cars/taxi", 0.22, 0.0, 0.0, 1.65), Vec3::new(-6.0, 0.0, 0.0), Vec3::new(-1.0, 0.0, 0.0), 0.7),
    (m("cars/sedan", 0.22, 0.0, 0.0, 1.45), Vec3::new(15.0, 0.0, -6.0), Vec3::new(15.0, 0.0, -1.0), 0.4),
];

pub struct CityPlugin;

impl Plugin for CityPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(ClearColor(Color::srgb(0.75, 0.89, 0.95)))
            .insert_resource(GlobalAmbientLight { color: Color::srgb(1.0, 0.97, 0.92), brightness: 700.0, ..default() })
            .init_resource::<Shake>()
            .add_systems(Startup, setup)
            .add_systems(Update, (frame_camera, dispatch, packets, fade, broken_service, grow, labels, population, traffic_life, build_city, show_city));
    }
}

#[derive(Component)]
struct Plot(usize);
#[derive(Component)]
struct Built;
/// Scales a new home up from nothing to its model's scale; negative progress waits first.
#[derive(Component)]
struct Grow(f32, f32);
/// A boat bobbing at `0`, circling at radius `1` from heading `2`.
#[derive(Component)]
struct Boat(Vec3, f32, f32);
/// A car driving between two points; `2` is progress, running 0..2 (there and back).
#[derive(Component)]
struct Car(Vec3, Vec3, f32);
#[derive(Component)]
struct Packet {
    path: [Vec3; 3],
    d: f32,
    row: Option<LogRow>,
    case: usize,
}
/// Particles and rings that fade out.
#[derive(Component)]
struct Fade {
    life: f32,
    max: f32,
    vel: Vec3,
    ring: bool,
}
#[derive(Component)]
struct Smoke(f32);
#[derive(Component)]
struct Marker;
#[derive(Component)]
struct Beacon(usize);
/// A name floating over a place in the city; `Some` for services.
#[derive(Component)]
struct Tag(Vec3, Option<usize>);
#[derive(Component)]
struct PopulationText;
/// Free land and what stands on it, which a new building clears away.
#[derive(Resource)]
struct Land(HashMap<IVec2, Vec<Entity>>);
/// A building the player placed with stars, on this tile.
#[derive(Component)]
struct Placement(IVec2);
/// The build preview under the pointer.
#[derive(Component)]
struct Ghost;
#[derive(Resource, Default)]
struct Shake(f32);
#[derive(Resource)]
struct Fx {
    sphere: Handle<Mesh>,
    bit: Handle<Mesh>,
    ring: Handle<Mesh>,
    packet: Handle<StandardMaterial>,
    fail: Handle<AudioSource>,
    fixed: Handle<AudioSource>,
}

fn tile(p: IVec2) -> Vec3 {
    Vec3::new(p.x as f32, 0.0, p.y as f32)
}

fn model(assets: &AssetServer, name: &str) -> WorldAssetRoot {
    WorldAssetRoot(assets.load(GltfAssetLabel::Scene(0).from_asset(format!("models/{name}.glb"))))
}

/// Where a model goes so its footprint is centred on `at`, turned by `turn`.
fn placed(model: &Model, at: Vec3, turn: Quat) -> Transform {
    let offset = turn * Vec3::new(model.center.x, -model.sink, model.center.y) * model.scale;
    Transform::from_translation(at - offset).with_rotation(turn).with_scale(Vec3::splat(model.scale))
}

/// The district whose island holds tile `p`.
fn district_of(p: IVec2) -> Option<usize> {
    SQUARES.iter().position(|(c, _)| (p - *c).abs().max_element() <= HALF)
}

/// Roads cross each island through its square; bridges carry the east-west road between islands.
fn is_road(p: IVec2) -> bool {
    match district_of(p) {
        Some(d) => p.x == SQUARES[d].0.x || p.y == SQUARES[d].0.y,
        None => p.y == 0 && p.x > SQUARES[0].0.x && p.x < SQUARES[SQUARES.len() - 1].0.x,
    }
}

/// The square of the district service `i` belongs to.
fn square(i: usize) -> Vec3 {
    tile(SQUARES[LEVELS[i].district].0)
}

fn setup(
    mut commands: Commands,
    assets: Res<AssetServer>,
    fonts: Res<Fonts>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    commands.spawn((
        Camera3d::default(),
        // ACES needs no lookup tables, which keeps them out of the download.
        Tonemapping::AcesFitted,
        Projection::from(OrthographicProjection {
            scaling_mode: ScalingMode::FixedVertical { viewport_height: 12.0 },
            ..OrthographicProjection::default_3d()
        }),
        Transform::from_xyz(20.0, 18.0, 20.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    commands.spawn((
        DirectionalLight { illuminance: 9000.0, shadow_maps_enabled: true, ..default() },
        Transform::from_xyz(-6.0, 14.0, 8.0).looking_at(Vec3::ZERO, Vec3::Y),
        CascadeShadowConfigBuilder { num_cascades: 1, maximum_distance: 80.0, ..default() }.build(),
    ));

    assert_eq!(SERVICES.len(), LEVELS.len(), "every level needs a service on the map");
    assert_eq!(SQUARES.len(), DISTRICTS.len(), "every district needs an island");

    // The islands: earth and a sandy rim under each district's tiles, in one sea.
    let mut slab = |size: Vec3, at: Vec3, color: Color| {
        commands.spawn((
            Mesh3d(meshes.add(Cuboid::from_size(size))),
            MeshMaterial3d(materials.add(StandardMaterial { base_color: color, perceptual_roughness: 0.9, ..default() })),
            Transform::from_translation(at),
        ));
    };
    let side = (2 * HALF + 1) as f32;
    for (c, _) in SQUARES {
        slab(Vec3::new(side, 0.6, side), tile(c) - Vec3::Y * 0.3, Color::srgb(0.55, 0.4, 0.27));
        slab(Vec3::new(side + 0.8, 0.3, side + 0.8), tile(c) - Vec3::Y * 0.45, Color::srgb(0.92, 0.85, 0.64));
    }
    slab(Vec3::new(400.0, 0.1, 400.0), Vec3::new(0.0, -0.62, 0.0), Color::srgb(0.29, 0.62, 0.78));

    // Every tile of every island, plus the bridges between them.
    let mut tiles: Vec<IVec2> = vec![];
    for (c, _) in SQUARES {
        for x in -HALF..=HALF {
            for z in -HALF..=HALF {
                tiles.push(c + IVec2::new(x, z));
            }
        }
    }
    let bridges = (SQUARES[0].0.x..SQUARES[SQUARES.len() - 1].0.x).map(|x| IVec2::new(x, 0)).filter(|p| district_of(*p).is_none());

    // Plots for homes: tiles beside a road. Each fix builds the plots of its district nearest its service.
    let services: Vec<IVec2> = SERVICES.iter().map(|s| s.0).collect();
    let mut plots: Vec<IVec2> = tiles
        .iter()
        .copied()
        .filter(|&p| {
            let beside_road = [IVec2::X, IVec2::NEG_X, IVec2::Y, IVec2::NEG_Y].iter().any(|d| district_of(p + *d).is_some() && is_road(p + *d));
            !is_road(p) && beside_road && !services.contains(&p)
        })
        .collect();
    let all_plots = plots.clone();
    let mut groups: Vec<(IVec2, usize)> = vec![];
    for (lvl, s) in services.iter().enumerate() {
        let district = district_of(*s);
        plots.sort_by_key(|p| (district_of(*p) == district, std::cmp::Reverse((*p - *s).length_squared())));
        for _ in 0..HOMES_PER_FIX {
            match plots.last() {
                Some(p) if district_of(*p) == district => groups.push((plots.pop().unwrap(), lvl)),
                _ => break,
            }
        }
    }

    // Free land: tiles the player may build on, and what stands there now (trees, a container).
    let mut land: HashMap<IVec2, Vec<Entity>> = HashMap::new();
    let mut seed = 7u32;
    let mut rand = move || {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (seed >> 8) as f32 / (1 << 24) as f32
    };
    for p in tiles.iter().copied().chain(bridges) {
        {
            let at = Transform::from_translation(tile(p));
            if SQUARES.iter().any(|(c, _)| *c == p) {
                commands.spawn((model(&assets, "pavement-fountain"), at));
            } else if is_road(p) {
                let name = if (p.x + p.y).abs() % 3 == 0 { "road-straight-lightposts" } else { "road-straight" };
                let turn = if p.y == 0 { ROAD_ALONG_X } else { 0.0 };
                commands.spawn((model(&assets, name), at.with_rotation(Quat::from_rotation_y(turn))));
            } else if let Some((_, lvl)) = groups.iter().find(|g| g.0 == p) {
                commands.spawn((model(&assets, "grass"), at, Plot(*lvl)));
            } else if services.contains(&p) || all_plots.contains(&p) {
                commands.spawn((model(&assets, "grass"), at));
            } else {
                let (roll, turn) = (rand(), Quat::from_rotation_y((rand() * 4.0).floor() * FRAC_PI_2));
                // Harbor's spare land is a container yard; Old Town's is parkland.
                // This is free land the player can build on; remember what stands on it.
                if district_of(p) == Some(1) && roll < 0.14 {
                    let ground = commands.spawn((model(&assets, "grass"), at)).id();
                    let c = &CONTAINERS[(roll * 100.0) as usize % CONTAINERS.len()];
                    let box_ = commands.spawn((model(&assets, c.path), placed(c, tile(p) + Vec3::Y * 0.05, turn))).id();
                    land.insert(p, vec![ground, box_]);
                    continue;
                }
                let name = if roll < 0.12 { "grass-trees-tall" } else if roll < 0.32 { "grass-trees" } else { "grass" };
                let ground = commands.spawn((model(&assets, name), at.with_rotation(turn))).id();
                land.insert(p, if name == "grass" { vec![] } else { vec![ground] });
            }
        }
    }

    let sphere = meshes.add(Sphere::new(1.0).mesh().ico(2).unwrap());
    for (i, (p, road, building)) in SERVICES.iter().enumerate() {
        let facing = (*road - *p).as_vec2();
        let turn = Quat::from_rotation_y(facing.x.atan2(facing.y));
        commands.spawn((model(&assets, building.path), placed(building, tile(*p), turn)));
        commands.spawn((
            Mesh3d(sphere.clone()),
            MeshMaterial3d(materials.add(StandardMaterial {
                base_color: Color::srgb(0.24, 0.86, 0.52),
                emissive: LinearRgba::rgb(0.5, 3.0, 1.2),
                ..default()
            })),
            Transform::from_translation(top(i) + Vec3::Y * 0.25).with_scale(Vec3::splat(0.14)),
            Beacon(i),
        ));
        tag(&mut commands, &fonts, LEVELS[i].title, top(i) + Vec3::Y * 0.5, Some(i));
    }
    for (c, name) in SQUARES {
        tag(&mut commands, &fonts, name, tile(c) + Vec3::Y * 0.8, None);
    }
    for (boat, at, heading, radius) in BOATS {
        commands.spawn((model(&assets, boat.path), placed(&boat, at, Quat::from_rotation_y(heading)), Boat(at, radius, heading)));
    }
    for (car, from, to, start) in CARS.iter() {
        commands.spawn((model(&assets, car.path), placed(car, *from, Quat::IDENTITY), Car(*from, *to, *start)));
    }

    commands.spawn((
        Mesh3d(meshes.add(Cone { radius: 0.22, height: 0.45 })),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: Color::srgb(1.0, 0.55, 0.1),
            emissive: LinearRgba::rgb(1.5, 0.6, 0.0),
            ..default()
        })),
        Transform::default(),
        Marker,
    ));
    for i in 0..9 {
        commands.spawn((
            Mesh3d(sphere.clone()),
            MeshMaterial3d(materials.add(StandardMaterial {
                base_color: Color::srgba(0.25, 0.26, 0.28, 0.6),
                alpha_mode: AlphaMode::Blend,
                ..default()
            })),
            Transform::default(),
            Smoke(i as f32 / 9.0),
        ));
    }

    commands.spawn((
        Node {
            position_type: PositionType::Absolute,
            left: px(12),
            top: px(10),
            padding: UiRect::axes(px(10), px(6)),
            border_radius: BorderRadius::all(px(10)),
            flex_direction: FlexDirection::Column,
            ..default()
        },
        BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.72)),
        children![
            (Text::new("NEX"), fonts.title(34.0), TextColor(Color::srgb(0.12, 0.16, 0.24))),
            (Text::new(""), fonts.body(14.0), TextColor(Color::srgb(0.2, 0.24, 0.32)), Node::default(), PopulationText),
        ],
    ));

    commands.insert_resource(Land(land));
    commands.spawn((
        Mesh3d(meshes.add(Cuboid::new(0.96, 0.04, 0.96))),
        MeshMaterial3d(materials.add(StandardMaterial { base_color: Color::srgba(0.2, 0.9, 0.4, 0.55), unlit: true, alpha_mode: AlphaMode::Blend, ..default() })),
        Transform::default(),
        Visibility::Hidden,
        Ghost,
    ));
    commands.insert_resource(Fx {
        sphere: sphere.clone(),
        bit: meshes.add(Cuboid::from_length(0.08)),
        ring: meshes.add(Annulus::new(0.55, 0.7)),
        packet: materials.add(StandardMaterial {
            base_color: Color::srgb(0.85, 0.97, 1.0),
            emissive: LinearRgba::rgb(0.8, 3.5, 4.5),
            ..default()
        }),
        fail: assets.load("sounds/fail.ogg"),
        fixed: assets.load("sounds/fixed.ogg"),
    });
}

fn tag(commands: &mut Commands, fonts: &Fonts, text: &str, at: Vec3, service: Option<usize>) {
    commands.spawn((
        Node {
            position_type: PositionType::Absolute,
            padding: UiRect::axes(px(8), px(4)),
            border_radius: BorderRadius::MAX,
            ..default()
        },
        BackgroundColor(Color::srgba(0.08, 0.1, 0.14, 0.75)),
        Tag(at, service),
        children![(Text::new(text), fonts.bold(12.0), TextColor(Color::WHITE))],
    ));
}

/// Keeps the city framed beside (wide) or above (narrow) the panel, focused on the shift.
fn frame_camera(
    time: Res<Time>,
    game: Res<Game>,
    mut shake: ResMut<Shake>,
    window: Query<&Window, With<PrimaryWindow>>,
    mut camera: Query<(&mut Transform, &mut Projection), With<Camera3d>>,
    mut focus: Local<Vec3>,
) {
    let (Ok(window), Ok((mut transform, mut projection))) = (window.single(), camera.single_mut()) else { return };
    let (w, h) = (window.width().max(1.0), window.height().max(1.0));
    let (area, center) = if w >= NARROW {
        (Vec2::new(w - PANEL_WIDTH, h), Vec2::new((w - PANEL_WIDTH) / 2.0 / w, 0.5))
    } else {
        (Vec2::new(w, h * 0.42), Vec2::new(0.5, 0.79))
    };
    if let Projection::Orthographic(ortho) = &mut *projection {
        let (span_w, span_h) = if w >= NARROW { (15.0, 10.0) } else { (12.0, 8.0) };
        let units_per_px = (span_w / area.x).max(span_h / area.y);
        ortho.scaling_mode = ScalingMode::FixedVertical { viewport_height: h * units_per_px };
        ortho.viewport_origin = center;
    }
    let dt = time.delta_secs();
    let square = square(game.lvl);
    *focus = focus.lerp(square + (tile(SERVICES[game.lvl].0) - square) * 0.35, 1.0 - (-dt * 3.0).exp());
    let t = time.elapsed_secs();
    let jolt = Vec3::new((t * 91.0).sin(), (t * 77.0).sin(), (t * 83.0).cos()) * shake.0 * 0.25;
    shake.0 = (shake.0 - dt * 1.5).max(0.0);
    *transform = Transform::from_translation(*focus + jolt + Vec3::new(20.0, 18.0, 20.0)).looking_at(*focus + jolt, Vec3::Y);
}

fn dispatch(mut commands: Commands, mut sent: MessageReader<Dispatch>, game: Res<Game>, fx: Res<Fx>) {
    for Dispatch(row, case) in sent.read() {
        let (service, road, _) = SERVICES[game.lvl];
        let (s, r) = (tile(service), tile(road));
        let lift = Vec3::Y * 0.25;
        let start = square(game.lvl) + lift;
        commands.spawn((
            Mesh3d(fx.sphere.clone()),
            MeshMaterial3d(fx.packet.clone()),
            Transform::from_translation(start).with_scale(Vec3::splat(0.12)),
            Packet { path: [start, r + lift, r.lerp(s, 0.5) + lift], d: 0.0, row: Some(row.clone()), case: *case },
        ));
    }
}

/// Moves requests along the road; on arrival they are scored, with a ring, sparks and a jolt on failure.
fn packets(
    mut commands: Commands,
    time: Res<Time>,
    fx: Res<Fx>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut shake: ResMut<Shake>,
    mut out: MessageWriter<Arrived>,
    mut q: Query<(Entity, &mut Packet, &mut Transform)>,
) {
    for (e, mut p, mut t) in &mut q {
        p.d += time.delta_secs() * 6.0;
        let (a, b) = (p.path[0].distance(p.path[1]), p.path[1].distance(p.path[2]));
        let at = if p.d < a {
            p.path[0].lerp(p.path[1], p.d / a)
        } else if p.d < a + b {
            p.path[1].lerp(p.path[2], (p.d - a) / b)
        } else {
            commands.entity(e).despawn();
            let row = p.row.take().unwrap();
            let ok = row.outcome.ok;
            let end = p.path[2].with_y(0.08);
            let color = if ok { Color::srgb(0.24, 0.86, 0.52) } else { Color::srgb(1.0, 0.3, 0.24) };
            commands.spawn((
                Mesh3d(fx.ring.clone()),
                MeshMaterial3d(materials.add(StandardMaterial { base_color: color, unlit: true, alpha_mode: AlphaMode::Blend, ..default() })),
                Transform::from_translation(end).with_rotation(Quat::from_rotation_x(-FRAC_PI_2)),
                Fade { life: 0.7, max: 0.7, vel: Vec3::ZERO, ring: true },
            ));
            if !ok {
                shake.0 = 0.6;
                commands.spawn((AudioPlayer::new(fx.fail.clone()), PlaybackSettings::DESPAWN));
                for i in 0..16 {
                    let a = i as f32 * 2.4;
                    let color = [Color::srgb(1.0, 0.3, 0.24), Color::srgb(1.0, 0.62, 0.1), Color::srgb(1.0, 0.82, 0.25)][i % 3];
                    commands.spawn((
                        Mesh3d(fx.bit.clone()),
                        MeshMaterial3d(materials.add(StandardMaterial { base_color: color, unlit: true, alpha_mode: AlphaMode::Blend, ..default() })),
                        Transform::from_translation(end + Vec3::Y * 0.3),
                        Fade { life: 1.0, max: 1.0, vel: Vec3::new(a.cos() * 1.2, 2.5 + (i % 4) as f32 * 0.4, a.sin() * 1.2), ring: false },
                    ));
                }
            }
            out.write(Arrived(row, p.case));
            continue;
        };
        t.translation = at + Vec3::Y * (p.d * 2.0).sin().abs() * 0.15;
    }
}

fn fade(
    mut commands: Commands,
    time: Res<Time>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut q: Query<(Entity, &mut Fade, &mut Transform, &MeshMaterial3d<StandardMaterial>)>,
) {
    let dt = time.delta_secs();
    for (e, mut f, mut t, mat) in &mut q {
        f.life -= dt;
        if f.life <= 0.0 {
            commands.entity(e).despawn();
            continue;
        }
        let k = f.life / f.max;
        if let Some(mut m) = materials.get_mut(&mat.0) {
            m.base_color.set_alpha(k);
        }
        if f.ring {
            t.scale = Vec3::splat(1.0 + (1.0 - k) * 0.8);
        } else {
            f.vel.y -= 9.0 * dt;
            t.translation += f.vel * dt;
            t.rotate_y(dt * 6.0);
        }
    }
}

/// Smoke and a bobbing marker over the service on shift until it is fixed; beacons on fixed ones.
fn broken_service(
    time: Res<Time>,
    game: Res<Game>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut marker: Query<(&mut Transform, &mut Visibility), (With<Marker>, Without<Smoke>)>,
    mut smoke: Query<(&mut Smoke, &mut Transform, &mut Visibility, &MeshMaterial3d<StandardMaterial>), Without<Marker>>,
    mut beacons: Query<(&Beacon, &mut Visibility), (Without<Marker>, Without<Smoke>)>,
) {
    let (t, dt) = (time.elapsed_secs(), time.delta_secs());
    let broken = game.phase != Phase::Won;
    let base = top(game.lvl);
    let shown = if broken { Visibility::Inherited } else { Visibility::Hidden };
    if let Ok((mut m, mut vis)) = marker.single_mut() {
        *vis = shown;
        m.translation = base + Vec3::Y * (0.75 + (t * 3.0).sin() * 0.12);
        m.rotation = Quat::from_rotation_y(t * 1.5) * Quat::from_rotation_x(PI);
    }
    for (mut s, mut tr, mut vis, mat) in &mut smoke {
        s.0 = (s.0 + dt * 0.35) % 1.0;
        *vis = shown;
        let p = s.0;
        tr.translation = base + Vec3::new(0.15 + p * 0.5 + (p * 9.0).sin() * 0.1, p * 1.6, (p * 7.0).cos() * 0.1);
        tr.scale = Vec3::splat(0.12 + p * 0.3);
        if let Some(mut m) = materials.get_mut(&mat.0) {
            m.base_color.set_alpha(0.65 * (1.0 - p));
        }
    }
    for (b, mut vis) in &mut beacons {
        *vis = if game.stars[b.0] > 0 { Visibility::Inherited } else { Visibility::Hidden };
    }
}

/// Builds homes on the plots of every fixed service; new ones pop up one after another.
fn grow(
    mut commands: Commands,
    time: Res<Time>,
    game: Res<Game>,
    assets: Res<AssetServer>,
    fx: Res<Fx>,
    plots: Query<(Entity, &Plot, &Transform), Without<Built>>,
    mut growing: Query<(Entity, &mut Grow, &mut Transform), Without<Plot>>,
    mut loaded: Local<bool>,
) {
    if game.is_changed() {
        let mut n = 0;
        for (e, plot, at) in &plots {
            if game.stars[plot.0] == 0 {
                continue;
            }
            let pick = (at.translation.x * 7.0 + at.translation.z * 13.0).abs() as usize;
            let homes = HOMES[LEVELS[plot.0].district];
            let home = &homes[pick % homes.len()];
            let start = if *loaded { -0.25 * n as f32 - 0.6 } else { 1.0 };
            let mut t = placed(home, at.translation, Quat::from_rotation_y((pick % 4) as f32 * FRAC_PI_2));
            t.scale = Vec3::splat((start.clamp(0.0, 1.0) * home.scale).max(0.001));
            commands.entity(e).insert(Built);
            commands.spawn((model(&assets, home.path), t, Grow(start, home.scale)));
            n += 1;
        }
        if n > 0 && *loaded {
            commands.spawn((AudioPlayer::new(fx.fixed.clone()), PlaybackSettings::DESPAWN));
        }
        *loaded = true;
    }
    for (e, mut g, mut t) in &mut growing {
        g.0 += time.delta_secs() * 2.5;
        let k = g.0.clamp(0.0, 1.0);
        // Overshoot a little, then settle.
        t.scale = Vec3::splat((k * (1.0 + 0.3 * (k * PI).sin()) * g.1).max(0.001));
        if g.0 >= 1.0 {
            t.scale = Vec3::splat(g.1);
            commands.entity(e).remove::<Grow>();
        }
    }
}

fn labels(
    game: Res<Game>,
    window: Query<&Window, With<PrimaryWindow>>,
    camera: Query<(&Camera, &GlobalTransform), With<Camera3d>>,
    mut tags: Query<(&Tag, &mut Node, &ComputedNode, &mut BackgroundColor, &Children)>,
    mut texts: Query<&mut Text>,
) {
    let (Ok((camera, at)), Ok(window)) = (camera.single(), window.single()) else { return };
    // Small screens show only the service on shift.
    let narrow = window.width() < NARROW;
    for (tag, mut node, computed, mut bg, children) in &mut tags {
        let display = if narrow && tag.1 != Some(game.lvl) { Display::None } else { Display::Flex };
        if node.display != display {
            node.display = display;
        }
        let lift = if tag.1 == Some(game.lvl) && game.phase != Phase::Won { 1.0 } else { 0.0 };
        if let Ok(p) = camera.world_to_viewport(at, tag.0 + Vec3::Y * lift) {
            let size = computed.size() * computed.inverse_scale_factor();
            node.left = px(p.x - size.x / 2.0);
            node.top = px(p.y - size.y);
        }
        let Some(i) = tag.1 else { continue };
        let (prefix, color) = if i == game.lvl && game.phase != Phase::Won {
            ("⚠ ", Color::srgb(0.88, 0.34, 0.12))
        } else if game.stars[i] > 0 {
            ("✓ ", Color::srgb(0.12, 0.54, 0.3))
        } else if DISTRICTS[LEVELS[i].district].pro && !game.pro {
            ("Pro · ", Color::srgba(0.3, 0.2, 0.55, 0.8))
        } else {
            ("", Color::srgba(0.08, 0.1, 0.14, 0.75))
        };
        bg.0 = color;
        if let Ok(mut text) = texts.get_mut(children[0]) {
            let want = format!("{prefix}{}", LEVELS[i].title);
            if text.0 != want {
                text.0 = want;
            }
        }
    }
}

fn population(
    game: Res<Game>,
    built: Query<(), With<Built>>,
    window: Query<&Window, With<PrimaryWindow>>,
    mut text: Query<(&mut Text, &mut Node), With<PopulationText>>,
) {
    if let (Ok((mut t, mut node)), Ok(window)) = (text.single_mut(), window.single()) {
        let display = if window.width() < NARROW { Display::None } else { Display::Flex };
        if node.display != display {
            node.display = display;
        }
        let district = DISTRICTS[game.level().district].name;
        let people = 120 + built.iter().count() as u32 * 40 + nex_levels::city::people(&game.city);
        let want = format!("City of Nex · {district} · population {people}");
        if t.0 != want {
            t.0 = want;
        }
    }
}

/// Boats bob and some circle; cars drive to the end of their road and back, keeping to the right.
fn traffic_life(time: Res<Time>, mut boats: Query<(&Boat, &mut Transform), Without<Car>>, mut cars: Query<(&mut Car, &mut Transform), Without<Boat>>) {
    let (t, dt) = (time.elapsed_secs(), time.delta_secs());
    for (Boat(at, radius, heading), mut tr) in &mut boats {
        let angle = t * 0.12 + heading;
        let center = at + Vec3::new(angle.cos(), 0.0, angle.sin()) * *radius;
        tr.translation.x = center.x;
        tr.translation.z = center.z;
        tr.translation.y = at.y + (t * 1.6 + at.x).sin() * 0.03;
        let yaw = if *radius > 0.0 { -angle } else { *heading };
        tr.rotation = Quat::from_rotation_y(yaw) * Quat::from_rotation_z((t * 1.3 + at.z).sin() * 0.04);
    }
    for (mut car, mut tr) in &mut cars {
        let length = car.0.distance(car.1).max(0.1);
        car.2 = (car.2 + dt * 1.2 / length) % 2.0;
        let (from, to, k) = if car.2 < 1.0 { (car.0, car.1, car.2) } else { (car.1, car.0, car.2 - 1.0) };
        let dir = (to - from).normalize_or_zero();
        let right = Vec3::new(-dir.z, 0.0, dir.x) * 0.18;
        tr.translation = from.lerp(to, k) + right + Vec3::Y * 0.11;
        tr.rotation = Quat::from_rotation_y(dir.x.atan2(dir.z));
    }
}

/// The tile under the pointer, if the pointer is over the city rather than the panel.
fn pointed_tile(window: &Window, camera: &Camera, at: &GlobalTransform, touches: &Touches) -> Option<(IVec2, bool)> {
    let touch = touches.iter_just_pressed().next().map(|t| t.position());
    let pos = touch.or(window.cursor_position())?;
    let over_panel = if window.width() >= NARROW { pos.x > window.width() - PANEL_WIDTH } else { pos.y > window.height() * 0.42 };
    if over_panel {
        return None;
    }
    let ray = camera.viewport_to_world(at, pos).ok()?;
    let t = -ray.origin.y / ray.direction.y;
    let hit = ray.origin + *ray.direction * t;
    Some((IVec2::new(hit.x.round() as i32, hit.z.round() as i32), touch.is_some()))
}

/// Build mode: a ghost tile follows the pointer, green where the tool can act; a click acts.
fn build_city(
    mut game: ResMut<Game>,
    land: Res<Land>,
    buttons: Res<ButtonInput<MouseButton>>,
    touches: Res<Touches>,
    window: Query<&Window, With<PrimaryWindow>>,
    camera: Query<(&Camera, &GlobalTransform), With<Camera3d>>,
    mut ghost: Query<(&mut Transform, &mut Visibility, &MeshMaterial3d<StandardMaterial>), With<Ghost>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut commands: Commands,
    assets: Res<AssetServer>,
) {
    let (Ok(window), Ok((camera, at)), Ok((mut tr, mut vis, mat))) = (window.single(), camera.single(), ghost.single_mut()) else { return };
    let pointed = if game.building { pointed_tile(window, camera, at, &touches) } else { None };
    let Some((p, touched)) = pointed else {
        *vis = Visibility::Hidden;
        return;
    };
    let unlocked = district_of(p).is_some_and(|d| !DISTRICTS[d].pro || game.pro);
    let occupied = game.city.iter().position(|c| c.x == p.x && c.z == p.y);
    let ok = match game.tool {
        Tool::Place(b) => land.0.contains_key(&p) && unlocked && occupied.is_none() && BUILDINGS[b].cost <= game.stars_left(),
        Tool::Remove => occupied.is_some(),
    };
    *vis = if land.0.contains_key(&p) || occupied.is_some() { Visibility::Inherited } else { Visibility::Hidden };
    tr.translation = tile(p) + Vec3::Y * 0.08;
    if let Some(mut m) = materials.get_mut(&mat.0) {
        m.base_color = if ok { Color::srgba(0.2, 0.9, 0.4, 0.55) } else { Color::srgba(0.95, 0.25, 0.2, 0.5) };
    }
    if !(ok && (touched || buttons.just_pressed(MouseButton::Left))) {
        return;
    }
    match (game.tool, occupied) {
        (Tool::Place(b), _) => game.city.push(Placed { x: p.x, z: p.y, building: b }),
        (Tool::Remove, Some(i)) => {
            game.city.remove(i);
        }
        _ => return,
    }
    game.save();
    commands.spawn((AudioPlayer::new(assets.load("sounds/deploy.ogg")), PlaybackSettings::DESPAWN));
}

/// Keeps the placed buildings in the world matching the saved city.
fn show_city(
    game: Res<Game>,
    mut land: ResMut<Land>,
    built: Query<(Entity, &Placement)>,
    mut commands: Commands,
    assets: Res<AssetServer>,
) {
    if !game.is_changed() {
        return;
    }
    for (e, Placement(p)) in &built {
        if !game.city.iter().any(|c| c.x == p.x && c.z == p.y) {
            commands.entity(e).despawn();
        }
    }
    for c in &game.city {
        let p = IVec2::new(c.x, c.z);
        if built.iter().any(|(_, Placement(q))| *q == p) {
            continue;
        }
        // Clear the trees or container, then build facing the district's nearest road.
        if let Some(things) = land.0.get_mut(&p)
            && !things.is_empty()
        {
            for e in things.drain(..) {
                commands.entity(e).despawn();
            }
            commands.spawn((model(&assets, "grass"), Transform::from_translation(tile(p))));
        }
        let square = district_of(p).map(|d| SQUARES[d].0).unwrap_or(IVec2::ZERO);
        let d = square - p;
        let facing = if d.x.abs() < d.y.abs() { Vec2::new(d.x.signum() as f32, 0.0) } else { Vec2::new(0.0, d.y.signum() as f32) };
        let turn = Quat::from_rotation_y(facing.x.atan2(facing.y));
        let look = &CATALOGUE[c.building];
        commands.spawn((model(&assets, look.path), placed(look, tile(p), turn), Placement(p)));
    }
}
