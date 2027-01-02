//! The queue: games wait in it and threads make them into ports, as many at a time as the options say.
use crate::pipeline::{self, Discovery, Fail, Job, Made, Step, Workshop};
use crate::roms::{self, Source};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use crate::machine::Machine;
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::Instant;

/// NativeMD.log beside the program: what was asked for and what became of it, of this run only.
pub fn log(line: &str) {
    if cfg!(test) { return }
    static FILE: std::sync::OnceLock<Option<Mutex<std::fs::File>>> = std::sync::OnceLock::new();
    let file = FILE.get_or_init(|| std::fs::File::create(crate::saved::home().join("NativeMD.log")).ok().map(Mutex::new));
    if let Some(f) = file { let _ = std::io::Write::write_all(&mut *f.lock().unwrap(), format!("{} {line}\r\n", crate::machine::time()).as_bytes()); }
}

#[derive(Clone)]
pub enum State {
    Waiting,
    Working { step: Step, line: String, done: f32, since: Instant },
    Made { made: Made, secs: u64 },
    /// Its folder was there already: left as it is.
    Exists(PathBuf),
    Failed(String),
    Stopped,
}
impl State {
    pub fn over(&self) -> bool { !matches!(self, State::Waiting | State::Working { .. }) }
}
#[derive(Clone)]
pub struct Item { pub id: u64, pub source: Source, pub name: String, pub about: String, pub state: State }

#[derive(Clone, PartialEq)]
pub struct Options { pub ports: PathBuf, pub game_exe: bool, pub discovery: Discovery, pub subfolders: bool, pub play_seconds: u32, pub at_once: usize }

pub struct List {
    pub items: Vec<Item>,
    pub options: Options,
    /// Stopped by the user: nothing new is begun until they go on.
    pub paused: bool,
    /// What to tell in passing: a message, and whether it is bad news.
    pub said: Vec<(String, bool)>,
    /// Folders and ZIPs being looked through.
    pub looking: usize,
    /// What stops each game being made, by its item's number.
    running: Vec<(u64, Arc<AtomicBool>)>,
    next: u64,
    quit: bool,
}
impl List {
    fn stop_all(&self) { for (_, stop) in &self.running { stop.store(true, Ordering::Relaxed); } }
    /// Takes the next game to make. One whose folder a game being made will have waits for that: it is then there already.
    fn begin(&mut self) -> Option<(Item, Arc<AtomicBool>)> {
        if self.paused || self.running.len() >= self.options.at_once { return None }
        let folder = |i: &Item| roms::safe_name(&i.name).to_lowercase();
        let taken: Vec<String> = self.items.iter().filter(|i| matches!(i.state, State::Working { .. })).map(folder).collect();
        let i = self.items.iter_mut().find(|i| matches!(i.state, State::Waiting) && !taken.contains(&folder(i)))?;
        i.state = State::Working { step: Step::Read, line: "Starting".into(), done: 0.0, since: Instant::now() };
        let stop = Arc::new(AtomicBool::new(false));
        self.running.push((i.id, stop.clone()));
        Some((i.clone(), stop))
    }
}
struct Shared { list: Mutex<List>, wake: Condvar, shop: Workshop, repaint: Box<dyn Fn() + Send + Sync> }
pub struct Queue { shared: Arc<Shared>, threads: Vec<std::thread::JoinHandle<()>> }

impl Queue {
    pub fn new(options: Options, repaint: impl Fn() + Send + Sync + 'static) -> Queue {
        Workshop::sweep();
        log(&format!("started: {} games at once, {} discovery, {} s of play, ports in {}", options.at_once, options.discovery.name(), options.play_seconds, options.ports.display()));
        let shared = Arc::new(Shared {
            list: Mutex::new(List { items: vec![], options, paused: false, said: vec![], looking: 0, running: vec![], next: 0, quit: false }),
            wake: Condvar::new(), shop: Workshop::new(), repaint: Box::new(repaint),
        });
        // (one for each game that could be made at a time; those over the options' number wait)
        let threads = (1..=Machine::get().games()).map(|slot| { let s = shared.clone(); std::thread::spawn(move || work(&s, slot)) }).collect();
        Queue { shared, threads }
    }
    pub fn list(&self) -> MutexGuard<'_, List> { self.shared.list.lock().unwrap() }

    /// Looks through what was dropped or chosen, and queues the games in it.
    pub fn add(&self, paths: Vec<PathBuf>) {
        let s = self.shared.clone();
        self.list().looking += 1;
        std::thread::spawn(move || {
            let deep = s.list.lock().unwrap().options.subfolders;
            let (found, bad) = roms::find(&paths, deep);
            let mut l = s.list.lock().unwrap();
            l.looking -= 1;
            let (mut new, mut have) = (0, 0);
            // Held with nothing in line: what is asked for now is meant to start.
            if !l.items.iter().any(|i| matches!(i.state, State::Waiting)) { l.paused = false; }
            for source in found.iter() {
                // One still to be made is not queued twice; one that is over is asked for again.
                if l.items.iter().any(|i| i.source == *source && !i.state.over()) { continue }
                l.items.retain(|i| i.source != *source);
                let dir = pipeline::port_dir(&l.options.ports, source);
                let state = if dir.exists() { have += 1; State::Exists(dir) } else { new += 1; State::Waiting };
                l.next += 1;
                let id = l.next;
                l.items.push(Item { id, name: source.name(), source: source.clone(), about: String::new(), state });
            }
            log(&format!("added {}: {} games found, {new} queued, {have} there already, {} files not usable; {} now waiting", paths.iter().map(|p| p.display().to_string()).collect::<Vec<_>>().join(", "), found.len(), bad.len(), l.items.iter().filter(|i| matches!(i.state, State::Waiting)).count()));
            let games = |n: usize| if n == 1 { "1 game".to_string() } else { format!("{n} games") };
            let mut say = Vec::new();
            if new > 0 { say.push(format!("{} added to the queue.", games(new))); }
            if have > 0 { say.push(format!("{} recompiled already: left as {}.", games(have), if have == 1 { "it is" } else { "they are" })); }
            if found.is_empty() && bad.is_empty() { say.push("No Mega Drive games (.bin, .md, .gen, .smd, or .zip with one in it) found there.".into()); }
            say.extend(bad.iter().take(4).map(|(f, why)| format!("{f}: {why}.")));
            if bad.len() > 4 { say.push(format!("… and {} more files that cannot be used.", bad.len() - 4)); }
            if !say.is_empty() { l.said.push((say.join("\n"), !bad.is_empty() || found.is_empty())); }
            drop(l);
            s.wake.notify_all();
            (s.repaint)();
        });
    }
    /// More games at a time begin at once; with fewer, those being made are finished first.
    pub fn set(&self, o: Options) { log(&format!("settings: {} games at once, {} discovery, ports in {}", o.at_once, o.discovery.name(), o.ports.display())); self.list().options = o; self.shared.wake.notify_all(); }
    /// Stops one game; the rest of the queue goes on.
    pub fn stop(&self, id: u64) {
        log("one game stopped by the user");
        for (_, stop) in self.list().running.iter().filter(|r| r.0 == id) { stop.store(true, Ordering::Relaxed); }
    }
    /// Stops the games being made and waits; or goes on.
    pub fn pause(&self, on: bool) {
        log(if on { "all stopped by the user, queue on hold" } else { "queue goes on" });
        let mut l = self.list();
        l.paused = on;
        if on { l.stop_all(); }
        drop(l);
        self.shared.wake.notify_all();
    }
    /// Puts a game that failed or was stopped back in line (all of them: None).
    pub fn again(&self, id: Option<u64>) {
        let mut l = self.list();
        l.paused = false;
        for i in l.items.iter_mut().filter(|i| id.map_or(true, |x| x == i.id) && matches!(i.state, State::Failed(_) | State::Stopped)) { i.state = State::Waiting; }
        drop(l);
        self.shared.wake.notify_all();
    }
}
impl Drop for Queue {
    fn drop(&mut self) {
        log("closed by the user");
        { let mut l = self.list(); l.quit = true; l.stop_all(); }
        self.shared.wake.notify_all();
        for t in self.threads.drain(..) { let _ = t.join(); }
        self.shared.shop.close();
    }
}

fn work(s: &Shared, slot: usize) {
    loop {
        let (item, stop, o) = {
            let mut l = s.list.lock().unwrap();
            loop {
                if l.quit { return }
                if let Some((item, stop)) = l.begin() { break (item, stop, l.options.clone()) }
                l = s.wake.wait(l).unwrap();
            }
        };
        (s.repaint)();
        log(&format!("begun: {}", item.name));
        let started = Instant::now();
        let set = |f: &mut dyn FnMut(&mut Item)| {
            if let Some(i) = s.list.lock().unwrap().items.iter_mut().find(|i| i.id == item.id) { f(i) }
            (s.repaint)();
        };
        let tell = |step: Step, line: String, to: f32| set(&mut |i| if let State::Working { step: a, line: b, done, .. } = &mut i.state {
            // (threads may report out of order: the bar never goes back)
            if to >= *done { (*a, *b, *done) = (step, line.clone(), to) }
        });
        let about = |t: String| set(&mut |i| i.about = t.clone());
        let r = pipeline::make(&s.shop, &Job { source: &item.source, ports: &o.ports, game_exe: o.game_exe, discovery: o.discovery, play_seconds: o.play_seconds, slot, stop: &stop, tell: &tell, about: &about });
        let secs = started.elapsed().as_secs();
        let state = match r {
            Ok(made) => State::Made { made, secs },
            Err(Fail::Exists) => State::Exists(pipeline::port_dir(&o.ports, &item.source)),
            Err(Fail::Stopped) => State::Stopped,
            Err(Fail::Error(e)) => State::Failed(e),
        };
        let became = match &state {
            State::Made { made, .. } => made.warning.as_ref().map_or("made".into(), |w| format!("made with a warning ({})", w.trim_end_matches('.'))),
            State::Exists(_) => "there already".into(),
            State::Failed(e) => format!("failed: {e}"),
            _ => "stopped".into(),
        };
        let mut l = s.list.lock().unwrap();
        if let Some(i) = l.items.iter_mut().find(|i| i.id == item.id) { i.state = state; }
        l.running.retain(|r| r.0 != item.id);
        log(&format!("{became}: {} ({secs} s); {} waiting", item.name, l.items.iter().filter(|i| matches!(i.state, State::Waiting)).count()));
        if l.items.iter().all(|i| i.state.over()) && !l.paused {
            let bad = l.items.iter().filter(|i| matches!(i.state, State::Failed(_))).count();
            l.said.push(if bad > 0 { (format!("The queue is done; {bad} could not be recompiled."), true) } else { ("The queue is done.".into(), false) });
        }
        drop(l);
        s.wake.notify_all();
        (s.repaint)();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn options(ports: PathBuf, at_once: usize) -> Options { Options { ports, game_exe: false, discovery: Discovery::by_name(&std::env::var("NM_DISCOVERY").unwrap_or_default()), subfolders: true, play_seconds: std::env::var("NM_SECONDS").ok().and_then(|s| s.parse().ok()).unwrap_or(15), at_once } }

    /// NM_ROMS (a folder of games) made NM_AT_ONCE at a time into NM_OUT: none more, all of them, nothing left behind.
    #[test]
    #[ignore]
    fn many_at_once() {
        let n: usize = std::env::var("NM_AT_ONCE").unwrap().parse().unwrap();
        let out = PathBuf::from(std::env::var("NM_OUT").unwrap()).join(format!("q{n}"));
        let q = Queue::new(options(out.clone(), n), || {});
        let t = Instant::now();
        q.add(std::env::var("NM_ROMS").unwrap().split(';').map(PathBuf::from).collect());
        let mut most = 0;
        loop {
            std::thread::sleep(Duration::from_millis(20));
            let l = q.list();
            let working = l.items.iter().filter(|i| matches!(i.state, State::Working { .. })).count();
            assert!(working == l.running.len() && working <= n);
            most = most.max(working);
            if l.looking == 0 && !l.items.is_empty() && l.items.iter().all(|i| i.state.over()) { break }
        }
        let l = q.list();
        let bad: Vec<String> = l.items.iter().filter_map(|i| match &i.state { State::Made { made, .. } if made.warning.is_none() => None, State::Made { made, .. } => Some(format!("{}: {:?}", i.name, made.warning)), State::Failed(e) => Some(format!("{}: {e}", i.name)), _ => Some(format!("{}: not made", i.name)) }).collect();
        for i in &l.items { if let State::Made { made, secs } = &i.state { println!("made {secs} s, {} instructions, native {:.4} own {:.4}  {}", made.instructions, made.native, made.own, i.name); } }
        let (total, folders) = (l.items.len(), std::fs::read_dir(&out).unwrap().count());
        println!("{n} at once: {total} games in {:.1}s, {most} at the same time, {folders} folders, said {:?}; not right: {bad:?}", t.elapsed().as_secs_f32(), l.said);
        drop(l);
        drop(q);
        assert_eq!(most, n.min(total).min(Machine::get().games()));
        assert!(bad.is_empty() && folders == total);
    }
    /// Stopping one leaves the others going; holding the queue stops all; a second game of the same name waits for the first.
    #[test]
    #[ignore]
    fn stop_one_and_all() {
        let roms = PathBuf::from(std::env::var("NM_ROMS").unwrap());
        let out = PathBuf::from(std::env::var("NM_OUT").unwrap()).join("qs");
        let q = Queue::new(options(out.clone(), 4), || {});
        let names = |s: &str| q.list().items.iter().filter(|i| match s { "work" => matches!(i.state, State::Working { .. }), "wait" => matches!(i.state, State::Waiting), "stop" => matches!(i.state, State::Stopped), "made" => matches!(i.state, State::Made { .. }), _ => matches!(i.state, State::Exists(_)) }).map(|i| i.id).collect::<Vec<_>>();
        let until = |f: &dyn Fn() -> bool| { let t = Instant::now(); while !f() { assert!(t.elapsed().as_secs() < 100, "waited too long"); std::thread::sleep(Duration::from_millis(20)); } };
        q.add(vec![roms]);
        until(&|| names("work").len() == 4);
        let one = names("work")[0];
        q.stop(one);
        until(&|| names("stop") == [one] && names("work").len() == 4);
        assert!(!q.list().paused);
        q.pause(true);
        until(&|| names("work").is_empty());
        assert_eq!((names("stop").len(), names("made").len()), (5, 0));
        // two of one name
        q.list().items.retain(|i| i.id == one);
        let mut twin = q.list().items[0].clone();
        (twin.id, twin.state) = (999, State::Waiting);
        q.list().items.push(twin);
        q.again(None);
        until(&|| names("work").len() == 1);
        assert_eq!(names("wait"), [999]);
        until(&|| names("made") == [one] && names("have") == [999]);
        drop(q);
        assert_eq!(std::fs::read_dir(&out).unwrap().count(), 1);
    }
}
