//! macOS shim: reads the installed layouts, watches keystrokes (CGEventTap, listen-only),
//! asks the engine what to do, and applies fixes by posting backspaces + Unicode text.
//!
//! Everything here runs on the main thread inside the run loop (TIS APIs require that).
//! Raw FFI on purpose: zero dependencies.
#![allow(non_snake_case, non_upper_case_globals, clippy::missing_safety_doc)]

use std::collections::HashSet;
use std::ffi::{c_void, CStr};
use std::os::raw::c_char;
use std::process::Command;
use std::ptr;
use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::engine::{Action, Engine, Fix, KeyEvent};
use crate::layout::{Layout, KC_SPACE, US_KEYS};
use crate::pack::Pack;

type CFTypeRef = *const c_void;
type CFStringRef = *const c_void;
type CFArrayRef = *const c_void;
type CFDictionaryRef = *const c_void;
type CFDataRef = *const c_void;
type CFIndex = isize;
type CGEventRef = *mut c_void;
type CGEventTapProxy = *mut c_void;
type CFMachPortRef = *mut c_void;
type CFRunLoopSourceRef = *mut c_void;
type CFRunLoopRef = *mut c_void;
type TISInputSourceRef = *const c_void;
type TapCallback = extern "C" fn(CGEventTapProxy, u32, CGEventRef, *mut c_void) -> CGEventRef;

#[cfg_attr(target_os = "macos", link(name = "CoreFoundation", kind = "framework"))]
extern "C" {
    static kCFRunLoopCommonModes: CFStringRef;
    fn CFRelease(cf: CFTypeRef);
    fn CFRetain(cf: CFTypeRef) -> CFTypeRef;
    fn CFEqual(a: CFTypeRef, b: CFTypeRef) -> u8;
    fn CFArrayGetCount(a: CFArrayRef) -> CFIndex;
    fn CFArrayGetValueAtIndex(a: CFArrayRef, i: CFIndex) -> *const c_void;
    fn CFStringGetCString(s: CFStringRef, buf: *mut c_char, size: CFIndex, enc: u32) -> u8;
    fn CFDataGetBytePtr(d: CFDataRef) -> *const u8;
    fn CFRunLoopGetCurrent() -> CFRunLoopRef;
    fn CFRunLoopAddSource(rl: CFRunLoopRef, src: CFRunLoopSourceRef, mode: CFStringRef);
    fn CFRunLoopRun();
    fn CFMachPortCreateRunLoopSource(alloc: *const c_void, port: CFMachPortRef, order: CFIndex) -> CFRunLoopSourceRef;
}

#[cfg_attr(target_os = "macos", link(name = "CoreGraphics", kind = "framework"))]
extern "C" {
    fn CGEventTapCreate(tap: u32, place: u32, options: u32, events_of_interest: u64, callback: TapCallback, user_info: *mut c_void) -> CFMachPortRef;
    fn CGEventTapEnable(tap: CFMachPortRef, enable: bool);
    fn CGEventGetIntegerValueField(e: CGEventRef, field: u32) -> i64;
    fn CGEventSetIntegerValueField(e: CGEventRef, field: u32, v: i64);
    fn CGEventGetFlags(e: CGEventRef) -> u64;
    fn CGEventSetFlags(e: CGEventRef, flags: u64);
    fn CGEventCreateKeyboardEvent(source: *const c_void, vk: u16, down: bool) -> CGEventRef;
    fn CGEventKeyboardSetUnicodeString(e: CGEventRef, len: usize, s: *const u16);
    fn CGEventPost(loc: u32, e: CGEventRef);
    fn CGPreflightListenEventAccess() -> bool;
    fn CGRequestListenEventAccess() -> bool;
    fn CGPreflightPostEventAccess() -> bool;
    fn CGRequestPostEventAccess() -> bool;
}

#[cfg_attr(target_os = "macos", link(name = "Carbon", kind = "framework"))]
extern "C" {
    static kTISPropertyInputSourceID: CFStringRef;
    static kTISPropertyInputSourceType: CFStringRef;
    static kTISPropertyUnicodeKeyLayoutData: CFStringRef;
    static kTISPropertyInputSourceLanguages: CFStringRef;
    static kTISPropertyLocalizedName: CFStringRef;
    static kTISTypeKeyboardLayout: CFStringRef;
    fn TISCreateInputSourceList(props: CFDictionaryRef, include_all: bool) -> CFArrayRef;
    fn TISGetInputSourceProperty(src: TISInputSourceRef, key: CFStringRef) -> *const c_void;
    fn TISCopyCurrentKeyboardLayoutInputSource() -> TISInputSourceRef;
    fn TISSelectInputSource(src: TISInputSourceRef) -> i32;
    fn UCKeyTranslate(layout: *const u8, vk: u16, action: u16, mods: u32, kbd_type: u32, opts: u32,
                      dead: *mut u32, max: usize, actual: *mut usize, out: *mut u16) -> i32;
    fn LMGetKbdType() -> u8;
    fn IsSecureEventInputEnabled() -> u8;
}

const UTF8: u32 = 0x0800_0100;
const FIELD_KEYCODE: u32 = 9;
const FIELD_USERDATA: u32 = 42;
const MAGIC: i64 = 0x6b65_7966; // "keyf": marks events we posted ourselves
const FLAG_SHIFT: u64 = 0x0002_0000;
const FLAG_CTRL: u64 = 0x0004_0000;
const FLAG_ALT: u64 = 0x0008_0000;
const FLAG_CMD: u64 = 0x0010_0000;
const KC_BACKSPACE: u16 = 51;
const KC_K: u16 = 40;

const DEFAULT_EXCLUDES: &[&str] = &[
    "com.apple.Terminal", "com.googlecode.iterm2", "dev.warp.Warp-Stable", "com.mitchellh.ghostty",
    "org.alacritty", "net.kovidgoyal.kitty", "com.microsoft.VSCode", "com.apple.dt.Xcode", "com.jetbrains.",
];

const EMBEDDED_PACKS: &[(&str, &[u8])] = &[
    ("en", include_bytes!("../packs/en.kfpack")),
    ("he", include_bytes!("../packs/he.kfpack")),
    ("ru", include_bytes!("../packs/ru.kfpack")),
];

unsafe fn cfstr(s: *const c_void) -> Option<String> {
    if s.is_null() { return None; }
    let mut buf = [0 as c_char; 256];
    if CFStringGetCString(s, buf.as_mut_ptr(), 256, UTF8) == 0 { return None; }
    Some(CStr::from_ptr(buf.as_ptr()).to_string_lossy().into_owned())
}

enum KeyOutput { Nothing, One(char), Several(String) }

unsafe fn translate(layout: *const u8, kc: u16, shift: bool, kbd_type: u32) -> KeyOutput {
    let mut dead: u32 = 0;
    let mut len: usize = 0;
    let mut buf = [0u16; 4];
    // modifier state is passed as (carbon modifiers >> 8): shiftKey (0x0200) -> 2; options=1: no dead keys
    let st = UCKeyTranslate(layout, kc, 0, if shift { 2 } else { 0 }, kbd_type, 1, &mut dead, 4, &mut len, buf.as_mut_ptr());
    if st != 0 || len == 0 { return KeyOutput::Nothing; }
    let text = String::from_utf16_lossy(&buf[..len.min(4)]);
    let mut chars = text.chars();
    match (chars.next(), chars.next()) {
        (Some(c), None) if !c.is_control() => KeyOutput::One(c),
        (Some(_), Some(_)) => KeyOutput::Several(text),
        _ => KeyOutput::Nothing,
    }
}

/// Enabled keyboard layouts (not input methods), with their key maps read from macOS itself.
unsafe fn enumerate_layouts() -> (Vec<Layout>, Vec<TISInputSourceRef>) {
    let list = TISCreateInputSourceList(ptr::null(), false);
    if list.is_null() { return (vec![], vec![]); }
    let kbd_type = LMGetKbdType() as u32;
    let (mut layouts, mut srcs) = (vec![], vec![]);
    for i in 0..CFArrayGetCount(list) {
        let src = CFArrayGetValueAtIndex(list, i) as TISInputSourceRef;
        let ty = TISGetInputSourceProperty(src, kTISPropertyInputSourceType);
        if ty.is_null() || CFEqual(ty, kTISTypeKeyboardLayout) == 0 { continue; }
        let data = TISGetInputSourceProperty(src, kTISPropertyUnicodeKeyLayoutData);
        if data.is_null() { continue; }
        let id = cfstr(TISGetInputSourceProperty(src, kTISPropertyInputSourceID)).unwrap_or_default();
        let name = cfstr(TISGetInputSourceProperty(src, kTISPropertyLocalizedName)).unwrap_or_else(|| id.clone());
        let langs = TISGetInputSourceProperty(src, kTISPropertyInputSourceLanguages);
        let lang = if !langs.is_null() && CFArrayGetCount(langs) > 0 {
            cfstr(CFArrayGetValueAtIndex(langs, 0)).unwrap_or_default()
        } else { String::new() };
        let lang = lang.split(|c| c == '-' || c == '_').next().unwrap_or("").to_lowercase();
        let ptr = CFDataGetBytePtr(data);
        let mut l = Layout::new(&id, &name, &lang);
        for kc in 0..128u16 {
            let mut read = |shift| match translate(ptr, kc, shift, kbd_type) {
                KeyOutput::One(c) => Some(c),
                KeyOutput::Several(t) => { l.set_multi(kc, shift, &t); None }
                KeyOutput::Nothing => None,
            };
            let (normal, shifted) = (read(false), read(true));
            l.set(kc, normal, shifted);
        }
        CFRetain(src as CFTypeRef);
        layouts.push(l);
        srcs.push(src);
    }
    CFRelease(list as CFTypeRef);
    (layouts, srcs)
}

fn user_pack_dir() -> Option<std::path::PathBuf> {
    std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join("Library/Application Support/keyfix/packs"))
}

fn load_pack(lang: &str) -> Option<Arc<Pack>> {
    let mut dirs: Vec<std::path::PathBuf> = vec![];
    if let Some(d) = user_pack_dir() { dirs.push(d); }
    dirs.push("packs".into());
    for d in dirs {
        if let Ok(bytes) = std::fs::read(d.join(format!("{lang}.kfpack"))) {
            match Pack::parse(&bytes) { Ok(p) => return Some(Arc::new(p)), Err(e) => eprintln!("keyfix: bad pack {lang}: {e}") }
        }
    }
    EMBEDDED_PACKS.iter().find(|(l, _)| *l == lang).and_then(|(_, b)| Pack::parse(b).ok()).map(Arc::new)
}

struct App {
    engine: Engine,
    srcs: Vec<TISInputSourceRef>,
    ids: Vec<String>,
    names: Vec<String>,
    tap: CFMachPortRef,
    enabled: bool,
    verbose: bool,
    excluded: Vec<String>,
    front: (Instant, Option<String>),
    warned: HashSet<String>,
    start: Instant,
}

fn frontmost_bundle() -> Option<String> {
    let out = Command::new("lsappinfo").arg("front").output().ok()?;
    let asn = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if asn.is_empty() { return None; }
    let out = Command::new("lsappinfo").args(["info", "-only", "bundleid", &asn]).output().ok()?;
    crate::parse_lsappinfo_bundle(&String::from_utf8_lossy(&out.stdout))
}

fn is_excluded(excluded: &[String], front: &mut (Instant, Option<String>), warned: &mut HashSet<String>) -> bool {
    if excluded.is_empty() { return false; }
    if front.0.elapsed() > Duration::from_millis(500) { *front = (Instant::now(), frontmost_bundle()); }
    let Some(b) = &front.1 else { return false };
    let hit = excluded.iter().any(|e| if e.ends_with('.') { b.starts_with(e.as_str()) } else { b == e });
    if hit && warned.insert(b.clone()) {
        eprintln!("keyfix: not fixing in {b} (excluded app; pass --no-default-excludes to allow)");
    }
    hit
}

unsafe fn post_key(vk: u16, text: Option<&[u16]>) {
    for down in [true, false] {
        let e = CGEventCreateKeyboardEvent(ptr::null(), vk, down);
        if e.is_null() { continue; }
        CGEventSetFlags(e, 0);
        CGEventSetIntegerValueField(e, FIELD_USERDATA, MAGIC);
        if let Some(t) = text { CGEventKeyboardSetUnicodeString(e, t.len(), t.as_ptr()); }
        CGEventPost(0, e); // kCGHIDEventTap
        CFRelease(e as CFTypeRef);
    }
}

unsafe fn apply(app: &App, f: &Fix, label: &str, engine_time: Duration, t0: Instant) {
    for _ in 0..f.backspaces { post_key(KC_BACKSPACE, None); }
    for ch in f.text.chars() {
        let mut b = [0u16; 2];
        let u = ch.encode_utf16(&mut b);
        post_key(0, Some(u));
    }
    if let Some(src) = app.srcs.get(f.target) { TISSelectInputSource(*src); }
    let total = t0.elapsed();
    let dest = app.names.get(f.target).map(|s| s.as_str()).unwrap_or("?");
    if app.verbose {
        eprintln!("keyfix: {label}: deleted {} chars, typed {:?}, layout -> {dest} (engine {} us, total {} us)",
                  f.backspaces, f.text, engine_time.as_micros(), total.as_micros());
    } else {
        eprintln!("keyfix: {label}: {} chars -> layout {dest} (engine {} us, total {} us)",
                  f.backspaces, engine_time.as_micros(), total.as_micros());
    }
}

impl App {
    unsafe fn active_layout(&self) -> Option<usize> {
        let cur = TISCopyCurrentKeyboardLayoutInputSource();
        if cur.is_null() { return None; }
        let id = cfstr(TISGetInputSourceProperty(cur, kTISPropertyInputSourceID));
        CFRelease(cur as CFTypeRef);
        let id = id?;
        self.ids.iter().position(|x| *x == id)
    }
}

extern "C" fn tap_callback(_proxy: CGEventTapProxy, ty: u32, ev: CGEventRef, user: *mut c_void) -> CGEventRef {
    unsafe {
        let app = &mut *(user as *mut App);
        match ty {
            0xFFFF_FFFE | 0xFFFF_FFFF => { CGEventTapEnable(app.tap, true); return ev; } // tap was disabled by the system
            1 | 3 | 25 => { app.engine.reset(); return ev; }                                // mouse clicks
            10 => {}                                                                          // key down
            _ => return ev,
        }
        if CGEventGetIntegerValueField(ev, FIELD_USERDATA) == MAGIC { return ev; }
        let t0 = Instant::now();
        let keycode = CGEventGetIntegerValueField(ev, FIELD_KEYCODE) as u16;
        let flags = CGEventGetFlags(ev);
        let (shift, ctrl, alt, cmd) = (flags & FLAG_SHIFT != 0, flags & FLAG_CTRL != 0, flags & FLAG_ALT != 0, flags & FLAG_CMD != 0);
        if ctrl && alt && !cmd && keycode == KC_K {
            app.enabled = !app.enabled;
            app.engine.reset();
            eprintln!("keyfix: {}", if app.enabled { "resumed" } else { "paused (Ctrl+Option+K to resume)" });
            return ev;
        }
        if !app.enabled { return ev; }
        let Some(active) = app.active_layout() else { app.engine.reset(); return ev };
        let suppressed = IsSecureEventInputEnabled() != 0;
        let now_ms = app.start.elapsed().as_millis() as u64;
        let kev = KeyEvent { keycode, shift, cmd, ctrl, alt };
        if app.verbose && keycode == KC_SPACE && !suppressed {
            for (i, line) in app.engine.trace().iter().enumerate() { eprintln!("  word {}: {line}", i + 1); }
        }
        let action = {
            let App { engine, excluded, front, warned, .. } = &mut *app;
            let mut allow = || !is_excluded(excluded, front, warned);
            engine.on_key(kev, active, now_ms, suppressed, &mut allow)
        };
        let engine_time = t0.elapsed();
        match action {
            Action::None => {}
            // our own events carry MAGIC and were skipped above; the user's next keys must reach the engine without a gap
            Action::Fix(f) => apply(app, &f, "fixed", engine_time, t0),
            Action::Undo(f) => apply(app, &f, "undone", engine_time, t0),
        }
        ev
    }
}

fn usage() {
    eprintln!("keyfix - fixes text typed on the wrong keyboard layout

  keyfix run [--verbose] [--exclude BUNDLE_ID]... [--no-default-excludes] [--pointed-backspaces 1|2]
  keyfix layouts [--keys] show detected layouts and which have language packs (--keys: what each letter key types)

Ctrl+Option+K pauses/resumes. Ctrl+Option+Z right after a fix undoes it (and those words are left alone from then on).
Grant your terminal app 'Input Monitoring' and 'Accessibility' in System Settings > Privacy & Security.");
}

fn setup() -> (Engine, Vec<TISInputSourceRef>, Vec<String>, Vec<String>) {
    let (layouts, srcs) = unsafe { enumerate_layouts() };
    let langs: HashSet<String> = layouts.iter().map(|l| l.lang.clone()).collect();
    let packs: Vec<Arc<Pack>> = langs.iter().filter_map(|l| load_pack(l)).collect();
    let ids = layouts.iter().map(|l| l.id.clone()).collect();
    let names = layouts.iter().map(|l| l.name.clone()).collect();
    (Engine::new(layouts, packs), srcs, ids, names)
}

/// True when this is the executable of an installed KeyFix.app (macOS then grants permissions to the app, not a terminal).
fn in_app_bundle() -> bool {
    std::env::current_exe().is_ok_and(|p| p.to_string_lossy().contains(".app/Contents/MacOS/"))
}

pub fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(|s| s.as_str()) {
        Some("layouts") => {
            let (engine, _, _, _) = setup();
            for l in engine.layouts() {
                let mark = if engine.has_pack(&l.lang) { "auto-fix ON " } else { "no pack     " };
                println!("{mark} lang={:<3} {} ({})", l.lang, l.name, l.id);
            }
            if args.iter().any(|a| a == "--keys") {
                for l in engine.layouts() {
                    let row = |shift: bool| US_KEYS.iter().filter(|k| k.1.is_ascii_alphabetic()).map(|&(k, n, _)| {
                        let out = if let Some(t) = l.multi(k, shift) { format!("{t}({} characters)", t.chars().count()) } else { l.char_for(k, shift).map_or("(nothing)".to_string(), |c| c.to_string()) };
                        format!("{n}={out}")
                    }).collect::<Vec<_>>().join(" ");
                    println!("\n{}\n  plain: {}\n  shift: {}", l.name, row(false), row(true));
                }
            }
            let usable = engine.layouts().iter().filter(|l| engine.has_pack(&l.lang)).count();
            if usable < 2 { println!("\nNeed at least two layouts with language packs for auto-fix. Build more packs with tools/build_pack.py and put them in ~/Library/Application Support/keyfix/packs/"); }
        }
        Some("run") => run(&args[1..]),
        None if in_app_bundle() => run(&[]), // KeyFix.app was opened
        _ => usage(),
    }
}

fn run(args: &[String]) {
    let mut verbose = false;
    let mut pointed: Option<usize> = None;
    let mut excluded: Vec<String> = DEFAULT_EXCLUDES.iter().map(|s| s.to_string()).collect();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--verbose" => verbose = true,
            "--no-default-excludes" => excluded.clear(),
            "--pointed-backspaces" => { i += 1; pointed = args.get(i).and_then(|n| n.parse().ok()).filter(|n| (1..=2).contains(n)); }
            "--exclude" => { i += 1; if let Some(b) = args.get(i) { excluded.push(b.clone()); } }
            other => { eprintln!("unknown option {other}"); usage(); return; }
        }
        i += 1;
    }
    unsafe {
        if !CGPreflightListenEventAccess() { CGRequestListenEventAccess(); }
        if !CGPreflightPostEventAccess() { CGRequestPostEventAccess(); }
        let (mut engine, srcs, ids, names) = setup();
        if pointed.is_some() { engine.cfg.pointed_backspaces = pointed; }
        let usable: Vec<String> = engine.layouts().iter().filter(|l| engine.has_pack(&l.lang)).map(|l| l.name.clone()).collect();
        if usable.len() < 2 {
            eprintln!("keyfix: need at least two keyboard layouts with language packs (found {}). Run `keyfix layouts`.", usable.len());
            std::process::exit(2);
        }
        let app = Box::into_raw(Box::new(App {
            engine, srcs, ids, names, tap: ptr::null_mut(), enabled: true, verbose, excluded,
            front: (Instant::now() - Duration::from_secs(10), None), warned: HashSet::new(), start: Instant::now(),
        }));
        // key down + left/right/other mouse down
        let mask: u64 = (1 << 10) | (1 << 1) | (1 << 3) | (1 << 25);
        // session tap, head insert, listen-only
        let tap = CGEventTapCreate(1, 0, 1, mask, tap_callback, app as *mut c_void);
        if tap.is_null() {
            let who = if in_app_bundle() { "KeyFix" } else { "your terminal app" };
            eprintln!("keyfix: could not start the keyboard tap. Grant {who} 'Input Monitoring' and 'Accessibility'\n        in System Settings > Privacy & Security, then run again.");
            std::process::exit(1);
        }
        (*app).tap = tap;
        let source = CFMachPortCreateRunLoopSource(ptr::null(), tap, 0);
        CFRunLoopAddSource(CFRunLoopGetCurrent(), source, kCFRunLoopCommonModes);
        CGEventTapEnable(tap, true);
        eprintln!("keyfix: running. Layouts with auto-fix: {}. Ctrl+Option+K pauses, Ctrl+Option+Z undoes the last fix.", usable.join(", "));
        CFRunLoopRun();
    }
}
