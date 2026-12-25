//! Uses the window like a person would, only without a screen and without a sound card.

use egui::accesskit::{Role, Toggled};
use egui::{Event, Key, Modifiers, PointerButton, Pos2, Rect, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use stepwave::app::Stepwave;
use stepwave::songs::Example;
use stepwave_engine::song::{HOLD, Track};

const SIZES: [(f32, f32); 6] =
    [(1280.0, 800.0), (1000.0, 640.0), (1680.0, 1050.0), (768.0, 1024.0), (390.0, 760.0), (844.0, 390.0)];

fn studio(size: (f32, f32)) -> Harness<'static, Stepwave> {
    let mut app = Harness::builder()
        .with_size(vec2(size.0, size.1))
        .with_step_dt(1.0 / 60.0)
        .build_eframe(|cc| Stepwave::silent(&cc.egui_ctx));
    app.run_steps(3);
    app
}

fn press(app: &Harness<'_, Stepwave>, at: Pos2, pressed: bool) {
    app.event(Event::PointerMoved(at));
    app.event(Event::PointerButton { pos: at, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE });
}

/// Presses at the first place, moves over all others and lets go at the last one.
fn stroke(app: &mut Harness<'_, Stepwave>, way: &[Pos2]) {
    press(app, way[0], true);
    app.run_steps(1);
    for &at in &way[1..] {
        app.event(Event::PointerMoved(at));
        app.run_steps(1);
    }
    press(app, way[way.len() - 1], false);
    app.run_steps(2);
}

fn click(app: &mut Harness<'_, Stepwave>, name: &str) {
    let at = place(app, name).center();
    stroke(app, &[at]);
}

fn place(app: &Harness<'_, Stepwave>, name: &str) -> Rect {
    app.get_by_label(name).rect()
}

fn row(app: &Harness<'_, Stepwave>, track: Track) -> [u8; 16] {
    app.state().song().patterns[0][track as usize]
}

#[test]
fn a_click_on_a_string_puts_a_note_there_or_takes_it_away() {
    for size in SIZES {
        let mut app = studio(size);
        let before = row(&app, Track::Kick);
        assert_eq!((before[0], before[1]), (2, 0));
        click(&mut app, "Kick step 2");
        click(&mut app, "Kick step 1");
        let after = row(&app, Track::Kick);
        assert_eq!((after[0], after[1]), (0, 2), "{size:?}");
        assert_eq!(after[2..], before[2..]);
        // Three clicks on undo, although there were only two changes.
        for _ in 0..3 {
            click(&mut app, "Undo");
        }
        assert_eq!(app.state().song(), &Example::NightMarket.song());
        click(&mut app, "Redo");
        assert_eq!(row(&app, Track::Kick)[1], 2);
    }
}

#[test]
fn one_movement_draws_many_notes_and_is_undone_in_one_go() {
    let mut app = studio(SIZES[0]);
    let way = [3, 5, 6].map(|step| place(&app, &format!("Snare step {step}")).center());
    stroke(&mut app, &way);
    assert_eq!(row(&app, Track::Snare)[..8], [0, 0, 2, 2, 2, 2, 0, 0]);
    // A bass note gets longer.
    click(&mut app, "Pattern B");
    let way = [5, 8].map(|step| place(&app, &format!("Bass step {step}")).center());
    stroke(&mut app, &way);
    assert_eq!(app.state().song().patterns[1][Track::Bass as usize][3..9], [1, 1, HOLD, HOLD, HOLD, 3]);
    click(&mut app, "Undo");
    click(&mut app, "Undo");
    assert_eq!(app.state().song(), &Example::NightMarket.song());
}

#[test]
fn a_melody_is_drawn_with_the_height_of_the_pointer() {
    for size in [SIZES[0], SIZES[4]] {
        let mut app = studio(size);
        if size.0 < 1000.0 {
            click(&mut app, "Song");
            click(&mut app, "Empty");
            click(&mut app, "Sound");
        } else {
            click(&mut app, "Songs");
            click(&mut app, "Empty");
        }
        // The roll begins below the rings and ends at the lower edge of the screen or the tabs.
        let rings = place(&app, "Length of the saron");
        let (top, bottom) = if size.0 < 1000.0 { (rings.bottom() + 8.0, 696.0) } else { (532.0, 772.0) };
        let x = |step: f32| if size.0 < 1000.0 { 3.0 + step * 24.0 } else { 260.0 + step * 62.0 };
        stroke(&mut app, &[Pos2::new(x(0.5), bottom - 4.0), Pos2::new(x(8.5), top + 4.0)]);
        let melody = row(&app, Track::Saron);
        assert_eq!((melody[0], melody[8]), (1, 10), "{size:?}: {melody:?}");
        assert!(melody[..9].is_sorted() && melody[9..].iter().all(|&note| note == 0), "{melody:?}");
    }
}

#[test]
fn time_goes_on_while_it_plays() {
    let mut app = studio(SIZES[0]);
    click(&mut app, "Play");
    assert!(app.state().is_playing());
    app.run_steps(60);
    // A second at 104 beats per minute is 6.9 steps.
    let step = app.state().step();
    assert!((6.4..7.6).contains(&step), "{step}");
    app.key_press(Key::Space);
    app.run_steps(2);
    assert!(!app.state().is_playing());
    app.get_by_label("Play");
}

#[test]
fn rings_and_lines_change_the_sound() {
    let mut app = studio(SIZES[0]);
    let echo = place(&app, "Echo of the saron").center();
    stroke(&mut app, &[echo, echo - vec2(0.0, 30.0), echo - vec2(0.0, 60.0)]);
    let before = Example::NightMarket.song().sounds[Track::Saron as usize].echo;
    assert_eq!(app.state().song().sounds[Track::Saron as usize].echo, before + 40);
    let tempo = place(&app, "Tempo in beats per minute").center();
    stroke(&mut app, &[tempo, tempo - vec2(500.0, 0.0)]);
    assert_eq!(app.state().song().tempo, 60);
    click(&mut app, "Undo");
    click(&mut app, "Undo");
    assert_eq!(app.state().song(), &Example::NightMarket.song());
}

#[test]
fn patterns_can_be_copied_and_cleared() {
    for size in SIZES {
        let mut app = studio(size);
        click(&mut app, "Pattern B");
        click(&mut app, "Edit");
        click(&mut app, "Copy B");
        click(&mut app, "Pattern D");
        click(&mut app, "Edit");
        click(&mut app, "Paste into D");
        let song = *app.state().song();
        assert_eq!(song.patterns[3], song.patterns[1], "{size:?}");
        click(&mut app, "Edit");
        click(&mut app, "Clear D");
        assert!(app.state().song().is_silent(3));
    }
}

#[test]
fn everything_fits_on_every_screen() {
    for size in SIZES {
        let mut app = studio(size);
        let small = size.0 < 1000.0 || size.1 < 640.0;
        for page in if small { ["Song", "Sound", "Beat"].as_slice() } else { &[""] } {
            if small {
                click(&mut app, page);
            }
            // Where a string is played, there is a cell for every step in the same place.
            let buttons: Vec<_> = app
                .query_all_by(|node| matches!(node.role(), Role::Button | Role::Slider | Role::Switch))
                .map(|node| (node.accesskit_node().label().unwrap_or_default(), node.rect()))
                .collect();
            assert!(buttons.len() > 15, "{size:?} {page}: only {}", buttons.len());
            let screen = Rect::from_min_size(Pos2::ZERO, vec2(size.0, size.1));
            for (n, (name, rect)) in buttons.iter().enumerate() {
                assert!(screen.contains_rect(*rect), "{size:?} {page}: {name} is outside, {rect:?}");
                assert!(rect.width() > 18.0 && rect.height() > 18.0, "{size:?} {page}: {name} is too small, {rect:?}");
                for (other, place) in &buttons[..n] {
                    let both = rect.shrink(1.0).intersect(place.shrink(1.0));
                    let is_name = |name: &str| Track::ALL.iter().any(|track| track.name() == name);
                    assert!(
                        !both.is_positive() || is_name(name) || is_name(other),
                        "{size:?} {page}: {name} covers {other}"
                    );
                }
            }
        }
    }
}

#[test]
fn a_track_can_be_switched_off() {
    let mut app = studio(SIZES[0]);
    let is_muted = |app: &Harness<'_, Stepwave>| app.get_by_label("Mute Hat").accesskit_node().toggled();
    assert_ne!(is_muted(&app), Some(Toggled::True));
    click(&mut app, "Mute Hat");
    assert_eq!(is_muted(&app), Some(Toggled::True));
    // It is not a part of the song.
    assert_eq!(app.state().song(), &Example::NightMarket.song());
}
