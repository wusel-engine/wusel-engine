//! Prints which games are installed and where.

fn main() {
    for g in wusel_match::GameId::ALL {
        match wusel_match::files::folder(g) {
            Some(p) => println!("{}: {}", g.title(), p.display()),
            None => println!("{}: not found", g.title()),
        }
    }
}
