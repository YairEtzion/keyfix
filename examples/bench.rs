// cargo run --release --example bench [LAYOUTS]   : engine latency per key / per word boundary (the decision point)
// LAYOUTS as in realtext, e.g. us,il-mac,ru-mac (default us,il-pc); types words of the second one with the first one on
use keyfix::{engine::{Engine, KeyEvent}, layout::KC_SPACE, pack::Pack};
use std::{sync::Arc, time::Instant};
#[path = "../tests/common/mod.rs"] mod common;
fn main() {
    let l: Vec<_> = std::env::args().nth(1).unwrap_or("us,il-pc".into()).split(',').map(common::by_code).collect();
    let p: Vec<Arc<Pack>> = l.iter().map(|l| Arc::new(Pack::parse(&std::fs::read(format!("packs/{}.kfpack", l.lang)).unwrap()).unwrap())).collect();
    let words: Vec<String> = p[1].ranked_words().take(5000).map(|s| s.to_string()).collect();
    let key_for = |c: char| (0..128u16).flat_map(|k| [(k, false), (k, true)]).find(|&(k, s)| l[1].char_for(k, s) == Some(c));
    let mut e = Engine::new(l.clone(), p);
    let (mut key_ns, mut space_ns): (Vec<u128>, Vec<u128>) = (vec![], vec![]);
    let mut now = 0u64;
    for round in 0..40 {
        for w in words.iter().filter(|w| w.chars().all(|c| key_for(c).is_some())) {
            for c in w.chars().chain(std::iter::once(' ')) {
                let (kc, sh) = if c == ' ' { (KC_SPACE, false) } else { key_for(c).unwrap() };
                now += 130;
                // always report English layout active so the engine keeps evaluating wrong-layout Hebrew
                let t = Instant::now();
                let a = e.on_key(KeyEvent { keycode: kc, shift: sh, ..Default::default() }, 0, now, false, &mut || true);
                let dt = t.elapsed().as_nanos();
                if round > 0 { if c == ' ' { space_ns.push(dt) } else { key_ns.push(dt) } }
                let _ = a;
            }
        }
    }
    let pct = |v: &mut Vec<u128>, q: f64| { v.sort(); v[((v.len() - 1) as f64 * q) as usize] };
    println!("per ordinary keystroke : p50 {} ns, p99 {} ns   (n={})", pct(&mut key_ns, 0.5), pct(&mut key_ns, 0.99), key_ns.len());
    println!("per word boundary (decision, incl. building the fix): p50 {} ns, p99 {} ns, max {} ns   (n={})",
        pct(&mut space_ns, 0.5), pct(&mut space_ns, 0.99), space_ns.last().unwrap(), space_ns.len());
}
