//! A keyboard layout = (mac virtual keycode, shift?) -> char, plus its language.
pub const KC_SPACE: u16 = 49;
pub const KC_DELETE: u16 = 51;
pub const KC_Z: u16 = 6;

#[derive(Clone, Debug)]
pub struct Layout {
    pub id: String,
    pub name: String,
    /// primary language subtag, e.g. "en", "he", "fr"
    pub lang: String,
    normal: Vec<Option<char>>,
    shifted: Vec<Option<char>>,
    /// keys that type more than one character at once (e.g. a pointed Hebrew letter)
    multi: Vec<(u16, bool, String)>,
}

impl Layout {
    pub fn new(id: &str, name: &str, lang: &str) -> Layout {
        Layout { id: id.into(), name: name.into(), lang: lang.into(), normal: vec![None; 128], shifted: vec![None; 128], multi: vec![] }
    }
    pub fn set(&mut self, keycode: u16, normal: Option<char>, shifted: Option<char>) {
        if (keycode as usize) < 128 { self.normal[keycode as usize] = normal; self.shifted[keycode as usize] = shifted; }
    }
    pub fn set_multi(&mut self, keycode: u16, shift: bool, text: &str) { self.multi.push((keycode, shift, text.into())); }
    /// what a key types when that is more than one character
    pub fn multi(&self, keycode: u16, shift: bool) -> Option<&str> {
        self.multi.iter().find(|m| m.0 == keycode && m.1 == shift).map(|m| m.2.as_str())
    }
    pub fn char_for(&self, keycode: u16, shift: bool) -> Option<char> {
        let t = if shift { &self.shifted } else { &self.normal };
        t.get(keycode as usize).copied().flatten()
    }
}

/// US ANSI physical positions: (mac keycode, unshifted, shifted)
pub const US_KEYS: &[(u16, char, char)] = &[
    (0, 'a', 'A'), (1, 's', 'S'), (2, 'd', 'D'), (3, 'f', 'F'), (4, 'h', 'H'), (5, 'g', 'G'), (6, 'z', 'Z'), (7, 'x', 'X'),
    (8, 'c', 'C'), (9, 'v', 'V'), (11, 'b', 'B'), (12, 'q', 'Q'), (13, 'w', 'W'), (14, 'e', 'E'), (15, 'r', 'R'), (16, 'y', 'Y'),
    (17, 't', 'T'), (18, '1', '!'), (19, '2', '@'), (20, '3', '#'), (21, '4', '$'), (22, '6', '^'), (23, '5', '%'), (24, '=', '+'),
    (25, '9', '('), (26, '7', '&'), (27, '-', '_'), (28, '8', '*'), (29, '0', ')'), (30, ']', '}'), (31, 'o', 'O'), (32, 'u', 'U'),
    (33, '[', '{'), (34, 'i', 'I'), (35, 'p', 'P'), (37, 'l', 'L'), (38, 'j', 'J'), (39, '\'', '"'), (40, 'k', 'K'), (41, ';', ':'),
    (42, '\\', '|'), (43, ',', '<'), (44, '/', '?'), (45, 'n', 'N'), (46, 'm', 'M'), (47, '.', '>'), (50, '`', '~'),
];

/// Built-in layouts for tests and for platforms without layout enumeration.
pub fn us() -> Layout {
    let mut l = Layout::new("test.us", "U.S.", "en");
    for &(k, n, s) in US_KEYS { l.set(k, Some(n), Some(s)); }
    l.set(KC_SPACE, Some(' '), Some(' '));
    l
}

pub fn hebrew() -> Layout {
    // standard Israeli layout, expressed on US key positions
    let map: &[(char, char)] = &[
        ('q', '/'), ('w', '\''), ('e', 'ק'), ('r', 'ר'), ('t', 'א'), ('y', 'ט'), ('u', 'ו'), ('i', 'ן'), ('o', 'ם'), ('p', 'פ'),
        ('a', 'ש'), ('s', 'ד'), ('d', 'ג'), ('f', 'כ'), ('g', 'ע'), ('h', 'י'), ('j', 'ח'), ('k', 'ל'), ('l', 'ך'), (';', 'ף'),
        ('z', 'ז'), ('x', 'ס'), ('c', 'ב'), ('v', 'ה'), ('b', 'נ'), ('n', 'מ'), ('m', 'צ'), (',', 'ת'), ('.', 'ץ'),
        ('/', '.'), ('\'', ','), ('[', ']'), (']', '['), ('`', ';'),
    ];
    let mut l = Layout::new("test.hebrew", "Hebrew", "he");
    for &(k, n, s) in US_KEYS {
        let m = map.iter().find(|(u, _)| *u == n).map(|(_, h)| *h);
        let normal = m.or(Some(n));            // digits, - = \ keep their US meaning
        let shifted = if m.map_or(false, |c| c.is_alphabetic()) { m } else { Some(s) };
        l.set(k, normal, shifted);
    }
    l.set(KC_SPACE, Some(' '), Some(' '));
    l
}

pub fn azerty_letters() -> Layout {
    // letters-only approximation of French AZERTY (a<->q, z<->w, m on the ';' key)
    let mut l = Layout::new("test.fr", "French", "fr");
    for &(k, n, s) in US_KEYS {
        let swap = |c: char| match c { 'a' => 'q', 'q' => 'a', 'z' => 'w', 'w' => 'z', ';' => 'm', 'm' => ',', ',' => ';', c => c };
        let (n2, s2) = (swap(n), swap(n).to_ascii_uppercase());
        l.set(k, Some(n2), if n2.is_ascii_alphabetic() { Some(s2) } else { Some(s) });
    }
    l.set(KC_SPACE, Some(' '), Some(' '));
    l
}
