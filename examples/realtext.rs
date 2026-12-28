// Real-text benchmark. Build the cases with `python3 tools/real_cases.py bench`, then:
//   cargo run --release --example realtext -- FILE.tsv... [LAYOUTS] [--summary] [--fails KIND N]
// LAYOUTS: pc | same | mac         U.S. + an approximate Hebrew layout (two layouts; the first published numbers)
//          us,il-mac,ru-pc ...     any of us, il-mac, il-pc, ru-mac, ru-pc, ru-iso, ru-phonetic: real macOS key maps
// A line is: kind <tab> start layout <tab> (intended layout <tab> text)+   ; layouts are us, il, ru; the "user" never
// switches layout himself. Lines for a layout that is not installed are skipped.
use keyfix::{engine::{Action, Engine, KeyEvent}, layout::{self, Layout, KC_DELETE, KC_SPACE}, pack::Pack};
use std::{collections::{BTreeMap, HashMap}, sync::Arc};

#[path = "../tests/common/mod.rs"] mod common;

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

#[derive(Default)]
struct St { n: usize, ok: usize, words: usize, fixes: usize, bad_words: usize, rewritten: usize, wrong_target: usize, untypeable: usize }
impl St {
    fn add(&mut self, o: &St) {
        self.n += o.n; self.ok += o.ok; self.words += o.words; self.fixes += o.fixes; self.bad_words += o.bad_words;
        self.rewritten += o.rewritten; self.wrong_target += o.wrong_target; self.untypeable += o.untypeable;
    }
}

/// which row of the summary a kind belongs to
fn group(kind: &str) -> &'static str {
    let k = kind.split('@').next().unwrap().trim_start_matches("wrong_").trim_start_matches("ok_");
    if k.starts_with("mix") { "mix" } else if k.starts_with("short") { "short" } else if k.starts_with("sym") { "symbols" }
    else if k.contains("typo") || k.contains("lower") { "lower/typo" } else { "as written" }
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let fails = a.iter().position(|x| x == "--fails").map(|i| (a[i + 1].clone(), a[i + 2].parse::<usize>().unwrap()));
    let (files, rest): (Vec<&String>, Vec<&String>) = a.iter().partition(|x| x.ends_with(".tsv"));
    let variant = rest.first().filter(|x| !x.starts_with("--") && !x.contains('=')).map_or("pc", |s| s.as_str());
    let opt = |k: &str, d: u64| a.iter().find_map(|x| x.strip_prefix(k)).map_or(d, |v| v.parse().unwrap());
    // codes as used in the case files -> layout
    let (codes, lay): (Vec<&str>, Vec<Layout>) = if variant.contains(',') {
        variant.split(',').map(|v| (v.split('-').next().unwrap(), common::real(match v {
            "us" => "US", "il-mac" => "Hebrew", "il-pc" => "Hebrew-PC", "ru-mac" => "Russian", "ru-pc" => "RussianWin",
            "ru-iso" => "RussianWin-iso", "ru-phonetic" => "Russian-Phonetic", _ => panic!("unknown layout {v}"),
        }))).unzip()
    } else { (vec!["us", "il"], vec![layout::us(), hebrew(variant)]) };
    let packs: Vec<Arc<Pack>> = lay.iter().map(|l| Arc::new(Pack::parse(&std::fs::read(format!("packs/{}.kfpack", l.lang)).unwrap()).unwrap())).collect();
    // physical keys the user presses to get the text he means
    let rev: Vec<HashMap<char, (u16, bool)>> = lay.iter().map(|l| {
        let mut m = HashMap::new();
        // key 10 exists on ISO keyboards only
        for sh in [false, true] { for k in (0..128u16).filter(|&k| k != 10 || l.name.ends_with("iso")) { if let Some(c) = l.char_for(k, sh) { m.entry(c).or_insert((k, sh)); } } }
        m.insert(' ', (KC_SPACE, false));
        for (plain, mark) in [('"', '\u{05F4}'), ('\'', '\u{05F3}'), ('Ё', 'Ë')] { if let Some(&k) = m.get(&mark) { m.entry(plain).or_insert(k); } }
        m
    }).collect();
    let idx = |s: &str| codes.iter().position(|c| *c == s);
    let mut st: BTreeMap<String, St> = BTreeMap::new();
    let mut sums: BTreeMap<(&str, bool, String), St> = BTreeMap::new();
    let mut shown = 0;
    let text: String = files.iter().map(|f| std::fs::read_to_string(f).unwrap()).collect();
    for line in text.lines() {
        let f: Vec<&str> = line.split('\t').collect();
        if f[2..].iter().step_by(2).chain([&f[1]]).any(|c| idx(c).is_none()) { continue; }
        let mut active = idx(f[1]).unwrap();
        let mut e = Engine::new(lay.clone(), packs.clone());
        for kv in &a { if let Some((k, v)) = kv.split_once('=') { let v: f32 = v.parse().unwrap(); match k { "pointed" => e.cfg.pointed_backspaces = Some(v as usize), "start" => e.cfg.cost_start = v, "mid" => e.cfg.cost_mid = v, "shift" => e.cfg.shift_cost = v, "cap" => e.cfg.cap_unknown = v, "win" => e.cfg.window = v as usize, _ => {} } } }
        let (mut screen, mut now, mut one) = (Vec::<char>::new(), 1000u64, St { n: 1, ..St::default() });
        let mut want = String::new(); let mut last_fix = 0u64;
        for c in f[2..].chunks(2) {
            let me = idx(c[0]).unwrap();
            want.push_str(c[1]);
            for ch in c[1].chars() {
                let Some(&(kc, sh)) = rev[me].get(&ch) else { one.untypeable = 1; break };
                now += opt("gap=", 130);
                // drop_ms=N gap=M: simulate a shim that hides keys from the engine for N ms after a fix, at M ms per key
                let hidden = one.fixes > 0 && now - last_fix < opt("drop_ms=", 0);
                let act = if hidden { Action::None } else { e.on_key(KeyEvent { keycode: kc, shift: sh, ..Default::default() }, active, now, false, &mut || true) };
                if kc == KC_DELETE { screen.pop(); } else if let Some(c) = lay[active].char_for(kc, sh) { screen.push(c); } else if let Some(t) = lay[active].multi(kc, sh) { screen.extend(t.chars()); }
                if let Action::Fix(x) | Action::Undo(x) = act {
                    one.fixes += 1; last_fix = now; one.rewritten += x.text.split_whitespace().count(); one.wrong_target += (x.target != me) as usize;
                    for _ in 0..x.backspaces {
                        // pointed=1: one Backspace removes a letter together with its point; pointed=2: one at a time
                        let c = screen.pop();
                        if e.cfg.pointed_backspaces == Some(1) && matches!(c, Some('\u{05B9}' | '\u{05C1}')) { screen.pop(); }
                    }
                    screen.extend(x.text.chars()); active = x.target;
                }
            }
        }
        if one.untypeable > 0 { one = St { untypeable: 1, ..St::default() }; } else {
            let norm = |s: &str| -> String { s.chars().map(|c| match c { '\u{05F4}' => '"', '\u{05F3}' => '\'', 'Ë' => 'Ё', c => c }).collect() };
            let (got, want) = (norm(&screen.iter().collect::<String>()), norm(&want));
            one.words = want.split_whitespace().count();
            if got == want { one.ok = 1 } else {
                one.bad_words = want.split_whitespace().zip(got.split_whitespace()).filter(|(a, b)| a != b).count();
                if let Some((k, n)) = &fails { if *k == f[0] && shown < *n { shown += 1; println!("WANT {want}\nGOT  {got}\n"); } }
            }
        }
        st.entry(f[0].into()).or_default().add(&one);
        let path: Vec<&str> = f[2..].iter().step_by(2).copied().collect();
        sums.entry((group(f[0]), f[1] == path[0] && path.len() == 1, format!("{} typed on {}", path.join(" then "), f[1]))).or_default().add(&one);
    }
    let w = st.keys().map(|k| k.len()).max().unwrap_or(0).max(16);
    let row = |name: &str, s: &St, ok: bool| println!("{name:<w$}{:>7}{:>9}{:>9.2}{:>9.2}{:>10}{:>14}{:>11.2}{:>10}{:>8}", s.n, s.words, 100.0 * s.ok as f64 / s.n as f64, 100.0 * s.bad_words as f64 / s.words as f64, s.fixes,
        if s.fixes > 0 && ok { format!("{}", s.words / s.fixes) } else { "-".into() }, s.rewritten as f64 / s.fixes.max(1) as f64, s.wrong_target, s.untypeable);
    let header = |name: &str| println!("{name:<w$}{:>7}{:>9}{:>9}{:>9}{:>10}{:>14}{:>11}{:>10}{:>8}", "n", "words", "exact%", "badword%", "fixes", "words/fix", "words late", "wrongtgt", "skipped");
    if !a.iter().any(|x| x == "--summary") {
        header("kind");
        for (k, s) in &st { row(k, s, k.starts_with("ok")); }
        return;
    }
    for ok in [false, true] {
        header(if ok { "CORRECT LAYOUT" } else { "WRONG LAYOUT" });
        for g in ["as written", "lower/typo", "short", "mix", "symbols"] {
            let mut all = St::default();
            for ((_, _, dir), s) in sums.iter().filter(|(k, _)| k.0 == g && k.1 == ok) { row(&format!("  {dir}"), s, ok); all.add(s); }
            if all.n > 0 { row(g, &all, ok); }
        }
    }
}
