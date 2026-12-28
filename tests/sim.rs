//! End-to-end simulation: a fake screen receives typed characters and applies the engine's fixes.
use keyfix::engine::{Action, Engine, KeyEvent};
use keyfix::layout::{self, Layout, KC_DELETE, KC_SPACE};
use keyfix::pack::Pack;
use std::sync::Arc;
use std::collections::HashMap;

fn pack(lang: &str) -> Arc<Pack> {
    use std::sync::{Mutex, OnceLock};
    static CACHE: OnceLock<Mutex<HashMap<String, Arc<Pack>>>> = OnceLock::new();
    let mut c = CACHE.get_or_init(|| Mutex::new(HashMap::new())).lock().unwrap();
    c.entry(lang.to_string()).or_insert_with(|| {
        let p = format!("{}/packs/{}.kfpack", env!("CARGO_MANIFEST_DIR"), lang);
        Arc::new(Pack::parse(&std::fs::read(p).unwrap()).unwrap())
    }).clone()
}

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 { self.0 ^= self.0 << 13; self.0 ^= self.0 >> 7; self.0 ^= self.0 << 17; self.0 }
    fn f(&mut self) -> f64 { (self.next() >> 11) as f64 / (1u64 << 53) as f64 }
}

/// NOTE: these sentences are drawn from the same word list the engine looks words up in, so they are an easy test:
/// no names, slang or typos. The numbers that count come from examples/realtext.rs on real text.
/// Zipf-ish sampler over the top-N ranked words of a pack that are typeable on `lay`
struct Words { words: Vec<String>, cdf: Vec<f64> }
impl Words {
    fn new(p: &Pack, lay: &Layout, n: usize) -> Words {
        let mut words = vec![]; let mut cdf = vec![]; let mut acc = 0.0;
        for (r, w) in p.ranked_words().take(n * 3).enumerate() {
            if words.len() >= n { break; }
            if w.chars().all(|c| key_for(lay, c).is_some()) { acc += 1.0 / (r as f64 + 10.0); words.push(w.to_string()); cdf.push(acc); }
        }
        Words { words, cdf }
    }
    fn pick(&self, r: &mut Rng) -> &str {
        let x = r.f() * self.cdf.last().unwrap();
        let i = self.cdf.partition_point(|&c| c < x);
        &self.words[i.min(self.words.len() - 1)]
    }
}

fn key_for(l: &Layout, c: char) -> Option<(u16, bool)> {
    if c == ' ' { return Some((KC_SPACE, false)); }
    for k in 0..128u16 {
        if l.char_for(k, false) == Some(c) { return Some((k, false)); }
        if l.char_for(k, true) == Some(c) { return Some((k, true)); }
    }
    None
}

struct Sim { eng: Engine, layouts: Vec<Layout>, active: usize, screen: Vec<char>, now: u64, fixes: usize, undos: usize }
impl Sim {
    fn new(layouts: Vec<Layout>, packs: Vec<Arc<Pack>>, active: usize) -> Sim {
        Sim { eng: Engine::new(layouts.clone(), packs), layouts, active, screen: vec![], now: 1000, fixes: 0, undos: 0 }
    }
    fn press(&mut self, kc: u16, shift: bool) {
        self.now += 130;
        let c = self.layouts[self.active].char_for(kc, shift);
        let act = self.eng.on_key(KeyEvent { keycode: kc, shift, ..Default::default() }, self.active, self.now, false, &mut || true);
        if kc == KC_DELETE { self.screen.pop(); } else if let Some(c) = c { self.screen.push(c); }
        let is_undo = matches!(act, Action::Undo(_));
        match act {
            Action::None => {}
            Action::Fix(f) | Action::Undo(f) => {
                if is_undo { self.undos += 1 } else { self.fixes += 1 }
                for _ in 0..f.backspaces { self.screen.pop(); }
                self.screen.extend(f.text.chars());
                self.active = f.target;
            }
        }
    }
    /// type `intended` (as the user means it, in layout `intended_idx`) using whatever layout is active right now
    fn type_intended(&mut self, intended: &str, intended_idx: usize) {
        let il = self.layouts[intended_idx].clone();
        for c in intended.chars() { let (k, s) = key_for(&il, c).unwrap(); self.press(k, s); }
    }
    fn text(&self) -> String { self.screen.iter().collect() }
}

fn sentence(w: &Words, r: &mut Rng, n: usize, punct: bool) -> String {
    let mut out = vec![];
    for _ in 0..n {
        let mut s = w.pick(r).to_string();
        if punct && r.f() < 0.15 { s.push(if r.f() < 0.5 { ',' } else { '.' }); }
        out.push(s);
    }
    out.join(" ") + " "
}

fn en_he() -> (Vec<Layout>, Vec<Arc<Pack>>) { (vec![layout::us(), layout::hebrew()], vec![pack("en"), pack("he")]) }

#[test]
fn hebrew_typed_on_english_layout_is_fixed() {
    let (l, p) = en_he();
    let mut s = Sim::new(l, p, 0);
    s.type_intended("מה שלום ", 1);
    assert_eq!(s.text(), "מה שלום ", "screen: {}", s.text());
    assert_eq!(s.active, 1, "layout should have switched to Hebrew");
}

#[test]
fn english_typed_on_hebrew_layout_is_fixed() {
    let (l, p) = en_he();
    let mut s = Sim::new(l, p, 1);
    s.type_intended("how are you doing today ", 0);
    assert_eq!(s.text(), "how are you doing today ");
    assert_eq!(s.active, 0);
}

#[test]
fn correct_text_is_never_touched() {
    let (l, p) = en_he();
    let mut s = Sim::new(l, p, 0);
    s.type_intended("hello world this is a normal sentence with the usual words ", 0);
    assert_eq!(s.fixes, 0);
    let mut s = Sim::new(en_he().0, en_he().1, 1);
    s.type_intended("שלום עולם זה משפט רגיל עם המילים הרגילות ", 1);
    assert_eq!(s.fixes, 0);
}

#[test]
fn only_the_wrong_words_are_rewritten() {
    // user typed 3 correct English words, then forgot to switch for Hebrew words
    let (l, p) = en_he();
    let mut s = Sim::new(l, p, 0);
    s.type_intended("hello how are ", 0);
    s.type_intended("מה שלום אתה ", 1);
    assert_eq!(s.text(), "hello how are מה שלום אתה ", "screen: {}", s.text());
}

#[test]
fn urls_and_numbers_are_ignored() {
    let (l, p) = en_he();
    let mut s = Sim::new(l, p, 0);
    s.type_intended("see example.com and user@mail.org or 12345 ", 0);
    assert_eq!(s.fixes, 0, "screen: {}", s.text());
}

#[test]
fn trailing_punctuation_is_handled_both_ways() {
    let (l, p) = en_he();
    let mut s = Sim::new(l, p, 0);
    s.type_intended("שלום, מה שלומך. ", 1);
    assert_eq!(s.text(), "שלום, מה שלומך. ", "screen: {}", s.text());
    let mut s = Sim::new(en_he().0, en_he().1, 0);
    s.type_intended("hello, how are you. ", 0);
    assert_eq!(s.fixes, 0);
}

#[test]
fn backspace_right_after_a_fix_undoes_it_and_remembers() {
    let (l, p) = en_he();
    let mut s = Sim::new(l, p, 0);
    let il = s.layouts[1].clone();
    let mut typed = String::new();
    for c in "שלום עולם מה ".chars() {          // type until the first fix fires
        let (k, sh) = key_for(&il, c).unwrap();
        s.press(k, sh);
        typed.push(c);
        if s.fixes > 0 { break; }
    }
    assert_eq!(s.fixes, 1, "a fix should have fired");
    let fixed = s.text();
    assert!(fixed.chars().all(|c| c == ' ' || ('\u{5d0}'..='\u{5ea}').contains(&c)), "fixed text should be Hebrew: {fixed}");
    s.press(KC_DELETE, false);              // user disagrees
    assert_eq!(s.undos, 1);
    assert_eq!(s.active, 0, "back on the English layout");
    let restored = s.text();
    assert!(restored.chars().all(|c| c.is_ascii_lowercase() || c == ' ' || c == ';' || c == ',' || c == '.'), "original keys restored: {restored}");
    // typing the same gibberish again must now be left alone
    let fixes = s.fixes;
    s.press(KC_SPACE, false);
    assert_eq!(s.fixes, fixes);
}

#[test]
fn three_layouts_pick_the_right_one() {
    let layouts = vec![layout::us(), layout::hebrew(), layout::azerty_letters()];
    let packs = vec![pack("en"), pack("he"), pack("fr")];
    // French typed while the English layout is active
    let mut s = Sim::new(layouts.clone(), packs, 0);
    s.type_intended("maison jamais toujours aussi ", 2);
    assert_eq!(s.text(), "maison jamais toujours aussi ", "screen: {}", s.text());
    assert_eq!(s.active, 2);
    // Hebrew typed while English is active, with French also installed
    let mut s = Sim::new(layouts.clone(), vec![pack("en"), pack("he"), pack("fr")], 0);
    s.type_intended("שלום מה קורה אתה ", 1);
    assert_eq!(s.text(), "שלום מה קורה אתה ", "screen: {}", s.text());
    assert_eq!(s.active, 1);
    // English typed on the French layout
    let mut s = Sim::new(layouts, vec![pack("en"), pack("he"), pack("fr")], 2);
    s.type_intended("hello world about people ", 0);
    assert_eq!(s.text(), "hello world about people ", "screen: {}", s.text());
}

#[test]
fn missing_language_pack_means_no_auto_fix() {
    // Hebrew layout installed but no Hebrew pack: nothing to compare against, so do nothing (never crash)
    let mut s = Sim::new(vec![layout::us(), layout::hebrew()], vec![pack("en")], 0);
    s.type_intended("שלום עולם ", 1);
    assert_eq!(s.fixes, 0);
}

struct Stats { ok: usize, total: usize, fixes_on_correct: usize, words_before_fix: f64 }

fn run_case(intended_idx: usize, active_idx: usize, n: usize, words: usize, punct: bool, seed: u64) -> Stats {
    let (l, p) = en_he();
    let w = Words::new(&p[intended_idx], &l[intended_idx], 20000);
    let mut r = Rng(seed);
    let (mut ok, mut fixes_on_correct) = (0, 0);
    for _ in 0..n {
        let text = sentence(&w, &mut r, words, punct);
        let mut s = Sim::new(l.clone(), p.clone(), active_idx);
        s.type_intended(&text, intended_idx);
        if intended_idx == active_idx { if s.fixes > 0 { fixes_on_correct += 1 } } else if s.text() == text { ok += 1 }
    }
    Stats { ok, total: n, fixes_on_correct, words_before_fix: 0.0 }
}

#[test]
fn statistics_over_random_sentences() {
    let n = 2000;
    for punct in [false, true] {
        let a = run_case(1, 0, n, 5, punct, 11);   // meant Hebrew, English layout on
        let b = run_case(0, 1, n, 5, punct, 12);   // meant English, Hebrew layout on
        let c = run_case(0, 0, n, 8, punct, 13);   // correct English
        let d = run_case(1, 1, n, 8, punct, 14);   // correct Hebrew
        println!("punct={punct}: HE-on-EN fully fixed {}/{}  | EN-on-HE fully fixed {}/{}  | correct EN sentences with a wrong fix {}/{}  | correct HE {}/{}",
            a.ok, a.total, b.ok, b.total, c.fixes_on_correct, c.total, d.fixes_on_correct, d.total);
        let _ = a.words_before_fix;
        assert!(a.ok as f64 / a.total as f64 > 0.85, "HE-on-EN sentence success too low");
        assert!(b.ok as f64 / b.total as f64 > 0.85, "EN-on-HE sentence success too low");
        assert!((c.fixes_on_correct + d.fixes_on_correct) as f64 / (2.0 * n as f64) < 0.03, "too many false fixes");
    }
}

#[test]
#[ignore]
fn show_failures() {
    let (l, p) = en_he();
    for (intended, active, label) in [(1usize, 1usize, "correct HE wrongly fixed"), (1, 0, "HE-on-EN not fully fixed")] {
        let w = Words::new(&p[intended], &l[intended], 20000);
        let mut r = Rng(77);
        let mut shown = 0;
        for _ in 0..4000 {
            let text = sentence(&w, &mut r, 8, false);
            let mut s = Sim::new(l.clone(), p.clone(), active);
            s.type_intended(&text, intended);
            let bad = if intended == active { s.fixes > 0 } else { s.text() != text };
            if bad && shown < 12 { shown += 1; println!("[{label}] intended={text:?} screen={:?}", s.text()); }
        }
    }
}

/// real macOS Hebrew layout puts a geresh (U+05F3) on the W key; "what" then reads as the real Hebrew word ישא with a leading geresh
fn en_he_geresh() -> (Vec<Layout>, Vec<Arc<Pack>>) {
    let en = layout::us();
    let mut he = layout::hebrew();
    let (k, _) = key_for(&en, 'w').unwrap();
    he.set(k, Some('\u{05F3}'), Some('\u{05F3}'));
    (vec![en, he], vec![pack("en"), pack("he")])
}

#[test]
fn ambiguous_first_word_is_swept_into_the_fix() {
    for text in ["what do you think ", "what do you want ", "what is this thing "] {
        let (l, p) = en_he_geresh();
        let mut s = Sim::new(l, p, 1);
        s.type_intended(text, 0);
        assert_eq!(s.text(), text, "screen: {}", s.text());
        assert_eq!(s.active, 0);
    }
}

/// whatever char the real layout puts on W, an unknown one is penalised lightly and "what" ends up only slightly ahead
/// of the real Hebrew word ישא; the strong evidence of the following words must still carry it
#[test]
fn first_word_is_not_left_behind_for_any_w_char() {
    for ch in ['\'', '\u{05F3}', '"', '\u{05F4}'] {
        for text in ["what do you think ", "what do you want "] {
            let en = layout::us();
            let mut he = layout::hebrew();
            let (k, _) = key_for(&en, 'w').unwrap();
            he.set(k, Some(ch), Some(ch));
            let mut s = Sim::new(vec![en, he], vec![pack("en"), pack("he")], 1);
            s.type_intended(text, 0);
            assert_eq!(s.text(), text, "w -> {ch:?}: screen {}", s.text());
        }
    }
}

#[test]
#[ignore]
fn false_fix_damage() {
    // correct Hebrew sentences: how many words end up wrongly rewritten, summed
    let (l, p) = en_he();
    let w = Words::new(&p[1], &l[1], 20000);
    let mut r = Rng(4242);
    let (mut sentences, mut words_damaged) = (0, 0);
    for _ in 0..8000 {
        let text = sentence(&w, &mut r, 8, true);
        let mut s = Sim::new(l.clone(), p.clone(), 1);
        s.type_intended(&text, 1);
        if s.fixes > 0 { sentences += 1; }
        words_damaged += text.split_whitespace().zip(s.text().split_whitespace()).filter(|(a, b)| a != b).count();
    }
    println!("false-fixed sentences {sentences}/8000, words damaged {words_damaged}");
}

#[test]
fn ambiguous_word_at_start_of_run_is_swept_in() {
    // "pre" is a real English word and also the Hebrew "פרק"; nothing before it says the user was typing English on purpose
    let (l, p) = en_he();
    let mut s = Sim::new(l, p, 0);
    s.type_intended("פרק 128 נארוטו באנגלית ", 1);
    assert_eq!(s.text(), "פרק 128 נארוטו באנגלית ", "screen: {}", s.text());
}

fn fixes_on_correct(text: &str, idx: usize) -> (usize, String) {
    let (l, p) = en_he();
    let mut s = Sim::new(l, p, idx);
    s.type_intended(text, idx);
    (s.fixes, s.text())
}

/// every line here was wrongly "fixed" by v0.1 on real text
#[test]
fn real_text_that_must_be_left_alone() {
    for t in ["I look forward to your feedback on the GISB. ", "i use UTH's on all of my burrowing snakes. ", "with a US-based supporter ",
              "i'm going to try for 2 months ha ha only joking ", "Stay on it until the \"Saint-Michel Notre-Dame\" station. ", "are you going to quit soon? xuhui and i working till end of the month "] {
        assert_eq!(fixes_on_correct(t, 0), (0, t.to_string()));
    }
    for t in ["בג\"ץ אישר את החוק ", "לב מכבי פ\"ת מצמרת הליגה ", "פתח לחלל תת-קרקעי גדול ", "אוףףףףףףףף כואב מאוד ", "מאחלים לך הצלחה ביור שעשתה "] {
        assert_eq!(fixes_on_correct(t, 1), (0, t.to_string()));
    }
}

/// layouts disagree on what Shift+letter types in Hebrew: a Latin capital, the same Hebrew letter, or nothing at all
#[test]
fn capitals_survive_whatever_the_hebrew_layout_types_for_them() {
    let text = "What do you think? We go to Japan ";
    for variant in ["capital", "same", "nothing"] {
        let en = layout::us();
        let mut he = layout::hebrew();
        for &(k, n, sh) in layout::US_KEYS {
            if !n.is_ascii_alphabetic() { continue; }
            let base = he.char_for(k, false);
            he.set(k, base, match variant { "capital" => Some(sh), "same" => base, _ => None });
        }
        let en_keys: Vec<_> = text.chars().map(|c| key_for(&en, c).unwrap()).collect();
        let mut s = Sim::new(vec![en, he], vec![pack("en"), pack("he")], 1);
        for (k, sh) in en_keys { s.press(k, sh); }
        assert_eq!(s.text(), text, "Shift types: {variant}");
    }
}

/// macOS Hebrew: Shift+A types ש plus a vowel point, and apps differ in whether one Backspace removes both
#[test]
fn pointed_letters_are_left_alone_unless_we_know_how_to_delete_them() {
    let en = layout::us();
    let mut he = layout::hebrew();
    for &(k, n, _) in layout::US_KEYS { if n.is_ascii_alphabetic() { let base = he.char_for(k, false); he.set(k, base, None); } }
    let (a, _) = key_for(&en, 'a').unwrap();
    he.set_multi(a, true, "ש\u{5C1}");
    for known in [None, Some(1), Some(2)] {
        let mut e = Engine::new(vec![en.clone(), he.clone()], vec![pack("en"), pack("he")]);
        e.cfg.pointed_backspaces = known;
        let mut last = Action::None;
        for (i, c) in "And ".chars().enumerate() {
            let (k, sh) = key_for(&en, c).unwrap();
            last = e.on_key(KeyEvent { keycode: k, shift: sh, ..Default::default() }, 1, 1000 + 130 * i as u64, false, &mut || true);
        }
        match (known, last) {
            (None, Action::None) => {}
            (Some(n), Action::Fix(f)) => assert_eq!((f.backspaces, f.text.as_str(), f.target), (n + 3, "And ", 0)), // point(s) + מג + space
            (k, a) => panic!("{k:?}: {a:?}"),
        }
    }
}

/// v0.1 hid the user's keys from the engine for 150 ms after a fix, which left the next word's first letter behind
#[test]
fn a_second_wrong_word_right_after_a_fix_is_fixed_whole() {
    let (l, p) = en_he();
    let mut s = Sim::new(l, p, 1);
    s.type_intended("thanks ", 0);
    assert_eq!(s.active, 0);
    s.type_intended("אוהבים אותך ", 1);
    assert_eq!(s.text(), "thanks אוהבים אותך ");
}

#[test]
fn backspacing_into_the_previous_word_keeps_track() {
    let (l, p) = en_he();
    let mut s = Sim::new(l, p, 0);
    s.type_intended("so go ", 0);
    for _ in 0..2 { s.press(KC_DELETE, false); }   // "so g"
    s.type_intended("ood ", 0);
    assert_eq!((s.fixes, s.text().as_str()), (0, "so good "));
    // now the same with a word that does need fixing: the count of characters to delete must still be right
    let (l, p) = en_he();
    let mut s = Sim::new(l, p, 0);
    s.type_intended("אם ", 1);
    assert_eq!(s.fixes, 0, "\"to\" alone is ambiguous and must wait");
    for _ in 0..2 { s.press(KC_DELETE, false); }   // the space and the last letter
    s.type_intended("תה שלום ", 1);
    assert_eq!(s.text(), "אתה שלום ");
}
