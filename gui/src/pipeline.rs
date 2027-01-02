//! Cartridge to port, as segagenesisrecomp's drop tool does it, with the toolkit this program carries in place of Python, CMake, Ninja,
//! an installed GCC and SDL3's DLL.
//!
//! 1. read the image; 2. GenesisRecomp.exe finds the 68000 code that follows from the cartridge's vectors (and, if so chosen, what a
//! search of the whole image finds) and writes it as C functions; 3. GCC compiles those and links them with the console and player compiled
//! beforehand; 4. that port plays four scripted routes, unseen, and writes down where it ran code that has no function; 5. both steps again
//! with those places added; 6. verify: the routes once more, with the compiled steps and with the interpreters in their place, must give the same
//! pictures, sound and memory; 7. the program and the game go to a folder of their own. Code without a function runs in the general steps,
//! one compiled function for each instruction word, which are in every port.
//!
//! All of it happens in a folder under %TEMP% that is this process's own and is removed when it ends. A port appears in the
//! ports folder only when it is finished, by a rename, which Windows refuses when the name is taken: nothing is overwritten.
use crate::machine::Machine;
use crate::roms::{self, Image, Source};
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Condvar, Mutex};
use std::time::{Duration, Instant};

static TOOLKIT: &[u8] = include_bytes!("../assets/toolkit.zip");
const FRAMES_PER_SECOND: u32 = 60;
/// The name every segagenesisrecomp port's program has: PortBox knows a Genesis port by it.
pub const PORT_EXE: &str = "GenesisPort.exe";
/// The image beside it, which the port plays when it is started.
pub const GAME: &str = "rom.bin";
const PREFIX: &str = "NativeMD-";
/// The C files GenesisRecomp.exe writes, as its GENESIS_SPLIT_PART_COUNT says, and the game's own.
const PARTS: usize = 32;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Step { Read, Translate, Build, Play, Rebuild, Verify, Save }
pub const STEPS: [(Step, &str); 7] = [(Step::Read, "Read"), (Step::Translate, "Translate"), (Step::Build, "Build"), (Step::Play, "Play"), (Step::Rebuild, "Rebuild"), (Step::Verify, "Verify"), (Step::Save, "Save")];

/// How the code to compile is found. What neither finds runs in the port's general steps, with the same results.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Discovery {
    /// What follows from the cartridge's vectors, and what the test play runs.
    Default,
    /// That, and a search of the whole image (segagenesisrecomp's recompiler does it).
    Thorough,
}
impl Discovery {
    pub const ALL: [Discovery; 2] = [Discovery::Default, Discovery::Thorough];
    pub fn name(self) -> &'static str { match self { Discovery::Default => "Default", Discovery::Thorough => "Thorough" } }
    pub fn by_name(n: &str) -> Discovery { Discovery::ALL.into_iter().find(|d| d.name().eq_ignore_ascii_case(n)).unwrap_or(Discovery::Default) }
}

/// What a finished port is worth saying about.
#[derive(Clone, Debug)]
pub struct Made {
    pub dir: PathBuf,
    pub exe: PathBuf,
    /// How many instructions of the game are in functions made for them.
    pub instructions: u64,
    /// The share of the test play's instructions that ran compiled, in percent.
    pub native: f64,
    pub discovery: Discovery,
    /// The share of the 68000's that ran in functions made for them, not in the general steps.
    pub own: f64,
    /// Set when native and interpreted runs differed, or the port is without something.
    pub warning: Option<String>,
}
#[derive(Debug)]
pub enum Fail { Stopped, Exists, Error(String) }
impl From<String> for Fail { fn from(s: String) -> Fail { Fail::Error(s) } }
impl From<std::io::Error> for Fail { fn from(e: std::io::Error) -> Fail { Fail::Error(e.to_string()) } }

pub struct Job<'a> {
    pub source: &'a Source,
    pub ports: &'a Path,
    /// Name the program after the game rather than GenesisPort.exe.
    pub game_exe: bool,
    pub discovery: Discovery,
    /// How long it is played to find its code, in its own seconds.
    pub play_seconds: u32,
    /// Its place among the games made at the same time: each has a work folder of its own.
    pub slot: usize,
    pub stop: &'a AtomicBool,
    /// Told where it is: the step, a line about it, and how much of the whole is done.
    pub tell: &'a (dyn Fn(Step, String, f32) + Sync),
    /// Told once the image is read: what it is.
    pub about: &'a (dyn Fn(String) + Sync),
}

/// The folder a game's port goes to.
pub fn port_dir(ports: &Path, s: &Source) -> PathBuf { ports.join(roms::safe_name(&s.name())) }

/// This process's folder under %TEMP%, with the toolkit unpacked in it once it is first needed.
pub struct Workshop {
    root: PathBuf,
    kit: Mutex<Kit>,
    /// Programs at a time, all games together: consoles playing, and compilers.
    seats: Gate,
}
#[derive(Default)]
struct Kit { lock: Option<fs::File>, ready: bool }

/// Lets so many through at a time.
struct Gate { free: Mutex<usize>, freed: Condvar }
impl Gate {
    fn new(n: usize) -> Gate { Gate { free: Mutex::new(n), freed: Condvar::new() } }
    /// Waits for a place, which is free again when what this gives is dropped.
    fn enter(&self, stop: &AtomicBool) -> Result<Place<'_>, Fail> {
        let mut n = self.free.lock().unwrap();
        while *n == 0 {
            if stop.load(Ordering::Relaxed) { return Err(Fail::Stopped) }
            n = self.freed.wait_timeout(n, Duration::from_millis(100)).unwrap().0;
        }
        *n -= 1;
        Ok(Place(self))
    }
}
struct Place<'a>(&'a Gate);
impl Drop for Place<'_> {
    fn drop(&mut self) { *self.0.free.lock().unwrap() += 1; self.0.freed.notify_one(); }
}
impl Workshop {
    pub fn new() -> Workshop { Workshop { root: std::env::temp_dir().join(format!("{PREFIX}{}", std::process::id())), kit: Mutex::default(), seats: Gate::new(Machine::get().seats()) } }

    /// Removes the folders of earlier runs that were killed: their lock file can be deleted, one in use cannot.
    pub fn sweep() {
        let Ok(rd) = fs::read_dir(std::env::temp_dir()) else { return };
        for e in rd.flatten().filter(|e| e.file_name().to_string_lossy().strip_prefix(PREFIX).is_some_and(|pid| pid.parse::<u32>().is_ok())) {
            let lock = e.path().join("lock");
            if lock.is_file() && fs::remove_file(&lock).is_ok() { let _ = fs::remove_dir_all(e.path()); }
        }
    }

    /// The first game unpacks the toolkit; those begun with it wait here.
    fn open(&self, tell: &(dyn Fn(String, f32) + Sync), stop: &AtomicBool) -> Result<(), Fail> {
        let mut kit = loop {
            match self.kit.try_lock() {
                Ok(k) => break k,
                Err(_) if stop.load(Ordering::Relaxed) => return Err(Fail::Stopped),
                Err(_) => { tell("Waiting for the compiler to be unpacked".into(), 0.0); std::thread::sleep(Duration::from_millis(50)); }
            }
        };
        if kit.ready { return Ok(()) }
        if kit.lock.is_none() {
            // (a folder of a dead process that had this one's number)
            let _ = fs::remove_dir_all(&self.root);
            fs::create_dir_all(&self.root)?;
            let mut o = fs::OpenOptions::new();
            o.write(true).create(true);
            #[cfg(windows)]
            std::os::windows::fs::OpenOptionsExt::share_mode(&mut o, 0);
            kit.lock = Some(o.open(self.root.join("lock"))?);
        }
        let to = self.root.join("toolkit");
        let bad = |e: zip::result::ZipError| Fail::Error(format!("Cannot unpack the compiler: {e}"));
        let count = zip::ZipArchive::new(std::io::Cursor::new(TOOLKIT)).map_err(bad)?.len();
        let (next, done) = (AtomicUsize::new(0), AtomicUsize::new(0));
        // Each file is packed on its own, so they unpack side by side.
        together(cores(), |_| {
            let mut z = zip::ZipArchive::new(std::io::Cursor::new(TOOLKIT)).map_err(bad)?;
            loop {
                let i = next.fetch_add(1, Ordering::Relaxed);
                if i >= count { return Ok(()) }
                if stop.load(Ordering::Relaxed) { return Err(Fail::Stopped) }
                let mut f = z.by_index(i).map_err(bad)?;
                let out = to.join(&*f.name().map_err(bad)?);
                fs::create_dir_all(out.parent().unwrap())?;
                std::io::copy(&mut f, &mut fs::File::create(out)?).map_err(|e| Fail::Error(format!("Cannot unpack the compiler to {}: {e}", to.display())))?;
                tell("Unpacking the compiler (once each time NativeMD is started)".into(), (done.fetch_add(1, Ordering::Relaxed) + 1) as f32 / count as f32);
            }
        })?;
        kit.ready = true;
        Ok(())
    }
    /// Removes the folder; nothing may be being made.
    pub fn close(&self) {
        if self.kit.lock().unwrap().lock.take().is_none() { return }
        // A program just stopped may hold its file a moment longer.
        for _ in 0..20 {
            if fs::remove_dir_all(&self.root).is_ok() { return }
            std::thread::sleep(Duration::from_millis(100));
        }
    }
}
impl Drop for Workshop {
    fn drop(&mut self) { self.close(); }
}

fn cores() -> usize { std::thread::available_parallelism().map_or(4, |n| n.get()) }

/// Runs `f` on `n` threads and gives the first failure.
fn together(n: usize, f: impl Fn(usize) -> Result<(), Fail> + Sync) -> Result<(), Fail> {
    std::thread::scope(|s| {
        let l: Vec<_> = (0..n.max(1)).map(|i| { let f = &f; s.spawn(move || f(i)) }).collect();
        // (a real failure rather than the stop it led to)
        let mut out = Ok(());
        for t in l {
            match t.join().unwrap() {
                Err(Fail::Stopped) if out.is_ok() => out = Err(Fail::Stopped),
                Err(e @ Fail::Error(_)) if !matches!(out, Err(Fail::Error(_))) => out = Err(e),
                _ => {}
            }
        }
        out
    })
}

/// A program and what it starts (gcc.exe starts cc1.exe), as one Windows job: all of it ends when this is dropped, and also
/// should NativeMD itself be killed.
struct Tree(#[cfg(windows)] windows_sys::Win32::Foundation::HANDLE);
#[cfg(windows)]
impl Tree {
    fn of(child: &std::process::Child) -> Tree {
        use std::os::windows::io::AsRawHandle;
        use windows_sys::Win32::System::JobObjects::*;
        unsafe {
            let job = CreateJobObjectW(std::ptr::null(), std::ptr::null());
            let mut limit: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
            limit.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            SetInformationJobObject(job, JobObjectExtendedLimitInformation, &limit as *const _ as *const _, std::mem::size_of_val(&limit) as u32);
            AssignProcessToJobObject(job, child.as_raw_handle() as _);
            Tree(job)
        }
    }
}
#[cfg(windows)]
impl Drop for Tree {
    fn drop(&mut self) { unsafe { windows_sys::Win32::Foundation::CloseHandle(self.0); } }
}
#[cfg(not(windows))]
impl Tree { fn of(_: &std::process::Child) -> Tree { Tree() } }

/// One game being made: the toolkit, and the folder it is made in.
struct Bench<'a> {
    kit: PathBuf,
    work: PathBuf,
    seats: &'a Gate,
    stop: &'a AtomicBool,
}
impl Bench<'_> {
    /// Runs one of the toolkit's programs and gives its output; not ending well is an error.
    fn run(&self, exe: &Path, args: &[String], log: &str, limit: Duration) -> Result<String, Fail> {
        let name = exe.file_name().unwrap_or_default().to_string_lossy();
        let (code, text, err) = self.watch(exe, &self.work, args, &[], log, limit, &|_| {})?;
        if code == Some(0) { return Ok(text) }
        let Some(code) = code else { return Err(Fail::Error(format!("{name} took too long and was stopped."))) };
        // What went wrong is on the error stream; the rest is only of use when that says nothing.
        let lines: Vec<&str> = if err.trim().is_empty() { &text } else { &err }.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
        let tail = lines[lines.len().saturating_sub(4)..].join("\n");
        let code = if code < 0 { format!("{code:#x}") } else { code.to_string() };
        Err(Fail::Error(if tail.is_empty() { format!("{name} failed (exit {code}).") } else { format!("{name} failed (exit {code}): {tail}") }))
    }
    /// Runs a program in `dir` without a window, with more in its environment, and tells the time gone now and then. Gives its exit code
    /// (None: it was past the limit and was stopped), its output and its error stream. It is killed when the user stops.
    fn watch(&self, exe: &Path, dir: &Path, args: &[String], more: &[(&str, &str)], log: &str, limit: Duration, tick: &dyn Fn(f32)) -> Result<(Option<i32>, String, String), Fail> {
        let path = self.work.join(log);
        let out = fs::File::create(&path)?;
        let mut c = Command::new(exe);
        let err_path = self.work.join(format!("{log}.err"));
        c.args(args).current_dir(dir).stdin(Stdio::null()).stderr(fs::File::create(&err_path)?).stdout(out);
        // Only what the toolkit holds is used, whatever compilers this PC has.
        let windir = std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".into());
        c.env("PATH", format!("{};{windir}\\System32", self.kit.join("gcc\\bin").display())).env("TMP", &self.work).env("TEMP", &self.work);
        for k in ["GCC_EXEC_PREFIX", "COMPILER_PATH", "LIBRARY_PATH", "CPATH", "C_INCLUDE_PATH", "GCC_COMPARE_DEBUG", "SOURCE_DATE_EPOCH"] { c.env_remove(k); }
        for (k, _) in std::env::vars_os().filter(|(k, _)| k.to_string_lossy().to_uppercase().starts_with("GENESIS_")) { c.env_remove(k); }
        c.envs(more.iter().copied());
        #[cfg(windows)]
        std::os::windows::process::CommandExt::creation_flags(&mut c, 0x0800_0000 | 0x0000_4000); // no window, below normal priority
        let name = exe.file_name().unwrap_or_default().to_string_lossy().into_owned();
        let mut child = c.spawn().map_err(|e| Fail::Error(format!("Cannot start {name}: {e}")))?;
        let tree = Tree::of(&child);
        let started = Instant::now();
        let mut nap = 2;
        let status = loop {
            if let Some(s) = child.try_wait()? { break Some(s.code().unwrap_or(-1)) }
            let late = started.elapsed() > limit;
            if late || self.stop.load(Ordering::Relaxed) {
                drop(tree);
                let _ = child.kill();
                let _ = child.wait();
                if self.stop.load(Ordering::Relaxed) { return Err(Fail::Stopped) }
                break None;
            }
            tick(started.elapsed().as_secs_f32());
            std::thread::sleep(Duration::from_millis(nap));
            nap = (nap * 2).min(50);
        };
        let text = |p: &Path| fs::read(p).map(|b| String::from_utf8_lossy(&b).into_owned());
        Ok((status, text(&path)?, text(&err_path)?))
    }


    /// Plays the routes side by side without a window, each in a folder of its own with a link to the program, so that what it writes beside
    /// itself is its own. `steps`: with the general steps, or with the interpreters in their place.
    fn play(&self, exe: &str, kind: &str, steps: bool, seconds: u32, tick: &(dyn Fn(f32) + Sync)) -> Result<Vec<Run>, Fail> {
        let runs = Mutex::new(vec![Run::default(); ROUTES]);
        together(ROUTES, |n| {
            let dir = self.work.join(format!("play-{kind}-{n}"));
            fs::create_dir_all(&dir)?;
            for (from, to) in [(exe, PORT_EXE), (GAME, GAME)] {
                let (from, to) = (self.work.join(from), dir.join(to));
                if fs::hard_link(&from, &to).is_err() { fs::copy(&from, &to)?; }
            }
            fs::write(dir.join("route.input"), route(n, seconds * FRAMES_PER_SECOND))?;
            // (NUL: the sound's sum is printed, and no file of it is kept)
            let args = [GAME, "--no-launcher", "--turbo", "--hash-frames", "1", "--wav", "NUL", "--input-script", "route.input"].map(String::from);
            // No window and no sound card. (With a script the runner takes no gamepad either: someone may be playing with it.)
            let more = [("SDL_VIDEODRIVER", "dummy"), ("SDL_AUDIODRIVER", "dummy"), ("SDL_VIDEO_DRIVER", "dummy"), ("SDL_AUDIO_DRIVER", "dummy"), ("SDL_RENDER_DRIVER", "software"), ("GENESIS_STEPS", if steps { "1" } else { "0" })];
            let _place = self.seats.enter(self.stop)?;
            let limit = Duration::from_secs(120 + 4 * seconds as u64);
            let once = || self.watch(&dir.join(PORT_EXE), &dir, &args, &more, &format!("play-{kind}-{n}.log"), limit, &|t| if n == 0 { tick(t) });
            let (mut code, _, mut err) = once()?;
            // Out of time: a game that hangs does so again; but it may have been something else on the PC.
            if code.is_none() { (code, _, err) = once()?; }
            runs.lock().unwrap()[n] = Run::read(code, &err, &dir);
            Ok(())
        })?;
        Ok(runs.into_inner().unwrap())
    }

    /// Writes the game's 68000 program as C in `to`, with functions at `extra` too; gives the number of instructions in it.
    fn translate(&self, image: &Image, extra: &BTreeSet<u32>, discovery: Discovery, to: &str) -> Result<u64, Fail> {
        fs::write(self.work.join("game.toml"), project(image, extra, discovery))?;
        let args = [GAME, "--game", "game.toml", "--output-dir", to].map(String::from);
        self.run(&self.kit.join("GenesisRecomp.exe"), &args, &format!("{to}.log"), Duration::from_secs(900))?;
        let code = fs::read_to_string(self.work.join(to).join("game_code.txt"))?;
        Ok(code.lines().filter(|l| l.starts_with("rom ")).count() as u64)
    }
    /// The C files of a translation in `folder`.
    fn files(&self, folder: &str) -> Vec<String> {
        (0..PARTS).map(|n| format!("{folder}/game_part{n:02}.c")).chain(["dispatch", "layout"].iter().map(|n| format!("{folder}/game_{n}.c"))).chain(["game_spec.c".to_string()]).collect()
    }

    /// Compiles these C files (`folder/name.c` to `obj/folder-name.o`), several at a time. `tell` gets files done and to do.
    fn compile(&self, files: &[String], tell: &(dyn Fn(usize, usize) + Sync)) -> Result<(), Fail> {
        let includes: Vec<String> = fs::read_to_string(self.kit.join("includes.txt"))?.lines().map(|l| format!("-I../toolkit/{l}")).collect();
        let mut todo: Vec<(u64, &String)> = files.iter().map(|f| (fs::metadata(self.work.join(f)).map_or(0, |m| m.len()), f)).collect();
        todo.sort_by_key(|f| std::cmp::Reverse(f.0)); // the longest first, so none is left alone at the end
        fs::create_dir_all(self.work.join("obj"))?;
        let (next, done, n) = (AtomicUsize::new(0), AtomicUsize::new(0), todo.len());
        tell(0, n);
        together(cores().min(n), |_| loop {
            let Some((_, file)) = todo.get(next.fetch_add(1, Ordering::Relaxed)) else { return Ok(()) };
            let mut args = vec!["@../toolkit/flags.txt".to_string()];
            args.extend(includes.iter().cloned());
            args.extend(["-c".into(), file.to_string(), "-o".into(), object(file)]);
            let place = self.seats.enter(self.stop).inspect_err(|_| next.store(n, Ordering::Relaxed))?;
            let r = self.run(&self.gcc(), &args, &format!("{}.log", object(file)), Duration::from_secs(1800));
            drop(place);
            if let Err(e) = r {
                next.store(n, Ordering::Relaxed); // (nothing more is begun)
                return Err(e);
            }
            tell(done.fetch_add(1, Ordering::Relaxed) + 1, n);
        })
    }
    /// `engine`: hle, recompiled functions first; lle, the general steps alone.
    fn link(&self, exe: &str, files: &[String], engine: &str) -> Result<(), Fail> {
        let objects: String = files.iter().map(|f| object(f) + "\n").collect();
        // (the libraries' names in the list are meant from the toolkit's folder)
        let libs = fs::read_to_string(self.kit.join("link.txt"))?.replace("@BUILD@", engine).replace("lib/", "../toolkit/lib/").replace("-Llib", "-L../toolkit/lib");
        fs::write(self.work.join(format!("{exe}.rsp")), format!("-fno-lto -fno-use-linker-plugin -o {exe}\n{objects}{libs}"))?;
        let _place = self.seats.enter(self.stop)?;
        self.run(&self.gcc(), &[format!("@{exe}.rsp")], &format!("{exe}.log"), Duration::from_secs(600)).map(|_| ())
    }
    fn gcc(&self) -> PathBuf { self.kit.join("gcc\\bin\\gcc.exe") }
}
fn object(file: &str) -> String { format!("obj/{}.o", file.trim_end_matches(".c").replace('/', "-")) }

/// How many ways a game is played.
const ROUTES: usize = 4;
/// The runner's script of a route: 0 through the menus with START, then to the right with the buttons; 1 whatever is pressed; 2 nothing, so the
/// game shows itself; 3 through the menus by other buttons. A longer one begins as a shorter one does.
fn route(n: usize, frames: u32) -> String {
    let (mut s, mut at) = (String::new(), 0);
    let mut add = |line: String, length: u32| { if at + length + 4 <= frames { s += &line; at += length; true } else { at = frames; false } };
    let press = |b: &str, hold: u32, wait: u32| (format!("PRESS {b} {hold}\nWAIT {}\n", hold + wait), hold + wait);
    let opening: &[(&str, u32)] = match n {
        0 => &[("", 300), ("START", 240), ("START", 240), ("START", 120), ("C", 60), ("C", 60)],
        1 => &[("", 200)],
        2 => &[],
        _ => &[("", 420), ("START", 90), ("A", 90), ("START", 90), ("A", 90), ("DOWN", 30), ("START", 150), ("C", 90), ("START", 150)],
    };
    for (b, wait) in opening { let (l, t) = if b.is_empty() { (format!("WAIT {wait}\n"), *wait) } else { press(b, 6, *wait) }; add(l, t); }
    if n != 2 {
        let buttons: &[&str] = match n { 0 => &["RIGHT", "RIGHT", "RIGHT", "C", "B", "A", "UP", "DOWN"], 1 => &["A", "B", "C", "START", "LEFT", "RIGHT", "UP", "DOWN"], _ => &["RIGHT", "UP", "B", "C", "A", "LEFT", "RIGHT", "DOWN", "START"] };
        let mut seed = 0x9E37_79B9u32.wrapping_mul(n as u32 + 1);
        let mut pick = |n: usize| { seed ^= seed << 13; seed ^= seed >> 17; seed ^= seed << 5; (seed >> 8) as usize % n };
        loop {
            let (b, hold, wait) = (buttons[pick(buttons.len())], [4, 12, 40, 90][pick(4)], [4, 10, 25][pick(3)]);
            let (l, t) = press(b, hold, wait);
            if !add(l, t) { break }
        }
    }
    let gone: u32 = s.lines().filter_map(|l| l.strip_prefix("WAIT ")?.parse::<u32>().ok()).sum();
    s + &format!("WAIT {}\nDUMP_RAM ram.bin\nDUMP_VRAM vram.bin\nWAIT 2\nEXIT 0\n", frames.saturating_sub(gone + 2).max(1))
}

/// What a run of a port did, and how its code was run.
#[derive(Clone, Default, Debug)]
struct Run {
    /// It came to the route's end.
    ended: bool,
    /// Each frame's picture, as its line says.
    pictures: Vec<String>,
    sound: String,
    memory: Vec<Vec<u8>>,
    /// Instructions of the 68000, then the Z80: compiled, interpreted.
    counts: [(u64, u64); 2],
    /// Those of the 68000 that ran in general steps.
    general: u64,
    /// Places that ran without a function: run all the same, skipped, and those inside a function there is.
    floor: BTreeSet<u32>,
    unsafe_: BTreeSet<u32>,
    inside: BTreeSet<u32>,
}
impl Run {
    /// How many different pictures there were, and at which frame the last new one came.
    fn moving(&self) -> (usize, usize) {
        let (mut seen, mut last) = (std::collections::HashSet::new(), 0);
        for (n, p) in self.pictures.iter().enumerate() { if seen.insert(p.rsplit("hash=").next()) { last = n } }
        (seen.len(), last)
    }
    fn read(code: Option<i32>, err: &str, dir: &Path) -> Run {
        let mut r = Run { ended: code == Some(0), ..Run::default() };
        for l in err.lines() {
            let number = |key: &str| l.split(key).nth(1).and_then(|t| t.split_whitespace().next()?.parse::<u64>().ok()).unwrap_or(0);
            if let Some(at) = l.find("[FBHASH]") { r.pictures.push(l[at..].to_string()); }
            else if l.contains("[audio] WAV capture stopped") { r.sound = l.split("stopped: ").nth(1).unwrap_or("").to_string(); }
            else if l.contains("[NATIVE-SHARE]") { r.counts[l.contains("processor=Z80") as usize] = (number(" native="), number(" interpreted=")); }
            else if l.contains("[STEPS]") { r.general = number("run by them: "); }
        }
        r.memory = ["ram.bin", "vram.bin"].iter().map(|f| fs::read(dir.join(f)).unwrap_or_default()).collect();
        let list = |f: &str| addresses(&fs::read_to_string(dir.join(f)).unwrap_or_default());
        (r.floor, r.unsafe_, r.inside) = (list("floor_coverage.toml"), list("floor_unsafe.toml"), list("interior_label_misses.toml"));
        r
    }
}
/// A runner's report of code: one "0x..., " a line.
fn addresses(text: &str) -> BTreeSet<u32> {
    text.lines().filter_map(|l| l.trim_start().strip_prefix("0x")?.split_once(',')).filter_map(|(a, _)| u32::from_str_radix(a.trim(), 16).ok()).collect()
}
/// The places to make functions at, from what ran without one (the drop tool's refine). One inside a function is left to the general steps,
/// as a function there would split the other; but not one that was skipped: a function is the only way to run that.
fn learned(runs: &[Run], known: &BTreeSet<u32>, size: u32) -> BTreeSet<u32> {
    let all = |f: fn(&Run) -> &BTreeSet<u32>| runs.iter().flat_map(f).copied().collect::<BTreeSet<u32>>();
    let (floor, skipped, inside) = (all(|r| &r.floor), all(|r| &r.unsafe_), all(|r| &r.inside));
    floor.difference(&inside).chain(&skipped).copied().filter(|a| !known.contains(a) && (0x200..size).contains(a) && a & 1 == 0).collect()
}
/// The share of the 68000's instructions, over all routes, that ran in functions made for them.
fn own(runs: &[Run]) -> f64 {
    let (mut all, mut not) = (0, 0);
    for r in runs { all += r.counts[0].0 + r.counts[0].1; not += r.counts[0].1 + r.general; }
    100.0 * all.saturating_sub(not) as f64 / all.max(1) as f64
}
/// Whether the game does not get on in `a` where it does in `b`: it stopped by itself, or its picture stood still from long before.
fn stuck(a: &Run, b: &Run) -> bool {
    let (different, last) = a.moving();
    let (others, later) = b.moving();
    !a.ended && b.ended || later > last + b.pictures.len() / 4 && others > 2 * different + 30
}
/// Whether the picture came to rest early and for good: a port can equal the interpreters in every frame and still show nothing but black.
fn still(r: &Run) -> bool {
    let (different, last) = r.moving();
    different <= 40 && last < r.pictures.len() / 4
}
/// How often a game is made again with what its play found, and the share that is enough to stop.
const ROUNDS: usize = 4;
const ENOUGH: f64 = 99.5;
/// In what two runs of any route differ.
fn differences(a: &[Run], b: &[Run]) -> Vec<&'static str> {
    let differ = |f: &dyn Fn(&Run, &Run) -> bool| a.iter().zip(b).any(|(a, b)| !f(a, b));
    let mut l = Vec::new();
    if differ(&|a, b| a.ended == b.ended && !a.pictures.is_empty() && a.pictures.len() == b.pictures.len()) { l.push("length"); }
    else if differ(&|a, b| a.pictures == b.pictures) { l.push("picture"); }
    if differ(&|a, b| (!a.sound.is_empty() || !a.ended) && a.sound == b.sound) { l.push("sound"); }
    if differ(&|a, b| (!a.ended || a.memory.len() == 2 && a.memory.iter().all(|m| !m.is_empty())) && a.memory == b.memory) { l.push("memory"); }
    l
}

/// The vectors that point into the cartridge: the places the recompiler starts from (the drop tool's code_seeds).
fn vectors(i: &Image) -> BTreeSet<u32> {
    (1..64).map(|n| i.vector(n)).filter(|&a| a & 1 == 0 && (0x200..i.data.len() as u32).contains(&a)).collect()
}
/// The recompiler's project file (the drop tool's write_project, where its reasons are).
fn project(i: &Image, extra: &BTreeSet<u32>, discovery: Discovery) -> String {
    let stack = match i.vector(0) { 0 => 0x100_0000, s if s >= 0xFF_0000 => s, _ => 0xFF_FE00 };
    let places: Vec<String> = vectors(i).union(extra).map(|a| format!("0x{a:06X}")).collect();
    format!("[game]\noutput_prefix = \"game\"\njump_table_autodiscovery = true\n{}\n[ram_layout]\ngame_mode = 0\nvint_runcount = 0\nvint_routine = 0\nplc_pending = 0\n\
        initial_ssp = 0x01000000\nvbla_stack = 0x{stack:08X}\nintr_stack = 0x{stack:08X}\nplayer_object = 0\nlevel_modes = []\n\n[functions]\nextra = [{}]\n",
        if discovery == Discovery::Thorough { "thorough_discovery = true\n" } else { "" }, places.join(", "))
}
/// What segagenesisrecomp's drop tool knows of this game (the toolkit's games.txt): whether it needs the general steps alone, and what its
/// cartridge's own boot program leaves in memory.
fn known_game(list: &str, crc32: u32) -> (bool, Vec<(u32, u8)>) {
    let (mut alone, mut memory) = (false, Vec::new());
    for l in list.lines() {
        let w: Vec<&str> = l.split_whitespace().collect();
        if w.len() < 3 || u32::from_str_radix(w[1], 16) != Ok(crc32) { continue }
        alone |= w[0] == "lle";
        if let ("ram", Some(at), Some(hex)) = (w[0], u32::from_str_radix(w[2], 16).ok(), w.get(3)) {
            memory.extend((0..hex.len() / 2).filter_map(|n| Some((at + n as u32, u8::from_str_radix(&hex[2 * n..2 * n + 2], 16).ok()?))));
        }
    }
    (alone, memory)
}
/// The game's GameSpec: what the console asks of it. A vector that points at neither the cartridge nor the memory has no hook: the console then
/// leaves that interrupt out.
fn spec(i: &Image, memory: &[(u32, u8)]) -> String {
    let hook = |n: usize| Some(i.vector(n)).filter(|&a| (0xFF_0000..=0xFF_FFFE).contains(&a) || a & 1 == 0 && a < i.data.len() as u32);
    let boot: String = memory.iter().map(|(a, b)| format!(" g_ram[0x{:04X}] = 0x{b:02X};", a & 0xFFFF)).collect();
    let mut s = format!("#include \"game_spec.h\"\n#include \"genesis_runtime.h\"\nstatic void entry(void) {{{boot} recomp_call_addr(0x{:06X}u); }}\n", i.vector(1));
    let mut fields = String::new();
    for (name, n) in [("vblank", 30), ("hblank", 28)] {
        if let Some(a) = hook(n) { s += &format!("static void {name}(void) {{ recomp_call_addr(0x{a:06X}u); }}\n"); fields += &format!("    .call_{name} = {name},\n"); }
    }
    if let Some(c) = i.console { fields += &format!("    .console_region = '{c}',\n"); }
    s + &format!("const GameSpec g_game_spec = {{\n    .display_name = \"{}\",\n    .short_name = \"GENERIC\",\n    .expected_rom_crc32 = 0x{:08X}u,\n    .expected_rom_size = 0x{:X}u,\n    .call_entry_point = entry,\n{fields}}};\n",
        c_string(&i.title), i.crc32, i.data.len())
}
/// A C string's inside: printable ASCII as it is, anything else as octal escapes of its UTF-8 bytes.
fn c_string(s: &str) -> String {
    s.bytes().map(|b| if (32..127).contains(&b) && !b"\"\\?".contains(&b) { (b as char).to_string() } else { format!("\\{b:03o}") }).collect()
}

pub fn make(shop: &Workshop, job: &Job) -> Result<Made, Fail> {
    let dir = port_dir(job.ports, job.source);
    if dir.exists() { return Err(Fail::Exists) }
    let tell = |s: Step, t: String, f: f32| (job.tell)(s, t, f);
    tell(Step::Read, "Reading the image".into(), 0.0);
    let image: Image = roms::read(job.source)?;
    (job.about)(image.about());
    fs::create_dir_all(job.ports).map_err(|e| format!("Cannot make the ports folder {}: {e}", job.ports.display()))?;
    shop.open(&|t, f| tell(Step::Read, t, 0.01 + 0.04 * f), job.stop)?;

    let bench = Bench { kit: shop.root.join("toolkit"), work: shop.root.join(format!("work{}", job.slot)), seats: &shop.seats, stop: job.stop };
    if bench.work.exists() { fs::remove_dir_all(&bench.work).map_err(|e| format!("Cannot clear the work folder: {e}"))?; }
    fs::create_dir_all(&bench.work)?;
    fs::write(bench.work.join(GAME), &image.data)?;
    let (alone, memory) = known_game(&fs::read_to_string(bench.kit.join("games.txt"))?, image.crc32);
    fs::write(bench.work.join("game_spec.c"), spec(&image, &memory))?;
    let engine = if alone { "lle" } else { "hle" };

    // A run does not say how far it is: the bar nears the step's end the longer it takes.
    let near = |t: f32, usual: f32| 1.0 - (-1.5 * t / usual).exp();
    let (seconds, usual) = (job.play_seconds, 2.0 + job.play_seconds as f32 * 0.15);
    let mut places = BTreeSet::new();
    let compiling = |i: usize, n: usize| if i < n { format!("Compiling, {i} of {n} files done") } else { "Linking".into() };

    tell(Step::Translate, "Translating the 68000 program to C".into(), 0.05);
    let mut instructions = bench.translate(&image, &places, job.discovery, "code")?;
    let mut folder = "code".to_string();
    let mut files = bench.files(&folder);
    let mut exe = format!("{folder}.exe");
    bench.compile(&files, &|i, n| tell(Step::Build, compiling(i, n), 0.08 + 0.27 * i as f32 / n.max(1) as f32))?;
    bench.link(&exe, &files, engine)?;
    let mut runs = bench.play(&exe, &folder, true, seconds, &|t| tell(Step::Play, format!("Playing {seconds} seconds of the game, four times, unseen, to find more of its code"), 0.36 + 0.2 * near(t, usual)))?;
    // What the play ran without a function gets one. New functions can lead to more that has none, so it is done again while that pays.
    let known = vectors(&image);
    let mut round = 0;
    while !alone && round < ROUNDS && (round == 0 || own(&runs) < ENOUGH) {
        let new: BTreeSet<u32> = learned(&runs, &known, image.data.len() as u32).difference(&places).copied().collect();
        if new.is_empty() { break }
        places.extend(&new);
        // (the bar has 0.57 to 0.89 for all rounds, each taking half of what is left)
        let (from, all) = (0.89 - 0.32 * 0.5f32.powi(round as i32), 0.16 * 0.5f32.powi(round as i32));
        round += 1;
        tell(Step::Rebuild, format!("Translating again, with {} more places", new.len()), from);
        folder = format!("more{round}");
        exe = format!("{folder}.exe");
        instructions = bench.translate(&image, &places, job.discovery, &folder)?;
        files = bench.files(&folder);
        bench.compile(&files[..files.len() - 1], &|i, n| tell(Step::Rebuild, compiling(i, n), from + all * 0.7 * i as f32 / n.max(1) as f32))?;
        bench.link(&exe, &files, engine)?;
        runs = bench.play(&exe, &folder, true, seconds, &|t| tell(Step::Rebuild, "Playing it again".into(), from + all * (0.7 + 0.3 * near(t, usual))))?;
    }

    // Some games hand over between tasks, or wait for their interrupts, in ways the recompiled functions do not follow. They run in the general
    // steps alone: the same files with the other console.
    if !alone {
        bench.link("lle.exe", &files, "lle")?;
        let other = bench.play("lle.exe", "lle", true, seconds, &|t| tell(Step::Verify, "Comparing it with the game run step by step".into(), 0.89 + 0.04 * near(t, usual)))?;
        #[cfg(test)]
        if let Some(to) = std::env::var_os("NM_KEEP") {
            let of = |r: &Run| format!("{}{:?}", if r.ended { "" } else { "STOPPED" }, r.moving());
            let line: String = runs.iter().zip(&other).map(|(a, b)| format!(" {} {} {}", of(a), of(b), if stuck(a, b) { "STUCK" } else if stuck(b, a) { "other" } else { "-" })).collect();
            fs::create_dir_all(&to)?;
            fs::write(PathBuf::from(to).join(format!("{}.engines", roms::safe_name(&job.source.name()))), line)?;
        }
        if runs.iter().zip(&other).any(|(a, b)| stuck(a, b)) && !runs.iter().zip(&other).any(|(a, b)| stuck(b, a)) {
            (exe, runs) = ("lle.exe".into(), other);
        }
    }
    let reference = bench.play(&exe, "interpreted", false, seconds, &|t| tell(Step::Verify, "Comparing its steps with the interpreters".into(), 0.93 + 0.05 * near(t, usual)))?;
    let sum = |f: &dyn Fn(&Run) -> u64| runs.iter().map(f).sum::<u64>() as f64;
    let (compiled, not) = (sum(&|r| r.counts[0].0 + r.counts[1].0), sum(&|r| r.counts[0].1 + r.counts[1].1));
    let share = (100.0 * compiled / (compiled + not).max(1.0), own(&runs));
    let mut differs = differences(&reference, &runs);
    if compiled == 0.0 { differs.push("compiled code (none ran)"); }
    let stopped = runs.iter().filter(|r| !r.ended).count();
    let warning = if !differs.is_empty() { Some(format!("Made, but the test play was not as it should be: it differed from the interpreters in its {}.", differs.join(", "))) }
        else if stopped > 0 { Some(format!("Made, but the game stopped by itself in {stopped} of the {ROUTES} test plays. It may do so when you play.")) }
        else if runs.iter().all(still) { Some("Made, but the picture hardly changed in any test play. The game may not get past its beginning.".into()) }
        else { None };
    #[cfg(test)]
    if let Some(to) = std::env::var_os("NM_KEEP").map(PathBuf::from) {
        let d = to.join(roms::safe_name(&job.source.name()));
        fs::create_dir_all(&d)?;
        fs::write(d.join("places.txt"), places.iter().map(|a| format!("{a:06X}\n")).collect::<String>())?;
        fs::copy(bench.work.join(&folder).join("game_code.txt"), d.join("code.txt"))?;
    }

    tell(Step::Save, "Saving the port".into(), 0.99);
    let name = if job.game_exe { format!("{}.exe", roms::safe_name(&image.title)) } else { PORT_EXE.into() };
    let stage = job.ports.join(format!(".{PREFIX}{}-{}", std::process::id(), job.slot));
    let _ = fs::remove_dir_all(&stage);
    let saved = (|| -> std::io::Result<()> {
        fs::create_dir(&stage)?;
        fs::copy(bench.work.join(&exe), stage.join(&name))?;
        fs::write(stage.join(GAME), &image.data)?;
        // (a virus scanner may hold a new program for a moment)
        let mut tries = 0;
        loop {
            match fs::rename(&stage, &dir) {
                Err(_) if tries < 20 && !dir.exists() => { tries += 1; std::thread::sleep(Duration::from_millis(250)); }
                r => return r,
            }
        }
    })();
    if let Err(e) = saved {
        let _ = fs::remove_dir_all(&stage);
        return Err(if dir.exists() { Fail::Exists } else { Fail::Error(format!("Cannot save the port in {}: {e}", job.ports.display())) });
    }
    let _ = fs::remove_dir_all(&bench.work);
    Ok(Made { exe: dir.join(name), dir, instructions, native: share.0, own: share.1, discovery: job.discovery, warning })
}

#[cfg(test)]
mod tests {
    use super::*;
    /// A process has one workshop, so the tests that use it take turns.
    static TURN: Mutex<()> = Mutex::new(());

    #[test]
    fn texts() {
        assert_eq!(c_string("Kirby's \"D\" é?"), "Kirby's \\042D\\042 \\303\\251\\077");
        assert_eq!(object("more/game_part01.c"), "obj/more-game_part01.o");
        assert_eq!(addresses("# 0x10,\n[functions]\nextra = [\n  0x000200,  # once\n  0x00ABCE,\n]\n"), BTreeSet::from([0x200, 0xABCE]));
        let list = "lle 25DFE62A Darius II: V-int\nram 3519C422 FF9000 00310025\nram 3519C422 FFF800 98\n";
        assert_eq!((known_game(list, 0x25DF_E62A), known_game(list, 1)), ((true, vec![]), (false, vec![])));
        assert_eq!(known_game(list, 0x3519_C422), (false, vec![(0xFF9000, 0), (0xFF9001, 0x31), (0xFF9002, 0), (0xFF9003, 0x25), (0xFFF800, 0x98)]));
    }
    /// The project files of every game of NM_ROMS into NM_OUT, for tools/same_project.py to hold against the drop tool's.
    #[test]
    #[ignore]
    fn project_files() {
        let out = PathBuf::from(std::env::var("NM_OUT").unwrap());
        fs::create_dir_all(&out).unwrap();
        for f in fs::read_dir(std::env::var("NM_ROMS").unwrap()).unwrap().map(|f| f.unwrap().path()).filter(|f| f.is_file()) {
            for s in roms::find(std::slice::from_ref(&f), false).0 {
                let i = roms::read(&s).unwrap();
                fs::write(out.join(format!("{}.toml", s.name())), project(&i, &BTreeSet::new(), Discovery::Default)).unwrap();
                fs::write(out.join(format!("{}.c", s.name())), spec(&i, &[])).unwrap();
            }
        }
    }
    #[test]
    fn routes() {
        let length = |s: &str| s.lines().filter_map(|l| l.strip_prefix("WAIT ")?.parse::<u32>().ok()).sum::<u32>();
        for n in 0..ROUTES { for seconds in [5, 30, 60, 300] {
            let s = route(n, seconds * 60);
            assert_eq!(length(&s), seconds * 60, "{n} {seconds}\n{s}");
            assert!(s.ends_with("EXIT 0\n") && (seconds == 5 || s.contains("PRESS") == (n != 2)), "{s}");
        } }
        let (short, long) = (route(1, 1800), route(1, 3600));
        assert!(long.starts_with(&short[..short.find("DUMP_RAM").unwrap() - 12]));
    }
    #[test]
    fn learning_and_comparing() {
        let set = |l: &[u32]| l.iter().copied().collect::<BTreeSet<u32>>();
        let run = |floor: &[u32], skipped: &[u32], inside: &[u32]| Run { ended: true, pictures: vec!["a".into()], sound: "s".into(), memory: vec![vec![1], vec![2]], floor: set(floor), unsafe_: set(skipped), inside: set(inside), ..Run::default() };
        // in memory, odd, past the end, known, inside a function (from another route's report) and skipped
        let runs = [run(&[0x300, 0x302, 0xFF0000, 0x401, 0x9000, 0x200], &[], &[]), run(&[0x400], &[0x500], &[0x302, 0x500])];
        assert_eq!(learned(&runs, &set(&[0x200]), 0x8000), set(&[0x300, 0x400, 0x500]));
        let a = [run(&[], &[], &[])];
        assert!(differences(&a, &a).is_empty());
        // (1 to 100 different pictures, then the same one; each against one that goes on)
        let plays = |n: usize, ended: bool| Run { ended, pictures: (0..1000).map(|i| format!("frame={i} hash={}", i.min(n))).collect(), ..Run::default() };
        assert_eq!(plays(100, true).moving(), (101, 100));
        assert!(stuck(&plays(100, true), &plays(900, true)) && !stuck(&plays(900, true), &plays(100, true)));
        assert!(!stuck(&plays(700, true), &plays(900, true)) && !stuck(&plays(5, true), &plays(20, true)));
        assert!(still(&plays(20, true)) && !still(&plays(900, true)));
        assert!(stuck(&plays(900, false), &plays(900, true)) && !stuck(&plays(900, false), &plays(900, false)));
        let but = |f: fn(&mut Run)| { let mut r = a[0].clone(); f(&mut r); differences(&a, &[r]) };
        assert_eq!(but(|r| r.pictures[0] = "b".into()), ["picture"]);
        assert_eq!(but(|r| r.ended = false), ["length"]);
        assert_eq!(but(|r| r.sound.clear()), ["sound"]);
        assert_eq!(but(|r| r.memory[1][0] = 3), ["memory"]);
        assert_eq!(differences(&[Run::default()], &[Run::default()]), ["length"]); // (nothing compared is not the same)
        let none = Run { ended: true, pictures: vec!["a".into()], ..Run::default() };
        assert_eq!(differences(&[none.clone()], &[none]), ["sound", "memory"]);
    }

    /// NM_SECONDS: how long each game is played (60).
    fn seconds() -> u32 { std::env::var("NM_SECONDS").ok().and_then(|s| s.parse().ok()).unwrap_or(60) }

    /// Stopping while files compile leaves no compiler running, no port and no work folder. NM_ROMS, NM_OUT as below.
    #[test]
    #[ignore]
    fn stop_leaves_nothing() {
        let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
        let running = |name: &str| {
            let o = Command::new("tasklist").args(["/fi", &format!("imagename eq {name}"), "/nh"]).output().unwrap();
            String::from_utf8_lossy(&o.stdout).matches(name).count()
        };
        let s = roms::find(&[PathBuf::from(std::env::var("NM_ROMS").unwrap().split(';').next().unwrap())], true).0.remove(0);
        for (at, program, wait) in [(Step::Build, "cc1.exe", 150), (Step::Play, PORT_EXE, 1500)] {
            let out = PathBuf::from(std::env::var("NM_OUT").unwrap()).join("stopped");
            let shop = Workshop::new();
            let (root, stop, seen) = (shop.root.clone(), AtomicBool::new(false), AtomicUsize::new(0));
            let before = running(program);
            std::thread::scope(|t| {
                let (s, stop, seen, out) = (&s, &stop, &seen, &out);
                let tell = move |step: Step, _: String, _: f32| if step == at { seen.store(1, Ordering::Relaxed) };
                let made = t.spawn(move || {
                    let r = make(&shop, &Job { source: s, ports: out, game_exe: false, discovery: Discovery::Thorough, play_seconds: seconds(), slot: 1, stop, tell: &tell, about: &|_| {} });
                    drop(shop);
                    r
                });
                while seen.load(Ordering::Relaxed) == 0 && !made.is_finished() { std::thread::sleep(Duration::from_millis(5)); }
                std::thread::sleep(Duration::from_millis(wait));
                assert!(running(program) > before, "no {program} was running yet");
                stop.store(true, Ordering::Relaxed);
                assert!(matches!(made.join().unwrap(), Err(Fail::Stopped)));
            });
            std::thread::sleep(Duration::from_millis(300));
            assert_eq!(running(program), before);
            assert!(!root.exists());
            assert_eq!(fs::read_dir(&out).unwrap().count(), 0);
        }
    }

    /// NM_ROMS: files or folders to make ports of, separated by ';' (into NM_OUT). Run: cargo test --release -- --ignored --nocapture real_games
    #[test]
    #[ignore]
    fn real_games() {
        let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
        let paths: Vec<PathBuf> = std::env::var("NM_ROMS").unwrap().split(';').map(PathBuf::from).collect();
        let out = PathBuf::from(std::env::var("NM_OUT").unwrap());
        let shop = Workshop::new();
        let root = shop.root.clone();
        let mut failed = 0;
        for s in roms::find(&paths, true).0 {
            let t = Instant::now();
            let last = Mutex::new(0f32);
            let tell = |_: Step, _: String, f: f32| { let mut l = last.lock().unwrap(); assert!(f <= 1.0); if f > *l { *l = f } };
            let job = Job { source: &s, ports: &out, game_exe: false, discovery: Discovery::by_name(&std::env::var("NM_DISCOVERY").unwrap_or_default()), play_seconds: seconds(), slot: 1, stop: &AtomicBool::new(false), tell: &tell, about: &|a| println!("       {a}") };
            let r = make(&shop, &job);
            println!("{:>5.1}s {} -> {r:?}", t.elapsed().as_secs_f32(), s.name());
            match r {
                Ok(m) => {
                    let mut files: Vec<_> = fs::read_dir(&m.dir).unwrap().flatten().map(|e| e.file_name().into_string().unwrap()).collect();
                    files.sort();
                    assert_eq!(files, [PORT_EXE, GAME]);
                    if m.warning.is_some() { failed += 1; }
                    assert!(matches!(make(&shop, &job), Err(Fail::Exists)));
                }
                Err(Fail::Exists) => {}
                Err(_) => failed += 1,
            }
        }
        drop(shop);
        assert!(!root.exists());
        assert_eq!(failed, 0);
    }
}
