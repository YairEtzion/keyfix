// Real-text benchmark. Build the cases with `python3 tools/real_cases.py bench`, then:
//   cargo run --release --example realtext -- bench/test.tsv [pc|same|mac] [--fails KIND N]
// A line is: kind <tab> start layout <tab> (intended layout <tab> text)+   ; the "user" never switches layout himself.
use keyfix::{engine::{Action, Engine, KeyEvent}, layout::{self, Layout, KC_DELETE, KC_SPACE}, pack::Pack};
use std::{collections::{BTreeMap, HashMap}, sync::Arc};

/// Hebrew layout variants differ in what Shift+letter and W produce.
fn hebrew(variant: &str) -> Layout {
    let mut l = layout::hebrew();
    for &(k, n, s) in layout::US_KEYS {
        let base = l.char_for(k, false);
        let sh = match (variant, n) {
            (_, ',') => Some('>'), (_, '.') => Some('<'),
            // PC-style: Shift+letter types the Latin capital
            ("pc", _) => Some(s),
            // macOS "Hebrew" (com.apple.keylayout.Hebrew): most Shift+letter combinations type nothing
            ("same", c) if c.is_ascii_alphabetic() => l.char_for(k, false),
            ("mac", 'd') => Some('\u{201E}'),
            ("mac", c) if c.is_ascii_alphabetic() => None,
            ("mac", '7') => Some('\u{20AA}'), ("mac", '9') => Some(')'), ("mac", '0') => Some('('), ("mac", '\'') => Some('\u{05F4}'),
            _ => Some(s),
        };
        let base = if variant == "mac" && n == 'w' { Some('\u{05F3}') } else { base };
        l.set(k, base, sh);
        // confirmed with `keyfix layouts --keys` on macOS: these type a letter plus a vowel point
        if variant == "mac" && matches!(n, 'a' | 'c' | 'k' | 'u') { let t = format!("{}\u{05B9}", base.unwrap()); l.set_multi(k, true, &t); }
    }
    l
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let variant = a.get(2).map(|s| s.as_str()).unwrap_or("pc");
    let fails = a.iter().position(|x| x == "--fails").map(|i| (a[i + 1].clone(), a[i + 2].parse::<usize>().unwrap()));
    let lay = vec![layout::us(), hebrew(variant)];
    let packs: Vec<Arc<Pack>> = ["en", "he"].iter().map(|n| Arc::new(Pack::parse(&std::fs::read(format!("packs/{n}.kfpack")).unwrap()).unwrap())).collect();
    // physical keys the user presses to get the text he means
    let press = [layout::us(), hebrew(variant)];
    let rev: Vec<HashMap<char, (u16, bool)>> = press.iter().map(|l| {
        let mut m = HashMap::new();
        for sh in [false, true] { for k in 0..128u16 { if let Some(c) = l.char_for(k, sh) { m.entry(c).or_insert((k, sh)); } } }
        m.insert(' ', (KC_SPACE, false));
        for (plain, mark) in [('"', '\u{05F4}'), ('\'', '\u{05F3}')] { if let Some(&k) = m.get(&mark) { m.entry(plain).or_insert(k); } }
        m
    }).collect();
    let idx = |s: &str| if s == "us" { 0usize } else { 1 };
    #[derive(Default)] struct St { n: usize, ok: usize, words: usize, fixes: usize, bad_words: usize, rewritten: usize }
    let mut st: BTreeMap<String, St> = BTreeMap::new();
    let mut shown = 0;
    for line in std::fs::read_to_string(&a[1]).unwrap().lines() {
        let f: Vec<&str> = line.split('\t').collect();
        let mut active = idx(f[1]);
        let mut e = Engine::new(lay.clone(), packs.clone());
        for kv in &a { if let Some((k, v)) = kv.split_once('=') { let v: f32 = v.parse().unwrap(); match k { "pointed" => e.cfg.pointed_backspaces = Some(v as usize), "start" => e.cfg.cost_start = v, "mid" => e.cfg.cost_mid = v, "shift" => e.cfg.shift_cost = v, "cap" => e.cfg.cap_unknown = v, "win" => e.cfg.window = v as usize, _ => {} } } }
        let (mut screen, mut now, mut fixes, mut rewritten) = (Vec::<char>::new(), 1000u64, 0, 0);
        let mut want = String::new(); let mut last_fix = 0u64;
        let mut typeable = true;
        for c in f[2..].chunks(2) {
            let r = &rev[idx(c[0])];
            want.push_str(c[1]);
            for ch in c[1].chars() {
                let Some(&(kc, sh)) = r.get(&ch) else { typeable = false; break };
                now += a.iter().find_map(|x| x.strip_prefix("gap=")).map_or(130, |v| v.parse().unwrap());
                // drop_ms=N gap=M: simulate a shim that hides keys from the engine for N ms after a fix, at M ms per key
                let opt = |k: &str, d: u64| a.iter().find_map(|x| x.strip_prefix(k)).map_or(d, |v| v.parse().unwrap());
                let hidden = fixes > 0 && now - last_fix < opt("drop_ms=", 0);
                let act = if hidden { Action::None } else { e.on_key(KeyEvent { keycode: kc, shift: sh, ..Default::default() }, active, now, false, &mut || true) };
                if kc == KC_DELETE { screen.pop(); } else if let Some(c) = lay[active].char_for(kc, sh) { screen.push(c); } else if let Some(t) = lay[active].multi(kc, sh) { screen.extend(t.chars()); }
                if let Action::Fix(x) | Action::Undo(x) = act {
                    fixes += 1; last_fix = now; rewritten += x.text.split_whitespace().count();
                    for _ in 0..x.backspaces {
                        // pointed=1: one Backspace removes a letter together with its point; pointed=2: one at a time
                        let c = screen.pop();
                        if e.cfg.pointed_backspaces == Some(1) && c == Some('\u{05B9}') { screen.pop(); }
                    }
                    screen.extend(x.text.chars()); active = x.target;
                }
            }
        }
        if !typeable { continue; }
        let norm = |s: &str| -> String { s.chars().map(|c| match c { '\u{05F4}' => '"', '\u{05F3}' => '\'', c => c }).collect() };
        let (got, want) = (norm(&screen.iter().collect::<String>()), norm(&want));
        let s = st.entry(f[0].into()).or_default();
        s.n += 1; s.words += want.split_whitespace().count(); s.fixes += fixes; s.rewritten += rewritten;
        if got == want { s.ok += 1 } else {
            s.bad_words += want.split_whitespace().zip(got.split_whitespace()).filter(|(a, b)| a != b).count();
            if let Some((k, n)) = &fails { if *k == f[0] && shown < *n { shown += 1; println!("WANT {want}\nGOT  {got}\n"); } }
        }
    }
    if a.iter().any(|x| x == "--brief") {
        let f = |p: &str, he: bool| { let mut w = 0; let mut x = 0; for (k, s) in &st { if k.starts_with(p) && k.contains("he") == he { w += s.words; x += s.fixes; } } (w, x) };
        let r = |he: bool| { let (mut n, mut o) = (0, 0); for (k, s) in &st { if (k.starts_with("wrong") || k.starts_with("mix")) && !k.contains("short") && (k.contains("he") == he) { n += s.n; o += s.ok; } } 100.0 * o as f64 / n.max(1) as f64 };
        let sh: Vec<String> = st.iter().filter(|(k, _)| k.starts_with("wrong_short")).map(|(_, s)| format!("{:.1}", 100.0 * s.ok as f64 / s.n as f64)).collect();
        println!("{}  EN false {:?}  HE false {:?}  recov EN {:.2} HE/mix {:.2} short {:?}", a[3..].join(" "), f("ok", false), f("ok", true), r(false), r(true), sh);
        return;
    }
    println!("{:<16}{:>7}{:>9}{:>9}{:>9}{:>10}{:>14}{:>11}", "kind", "n", "words", "exact%", "badword%", "fixes", "words/fix", "words late");
    for (k, s) in &st {
        println!("{k:<16}{:>7}{:>9}{:>9.2}{:>9.2}{:>10}{:>14}{:>11.2}", s.n, s.words, 100.0 * s.ok as f64 / s.n as f64, 100.0 * s.bad_words as f64 / s.words as f64, s.fixes,
            if s.fixes > 0 && k.starts_with("ok") { format!("{}", s.words / s.fixes) } else { "-".into() }, s.rewritten as f64 / s.fixes.max(1) as f64);
    }
}
