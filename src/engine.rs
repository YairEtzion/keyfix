//! The detector. Feed it key events; it returns what (if anything) to rewrite.
//!
//! It never sees characters from the OS: it keeps (keycode, shift) pairs and re-reads them through
//! every installed layout that has a language pack, scoring each reading as a word of that language.
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use crate::layout::{Layout, KC_DELETE, KC_SPACE};
use crate::pack::{is_mark, Pack, TokenScore};

type Key = (u16, bool);
/// evidence of a number that reads as one in a single layout only
const NUMBER: f32 = 3.0;
/// what a word with symbols in it (an address, code) can add at most, unless it is a dictionary word in the other layout
const CAP_SYMBOLS: f32 = 4.0;

#[derive(Clone, Copy, Debug, Default)]
pub struct KeyEvent {
    pub keycode: u16,
    pub shift: bool,
    pub cmd: bool,
    pub ctrl: bool,
    pub alt: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Fix {
    /// how many characters to delete before the cursor
    pub backspaces: usize,
    /// text to type after deleting
    pub text: String,
    /// layout index to switch to afterwards
    pub target: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    None,
    Fix(Fix),
    /// user pressed Backspace right after a fix: restore what they typed
    Undo(Fix),
}

#[derive(Clone, Debug)]
pub struct Config {
    /// max words (ending at the newest one) a single fix may rewrite
    pub window: usize,
    /// evidence needed (in nats) when the fix reaches back to where the user started typing: forgetting to switch
    /// before starting is the usual mistake
    pub cost_start: f32,
    /// evidence needed when earlier words on the line are kept as typed: the user was already writing in this layout
    pub cost_mid: f32,
    /// holding Shift on a letter means nothing in a script without capitals
    pub shift_cost: f32,
    /// a word that is in no dictionary of the target language (a name, slang) can add at most this much evidence:
    /// spelling patterns alone are not proof
    pub cap_unknown: f32,
    /// how many Backspaces remove a key that typed a letter plus a vowel point (Shift+A on the macOS Hebrew layout).
    /// 2 in Word, Chromium and TextEdit (checked 2026-12-28): the first removes only the point.
    /// None = not known: words containing one are left alone
    pub pointed_backspaces: Option<usize>,
    /// Backspace within this many ms of a fix undoes it
    pub undo_ms: u64,
    /// forget the current run after this much typing silence
    pub idle_ms: u64,
}
impl Default for Config {
    fn default() -> Self { Config { window: 5, cost_start: 6.0, cost_mid: 11.0, shift_cost: 6.0, cap_unknown: 7.0, pointed_backspaces: Some(2), undo_ms: 3000, idle_ms: 15000 } }
}

struct LastFix {
    at_ms: u64,
    orig_layout: usize,
    original_text: String,
    /// Backspaces that remove the fixed text, without the space after it: the Backspace that asks for the undo removed that
    fixed_chars: usize,
    ignore_keys: Vec<String>,
}

pub struct Engine {
    layouts: Vec<Layout>,
    packs: HashMap<String, Arc<Pack>>,
    pub cfg: Config,
    run: Vec<Vec<Key>>,
    cur: Vec<Key>,
    /// `run` starts where the user started typing (nothing was dropped or fixed before it)
    from_start: bool,
    /// the current word contains something we cannot delete reliably, or began before what we have seen: leave it alone
    poisoned: bool,
    /// what our last fix (or its undo) left on screen before the words we track
    behind: String,
    last_active: Option<usize>,
    /// layouts used in this session, the latest first
    recent: Vec<usize>,
    last_fix: Option<LastFix>,
    last_key_ms: u64,
    ignore: HashSet<String>,
}

impl Engine {
    pub fn new(layouts: Vec<Layout>, packs: Vec<Arc<Pack>>) -> Engine {
        Engine {
            layouts,
            packs: packs.into_iter().map(|p| (p.lang.clone(), p)).collect(),
            cfg: Config::default(),
            run: vec![], cur: vec![], from_start: true, poisoned: false, behind: String::new(), last_active: None, recent: vec![], last_fix: None, last_key_ms: 0,
            ignore: HashSet::new(),
        }
    }
    pub fn layouts(&self) -> &[Layout] { &self.layouts }
    pub fn has_pack(&self, lang: &str) -> bool { self.packs.contains_key(lang) }
    pub fn add_ignore(&mut self, word: &str) { self.ignore.insert(word.to_lowercase()); }
    pub fn ignored(&self) -> impl Iterator<Item = &String> { self.ignore.iter() }

    /// diagnostics: per-layout score of a token typed as these keys (None = ignored as non-prose)
    pub fn explain(&self, keys: &[(u16, bool)]) -> Vec<(String, String, Option<TokenScore>)> {
        (0..self.layouts.len()).map(|i| {
            let r = self.read(i, keys);
            let sc = self.score(i, keys);
            (self.layouts[i].name.clone(), r, sc)
        }).collect()
    }

    /// debug aid: one line per word the next decision will look at, with every layout's reading and score
    pub fn trace(&self) -> Vec<String> {
        let mut words: Vec<&Vec<Key>> = self.run.iter().collect();
        if !self.cur.is_empty() { words.push(&self.cur); }
        let skip = words.len().saturating_sub(self.cfg.window);
        words[skip..].iter().map(|k| {
            self.explain(k).iter().map(|(name, r, sc)| match sc {
                Some(sc) => format!("{name}:{r:?} {:.1}{}{}", sc.ll, if sc.is_word { " word" } else { "" }, if sc.symbols { " symbols" } else { "" }),
                None => format!("{name}:{r:?} -"),
            }).collect::<Vec<_>>().join("  |  ")
        }).collect()
    }

    /// forget everything in flight (mouse click, focus change, ...)
    pub fn reset(&mut self) { self.restart(true); self.last_fix = None; }

    fn restart(&mut self, from_start: bool) { self.run.clear(); self.cur.clear(); self.from_start = from_start; self.poisoned = false; self.behind.clear(); }

    /// what these keys put on screen in `layout`
    fn on_screen(&self, layout: usize, keys: &[Key]) -> String {
        keys.iter().map(|&(k, s)| match self.layouts[layout].multi(k, s) {
            Some(t) => t.to_string(),
            None => self.layouts[layout].char_for(k, s).map_or(String::new(), |c| c.to_string()),
        }).collect()
    }
    /// how many Backspaces remove that again
    fn backspaces(&self, layout: usize, keys: &[Key]) -> usize {
        keys.iter().map(|&(k, s)| match self.layouts[layout].multi(k, s) {
            Some(_) => self.cfg.pointed_backspaces.unwrap_or(1),
            None => self.layouts[layout].char_for(k, s).is_some() as usize,
        }).sum()
    }

    /// Shift+letter in at least one of the layouts that have capitals
    fn is_capital(&self, (k, s): Key) -> bool {
        s && self.layouts.iter().any(|l| self.packs.get(&l.lang).map_or(false, |p| p.cased) && l.char_for(k, true).map_or(false, |c| c.is_uppercase()))
    }

    /// Shift+letter in a layout whose language has no capitals. It means nothing there, whether it types nothing, a Latin letter
    /// or the quote „ (macOS Hebrew, Shift+D). Shift for any other mark or symbol (a colon, {) counts, even where another
    /// installed layout has a capital on that key.
    fn drops_shift(&self, layout: usize, (k, s): Key) -> bool {
        let l = &self.layouts[layout];
        let c = l.char_for(k, s);
        self.packs.get(&l.lang).is_some_and(|p| !p.cased) && self.is_capital((k, s))
            && (c == l.char_for(k, false) || c.map_or(true, |c| c.is_alphabetic() || c == '\u{201E}'))
    }
    /// the character a user who types in `layout`'s language means by this key
    fn meant(&self, layout: usize, key: Key) -> Option<char> { self.layouts[layout].char_for(key.0, key.1 && !self.drops_shift(layout, key)) }

    /// what a fix types for these keys, and how many Backspaces remove that again
    fn retype(&self, active: usize, target: usize, keys: &[Key]) -> (String, usize) {
        let (mut text, mut back) = (String::new(), 0);
        for &k in keys {
            if let Some(c) = self.meant(target, k) { text.push(c); back += 1; continue; }
            // more than one character, or a key that types nothing there: then what it typed here stays
            let l = if self.layouts[target].multi(k.0, k.1).is_some() { target } else { active };
            text += &self.on_screen(l, &[k]);
            back += self.backspaces(l, &[k]);
        }
        (text, back)
    }

    /// ln P(the user meant these keys as text in `layout`)
    fn score(&self, layout: usize, keys: &[Key]) -> Option<TokenScore> {
        let pack = self.packs.get(&self.layouts[layout].lang)?;
        let caps = keys.iter().filter(|&&k| if pack.cased { k.1 && self.meant(layout, k).is_some_and(char::is_uppercase) } else { self.drops_shift(layout, k) }).count();
        let reading: Vec<char> = keys.iter().flat_map(|&k| self.meant(layout, k).unwrap_or('\u{FFFD}').to_lowercase()).collect();
        let mut t = pack.score_token(&reading)?;
        if caps > 0 { t.ll -= if pack.cased { 1.5 } else { self.cfg.shift_cost + caps as f32 }; }
        Some(t)
    }

    /// digits with ordinary punctuation, or punctuation alone
    fn is_number(&self, layout: usize, keys: &[Key]) -> bool {
        keys.iter().all(|&(k, s)| self.layouts[layout].char_for(k, s).map_or(false, |c| c.is_ascii_digit() || is_mark(c) || "-/".contains(c)))
    }

    /// lone letters with something between them ("R&D", "B&B"): on another layout they too can all be words
    fn is_initials(&self, layout: usize, keys: &[Key]) -> bool {
        let letter: Vec<bool> = keys.iter().map(|&(k, s)| self.layouts[layout].char_for(k, s).map_or(false, char::is_alphabetic)).collect();
        letter.iter().filter(|l| **l).count() > 1 && !letter.windows(2).any(|w| w[0] && w[1])
    }

    fn read(&self, layout: usize, keys: &[Key]) -> String {
        keys.iter().map(|&(k, s)| self.layouts[layout].char_for(k, s).unwrap_or('\u{FFFD}')).collect()
    }
    fn read_lower(&self, layout: usize, keys: &[Key]) -> Vec<char> {
        self.read(layout, keys).chars().flat_map(|c| c.to_lowercase()).collect()
    }

    /// `allow_fix` is asked only when a fix is about to fire (cheap place for "is this app excluded?").
    pub fn on_key(&mut self, ev: KeyEvent, active: usize, now_ms: u64, suppressed: bool, allow_fix: &mut dyn FnMut() -> bool) -> Action {
        if suppressed {
            self.reset();
            self.last_active = Some(active);
            return Action::None;
        }
        if self.last_active != Some(active) {
            // a layout the user has just picked himself is probably the one he wants: ask for more evidence
            let first = self.last_active.replace(active).is_none();
            self.reset();
            self.from_start = first;
        } else if now_ms.saturating_sub(self.last_key_ms) > self.cfg.idle_ms {
            self.reset();
        }
        self.last_key_ms = now_ms;
        if self.recent.first() != Some(&active) { self.recent.retain(|&l| l != active); self.recent.insert(0, active); }

        if let Some(lf) = self.last_fix.take() {
            if ev.keycode == KC_DELETE && !(ev.cmd || ev.ctrl || ev.alt) && now_ms.saturating_sub(lf.at_ms) <= self.cfg.undo_ms {
                for s in &lf.ignore_keys { self.ignore.insert(s.clone()); }
                self.restart(false);
                self.behind = lf.original_text.clone();
                self.last_active = Some(lf.orig_layout);
                return Action::Undo(Fix { backspaces: lf.fixed_chars, text: lf.original_text, target: lf.orig_layout });
            }
        }
        if ev.cmd || ev.ctrl || ev.alt { self.restart(true); return Action::None; }
        if ev.keycode == KC_SPACE { return self.on_space(active, now_ms, allow_fix); }
        if ev.keycode == KC_DELETE {
            // keys that typed nothing disappear together with the character before them
            while let Some(&(k, s)) = self.cur.last() { if self.backspaces(active, &[(k, s)]) > 0 { break; } self.cur.pop(); }
            // half of a pointed letter is still on screen: no longer sure what is there
            if self.cur.last().map_or(false, |&k| self.backspaces(active, &[k]) > 1) { self.poisoned = true; }
            if self.cur.pop().is_none() {
                // the space after the previous word is gone: that word is being typed again
                match self.run.pop() {
                    Some(w) => self.cur = w,
                    None => {
                        // back in text we typed: if the cursor is now inside a word, what follows is only the rest of it
                        let mut behind = std::mem::take(&mut self.behind);
                        behind.pop();
                        self.restart(false);
                        self.poisoned = behind.ends_with(|c| c != ' ');
                        self.behind = behind;
                    }
                }
            }
            return Action::None;
        }
        let key = (ev.keycode, ev.shift);
        if self.layouts[active].multi(key.0, key.1).is_some() {
            if self.cfg.pointed_backspaces.is_none() { self.poisoned = true; } else { self.cur.push(key); }
            return Action::None;
        }
        match self.layouts[active].char_for(key.0, key.1) {
            Some(c) if !c.is_control() && c != ' ' => self.cur.push(key),
            // some layouts type nothing for Shift+letter or for the key left of 1; the user still meant something by it
            None if self.layouts.iter().any(|l| self.has_pack(&l.lang) && l.char_for(key.0, key.1).is_some()) => self.cur.push(key),
            _ => self.restart(true), // return, tab, arrows, escape, function keys ...
        }
        Action::None
    }

    fn on_space(&mut self, active: usize, now_ms: u64, allow_fix: &mut dyn FnMut() -> bool) -> Action {
        if self.poisoned { self.restart(false); return Action::None; }
        if self.cur.is_empty() { self.restart(false); return Action::None; }
        let tok = std::mem::take(&mut self.cur);
        self.run.push(tok);
        if self.run.len() > self.cfg.window { self.run.remove(0); self.from_start = false; }
        let Some((t, j)) = self.decide(active).or_else(|| self.lost_capital(active).then_some((active, 1))) else { return Action::None };

        let n = self.run.len();
        let toks = &self.run[n - j..];
        let ignore_keys: Vec<String> = toks.iter().map(|k| self.read_lower(active, k).into_iter().collect()).collect();
        if ignore_keys.iter().any(|s| self.ignore.contains(s)) { return Action::None; }
        let original_text = toks.iter().map(|k| self.on_screen(active, k)).collect::<Vec<_>>().join(" ") + " ";
        let (fixed, fixed_back): (Vec<String>, Vec<usize>) = toks.iter().map(|k| self.retype(active, t, k)).unzip();
        let text = fixed.join(" ") + " ";
        let fixed_chars = fixed_back.iter().sum::<usize>() + j - 1; // the spaces between them
        let backspaces = toks.iter().map(|k| self.backspaces(active, k) + 1).sum::<usize>(); // +1: the space
        if !allow_fix() { self.restart(false); return Action::None; }

        self.restart(false);
        self.behind = text.clone();
        self.last_active = Some(t);
        self.last_fix = Some(LastFix { at_ms: now_ms, orig_layout: active, original_text, fixed_chars, ignore_keys });
        Action::Fix(Fix { backspaces, text, target: t })
    }

    /// the word right after a fix is capitalised, which its language does not do: the user began it before he saw that the layout
    /// had changed, and Shift made its first letter vanish or come out in Latin.
    /// (Typed twice: the user saw that. More capitals: an acronym. A pointed letter: may well be meant.)
    fn lost_capital(&self, active: usize) -> bool {
        if self.run.len() != 1 || self.behind.is_empty() { return false; }
        let Some([first, second, rest @ ..]) = self.run.last().map(|k| k.as_slice()) else { return false };
        if first.0 == second.0 || !self.drops_shift(active, *first) || self.layouts[active].multi(first.0, first.1).is_some() { return false; }
        if second.1 || rest.iter().any(|k| self.drops_shift(active, *k)) { return false; }
        let keys = self.run.last().unwrap();
        let Some(here) = self.score(active, keys).filter(|s| s.is_word) else { return false };
        (0..self.layouts.len()).filter(|&u| self.layouts[u].lang != self.layouts[active].lang).filter_map(|u| self.score(u, keys)).all(|u| here.ll - u.ll >= 2.0)
    }

    /// returns (target layout, number of trailing words to rewrite)
    ///
    /// Each word's margin is ln P(keys | target language) - ln P(keys | active language). A fix of the last j words must
    /// beat the cost of supposing the user forgot to switch exactly there.
    fn decide(&self, active: usize) -> Option<(usize, usize)> {
        let lang_a = self.layouts[active].lang.as_str();
        if !self.has_pack(lang_a) { return None; }
        let n = self.run.len();
        let lang = |t: usize| self.layouts[t].lang.as_str();
        // of several layouts for one language the one used last is meant; if none was used, the words decide
        let used = |t: usize| self.recent.iter().find(|&&r| lang(r) == lang(t)).map_or(true, |&r| r == t);
        let targets: Vec<usize> = (0..self.layouts.len()).filter(|&t| lang(t) != lang_a && self.has_pack(lang(t)) && used(t)).collect();
        // the more languages there are, the easier one of them fits by chance
        let chance = (targets.iter().map(|&t| lang(t)).collect::<HashSet<_>>().len().max(1) as f32).ln();
        let mut cands: Vec<(usize, usize, f32)> = vec![];
        for &t in &targets {
            let (mut sum, mut best) = (0.0f32, (0usize, 0.0f32));
            for j in 1..=n {
                let keys = &self.run[n - j];
                let mut m = match (self.score(active, keys), self.score(t, keys)) {
                    (Some(_), Some(b)) if b.symbols => 0.0,
                    // an address or code, unless it is a word in the other layout: some evidence, never enough alone
                    (Some(a), Some(b)) if a.symbols && (!b.is_word || self.is_initials(t, keys)) => (b.ll - a.ll).min(CAP_SYMBOLS),
                    (Some(a), Some(b)) if b.is_word => b.ll - a.ll,
                    (Some(a), Some(b)) => (b.ll - a.ll).min(self.cfg.cap_unknown),
                    // "4." does not say which language it is in, but "4ю" says that it is not this one
                    _ if j > 1 => NUMBER * (self.is_number(t, keys) as i8 - self.is_number(active, keys) as i8) as f32,
                    _ => 0.0,
                };
                // links and initials are no reason to switch, and a fix never starts with a link: it is retyped only between wrong words
                let (stays, link) = self.score(active, keys).map_or((false, false), |a| (a.stays, a.link));
                if stays { m = m.min(0.0); }
                // "ha ha ha" is one piece of evidence, not three
                if m > 0.0 && self.run[n - j + 1..].contains(keys) { m = 0.0; }
                if j == 1 && m <= 0.0 { break; } // the newest word must itself support the switch
                sum += m;
                let gain = sum - chance - if j == n && self.from_start { self.cfg.cost_start } else { self.cfg.cost_mid };
                if gain > best.1 && !link { best = (j, gain); }
            }
            if best.0 > 0 { cands.push((t, best.0, best.1)); }
        }
        cands.sort_by(|a, b| b.2.partial_cmp(&a.2).unwrap());
        // a fix into the wrong language is worse than none: the words must fit it clearly better than every other one
        let ll = |t: usize, keys: &[Key]| self.score(t, keys).map(|s| s.ll);
        cands.into_iter().find(|&(t, j, _)| targets.iter().all(|&u| lang(u) == lang(t)
            || self.run[n - j..].iter().filter_map(|k| Some(ll(t, k)? - ll(u, k)?)).sum::<f32>() >= 2.0)).map(|c| (c.0, c.1))
    }
}
