//! The page's own logic: what a change leaves alone in settings.ini, the
//! devices listed, the status text of a phone, imports, the 3D view.

use lsa_settings::config::position_index;
use lsa_settings::facts::{Status, device_names, split_name};
use lsa_settings::model::{HRTF, MODE, VIRTUAL};
use lsa_settings::session::{Field, Session, Source, key_index};
use lsa_settings::{devices, sofa};

/// A headset playing a stereo track, the speaker's threads at rest (the
/// phone's own text, 2026-12-15, with the address and errors made up).
const STATUS: &str = "lsa: level 1 head tracking 1 stereo 0 orientation 0.000 hinge 0.000 folded 0 generation 4
thread 13: 48000 Hz, 480 frames, device speaker (FL,FR), type speakers, mode speakers, latency 0, standby
thread 61: 48000 Hz, 480 frames, device 0x10000 (FL,FR), type speakers, mode speakers, latency 0, standby
thread 157: 48000 Hz, 480 frames, device bt_a2dp:00:11:22:33:44:55 (FL,FR), type headphones, mode pass-through, latency 5, plain sources without an engine
  spatial bed (master): plugin=master
serial=3
device=bt_a2dp:00:11:22:33:44:55
mode=headphones
rendering=binaural
warning=angles: cannot read \"FL\"
error=cannot open /x.sofa
  plain bed (master): plugin=master
serial=3
error=cannot open /x.sofa
";
const HEADSET: &str = "bt_a2dp:00:11:22:33:44:55";

#[test]
fn the_status_text_of_a_phone() {
    let s = Status::parse(STATUS);
    assert_eq!((s.generation, s.threads.len()), (4, 3));
    let t = s.thread(HEADSET).unwrap();
    assert_eq!((t.positions.as_str(), t.auto.as_str(), t.mode.as_str(), t.standby), ("FL,FR", "headphones", "passthrough", false));
    assert_eq!(t.renderers.iter().map(|r| r.label.as_str()).collect::<Vec<_>>(), ["spatial bed (master)", "plain bed (master)"]);
    assert!(s.thread("speaker").unwrap().standby && s.thread("wired_headphone").is_none());
    assert_eq!(s.problems(Some(HEADSET)), ["cannot open /x.sofa", "angles: cannot read \"FL\""], "errors first, each once");
    assert!(s.problems(Some("speaker")).is_empty());
    assert_eq!(s.problems(None).len(), 2);
    assert_eq!(Status::parse(""), Status::default());
    // A connected device nothing plays into: stereo, `auto` by its type. Not connected: no facts.
    assert!(s.active_text("wired_headphone", true).unwrap().contains("positions=FL,FR\ntype=headphones"));
    assert!(s.active_text("usb_device", true).unwrap().contains("type=speakers"));
    assert_eq!(s.active_text("wired_headphone", false), None);
}

#[test]
fn device_names_read_back_and_the_list() {
    for (t, a) in [(0x2, ""), (0x8, ""), (0x80, "00:11:22:33:44:55"), (0x2000_0000, "00:11:22:33:44:55"), (0x2000_0001, "A:B"), (0x4_0001, "")] {
        assert_eq!(split_name(&devices::name(t, a)), Some((t, a)));
    }
    assert_eq!(split_name("alsa_output.pci"), None, "a section of a Linux PC's settings.ini");
    let connected: Vec<(u32, String)> =
        [(0x1, ""), (0x2, ""), (0x10000, ""), (0x20, "00:11:22:33:44:55"), (0x80, "00:11:22:33:44:55"), (0x2, "")].map(|(t, a)| (t, a.to_string())).to_vec();
    let settings = "[global]\nmode = auto\n[device \"usb_headset\"]\nmode = headphones\n[device \"speaker\"]\nmode = speakers\n";
    assert_eq!(device_names(&connected, settings), ["speaker", HEADSET, "usb_headset"], "no earpiece, uplink or call audio");
}

#[test]
fn a_change_leaves_the_rest_of_the_file_as_it_is() {
    let file = "# mine\n[global]\nmode = auto\nobject_max_distance = 50\n\n[device \"speaker\"]\neq = graphic\neq_all = on\nangles = FL:20, FR:-20\n; end\n";
    let facts = Status::parse(STATUS).active_text("speaker", true);
    let mut p = Session::open(Some("speaker"), file, facts.as_deref());
    assert_eq!((p.value(MODE).as_str(), p.source(MODE)), ("auto", Source::Global));
    p.set(MODE, "headphones").unwrap();
    let text = p.commit(file).unwrap();
    assert_eq!(text, file.replace("; end\n", "; end\nmode = headphones\n"), "one line more, every other byte as it was");
    assert!(p.commit(&text).is_none(), "nothing more is held");
    // One speaker changed: the other's item stays as written.
    let fl = position_index("FL").unwrap();
    p.set_speaker(fl, Field::Azimuth, 25.0).unwrap();
    assert!(p.commit(&text).unwrap().contains("angles = FL:25:0, FR:-20\n"));
    // A change made meanwhile by someone else (another page) is kept.
    p.set(MODE, "speakers").unwrap();
    let other = text.replace("object_max_distance = 50", "object_max_distance = 60");
    let merged = p.commit(&other).unwrap();
    assert!(merged.contains("object_max_distance = 60") && merged.contains("mode = speakers"));
}

#[test]
fn values_are_checked_as_the_linux_gui_checks_them() {
    let mut p = Session::open(None, "", None);
    assert!(p.set(MODE, "loud").unwrap_err().contains("headphones"));
    assert!(p.set(VIRTUAL, "SL,XX").unwrap_err().contains("XX"));
    for ok in ["auto", "none", "SL,SR,RL,RR"] {
        p.set(VIRTUAL, ok).unwrap();
    }
    p.set(HRTF, "/data/misc/audioserver/lsa/sofa/a.sofa").unwrap();
    assert!(p.commit("").unwrap().contains("hrtf = /data/misc/audioserver/lsa/sofa/a.sofa"), "only the engine can see the file");
    assert_eq!((key_index("mode"), key_index("eq"), key_index("object_max_distance")), (Some(MODE), None, None));
    assert!(p.speakers().is_empty() && p.set_speaker(0, Field::Level, -1.0).is_err(), "all devices: no speakers");
}

#[test]
fn imported_sets_are_named_and_cleaned_up() {
    let v = |p: &str| sofa::value(p);
    let (a, b) = (sofa::path("a.sofa", 1), sofa::path("b.sofa", 2));
    assert_eq!(a, "sofa/a-0000000000000001.sofa");
    assert_eq!(sofa::path("../../etc/é x.sofa", 1), "sofa/__x-0000000000000001.sofa");
    assert_eq!(sofa::path("", 1), "sofa/hrtf-0000000000000001.sofa");
    assert_eq!((sofa::label(&v(&a)), sofa::label(""), sofa::label("/other/x.sofa")), ("a", "", "/other/x.sofa"));
    assert_eq!((sofa::label(sofa::BUILT_IN), sofa::BUILT_IN), ("", lsa_af::engine::LINUX_DEFAULT_SOFA), "what the engine takes as the phone's own");
    assert!(!sofa::looks_like_sofa(b"ID3") && !sofa::looks_like_sofa(b""));
    let both = format!("[global]\nhrtf = {}\n[device \"speaker\"]\nhrtf = {}\n", v(&a), v(&b));
    let one = format!("[global]\nhrtf = {}\n[device \"speaker\"]\nhrtf = {}\n", v(&a), v(&a));
    assert_eq!(sofa::unused(&both, &one), [b.as_str()], "a is named twice, b not any more");
    assert_eq!(sofa::unused(&both, ""), [a, b]);
    assert!(sofa::unused("[global]\nhrtf = /data/misc/audioserver/lsa/cache/x\n", "").is_empty(), "imports only");
}

#[test]
fn a_finger_drags_a_speaker_and_turns_the_view() {
    let facts = Status::parse(STATUS).active_text("speaker", true);
    let mut p = Session::open(Some("speaker"), "", facts.as_deref());
    p.scene_size(380.0, 300.0);
    let fl = position_index("FL").unwrap();
    let pic = p.picture();
    assert_eq!((pic.markers.len(), pic.axes.len()), (2, 4));
    assert!(pic.head.is_some() && pic.labels.iter().all(Option::is_some) && !pic.rings.is_empty());
    let m = *pic.markers.iter().find(|m| m.position == fl).unwrap();
    assert!(!m.placed, "its distance is not set: a ring");
    // Off every speaker: the view turns, nothing is held.
    assert!(!p.scene_press(5.0, 5.0));
    p.scene_move(25.0, 5.0, 20.0, 0.0);
    assert!(!p.scene_release() && p.commit("").is_none());
    assert_ne!(p.picture(), pic);
    p.scene_reset();
    assert_eq!(p.picture(), pic);
    // On FL, to the right: towards the centre.
    assert!(p.scene_press(m.at[0] + 6.0, m.at[1]));
    assert_eq!(p.scene_dragged(), Some(fl));
    p.scene_move(m.at[0] + 30.0, m.at[1], 30.0, 0.0);
    let dragged = p.picture().markers.into_iter().find(|m| m.position == fl).unwrap();
    assert!(dragged.dragged && dragged.placed);
    assert!((dragged.at[0] - m.at[0] - 24.0).abs() < 0.5 && (dragged.at[1] - m.at[1]).abs() < 0.5, "as far as the finger went from where it came down, no jump to it: {:?} {:?}", m.at, dragged.at);
    assert_eq!(p.broken_pairs(), [("FL", "FR")], "speakers mode: FL and FR no longer mirror each other");
    assert!(p.scene_release());
    let text = p.commit("").unwrap();
    assert!(text.contains("angles = FL:") && text.contains("distances = FL:"), "{text}");
    assert_eq!(p.broken_pairs(), [("FL", "FR")], "and it stays said once the change is applied");
    assert!(p.speakers().iter().any(|s| s.position == fl && s.values[0] < 30.0 && s.set & 0b111 == 0b111));
    // A second finger puts it back.
    let at = p.picture().markers.iter().find(|m| m.position == fl).unwrap().at;
    assert!(p.scene_press(at[0], at[1]));
    p.scene_move(at[0] - 40.0, at[1], -40.0, 0.0);
    p.scene_cancel();
    assert!(p.commit(&text).is_none());
    // A tap moves nothing, beside the marker and with a finger that shakes.
    assert!(p.scene_press(at[0] + 20.0, at[1]));
    for d in [3.0, -5.0, 5.0, 0.0] {
        p.scene_move(at[0] + 20.0 + d, at[1] - d, d, -d);
    }
    assert!(!p.picture().markers.iter().any(|m| m.dragged));
    assert!(!p.scene_release() && p.commit(&text).is_none());
    // Reset all.
    p.reset_all(Field::Azimuth);
    p.reset_all(Field::Distance);
    let text = p.commit(&text).unwrap();
    assert!(!text.contains("angles") && !text.contains("distances"), "{text}");
    assert!(p.broken_pairs().is_empty());
    // The numbers JNI hands over hold the same picture.
    let n = p.picture_numbers();
    let (rings, axes, markers) = (n[0] as usize, n[1] as usize, n[2] as usize);
    assert_eq!(n.len(), 3 + 4 * rings + 4 * axes + 8 + 5 + 7 * markers);
}

/// The ROM builds this crate with panic=abort: a panic would end Settings.
/// Garbled settings, status texts, values and touches go through everything
/// the page calls.
#[test]
fn nothing_panics_on_garbled_input() {
    let mut seed = 0x2545_f491_4f6c_dd1du64;
    let mut next = |n: usize| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed >> 16) as usize % n.max(1)
    };
    let pieces = [
        "[global]", "[device \"speaker\"]", "[device \"", "\"]", "mode = ", "headphones", "speakers", "auto", "passthrough", "angles = ", "FL:30:0", "FR", ":", ",", "nan", "inf", "-1e999", "1e300",
        "999999999999999999999", "distances = ", "levels = ", "crossover = ", "virtual = ", "SL,SR", "hrtf = ", "/data/misc/audioserver/lsa/sofa/", ".sofa", "eq = graphic", "eq_all = on", "=", ";", "#", "\n", "\r\n",
        " ", "é", "\u{1F3A7}", "\0", "thread ", ", device ", " (", ")", "type ", "lsa: ", "generation ", "  ", "): ", "error=", "LFE", "bt_a2dp:", "-",
    ];
    let values = [0.0, -0.0, 30.0, -180.0, 1e-300, 1e300, -1e300, f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 0.2, 5e6];
    for round in 0..4000 {
        let garble = |base: &str, next: &mut dyn FnMut(usize) -> usize| {
            let mut t: Vec<char> = base.chars().collect();
            for _ in 0..next(12) {
                let at = next(t.len() + 1);
                if next(3) == 0 && at < t.len() {
                    t.truncate(at.max(t.len() / 2));
                } else {
                    let p: Vec<char> = pieces[next(pieces.len())].chars().collect();
                    t.splice(at..at, p);
                }
            }
            t.into_iter().collect::<String>()
        };
        let settings = garble("[global]\nmode = auto\n[device \"speaker\"]\nangles = FL:25, FR:-25\ndistances = FL:2\nlevels = FR:-1\ncrossover = FL:80\n", &mut next);
        let status = garble(STATUS, &mut next);
        let s = Status::parse(&status);
        let _ = (s.problems(None), s.problems(Some("speaker")), device_names(&[(next(usize::MAX) as u32, settings.clone())], &settings), split_name(&settings));
        let _ = (sofa::path(&settings, 1), sofa::label(&settings).len(), sofa::unused(&settings, &status));
        let active = s.active_text("speaker", round % 2 == 0);
        let mut p = Session::open((round % 5 != 0).then_some("speaker"), &settings, active.as_deref());
        p.scene_size([0.0, 380.0, f32::NAN, -5.0][next(4)], [0.0, 320.0, f32::INFINITY][next(3)]);
        for _ in 0..12 {
            let (v, i) = (values[next(values.len())], next(40));
            let f = lsa_settings::session::FIELDS[next(5)];
            let k = lsa_settings::session::PAGE_KEYS[next(5)];
            let (x, y) = (values[next(values.len())] as f32, next(320) as f32);
            match next(12) {
                0 => drop(p.set(k, &garble("SL,SR", &mut next))),
                1 => drop(p.set(k, &lsa_settings::session::number_text(v))),
                2 => p.reset(k),
                3 => drop(p.set_speaker(i, f, v)),
                4 => p.reset_speaker(i, f),
                5 => p.reset_all(f),
                6 => drop(p.commit(&settings)),
                7 => p.refresh(&garble(&settings, &mut next), active.as_deref()),
                8 => drop(p.scene_press(x, y)),
                9 => p.scene_move(x, y, x, y),
                10 => p.scene_zoom(x),
                _ => drop((p.scene_release(), p.scene_cancel(), p.scene_reset())),
            }
            let n = p.picture_numbers();
            assert!(n.len() < 20_000, "{} numbers to draw", n.len());
            let _ = (p.broken_pairs(), p.speakers(), p.renders(), p.value(k), p.source(k));
        }
    }
}
