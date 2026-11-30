//! Nex, a city in the world of Nexzonia, runs on Rust. Its services break with bugs that broke
//! real systems; fix them and the city grows.

mod city;
mod panel;

use bevy::{asset::AssetMetaCheck, prelude::*, ui_widgets::Activate};
use nex_levels::{DISTRICTS, LEVELS, Level, Outcome, city::Placed};

/// What the shift is doing right now.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Briefing,
    Live,
    Paused,
    Won,
    Lost,
}

/// One served request, as shown in the traffic log.
#[derive(Clone)]
pub struct LogRow {
    pub request: String,
    pub outcome: Outcome,
}

#[derive(Resource)]
pub struct Game {
    pub lvl: usize,
    /// The option live on each line of code (0 on fixed lines).
    pub picks: Vec<usize>,
    /// The line whose options are showing.
    pub open: Option<usize>,
    pub trust: u32,
    /// Which requests have passed since the last deploy or failure.
    pub verified: Vec<bool>,
    deck: Vec<usize>,
    pub phase: Phase,
    /// Newest first.
    pub log: Vec<LogRow>,
    /// Stars earned per level; 0 means not fixed yet. Saved in the browser and, when signed in, the account.
    pub stars: Vec<u8>,
    /// Signed in, and with the Pro pass: both read from the account when the page loads.
    pub signed_in: bool,
    pub pro: bool,
    /// What the player built with stars, and the build tool when building.
    pub city: Vec<Placed>,
    pub building: bool,
    pub tool: Tool,
    rng: u32,
}

/// The build tool: place a building from the catalogue, or remove one (refunding its stars).
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tool {
    Place(usize),
    Remove,
}

impl Game {
    pub fn level(&self) -> &'static Level {
        &LEVELS[self.lvl]
    }

    /// The shift is in a Pro district and this player has no Pro pass.
    pub fn locked(&self) -> bool {
        DISTRICTS[self.level().district].pro && !self.pro
    }

    /// Stars earned on shifts and not yet spent on buildings.
    pub fn stars_left(&self) -> u32 {
        let earned: u32 = self.stars.iter().map(|&s| s as u32).sum();
        earned.saturating_sub(nex_levels::city::spent(&self.city))
    }

    pub fn save(&self) {
        save::store(&self.stars, &self.city, self.signed_in);
    }

    fn start(&mut self, lvl: usize) {
        self.lvl = lvl;
        self.picks = LEVELS[lvl].start();
        self.open = None;
        self.trust = 100;
        self.verified = vec![false; LEVELS[lvl].cases.len()];
        self.deck.clear();
        self.phase = Phase::Briefing;
        self.log.clear();
    }

    /// The next request: every case once per round, in a shuffled order.
    fn next_case(&mut self) -> usize {
        if self.deck.is_empty() {
            self.deck = (0..self.level().cases.len()).collect();
            for i in (1..self.deck.len()).rev() {
                self.rng ^= self.rng << 13;
                self.rng ^= self.rng >> 17;
                self.rng ^= self.rng << 5;
                self.deck.swap(i, self.rng as usize % (i + 1));
            }
        }
        self.deck.pop().unwrap()
    }
}

/// A request leaves the square, already answered by the live code.
#[derive(Message)]
pub struct Dispatch(pub LogRow, pub usize);

/// A request reached its service.
#[derive(Message)]
pub struct Arrived(pub LogRow, pub usize);

/// Seconds until the next request.
#[derive(Resource)]
struct NextRequest(f32);

/// What a panel button does.
#[derive(Component, Clone, Copy)]
pub enum Act {
    Line(usize),
    Pick(usize, usize),
    Go,
    Pause,
    Next,
    Retry,
    /// Back to the first shift.
    Replay,
    /// The account page: sign in, Pro pass, subscription.
    Account,
    /// In or out of build mode.
    Build,
    Tool(Tool),
}

fn main() {
    let stars = save::load(LEVELS.len());
    let mut game = Game {
        lvl: 0,
        picks: vec![],
        open: None,
        trust: 100,
        verified: vec![],
        deck: vec![],
        phase: Phase::Briefing,
        log: vec![],
        stars,
        signed_in: save::flag("nex.signed-in"),
        pro: save::flag("nex.pro"),
        city: save::load_city(),
        building: false,
        tool: Tool::Place(1),
        rng: 0x9E37_79B9,
    };
    game.start(game.stars.iter().position(|&s| s == 0).unwrap_or(0));

    App::new()
        .add_plugins(DefaultPlugins.set(AssetPlugin { meta_check: AssetMetaCheck::Never, ..default() }).set(WindowPlugin {
            primary_window: Some(Window {
                title: "Nexzonia".into(),
                canvas: Some("#nex".into()),
                fit_canvas_to_parent: true,
                ..default()
            }),
            ..default()
        }))
        .insert_resource(game)
        .insert_resource(NextRequest(0.0))
        .add_message::<Dispatch>()
        .add_message::<Arrived>()
        .add_plugins((city::CityPlugin, panel::PanelPlugin))
        .add_observer(act)
        .add_systems(Update, (traffic, receive, pause_key))
        .run();
}

fn act(
    ev: On<Activate>,
    acts: Query<&Act>,
    mut game: ResMut<Game>,
    mut next: ResMut<NextRequest>,
    mut commands: Commands,
    assets: Res<AssetServer>,
) {
    let Ok(&act) = acts.get(ev.entity) else { return };
    match act {
        Act::Line(i) => game.open = if game.open == Some(i) { None } else { Some(i) },
        Act::Pick(i, j) => {
            game.open = None;
            if game.picks[i] != j {
                game.picks[i] = j;
                game.verified.fill(false);
                commands.spawn((AudioPlayer::new(assets.load("sounds/deploy.ogg")), PlaybackSettings::DESPAWN));
            }
        }
        Act::Go if game.locked() => {}
        Act::Go => {
            game.phase = Phase::Live;
            next.0 = 0.8;
        }
        Act::Pause => toggle_pause(&mut game),
        Act::Next => {
            let n = (game.lvl + 1) % LEVELS.len();
            game.start(n);
        }
        Act::Retry => {
            let n = game.lvl;
            game.start(n);
        }
        Act::Replay => game.start(0),
        Act::Account => save::open_account(),
        Act::Build if matches!(game.phase, Phase::Live | Phase::Paused) => {}
        Act::Build => game.building = !game.building,
        Act::Tool(tool) => game.tool = tool,
    }
}

fn toggle_pause(game: &mut Game) {
    game.phase = match game.phase {
        Phase::Live => Phase::Paused,
        Phase::Paused => Phase::Live,
        other => other,
    };
}

fn pause_key(keys: Res<ButtonInput<KeyCode>>, mut game: ResMut<Game>) {
    if keys.just_pressed(KeyCode::Space) {
        toggle_pause(&mut game);
    }
}

/// Sends a request every `interval` seconds while the shift is live.
fn traffic(time: Res<Time>, mut next: ResMut<NextRequest>, mut game: ResMut<Game>, mut out: MessageWriter<Dispatch>) {
    if game.phase != Phase::Live {
        return;
    }
    next.0 -= time.delta_secs();
    if next.0 > 0.0 {
        return;
    }
    next.0 = game.level().interval;
    let case = game.next_case();
    let level = game.level();
    let request = format!("{}({})", level.call, level.cases[case].args);
    out.write(Dispatch(LogRow { request, outcome: level.serve(&game.picks, case) }, case));
}

/// Scores a request when it reaches the service.
fn receive(mut arrived: MessageReader<Arrived>, mut game: ResMut<Game>) {
    for Arrived(row, case) in arrived.read() {
        if !matches!(game.phase, Phase::Live | Phase::Paused) {
            continue;
        }
        if row.outcome.ok {
            game.verified[*case] = true;
        } else {
            game.verified.fill(false);
            game.trust = game.trust.saturating_sub(15);
        }
        game.log.insert(0, row.clone());
        game.log.truncate(8);
        if game.verified.iter().all(|&v| v) {
            let stars = match game.trust {
                80.. => 3,
                50.. => 2,
                _ => 1,
            };
            let lvl = game.lvl;
            game.stars[lvl] = game.stars[lvl].max(stars);
            game.phase = Phase::Won;
            game.save();
        } else if game.trust == 0 {
            game.phase = Phase::Lost;
        }
    }
}

/// Progress lives in the browser, and in the player's account when signed in. The page
/// (web/index.html) syncs the account into the browser before the game starts.
mod save {
    /// Every district's stars, despite the name (kept so earlier saves still load).
    const KEY: &str = "nex.old-town.stars";
    const CITY_KEY: &str = "nex.city";

    /// A "1" the page stored, such as nex.pro.
    pub fn flag(_key: &str) -> bool {
        #[cfg(target_arch = "wasm32")]
        return storage().and_then(|s| s.get_item(_key).ok().flatten()).as_deref() == Some("1");
        #[cfg(not(target_arch = "wasm32"))]
        false
    }

    pub fn open_account() {
        #[cfg(target_arch = "wasm32")]
        if let Some(w) = web_sys::window() {
            let _ = w.location().set_href("/account");
        }
    }

    pub fn load(n: usize) -> Vec<u8> {
        let mut stars = vec![0; n];
        #[cfg(target_arch = "wasm32")]
        if let Some(saved) = storage().and_then(|s| s.get_item(KEY).ok().flatten()) {
            for (slot, s) in stars.iter_mut().zip(saved.split(',')) {
                *slot = s.parse().unwrap_or(0);
            }
        }
        stars
    }

    /// What the player built; an unreadable save counts as nothing built.
    pub fn load_city() -> Vec<nex_levels::city::Placed> {
        #[cfg(target_arch = "wasm32")]
        if let Some(saved) = storage().and_then(|s| s.get_item(CITY_KEY).ok().flatten()) {
            return nex_levels::city::parse(&saved).unwrap_or_default();
        }
        vec![]
    }

    pub fn store(stars: &[u8], city: &[nex_levels::city::Placed], _signed_in: bool) {
        let _stars = stars.iter().map(u8::to_string).collect::<Vec<_>>().join(",");
        let _city = nex_levels::city::format(city);
        #[cfg(target_arch = "wasm32")]
        if let Some(s) = storage() {
            let _ = s.set_item(KEY, &_stars);
            let _ = s.set_item(CITY_KEY, &_city);
        }
        // Fire and forget: the server keeps the best stars, so a lost save is caught up by the next.
        #[cfg(target_arch = "wasm32")]
        if _signed_in && let Some(w) = web_sys::window() {
            let init = web_sys::RequestInit::new();
            init.set_method("PUT");
            init.set_body(&format!("{{\"stars\":\"{_stars}\",\"city\":\"{_city}\"}}").into());
            let _ = w.fetch_with_str_and_init("/api/progress", &init);
        }
    }

    #[cfg(target_arch = "wasm32")]
    fn storage() -> Option<web_sys::Storage> {
        web_sys::window()?.local_storage().ok().flatten()
    }
}
