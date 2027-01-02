//! A recording is packed and written on a thread of its own. The whole state of a big match takes
//! seconds to pack, and nobody should have to wait for that: the match hands over a copy of
//! itself (which costs next to nothing) and goes on.

use super::matches::Whole;
use super::{KEYFRAME_TICKS, TICK_RATE, marks, tick_bytes};
use anyhow::{Context, Result};
use std::cell::Cell;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};
use std::thread::JoinHandle;
use wusel_match::{Match, Order};
use wusel_net::keys::Secret;
use wusel_net::show::Film;

/// What there is to write about a tick.
pub struct Tick {
    pub tick: u64,
    /// The commands of the tick ([`tick_bytes`]); empty: there were none.
    pub orders: Vec<u8>,
    /// Once a second, and with every state.
    pub checksum: Option<u64>,
    /// The match after the tick, where a keyframe is due.
    pub state: Option<Arc<Match>>,
    /// What the lists say of it ([`marks`]), when that has changed.
    pub marks: Option<Vec<u8>>,
}

/// What the other thread gets to do.
enum Work {
    Tick(Tick),
    /// See [`Pack::turn`].
    Turn(u32, Arc<Film>),
    /// See [`Pack::whole`].
    Whole(Box<Whole>),
    /// See [`Pack::keys`].
    Keys(Box<Secret>),
}

/// Whoever knows how the file looks. All of it happens on the recording's own thread, in the order
/// of the ticks.
pub trait Pack: Send + 'static {
    fn tick(&mut self, tick: Tick) -> Result<()>;
    /// What is written after this tick is taken back; from there on it is as in the film, up to
    /// whose end the match has come.
    fn turn(&mut self, _tick: u32, _film: &Film) -> Result<()> {
        anyhow::bail!("this recording only goes forth")
    }
    /// Everything there is of the match after the tick before, from a caller who decides when
    /// ([`Behind::by_hand`]).
    fn whole(&mut self, _whole: Whole) -> Result<()> {
        Ok(())
    }
    /// More is known of the keys of a secret match than before: its end, or that of a team.
    fn keys(&mut self, _secret: &Secret) -> Result<()> {
        Ok(())
    }
    /// Nothing comes any more. The recording's length in ticks.
    fn finish(&mut self) -> Result<u64>;
}

/// The end of the line the match holds.
pub struct Behind {
    work: Option<Sender<Work>>,
    /// Says that a state is packed.
    packed: Receiver<()>,
    packing: Cell<bool>,
    /// Ticks since the beginning.
    passed: u64,
    /// Every so many of them the match as it is then goes along.
    states: bool,
    marks: Vec<u8>,
    thread: Option<JoinHandle<Result<u64>>>,
}

impl Behind {
    /// Begins with the match as it is now; `begin` makes the file of it. What goes wrong there says
    /// the first [`Behind::tick`] that hears of it.
    pub fn new<P: Pack>(game: &Match, begin: impl FnOnce(&Match) -> Result<P> + Send + 'static) -> Result<Behind> {
        let first = Arc::new(game.clone());
        Ok(Behind { states: true, ..Self::by_hand(move || begin(&first))? })
    }

    /// The same, but no state is handed over unless with [`Behind::whole`]. `begin` has the first one.
    pub fn by_hand<P: Pack>(begin: impl FnOnce() -> Result<P> + Send + 'static) -> Result<Behind> {
        let (work, coming) = channel();
        let (done, packed) = channel();
        let write = move || {
            let mut pack = begin()?;
            let _ = done.send(());
            for work in coming {
                match work {
                    Work::Tick(tick) => {
                        let has_state = tick.state.is_some();
                        pack.tick(tick)?;
                        if has_state {
                            let _ = done.send(());
                        }
                    }
                    Work::Turn(tick, film) => pack.turn(tick, &film)?,
                    Work::Whole(whole) => {
                        pack.whole(*whole)?;
                        let _ = done.send(());
                    }
                    Work::Keys(secret) => pack.keys(&secret)?,
                }
            }
            pack.finish()
        };
        let thread = std::thread::Builder::new().name("recording".into()).spawn(write)?;
        Ok(Behind { work: Some(work), packed, packing: Cell::new(true), passed: 0, states: false, marks: vec![0], thread: Some(thread) })
    }

    /// One tick ran with `cmds`; `game` is the match after it.
    pub fn tick(&mut self, cmds: &[(u8, Order)], game: &Match) -> Result<()> {
        self.passed += 1;
        let state = self.states && self.passed % KEYFRAME_TICKS == 0;
        if state {
            self.packs();
        }
        let second = self.passed % u64::from(TICK_RATE) == 0;
        let marks = (second || !cmds.is_empty()).then(|| marks(game)).filter(|m| *m != self.marks);
        if let Some(m) = &marks {
            self.marks.clone_from(m);
        }
        let tick = Tick {
            tick: u64::from(game.tick()),
            orders: if cmds.is_empty() { Vec::new() } else { tick_bytes(cmds) },
            checksum: (state || second).then(|| game.quick_hash()),
            state: state.then(|| Arc::new(game.clone())),
            marks,
        };
        self.send(Work::Tick(tick))
    }

    /// The match has taken another way: see [`Pack::turn`].
    pub fn turn(&mut self, tick: u32, film: Arc<Film>) -> Result<()> {
        self.marks = vec![0];
        self.send(Work::Turn(tick, film))
    }

    /// See [`Pack::whole`].
    pub fn whole(&mut self, whole: Whole) -> Result<()> {
        self.packs();
        self.send(Work::Whole(Box::new(whole)))
    }

    /// See [`Pack::keys`].
    pub fn keys(&mut self, secret: &Secret) -> Result<()> {
        self.send(Work::Keys(Box::new(secret.clone())))
    }

    /// Another state is to be packed. One at a time, or a fast-forwarded match would pile them up. (It is
    /// an error if the thread has ended: [`Self::send`] says so.)
    fn packs(&mut self) {
        self.settle();
        self.packing.set(true);
    }

    /// Whether the last state is still being packed.
    pub fn is_busy(&self) -> bool {
        if self.packing.get() && self.packed.try_recv() != Err(TryRecvError::Empty) {
            self.packing.set(false);
        }
        self.packing.get()
    }

    /// Waits until the last state is written, and everything before it.
    pub fn settle(&mut self) {
        if self.packing.replace(false) {
            let _ = self.packed.recv();
        }
    }

    fn send(&mut self, work: Work) -> Result<()> {
        let sent = self.work.as_ref().context("closed")?.send(work);
        if sent.is_ok() {
            return Ok(());
        }
        self.finish()?;
        anyhow::bail!("the recording ended early")
    }

    /// Waits until everything is written.
    pub fn finish(&mut self) -> Result<u64> {
        self.work = None;
        let thread = self.thread.take().context("closed")?;
        thread.join().unwrap_or_else(|_| Err(anyhow::anyhow!("the recording broke off")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;
    use std::sync::Mutex;
    use wusel_match::setup::{MapData, Setup};
    use wusel_match::{GameId, Rulebook, files};

    /// Notes what it gets.
    struct Notes(Arc<Mutex<Vec<(u64, bool, bool)>>>);

    impl Pack for Notes {
        fn tick(&mut self, t: Tick) -> Result<()> {
            anyhow::ensure!(t.tick < 5000, "the disk is full");
            if let Some(m) = &t.state {
                // it is the match as it was then, however far the others are by now
                assert_eq!(u64::from(m.tick()), t.tick);
                assert_eq!(Some(m.quick_hash()), t.checksum);
                std::thread::sleep(std::time::Duration::from_millis(30));
            }
            self.0.lock().unwrap().push((t.tick, t.checksum.is_some(), t.state.is_some()));
            Ok(())
        }

        fn finish(&mut self) -> Result<u64> {
            Ok(self.0.lock().unwrap().len() as u64)
        }
    }

    /// (Settlers I makes its land without any files.)
    fn small() -> Match {
        let land = MapData::open(GameId::S1, Path::new("8667715887436237-4.s1world")).unwrap();
        let setup = Setup::for_map(&land, "Small", "Host", files::installed()).unwrap();
        setup.begin(&land, None, &Rulebook::default(), 1).unwrap()
    }

    #[test]
    fn everything_arrives_in_order() {
        let (mut game, notes) = (small(), Arc::new(Mutex::new(Vec::new())));
        let own = notes.clone();
        let mut b = Behind::new(&game, move |_| Ok(Notes(own))).unwrap();
        let from = u64::from(game.tick());
        let n = 2 * KEYFRAME_TICKS + 5;
        for _ in 0..n {
            game.step(&[]);
            b.tick(&[], &game).unwrap();
        }
        assert_eq!(b.finish().unwrap(), n);
        for (i, &(tick, checksum, state)) in notes.lock().unwrap().iter().enumerate() {
            let passed = i as u64 + 1;
            assert_eq!(tick, from + passed);
            assert_eq!((checksum, state), (passed % u64::from(TICK_RATE) == 0, passed % KEYFRAME_TICKS == 0), "{passed}");
        }
        assert!(b.finish().is_err(), "closed is closed");
    }

    /// Whoever asks first never waits.
    #[test]
    fn it_says_whether_it_is_busy() {
        let (open, gate) = channel();
        let begin = move || {
            gate.recv()?;
            Ok(Notes(Default::default()))
        };
        let mut b = Behind::by_hand(begin).unwrap();
        assert!(b.is_busy() && b.is_busy());
        open.send(()).unwrap();
        b.settle();
        assert!(!b.is_busy());
        b.finish().unwrap();
    }

    /// What goes wrong on the other thread is heard of.
    #[test]
    fn mistakes_are_told() {
        let game = small();
        let mut b = Behind::new(&game, |_| -> Result<Notes> { anyhow::bail!("no such folder") }).unwrap();
        let told = (0..1000).find_map(|_| {
            std::thread::sleep(std::time::Duration::from_millis(1));
            b.tick(&[], &game).err()
        });
        assert_eq!(told.unwrap().to_string(), "no such folder");
    }
}
