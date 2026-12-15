//! JNI for Settings' Spatial Audio page: the functions of
//! `com.android.settings.notification.spatialaudio.LsaNative`, each a call
//! into `lsa_settings`. Lists of names go over as lines of one string. A
//! session is a handle the page holds and uses on its main thread only. A
//! call that makes no sense (a closed session, a key the page does not have)
//! is a Java RuntimeException, as is an error of JNI's: nothing here panics,
//! which on the device would end Settings (the ROM's panic=abort).

use jni::EnvUnowned;
use jni::errors::ThrowRuntimeExAndDefault;
use jni::objects::{JByteArray, JClass, JDoubleArray, JFloatArray, JIntArray, JString};
use jni::sys::{jboolean, jdouble, jfloat, jint, jlong};

use lsa_settings::facts::{Status, device_names, split_name};
use lsa_settings::model::Scope;
use lsa_settings::positions::NAMES;
use lsa_settings::session::{FIELDS, Field, Session, field_range, key_index, key_range, number_text};
use lsa_settings::{sofa, wire};

/// Why a call threw.
#[derive(Debug)]
enum Fault {
    Jni(jni::errors::Error),
    Misuse(&'static str),
}

impl std::fmt::Display for Fault {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Fault::Jni(e) => e.fmt(f),
            Fault::Misuse(what) => f.write_str(what),
        }
    }
}

impl std::error::Error for Fault {}

impl From<jni::errors::Error> for Fault {
    fn from(e: jni::errors::Error) -> Fault {
        Fault::Jni(e)
    }
}

type Result<T> = std::result::Result<T, Fault>;

/// A Java string, "" for null.
fn text(env: &jni::Env, s: &JString) -> Result<String> {
    if s.is_null() { Ok(String::new()) } else { Ok(s.try_to_string(env)?) }
}

/// The first `len` bytes of a Java array.
fn bytes(env: &jni::Env, a: &JByteArray, len: jint) -> Result<Vec<u8>> {
    let mut v = vec![0i8; len.max(0) as usize];
    a.get_region(env, 0, &mut v)?;
    Ok(v.into_iter().map(|b| b as u8).collect())
}

/// The session behind a page's handle.
fn session<'a>(h: jlong) -> Result<&'a mut Session> {
    if h == 0 {
        return Err(Fault::Misuse("a closed session"));
    }
    // SAFETY: `h` is `open`'s Box, not closed yet (the page clears its copy
    // when it closes it), and the page's calls come from one thread.
    Ok(unsafe { &mut *(h as *mut Session) })
}

/// A page's key, by its name in settings.ini.
fn key(env: &jni::Env, name: &JString) -> Result<usize> {
    key_index(&text(env, name)?).ok_or(Fault::Misuse("not a key of the page"))
}

fn field(f: jint) -> Result<Field> {
    usize::try_from(f).ok().and_then(|f| FIELDS.get(f)).copied().ok_or(Fault::Misuse("not a speaker's field"))
}

fn string<'l>(env: &mut jni::Env<'l>, s: impl AsRef<str>) -> Result<JString<'l>> {
    Ok(env.new_string(s)?)
}

/// `fn name(env, args...) -> type { body }` as the native method `name`.
macro_rules! native {
    ($(#[$doc:meta])* fn $name:ident = $symbol:ident($env:ident $(, $arg:ident: $ty:ty)*) $(-> $ret:ty)? $body:block) => {
        $(#[$doc])*
        #[unsafe(no_mangle)]
        pub extern "system" fn $symbol<'l>(mut unowned: EnvUnowned<'l>, _class: JClass<'l> $(, $arg: $ty)*) $(-> $ret)? {
            unowned.with_env(|$env| -> Result<_> { $body }).resolve::<ThrowRuntimeExAndDefault>()
        }
    };
}

// ----- the engine's messages -----

native! {
    /// Keys put, delete, commit, status, get; the engine's "busy"; the bytes of a piece;
    /// the largest SOFA file.
    fn constants = Java_com_android_settings_notification_spatialaudio_LsaNative_constants(env) -> JIntArray<'l> {
        let v = [
            wire::KEY_PUT as jint, wire::KEY_DELETE as jint, wire::KEY_COMMIT as jint, wire::KEY_STATUS as jint,
            wire::KEY_GET as jint, wire::BUSY, wire::CHUNK as jint, sofa::SIZE_MAX as jint,
        ];
        let a = JIntArray::new(env, v.len())?;
        a.set_region(env, 0, &v)?;
        Ok(a)
    }
}

native! {
    fn put = Java_com_android_settings_notification_spatialaudio_LsaNative_put(
        env, path: JString<'l>, total: jlong, offset: jlong, data: JByteArray<'l>, len: jint) -> JByteArray<'l> {
        let m = wire::put(&text(env, &path)?, total as u64, offset as u64, &bytes(env, &data, len)?);
        Ok(env.byte_array_from_slice(&m)?)
    }
}

// ----- devices and the status -----

native! {
    /// `connected`: a line per output, its internal type and its address.
    fn devices = Java_com_android_settings_notification_spatialaudio_LsaNative_devices(
        env, connected: JString<'l>, settings: JString<'l>) -> JString<'l> {
        let connected: Vec<(u32, String)> = text(env, &connected)?
            .lines()
            .filter_map(|l| {
                let (t, a) = l.split_once(' ').unwrap_or((l, ""));
                Some((t.parse::<i32>().ok()? as u32, a.to_string()))
            })
            .collect();
        let names = device_names(&connected, &text(env, &settings)?).join("\n");
        string(env, names)
    }
}

native! {
    /// The internal type of a device by its settings name; 0: no Android device.
    fn device_type = Java_com_android_settings_notification_spatialaudio_LsaNative_deviceType(env, name: JString<'l>) -> jint {
        Ok(split_name(&text(env, &name)?).map_or(0, |(t, _)| t as jint))
    }
}

native! {
    fn device_address = Java_com_android_settings_notification_spatialaudio_LsaNative_deviceAddress(env, name: JString<'l>) -> JString<'l> {
        let name = text(env, &name)?;
        string(env, split_name(&name).map_or("", |(_, a)| a))
    }
}

native! {
    fn generation = Java_com_android_settings_notification_spatialaudio_LsaNative_generation(env, status: JString<'l>) -> jint {
        Ok(Status::parse(&text(env, &status)?).generation as jint)
    }
}

native! {
    /// `device` null: of any device.
    fn problems = Java_com_android_settings_notification_spatialaudio_LsaNative_problems(
        env, status: JString<'l>, device: JString<'l>) -> JString<'l> {
        let of = if device.is_null() { None } else { Some(text(env, &device)?) };
        let lines = Status::parse(&text(env, &status)?).problems(of.as_deref()).join("\n");
        string(env, lines)
    }
}

// ----- imported HRTF sets -----

native! {
    fn looks_like_sofa = Java_com_android_settings_notification_spatialaudio_LsaNative_looksLikeSofa(
        env, head: JByteArray<'l>, len: jint) -> jboolean {
        Ok(sofa::looks_like_sofa(&bytes(env, &head, len)?) as jboolean)
    }
}

native! {
    fn hash_start = Java_com_android_settings_notification_spatialaudio_LsaNative_hashStart(_env) -> jlong {
        Ok(sofa::HASH_START as jlong)
    }
}

native! {
    fn hash = Java_com_android_settings_notification_spatialaudio_LsaNative_hash(
        env, h: jlong, data: JByteArray<'l>, len: jint) -> jlong {
        Ok(sofa::hash(h as u64, &bytes(env, &data, len)?) as jlong)
    }
}

native! {
    fn sofa_path = Java_com_android_settings_notification_spatialaudio_LsaNative_sofaPath(
        env, name: JString<'l>, hash: jlong) -> JString<'l> {
        let p = sofa::path(&text(env, &name)?, hash as u64);
        string(env, p)
    }
}

native! {
    fn sofa_value = Java_com_android_settings_notification_spatialaudio_LsaNative_sofaValue(env, path: JString<'l>) -> JString<'l> {
        let v = sofa::value(&text(env, &path)?);
        string(env, v)
    }
}

native! {
    /// `hrtf`'s value for the phone's own set.
    fn sofa_built_in = Java_com_android_settings_notification_spatialaudio_LsaNative_sofaBuiltIn(env) -> JString<'l> {
        string(env, sofa::BUILT_IN)
    }
}

native! {
    fn sofa_label = Java_com_android_settings_notification_spatialaudio_LsaNative_sofaLabel(env, value: JString<'l>) -> JString<'l> {
        let v = text(env, &value)?;
        string(env, sofa::label(&v))
    }
}

native! {
    fn unused_sofas = Java_com_android_settings_notification_spatialaudio_LsaNative_unusedSofas(
        env, before: JString<'l>, after: JString<'l>) -> JString<'l> {
        let lines = sofa::unused(&text(env, &before)?, &text(env, &after)?).join("\n");
        string(env, lines)
    }
}

// ----- a page's session -----

/// The facts of the session's device, from the engine's status.
fn facts(device: Option<&str>, status: &str, connected: bool) -> Option<String> {
    Status::parse(status).active_text(device?, connected)
}

native! {
    /// `device` null: all devices.
    fn open = Java_com_android_settings_notification_spatialaudio_LsaNative_open(
        env, device: JString<'l>, settings: JString<'l>, status: JString<'l>, connected: jboolean) -> jlong {
        let device = if device.is_null() { None } else { Some(text(env, &device)?) };
        let active = facts(device.as_deref(), &text(env, &status)?, connected);
        let s = Session::open(device.as_deref(), &text(env, &settings)?, active.as_deref());
        Ok(Box::into_raw(Box::new(s)) as jlong)
    }
}

native! {
    fn close = Java_com_android_settings_notification_spatialaudio_LsaNative_close(_env, h: jlong) {
        if h != 0 {
            // SAFETY: `open`'s Box, given back once.
            drop(unsafe { Box::from_raw(h as *mut Session) });
        }
        Ok(())
    }
}

native! {
    fn refresh = Java_com_android_settings_notification_spatialaudio_LsaNative_refresh(
        env, h: jlong, settings: JString<'l>, status: JString<'l>, connected: jboolean) {
        let s = session(h)?;
        let device = match s.scope() {
            Scope::Device(d) => Some(d.clone()),
            Scope::Global => None,
        };
        let active = facts(device.as_deref(), &text(env, &status)?, connected);
        s.refresh(&text(env, &settings)?, active.as_deref());
        Ok(())
    }
}

native! {
    fn value = Java_com_android_settings_notification_spatialaudio_LsaNative_value(env, h: jlong, key: JString<'l>) -> JString<'l> {
        let k = self::key(env, &key)?;
        string(env, session(h)?.value(k))
    }
}

native! {
    /// 0 the renderer's default, 1 all devices' value, 2 the scope's own.
    fn source = Java_com_android_settings_notification_spatialaudio_LsaNative_source(env, h: jlong, key: JString<'l>) -> jint {
        let k = self::key(env, &key)?;
        Ok(session(h)?.source(k) as jint)
    }
}

native! {
    fn renders = Java_com_android_settings_notification_spatialaudio_LsaNative_renders(env, h: jlong) -> JString<'l> {
        string(env, session(h)?.renders())
    }
}

native! {
    /// Null: held. Else what the value must be.
    fn set = Java_com_android_settings_notification_spatialaudio_LsaNative_set(
        env, h: jlong, key: JString<'l>, value: JString<'l>) -> JString<'l> {
        let k = self::key(env, &key)?;
        match session(h)?.set(k, &text(env, &value)?) {
            Ok(()) => Ok(JString::null()),
            Err(e) => string(env, e),
        }
    }
}

native! {
    fn reset = Java_com_android_settings_notification_spatialaudio_LsaNative_reset(env, h: jlong, key: JString<'l>) {
        let k = self::key(env, &key)?;
        session(h)?.reset(k);
        Ok(())
    }
}

native! {
    /// The new settings.ini; null: nothing was held.
    fn commit = Java_com_android_settings_notification_spatialaudio_LsaNative_commit(
        env, h: jlong, current: JString<'l>) -> JString<'l> {
        match session(h)?.commit(&text(env, &current)?) {
            Some(t) => string(env, t),
            None => Ok(JString::null()),
        }
    }
}

native! {
    /// A number as settings.ini has it.
    fn number = Java_com_android_settings_notification_spatialaudio_LsaNative_number(env, v: jdouble) -> JString<'l> {
        string(env, number_text(v))
    }
}

/// A `double[]` of `v`.
fn doubles<'l>(env: &mut jni::Env<'l>, v: &[f64]) -> Result<JDoubleArray<'l>> {
    let a = JDoubleArray::new(env, v.len())?;
    a.set_region(env, 0, v)?;
    Ok(a)
}

native! {
    /// Lowest, highest, step.
    fn key_range_of = Java_com_android_settings_notification_spatialaudio_LsaNative_keyRange(env, key: JString<'l>) -> JDoubleArray<'l> {
        let (lo, hi, step) = key_range(self::key(env, &key)?).ok_or(Fault::Misuse("not a number's key"))?;
        doubles(env, &[lo, hi, step])
    }
}

native! {
    fn field_range_of = Java_com_android_settings_notification_spatialaudio_LsaNative_fieldRange(env, f: jint) -> JDoubleArray<'l> {
        let (lo, hi, step) = field_range(field(f)?);
        doubles(env, &[lo, hi, step])
    }
}

// ----- speakers -----

native! {
    /// Every position's name, in the order their numbers count.
    fn position_names = Java_com_android_settings_notification_spatialaudio_LsaNative_positionNames(env) -> JString<'l> {
        string(env, NAMES.join("\n"))
    }
}

native! {
    /// Eight numbers a speaker: its position, its five values by field, the
    /// fields that are set (bits), 1 for a low-frequency one.
    fn speakers = Java_com_android_settings_notification_spatialaudio_LsaNative_speakers(env, h: jlong) -> JDoubleArray<'l> {
        let mut v = Vec::new();
        for s in session(h)?.speakers() {
            v.push(s.position as f64);
            v.extend(s.values);
            v.extend([s.set as f64, s.lfe as u32 as f64]);
        }
        doubles(env, &v)
    }
}

native! {
    /// False: no such speaker, or no number.
    fn set_speaker = Java_com_android_settings_notification_spatialaudio_LsaNative_setSpeaker(
        _env, h: jlong, position: jint, f: jint, v: jdouble) -> jboolean {
        Ok(session(h)?.set_speaker(position as usize, field(f)?, v).is_ok() as jboolean)
    }
}

native! {
    fn reset_speaker = Java_com_android_settings_notification_spatialaudio_LsaNative_resetSpeaker(_env, h: jlong, position: jint, f: jint) {
        session(h)?.reset_speaker(position as usize, field(f)?);
        Ok(())
    }
}

native! {
    fn reset_all = Java_com_android_settings_notification_spatialaudio_LsaNative_resetAll(_env, h: jlong, f: jint) {
        session(h)?.reset_all(field(f)?);
        Ok(())
    }
}

native! {
    /// A line per pair: `FL / FR`.
    fn broken_pairs = Java_com_android_settings_notification_spatialaudio_LsaNative_brokenPairs(env, h: jlong) -> JString<'l> {
        let lines: Vec<String> = session(h)?.broken_pairs().into_iter().map(|(l, r)| format!("{l} / {r}")).collect();
        string(env, lines.join("\n"))
    }
}

// ----- the 3D view (dp) -----

native! {
    fn scene_size = Java_com_android_settings_notification_spatialaudio_LsaNative_sceneSize(_env, h: jlong, w: jfloat, height: jfloat) {
        session(h)?.scene_size(w, height);
        Ok(())
    }
}

native! {
    fn scene_press = Java_com_android_settings_notification_spatialaudio_LsaNative_scenePress(_env, h: jlong, x: jfloat, y: jfloat) -> jboolean {
        Ok(session(h)?.scene_press(x, y) as jboolean)
    }
}

native! {
    fn scene_move = Java_com_android_settings_notification_spatialaudio_LsaNative_sceneMove(
        _env, h: jlong, x: jfloat, y: jfloat, dx: jfloat, dy: jfloat) {
        session(h)?.scene_move(x, y, dx, dy);
        Ok(())
    }
}

native! {
    fn scene_release = Java_com_android_settings_notification_spatialaudio_LsaNative_sceneRelease(_env, h: jlong) -> jboolean {
        Ok(session(h)?.scene_release() as jboolean)
    }
}

native! {
    fn scene_cancel = Java_com_android_settings_notification_spatialaudio_LsaNative_sceneCancel(_env, h: jlong) {
        session(h)?.scene_cancel();
        Ok(())
    }
}

native! {
    fn scene_zoom = Java_com_android_settings_notification_spatialaudio_LsaNative_sceneZoom(_env, h: jlong, factor: jfloat) {
        session(h)?.scene_zoom(factor);
        Ok(())
    }
}

native! {
    fn scene_reset = Java_com_android_settings_notification_spatialaudio_LsaNative_sceneReset(_env, h: jlong) {
        session(h)?.scene_reset();
        Ok(())
    }
}

native! {
    /// `Session::picture_numbers`.
    fn picture = Java_com_android_settings_notification_spatialaudio_LsaNative_picture(env, h: jlong) -> JFloatArray<'l> {
        let v = session(h)?.picture_numbers();
        let a = JFloatArray::new(env, v.len())?;
        a.set_region(env, 0, &v)?;
        Ok(a)
    }
}
