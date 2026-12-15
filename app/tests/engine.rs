//! The page's changes through the engine that takes them (`lsa-af`: its
//! mailbox, its reading of settings.ini, its status text). One context per
//! process, so one test that goes through a page's life.

use lsa_af::control::{LEVEL_MULTICHANNEL, MODE_TRANSAURAL};
use lsa_af::ctx::{self, Ctx};
use lsa_af::layout::STEREO;
use lsa_af::thread::ThreadShared;
use lsa_settings::config::{Config, Mode, position_index};
use lsa_settings::facts::Status;
use lsa_settings::model::{HRTF, LATENCY, LFE_GAIN, MODE, VIRTUAL};
use lsa_settings::session::{Field, Session, Source};
use lsa_settings::{sofa, wire};

const SPEAKER: u32 = 0x2;

fn status(c: &Ctx) -> (String, Status) {
    c.manage_once();
    let mut buf = vec![0u8; 16384];
    let n = unsafe { lsa_af::lsa_get_parameter(wire::KEY_STATUS, std::ptr::null(), 0, buf.as_mut_ptr(), buf.len()) };
    assert!(n > 0 && n as usize <= buf.len());
    let text = String::from_utf8(buf[..n as usize].to_vec()).unwrap();
    (text.clone(), Status::parse(&text))
}

fn get(path: &str) -> Option<String> {
    let mut buf = vec![0u8; 65536];
    let n = unsafe { lsa_af::lsa_get_parameter(wire::KEY_GET, path.as_ptr(), path.len(), buf.as_mut_ptr(), buf.len()) };
    (n >= 0).then(|| String::from_utf8(buf[..n as usize].to_vec()).unwrap())
}

fn post(key: u32, value: &[u8]) -> i32 {
    unsafe { lsa_af::lsa_set_parameter(key, value.as_ptr(), value.len()) }
}

/// Sends a file as the page does: in pieces, each again while the engine is busy.
fn send(c: &Ctx, path: &str, bytes: &[u8], chunk: usize) {
    let total = bytes.len() as u64;
    let mut busy = 0;
    for (n, piece) in bytes.chunks(chunk).enumerate() {
        let m = wire::put(path, total, (n * chunk) as u64, piece);
        while post(wire::KEY_PUT, &m) == wire::BUSY {
            busy += 1;
            c.manage_once();
        }
    }
    assert!(bytes.len() <= chunk || busy > 0, "the engine writes one piece at a time");
    c.manage_once();
}

fn commit(c: &Ctx, text: &str) {
    send(c, wire::SETTINGS, text.as_bytes(), wire::CHUNK);
    assert_eq!(post(wire::KEY_COMMIT, &[]), 0);
    c.manage_once();
}

#[test]
fn the_pages_changes_are_what_the_engine_renders_by() {
    assert_eq!((wire::KEY_PUT, wire::KEY_DELETE, wire::KEY_COMMIT), (ctx::KEY_PUT, ctx::KEY_DELETE, ctx::KEY_COMMIT));
    assert_eq!((wire::KEY_STATUS, wire::KEY_GET, wire::BUSY), (ctx::KEY_STATUS, ctx::KEY_GET, ctx::E_BUSY));
    const { assert!(wire::CHUNK <= ctx::CHUNK_MAX) };

    let dir = std::env::temp_dir().join(format!("lsa-settings-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let default_sofa = std::env::var("LSA_TEST_SOFA").unwrap_or_else(|_| "/usr/share/libmysofa/default.sofa".into());
    let c = ctx::init_with(dir.clone(), default_sofa, false);
    c.control.set_level(LEVEL_MULTICHANNEL);
    c.control.set_device_mode(SPEAKER, MODE_TRANSAURAL);
    let t = ThreadShared::create(c, 13, 48000, 480, STEREO, (SPEAKER, ""));
    t.device_changed(&[SPEAKER], &[b""]);

    // What the status says of the phone's speaker, before any setting.
    assert_eq!(get(wire::SETTINGS), None, "no settings yet");
    let (text, s) = status(c);
    let th = s.thread("speaker").unwrap_or_else(|| panic!("no speaker thread in:\n{text}"));
    assert_eq!((th.positions.as_str(), th.auto.as_str(), th.mode.as_str()), ("FL,FR", "speakers", "speakers"), "{text}");

    // Headphones, from the speaker's page.
    let mut page = Session::open(Some("speaker"), "", s.active_text("speaker", true).as_deref());
    assert_eq!((page.value(MODE).as_str(), page.source(MODE), page.renders()), ("auto", Source::Default, "speakers"));
    page.set(MODE, "headphones").unwrap();
    assert_eq!(page.renders(), "headphones", "before it is committed");
    let text = page.commit("").unwrap();
    commit(c, &text);
    assert_eq!(get(wire::SETTINGS).as_deref(), Some(text.as_str()), "kept as it was sent");
    let (raw, now) = status(c);
    assert!(now.generation > s.generation, "the commit counted: {raw}");
    let th = now.thread("speaker").unwrap();
    assert_eq!((th.auto.as_str(), th.mode.as_str()), ("speakers", "headphones"), "{raw}");

    // Every mode, and back to what all devices have.
    for mode in ["speakers", "passthrough", "auto"] {
        page.set(MODE, mode).unwrap();
        commit(c, &page.commit(&get(wire::SETTINGS).unwrap()).unwrap());
        let got = status(c).1.thread("speaker").unwrap().mode.clone();
        assert_eq!(got, if mode == "auto" { "speakers" } else { mode });
        assert_eq!(page.renders(), got, "the page says what the engine does");
    }
    let mut all = Session::open(None, &get(wire::SETTINGS).unwrap(), None);
    assert_eq!(all.renders(), "", "all devices: resolved per device");
    all.set(MODE, "passthrough").unwrap();
    commit(c, &all.commit(&get(wire::SETTINGS).unwrap()).unwrap());
    assert_eq!(status(c).1.thread("speaker").unwrap().mode, "speakers", "the device's own auto stands above it");
    page.refresh(&get(wire::SETTINGS).unwrap(), status(c).1.active_text("speaker", true).as_deref());
    page.reset(MODE);
    assert_eq!((page.value(MODE).as_str(), page.source(MODE)), ("passthrough", Source::Global));
    commit(c, &page.commit(&get(wire::SETTINGS).unwrap()).unwrap());
    assert_eq!(status(c).1.thread("speaker").unwrap().mode, "passthrough");

    // The other settings and a speaker's values, read back with the engine's parser.
    page.set(LATENCY, "12.5").unwrap();
    page.set(LFE_GAIN, "-3").unwrap();
    page.set(VIRTUAL, "SL,SR").unwrap();
    assert!(page.set(LATENCY, "401").is_err() && page.commit("").is_none(), "refused, and nothing is held of it");
    page.set(LATENCY, "12.5").unwrap();
    page.set(LFE_GAIN, "-3").unwrap();
    page.set(VIRTUAL, "SL,SR").unwrap();
    let (fl, fr) = (position_index("FL").unwrap(), position_index("FR").unwrap());
    page.set_speaker(fl, Field::Azimuth, 25.0).unwrap();
    page.set_speaker(fl, Field::Elevation, 5.0).unwrap();
    page.set_speaker(fr, Field::Distance, 2.4).unwrap();
    page.set_speaker(fr, Field::Level, -1.5).unwrap();
    page.set_speaker(fr, Field::Crossover, 80.0).unwrap();
    commit(c, &page.commit(&get(wire::SETTINGS).unwrap()).unwrap());
    let cfg = Config::from_facts(&lsa_settings::config::DeviceFacts::from_text(&page_facts(c)), &c.settings());
    assert_eq!((cfg.mode, cfg.latency_ms, cfg.lfe_gain_db, cfg.virtual_.as_str()), (Mode::Passthrough, 12.5, -3.0, "SL,SR"));
    assert_eq!((cfg.angles[fl], cfg.distances[fr], cfg.levels[fr], cfg.crossover[fr]), ((25.0, 5.0), Some(2.4), -1.5, Some(80.0)));
    assert!(cfg.warnings.is_empty(), "{:?}", cfg.warnings);

    // An imported HRTF set: its pieces, its name in the settings, and gone when nothing names it.
    let file: Vec<u8> = b"\x89HDF\r\n\x1a\n".iter().copied().chain((0..200_000u32).map(|i| i as u8)).collect();
    assert!(sofa::looks_like_sofa(&file));
    let h = file.chunks(1000).fold(sofa::HASH_START, sofa::hash);
    assert_eq!(h, sofa::hash(sofa::HASH_START, &file), "the same in any pieces");
    let path = sofa::path("/storage/My Ears (48k).SOFA", h);
    send(c, &path, &file, wire::CHUNK);
    assert_eq!(std::fs::read(dir.join(&path)).unwrap(), file);
    let before = get(wire::SETTINGS).unwrap();
    page.set(HRTF, &sofa::value(&path)).unwrap();
    let named = page.commit(&before).unwrap();
    commit(c, &named);
    assert_eq!(sofa::label(&page.value(HRTF)), "My_Ears__48k_");
    assert!(sofa::unused(&before, &named).is_empty());
    page.reset(HRTF);
    let without = page.commit(&named).unwrap();
    commit(c, &without);
    assert_eq!(sofa::unused(&named, &without), vec![path.clone()]);
    assert_eq!(post(wire::KEY_DELETE, path.as_bytes()), 0);
    c.manage_once();
    assert!(!dir.join(&path).exists());
    let _ = std::fs::remove_dir_all(&dir);
}

fn page_facts(c: &Ctx) -> String {
    status(c).1.active_text("speaker", true).unwrap()
}
