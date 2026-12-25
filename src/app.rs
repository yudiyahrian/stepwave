//! The window: strings with notes on them, and everything that makes them sound different.

use crate::audio::{self, Audio};
use crate::edit::{self, Stroke};
use crate::songs::Example;
use crate::strings::{self, Steps, Swing};
use crate::theme::{self, Cut as _, Dial, Look, Turn};
use crate::{share, wav};
use egui::{
    Align2, Color32, Context, CursorIcon, Key, Modifiers, PointerButton, Pos2, Rangef, Rect, Response, Role, Sense, Ui,
    WidgetInfo, pos2, vec2,
};
use stepwave_engine::song::{FASTEST, HOLD, PATTERNS, Pattern, SLOWEST, STEPS, Scale, Song, TRACKS, Track};
use stepwave_engine::{Command, Report};

const LETTERS: [&str; PATTERNS] = ["A", "B", "C", "D"];
const KEYS: [&str; 12] = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];
const LOUDNESS: [&str; 3] = ["Soft", "Normal", "Hard"];
#[cfg(not(target_arch = "wasm32"))]
const HOME: &str = "https://www.yudiya.my.id/demos/stepwave";

/// On a small screen, one after the other.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    Beat,
    Sound,
    Song,
}

/// Where a stroke of the pointer began. It stays there until the pointer is let go.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Place {
    Strings,
    Roll,
}

/// Where the song is. The audio thread says it about 50 times a second, and in between the hand
/// moves on by itself.
#[derive(Default)]
struct Hand {
    playing: bool,
    pattern: usize,
    /// Steps since the start of the pattern.
    at: f32,
}

impl Hand {
    fn hear(&mut self, report: &Report, late: f32) {
        let heard = report.step - late;
        let round = STEPS as f32;
        let error = (heard - self.at + round / 2.0).rem_euclid(round) - round / 2.0;
        self.at = if self.playing && error.abs() < 0.5 { self.at + error * 0.1 } else { heard };
        (self.playing, self.pattern) = (report.playing, report.pattern);
    }

    fn go(&mut self, steps: f32) {
        if self.playing {
            self.at += steps;
            if self.at >= STEPS as f32 {
                self.at -= STEPS as f32;
            }
        }
    }
}

pub struct Stepwave {
    song: Song,
    muted: [bool; TRACKS],
    /// What the engine was told last.
    sent: Option<Song>,
    /// A sound to hear once, to know what it is like.
    taste: Option<(Track, u8)>,
    audio: Audio,
    playing: bool,
    /// Plays all patterns in a row instead of the same one again and again.
    all: bool,
    pattern: usize,
    track: Track,
    hand: Hand,
    stroke: Option<(Place, Stroke)>,
    past: Vec<Song>,
    future: Vec<Song>,
    copied: Option<Pattern>,
    message: Option<(String, f64)>,
    page: Page,
    calm: bool,
    now: f64,
    /// Until then the strings may still swing.
    awake: f64,
    last_change: f64,
    #[cfg(target_arch = "wasm32")]
    address: Address,
}

/// The song in the address of the page.
#[cfg(target_arch = "wasm32")]
struct Address {
    read: String,
    is_new: bool,
}

impl Stepwave {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        Self::with(&cc.egui_ctx, Audio::new())
    }

    /// Without a sound card, for tests.
    pub fn silent(ctx: &Context) -> Self {
        Self::with(ctx, Audio::silent())
    }

    fn with(ctx: &Context, audio: Audio) -> Self {
        theme::install(ctx);
        Self {
            song: Example::NightMarket.song(),
            muted: [false; TRACKS],
            sent: None,
            taste: None,
            audio,
            playing: false,
            all: true,
            pattern: 0,
            track: Track::Saron,
            hand: Hand::default(),
            stroke: None,
            past: Vec::new(),
            future: Vec::new(),
            copied: None,
            message: None,
            page: Page::Beat,
            calm: audio::calm(),
            now: 0.0,
            awake: 0.0,
            last_change: 0.0,
            #[cfg(target_arch = "wasm32")]
            address: Address { read: String::new(), is_new: true },
        }
    }

    pub fn song(&self) -> &Song {
        &self.song
    }

    pub fn is_playing(&self) -> bool {
        self.playing
    }

    /// Steps since the start of the pattern that plays.
    pub fn step(&self) -> f32 {
        self.hand.at
    }

    // ---- what can happen to a song

    /// Changes the song. `first` is the start of something that is undone in one go.
    fn change(&mut self, first: bool, change: impl FnOnce(&mut Song)) {
        let before = self.song;
        change(&mut self.song);
        if self.song == before {
            return;
        }
        if first {
            if self.past.len() == 200 {
                self.past.remove(0);
            }
            self.past.push(before);
            self.future.clear();
        }
        self.touched();
    }

    fn touched(&mut self) {
        self.last_change = self.now;
        #[cfg(target_arch = "wasm32")]
        {
            self.address.is_new = false;
        }
    }

    fn undo(&mut self) {
        if let Some(song) = self.past.pop() {
            self.future.push(std::mem::replace(&mut self.song, song));
            self.touched();
        }
    }

    fn redo(&mut self) {
        if let Some(song) = self.future.pop() {
            self.past.push(std::mem::replace(&mut self.song, song));
            self.touched();
        }
    }

    fn open(&mut self, song: Song) {
        self.change(true, |now| *now = song);
        self.muted = [false; TRACKS];
        if song.is_silent(self.pattern) || self.all {
            self.pattern = 0;
        }
        self.choose(self.pattern, self.all);
    }

    fn play_or_stop(&mut self) {
        self.playing = !self.playing;
        if self.playing {
            self.say_song();
            let first = if self.all && self.song.is_silent(self.pattern) {
                self.song.after(self.pattern)
            } else {
                self.pattern
            };
            self.audio.send(Command::Choose { pattern: first as u8, all: self.all });
            self.audio.send(Command::Play);
        } else {
            self.audio.send(Command::Stop);
            self.awake = self.now + 6.0;
        }
    }

    fn choose(&mut self, pattern: usize, all: bool) {
        (self.pattern, self.all) = (pattern, all);
        self.audio.send(Command::Choose { pattern: pattern as u8, all });
    }

    fn select(&mut self, track: Track) {
        self.track = track;
    }

    fn mute(&mut self, track: Track) {
        self.muted[track as usize] ^= true;
    }

    fn say(&mut self, text: impl Into<String>) {
        self.message = Some((text.into(), self.now + 5.0));
    }

    /// Tells the engine about the song, if it is not up to date.
    fn say_song(&mut self) {
        let mut song = self.song;
        for (sound, muted) in song.sounds.iter_mut().zip(self.muted) {
            if muted {
                sound.level = 0;
            }
        }
        if self.sent != Some(song) {
            self.audio.send(Command::Song(song));
            self.sent = Some(song);
        }
        if let Some((track, value)) = self.taste.take()
            && !self.playing
        {
            self.audio.send(Command::Try { track, value });
            self.awake = self.now + 4.0;
        }
    }

    /// Moves the hand and the strings on.
    fn listen(&mut self, seconds: f32) {
        let speed = f32::from(self.song.tempo) / 15.0;
        let is_new = self.audio.listen(seconds);
        self.hand.go(seconds * speed);
        if is_new {
            self.hand.hear(self.audio.report(), self.audio.latency() * speed);
        }
        if self.all && self.playing && self.hand.playing && self.stroke.is_none() {
            self.pattern = self.hand.pattern;
        }
    }

    // ---- links and files

    fn link(&self) -> String {
        #[cfg(target_arch = "wasm32")]
        let home = audio::home();
        #[cfg(not(target_arch = "wasm32"))]
        let home = HOME;
        format!("{home}#s={}", share::to_link(&self.song))
    }

    fn copy_link(&mut self, ui: &Ui) {
        ui.copy_text(self.link());
        self.say("Link copied. Whoever opens it hears this song.");
    }

    fn save(&mut self) {
        let text = audio::save("stepwave.wav", &wav::export(&self.song, 2));
        self.say(text);
    }

    /// Opens the song in the address, at the start and whenever somebody changes the address.
    #[cfg(target_arch = "wasm32")]
    fn read_address(&mut self, address: &str) {
        if self.address.read == address {
            return;
        }
        address.clone_into(&mut self.address.read);
        let Some(link) = address.trim_start_matches('#').strip_prefix("s=") else { return };
        // It is what this page has just written there itself.
        if link == share::to_link(&self.song) {
            return;
        }
        match share::from_link(link) {
            Some(song) => {
                self.open(song);
                self.address.is_new = true;
            }
            None => self.say("This link is broken, so here is another song. Ask for the link again."),
        }
    }

    /// Writes the song into the address, but not while it still changes.
    #[cfg(target_arch = "wasm32")]
    fn write_address(&mut self, ctx: &Context) {
        if self.address.is_new {
            return;
        }
        let wait = self.last_change + 0.7 - self.now;
        if wait > 0.0 {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(wait));
            return;
        }
        self.address.is_new = true;
        audio::keep(&format!("#s={}", share::to_link(&self.song)));
    }

    // ---- the screen

    pub fn show(&mut self, ui: &mut Ui) {
        let (now, seconds) = ui.input(|input| (input.time, input.stable_dt.min(0.1)));
        self.now = now;
        self.listen(seconds);
        self.keys(ui);
        let screen = ui.max_rect();
        ui.painter().rect_filled(screen, 0.0, theme::LEAF);
        if screen.width() >= 1000.0 && screen.height() >= 640.0 {
            self.wide(ui, screen);
        } else {
            self.small(ui, screen);
        }
        self.say_song();
        if self.playing || now < self.awake {
            ui.request_repaint();
        } else if let Some((_, end)) = self.message {
            ui.ctx().request_repaint_after(std::time::Duration::from_secs_f64((end - now).max(0.0)));
        }
        if self.message.as_ref().is_some_and(|(_, end)| now >= *end) {
            self.message = None;
        }
    }

    fn keys(&mut self, ui: &Ui) {
        let pressed = |modifiers, key| ui.input_mut(|input| input.consume_key(modifiers, key));
        // Redo first, because without shift it would look like undo.
        if pressed(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z) || pressed(Modifiers::COMMAND, Key::Y) {
            self.redo();
        } else if pressed(Modifiers::COMMAND, Key::Z) {
            self.undo();
        }
        // A focused button already answers to the space bar.
        if ui.memory(|memory| memory.focused().is_none()) && pressed(Modifiers::NONE, Key::Space) {
            self.play_or_stop();
        }
        for (n, key) in [Key::Num1, Key::Num2, Key::Num3, Key::Num4].into_iter().enumerate() {
            if pressed(Modifiers::NONE, key) {
                self.choose(n, false);
            }
        }
        if pressed(Modifiers::NONE, Key::M) {
            self.mute(self.track);
        }
    }

    /// What there is to say right now.
    fn status(&self) -> String {
        if let Some(problem) = self.audio.problem() {
            return problem;
        }
        match &self.message {
            Some((text, _)) => text.clone(),
            None if self.playing => "Click on a string to put a note there or take it away.".to_owned(),
            None => "Press play, then change whatever you like while it plays.".to_owned(),
        }
    }

    fn wide(&mut self, ui: &Ui, screen: Rect) {
        let painter = ui.painter();
        let mut screen = screen.shrink2(vec2(24.0, 0.0));

        let mut top = screen.cut_top(74.0).shrink2(vec2(0.0, 17.0));
        let title = painter.text(top.left_center(), Align2::LEFT_CENTER, "Stepwave", theme::fat(37.0), theme::COCONUT);
        top.cut_left(title.width() + 26.0);
        self.play_button(ui, top.cut_left(106.0));
        let mut next = |width: f32, gap: f32| {
            let rect = top.cut_right(width);
            top.cut_right(gap);
            rect
        };
        if theme::button(ui, next(98.0, 8.0), "Save WAV", Look::Plain).clicked() {
            self.save();
        }
        if theme::button(ui, next(98.0, 20.0), "Copy link", Look::Plain).clicked() {
            self.copy_link(ui);
        }
        self.undo_and_redo(ui, next(64.0, 8.0), next(64.0, 20.0));
        let songs = theme::button(ui, next(76.0, 20.0), "Songs", Look::Plain);
        if let Some(example) = menu(&songs, Example::ALL.map(|example| (example, example.name())), None) {
            self.open(example.song());
        }
        top.cut_left(20.0);
        paragraph(ui, top, &self.status(), 16.0, theme::SOFT);

        let bar = screen.cut_top(46.0);
        self.song_bar(ui, bar.with_max_y(bar.max.y - 10.0));

        screen.max.y -= 16.0;
        let sound = screen.cut_bottom((screen.height() * 0.4).clamp(262.0, 340.0));
        screen.max.y -= 8.0;
        let left = 236.0;
        let steps = Steps::new(Rangef::new(screen.left() + left, screen.right() - 8.0), 14.0);
        self.strings(ui, screen, steps, Some(left));
        self.sound_panel(ui, sound, steps, left);
    }

    fn play_button(&mut self, ui: &Ui, rect: Rect) {
        if theme::button(ui, rect, if self.playing { "Stop" } else { "Play" }, Look::Main).clicked() {
            self.play_or_stop();
        }
    }

    fn undo_and_redo(&mut self, ui: &Ui, redo: Rect, undo: Rect) {
        if theme::button(ui, undo, "Undo", Look::on_if(!self.past.is_empty())).clicked() {
            self.undo();
        }
        if theme::button(ui, redo, "Redo", Look::on_if(!self.future.is_empty())).clicked() {
            self.redo();
        }
    }

    /// The four patterns and what plays, then a menu for the one that is shown.
    fn patterns(&mut self, ui: &Ui, mut bar: Rect, width: f32) -> Rect {
        for (n, letter) in LETTERS.into_iter().enumerate() {
            let rect = bar.cut_left(width);
            bar.cut_left(6.0);
            let chosen = self.pattern == n;
            let response = theme::button(ui, rect, letter, Look::chosen_if(chosen));
            response.widget_info(|| WidgetInfo::selected(Role::Button, true, chosen, format!("Pattern {letter}")));
            if response.clicked() {
                self.choose(n, false);
            }
            if self.playing && self.hand.pattern == n {
                let ink = if chosen { theme::INK } else { theme::SYRUP };
                ui.painter().circle_filled(rect.center_bottom() - vec2(0.0, 6.0), 2.5, ink);
            } else if !self.song.is_silent(n) {
                let ink = if chosen { theme::INK } else { theme::SOFT };
                ui.painter().circle_filled(rect.center_bottom() - vec2(0.0, 6.0), 1.5, ink);
            }
        }
        let response = theme::button(ui, bar.cut_left(width + 22.0), "Chain", Look::chosen_if(self.all));
        if response.on_hover_text("Play all patterns one after the other").clicked() {
            self.choose(self.pattern, !self.all);
        }
        bar.cut_left(6.0);
        let edit = theme::button(ui, bar.cut_left(width + 22.0), "Edit", Look::Plain);
        let letter = LETTERS[self.pattern];
        let names = [format!("Copy {letter}"), format!("Paste into {letter}"), format!("Clear {letter}")];
        let count = if self.copied.is_some() { [0, 2, 1].as_slice() } else { [0, 2].as_slice() };
        let options = count.iter().map(|&n| (n, names[n].as_str()));
        let n = self.pattern;
        match menu(&edit, options, None) {
            Some(0) => self.copied = Some(self.song.patterns[n]),
            Some(1) => {
                let copied = self.copied;
                self.change(true, |song| song.patterns[n] = copied.unwrap_or(song.patterns[n]));
            }
            Some(_) => self.change(true, |song| song.patterns[n] = Default::default()),
            None => {}
        }
        bar
    }

    fn song_bar(&mut self, ui: &Ui, bar: Rect) {
        let mut bar = self.patterns(ui, bar, 38.0);
        let scale = theme::button(ui, bar.cut_right(92.0), self.song.scale.name(), Look::Plain);
        if let Some(scale) = menu(&scale, Scale::ALL.map(|scale| (scale, scale.name())), Some(self.song.scale)) {
            self.change(true, |song| song.scale = scale);
        }
        bar.cut_right(6.0);
        let key = format!("Key {}", KEYS[usize::from(self.song.root)]);
        let key = theme::button(ui, bar.cut_right(72.0), &key, Look::Plain);
        if let Some(root) = menu(&key, (0..12).zip(KEYS), Some(self.song.root)) {
            self.change(true, |song| song.root = root);
        }
        bar.cut_right(22.0);
        bar.cut_left(22.0);
        let gap = 16.0;
        let extra = (bar.width() - 480.0 - 2.0 * gap).max(0.0) * 0.4;
        bar.cut_left(extra);
        for (rect, (dial, value)) in bar.columns(3, gap).zip(self.song_dials()) {
            let mut rect = rect;
            let font = theme::body(15.0);
            let label = ui.painter().text(rect.left_center(), Align2::LEFT_CENTER, dial.label, font, theme::SOFT);
            rect.cut_left(label.width() + 4.0);
            let number = rect.cut_right(26.0);
            ui.painter().text(number.right_center(), Align2::RIGHT_CENTER, value, theme::bold(15.0), theme::COCONUT);
            let turn = dial.line(ui, rect, value);
            self.turn_song(dial.label, turn);
        }
    }

    fn song_dials(&self) -> [(Dial<'static>, u8); 3] {
        let dial = |name, label, range| Dial { name, label, range, color: theme::COCONUT };
        [
            (dial("Tempo in beats per minute", "Tempo", (SLOWEST, FASTEST)), self.song.tempo),
            (dial("Swing", "Swing", (0, 100)), self.song.swing),
            (dial("Pump, how much the kick pushes the others aside", "Pump", (0, 100)), self.song.pump),
        ]
    }

    fn turn_song(&mut self, label: &str, turn: Option<Turn>) {
        let Some(Turn { value, first }) = turn else { return };
        self.change(first, |song| match label {
            "Tempo" => song.tempo = value,
            "Swing" => song.swing = value,
            _ => song.pump = value,
        });
    }

    /// One string for everything together, and one for each instrument. With `left`, their names
    /// are next to them, without it above them.
    fn strings(&mut self, ui: &Ui, mut area: Rect, steps: Steps, left: Option<f32>) {
        let unit = area.height() / (TRACKS as f32 + 1.25);
        let painter = ui.painter();
        let playing = self.hand.playing && self.hand.pattern == self.pattern;
        let x = playing.then(|| steps.hand(self.hand.at, self.song.swing));
        let whole = area;

        let master = area.cut_top(unit * 1.25);
        let calm = if self.calm { 0.35 } else { 1.0 };
        let report = self.audio.report();
        let swing = Swing::new(&report.master, steps.span(), master.center().y, unit * 0.56 * calm);
        let selected = area.min.y + self.track as usize as f32 * unit;
        let selected = Rect::from_x_y_ranges(area.x_range(), selected..=selected + unit);
        painter.rect_filled(selected.expand2(vec2(12.0, 0.0)), 12.0, theme::LEAF_DARK);
        for step in (4..STEPS).step_by(4) {
            // The veins of the leaf are where the beats are.
            let between =
                (steps.cell(step - 1, Rangef::EVERYTHING).right() + steps.cell(step, Rangef::EVERYTHING).left()) / 2.0;
            painter.vline(between, whole.y_range().shrink(4.0), (2.0, theme::LEAF_LIGHT));
        }
        swing.paint(painter, egui::Stroke::new(3.0, theme::COCONUT));
        for step in 0..STEPS {
            strings::knot(painter, swing.at(steps.center(step)), step % 4 == 0, 1.3);
        }
        if left.is_some() {
            let at = master.left_center() + vec2(4.0, 0.0);
            painter.text(at, Align2::LEFT_CENTER, "All together", theme::fat(21.0), theme::COCONUT);
        }

        for track in Track::ALL {
            let mut row = area.cut_top(unit);
            let samples = &self.audio.report().tracks[track as usize];
            let y = if left.is_some() { row.center().y } else { row.center().y + 9.0 };
            let swing = Swing::new(samples, steps.span(), y, unit * 0.5 * calm);
            let beads = self.beads(ui, row, track, steps, &swing);
            if let Some(left) = left {
                self.track_label(ui, row.cut_left(left), track);
            } else {
                let name = Rect::from_min_size(row.min, vec2(92.0, 24.0));
                if self.name(ui, name, track, 16.0).clicked() {
                    self.select(track);
                    self.page = Page::Sound;
                }
            }
            self.draw(ui, Place::Strings, track, &beads, steps, |_| None);
        }

        if let Some(x) = x {
            painter.vline(x, whole.y_range().shrink(6.0), (2.0, theme::COCONUT.gamma_multiply(0.75)));
            strings::bead(painter, swing.under(x, 9.0), 10.0, theme::SYRUP, 0.0);
        }
    }

    /// The name of a track. A click on it shows its sound.
    fn name(&self, ui: &Ui, rect: Rect, track: Track, size: f32) -> Response {
        let response = ui.interact(rect, ui.scope_id().with(("name", track.name())), Sense::click());
        response.widget_info(|| WidgetInfo::selected(Role::Button, true, self.track == track, track.name()));
        let muted = self.muted[track as usize];
        let ink = if muted { theme::SOFT.gamma_multiply(0.6) } else { theme::candy(track) };
        let ink = if response.hovered() || response.has_focus() { theme::COCONUT } else { ink };
        let at = rect.left_center() + vec2(4.0, 0.0);
        ui.painter().text(at, Align2::LEFT_CENTER, track.name(), theme::fat(size), ink);
        response.on_hover_cursor(CursorIcon::PointingHand)
    }

    /// Name, switch and level of a track.
    fn track_label(&mut self, ui: &Ui, mut rect: Rect, track: Track) {
        rect.cut_right(22.0);
        let level = rect.cut_right(104.0);
        let color = theme::candy(track);
        let place = Rect::from_center_size(rect.left_center() + vec2(12.0, 0.0), vec2(26.0, 26.0));
        let switch = ui.interact(place, ui.scope_id().with(("mute", track.name())), Sense::click());
        let muted = self.muted[track as usize];
        let text = format!("Mute {}", track.name());
        switch.widget_info(|| WidgetInfo::selected(Role::Switch, true, muted, &text));
        let ring = if switch.hovered() || switch.has_focus() { theme::COCONUT } else { color };
        ui.painter().circle_stroke(place.center(), 7.0, egui::Stroke::new(2.0, ring));
        if !muted {
            ui.painter().circle_filled(place.center(), 4.0, color);
        }
        if switch.on_hover_text(if muted { "Let it play" } else { "Mute" }).clicked() {
            self.mute(track);
        }
        rect.cut_left(28.0);
        if self.name(ui, rect, track, 21.0).clicked() {
            self.select(track);
        }
        let name = format!("Level of {}", track.name());
        let color = if muted { color.gamma_multiply(0.4) } else { color };
        let dial = Dial { name: &name, label: "Level", range: (0, 100), color };
        if let Some(turn) = dial.line(ui, level, self.song.sounds[track as usize].level) {
            self.change(turn.first, |song| song.sounds[track as usize].level = turn.value);
        }
    }

    /// Paints a string with its notes, and returns the place where it can be touched.
    fn beads(&self, ui: &Ui, row: Rect, track: Track, steps: Steps, swing: &Swing) -> Rect {
        let painter = ui.painter();
        let muted = self.muted[track as usize];
        let opacity = if muted { 0.35 } else { 1.0 };
        let color = theme::candy(track).gamma_multiply(opacity);
        swing.paint(painter, egui::Stroke::new(2.0, theme::COCONUT.gamma_multiply(0.85 * opacity)));
        let notes = &self.song.patterns[self.pattern][track as usize];
        let big = (steps.width() * 0.47).min(row.height() * 0.36).min(17.0);
        for step in (0..STEPS).filter(|&step| notes[step] == 0) {
            strings::knot(painter, swing.at(steps.center(step)), step % 4 == 0, opacity);
        }
        for step in 0..STEPS {
            let value = notes[step];
            if value == 0 || (value == HOLD && track.can_hold()) {
                continue;
            }
            let end = edit::end_of(notes, step);
            let heat = self.heat(step, end) * opacity;
            let x = steps.center(step);
            if track.is_drum() {
                let radius = big * [0.5, 0.72, 0.98][usize::from(value) - 1];
                strings::bead(painter, swing.under(x, radius), radius, color, heat);
                continue;
            }
            if track.can_hold() {
                strings::wrap(painter, swing, x, steps.center(end), big * 0.86, color, heat);
            } else {
                strings::bead(painter, swing.under(x, big), big * 0.92, color, heat);
            }
            if big > 9.0 {
                strings::name(painter, swing.under(x, big), note_name(&self.song, value), big * 1.02, theme::INK);
            }
        }
        Rect::from_x_y_ranges(steps.span(), row.y_range())
    }

    /// How much a note sounds right now, from 0 to 1.
    fn heat(&self, start: usize, end: usize) -> f32 {
        if !self.hand.playing || self.hand.pattern != self.pattern {
            return 0.0;
        }
        let late = if start % 2 == 1 { f32::from(self.song.swing) / 200.0 } else { 0.0 };
        let since = self.hand.at - start as f32 - late;
        let held = (end - start) as f32;
        if since < 0.0 { 0.0 } else { (1.0 - (since - held).max(0.0) * 0.55).max(0.0) }
    }

    /// Lets the pointer and the keyboard put notes down. `value` tells what a height stands for.
    fn draw(
        &mut self,
        ui: &Ui,
        place: Place,
        track: Track,
        area: &Rect,
        steps: Steps,
        value: impl Fn(f32) -> Option<u8>,
    ) {
        let id = ui.scope_id().with(("draw", place == Place::Roll, track.name()));
        let response = ui.interact(*area, id, Sense::drag());
        let pointer = ui.input(|input| input.pointer.interact_pos());
        let mine = |stroke: &Stroke| stroke.track() == track;
        if response.drag_started_by(PointerButton::Primary)
            && let Some(at) = pointer
        {
            let stroke = Stroke::begin(track, &self.row(track), steps.at(at.x), value(at.y));
            self.put(true, &stroke);
            self.taste = stroke.note().map(|note| (track, note));
            self.stroke = Some((place, stroke));
            self.select(track);
        } else if let Some((from, mut stroke)) = self.stroke.filter(|(from, stroke)| *from == place && mine(stroke)) {
            if response.dragged()
                && let Some(at) = pointer
            {
                let before = (*stroke.row(), stroke.note());
                stroke.go(steps.at(at.x), value(at.y.clamp(area.top() + 1.0, area.bottom() - 1.0)));
                if *stroke.row() != before.0 {
                    self.put(false, &stroke);
                    let is_new = !track.can_hold() || stroke.note() != before.1;
                    self.taste = stroke.note().filter(|_| is_new).map(|note| (track, note));
                }
                self.stroke = Some((from, stroke));
            } else {
                self.stroke = None;
            }
        }
        if response.hovered()
            && self.stroke.is_none()
            && let Some(at) = pointer.filter(|at| area.contains(*at))
        {
            let cell = steps.cell(steps.at(at.x), area.y_range());
            let here = if place == Place::Strings { cell.shrink2(vec2(1.0, 3.0)) } else { return };
            ui.painter().rect_stroke(here, 8.0, (1.5, theme::COCONUT.gamma_multiply(0.45)), egui::StrokeKind::Inside);
        }
        response.on_hover_cursor(CursorIcon::PointingHand);
        if place == Place::Strings {
            for step in 0..STEPS {
                let cell = steps.cell(step, area.y_range());
                let is_on = edit::start_of(&self.row(track), step).is_some();
                if key_cell(ui, cell, &format!("{} step {}", track.name(), step + 1), is_on) {
                    let stroke = Stroke::begin(track, &self.row(track), step, None);
                    self.put(true, &stroke);
                    self.taste = stroke.note().map(|note| (track, note));
                }
            }
        }
    }

    fn row(&self, track: Track) -> [u8; STEPS] {
        self.song.patterns[self.pattern][track as usize]
    }

    fn put(&mut self, first: bool, stroke: &Stroke) {
        let (pattern, track, row) = (self.pattern, stroke.track() as usize, *stroke.row());
        // The first change of a stroke may come late, when the pointer has moved on.
        let first = first || self.past.last().is_none_or(|past| *past == self.song);
        self.change(first, |song| song.patterns[pattern][track] = row);
    }

    /// The rings and all notes of the track that is selected.
    fn sound_panel(&mut self, ui: &Ui, area: Rect, steps: Steps, left: f32) {
        ui.painter().rect_filled(area.expand2(vec2(12.0, 0.0)), 14.0, theme::LEAF_DARK);
        let mut area = area.shrink2(vec2(0.0, 12.0));
        let mut dials = area.cut_left(left - 52.0);
        let title = dials.cut_top(34.0).left_center() + vec2(4.0, 0.0);
        let color = theme::candy(self.track);
        ui.painter().text(title, Align2::LEFT_CENTER, self.track.name(), theme::fat(28.0), color);
        dials.cut_top(4.0);
        let height = dials.height() / 2.0;
        let rows = [dials.cut_top(height), dials];
        self.rings(ui, rows.into_iter().flat_map(|row| row.columns(3, 4.0)));
        let area = Rect::from_x_y_ranges(steps.span(), area.y_range());
        self.roll(ui, area, steps, true);
    }

    fn rings(&mut self, ui: &Ui, places: impl Iterator<Item = Rect>) {
        let track = self.track;
        let sound = self.song.sounds[track as usize];
        let [a, b, c] = track.knobs();
        let values = [sound.level, sound.echo, sound.room, sound.knobs[0], sound.knobs[1], sound.knobs[2]];
        for (n, ((label, value), rect)) in
            ["Level", "Echo", "Room", a, b, c].into_iter().zip(values).zip(places).enumerate()
        {
            let name = format!("{label} of the {}", track.name().to_lowercase());
            let dial = Dial { name: &name, label, range: (0, 100), color: theme::candy(track) };
            let Some(turn) = dial.ring(ui, rect, value) else { continue };
            self.change(turn.first, |song| {
                let sound = &mut song.sounds[track as usize];
                let [a, b, c] = &mut sound.knobs;
                *[&mut sound.level, &mut sound.echo, &mut sound.room, a, b, c][n] = turn.value;
            });
        }
    }

    /// All values a step can have, one row for each.
    fn roll(&mut self, ui: &Ui, area: Rect, steps: Steps, names_outside: bool) {
        let painter = ui.painter();
        let track = self.track;
        let color = theme::candy(track);
        let count = track.values();
        let height = area.height() / f32::from(count);
        let line = |value: u8| {
            let top = area.top() + f32::from(count - value) * height;
            Rangef::new(top, top + height)
        };
        let song = self.song;
        let name = |value: u8| {
            if track.is_drum() { (LOUDNESS[usize::from(value) - 1], false) } else { note_name(&song, value) }
        };
        let tones = self.song.scale.cents().len() as u8;
        let mut tasted = None;
        for value in 1..=count {
            let y = line(value);
            let is_root = !track.is_drum() && (value - 1).is_multiple_of(tones);
            let fill = if is_root { theme::LEAF_LIGHT } else { theme::LEAF };
            for step in 0..STEPS {
                let cell = steps.cell(step, y).shrink(1.0);
                painter.rect_filled(cell, 5.0_f32.min(height * 0.25), fill);
                if !names_outside && step % 4 == 0 {
                    let size = if track.is_drum() { 9.5 } else { 13.0 };
                    strings::name(painter, cell.center(), name(value), size, theme::SOFT.gamma_multiply(0.8));
                }
            }
            if names_outside {
                let place = Rect::from_x_y_ranges(area.left() - 48.0..=area.left() - 4.0, y);
                let response = ui.interact(place, ui.scope_id().with(("taste", value)), Sense::click());
                let text = format!("Hear {} {}", track.name(), value);
                response.widget_info(|| WidgetInfo::labeled(Role::Button, true, &text));
                let hot = response.hovered() || response.has_focus();
                let ink = if hot { theme::COCONUT } else { theme::SOFT };
                let right = if track.is_drum() { 22.0 } else { 12.0 };
                strings::name(painter, place.right_center() - vec2(right, 0.0), name(value), 14.0, ink);
                if response.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                    tasted = Some((track, value));
                }
            }
        }
        let notes = self.row(track);
        for step in 0..STEPS {
            let value = notes[step];
            if value == 0 || (value == HOLD && track.can_hold()) {
                continue;
            }
            let end = edit::end_of(&notes, step);
            let place = steps.cell(step, line(value)).union(steps.cell(end, line(value))).shrink(1.0);
            let heat = self.heat(step, end);
            if track.is_drum() {
                let radius = (height * 0.36).min(steps.width() * 0.44) * [0.5, 0.72, 0.98][usize::from(value) - 1];
                strings::bead(painter, place.center(), radius, color, heat);
            } else {
                let radius = 7.0_f32.min(place.height() / 2.0);
                painter.rect_filled(place, radius, color.lerp_to_gamma(Color32::WHITE, 0.5 * heat));
                let at = pos2(steps.center(step), place.center().y);
                let size = (height * 0.62).min(16.0).min(steps.width() * 0.6);
                strings::name(painter, at, name(value), size, theme::INK);
            }
        }
        if self.hand.playing && self.hand.pattern == self.pattern {
            let x = steps.hand(self.hand.at, self.song.swing);
            painter.vline(x, area.y_range(), (2.0, theme::COCONUT.gamma_multiply(0.75)));
        }
        if let Some((track, value)) = tasted {
            self.audio.send(Command::Try { track, value });
            self.awake = self.now + 4.0;
        }
        let value = |y: f32| Some(count - ((y - area.top()) / height).clamp(0.0, f32::from(count) - 1.0) as u8);
        self.draw(ui, Place::Roll, track, &area, steps, value);
    }

    // ---- small screens

    fn small(&mut self, ui: &Ui, mut screen: Rect) {
        let low = screen.height() < 520.0;
        let margin = if screen.width() < 600.0 { 10.0 } else { 18.0 };
        let mut top = screen.cut_top(if low { 50.0 } else { 62.0 }).shrink2(vec2(margin, if low { 7.0 } else { 9.0 }));
        self.play_button(ui, top.cut_left(88.0));
        let tabs = if low { top.cut_right(276.0) } else { screen.cut_bottom(60.0).shrink2(vec2(margin, 8.0)) };
        if low {
            top.cut_right(14.0);
        }
        let redo = top.cut_right(58.0);
        top.cut_right(6.0);
        self.undo_and_redo(ui, redo, top.cut_right(58.0));
        top.cut_left(14.0);
        let title = theme::fat(28.0_f32.min(top.width() / 4.6));
        ui.painter().text(top.left_center(), Align2::LEFT_CENTER, "Stepwave", title, theme::COCONUT);
        let pages = [(Page::Beat, "Beat"), (Page::Sound, "Sound"), (Page::Song, "Song")];
        for ((page, name), rect) in pages.into_iter().zip(tabs.columns(3, 6.0)) {
            if theme::button(ui, rect, name, Look::chosen_if(self.page == page)).clicked() {
                self.page = page;
            }
        }

        if self.page == Page::Song {
            self.song_page(ui, screen.shrink2(vec2(margin, 0.0)), low);
            return;
        }
        let mut bar = screen.cut_top(if low { 40.0 } else { 46.0 }).shrink2(vec2(margin, 3.0));
        let width = ((bar.width() - 88.0) / 6.0).min(48.0);
        bar = self.patterns(ui, bar, width);
        if self.page == Page::Beat {
            let text = self.message.as_ref().map(|(text, _)| text.clone()).or_else(|| self.audio.problem());
            if let Some(text) = text {
                bar.cut_left(12.0);
                paragraph(ui, bar, &text, 14.0, theme::SOFT);
            }
            let names = (screen.width() >= 600.0).then_some(236.0);
            let edge = if names.is_some() { margin } else { 3.0 };
            screen = screen.shrink2(vec2(edge, 4.0));
            let left = screen.left() + names.unwrap_or(0.0);
            let steps = Steps::new(Rangef::new(left, screen.right()), if names.is_some() { 8.0 } else { 3.0 });
            self.strings(ui, screen, steps, names);
            return;
        }

        let chips = if low { bar } else { screen.cut_top(46.0).shrink2(vec2(margin, 3.0)) };
        let chips = if low { chips.with_min_x(chips.left() + 10.0) } else { chips };
        for (track, rect) in Track::ALL.into_iter().zip(chips_for(ui, chips, 4.0)) {
            let look = if track == self.track { Look::Chosen(theme::candy(track)) } else { Look::Plain };
            if theme::button(ui, rect, track.name(), look).clicked() {
                self.select(track);
            }
        }
        screen.cut_top(6.0);
        if low {
            let dials = screen.cut_left(margin + 150.0).with_min_x(screen.left() - 150.0);
            let height = dials.height() / 3.0;
            let rows =
                (0..3).map(|n| Rect::from_min_size(dials.min + vec2(0.0, n as f32 * height), vec2(150.0, height)));
            self.rings(ui, rows.flat_map(|row| row.columns(2, 4.0)));
            screen.cut_left(10.0);
        } else {
            let dials = screen.cut_top(84.0).shrink2(vec2(margin / 2.0, 0.0));
            self.rings(ui, dials.columns(6, 2.0));
            screen.cut_top(4.0);
        }
        let edge = if screen.width() < 600.0 { 3.0 } else { margin };
        screen = Rect::from_min_max(
            pos2(screen.left() + if low { 0.0 } else { edge }, screen.top()),
            screen.max - vec2(edge, 6.0),
        );
        ui.painter().rect_filled(screen.expand(3.0), 10.0, theme::LEAF_DARK);
        let steps = Steps::new(screen.x_range(), if screen.width() < 600.0 { 3.0 } else { 8.0 });
        self.roll(ui, screen, steps, false);
    }

    /// Everything that belongs to the whole song.
    fn song_page(&mut self, ui: &Ui, mut page: Rect, low: bool) {
        let height = if low { 32.0 } else { 40.0 };
        let gap = if low { 6.0 } else { 14.0 };
        let mut other = if low { page.cut_right(page.width() / 2.0 - 10.0) } else { Rect::NOTHING };
        if low {
            page.cut_right(20.0);
        }
        let column = page.width().min(560.0);
        page = Rect::from_center_size(page.center(), vec2(column, page.height()));
        let title = |page: &mut Rect, text: &str| {
            let place = page.cut_top(22.0);
            ui.painter().text(place.left_center(), Align2::LEFT_CENTER, text, theme::body(15.0), theme::SOFT);
        };
        let rings = page.cut_top(86.0);
        for (rect, (dial, value)) in rings.columns(3, 8.0).zip(self.song_dials()) {
            let turn = dial.ring(ui, rect, value);
            self.turn_song(dial.label, turn);
        }
        page.cut_top(gap);
        title(&mut page, "Key");
        for (n, rect) in grid(&mut page, 12, 6, height).enumerate() {
            let look = Look::chosen_if(usize::from(self.song.root) == n);
            if theme::button(ui, rect, KEYS[n], look).clicked() {
                self.change(true, |song| song.root = n as u8);
            }
        }
        page.cut_top(gap);
        let files: Vec<Rect> = if low { grid(&mut page, 2, 2, height).collect() } else { Vec::new() };
        let side = if low { &mut other } else { &mut page };
        title(side, "Scale");
        for (scale, rect) in Scale::ALL.into_iter().zip(grid(side, 6, 3, height)) {
            if theme::button(ui, rect, scale.name(), Look::chosen_if(self.song.scale == scale)).clicked() {
                self.change(true, |song| song.scale = scale);
            }
        }
        side.cut_top(gap);
        title(side, "Start from another song");
        for (example, rect) in Example::ALL.into_iter().zip(grid(side, 5, 2, height)) {
            if theme::button(ui, rect, example.name(), Look::Plain).clicked() {
                self.open(example.song());
            }
        }
        side.cut_top(gap);
        let files = if low { files } else { grid(side, 2, 2, height).collect() };
        if theme::button(ui, files[0], "Copy link", Look::Plain).clicked() {
            self.copy_link(ui);
        }
        if theme::button(ui, files[1], "Save WAV", Look::Plain).clicked() {
            self.save();
        }
        side.cut_top(gap / 2.0);
        if let Some((text, _)) = &self.message {
            paragraph(ui, *side, text, 15.0, theme::COCONUT);
        }
    }
}

/// Places for buttons in rows, taken off the top of `page`.
fn grid(page: &mut Rect, count: usize, columns: usize, height: f32) -> impl Iterator<Item = Rect> + use<> {
    let rows = count.div_ceil(columns);
    let place = page.cut_top(rows as f32 * (height + 6.0) - 6.0);
    (0..rows)
        .flat_map(move |n| {
            let at = place.min + vec2(0.0, n as f32 * (height + 6.0));
            Rect::from_min_size(at, vec2(place.width(), height)).columns(columns, 6.0)
        })
        .take(count)
}

/// Shows what there is to choose from below a button, as long as it is open.
/// Places for the names of all tracks in one row, with the same space around every name.
fn chips_for(ui: &Ui, row: Rect, gap: f32) -> [Rect; TRACKS] {
    let widths = Track::ALL.map(|track| {
        let text = ui.painter().layout_no_wrap(track.name().to_owned(), theme::body(16.0), theme::INK);
        text.size().x
    });
    let rest = row.width() - gap * (TRACKS - 1) as f32 - widths.iter().sum::<f32>();
    let mut left = row.left();
    widths.map(|width| {
        let right = left + width + rest / TRACKS as f32;
        let place = Rect::from_x_y_ranges(left..=right, row.y_range());
        left = right + gap;
        place
    })
}

fn menu<'a, T: Copy + PartialEq>(
    button: &Response,
    options: impl IntoIterator<Item = (T, &'a str)>,
    now: Option<T>,
) -> Option<T> {
    let mut chosen = None;
    let frame = egui::Frame::new().fill(theme::SHADE).corner_radius(14).inner_margin(8);
    egui::Popup::menu(button).gap(6.0).frame(frame).show(|ui| {
        ui.spacing_mut().item_spacing.y = 4.0;
        for (value, text) in options {
            let (_, rect) = ui.allocate_space(vec2(152.0, 34.0));
            if theme::button(ui, rect, text, Look::chosen_if(now == Some(value))).clicked() {
                chosen = Some(value);
                ui.close();
            }
        }
    });
    chosen
}

/// A place for the keyboard and for screen readers. The pointer is handled elsewhere.
fn key_cell(ui: &Ui, rect: Rect, text: &str, is_on: bool) -> bool {
    let response = ui.interact(rect, ui.scope_id().with(text), Sense::click());
    response.widget_info(|| WidgetInfo::selected(Role::Button, true, is_on, text));
    if response.has_focus() {
        let ring = egui::Stroke::new(2.0, theme::COCONUT);
        ui.painter().rect_stroke(rect.shrink(1.0), 8.0, ring, egui::StrokeKind::Inside);
    }
    response.clicked() && !response.clicked_by(PointerButton::Primary)
}

fn paragraph(ui: &Ui, rect: Rect, text: &str, size: f32, color: Color32) {
    let galley = ui.painter().layout(text.to_owned(), theme::body(size), color, rect.width());
    let at: Pos2 = rect.left_center() - vec2(0.0, galley.size().y / 2.0);
    ui.painter().galley(at, galley, color);
}

/// Gamelan players write their notes as numbers, and there is no 4. All others get letters.
/// Also says whether the note is in the higher octave.
fn note_name(song: &Song, note: u8) -> (&'static str, bool) {
    let cents = song.scale.cents();
    let step = usize::from(note.max(1) - 1);
    let tone = step % cents.len();
    let name = match song.scale {
        Scale::Slendro | Scale::Pelog => ["1", "2", "3", "5", "6"][tone],
        _ => KEYS[(usize::from(song.root) + (cents[tone] / 100.0).round() as usize) % 12],
    };
    (name, step >= cents.len())
}

impl eframe::App for Stepwave {
    fn ui(&mut self, ui: &mut Ui, frame: &mut eframe::Frame) {
        #[cfg(target_arch = "wasm32")]
        {
            let hash = frame.info().web_info.location.hash.clone();
            self.read_address(&hash);
        }
        #[cfg(not(target_arch = "wasm32"))]
        let _ = frame;
        self.show(ui);
        #[cfg(target_arch = "wasm32")]
        self.write_address(ui.ctx());
    }
}
