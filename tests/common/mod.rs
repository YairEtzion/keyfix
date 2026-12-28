//! Real macOS key maps (keymaps.txt), shared by the tests and the real-text benchmark.
use keyfix::layout::{Layout, KC_SPACE};

/// `name` as in keymaps.txt, e.g. "Hebrew-PC"
pub fn real(name: &str) -> Layout {
    let lang = match name { "US" => "en", n if n.starts_with("Hebrew") => "he", _ => "ru" };
    let mut l = Layout::new(&format!("com.apple.keylayout.{name}"), name, lang);
    let mut lines = include_str!("keymaps.txt").lines().skip_while(|x| x.strip_prefix("== ") != Some(name)).skip(1);
    let mut map = [[None; 128]; 2];
    for (shift, m) in map.iter_mut().enumerate() {
        for item in lines.next().unwrap_or_else(|| panic!("no key map for {name}")).split(' ').skip(1) {
            let (k, text) = item.split_once('=').unwrap();
            let k: u16 = k.parse().unwrap();
            if text.chars().count() > 1 { l.set_multi(k, shift == 1, text); } else { m[k as usize] = text.chars().next(); }
        }
    }
    for k in 0..128 { l.set(k, map[0][k as usize], map[1][k as usize]); }
    l.set(KC_SPACE, Some(' '), Some(' '));
    l
}

/// short names used on the command line of the examples: us, il-mac, il-pc, ru-mac, ru-pc, ru-iso, ru-phonetic
#[allow(dead_code)]
pub fn by_code(code: &str) -> Layout {
    real(match code {
        "us" => "US", "il-mac" => "Hebrew", "il-pc" => "Hebrew-PC", "ru-mac" => "Russian", "ru-pc" => "RussianWin",
        "ru-iso" => "RussianWin-iso", "ru-phonetic" => "Russian-Phonetic", _ => panic!("unknown layout {code}"),
    })
}
