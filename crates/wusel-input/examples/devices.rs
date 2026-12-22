//! What this machine has: `cargo run --example devices`. With `watch`, ten
//! seconds of everything the devices do; with `mice`, each mouse for itself.
//! It only listens, and lets go of everything when it ends.

use std::time::{Duration, Instant};
use wusel_input::{
    device::EventKind,
    devices::{Devices, Options},
};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let has = |a: &str| args.iter().any(|x| x == a);
    let mut d = Devices::open(Options { pads: true, several_mice: has("mice") });
    println!("a pointer for every mouse: {:?}, now {}", d.several_mice_support(), d.several_mice());
    let start = Instant::now();
    let long = Duration::from_millis(if has("watch") { 10_000 } else { 700 });
    let mut events = 0;
    while start.elapsed() < long {
        for e in d.poll() {
            events += 1;
            if has("watch") && !matches!(e.kind, EventKind::Connected) {
                println!("{:>6.2} {:?} {:?}", start.elapsed().as_secs_f32(), e.device, e.kind);
            }
        }
        std::thread::sleep(Duration::from_millis(8));
    }
    for i in d.list() {
        println!("{:?} {:?} {:04x}:{:04x} {} \"{}\" {:?}", i.id, i.kind, i.vendor, i.product, i.key, i.name, i.pad);
    }
    println!("{events} events");
}
