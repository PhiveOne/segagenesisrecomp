//! What this PC has, asked once at the start, and how many games it can make at a time.
use std::sync::OnceLock;

/// What a program at work is given, in MB. The most that 32 at once took was 12 GB, where the biggest games of the thorough search met; the
/// biggest file takes 660 by itself.
const COMPILER: u64 = 400;

#[derive(Clone, Debug, PartialEq)]
pub struct Machine {
    pub name: String,
    /// What Windows can run at the same time (a core may count twice).
    pub threads: usize,
    /// In MB; 0: not known.
    pub memory: u64,
}
impl Machine {
    /// Asked at the first call, the same from then on.
    pub fn get() -> &'static Machine {
        static M: OnceLock<Machine> = OnceLock::new();
        M.get_or_init(|| Machine { name: name(), threads: std::thread::available_parallelism().map_or(4, |n| n.get()), memory: memory() })
    }
    /// Half the memory is left to everything else.
    fn room(&self) -> usize { if self.memory == 0 { 4 } else { (self.memory / 2 / COMPILER).max(1) as usize } }
    /// The most games at a time. A game plays four routes side by side and compiles many files at a time, so there can be one for each four
    /// threads (32 threads: 25 s for a game alone, 11 s a game with eight at a time).
    pub fn games(&self) -> usize { (self.threads / 4).min(self.room()).max(1) }
    /// Programs at a time, all games together: consoles playing, and compilers.
    pub fn seats(&self) -> usize { self.threads.min(self.room()).max(1) }
    pub fn about(&self) -> String {
        let mut s = if self.name.is_empty() { String::new() } else { format!("{}, ", self.name) };
        s += &format!("{} threads", self.threads);
        if self.memory > 0 { s += &format!(", {:.0} GB of memory", self.memory as f64 / 1024.0) }
        s
    }
}

/// The time of day, for the log.
#[cfg(windows)]
pub fn time() -> String {
    unsafe {
        let mut t = std::mem::zeroed();
        windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut t);
        format!("{:04}-{:02}-{:02} {:02}:{:02}:{:02}", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond)
    }
}
#[cfg(not(windows))]
pub fn time() -> String { String::new() }

#[cfg(windows)]
fn memory() -> u64 {
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    unsafe {
        let mut m: MEMORYSTATUSEX = std::mem::zeroed();
        m.dwLength = std::mem::size_of::<MEMORYSTATUSEX>() as u32;
        if GlobalMemoryStatusEx(&mut m) == 0 { 0 } else { m.ullTotalPhys >> 20 }
    }
}
#[cfg(not(windows))]
fn memory() -> u64 { 0 }

/// The processor's name as Windows shows it.
#[cfg(windows)]
fn name() -> String {
    use windows_sys::Win32::System::Registry::{RegGetValueW, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ};
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let (key, value) = (wide("HARDWARE\\DESCRIPTION\\System\\CentralProcessor\\0"), wide("ProcessorNameString"));
    let mut b = [0u16; 128];
    let mut n = std::mem::size_of_val(&b) as u32;
    let r = unsafe { RegGetValueW(HKEY_LOCAL_MACHINE, key.as_ptr(), value.as_ptr(), RRF_RT_REG_SZ, std::ptr::null_mut(), b.as_mut_ptr() as *mut _, &mut n) };
    if r != 0 { return String::new() }
    String::from_utf16_lossy(&b[..(n as usize / 2).min(b.len())]).trim_matches('\0').split_whitespace().collect::<Vec<_>>().join(" ")
}
#[cfg(not(windows))]
fn name() -> String { String::new() }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn limits() {
        let m = |threads, gb: u64| { let m = Machine { name: String::new(), threads, memory: gb * 1024 }; (m.games(), m.seats()) };
        assert_eq!(m(32, 32), (8, 32));
        assert_eq!(m(16, 16), (4, 16));
        assert_eq!(m(8, 8), (2, 8));
        assert_eq!(m(32, 2), (2, 2)); // memory is what runs out
        assert_eq!(m(2, 4), (1, 2));
        assert_eq!(m(1, 1), (1, 1));
        assert_eq!(m(16, 0), (4, 4)); // not known
        let here = Machine::get();
        println!("{} -> {} games, {} seats", here.about(), here.games(), here.seats());
        assert!(here.memory > 0 && !here.name.is_empty() && here.games() >= 1);
    }
}
