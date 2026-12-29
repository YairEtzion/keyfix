//! End-to-end simulation: a fake screen receives typed characters and applies the engine's fixes.
use keyfix::engine::{Action, Engine, KeyEvent};
use keyfix::layout::{self, Layout, KC_DELETE, KC_SPACE, KC_Z};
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
        // the tap only listens: the app has already handled the user's own key when our keys arrive
        if kc == KC_DELETE { self.screen.pop().expect("Backspace on an empty screen"); } else if let Some(c) = c { self.screen.push(c); }
        else if let Some(t) = self.layouts[self.active].multi(kc, shift) { self.screen.extend(t.chars()); }
        self.show(act);
    }
    /// Ctrl+Option+Z
    fn undo(&mut self) {
        self.now += 130;
        let act = self.eng.on_key(KeyEvent { keycode: KC_Z, ctrl: true, alt: true, ..Default::default() }, self.active, self.now, false, &mut || true);
        self.show(act);
    }
    fn show(&mut self, act: Action) {
        let is_undo = matches!(act, Action::Undo(_));
        match act {
            Action::None => {}
            Action::Fix(f) | Action::Undo(f) => {
                if is_undo { self.undos += 1 } else { self.fixes += 1 }
                for _ in 0..f.backspaces { self.screen.pop().expect("a fix deleted more than there is"); }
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
fn undo_right_after_a_fix_restores_and_remembers() {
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
    s.undo();                               // user disagrees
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

/// sentences of the kinds that v0.1 wrongly "fixed" in real text (all but "ha ha" fail there on the Hebrew-PC key map)
#[test]
fn unusual_words_that_must_be_left_alone() {
    for text in ["we met at the GISR. ", "she keeps two UTV's in the barn ", "she works for a US-based bakery ", "the lab ordered three UTE's again ",
                 "we ran for 3 hours ha ha just kidding ", "Meet me by the \"Mont-Royal Petit-Pont\" sign. ", "she and vukhu went home early "] {
        for t in all_sets() { assert_eq!(type_on(t, EN, &[(text, EN)]), (0, text.to_string()), "{t}"); }
    }
    for text in ["בג\"ץ דחה את הבקשה ", "שיחקנו נגד קבוצה מפ\"ת אתמול ", "מצאנו חניון תת-קרקעי ליד הבית ", "אוףףףףף איזה יום ארוך ", "הטיול הסתיים ביור יפה "] {
        for t in all_sets() { assert_eq!(type_on(t, HE, &[(text, HE)]), (0, text.to_string()), "{t}"); }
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

// ---- Hebrew, Russian and English together, on the real macOS key maps ----

mod common;

/// every pairing of the Hebrew and Russian layouts macOS ships (without the phonetic one)
const TRIOS: [&str; 6] = ["us,il-mac,ru-mac", "us,il-mac,ru-pc", "us,il-mac,ru-iso", "us,il-pc,ru-mac", "us,il-pc,ru-pc", "us,il-pc,ru-iso"];
const EN: usize = 0;
const HE: usize = 1;
const RU: usize = 2;

fn real_sim(layouts: &str, active: usize) -> Sim {
    let l: Vec<Layout> = layouts.split(',').map(common::by_code).collect();
    let mut langs: Vec<&str> = l.iter().map(|l| l.lang.as_str()).collect();
    langs.sort(); langs.dedup();
    let packs = langs.into_iter().map(pack).collect();
    Sim::new(l, packs, active)
}
impl Sim {
    /// `type_intended` for the real layouts; '\u{8}' is Backspace
    fn type_real(&mut self, text: &str, idx: usize) {
        for c in text.chars() {
            if c == '\u{8}' { self.press(KC_DELETE, false); continue; }
            let l = &self.layouts[idx];
            // the macOS Hebrew layout has ״ and ׳ where others have " and '
            let same = match c { '"' => '\u{05F4}', '\'' => '\u{05F3}', c => c };
            let (k, sh) = key_for(l, c).or_else(|| key_for(l, same)).unwrap_or_else(|| panic!("{c:?} is not on {}", l.name));
            self.press(k, sh);
        }
    }
}
/// (number of fixes, text on screen) after typing `parts` = (text, layout it is meant in) with layout `active` on at the start
fn type_on(layouts: &str, active: usize, parts: &[(&str, usize)]) -> (usize, String) {
    let mut s = real_sim(layouts, active);
    for &(text, idx) in parts { s.type_real(text, idx); }
    (s.fixes, s.text().replace('\u{05F4}', "\"").replace('\u{05F3}', "'"))
}
fn left_alone(text: &str, idx: usize) {
    for t in TRIOS { assert_eq!(type_on(t, idx, &[(text, idx)]), (0, text.to_string()), "{t}"); }
}
fn fixed_from(text: &str, meant: usize, active: usize) {
    for t in TRIOS { assert_eq!(type_on(t, active, &[(text, meant)]).1, text, "{t}, layout {active} was on"); }
}

/// Shift+' and Shift+; are capitals in Russian, but in Hebrew they are still a quote and a colon
#[test]
fn hebrew_quotes_and_colons_survive_an_installed_russian_layout() {
    for t in ["צה\"ל הודיע על כך הבוקר ", "עורך: מיכאל לוי ", "\"נשיא נכבד: אני כותב לך ", "ח\"כ חדש נבחר ", "זה עלה מיליארד ש\"ח השנה "] {
        left_alone(t, HE);
        fixed_from(t, HE, EN);
        fixed_from(t, HE, RU);
    }
}

/// Б Ю Х Ъ Ё and, on the macOS layout, comma and period are on keys that type < > { } ~ ^ & in English
#[test]
fn russian_capitals_and_punctuation_that_land_on_symbol_keys() {
    for t in ["Большой дом ", "Хорошо, спасибо. ", "Юля пришла домой, а я нет. ", "Будет, конечно. ", "Это всё? Жаль, что так! "] {
        left_alone(t, RU);
        fixed_from(t, RU, EN);
        fixed_from(t, RU, HE);
    }
    // one word is enough
    for t in TRIOS { for active in [EN, HE] { assert_eq!(type_on(t, active, &[("Большой ", RU)]).0, 1, "{t}, {active}"); } }
}

/// the key left of 1 on an ISO keyboard types ё in Russian and nothing at all in Hebrew
#[test]
fn a_key_that_types_nothing_in_the_active_layout_is_remembered() {
    assert_eq!(type_on("us,il-mac,ru-iso", HE, &[("ёлка стоит дома ", RU)]).1, "ёлка стоит дома ");
}

#[test]
fn the_right_one_of_three_languages_is_chosen() {
    for (text, meant) in [("how are you doing today? ", EN), ("P.S. I nearly forgot, did you see it? ", EN), ("מה שלום כולם היום? ", HE), ("אני חושב שזה בסדר, תודה. ", HE),
                          ("как у тебя дела сегодня? ", RU), ("Я думаю, что всё будет хорошо. ", RU)] {
        for active in [EN, HE, RU] { if active != meant { fixed_from(text, meant, active); } else { left_alone(text, meant); } }
    }
}

#[test]
fn switching_language_in_the_middle_with_three_layouts() {
    let text = [("I will be there ", EN), ("שלום לכולם מהבית ", HE), ("спасибо большое за помощь ", RU)];
    for t in TRIOS { for (a, b) in [(0, 1), (0, 2), (1, 0), (1, 2), (2, 0), (2, 1)] {
        assert_eq!(type_on(t, a, &[text[a], text[b]]).1, format!("{}{}", text[a].0, text[b].0), "{t}");
    } }
}

/// ё is on a key that types a lone vowel point in Hebrew: the letters before it were forgotten when that was scored
#[test]
fn russian_words_with_yo_are_left_alone() {
    for t in ["Обнаружён новый остров ", "Перенесён на другой день "] { left_alone(t, RU); }
}

/// & is a period on the macOS Russian layout, < and { are letters on all of them
#[test]
fn addresses_code_and_links_are_left_alone() {
    for t in ["write to user@mail.org today ", "our R&D and Q&A teams ", "a B&B near the sea ", "in C++ and C# too ", "<div> and <b> are tags ", "use {name} or [a] here ",
              "it is 50% off ", "see #tag and ~/bin ", "x<y and a>b ", "http://gardenpathsinspringtime.blogspot.com/ "] {
        left_alone(t, EN);
        for he in ["us,il-mac", "us,il-pc"] { assert_eq!(type_on(he, EN, &[(t, EN)]), (0, t.to_string())); }
    }
}

/// "4." typed on a layout that has a letter on the period key belongs to the words after it
#[test]
fn a_number_goes_with_the_words_it_reads_as_a_number_with() {
    for t in TRIOS {
        assert_eq!(type_on(t, RU, &[("Но это было ", RU), ("4. Paris and the old river ", EN)]).1, "Но это было 4. Paris and the old river ", "{t}");
        assert_eq!(type_on(t, HE, &[("אבל זה היה ", HE), ("4. Paris and the old river ", EN)]).1, "אבל זה היה 4. Paris and the old river ", "{t}");
    }
}

/// Hebrew has : and . where English has : and /, so "word:..." reads as "xxxx://"
#[test]
fn a_colon_and_dots_in_hebrew_are_not_a_link() {
    for t in ["ריבלין:... ", "סמוטריץ:... ", "אמר סמוטריץ:.. ", "ההודעעה:... ", "הודעה:..מחר "] {
        left_alone(t, HE);
        for he in ["us,il-mac", "us,il-pc"] { assert_eq!(type_on(he, HE, &[(t, HE)]), (0, t.to_string()), "{he}"); }
    }
}

const DUOS: [&str; 2] = ["us,il-mac", "us,il-pc"];
fn all_sets() -> impl Iterator<Item = &'static str> { DUOS.into_iter().chain(TRIOS) }

#[test]
fn undo_restores_the_whole_line() {
    for t in all_sets() {
        let mut s = real_sim(t, EN);
        s.type_real("hello how are ", EN);
        s.type_real("מה שלום ", HE);
        assert_eq!(s.text(), "hello how are מה שלום ", "{t}");
        s.undo();
        assert_eq!((s.undos, s.active, s.text().as_str()), (1, EN, "hello how are nv akuo "), "{t}");
        // and from Hebrew to English, where the text that comes back has pointed letters or nothing at all for the capitals
        let mut s = real_sim(t, HE);
        s.type_real("שלום לכולם. ", HE);
        s.type_real("And ", EN);
        assert_eq!((s.fixes, s.text().as_str()), (1, "שלום לכולם. And "), "{t}");
        s.undo();
        let back = if t.contains("il-mac") { "שלום לכולם. ש\u{5C1}מג " } else { "שלום לכולם. Aמג " };
        assert_eq!((s.undos, s.active, s.text().as_str()), (1, HE, back), "{t}");
    }
}

/// Hebrew has no capitals: Shift on a letter is dropped, and what is typed is what was scored
#[test]
fn capitals_become_plain_hebrew_letters() {
    for t in all_sets() {
        for (typed, meant) in [("akuo Nv ", "שלום מה "), ("Akuo ", "שלום "), ("Nv akuo ", "מה שלום ")] {
            let mut s = real_sim(t, EN);
            s.type_real(typed, EN);
            assert_eq!(s.text(), meant, "{t}");
            let mut s = real_sim(t, EN);
            s.type_real("so we ", EN);
            s.type_real(typed, EN);
            s.type_real("vakunl vhuo ", EN); // enough evidence in the middle of a line
            assert_eq!(s.text(), format!("so we {meant}השלומך היום "), "{t}");
            s.undo();
            if s.undos > 0 { assert!(s.text().starts_with("so we ") && s.text().ends_with("vhuo "), "{t}: {}", s.text()); }
        }
    }
}

/// Shift+letter types nothing (macOS) or a Latin letter (PC) in Hebrew: a capitalised word that is Hebrew gets its letter back
#[test]
fn a_capital_typed_in_hebrew_gives_the_hebrew_letter() {
    for t in all_sets() {
        // only right after a fix: elsewhere the capital may be meant ("C" next to a Hebrew word)
        let after_fix = || { let mut s = real_sim(t, EN); s.type_real("akuo ", EN); assert_eq!((s.fixes, s.active), (1, HE), "{t}"); s };
        let mut s = real_sim(t, HE);
        s.type_real("אבל ", HE);
        s.type_real("Nv ", EN);
        assert_eq!(s.fixes, 0, "{t}");
        let mut s = after_fix();
        s.type_real("Nv ", EN);
        assert_eq!(s.text(), "שלום מה ", "{t}");
        s.undo(); // undone, and not done again
        let back = if t.contains("il-mac") { "שלום ה " } else { "שלום Nה " };
        assert_eq!((s.undos, s.text().as_str()), (1, back), "{t}");
        s.type_real("Nv ", EN);
        assert_eq!((s.fixes, s.text()), (2, format!("{back}{}", &back["שלום ".len()..])), "{t}");
        // English words and acronyms are not that; nor is a letter typed again because Shift made it vanish
        for text in ["TV ", "NBA ", "So "] { let mut s = after_fix(); s.type_real(text, EN); assert!(s.fixes == 1 || s.text().ends_with(text), "{t}: {}", s.text()); }
        let mut s = real_sim(t, HE);
        s.type_real("Nnfui ", EN);
        assert_eq!(s.fixes, 0, "{t}: {}", s.text());
    }
}

/// a character that the target layout does not have at all stays as it was typed
#[test]
fn a_key_the_target_does_not_have_keeps_its_character() {
    let mut s = real_sim("us,il-mac", EN);
    s.press(10, false); // § in English, nothing in Hebrew
    s.type_real("akuo vakunl vhuo ", EN);
    assert_eq!((s.fixes, s.text().as_str()), (1, "§שלום השלומך היום "));
    s.undo();
    assert!(s.undos == 0 || s.text().starts_with('§'), "{}", s.text());
}

#[test]
fn links_and_domains_are_no_reason_to_switch() {
    for text in ["www.ynet.co.il ", "www.tnt.co.il ", "go to www.ynet.co.il ", "ynet.co.il walla.co.il ", "see www.kan.org.il, www.mako.co.il. ", "(ynet.co.il) ",
                 "http://ynet.co.il/news ", "dan@mail.com bob@mail.net ", "dani@gmail.com, yossi@gmail.com, ", "/usr/local/bin /etc/hosts ", "~/Library ./build/run.sh ",
                 "src/main.rs tests/sim.rs ", "notes.txt readme.md config.toml "] {
        for t in all_sets() { assert_eq!(type_on(t, EN, &[(text, EN)]), (0, text.to_string()), "{t}"); }
    }
    // the words after a link are still fixed, and the link stays
    for t in all_sets() { for link in ["www.ynet.co.il ", "dan@mail.com ", "~/Library "] {
        assert_eq!(type_on(t, EN, &[(link, EN), ("זה כתוב על הדלת שלנו ", HE)]).1, format!("{link}זה כתוב על הדלת שלנו "), "{t}");
    } }
}

/// no space after the period: ordinary chat, not a domain
#[test]
fn a_missing_space_after_a_period_does_not_stop_a_fix() {
    for t in all_sets() { for text in ["הגענו הביתה.הכל בסדר ", "תודה.נדבר מחר "] { assert_eq!(type_on(t, EN, &[(text, HE)]).1, text, "{t}"); } }
    for from in [EN, HE] { for text in ["мы дома.всё хорошо ", "спасибо.до завтра "] { fixed_from(text, RU, from); } }
}

#[test]
fn dotted_initials_are_no_reason_to_switch() {
    for text in ["J.R.R. Tolkien ", "U.S.A. N.Y. ", "the U.S. N.Y. ", "J.K. Rowling ", "E.U. U.N. U.K. "] {
        for t in all_sets() { assert_eq!(type_on(t, EN, &[(text, EN)]), (0, text.to_string()), "{t}"); }
    }
    for text in ["А.С. Пушкин ", "и т.д. и т.п. ", "Дж. Р. Р. Толкин "] { left_alone(text, RU); }
    left_alone("נ.ב. שכחתי לומר ", HE);
    // meant in another language they go along with the words around them
    for text in ["А.С. Пушкин родился в Москве ", "это писал А.С. Пушкин "] { fixed_from(text, RU, HE); fixed_from(text, RU, EN); }
    for from in [HE, RU] { fixed_from("the U.S.A. is a big country ", EN, from); }
}

/// with two layouts of one language the user means the one he uses, not the first in the list
#[test]
fn the_right_one_of_two_layouts_of_the_same_language() {
    let text = "привет, как дела. всё хорошо. ";
    for set in ["us,ru-mac,ru-pc", "us,ru-pc,ru-mac"] { for meant in [1, 2] {
        // nothing known yet: the punctuation tells them apart
        let mut s = real_sim(set, 0);
        s.type_real(text, meant);
        assert_eq!((s.text().as_str(), s.active), (text, meant), "{set}");
        // the first words are the same in both: the one used before wins
        let mut s = real_sim(set, meant);
        s.type_real("да ", meant);
        s.active = 0;
        s.type_real("спасибо большое ", meant);
        assert_eq!((s.text().as_str(), s.active), ("да спасибо большое ", meant), "{set}");
    } }
    // no difference and no history: the first
    let mut s = real_sim("us,ru-mac,ru-pc", 0);
    s.type_real("спасибо ", 2);
    assert_eq!((s.text().as_str(), s.active), ("спасибо ", 1));
}

/// Backspace past what we have seen: the word before the cursor began with characters we do not know
#[test]
fn the_rest_of_an_unknown_word_is_left_alone() {
    for t in all_sets() {
        let mut s = real_sim(t, EN);
        s.type_real("בהתאם ", HE);                    // "cv,to "
        let undo = s.fixes > 0;
        if undo { s.undo(); }
        assert_eq!(s.text(), "cv,to ", "{t}");
        s.type_real("\u{8}hmtu ", EN);
        assert_eq!(s.text(), "cv,tohmtu ", "{t}");
        s.type_real("שלום לכולם ", HE);                // the next word counts again
        assert_eq!(s.text(), "cv,tohmtu שלום לכולם ", "{t}");
    }
}

#[test]
fn a_held_key_does_not_stall_the_next_space() {
    for t in all_sets() {
        let mut s = real_sim(t, EN);
        for _ in 0..20_000 { s.press(0, false); }
        let start = std::time::Instant::now();
        s.press(KC_SPACE, false);
        assert!(start.elapsed().as_millis() < 100, "{t}: {:?}", start.elapsed());
        assert_eq!(s.fixes, 0);
    }
}

/// ю is the period key, so a Russian name can read as "name.it" on the U.S. layout
#[test]
fn russian_names_do_not_become_domains() {
    for t in ["Андрюше ", "спасибо Андрюше ", "привет Катюше от всех ", "Илюше ", "Ванюше ", "Танюше ", "Настюше ", "это был Костюин "] { left_alone(t, RU); }
    left_alone("חוץמם ", HE);
}

/// Backspace with nothing tracked (a field cleared after Cmd+A, a click, a fix) must not cost the next word its fix
#[test]
fn clearing_the_field_does_not_stop_the_next_fix() {
    for t in all_sets() {
        // cleared by Cmd+A, Backspace: the engine sees a shortcut and one Backspace
        let mut s = real_sim(t, EN);
        s.type_real("hi there ", EN);
        s.eng.on_key(KeyEvent { keycode: 0, cmd: true, ..Default::default() }, EN, s.now + 50, false, &mut || true);
        s.eng.on_key(KeyEvent { keycode: KC_DELETE, ..Default::default() }, EN, s.now + 100, false, &mut || true);
        s.screen.clear();
        s.type_real("akuo kfuko ", EN);
        assert_eq!(s.text(), "שלום לכולם ", "{t}");
        // everything typed so far, a fix included, deleted one by one
        s.now += 5000;
        while !s.screen.is_empty() { s.press(KC_DELETE, false); }
        s.type_real("hello friend ", EN);
        assert_eq!(s.text(), "hello friend ", "{t}");
    }
}

/// correcting a typo right after a fix: the text and the layout stay as they were fixed
#[test]
fn backspace_after_a_fix_only_deletes() {
    for t in all_sets() {
        for n in 1..=4 {
            let mut s = real_sim(t, EN);
            s.type_real("שבה אני ", HE);
            assert_eq!((s.text().as_str(), s.active), ("שבה אני ", HE), "{t}");
            let fixes = s.fixes;
            for _ in 0..n { s.press(KC_DELETE, false); }
            s.type_real(&"שבה אני ".chars().skip(8 - n).collect::<String>(), HE);
            s.type_real("כותב הוא פשוט ", HE);
            assert_eq!((s.undos, s.fixes, s.active, s.text().as_str()), (0, fixes, HE, "שבה אני כותב הוא פשוט "), "{t}, {n} deleted");
        }
        // an undo is for the fix just made, not for one with typing after it
        let mut s = real_sim(t, EN);
        s.type_real("שלום לכולם ", HE);
        s.type_real("מה ", HE);
        s.undo();
        assert_eq!((s.undos, s.text().as_str()), (0, "שלום לכולם מה "), "{t}");
    }
}

/// words that were undone are left alone, but do not keep a whole sentence around them from being fixed
#[test]
fn an_undone_word_does_not_block_a_sentence() {
    for t in all_sets() {
        let mut s = real_sim(t, EN);
        s.type_real("hello how are ", EN);
        s.type_real("מה שלום ", HE);
        s.undo();
        assert_eq!((s.undos, s.active), (1, EN), "{t}");
        s.press(36, false); // Return
        s.screen.clear();
        s.type_real("מה שלום ", HE);
        assert_eq!(s.text(), "nv akuo ", "{t}: undone, so left alone");
        s.type_real("כולם היום בבית ", HE);
        assert_eq!((s.active, s.text().as_str()), (HE, "מה שלום כולם היום בבית "), "{t}");
    }
}
