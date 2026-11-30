//! The engineer's panel: the spec, the live Rust code, the traffic log and the shift's story.
//! It is rebuilt whenever the game changes, which is a few times a second at most.

use crate::{
    Act, Game, Phase, Tool,
    city::{NARROW, PANEL_WIDTH},
};
use bevy::{
    input::mouse::{MouseScrollUnit, MouseWheel},
    picking::hover::Hovered,
    prelude::*,
    ui_widgets::Button,
    window::PrimaryWindow,
};
use nex_levels::{DISTRICTS, LEVELS, Line, city::BUILDINGS};

const INK: Color = Color::srgb(0.11, 0.106, 0.098);
const MUTED: Color = Color::srgb(0.42, 0.4, 0.38);
const LINE: Color = Color::srgb(0.886, 0.867, 0.84);
const ACCENT: Color = Color::srgb(0.227, 0.357, 0.851);
const OK: Color = Color::srgb(0.12, 0.54, 0.3);
const BAD: Color = Color::srgb(0.78, 0.22, 0.18);
const GOLD: Color = Color::srgb(0.88, 0.66, 0.0);
const PAPER: Color = Color::WHITE;
const CODE_BG: Color = Color::srgb(0.98, 0.973, 0.96);
const PICK: Color = Color::srgb(0.91, 0.93, 1.0);

#[derive(Resource)]
pub struct Fonts {
    body: Handle<Font>,
    bold: Handle<Font>,
    title: Handle<Font>,
}

impl FromWorld for Fonts {
    fn from_world(world: &mut World) -> Self {
        let assets = world.resource::<AssetServer>();
        Fonts {
            body: assets.load("fonts/Inter_400Regular.ttf"),
            bold: assets.load("fonts/Inter_600SemiBold.ttf"),
            title: assets.load("fonts/lilita_one_regular.ttf"),
        }
    }
}

impl Fonts {
    fn with(font: &Handle<Font>, size: f32) -> TextFont {
        TextFont { font: font.clone().into(), font_size: FontSize::Px(size), ..default() }
    }
    pub fn body(&self, size: f32) -> TextFont {
        Self::with(&self.body, size)
    }
    pub fn bold(&self, size: f32) -> TextFont {
        Self::with(&self.bold, size)
    }
    pub fn title(&self, size: f32) -> TextFont {
        Self::with(&self.title, size)
    }
    /// Bevy's built-in monospace font: Rust code is plain ASCII.
    fn code(size: f32) -> TextFont {
        TextFont { font_size: FontSize::Px(size), ..default() }
    }
}

pub struct PanelPlugin;

impl Plugin for PanelPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Fonts>()
            .add_systems(Startup, spawn)
            .add_systems(Update, (layout, redraw, hover, scroll));
    }
}

#[derive(Component)]
struct Panel;
/// A button's resting colour, darkened on hover.
#[derive(Component)]
struct Tint(Color);

fn spawn(mut commands: Commands) {
    commands.spawn((
        Node {
            position_type: PositionType::Absolute,
            flex_direction: FlexDirection::Column,
            padding: UiRect::all(px(16)),
            row_gap: px(14),
            overflow: Overflow::scroll_y(),
            ..default()
        },
        BackgroundColor(PAPER),
        ScrollPosition::default(),
        Panel,
    ));
}

/// Beside the city on wide screens, below it on narrow ones.
fn layout(window: Query<&Window, With<PrimaryWindow>>, mut panel: Query<&mut Node, With<Panel>>) {
    let (Ok(window), Ok(mut node)) = (window.single(), panel.single_mut()) else { return };
    let wide = window.width() >= NARROW;
    let (width, height, top) = if wide { (px(PANEL_WIDTH), percent(100), px(0)) } else { (percent(100), percent(58), percent(42)) };
    if node.width != width || node.height != height || node.top != top {
        node.width = width;
        node.height = height;
        node.top = top;
        node.right = px(0);
    }
}

fn redraw(mut commands: Commands, game: Res<Game>, fonts: Res<Fonts>, panel: Query<Entity, With<Panel>>) {
    if !game.is_changed() {
        return;
    }
    let Ok(panel) = panel.single() else { return };
    commands.entity(panel).despawn_children().with_children(|p| build(p, &game, &fonts));
}

fn caption(p: &mut ChildSpawnerCommands, fonts: &Fonts, text: &str) {
    p.spawn((Text::new(text), fonts.bold(12.0), TextColor(MUTED)));
}

fn button(p: &mut ChildSpawnerCommands, fonts: &Fonts, act: Act, label: &str, primary: bool) {
    let (bg, fg) = if primary { (ACCENT, Color::WHITE) } else { (PAPER, INK) };
    p.spawn((
        Button,
        Hovered::default(),
        act,
        Node {
            padding: UiRect::axes(px(16), px(9)),
            border: UiRect::all(px(1)),
            border_radius: BorderRadius::all(px(8)),
            align_self: AlignSelf::FlexStart,
            ..default()
        },
        BorderColor::all(if primary { ACCENT } else { LINE }),
        BackgroundColor(bg),
        Tint(bg),
        children![(Text::new(label), fonts.bold(15.0), TextColor(fg))],
    ));
}

fn meter(p: &mut ChildSpawnerCommands, fonts: &Fonts, label: &str, value: String, fill: f32, color: Color) {
    p.spawn(Node { flex_grow: 1.0, flex_direction: FlexDirection::Column, row_gap: px(4), ..default() }).with_children(|m| {
        m.spawn(Node { justify_content: JustifyContent::SpaceBetween, ..default() }).with_children(|r| {
            r.spawn((Text::new(label), fonts.body(13.0), TextColor(MUTED)));
            r.spawn((Text::new(value), fonts.body(13.0), TextColor(MUTED)));
        });
        m.spawn((
            Node { height: px(10), border_radius: BorderRadius::all(px(5)), overflow: Overflow::clip(), ..default() },
            BackgroundColor(LINE),
            children![(Node { width: percent(fill * 100.0), height: percent(100), ..default() }, BackgroundColor(color))],
        ));
    });
}

fn build(p: &mut ChildSpawnerCommands, game: &Game, fonts: &Fonts) {
    if game.building {
        return build_mode(p, game, fonts);
    }
    let level = game.level();
    let n = level.cases.len();
    let verified = game.verified.iter().filter(|&&v| v).count();

    let district = &DISTRICTS[level.district];
    let in_district: Vec<usize> = (0..LEVELS.len()).filter(|&i| LEVELS[i].district == level.district).collect();
    let shift = in_district.iter().position(|&i| i == game.lvl).unwrap_or(0) + 1;
    p.spawn(Node { justify_content: JustifyContent::SpaceBetween, align_items: AlignItems::FlexStart, ..default() }).with_children(|row| {
        row.spawn(Node { flex_direction: FlexDirection::Column, row_gap: px(2), ..default() }).with_children(|h| {
            h.spawn((Text::new(format!("Shift {shift}/{} · {}", in_district.len(), level.title)), fonts.bold(18.0), TextColor(INK)));
            let kind = if district.pro { "Pro district" } else { "free district" };
            h.spawn((Text::new(format!("{} · {kind}", district.name)), fonts.body(13.0), TextColor(MUTED)));
        });
        row.spawn(Node { column_gap: px(8), ..default() }).with_children(|b| {
            if !matches!(game.phase, Phase::Live | Phase::Paused) {
                button(b, fonts, Act::Build, &format!("Build · ★{}", game.stars_left()), false);
            }
            button(b, fonts, Act::Account, if game.signed_in { "Account" } else { "Sign in" }, false);
        });
    });
    p.spawn(Node { column_gap: px(14), align_items: AlignItems::Center, ..default() }).with_children(|r| {
        let trust = game.trust as f32 / 100.0;
        meter(r, fonts, "City trust", game.trust.to_string(), trust, if game.trust > 50 { OK } else { BAD });
        meter(r, fonts, "Verified", format!("{verified}/{n}"), verified as f32 / n as f32, ACCENT);
        if matches!(game.phase, Phase::Live | Phase::Paused) {
            button(r, fonts, Act::Pause, if game.phase == Phase::Paused { "Resume" } else { "Pause" }, false);
        }
    });

    p.spawn(Node { flex_direction: FlexDirection::Column, row_gap: px(6), ..default() }).with_children(|s| {
        caption(s, fonts, "WHAT THIS SERVICE MUST DO");
        s.spawn((Text::new(level.spec), fonts.body(17.0), TextColor(INK)));
    });

    p.spawn(Node { flex_direction: FlexDirection::Column, row_gap: px(6), ..default() }).with_children(|s| {
        caption(s, fonts, "LIVE CODE · RUST");
        s.spawn((
            Node {
                flex_direction: FlexDirection::Column,
                padding: UiRect::vertical(px(8)),
                border: UiRect::all(px(1)),
                border_radius: BorderRadius::all(px(8)),
                ..default()
            },
            BackgroundColor(CODE_BG),
            BorderColor::all(LINE),
        ))
        .with_children(|code| {
            for (i, line) in level.lines.iter().enumerate() {
                match line {
                    Line::Fixed(text) => {
                        code.spawn((Node { padding: UiRect::axes(px(15), px(3)), ..default() }, children![(Text::new(*text), Fonts::code(14.0), TextColor(INK))]));
                    }
                    Line::Choice(options) => {
                        let open = game.open == Some(i);
                        let bg = if open { PICK } else { CODE_BG };
                        code.spawn((
                            Button,
                            Hovered::default(),
                            Act::Line(i),
                            Node {
                                padding: UiRect::new(px(12), px(12), px(3), px(3)),
                                border: UiRect::left(px(3)),
                                justify_content: JustifyContent::SpaceBetween,
                                align_items: AlignItems::Center,
                                column_gap: px(8),
                                ..default()
                            },
                            BorderColor::all(ACCENT),
                            BackgroundColor(bg),
                            Tint(bg),
                            children![
                                (Text::new(options[game.picks[i]]), Fonts::code(14.0), TextColor(INK)),
                                (Text::new(if open { "close" } else { "change" }), fonts.bold(11.0), TextColor(ACCENT)),
                            ],
                        ));
                        if open {
                            for (j, option) in options.iter().enumerate() {
                                code.spawn((
                                    Button,
                                    Hovered::default(),
                                    Act::Pick(i, j),
                                    Node {
                                        margin: UiRect::new(px(24), px(12), px(2), px(2)),
                                        padding: UiRect::axes(px(10), px(5)),
                                        border: UiRect::all(px(1)),
                                        border_radius: BorderRadius::all(px(6)),
                                        ..default()
                                    },
                                    BorderColor::all(if j == game.picks[i] { ACCENT } else { LINE }),
                                    BackgroundColor(PAPER),
                                    Tint(PAPER),
                                    children![(Text::new(option.trim()), Fonts::code(14.0), TextColor(INK))],
                                ));
                            }
                        }
                    }
                }
            }
        });
        s.spawn((Text::new("Lines marked \"change\" can be swapped. Your pick deploys instantly."), fonts.body(13.0), TextColor(MUTED)));
    });

    p.spawn(Node { flex_direction: FlexDirection::Column, row_gap: px(10), ..default() }).with_children(|s| match game.phase {
        Phase::Briefing if game.locked() => {
            s.spawn((Text::new(format!("{} is a Pro district", district.name)), fonts.title(26.0), TextColor(INK)));
            s.spawn((
                Text::new(format!(
                    "{} has bugs that took down real companies: leaking caches, overflowing counters, path traversal, \
                     race conditions and retry storms. Nexzonia Pro opens it, and every Pro district after it.",
                    district.name
                )),
                fonts.body(16.0),
                TextColor(INK),
            ));
            s.spawn(Node { column_gap: px(10), flex_wrap: FlexWrap::Wrap, row_gap: px(10), ..default() }).with_children(|r| {
                button(r, fonts, Act::Account, if game.signed_in { "Get Pro" } else { "Sign in to get Pro" }, true);
                button(r, fonts, Act::Replay, "Replay Old Town", false);
            });
        }
        Phase::Briefing => {
            s.spawn((Text::new(level.title), fonts.title(26.0), TextColor(INK)));
            s.spawn((Text::new(level.story), fonts.body(16.0), TextColor(INK)));
            if game.stars.iter().all(|&s| s == 0) {
                s.spawn((
                    Text::new(
                        "You're the on-call engineer for the city of Nex. Read what the service must do, then its Rust code. \
                         Go live and requests travel from Nex Square to the service. Failed requests cost the city's trust. \
                         Fix the code until every kind of request passes, and Nex grows.",
                    ),
                    fonts.body(16.0),
                    TextColor(INK),
                ));
            }
            button(s, fonts, Act::Go, "Go live", true);
        }
        Phase::Live | Phase::Paused => {
            caption(s, fonts, if game.phase == Phase::Paused { "LIVE TRAFFIC · PAUSED (space to resume)" } else { "LIVE TRAFFIC" });
            for row in &game.log {
                let (bg, mark, color) = if row.outcome.ok {
                    (Color::srgba(0.12, 0.54, 0.3, 0.12), " ✓".to_string(), OK)
                } else {
                    (Color::srgba(0.78, 0.22, 0.18, 0.14), format!(" ✗ expected {}", row.outcome.want), BAD)
                };
                s.spawn((
                    Node { padding: UiRect::axes(px(8), px(6)), border_radius: BorderRadius::all(px(6)), ..default() },
                    BackgroundColor(bg),
                    children![(
                        Text::new(format!("{} → {}", row.request, row.outcome.got)),
                        fonts.body(13.0),
                        TextColor(INK),
                        children![(TextSpan::new(mark), fonts.bold(13.0), TextColor(color))],
                    )],
                ));
            }
        }
        Phase::Won => {
            let stars = game.stars[game.lvl] as usize;
            let last = game.lvl + 1 == LEVELS.len();
            let district_done = last || LEVELS[game.lvl + 1].district != level.district;
            s.spawn((Text::new(format!("{}{}", "★".repeat(stars), "☆".repeat(3 - stars))), fonts.body(28.0), TextColor(GOLD)));
            s.spawn((Text::new(format!("Fixed: {}", level.lesson_title)), fonts.title(24.0), TextColor(INK)));
            s.spawn((Text::new(level.lesson), fonts.body(16.0), TextColor(INK)));
            s.spawn((
                Node { padding: UiRect::left(px(10)), border: UiRect::left(px(3)), ..default() },
                BorderColor::all(GOLD),
                children![(
                    Text::new("It really happened. "),
                    fonts.bold(15.0),
                    TextColor(INK),
                    children![(TextSpan::new(level.real), fonts.body(15.0), TextColor(INK))],
                )],
            ));
            s.spawn((Text::new(format!("Nex grew: new homes went up around {}.", level.title)), fonts.bold(15.0), TextColor(OK)));
            if district_done {
                s.spawn((
                    Text::new(format!(
                        "{} is complete. Read the spec, watch what fails, change one thing, verify everything: that loop is the heart of software engineering.{}",
                        district.name,
                        if last { " The next district of Nex is under construction." } else { "" }
                    )),
                    fonts.body(15.0),
                    TextColor(INK),
                ));
            }
            let next = if last {
                "Play Old Town again".to_string()
            } else if district_done {
                format!("On to {}", DISTRICTS[LEVELS[game.lvl + 1].district].name)
            } else {
                "Next shift".to_string()
            };
            button(s, fonts, Act::Next, &next, true);
        }
        Phase::Lost => {
            s.spawn((Text::new("Outage!"), fonts.title(26.0), TextColor(BAD)));
            s.spawn((
                Text::new("Too many failed requests. The city lost trust in this service. Look at the ✗ requests: what did the code return, and what should it have returned?"),
                fonts.body(16.0),
                TextColor(INK),
            ));
            button(s, fonts, Act::Retry, "Try this shift again", true);
        }
    });
}

/// Spend stars on the city: pick a building (or Remove), then tap a green tile.
fn build_mode(p: &mut ChildSpawnerCommands, game: &Game, fonts: &Fonts) {
    let left = game.stars_left();
    p.spawn(Node { justify_content: JustifyContent::SpaceBetween, align_items: AlignItems::FlexStart, ..default() }).with_children(|row| {
        row.spawn(Node { flex_direction: FlexDirection::Column, row_gap: px(2), ..default() }).with_children(|h| {
            h.spawn((Text::new("Build Nex"), fonts.title(26.0), TextColor(INK)));
            h.spawn((Text::new(format!("★{left} to spend · earn more by fixing shifts")), fonts.body(14.0), TextColor(GOLD)));
        });
        button(row, fonts, Act::Build, "Back to the shift", true);
    });
    p.spawn((
        Text::new("Pick a building, then tap a green tile in the city. You can build on free land in your districts. Removing a building gives its stars back."),
        fonts.body(15.0),
        TextColor(INK),
    ));
    p.spawn(Node { flex_direction: FlexDirection::Column, row_gap: px(6), ..default() }).with_children(|list| {
        let tools = BUILDINGS.iter().enumerate().map(|(i, b)| (Tool::Place(i), b.name.to_string(), format!("★{}", b.cost), b.cost <= left, b.people));
        for (tool, name, cost, affordable, people) in tools.chain([(Tool::Remove, "Remove a building".to_string(), "refund".to_string(), true, 0)]) {
            let chosen = game.tool == tool;
            list.spawn((
                Button,
                Hovered::default(),
                Act::Tool(tool),
                Node {
                    padding: UiRect::axes(px(12), px(9)),
                    border: UiRect::all(px(if chosen { 2 } else { 1 })),
                    border_radius: BorderRadius::all(px(8)),
                    justify_content: JustifyContent::SpaceBetween,
                    align_items: AlignItems::Center,
                    ..default()
                },
                BorderColor::all(if chosen { ACCENT } else { LINE }),
                BackgroundColor(if chosen { PICK } else { PAPER }),
                Tint(if chosen { PICK } else { PAPER }),
            ))
            .with_children(|b| {
                let ink = if affordable { INK } else { MUTED };
                let detail = if people > 0 { format!("{name}  ·  +{people} people") } else { name };
                b.spawn((Text::new(detail), fonts.bold(15.0), TextColor(ink)));
                b.spawn((Text::new(cost), fonts.bold(15.0), TextColor(if affordable { GOLD } else { MUTED })));
            });
        }
    });
    let built = game.city.len();
    if built > 0 {
        p.spawn((Text::new(format!("You've built {built} so far.")), fonts.body(14.0), TextColor(MUTED)));
    }
}

fn hover(mut buttons: Query<(&Hovered, &Tint, &mut BackgroundColor), Changed<Hovered>>) {
    for (hovered, tint, mut bg) in &mut buttons {
        let c = tint.0.to_srgba();
        let k = if hovered.get() { 0.93 } else { 1.0 };
        bg.0 = Color::srgba(c.red * k, c.green * k, c.blue * k, c.alpha);
    }
}

/// Mouse wheel and touch drags scroll the panel.
fn scroll(
    mut wheel: MessageReader<MouseWheel>,
    touches: Res<Touches>,
    window: Query<&Window, With<PrimaryWindow>>,
    mut panel: Query<(&mut ScrollPosition, &ComputedNode), With<Panel>>,
) {
    let (Ok(window), Ok((mut pos, computed))) = (window.single(), panel.single_mut()) else { return };
    let over = |p: Vec2| if window.width() >= NARROW { p.x > window.width() - PANEL_WIDTH } else { p.y > window.height() * 0.42 };
    let mut dy = 0.0;
    for ev in wheel.read() {
        if window.cursor_position().is_some_and(over) {
            dy -= ev.y * if ev.unit == MouseScrollUnit::Line { 40.0 } else { 1.0 };
        }
    }
    for t in touches.iter() {
        if over(t.position()) {
            dy -= t.delta().y;
        }
    }
    if dy != 0.0 {
        let max = ((computed.content_size() - computed.size()) * computed.inverse_scale_factor()).y.max(0.0);
        pos.y = (pos.y + dy).clamp(0.0, max);
    }
}
