//! The menu, over the game. Here it is decided what it says and does, and not how it is drawn.

use crate::{
    controls::{ACTIONS, Keys},
    language::Language,
    saves::{Kept, LAST, PLACES, now},
    settings::Settings,
};
use sdl3::keyboard::Scancode;

/// Letters that fit in the screen, across and down.
pub const SIZE: (usize, usize) = (48, 28);

/// How the menu is used.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Press {
    Up,
    Down,
    Left,
    Right,
    Accept,
    Back,
    /// Leaves only the chosen option, to see the picture.
    Picture,
}

/// What the menu cannot do by itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Request {
    Play,
    Restart,
    ChooseRom,
    Load(usize),
    Save(usize),
    Delete(usize),
    Quit,
}

/// What a text is, for its color.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Style {
    /// With letters of twice the size.
    Title,
    Normal,
    /// The name of the chosen option, over a bar.
    Chosen,
    /// What is chosen, a value that is not the usual one, or something to look at.
    Bright,
    /// What helps to read the rest.
    Faint,
}

/// Which side of its place a text keeps, as its letters are narrower than what is taken for them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Left,
    Middle,
    Right,
    /// The middle of the screen, without the half letter that its place can be off.
    Screen,
}

/// A piece of text, and where it goes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Text {
    pub at: (usize, usize),
    pub text: String,
    pub style: Style,
    pub side: Side,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Page {
    #[default]
    Main,
    Saves,
    /// What can be done with a slot, and whether it is sure.
    Slot(usize),
    Ask(usize, Deed),
    Picture,
    Controls,
    Mods,
}

/// What loses a saved game.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Deed {
    Save,
    Delete,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Item {
    Play,
    Restart,
    Open(Page),
    Rom,
    Quit,
    Last,
    Slot(usize),
    Load(usize),
    Save(usize),
    Delete(usize),
    Yes(usize, Deed),
    No(usize),
    Title,
    Wide,
    Shape,
    Edges,
    Pixels,
    Fullscreen,
    Volume,
    Fixes,
}

const VOLUME_STEP: u32 = 10;

/// Rows of the page of the controls after the [`ACTIONS`].
const RESET: usize = ACTIONS.len();
const BACK: usize = RESET + 1;

/// The middle of the values of the options.
const VALUES: usize = 33;

#[derive(Debug, Clone, Default)]
pub struct Menu {
    pub language: Language,
    page: Page,
    /// What is chosen in the page: its row, and its column in the one of the controls.
    row: usize,
    column: usize,
    /// Only the chosen option is seen, over the picture.
    pub bar: bool,
    /// The next key is for this action and place.
    waiting: Option<(usize, usize)>,
    /// The saved games were offered before playing.
    offered: bool,
    /// Something that went wrong, or that was done.
    pub message: String,
    /// There is a ROM set.
    pub has_game: bool,
    /// Somebody plays, so there is a game to save.
    pub playing: bool,
    /// What there is in each place.
    pub kept: [Option<Kept>; PLACES],
    /// It is being used with a gamepad.
    pub pad: bool,
}

impl Menu {
    pub fn new(language: Language) -> Self {
        Self {
            language,
            ..Self::default()
        }
    }

    /// Opens it at the start.
    pub fn open(&mut self) {
        self.offered = false;
        self.go(Page::Main);
    }

    /// Before playing, shows the games that can go on. Returns whether there are any.
    pub fn offer(&mut self) -> bool {
        self.offered = self.kept.iter().any(Option::is_some);
        if self.offered {
            self.go(Page::Saves);
        }
        self.offered
    }

    /// Something was saved or deleted in a slot.
    pub fn show_slot(&mut self, slot: usize, message: String) {
        self.go(Page::Saves);
        self.choose(Item::Slot(slot));
        self.message = message;
    }

    fn go(&mut self, page: Page) {
        (self.page, self.row, self.column, self.bar) = (page, 0, 0, false);
        self.message.clear();
    }

    fn choose(&mut self, item: Item) {
        self.row = self
            .items()
            .iter()
            .position(|one| *one == item)
            .unwrap_or(0);
    }

    /// Goes to the page before this one. Returns whether the menu is left.
    fn back(&mut self) -> Option<Request> {
        match self.page {
            Page::Main => return Some(Request::Play),
            Page::Saves if self.offered => return Some(Request::Play),
            Page::Slot(slot) => {
                self.go(Page::Saves);
                self.choose(Item::Slot(slot));
            }
            Page::Ask(slot, _) => self.go(Page::Slot(slot)),
            page => {
                self.go(Page::Main);
                self.choose(Item::Open(page));
            }
        }
        None
    }

    /// What can be chosen in the page. That of the controls is another thing.
    fn items(&self) -> Vec<Item> {
        match self.page {
            Page::Main => {
                let pages = [Page::Picture, Page::Controls, Page::Mods].map(Item::Open);
                let play: &[_] = if self.has_game {
                    &[Item::Play, Item::Open(Page::Saves), Item::Restart]
                } else {
                    &[Item::Rom]
                };
                play.iter()
                    .copied()
                    .chain(pages)
                    .chain([Item::Quit])
                    .collect()
            }
            Page::Saves => {
                // While somebody plays, the last game is that one. Otherwise there is nothing to put in the empty
                // slots, so only the others are seen.
                let last = (!self.playing && self.kept[LAST].is_some()).then_some(Item::Last);
                let slots = (1..PLACES).filter(|slot| self.playing || self.kept[*slot].is_some());
                let title = self.offered.then_some(Item::Title);
                last.into_iter()
                    .chain(slots.map(Item::Slot))
                    .chain(title)
                    .collect()
            }
            Page::Slot(slot) => {
                let save = self.playing.then_some(Item::Save(slot));
                [Item::Load(slot)]
                    .into_iter()
                    .chain(save)
                    .chain([Item::Delete(slot)])
                    .collect()
            }
            Page::Ask(slot, deed) => vec![Item::No(slot), Item::Yes(slot, deed)],
            Page::Picture => vec![
                Item::Wide,
                Item::Shape,
                Item::Edges,
                Item::Pixels,
                Item::Fullscreen,
                Item::Volume,
            ],
            Page::Mods => vec![Item::Fixes],
            Page::Controls => Vec::new(),
        }
    }

    /// A key, before it is used to go around the menu. Returns whether it was for an action.
    pub fn key(&mut self, key: Scancode, settings: &mut Settings) -> bool {
        let Some(place) = self.waiting else {
            return false;
        };
        match key {
            Scancode::Escape => self.waiting = None,
            Scancode::F11 => {}
            _ => {
                settings.keys.set(place, key);
                self.waiting = None;
            }
        }
        true
    }

    /// Goes around the menu.
    pub fn press(&mut self, press: Press, settings: &mut Settings) -> Option<Request> {
        if self.waiting.is_some() {
            // With a gamepad there is no key to press.
            if press == Press::Back {
                self.waiting = None;
            }
            return None;
        }
        if press == Press::Back {
            if std::mem::take(&mut self.bar) {
                return None;
            }
            return self.back();
        }
        if self.page == Page::Controls {
            self.press_controls(press, settings);
            return None;
        }
        let items = self.items();
        // There may be no saved game to choose.
        let item = *items.get(self.row)?;
        let count = items.len();
        match press {
            Press::Up => self.row = (self.row + count - 1) % count,
            Press::Down => self.row = (self.row + 1) % count,
            Press::Picture => self.bar = self.page == Page::Picture && !self.bar,
            Press::Accept => return self.accept(item, settings),
            _ => change(item, settings, press == Press::Left),
        }
        if matches!(press, Press::Up | Press::Down) {
            self.message.clear();
        }
        None
    }

    fn accept(&mut self, item: Item, settings: &mut Settings) -> Option<Request> {
        match item {
            Item::Play | Item::Title => return Some(Request::Play),
            Item::Restart => return Some(Request::Restart),
            Item::Rom => return Some(Request::ChooseRom),
            Item::Quit => return Some(Request::Quit),
            Item::Last => return Some(Request::Load(LAST)),
            Item::Load(slot) => return Some(Request::Load(slot)),
            Item::Slot(slot) if self.kept[slot].is_none() => return Some(Request::Save(slot)),
            Item::Yes(slot, Deed::Save) => return Some(Request::Save(slot)),
            Item::Yes(slot, Deed::Delete) => return Some(Request::Delete(slot)),
            Item::Slot(slot) | Item::No(slot) => self.go(Page::Slot(slot)),
            Item::Save(slot) => self.go(Page::Ask(slot, Deed::Save)),
            Item::Delete(slot) => self.go(Page::Ask(slot, Deed::Delete)),
            Item::Open(page) => self.go(page),
            _ => change(item, settings, false),
        }
        None
    }

    fn press_controls(&mut self, press: Press, settings: &mut Settings) {
        let (row, column) = (&mut self.row, &mut self.column);
        match press {
            Press::Up => *row = (*row + BACK) % (BACK + 1),
            Press::Down => *row = (*row + 1) % (BACK + 1),
            Press::Left | Press::Right => *column = 1 - *column,
            Press::Accept if *row == RESET => settings.keys = Keys::default(),
            Press::Accept if *row == BACK => _ = self.back(),
            Press::Accept => self.waiting = Some((*row, *column)),
            Press::Back | Press::Picture => {}
        }
    }

    fn pick(&self, english: &'static str, spanish: &'static str) -> &'static str {
        self.language.pick(english, spanish)
    }

    fn page_name(&self, page: Page) -> String {
        let slot = self.pick("Slot", "Ranura");
        let name = match page {
            Page::Main if self.has_game => self.pick("Pause", "Pausa"),
            Page::Main => "Ghouls'n Ghosts",
            Page::Saves if self.offered => self.pick("Load game", "Cargar partida"),
            Page::Saves => self.pick("Saved games", "Partidas guardadas"),
            Page::Slot(number) => return format!("{slot} {number}"),
            Page::Ask(number, deed) => {
                let what = match deed {
                    Deed::Save => self.pick("Save in slot", "¿Guardar en la ranura"),
                    Deed::Delete => self.pick("Delete slot", "¿Borrar la ranura"),
                };
                return format!("{what} {number}?");
            }
            Page::Picture => self.pick("Picture and sound", "Imagen y sonido"),
            Page::Controls => self.pick("Controls", "Controles"),
            Page::Mods => "Mods",
        };
        name.into()
    }

    /// What is in a place: the stage and the points.
    fn about(&self, place: usize) -> String {
        let Some(kept) = self.kept[place] else {
            return self.pick("empty", "vacía").into();
        };
        let stage = self.pick("Stage", "Fase");
        format!(
            "{stage} {} · {}",
            kept.stage,
            self.language.number(kept.score)
        )
    }

    /// The name of something that is chosen, without a value.
    fn name(&self, item: Item) -> String {
        let name = match item {
            Item::Play => self.pick("Go on playing", "Seguir jugando"),
            Item::Restart => self.pick("Start again", "Empezar de nuevo"),
            Item::Open(page) => return self.page_name(page),
            Item::Rom => self.pick("Choose the ROM set", "Elegir el set de ROMs"),
            Item::Quit => self.pick("Quit", "Salir"),
            Item::Load(_) => self.pick("Load", "Cargar"),
            Item::Save(_) | Item::Yes(_, Deed::Save) => self.pick("Save here", "Guardar aquí"),
            Item::Delete(_) | Item::Yes(_, Deed::Delete) => self.pick("Delete", "Borrar"),
            Item::No(_) => self.pick("Cancel", "Cancelar"),
            _ => "",
        };
        name.into()
    }

    /// The name of an option, and what it has now.
    fn option(&self, item: Item, settings: &Settings) -> (String, String) {
        let is = |on| {
            if on {
                self.pick("on", "sí")
            } else {
                self.pick("off", "no")
            }
        };
        let (name, value) = match item {
            Item::Slot(slot) => {
                let name = format!("{} {slot}", self.pick("Slot", "Ranura"));
                return (name, self.about(slot));
            }
            Item::Last => (self.pick("Continue", "Continuar"), self.about(LAST)),
            Item::Title => (
                self.pick("Title screen", "Pantalla de título"),
                String::new(),
            ),
            Item::Wide => (
                self.pick("Widescreen", "Pantalla ancha"),
                is(settings.wide).into(),
            ),
            Item::Shape => {
                let square = self.pick("square pixels", "píxeles cuadrados");
                let value = if settings.stretched { "4:3" } else { square };
                (self.pick("Shape", "Forma"), value.into())
            }
            Item::Edges => {
                let value = match settings.edges {
                    0 | 1 => is(settings.edges == 1),
                    _ => self.pick("bright", "luminosos"),
                };
                (self.pick("Soft edges", "Bordes suaves"), value.into())
            }
            Item::Pixels => {
                let value = match settings.soft_pixels {
                    true => self.pick("soft", "suaves"),
                    false => self.pick("sharp", "nítidos"),
                };
                (self.pick("Pixels", "Píxeles"), value.into())
            }
            Item::Fullscreen => (
                self.pick("Full screen", "Pantalla completa"),
                is(settings.fullscreen).into(),
            ),
            Item::Volume => (self.pick("Volume", "Volumen"), settings.volume.to_string()),
            Item::Fixes => (
                self.pick("Fix bugs", "Arreglar fallos"),
                is(settings.fixes).into(),
            ),
            _ => ("", String::new()),
        };
        (name.into(), value)
    }

    /// What something is for.
    fn note(&self, item: Item) -> String {
        let when = |place: usize| {
            let Some(kept) = self.kept[place] else {
                return String::new();
            };
            let lives = match kept.lives {
                1 => self.pick("life", "vida"),
                _ => self.pick("lives", "vidas"),
            };
            let ago = self.language.ago(now().saturating_sub(kept.when));
            format!("{} {lives}, {ago}", kept.lives)
        };
        let note = match item {
            Item::Restart => self.pick(
                "From the title. This game is lost",
                "Desde el título. Esta partida se pierde",
            ),
            Item::Rom => self.pick(
                "The zip file of the ghouls set",
                "El archivo zip del set ghouls",
            ),
            Item::Slot(slot) if self.kept[slot].is_none() => {
                self.pick("Saves the game here", "Guarda aquí la partida")
            }
            Item::Last => return when(LAST),
            Item::Slot(slot) => return when(slot),
            Item::Load(_) if self.playing => self.pick(
                "The current game is lost if it is not saved",
                "La partida actual se pierde si no la has guardado",
            ),
            Item::Save(slot) | Item::Load(slot) | Item::Delete(slot) => return self.about(slot),
            Item::Yes(_, Deed::Delete) | Item::No(_) => {
                self.pick("What is there is lost", "Se pierde lo que hay ahí")
            }
            Item::Yes(_, Deed::Save) => self.pick(
                "It takes the place of what is there",
                "Sustituye a lo que hay ahí",
            ),
            Item::Wide => self.pick(
                "More of the stage at the sides. Enemies come from further away",
                "Más fase a los lados. Los enemigos vienen de más lejos",
            ),
            Item::Shape => self.pick(
                "The original monitor stretched the picture to 4:3",
                "El monitor original estiraba la imagen a 4:3",
            ),
            Item::Edges => self.pick(
                "Rounds the steps of each outline. Bright does not darken it",
                "Redondea los escalones de cada contorno. Luminosos no lo oscurece",
            ),
            Item::Pixels => self.pick(
                "How the pixels grow to fill the window",
                "Cómo crecen los píxeles para llenar la ventana",
            ),
            Item::Fixes => self.pick(
                "A prize that never appears, pots that float, insects out of the screen",
                "Un premio que nunca sale, vasijas que flotan, moscas fuera de la pantalla",
            ),
            _ => "",
        };
        note.into()
    }

    /// What it says.
    pub fn texts(&self, settings: &Settings) -> Vec<Text> {
        let mut texts = Vec::new();
        let mut put = |side, x, y, text: &str, style| {
            texts.push(Text {
                at: (x, y),
                text: text.into(),
                style,
                side,
            });
        };
        let middle = |text: &str| SIZE.0.saturating_sub(text.chars().count()) / 2;
        let items = self.items();
        if !self.bar {
            let title = self.page_name(self.page);
            let at = (SIZE.0 / 2).saturating_sub(title.chars().count());
            put(Side::Screen, at, 2, &title, Style::Title);
        }
        match self.page {
            Page::Controls => self.controls(settings, &mut put),
            Page::Main | Page::Slot(_) | Page::Ask(..) => {
                for (i, item) in items.iter().enumerate() {
                    let text = self.name(*item);
                    let style = if i == self.row {
                        Style::Bright
                    } else {
                        Style::Normal
                    };
                    let y = SIZE.1 / 2 - items.len() + 2 * i;
                    put(Side::Screen, middle(&text), y, &text, style);
                }
            }
            _ if items.is_empty() => {
                let text = self.pick("There are no saved games", "No hay partidas guardadas");
                put(
                    Side::Screen,
                    middle(text),
                    SIZE.1 / 2 - 1,
                    text,
                    Style::Normal,
                );
            }
            _ => {
                for (i, item) in items.iter().enumerate() {
                    let chosen = i == self.row;
                    if self.bar && !chosen {
                        continue;
                    }
                    let y = if self.bar { 21 } else { 7 + 2 * i };
                    let (name, value) = self.option(*item, settings);
                    let style = if chosen { Style::Chosen } else { Style::Normal };
                    put(Side::Left, 8, y, &name, style);
                    if value.is_empty() {
                        continue;
                    }
                    let length = value.chars().count();
                    let usual = self.option(*item, &Settings::default()).1 == value;
                    let x = VALUES - length / 2;
                    let style = if usual { Style::Normal } else { Style::Bright };
                    put(Side::Middle, x, y, &value, style);
                    if chosen && !matches!(item, Item::Slot(_) | Item::Last) {
                        put(Side::Right, x - 2, y, "‹", Style::Bright);
                        put(Side::Left, x + length / 2 * 2 + 1, y, "›", Style::Bright);
                    }
                }
            }
        }
        let note = items
            .get(self.row)
            .map_or(String::new(), |item| self.note(*item));
        let mut lines = wrap(&note, SIZE.0 - 1);
        lines.truncate(2);
        let first = 25 - lines.len();
        for (y, line) in (first..).zip(lines) {
            put(Side::Screen, middle(&line), y, &line, Style::Faint);
        }
        if !self.bar && self.page != Page::Controls {
            for (y, line) in (20..23).zip(wrap(&self.message, SIZE.0 - 4)) {
                put(Side::Screen, middle(&line), y, &line, Style::Bright);
            }
        }
        self.hints(&mut put);
        texts
    }

    /// The buttons that do something now.
    fn hints(&self, put: &mut impl FnMut(Side, usize, usize, &str, Style)) {
        let [accept, back, picture] = match (self.pad, self.language) {
            (true, _) => ["A", "B", "X"],
            (_, Language::English) => ["Enter", "Esc", "C"],
            (_, Language::Spanish) => ["Intro", "Esc", "C"],
        };
        let choose = (accept, self.pick("choose", "elegir"));
        let change = (accept, self.pick("change", "cambiar"));
        let back_ = (back, self.pick("back", "volver"));
        let hints = match self.page {
            _ if self.waiting.is_some() => vec![(back, self.pick("cancel", "cancelar"))],
            Page::Main if self.has_game => vec![choose, (back, self.pick("play", "jugar"))],
            Page::Main => vec![choose],
            Page::Saves if self.offered => {
                vec![
                    choose,
                    (back, self.pick("title screen", "pantalla de título")),
                ]
            }
            Page::Saves | Page::Slot(_) | Page::Ask(..) => vec![choose, back_],
            Page::Picture if !self.bar => {
                vec![
                    change,
                    back_,
                    (picture, self.pick("see the picture", "ver la imagen")),
                ]
            }
            _ => vec![change, back_],
        };
        let length = |(key, what): &(&str, &str)| key.chars().count() + 1 + what.chars().count();
        let all = hints.iter().map(length).sum::<usize>() + 3 * (hints.len() - 1);
        let mut x = (SIZE.0 - all) / 2;
        for one in hints {
            put(Side::Right, x, 26, one.0, Style::Bright);
            put(Side::Left, x + one.0.len() + 1, 26, one.1, Style::Normal);
            x += length(&one) + 3;
        }
    }

    fn controls(&self, settings: &Settings, put: &mut impl FnMut(Side, usize, usize, &str, Style)) {
        let names = [
            ("Up", "Arriba"),
            ("Down", "Abajo"),
            ("Left", "Izquierda"),
            ("Right", "Derecha"),
            ("Throw", "Lanzar"),
            ("Jump", "Saltar"),
            ("Start", "Start"),
        ];
        let style = |chosen| if chosen { Style::Bright } else { Style::Normal };
        for (row, ((english, spanish), keys)) in names.iter().zip(&settings.keys.0).enumerate() {
            let y = 5 + 2 * row;
            put(
                Side::Left,
                6,
                y,
                self.pick(english, spanish),
                style(row == self.row),
            );
            for (column, key) in keys.iter().enumerate() {
                let text = if self.waiting == Some((row, column)) {
                    "…"
                } else {
                    self.key_name(*key)
                };
                let text: String = text.chars().take(13).collect();
                let chosen = (self.row, self.column) == (row, column);
                put(Side::Left, 19 + 14 * column, y, &text, style(chosen));
            }
        }
        let reset = self.pick("Default keys", "Teclas originales");
        put(Side::Left, 6, 20, reset, style(self.row == RESET));
        put(
            Side::Left,
            6,
            22,
            self.pick("Done", "Listo"),
            style(self.row == BACK),
        );
        let (help, style) = if self.waiting.is_some() {
            (
                self.pick("Press the new key", "Pulsa la tecla nueva"),
                Style::Bright,
            )
        } else {
            let pad = self.pick(
                "Gamepad: A jumps, X or B throws, Start opens this",
                "Mando: A salta, X o B lanza, Start abre esto",
            );
            (pad, Style::Faint)
        };
        put(
            Side::Screen,
            SIZE.0.saturating_sub(help.chars().count()) / 2,
            24,
            help,
            style,
        );
    }

    fn key_name(&self, key: Option<Scancode>) -> &'static str {
        match key {
            None => "—",
            Some(Scancode::Up) => "↑",
            Some(Scancode::Down) => "↓",
            Some(Scancode::Left) => "←",
            Some(Scancode::Right) => "→",
            Some(Scancode::Space) => self.pick("Space", "Espacio"),
            Some(Scancode::Return) => self.pick("Enter", "Intro"),
            Some(Scancode::LCtrl) => self.pick("Left Ctrl", "Ctrl izq."),
            Some(Scancode::RCtrl) => self.pick("Right Ctrl", "Ctrl der."),
            Some(Scancode::LShift) => self.pick("Left Shift", "Mayús izq."),
            Some(Scancode::RShift) => self.pick("Right Shift", "Mayús der."),
            Some(key) => key.name(),
        }
    }
}

/// The next value of an option, or the previous one.
fn change(item: Item, settings: &mut Settings, back: bool) {
    match item {
        Item::Wide => settings.wide ^= true,
        Item::Shape => settings.stretched ^= true,
        Item::Edges => settings.edges = (settings.edges + if back { 2 } else { 1 }) % 3,
        Item::Pixels => settings.soft_pixels ^= true,
        Item::Fullscreen => settings.fullscreen ^= true,
        Item::Fixes => settings.fixes ^= true,
        // It does not jump from one end to the other.
        Item::Volume if back => settings.volume = settings.volume.saturating_sub(VOLUME_STEP),
        Item::Volume => settings.volume = (settings.volume + VOLUME_STEP).min(100),
        _ => {}
    }
}

/// Cuts a text in lines, by its spaces when it can.
fn wrap(text: &str, width: usize) -> Vec<String> {
    let mut lines = Vec::<String>::new();
    for word in text.split_whitespace() {
        let letters: Vec<_> = word.chars().collect();
        for part in letters.chunks(width) {
            let part: String = part.iter().collect();
            match lines.last_mut() {
                Some(line) if line.chars().count() + 1 + part.chars().count() <= width => {
                    line.push(' ');
                    line.push_str(&part);
                }
                _ => lines.push(part),
            }
        }
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEPT: Kept = Kept {
        stage: 3,
        score: 12_400,
        lives: 1,
        when: 0,
    };

    fn menu(playing: bool, full: &[usize]) -> Menu {
        let kept = std::array::from_fn(|place| full.contains(&place).then_some(KEPT));
        Menu {
            has_game: true,
            playing,
            kept,
            ..Menu::default()
        }
    }

    fn presses(menu: &mut Menu, presses: &[Press]) -> Option<Request> {
        let mut settings = Settings::default();
        presses
            .iter()
            .fold(None, |_, press| menu.press(*press, &mut settings))
    }

    fn says(menu: &Menu, text: &str) -> bool {
        menu.texts(&Settings::default())
            .iter()
            .any(|one| one.text.contains(text))
    }

    #[test]
    fn a_game_is_saved_in_an_empty_slot_at_once_and_in_a_full_one_after_asking() {
        use Press::{Accept, Back, Down};
        let mut menu = menu(true, &[LAST, 2]);
        menu.open();
        presses(&mut menu, &[Down, Accept]);
        // The last game is the one that is played.
        assert_eq!(menu.items(), [1, 2, 3, 4, 5].map(Item::Slot));
        assert_eq!(presses(&mut menu, &[Accept]), Some(Request::Save(1)));
        assert!(says(&menu, "Stage 3 · 12,400"));
        assert_eq!(presses(&mut menu, &[Down, Accept, Down, Accept]), None);
        assert_eq!(menu.items()[menu.row], Item::No(2));
        assert_eq!(presses(&mut menu, &[Down, Accept]), Some(Request::Save(2)));
        // Back by the same way.
        assert_eq!(presses(&mut menu, &[Back, Back]), None);
        assert_eq!((menu.page, menu.row), (Page::Saves, 1));
        assert_eq!(presses(&mut menu, &[Back, Back]), Some(Request::Play));
    }

    #[test]
    fn saved_games_are_offered_before_playing() {
        use Press::{Accept, Back, Down, Up};
        assert!(!menu(false, &[]).offer());
        let mut menu = menu(false, &[LAST, 4]);
        assert!(menu.offer() && says(&menu, "1 life") && says(&menu, "Load game"));
        assert_eq!(menu.items(), [Item::Last, Item::Slot(4), Item::Title]);
        assert_eq!(presses(&mut menu, &[Accept]), Some(Request::Load(LAST)));
        assert_eq!(presses(&mut menu, &[Back]), Some(Request::Play));
        presses(&mut menu, &[Down, Accept]);
        assert_eq!(menu.items(), [Item::Load(4), Item::Delete(4)]);
        assert_eq!(
            presses(&mut menu, &[Up, Accept, Down, Accept]),
            Some(Request::Delete(4))
        );
    }

    #[test]
    fn without_saved_games_there_is_nothing_to_choose() {
        let mut menu = menu(false, &[]);
        menu.go(Page::Saves);
        assert!(says(&menu, "no saved games"));
        assert_eq!(
            presses(&mut menu, &[Press::Down, Press::Accept, Press::Left]),
            None
        );
    }

    #[test]
    fn a_key_is_changed() {
        let (mut menu, mut settings) = (menu(false, &[]), Settings::default());
        menu.go(Page::Controls);
        for press in [Press::Right, Press::Accept] {
            menu.press(press, &mut settings);
        }
        assert!(menu.key(Scancode::W, &mut settings) && !menu.key(Scancode::S, &mut settings));
        assert_eq!(settings.keys.0[0], [Some(Scancode::Up), Some(Scancode::W)]);
        for press in [Press::Up, Press::Up, Press::Accept] {
            menu.press(press, &mut settings);
        }
        assert_eq!(settings.keys, Keys::default());
        // With a gamepad there is no key, but it can be left.
        for press in [Press::Down, Press::Down, Press::Accept, Press::Back] {
            menu.press(press, &mut settings);
        }
        assert_eq!((menu.waiting, menu.page), (None, Page::Controls));
    }

    #[test]
    fn options_change_to_both_sides() {
        let mut settings = Settings::default();
        change(Item::Edges, &mut settings, true);
        change(Item::Volume, &mut settings, false);
        assert_eq!((settings.edges, settings.volume), (2, 100));
        change(Item::Volume, &mut settings, true);
        change(Item::Edges, &mut settings, false);
        assert_eq!((settings.edges, settings.volume), (0, 90));
    }

    #[test]
    fn everything_has_a_place_in_the_screen() {
        let pages = [
            Page::Main,
            Page::Saves,
            Page::Slot(2),
            Page::Ask(2, Deed::Save),
            Page::Picture,
            Page::Controls,
            Page::Mods,
        ];
        for language in [Language::English, Language::Spanish] {
            for page in pages {
                let mut menu = Menu {
                    language,
                    ..menu(true, &[1, 2])
                };
                menu.go(page);
                for row in 0..menu.items().len().max(1) {
                    menu.row = row;
                    for Text {
                        at, text, style, ..
                    } in menu.texts(&Settings::default())
                    {
                        // The letters are narrower than what is counted, most of all in lower case.
                        let times = if style == Style::Title { 2 } else { 1 };
                        let end = at.0 + text.chars().count() * times;
                        assert!(end <= SIZE.0 + 2 && at.1 < SIZE.1, "{text}");
                    }
                }
            }
        }
    }
}
