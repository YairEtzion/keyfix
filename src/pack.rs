//! Language packs: alphabet + char-trigram model + ranked word list.
use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};

/// share of real typing that is NOT in the word list (names, slang, typos); it is scored by the char model instead
const P_OOV: f32 = 0.03;
/// a listed word carrying a productive affix we know about (Hebrew ו/ש/ה/ב/ל/מ/כ, English 's)
const P_AFFIX: f32 = 0.02;
/// chars that do not belong in prose (handles, links, code). A reading with one of them is never a reason to switch to its
/// layout, but it can be one to leave it: on another layout the same key may be a letter or a comma
const NOT_PROSE: &str = "@\\_#%&=+~|<>{}^*$\u{20AA}\u{2116}";
const SYMBOL_COST: f32 = -4.0;
/// a link, whatever its letters look like
const LINK: f32 = -12.0;
/// what the names of sites and files end with. Left out: endings that Russian words have when read on the U.S. layout (kz, cz, cn,
/// rb, kt: "июля" is "b.kz")
const ENDINGS: &str = " com org net edu gov mil int info biz io ai app dev co me tv xyz online site shop il uk us ru ua de fr es it eu ca au \
    jp in br nl pl ch se no at be gr tr by su txt md pdf doc docx xls xlsx csv json xml yaml yml toml html htm css js ts jsx tsx py rs go \
    java swift sh zip png jpg jpeg gif svg mp3 mp4 exe dmg log cfg ini sql php cpp ";
/// ln(frequency) by ln(rank), averaged over the languages we ship: packs store rank order only
const ZIPF: [(f32, f32); 6] = [(0.0, -3.3), (3.1, -5.4), (6.7, -8.9), (9.1, -11.6), (10.3, -13.3), (11.6, -15.6)];

fn ln_freq(rank: usize) -> f32 {
    let x = (rank as f32 + 1.0).ln();
    for w in ZIPF.windows(2) {
        if x <= w[1].0 { let t = (x - w[0].0) / (w[1].0 - w[0].0); return w[0].1 + t * (w[1].1 - w[0].1); }
    }
    ZIPF[5].1
}

/// ln P(this mark appears here), for marks in front of a word, inside it, and after it
fn mark_cost(c: char, pos: Pos) -> f32 {
    let c = match c { '\u{2019}' | '\u{05F3}' | '\u{02BC}' => '\'', '\u{05F4}' | '\u{201C}' | '\u{201D}' | '\u{201E}' => '"', c => c };
    match (pos, c) {
        (_, c) if NOT_PROSE.contains(c) => SYMBOL_COST,
        (Pos::Before, '"' | '(') => -3.0,
        (Pos::Before, '-' | '\'') => -5.0,
        (Pos::Before, _) => -8.0,
        (Pos::Inside, '-') => -4.0,
        (Pos::Inside, '\'' | '"') => -5.0,
        (Pos::Inside, '.' | '/') => -6.0,
        (Pos::Inside, _) => -7.0,
        (Pos::After, '.' | ',') => -2.0,
        (Pos::After, '!' | '?' | '"' | ')' | ':') => -3.0,
        (Pos::After, _) => -6.0,
    }
}
/// punctuation that ordinary sentences are full of
pub fn is_mark(c: char) -> bool { ".,:;!?\"'()\u{05F4}".contains(c) }

/// "www.ynet.co.il", "readme.md": names with periods between them, the last one a known ending
fn is_site(s: &str) -> bool {
    let name = |x: &str| !x.is_empty() && x.chars().all(|c| c.is_alphanumeric() || c == '-' || c == '_');
    s.contains('.') && s.split('.').all(name) && s.rsplit('.').next().is_some_and(|e| ENDINGS.contains(&format!(" {e} ")))
}
/// a web or e-mail address that cannot be anything else
fn is_address(s: &str) -> bool {
    if s.starts_with("http://") || s.starts_with("https://") { return true; }
    if let Some((user, host)) = s.split_once('@') { return user.chars().any(char::is_alphanumeric) && is_site(host); }
    s.strip_prefix("www.").is_some_and(|x| x.starts_with(char::is_alphanumeric))
}
/// "/usr/bin", "~/Library", "./run" (not "/word": / is the Q key in Hebrew)
fn is_path(s: &str) -> bool {
    let name = |x: &str| x.starts_with(char::is_alphanumeric);
    ["~/", "./", "../"].iter().any(|p| s.strip_prefix(p).is_some_and(name)) || s.strip_prefix('/').is_some_and(|x| name(x) && x.contains('/'))
}
/// "U.S.A.", "J.R.R", "т.д."
fn is_dotted(s: &str) -> bool {
    let s = s.strip_suffix('.').unwrap_or(s);
    s.contains('.') && s.split('.').all(|x| { let mut c = x.chars(); c.next().is_some_and(char::is_alphabetic) && c.next().is_none() })
}

#[derive(Clone, Copy)]
enum Pos { Before, Inside, After }

#[derive(Clone, Copy, Debug)]
pub struct TokenScore {
    pub ll: f32,
    /// every word in it is a dictionary word
    pub is_word: bool,
    /// it has characters that do not belong in prose
    pub symbols: bool,
    /// a link, path or initials: looks like no language, and is no reason to leave the layout it was typed in
    pub stays: bool,
    /// a link, an address or a path (`stays` is true too)
    pub link: bool,
}

#[derive(Default)]
pub struct Fnv(u64);
impl Hasher for Fnv {
    fn finish(&self) -> u64 { self.0 }
    fn write(&mut self, b: &[u8]) {
        let mut h = if self.0 == 0 { 0xcbf29ce484222325 } else { self.0 };
        for &x in b { h ^= x as u64; h = h.wrapping_mul(0x100000001b3); }
        self.0 = h;
    }
}
type WordMap = HashMap<Vec<u8>, u32, BuildHasherDefault<Fnv>>;

pub struct Pack {
    pub lang: String,
    pub alpha: Vec<char>,
    sym: HashMap<char, u8>,
    s: usize,
    lp: Vec<f32>,
    /// word -> frequency rank
    words: WordMap,
    /// letters of this alphabet come in upper and lower case
    pub cased: bool,
    prefixes: Vec<u8>,
    ranked: String,
}

fn rd<'a>(b: &'a [u8], p: &mut usize, n: usize) -> Result<&'a [u8], String> {
    if *p + n > b.len() { return Err("pack truncated".into()); }
    let r = &b[*p..*p + n]; *p += n; Ok(r)
}
fn rd_u32(b: &[u8], p: &mut usize) -> Result<u32, String> { Ok(u32::from_le_bytes(rd(b, p, 4)?.try_into().unwrap())) }

impl Pack {
    pub fn parse(b: &[u8]) -> Result<Pack, String> {
        let mut p = 0;
        if rd(b, &mut p, 4)? != b"KFP1" { return Err("bad magic".into()); }
        let ll = u16::from_le_bytes(rd(b, &mut p, 2)?.try_into().unwrap()) as usize;
        let lang = String::from_utf8(rd(b, &mut p, ll)?.to_vec()).map_err(|e| e.to_string())?;
        let al = rd_u32(b, &mut p)? as usize;
        let alpha: Vec<char> = std::str::from_utf8(rd(b, &mut p, al)?).map_err(|e| e.to_string())?.chars().collect();
        let a = rd_u32(b, &mut p)? as usize;
        if a != alpha.len() { return Err("alphabet size mismatch".into()); }
        let s = a + 2;
        let raw = rd(b, &mut p, s * s * s * 4)?;
        let lp: Vec<f32> = raw.chunks_exact(4).map(|c| f32::from_le_bytes(c.try_into().unwrap())).collect();
        let wl = rd_u32(b, &mut p)? as usize;
        let ranked = String::from_utf8(rd(b, &mut p, wl)?.to_vec()).map_err(|e| e.to_string())?;
        let sym: HashMap<char, u8> = alpha.iter().enumerate().map(|(i, c)| (*c, (i + 1) as u8)).collect();
        let mut words = WordMap::default();
        for (rank, w) in ranked.lines().enumerate() {
            let v: Option<Vec<u8>> = w.chars().map(|c| sym.get(&c).copied()).collect();
            if let Some(v) = v { words.entry(v).or_insert(rank as u32); }
        }
        let cased = alpha.iter().any(|c| c.to_uppercase().next() != Some(*c));
        let prefixes = if lang == "he" { "ושהבלמכ".chars().filter_map(|c| sym.get(&c).copied()).collect() } else { vec![] };
        Ok(Pack { lang, alpha, sym, s, lp, words, cased, prefixes, ranked })
    }

    /// words in frequency order (used by tests / tools)
    pub fn ranked_words(&self) -> impl Iterator<Item = &str> { self.ranked.lines() }
    pub fn contains_char(&self, c: char) -> bool { self.sym.contains_key(&c) }
    pub fn is_word(&self, w: &str) -> bool {
        let v: Option<Vec<u8>> = w.chars().map(|c| self.sym.get(&c).copied()).collect();
        v.map_or(false, |v| self.words.contains_key(&v))
    }

    fn char_ll(&self, syms: &[u8]) -> f32 {
        let (mut c1, mut c2, mut ll) = (0usize, 0usize, 0.0f32);
        for &x in syms { ll += self.lp[(c1 * self.s + c2) * self.s + x as usize]; c1 = c2; c2 = x as usize; }
        ll + self.lp[(c1 * self.s + c2) * self.s + self.alpha.len() + 1]
    }

    /// ln P(word): listed frequency, or a listed word plus a common affix, or the char model
    fn word_ll(&self, syms: &[u8]) -> (f32, bool) {
        let mut known = false;
        let mut p = P_OOV * self.char_ll(syms).exp();
        let rank = self.words.get(syms).copied();
        if let Some(r) = rank { known = true; p += (1.0 - P_OOV) * ln_freq(r as usize).exp(); }
        let mut stem = |w: &[u8], f: f32| if w.len() >= 2 { if let Some(&r) = self.words.get(w) { known = true; p += f * ln_freq(r as usize).exp(); } };
        if !self.prefixes.is_empty() {
            if syms.len() > 2 && self.prefixes.contains(&syms[0]) {
                stem(&syms[1..], P_AFFIX);
                if syms.len() > 3 && self.prefixes.contains(&syms[1]) { stem(&syms[2..], P_AFFIX * 0.1); }
            }
        } else if self.lang == "en" && syms.len() > 3 {
            if let (Some(&a), Some(&t)) = (self.sym.get(&'\''), self.sym.get(&'s')) {
                if syms[syms.len() - 2] == a && syms[syms.len() - 1] == t { stem(&syms[..syms.len() - 2], P_AFFIX); }
            }
        }
        (p.max(1e-37).ln(), known)
    }

    /// Score how plausible `reading` (already lower-cased) is as something written in this language.
    /// None  => not prose / no letters here: the detector must ignore this token.
    /// Some(x) => ln P(token) (higher = more plausible) and what kind of token it is.
    pub fn score_token(&self, reading: &[char]) -> Option<TokenScore> {
        let text: String = reading.iter().collect();
        let text = text.trim_start_matches(['(', '[', '"', '\'']).trim_end_matches(|c| is_mark(c) || c == ']');
        if is_address(text) { return Some(TokenScore { ll: LINK, is_word: true, symbols: false, stays: true, link: true }); }
        // a bare "name.it" is no reason to switch to its layout either: that is also what the Russian "Андрюше" reads as
        let site = is_site(text.split('/').next().unwrap()) || is_site(text.rsplit('/').next().unwrap());
        let link = site || is_path(text);
        let stays = link || is_dotted(text);
        if site && reading.iter().any(|c| c.is_ascii_digit()) { return Some(TokenScore { ll: -40.0, is_word: false, symbols: false, stays, link }); }
        if reading.iter().any(|c| c.is_ascii_digit()) { return None; }
        let symbols = reading.iter().any(|c| NOT_PROSE.contains(*c));
        // "sooooo", "......" say no more than "so", "."
        let mut r: Vec<char> = Vec::with_capacity(reading.len());
        for same in reading.chunk_by(|a, b| a == b) { r.extend(&same[..if same.len() < 3 { same.len() } else { 1 }]); }
        let is_apos = |c: char| matches!(c, '\'' | '\u{2019}' | '\u{05F3}' | '\u{02BC}');
        let is_letter = |c: char| c.is_alphabetic() || self.sym.contains_key(&c) && !is_apos(c);
        let first = r.iter().position(|&c| is_letter(c))?;
        let last = r.iter().rposition(|&c| is_letter(c))?;
        let mut ll: f32 = r[..first].iter().map(|&c| mark_cost(c, Pos::Before)).sum::<f32>()
            + r[last + 1..].iter().map(|&c| mark_cost(c, Pos::After)).sum::<f32>();
        let mut all_words = true;
        let mut part: Vec<u8> = Vec::with_capacity(r.len());
        let mut flush = |part: &mut Vec<u8>, ll: &mut f32| if !part.is_empty() {
            let (w, known) = self.word_ll(part);
            *ll += w; all_words &= known; part.clear();
        };
        let (mut after_mark, mut foreign) = (false, false);
        for &c in &r[first..=last] {
            let c1 = if is_apos(c) { '\'' } else { c };
            if let Some(&s) = self.sym.get(&c1) { part.push(s); after_mark = false; continue; }
            if is_letter(c) { flush(&mut part, &mut ll); ll += -9.0; foreign = true; after_mark = false; continue; } // of some other alphabet
            // an acronym mark (צה"ל) or geresh (צ'ק) belongs to the word; other marks split it
            ll += if after_mark { -1.0 } else { mark_cost(c, Pos::Inside) }; // ".." is one mark
            after_mark = true;
            if c1 == '\'' || mark_cost(c, Pos::Inside) == mark_cost('"', Pos::Inside) && !self.cased { continue; }
            flush(&mut part, &mut ll);
        }
        flush(&mut part, &mut ll);
        Some(TokenScore { ll, is_word: all_words && !foreign, symbols, stays, link })
    }
}
