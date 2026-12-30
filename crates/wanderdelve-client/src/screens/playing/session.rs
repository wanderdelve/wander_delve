//! Being in the game: what the session keeps, and taking in what the server says.

use std::sync::Arc;
use std::time::Instant;

use wanderdelve_ground::Ground;
use wanderdelve_protocol::messages::{Character, ServerMessage};
use wanderdelve_render::day_night::DayClock;
use wanderdelve_world::source::Source;

use crate::loading::Loading;
use crate::net::Connection;
use crate::scene::Scene;
use crate::solo::{Host, Lan};
use crate::walking::Walking;
use crate::{ground_ahead, hud};

/// What play needs of the World's content, read on the loading thread: a phone takes a fifth of a
/// second.
pub(super) struct Readings {
    source: Option<Arc<Source>>,
    sounds: crate::world_sounds::WorldSounds,
    dialogues: std::collections::BTreeMap<String, wanderdelve_world::dialogues::Dialogue>,
    book: hud::Book,
    looks: crate::looks::Looks,
    origins: wanderdelve_world::Origins,
    dungeons: Dungeons,
}

/// The World's dungeons, by id.
type Dungeons = Arc<std::collections::BTreeMap<String, wanderdelve_world::dungeons::Dungeon>>;

impl Readings {
    /// What `source` says, or the stock where there's none.
    pub(super) fn of(source: Option<Arc<Source>>) -> Readings {
        use wanderdelve_world::World;
        let sounds = crate::world_sounds::WorldSounds::of(source.as_deref());
        let Some(from) = &source else {
            return Readings {
                source,
                sounds,
                dialogues: Default::default(),
                book: Default::default(),
                looks: Default::default(),
                origins: Default::default(),
                dungeons: Default::default(),
            };
        };
        // The classes, and what creatures and items cast with, as the server names them.
        let mut casters = World::class_jsons_in(from);
        casters.extend(World::caster_jsons_in(from));
        Readings {
            sounds,
            dialogues: World::dialogues_in(from),
            book: hud::Book::of(&World::classes_in(from)),
            looks: crate::looks::Looks::of(&casters).with_origins(&World::origin_jsons_in(from)),
            origins: World::origins_in(from),
            dungeons: Arc::new(wanderdelve_world::dungeons::dungeons_in(from)),
            source,
        }
    }
}

/// Going into a continent: its ground read on a thread before you stand on it.
pub(super) struct Arriving {
    continent: String,
    /// You, as the server put you there.
    you: Character,
    /// The ground, once it's being read.
    ground: Option<Loading<Arc<Ground>>>,
    /// What the server's said since, for once you're there.
    heard: Vec<ServerMessage>,
}

/// Being in the game.
pub(super) struct Session {
    pub(super) conn: Connection,
    pub(super) scene: Scene,
    /// The world's content and ground, from its files or its package.
    pub(super) source: Option<Arc<Source>>,
    /// You in the world, once the server's welcomed you, and when the last frame was.
    pub(super) walking: Option<Walking>,
    pub(super) arriving: Option<Arriving>,
    pub(super) last_frame: Option<Instant>,
    /// The time of day, as the server last said it, and when it said it.
    pub(super) day: Option<(DayClock, Instant)>,
    /// The app's own server, when playing alone. It stops as you leave, saving everyone.
    pub(super) host: Option<Host>,
    /// The app's own server open to the network, while it is, or the password to open it with.
    pub(super) lan: Option<Lan>,
    pub(super) lan_password: String,
    pub(super) lan_problem: Option<String>,
    /// When the session began, the scene's clock's start.
    pub(super) began: Instant,
    /// Since when the app's own server's been paused, the menu or the full map being open, or
    /// play not on screen yet.
    pub(super) paused: Option<Instant>,
    /// Whether the app's own game waits paused till play's first frame, so the world doesn't
    /// go on while you can't see it.
    pub(super) held_till_shown: bool,
    /// Whether the window's the one you're using.
    pub(super) in_front: bool,
    /// The names of the world's abilities and statuses, for the HUD.
    pub(super) book: hud::Book,
    /// The world's origins, for what yours gives you.
    origins: wanderdelve_world::Origins,
    /// Its dungeons.
    pub(super) dungeons: Dungeons,
    /// Where the party frames were last drawn, by member, for a click to target them, and the
    /// action slots, by ability, for a click to use it.
    pub(super) party_frames: hud::Shown,
    /// On a phone, a line a little below the top for a moment, such as what a tapped status does.
    pub(super) notice: crate::phone_hud::Notice,
    /// On a phone, what others say, near the top for a moment while chat's hidden.
    pub(super) announce: crate::phone_hud::Announce,
    /// On a phone, the menu a held touch on a frame opened, while it's open.
    pub(super) unit_menu: Option<crate::unit_menu::UnitMenu>,
    /// The marker menu, while it's open.
    pub(super) marker_menu: Option<crate::marker_menu::MarkerMenu>,
    /// Where the pet bar's top was last drawn, while it shows, for the cast bar to go over it.
    pub(super) pet_bar_top: Option<f32>,
    /// On a phone, where the next alert down the middle goes this frame.
    pub(super) alerts: Option<f32>,
    /// On a phone, whether chat's box has opened since chat came down.
    pub(super) chat_typed: bool,
    /// The log's lines, in their tabs.
    pub(super) log: crate::log::Log,
    /// How your last few fights went, when the server says.
    pub(super) meter: crate::meter::Meter,
    /// The words floating over who hits landed on.
    pub(super) floats: crate::combat_text::Floats,
    /// How the world's abilities look, and what's playing of them.
    pub(super) looks: crate::looks::Looks,
    pub(super) stage: crate::stage::Stage,
    /// What your abilities come to for you, for their tooltips.
    pub(super) numbers: crate::tips::Numbers,
    pub(super) slots: Vec<(egui::Rect, String)>,
    /// The slots as they last showed, for picking one up, and the ability you're carrying.
    pub(super) slot_views: Vec<hud::SlotView>,
    /// The label of what's under the pointer in the world to use, if anything.
    pub(super) hovered_thing: Option<String>,
    pub(super) carry: Option<crate::arrange::Carry>,
    /// The fingers on the screen, in phone mode.
    pub(super) touch: crate::touch::Touch,
    /// In phone mode, whether chat's pulled down, and where a finger on it went from and to.
    pub(super) chat_open: bool,
    /// The nameplates rock hides.
    pub(super) plate_sight: crate::plate_sight::PlateSight,
    /// Play's Options window, and whether it's open.
    pub(super) options_window: crate::screens::options::OptionsScreen,
    pub(super) options_open: bool,
    /// A phone's slot tapped to move, while you arrange its bars.
    pub(super) bind_held: Option<(usize, usize)>,
    pub(super) chat_swipe: Option<(egui::Pos2, egui::Pos2)>,
    /// When where you and the camera are was last logged, in phone mode.
    pub(super) placed_told: Option<Instant>,
    /// Whether the log's look or the meter changed since the options were last saved, and
    /// whether what's kept of them and what you typed has been read.
    pub(super) interface_changed: bool,
    pub(super) kept_read: bool,
    /// The character's own keys, if it keeps them, and the Key settings window.
    pub(super) keys: crate::character_keys::Keys,
    /// The people you know, and the Social window.
    pub(super) social: crate::social::Social,
    pub(super) social_window: crate::social_view::SocialWindow,
    pub(super) spellbook: crate::spellbook::Spellbook,
    /// The Grid spots window, opened under the party grid.
    pub(super) spots_window: crate::grid_spots_view::SpotsWindow,
    /// Whether your next click on the ground sends your pet there.
    pub(super) picking_pet_spot: bool,
    /// What your next click picks for a hireling, armed on its bar.
    pub(super) hireling_pick: Option<crate::hireling_bars::Pick>,
    /// Your mail, and the Mail window.
    pub(super) mail: crate::mail::Mail,
    pub(super) mail_window: crate::mail_view::MailWindow,
    /// What you wear and carry, and the Character and Bags windows.
    pub(super) inventory: crate::items::Inventory,
    pub(super) items_windows: crate::items_view::ItemsWindows,
    /// What holds loot for you, what you've opened, and the rolls waiting on you.
    pub(super) loot: crate::loot::Loot,
    /// The shop open, while one is.
    pub(super) shop: crate::vendor::Shop,
    /// Your quests, the talk you're in, the world's dialogues it walks, and the quest windows.
    pub(super) quests: crate::quests::Quests,
    pub(super) talking: Option<crate::talk::Talking>,
    pub(super) dialogues: std::collections::BTreeMap<String, wanderdelve_world::dialogues::Dialogue>,
    pub(super) quest_windows: crate::quest_view::QuestWindows,
    /// Your professions, and their windows.
    pub(super) crafts: crate::professions::Crafts,
    pub(super) profession_windows: crate::professions_view::ProfessionWindows,
    /// The map and minimap.
    pub(super) maps: crate::map_view::Maps,
    /// Your achievements, standings and secrets, and their windows.
    pub(super) records: crate::records::Records,
    /// The placed objects you can use and read.
    pub(super) objects: crate::objects::Objects,
    pub(super) secrets: crate::secrets::Secrets,
    pub(super) ground_areas: crate::ground_areas::GroundAreas,
    /// Your Library, the player you inspected, and their windows.
    pub(super) library: crate::library::Library,
    pub(super) library_windows: crate::library_view::LibraryWindows,
    /// Where the Linkstone you're using goes.
    pub(super) travel: crate::travel::Travel,
    /// The play menu, and logging off.
    pub(super) menu: crate::menu::Menu,
    /// The Report a problem window, and a report on its way.
    pub(super) reports: crate::problem_reports::Reports,
    /// What people near you said, over their heads.
    pub(super) bubbles: crate::bubbles::Bubbles,
    /// The last error the server sent, and when, which says why if the connection then ends.
    pub(super) told: Option<(String, std::time::Instant)>,
    /// Whether the server sent an error since the last frame, for its sound.
    pub(super) erred: bool,
    /// Why you can't do what you last tried, shown near the top of the screen, and till when, by the
    /// scene's time.
    pub(super) alert: Option<(String, f64)>,
    /// How many windows were open last frame, for the sound of one opening or closing.
    pub(super) windows_open: usize,
    /// Everyone's steps, for their sounds.
    pub(super) footsteps: crate::footsteps::Footsteps,
    /// The sounds the World plays for footsteps and plain swings.
    pub(super) sounds: crate::world_sounds::WorldSounds,
    /// The score for where you are.
    pub(super) music: crate::music_places::Music,
    pub(super) atmospheres: crate::atmosphere_places::Atmospheres,
    /// The stingers heard since the last frame.
    pub(super) stingers: Vec<crate::music::Kind>,
    pub(super) record_windows: crate::records_view::RecordWindows,
    pub(super) copies_window: crate::copies_view::CopiesWindow,
    pub(super) tavern_window: crate::tavern_view::TavernWindow,
    pub(super) talents_window: crate::talents_view::TalentsWindow,
}

impl Session {
    /// A session on `conn`, the server's own `message` the log's first line.
    pub(super) fn new(message: String, conn: Connection, readings: Readings, host: Option<Host>) -> Session {
        let Readings {
            source,
            sounds,
            dialogues,
            book,
            looks,
            origins,
            dungeons,
        } = readings;
        let mut session = Session {
            conn,
            scene: Scene::default(),
            source,
            walking: None,
            arriving: None,
            last_frame: None,
            day: None,
            host,
            lan: None,
            lan_password: wanderdelve_server::auth::passphrase().unwrap_or_default(),
            lan_problem: None,
            began: Instant::now(),
            dungeons,
            paused: None,
            held_till_shown: false,
            in_front: true,
            party_frames: hud::Shown::default(),
            notice: Default::default(),
            announce: Default::default(),
            unit_menu: None,
            marker_menu: None,
            pet_bar_top: None,
            alerts: None,
            chat_typed: false,
            log: crate::log::Log::default(),
            meter: crate::meter::Meter::default(),
            floats: crate::combat_text::Floats::default(),
            looks,
            stage: crate::stage::Stage::default(),
            numbers: crate::tips::Numbers::default(),
            slots: Vec::new(),
            slot_views: Vec::new(),
            hovered_thing: None,
            carry: None,
            touch: Default::default(),
            chat_open: false,
            plate_sight: Default::default(),
            options_window: crate::screens::options::OptionsScreen::in_play(),
            options_open: false,
            bind_held: None,
            chat_swipe: None,
            placed_told: None,
            interface_changed: false,
            kept_read: false,
            keys: crate::character_keys::Keys::none(),
            social: crate::social::Social::default(),
            social_window: crate::social_view::SocialWindow::default(),
            spellbook: crate::spellbook::Spellbook::default(),
            spots_window: crate::grid_spots_view::SpotsWindow::default(),
            picking_pet_spot: false,
            hireling_pick: None,
            mail: crate::mail::Mail::default(),
            mail_window: crate::mail_view::MailWindow::default(),
            inventory: crate::items::Inventory::default(),
            items_windows: crate::items_view::ItemsWindows::default(),
            loot: crate::loot::Loot::default(),
            shop: crate::vendor::Shop::default(),
            quests: crate::quests::Quests::default(),
            talking: None,
            dialogues,
            quest_windows: crate::quest_view::QuestWindows::default(),
            crafts: crate::professions::Crafts::default(),
            profession_windows: crate::professions_view::ProfessionWindows::default(),
            maps: crate::map_view::Maps::default(),
            records: crate::records::Records::default(),
            objects: crate::objects::Objects::default(),
            secrets: crate::secrets::Secrets::default(),
            ground_areas: crate::ground_areas::GroundAreas::default(),
            library: crate::library::Library::default(),
            library_windows: crate::library_view::LibraryWindows::default(),
            travel: crate::travel::Travel::default(),
            menu: crate::menu::Menu::default(),
            reports: crate::problem_reports::Reports::default(),
            bubbles: crate::bubbles::Bubbles::default(),
            told: None,
            erred: false,
            alert: None,
            windows_open: 0,
            footsteps: crate::footsteps::Footsteps::default(),
            sounds,
            music: crate::music_places::Music::default(),
            atmospheres: Default::default(),
            stingers: Vec::new(),
            record_windows: crate::records_view::RecordWindows::default(),
            copies_window: crate::copies_view::CopiesWindow::default(),
            tavern_window: crate::tavern_view::TavernWindow::default(),
            talents_window: crate::talents_view::TalentsWindow::default(),
            book,
            origins,
        };
        if !message.is_empty() {
            session.log.add(message, "system", "");
        }
        session
    }

    /// Takes in what the server said: you enter the world as it welcomes you, and go to another
    /// continent as it takes you there.
    pub(super) fn hear(&mut self, message: &ServerMessage) {
        let stinger = crate::music_places::stinger(message, self.scene.you.as_ref(), &self.quests.log);
        self.stingers.extend(stinger);
        if let ServerMessage::BossFight(m) = message {
            self.music.boss_fight(m);
        }
        self.scene.hear(message);
        let you = self.scene.you.as_ref().map_or(0, |you| you.id);
        self.log.hear(message, you, self.scene.now());
        self.bubbles.hear(message, you, self.scene.now(), self.log.filter);
        if let ServerMessage::Error(m) = message {
            self.told = Some((m.message.clone(), std::time::Instant::now()));
            self.erred = true;
        }
        // The server's refusals come as error lines in the log.
        if let ServerMessage::Log(l) = message
            && l.kind == "error"
        {
            self.erred = true;
        }
        self.meter.hear(message);
        self.social.hear(message, self.scene.now());
        self.mail.hear(message);
        self.inventory.hear(message);
        self.loot.hear(message, self.scene.now());
        self.shop.hear(message);
        self.quests.hear(message, self.scene.now());
        self.crafts.hear(message, self.scene.now());
        self.maps.hear(message);
        self.records.hear(message, self.scene.now());
        self.copies_window.hear(message, self.scene.now());
        self.tavern_window.hear(message);
        self.objects.hear(message);
        self.secrets.hear(message);
        self.ground_areas.hear(message, self.scene.now());
        self.library.hear(message);
        self.travel.hear(message);
        self.menu.hear(message, self.scene.now());
        if let ServerMessage::DialogueEnd(m) = message
            && self.talking.as_ref().is_some_and(|t| t.npc == m.npc)
        {
            self.talking = None;
        }
        if let ServerMessage::Hit(hit) = message
            && let Some((line, kind)) = crate::combat_text::hit_line(hit, &self.scene, &self.book)
        {
            self.log.add(line, kind, "");
        }
        if let ServerMessage::Hit(hit) = message {
            self.floats.hit(hit, &self.book, self.scene.now());
        }
        match message {
            ServerMessage::Used(m) => self.stage.used(m, &self.looks, &self.scene),
            ServerMessage::EffectArea(m) => self.stage.area(m, &self.looks, self.scene.now()),
            ServerMessage::Stopped(m) => self.stage.stopped(m.id, self.scene.now()),
            ServerMessage::PushedBack(m) => self.stage.pushed(m.id, m.seconds, self.scene.now()),
            ServerMessage::Swung(m) => self.stage.swung(m.id, m.target, &self.scene, &self.sounds.swing),
            ServerMessage::AbilityNumbers(m) => {
                self.numbers.heard(&m.ability, &m.numbers, self.scene.now());
            }
            // What your abilities come to changes with your level and build.
            ServerMessage::Level(_) | ServerMessage::Build(_) => self.numbers.clear(),
            ServerMessage::StatusOn(m) => {
                self.stage
                    .status_on(m.id, &m.class, &m.status, &self.looks, &self.scene)
            }
            _ => {}
        }
        if let ServerMessage::Welcome(m) = message {
            // Your class as you play it, with what your origin gives you.
            let origin = self.origins.made_as(&m.you.origin);
            self.book.play_as(&m.you.class, origin.as_ref());
            let clock = DayClock {
                at: m.day.at,
                length: m.day.length as f64,
                since: 0.0,
            };
            self.day = Some((clock, Instant::now()));
        }
        let continent = match message {
            ServerMessage::Welcome(m) => Some(&m.you.continent),
            ServerMessage::Teleport(m) => Some(&m.continent),
            _ => None,
        };
        let here = match (&self.arriving, &self.walking) {
            (Some(arriving), _) => Some(&arriving.continent),
            (None, walking) => walking.as_ref().map(|w| &w.continent),
        };
        if let (Some(continent), Some(_), Some(you)) = (continent, &self.source, &self.scene.you)
            && here != Some(continent)
        {
            let mut you = you.clone();
            if let ServerMessage::Teleport(m) = message {
                (you.at, you.yaw) = (m.at, m.yaw);
            }
            self.walking = None;
            self.arriving = Some(Arriving {
                continent: continent.clone(),
                you,
                ground: None,
                heard: Vec::new(),
            });
            return;
        }
        if let Some(arriving) = &mut self.arriving {
            arriving.heard.push(message.clone());
        } else if let Some(walking) = &mut self.walking {
            walking.hear(message);
        }
    }

    /// Opens the menu as you leave the window, if you've `chosen` so, where that pauses the world.
    /// Logging off goes on instead, since the menu would hold it up.
    pub(super) fn left_window(&mut self, chosen: bool) {
        self.in_front = false;
        if chosen && self.can_pause() && self.menu.logging_off.is_none() {
            self.menu.open = true;
            self.pause_if_open();
        }
    }

    /// Whether the world's yours alone to stop: the app's own, and not open to the network.
    pub(super) fn can_pause(&self) -> bool {
        self.host.is_some() && self.lan.is_none()
    }

    /// Holds the app's own game paused till play's first frame has been drawn.
    pub(super) fn hold_till_shown(&mut self) {
        self.held_till_shown = true;
        self.pause_if_open();
    }

    /// Pauses the app's own game as the menu or the full map opens, and goes on as they close, or as
    /// it's opened to the network or you log off, with the clocks here as far behind as its own.
    /// Held till shown, it waits for that too.
    pub(super) fn pause_if_open(&mut self) {
        let open = self.menu.open || self.maps.open || self.held_till_shown;
        let pause = open && self.can_pause() && self.menu.logging_off.is_none();
        let Some(host) = &self.host else { return };
        match self.paused {
            None if pause => {
                host.pause();
                self.paused = Some(Instant::now());
            }
            Some(since) if !pause => {
                let held = since.elapsed();
                self.began += held;
                if let Some((_, said)) = &mut self.day {
                    *said += held;
                }
                self.last_frame = None;
                self.paused = None;
                host.resume();
            }
            _ => {}
        }
    }

    /// Now, or when the world paused.
    pub(super) fn moment(&self) -> Instant {
        self.paused.unwrap_or_else(Instant::now)
    }

    /// Reads the ground you're arriving on, if you are, and stands you on it once it's read.
    pub(super) fn arrive(&mut self, ctx: &egui::Context) {
        let (Some(arriving), Some(source)) = (&mut self.arriving, &self.source) else {
            return;
        };
        let Some(reading) = &arriving.ground else {
            let (source, continent) = (source.clone(), arriving.continent.clone());
            let dungeons = self.dungeons.clone();
            let [x, _, z] = arriving.you.at;
            arriving.ground = Some(Loading::start(ctx, move || {
                let ground = Ground::of_place(source, &dungeons, &continent);
                ground_ahead::read_round(&ground, x, z, ground_ahead::FIRST_TILES);
                Arc::new(ground)
            }));
            return;
        };
        let Some(ground) = reading.take() else {
            return;
        };
        let _timed = wanderdelve_render::timing::part("standing on the ground");
        // What abilities lay over the ground follows it.
        let heights = ground.clone();
        self.stage.height = Some(Box::new(move |x, z| {
            heights
                .height_at(f64::from(x), f64::from(z))
                .ok()
                .flatten()
                .map(|h| h as f32)
        }));
        let arrived = self.arriving.take().expect("arriving");
        let mut walking = Walking::new(ground, &arrived.you, &arrived.continent);
        let place = wanderdelve_world::dungeons::place_of(&arrived.continent);
        walking.dungeon = self.dungeons.get(place).cloned();
        if let Some(source) = &self.source {
            let inside = walking.dungeon.as_ref();
            walking.portals = crate::portals::here(source, &self.dungeons, &walking.continent, inside);
            walking.linkstones = crate::linkstones::here(source, &walking.continent, inside);
        }
        for message in &arrived.heard {
            walking.hear(message);
        }
        self.walking = Some(walking);
    }
}

#[cfg(test)]
#[path = "session_tests.rs"]
mod tests;
