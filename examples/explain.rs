// cargo run --release --example explain -- <active layout idx> <text typed as intended in layout idx>   (debug aid)
use keyfix::{engine::Engine, layout, pack::Pack};
use std::sync::Arc;
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (active, text) = (a[1].parse::<usize>().unwrap(), a[2].clone());
    let l = vec![layout::us(), layout::hebrew()];
    let p: Vec<Arc<Pack>> = ["en", "he"].iter().map(|n| Arc::new(Pack::parse(&std::fs::read(format!("packs/{n}.kfpack")).unwrap()).unwrap())).collect();
    let e = Engine::new(l.clone(), p);
    for word in text.split(' ') {
        // type `word` on the layout idx `1-active` meaning, but via the physical keys of the *intended* layout = other one
        let intended = &l[1 - active];
        let keys: Vec<(u16, bool)> = word.chars().map(|c| (0..128u16).flat_map(|k| [(k, false), (k, true)]).find(|&(k, s)| intended.char_for(k, s) == Some(c)).unwrap()).collect();
        println!("{word}: {:?}", e.explain(&keys));
    }
}
