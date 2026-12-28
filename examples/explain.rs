// cargo run --release --example explain -- LAYOUTS TYPED_IN TEXT    (debug aid)
// e.g. us,il-mac,ru-pc ru "Большой дом": how every layout reads and scores the keys that type this text in Russian
use keyfix::{engine::Engine, pack::Pack};
use std::sync::Arc;
#[path = "../tests/common/mod.rs"] mod common;
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let l: Vec<_> = a[0].split(',').map(common::by_code).collect();
    let p: Vec<Arc<Pack>> = l.iter().map(|l| Arc::new(Pack::parse(&std::fs::read(format!("packs/{}.kfpack", l.lang)).unwrap()).unwrap())).collect();
    let intended = &l[a[0].split(',').position(|c| c.split('-').next() == Some(&a[1])).unwrap()];
    let e = Engine::new(l.clone(), p);
    for word in a[2].split(' ') {
        let keys: Vec<(u16, bool)> = word.chars().map(|c| (0..128u16).flat_map(|k| [(k, false), (k, true)]).find(|&(k, s)| intended.char_for(k, s) == Some(c)).unwrap()).collect();
        println!("{word}");
        for (name, r, sc) in e.explain(&keys) { println!("    {name:<16} {r:<20} {sc:?}"); }
    }
}
