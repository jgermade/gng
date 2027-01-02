//! The game for Linux and macOS, without a browser. It uses SDL3 for the window, the sound, the
//! keyboard and the gamepads.
//!
//! `gng [--data FOLDER] [--lang en|es] [ROM.zip]`

mod controls;
mod language;
mod letters;
mod menu;
mod saves;
mod settings;
mod sound;

use controls::Hands;
use gng_audio::cues;
use gng_core::{Game, Input, Phase, Ranking};
use gng_render::{Frame, HEIGHT, WIDTH};
use gng_rom::Rom;
use language::Language;
use letters::Letters;
use menu::{Menu, Press, Request};
use saves::{Kept, LAST, Saves, now};
use sdl3::{
    EventPump,
    dialog::{DialogFileFilter, show_open_file_dialog},
    event::Event,
    filesystem::{get_base_path, get_pref_path},
    gamepad::{Axis, Button, Gamepad},
    keyboard::Scancode,
    messagebox::{MessageBoxFlag, show_simple_message_box},
    pixels::{Color, PixelFormat},
    render::{BlendMode, FRect, ScaleMode, Texture},
};
use settings::Settings;
use sound::Speaker;
use std::{
    env, fs,
    path::{Path, PathBuf},
    process::ExitCode,
    sync::mpsc,
    time::{Duration, Instant},
};

type Failure = Box<dyn std::error::Error>;

/// Seconds of a frame, whatever the monitor does.
const FRAME: f64 = 1.0 / 60.0;
/// So that monitors of 60 Hz show exactly a frame each time.
const SLACK: f64 = 0.0005;
/// After a longer stop the game goes on from where it was.
const LONGEST_DELAY: f64 = 4.0 * FRAME;
/// Seconds between the times that the game is kept while it is played.
const SAVE_EACH: f64 = 5.0;
/// Seconds until a direction of a gamepad repeats in the menu, and between repetitions.
const REPEAT_AFTER: f64 = 0.4;
const REPEAT_EACH: f64 = 0.12;
/// How far a stick has to go, of 32,767.
const STICK: i16 = 16_384;
const WINDOW: (u32, u32) = (1152, 648);
/// Behind the menu, the picture has a point for each square of this many, and is darker.
const BLUR: usize = 8;
const DARK: u32 = 3;
const USAGE: &str = "gng [--data FOLDER] [--lang en|es] [ROM.zip]";

fn main() -> ExitCode {
    let result = Options::read(env::args_os().skip(1).map(PathBuf::from)).and_then(run);
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            let text = error.to_string();
            eprintln!("{text}");
            // Without a window there is nothing else to tell it with. It can fail too.
            let _ = show_simple_message_box(MessageBoxFlag::ERROR, "Ghouls'n Ghosts", &text, None);
            ExitCode::FAILURE
        }
    }
}

#[derive(Debug, Default, PartialEq)]
struct Options {
    data: Option<PathBuf>,
    language: Option<Language>,
    rom: Option<PathBuf>,
}

impl Options {
    fn read(mut words: impl Iterator<Item = PathBuf>) -> Result<Self, Failure> {
        let mut options = Self::default();
        while let Some(word) = words.next() {
            match word.to_str() {
                Some("--data") => options.data = Some(words.next().ok_or(USAGE)?),
                Some("--lang") => {
                    let name = words.next().ok_or(USAGE)?;
                    options.language = name.to_str().and_then(Language::from_name);
                }
                Some(name) if name.starts_with("--") => return Err(USAGE.into()),
                _ => options.rom = Some(word),
            }
        }
        Ok(options)
    }
}

/// Where the ROM set can be when nobody says it.
fn usual_places(last: Option<PathBuf>) -> impl Iterator<Item = PathBuf> {
    let folders = [
        get_base_path().ok().map(Path::to_path_buf),
        Some(PathBuf::new()),
    ];
    let files = ["ghouls.zip", "roms/ghouls.zip"];
    let usual = folders
        .into_iter()
        .flatten()
        .flat_map(move |one| files.map(|file| one.join(file)));
    last.into_iter().chain(usual).filter(|path| path.is_file())
}

/// The picture without its details, so that the letters over it can be read.
fn blurred(picture: &[u8], columns: usize) -> Vec<u8> {
    let stride = columns * 4;
    let (width, height) = (columns / BLUR, picture.len() / stride / BLUR);
    let mut small = Vec::with_capacity(width * height * 4);
    for y in 0..height {
        for x in 0..width {
            for color in 0..3 {
                let rows = (0..BLUR).map(|row| (y * BLUR + row) * stride + x * BLUR * 4 + color);
                let points = rows.flat_map(|start| picture[start..].iter().step_by(4).take(BLUR));
                let sum: u32 = points.map(|point| u32::from(*point)).sum();
                small.push((sum / ((BLUR * BLUR) as u32 * DARK)) as u8);
            }
            small.push(255);
        }
    }
    small
}

/// How wide the picture is for each point of its height.
fn shape(columns: usize, stretched: bool) -> f32 {
    let original = if stretched {
        4.0 / 3.0
    } else {
        WIDTH as f32 / HEIGHT as f32
    };
    original * columns as f32 / WIDTH as f32
}

/// Columns of the picture that fill a window, which are never less than those of the original.
fn columns((width, height): (u32, u32), wide: bool, stretched: bool) -> i32 {
    let room = width as f32 / height.max(1) as f32 / shape(WIDTH, stretched);
    let times = if wide { room.max(1.0) } else { 1.0 };
    (WIDTH as f32 * times).round() as i32
}

struct App {
    settings: Settings,
    saved: Settings,
    data: PathBuf,
    saves: Saves,
    menu: Menu,
    /// The menu is open, and the game waits.
    paused: bool,
    game: Option<Game>,
    /// The best scores as they were kept, to know when they change.
    ranking: Vec<u8>,
    frame: Frame,
    /// The columns and the rules that the game was asked for.
    asked: Option<(i32, bool)>,
    gamepads: Vec<Gamepad>,
    hands: Hands,
    /// The way that a gamepad holds in the menu, and when it repeats.
    way: Option<(u8, f64)>,
}

impl App {
    fn new(data: PathBuf, language: Language) -> Self {
        let text = fs::read_to_string(data.join("settings.txt")).unwrap_or_default();
        let settings = Settings::read(&text);
        let mut app = Self {
            saved: settings.clone(),
            settings,
            saves: Saves(data.join("saves")),
            data,
            menu: Menu::new(language),
            paused: true,
            game: None,
            ranking: Vec::new(),
            frame: Frame::default(),
            asked: None,
            gamepads: Vec::new(),
            hands: Hands::default(),
            way: None,
        };
        app.menu.open();
        app
    }

    fn pick(&self, english: &'static str, spanish: &'static str) -> &'static str {
        self.menu.language.pick(english, spanish)
    }

    /// Tells what could not be kept.
    fn check(&mut self, result: std::io::Result<()>) {
        if let Err(error) = result {
            let what = self.pick("It could not be saved", "No se pudo guardar");
            self.menu.message = format!("{what}: {error}");
            eprintln!("{what}: {error}");
        }
    }

    fn keep_settings(&mut self) {
        if self.saved != self.settings {
            self.saved = self.settings.clone();
            let text = self.settings.write();
            let result = saves::write(&self.data.join("settings.txt"), text.as_bytes());
            self.check(result);
        }
    }

    fn keep_ranking(&mut self) {
        let Some(game) = &self.game else { return };
        let now = game.ranking().to_bytes();
        if now[..] != self.ranking[..] {
            self.ranking = now.to_vec();
            let result = saves::write(&self.data.join("ranking"), &self.ranking);
            self.check(result);
        }
    }

    /// Opens a ROM set, and returns its sound.
    fn open(&mut self, path: &Path) -> Option<Vec<u8>> {
        let name = path
            .file_name()
            .unwrap_or(path.as_os_str())
            .to_string_lossy();
        let data = match fs::read(path) {
            Ok(data) => data,
            Err(error) => {
                self.menu.message = format!("{name}: {error}");
                return None;
            }
        };
        let parts = Rom::from_zip(&data).and_then(|rom| Ok((rom, gng_rom::sound_from_zip(&data)?)));
        let (rom, sound) = match parts {
            Ok(parts) => parts,
            Err(error) => {
                self.menu.message = format!("{name}: {}", self.menu.language.error(&error));
                return None;
            }
        };
        let mut game = Game::new(rom);
        game.tell_story();
        let kept = fs::read(self.data.join("ranking")).ok();
        if let Some(ranking) = kept.and_then(|bytes| Ranking::from_bytes(&bytes)) {
            game.set_ranking(ranking);
        }
        self.ranking = game.ranking().to_bytes().to_vec();
        self.game = Some(game);
        self.asked = None;
        // The working folder can be another one the next time.
        self.settings.rom = fs::canonicalize(path).ok();
        self.keep_settings();
        self.tell_menu();
        self.menu.message.clear();
        self.paused = self.menu.offer();
        Some(sound)
    }

    fn tell_menu(&mut self) {
        self.menu.has_game = self.game.is_some();
        self.menu.playing = self.game.as_ref().is_some_and(|game| game.save().is_some());
        self.menu.kept = self.saves.all();
    }

    fn pause(&mut self) {
        self.save(LAST);
        self.keep_ranking();
        self.tell_menu();
        self.menu.open();
        self.paused = true;
    }

    /// Keeps the game that is played. The last one stays until there is another.
    fn save(&mut self, place: usize) {
        let Some(game) = &self.game else { return };
        let Some(bytes) = game.save() else { return };
        let (score, lives) = (game.hud().score, game.hud().lives);
        let kept = Kept {
            stage: game.stage_number().unwrap_or(0),
            score,
            lives,
            when: now(),
        };
        let result = self.saves.save(place, kept, &bytes);
        self.check(result);
    }

    /// Goes on with a saved game, and returns the song to play.
    fn load(&mut self, place: usize) -> Option<u8> {
        let (_, bytes) = self.saves.load(place)?;
        let song = cues::restore(self.game.as_mut()?, &bytes)?;
        // It was saved with the width of its window.
        self.asked = None;
        self.paused = false;
        self.save(LAST);
        Some(song)
    }

    /// The title, or the book of "CONTINUE", waits for the start button, which then is not for the menu.
    fn waits_for_start(&self) -> bool {
        let phases = [Phase::Title, Phase::Continue, Phase::Story, Phase::Demo];
        self.game
            .as_ref()
            .is_some_and(|game| phases.contains(&game.phase()))
    }

    /// What the gamepads hold.
    fn pads(&self) -> u8 {
        let mut held = 0;
        for pad in &self.gamepads {
            let (x, y) = (pad.axis(Axis::LeftX), pad.axis(Axis::LeftY));
            let on = |button| pad.button(button);
            for (is_held, bit) in [
                (x > STICK || on(Button::DPadRight), Input::RIGHT),
                (x < -STICK || on(Button::DPadLeft), Input::LEFT),
                (y > STICK || on(Button::DPadDown), Input::DOWN),
                (y < -STICK || on(Button::DPadUp), Input::UP),
                (on(Button::West) || on(Button::East), Input::FIRE),
                (on(Button::South), Input::JUMP),
                (on(Button::Start), Input::START),
            ] {
                held |= if is_held { bit } else { 0 };
            }
        }
        held
    }

    fn held(&self, events: &EventPump) -> u8 {
        let keyboard = events.keyboard_state();
        self.settings
            .keys
            .held(|key| keyboard.is_scancode_pressed(key))
            | self.pads()
    }

    /// Something that was pressed while the game goes on.
    fn press(&mut self, event: &Event) {
        let buttons = match *event {
            Event::KeyDown {
                scancode: Some(key),
                repeat: false,
                ..
            } => self.settings.keys.of(key),
            Event::GamepadButtonDown { button, .. } => match button {
                Button::West | Button::East => Input::FIRE,
                Button::South => Input::JUMP,
                Button::Start => Input::START,
                _ => 0,
            },
            _ => 0,
        };
        self.hands.press(buttons);
    }

    /// What an event does in the menu.
    fn use_menu(&mut self, event: &Event) -> Option<Request> {
        let press = match *event {
            Event::KeyDown {
                scancode: Some(key),
                repeat,
                ..
            } => {
                self.menu.pad = false;
                if !repeat && self.menu.key(key, &mut self.settings) {
                    return None;
                }
                match key {
                    Scancode::Up => Press::Up,
                    Scancode::Down => Press::Down,
                    Scancode::Left => Press::Left,
                    Scancode::Right => Press::Right,
                    Scancode::Return | Scancode::KpEnter if !repeat => Press::Accept,
                    Scancode::Escape if !repeat => Press::Back,
                    Scancode::C if !repeat => Press::Picture,
                    _ => return None,
                }
            }
            Event::GamepadButtonDown { button, .. } => {
                self.menu.pad = true;
                match button {
                    Button::South => Press::Accept,
                    Button::East => Press::Back,
                    Button::West => Press::Picture,
                    Button::Start => return Some(Request::Play),
                    _ => return None,
                }
            }
            _ => return None,
        };
        self.menu.press(press, &mut self.settings)
    }

    /// The directions of the gamepads in the menu, which repeat while they are held.
    fn watch_pads(&mut self, now: f64) {
        let ways = [
            (Input::UP, Press::Up),
            (Input::DOWN, Press::Down),
            (Input::LEFT, Press::Left),
            (Input::RIGHT, Press::Right),
        ];
        let held = self.pads();
        let Some((bit, press)) = ways.into_iter().find(|(bit, _)| held & bit != 0) else {
            self.way = None;
            return;
        };
        let again = match self.way {
            Some((last, when)) if last == bit && now < when => return,
            Some((last, _)) => last == bit,
            None => false,
        };
        self.way = Some((bit, now + if again { REPEAT_EACH } else { REPEAT_AFTER }));
        self.menu.pad = true;
        // Directions never ask for anything.
        let _ = self.menu.press(press, &mut self.settings);
    }

    /// Asks the game for what the settings and the window want.
    fn apply(&mut self, window: (u32, u32)) {
        let Settings {
            wide,
            stretched,
            fixes,
            ..
        } = self.settings;
        let wanted = (columns(window, wide, stretched), fixes);
        if let Some(game) = &mut self.game
            && self.asked != Some(wanted)
        {
            game.set_width(wanted.0);
            game.set_fixes(fixes);
            self.asked = Some(wanted);
        }
    }
}

/// The pictures in the video memory, which are made again when their size changes.
struct Screen<'a> {
    columns: usize,
    picture: Texture<'a>,
    blur: Texture<'a>,
}

fn run(options: Options) -> Result<(), Failure> {
    // So that a frame waits for the monitor, instead of using the processor all the time.
    sdl3::hint::set("SDL_RENDER_VSYNC", "1");
    let sdl = sdl3::init()?;
    let video = sdl.video()?;
    let controllers = sdl.gamepad()?;
    let window = video
        .window("Ghouls'n Ghosts", WINDOW.0, WINDOW.1)
        .position_centered()
        .resizable()
        .high_pixel_density()
        .build()?;
    let mut canvas = window.into_canvas();
    let creator = canvas.texture_creator();
    let mut letters = Letters::new(&creator)?;
    let texture = |columns: usize, rows: usize| -> Result<Texture, Failure> {
        let (columns, rows) = (columns as u32, rows as u32);
        let mut one = creator.create_texture_streaming(PixelFormat::RGBA32, columns, rows)?;
        one.set_blend_mode(BlendMode::None);
        one.set_scale_mode(ScaleMode::Linear);
        Ok(one)
    };
    let mut screen: Option<Screen> = None;

    let data = match options.data {
        Some(data) => data,
        None => get_pref_path("gng", "gng")?,
    };
    let preferred = || {
        let names = ["LC_ALL", "LC_MESSAGES", "LANG"].map(env::var);
        names
            .iter()
            .flatten()
            .find_map(|name| Language::from_name(name))
    };
    let language = options.language.or_else(preferred).unwrap_or_default();
    let mut app = App::new(data, language);
    let audio = sdl.audio().map_err(|error| error.to_string());
    let mut speaker: Option<Speaker> = None;
    // The game can be played without sound.
    let speak = |sound: Vec<u8>| {
        let made = audio
            .as_ref()
            .map_err(Clone::clone)
            .and_then(|it| Speaker::new(it, sound));
        made.inspect_err(|error| eprintln!("there is no sound: {error}"))
            .ok()
    };
    let places = options
        .rom
        .into_iter()
        .chain(usual_places(app.settings.rom.clone()));
    for path in places {
        if let Some(sound) = app.open(&path) {
            speaker = speak(sound);
            break;
        }
    }

    let mut events = sdl.event_pump()?;
    let (send_path, chosen_path) = mpsc::channel();
    let mut fullscreen = false;
    let start = Instant::now();
    let (mut before, mut pending, mut kept) = (0.0, 0.0, 0.0);
    loop {
        let now = start.elapsed().as_secs_f64();
        let was_paused = app.paused;
        let mut requests = Vec::new();
        let mut opened = Vec::new();
        while let Some(event) = events.poll_event() {
            match &event {
                Event::Quit { .. } => requests.push(Request::Quit),
                Event::DropFile { filename, .. } => opened.push(PathBuf::from(filename)),
                Event::GamepadAdded { which, .. } => app.gamepads.extend(controllers.open(*which)),
                Event::GamepadRemoved { .. } => app.gamepads.retain(Gamepad::connected),
                Event::KeyDown {
                    scancode: Some(Scancode::F11),
                    repeat: false,
                    ..
                } => {
                    app.settings.fullscreen ^= true;
                }
                _ if app.paused => requests.extend(app.use_menu(&event)),
                Event::KeyDown {
                    scancode: Some(Scancode::Escape),
                    repeat: false,
                    ..
                } => {
                    app.pause();
                }
                Event::GamepadButtonDown {
                    button: Button::Start,
                    ..
                } if !app.waits_for_start() => {
                    app.pause();
                }
                _ => app.press(&event),
            }
            // What comes later in the same frame is for who is there then.
            if requests.last() == Some(&Request::Play) && app.game.is_some() {
                app.paused = false;
            }
        }
        if app.paused {
            app.watch_pads(now);
        } else {
            app.way = None;
        }
        match chosen_path.try_recv() {
            Ok(Ok(paths)) => opened.extend::<Vec<PathBuf>>(paths),
            Ok(Err(sdl3::dialog::DialogError::Canceled)) | Err(_) => {}
            Ok(Err(error)) => {
                eprintln!("no window to choose files: {error:?}");
                let help = app.pick(
                    "There is no window to choose files here. Drop it on this one instead",
                    "Aquí no hay ventana para elegir archivos. Suelta el archivo en esta",
                );
                app.menu.message = help.into();
            }
        }
        // All the sets that are good are the same one.
        if let Some(path) = opened.first()
            && app.game.is_none()
        {
            speaker = app.open(path).and_then(speak);
        }
        let mut change = |sounds: &[u8]| {
            if let Some(speaker) = &mut speaker {
                sounds.iter().for_each(|sound| speaker.change(*sound));
            }
        };
        for request in requests {
            match request {
                Request::Play => {}
                Request::Restart => {
                    if let Some(game) = &mut app.game {
                        game.quit();
                        change(&[cues::SILENCE]);
                        app.paused = false;
                    }
                }
                Request::ChooseRom => {
                    let filters = [DialogFileFilter {
                        name: "ROM set",
                        pattern: "zip",
                    }];
                    let sender = send_path.clone();
                    let answer = Box::new(move |paths, _: Option<DialogFileFilter>| {
                        // Nobody listens if the game was closed first.
                        let _ = sender.send(paths);
                    });
                    show_open_file_dialog(&filters, None::<&Path>, false, canvas.window(), answer)
                        .unwrap_or_else(|error| app.menu.message = format!("{error:?}"));
                }
                Request::Load(place) => match app.load(place) {
                    Some(song) => change(&[cues::SILENCE, song]),
                    None => {
                        let text = app.pick(
                            "This game cannot be loaded",
                            "Esta partida no se puede cargar",
                        );
                        app.menu.message = text.into();
                    }
                },
                Request::Save(slot) => {
                    app.menu.message.clear();
                    app.save(slot);
                    let error = std::mem::take(&mut app.menu.message);
                    app.tell_menu();
                    let done = app.pick("Saved", "Guardada").to_owned();
                    app.menu
                        .show_slot(slot, if error.is_empty() { done } else { error });
                }
                Request::Delete(slot) => {
                    let result = app.saves.remove(slot);
                    app.tell_menu();
                    let done = app.pick("Deleted", "Borrada").to_owned();
                    let text = result.map_or_else(|error| error.to_string(), |()| done);
                    app.menu.show_slot(slot, text);
                }
                Request::Quit => {
                    app.save(LAST);
                    app.keep_ranking();
                    app.keep_settings();
                    return Ok(());
                }
            }
        }
        if was_paused && !app.paused {
            let held = app.held(&events);
            app.hands.release(held);
        }
        app.keep_settings();
        if fullscreen != app.settings.fullscreen {
            fullscreen = app.settings.fullscreen;
            canvas.window_mut().set_fullscreen(fullscreen)?;
        }
        sdl.mouse().show_cursor(app.paused && !fullscreen);

        pending = (pending + now - before).min(LONGEST_DELAY);
        before = now;
        if app.paused {
            pending = 0.0;
        }
        let size = canvas.output_size()?;
        app.apply(size);
        // With the sound, the game goes a bit faster or slower to keep up with it.
        let length = speaker
            .as_ref()
            .map_or(FRAME, |speaker| FRAME * speaker.pace());
        let mut stepped = false;
        while pending >= length - SLACK {
            pending -= length;
            let held = app.held(&events);
            let input = app.hands.read(held);
            let Some(game) = &mut app.game else { break };
            let mut sounds = Vec::new();
            cues::step(game, input, &mut sounds);
            if let Some(speaker) = &mut speaker {
                speaker.play(&sounds, app.settings.volume);
            }
            stepped = true;
        }
        if stepped {
            app.keep_ranking();
            if now - kept >= SAVE_EACH {
                kept = now;
                app.save(LAST);
            }
        }

        canvas.set_draw_color(Color::BLACK);
        canvas.clear();
        if let Some(game) = &app.game {
            app.frame.edges = app.settings.edges();
            app.frame.draw(game);
            let columns = app.frame.width();
            if screen
                .as_ref()
                .is_none_or(|screen| screen.columns != columns)
            {
                let (picture, blur) = (
                    texture(columns, HEIGHT)?,
                    texture(columns / BLUR, HEIGHT / BLUR)?,
                );
                screen = Some(Screen {
                    columns,
                    picture,
                    blur,
                });
            }
            let Some(Screen { picture, blur, .. }) = &mut screen else {
                continue;
            };
            let (width, height) = (size.0 as f32, size.1 as f32);
            let ratio = shape(columns, app.settings.stretched);
            let h = height.min(width / ratio);
            let w = h * ratio;
            let place = FRect::new((width - w) / 2.0, (height - h) / 2.0, w, h);
            if app.paused && !app.menu.bar {
                blur.update(
                    None,
                    &blurred(&app.frame.pixels, columns),
                    columns / BLUR * 4,
                )?;
                canvas.copy(blur, None, place)?;
            } else {
                let soft = app.settings.soft_pixels;
                picture.set_scale_mode(if soft {
                    ScaleMode::Linear
                } else {
                    ScaleMode::Nearest
                });
                picture.update(None, &app.frame.pixels, columns * 4)?;
                canvas.copy(picture, None, place)?;
            }
        }
        if app.paused {
            letters.draw(&mut canvas, &app.menu.texts(&app.settings), app.menu.bar)?;
        }
        canvas.present();
        // Some systems do not wait for the monitor, for example with the window hidden.
        let spent = start.elapsed().as_secs_f64() - now;
        if spent < 0.003 {
            std::thread::sleep(Duration::from_secs_f64(0.004 - spent));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_picture_behind_the_menu_is_small_and_dark() {
        // Half red and half white.
        let row = [[240, 0, 0, 255]; 16].into_iter().chain([[240; 4]; 16]);
        let picture: Vec<u8> = (0..24).flat_map(|_| row.clone().flatten()).collect();
        let small = blurred(&picture, 32);
        assert_eq!(small.len(), 4 * 3 * 4);
        assert_eq!(small[4..12], [80, 0, 0, 255, 80, 80, 80, 255]);
    }

    #[test]
    fn the_picture_fills_the_window_and_is_never_narrower() {
        assert_eq!(columns((1600, 900), false, true), 384);
        assert_eq!(columns((1600, 900), true, true), 512);
        assert_eq!(columns((900, 1600), true, true), 384);
        let square = columns((1600, 900), true, false);
        assert!((shape(square as usize, false) - 16.0 / 9.0).abs() < 0.01);
    }

    #[test]
    fn launchers_say_where_everything_is() {
        let read = |words: &[&str]| Options::read(words.iter().map(PathBuf::from));
        let expected = Options {
            data: Some("/data".into()),
            language: Some(Language::Spanish),
            rom: Some("a b.zip".into()),
        };
        assert_eq!(
            read(&["--data", "/data", "--lang", "es", "a b.zip"]).unwrap(),
            expected
        );
        assert_eq!(read(&[]).unwrap(), Options::default());
        assert!(read(&["--other"]).is_err() && read(&["--data"]).is_err());
    }
}
