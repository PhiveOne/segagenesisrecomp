//! A cartridge's image: a .bin, .md, .gen or .smd file, loose or in a ZIP. What it is, is told from the dump, as segagenesisrecomp's drop
//! tool does (dragdrop/genesis_dragdrop.py), so that what the console has no engine for is refused here and by name.
use std::fs;
use std::io::{Read, Seek};
use std::path::{Path, PathBuf};

/// A cartridge's address space without a bank mapper, which there is no engine for.
const MAX_ROM: usize = 4 << 20;
const MAX_IMAGE: u64 = (16 << 20) + 512;
const CARDS: [&str; 4] = ["bin", "md", "gen", "smd"];

/// Where a game is: an image file, or one inside a ZIP.
#[derive(Clone, PartialEq, Debug)]
pub struct Source {
    pub path: PathBuf,
    pub member: Option<String>,
}
impl Source {
    /// The image's name without .bin ("Columns (USA, Europe)").
    pub fn name(&self) -> String {
        let p = self.member.as_deref().map_or(self.path.as_path(), Path::new);
        p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default()
    }
}

#[derive(Debug)]
pub struct Image {
    /// The image as the console sees it: in its own byte order, without a copier's header.
    pub data: Vec<u8>,
    pub title: String,
    pub serial: String,
    /// The header's region field.
    pub region: String,
    /// The console its file name says it was sold for: 'J'apanese or 'U' overseas.
    pub console: Option<char>,
    pub form: Form,
    pub crc32: u32,
}
/// How the file held it.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Form { Plain, Headed, Interleaved }

impl Image {
    pub fn long(&self, at: usize) -> u32 { u32::from_be_bytes(self.data[at..at + 4].try_into().unwrap()) }
    /// An exception vector, as the address the 68000 has pins for.
    pub fn vector(&self, n: usize) -> u32 { self.long(n * 4) & 0xFF_FFFF }
    /// Sold in PAL countries only. Such a game runs at 60 Hz here.
    pub fn pal(&self) -> bool {
        let r = self.region.as_str();
        !r.is_empty() && (r.chars().all(|c| c == 'E') || ["8", "EUROPE"].contains(&r))
    }
    pub fn about(&self) -> String {
        let japanese = self.console.map_or_else(|| self.region.contains('J') && !self.region.contains('U'), |c| c == 'J');
        let mut s = format!("{} · {} KB", if japanese { "Japanese console" } else { "Overseas console" }, self.data.len() / 1024);
        if !self.serial.is_empty() { s += &format!(" · {}", self.serial) }
        if self.data[0x1B0..0x1B2] == *b"RA" { s += " · battery memory" }
        if self.pal() { s += " · PAL, runs at 60 Hz" }
        s += match self.form { Form::Plain => "", Form::Headed => " · copier header", Form::Interleaved => " · SMD order" };
        s
    }
}

/// No-Intro and GoodGen names: the part before the first bracket ("Revenge of Shinobi, The (USA)" -> "The Revenge of Shinobi").
pub fn title_of(name: &str) -> String {
    let t = name.split(['(', '[']).next().unwrap_or("").trim();
    let t = if t.is_empty() { name } else { t };
    for article in ["The", "A", "An"] {
        if let Some(rest) = t.strip_suffix(article).and_then(|r| r.strip_suffix(", ")) { return format!("{article} {rest}") }
        if let Some((a, b)) = t.split_once(&format!(", {article} - ")) { return format!("{article} {a} - {b}") }
    }
    t.to_string()
}

/// A folder's name for a game: what Windows does not allow is replaced.
pub fn safe_name(name: &str) -> String {
    let mut s = String::new();
    for (i, part) in name.split(':').enumerate() {
        if i > 0 { s.truncate(s.trim_end().len()); s += " - "; }
        s += if i > 0 { part.trim_start() } else { part };
    }
    let s: String = s.chars().map(|c| if c < ' ' || "<>\"/\\|?*".contains(c) { '_' } else { c }).take(120).collect();
    let s = s.trim_matches([' ', '.']);
    if s.is_empty() { "Mega Drive game".into() } else { s.into() }
}

/// The console a dump was sold for, from the region tag of its file name; None without one, or with both markets' (the drop tool's
/// console_region). The header's own field is sometimes wrong: Atomic Robo-Kid (Japan) says "U".
fn console_of(name: &str) -> Option<char> {
    const JAPAN: [&str; 4] = ["japan", "j", "jp", "jpn"];
    const OVERSEAS: [&str; 22] = ["usa", "u", "us", "europe", "e", "eu", "world", "w", "brazil", "b", "korea", "k", "australia", "a", "canada", "france", "germany", "spain", "italy", "uk", "sweden", "netherlands"];
    const AMERICA: [&str; 9] = ["usa", "u", "us", "world", "w", "brazil", "b", "canada", "america"];
    let (mut japan, mut overseas, mut america) = (false, false, false);
    for group in name.split('(').skip(1).filter_map(|g| g.split_once(')')).map(|g| g.0.trim().to_lowercase()) {
        for word in group.split(',').map(str::trim) {
            japan |= JAPAN.contains(&word);
            overseas |= OVERSEAS.contains(&word);
            america |= AMERICA.contains(&word);
        }
    }
    // The overseas console is an American one, which a game for Japan and Europe may refuse (Bare Knuckle II).
    if japan && !america { return Some('J') }
    match (japan, overseas) { (true, false) => Some('J'), (false, true) => Some('U'), _ => None }
}

fn has_ext(p: &Path, e: &str) -> bool { p.extension().is_some_and(|x| x.eq_ignore_ascii_case(e)) }
fn is_card(p: &Path) -> bool { CARDS.iter().any(|e| has_ext(p, e)) }
/// Another console's image, and who takes it.
fn other_console(p: &Path) -> Option<&'static str> {
    [("nes", "a NES game"), ("unf", "a NES game"), ("fds", "a Famicom Disk System game"),
     ("pce", "a PC Engine game"), ("sgx", "a SuperGrafx game"),
     ("sfc", "a Super Nintendo game"), ("smc", "a Super Nintendo game"),
     ("32x", "a 32X game, which segagenesisrecomp has no engine for"), ("sms", "a Master System game"), ("gg", "a Game Gear game"), ("sg", "an SG-1000 game"),
     ("gb", "a Game Boy game"), ("gbc", "a Game Boy Color game"), ("gba", "a Game Boy Advance game"), ("n64", "a Nintendo 64 game"), ("z64", "a Nintendo 64 game"),
     ("cue", "a CD game, which is not supported"), ("iso", "a CD game, which is not supported"), ("chd", "a CD game, which is not supported")].into_iter().find(|(e, _)| has_ext(p, e)).map(|x| x.1)
}

/// What dropped or chosen files and folders hold: the games, and what could not be taken (a file, and why).
pub fn find(paths: &[PathBuf], subfolders: bool) -> (Vec<Source>, Vec<(String, String)>) {
    let (mut found, mut bad) = (Vec::new(), Vec::new());
    for p in paths {
        if p.is_dir() { walk(p, subfolders, &mut found, &mut bad) } else { take(p, true, &mut found, &mut bad) }
    }
    (found, bad)
}
fn walk(dir: &Path, deep: bool, found: &mut Vec<Source>, bad: &mut Vec<(String, String)>) {
    let mut list: Vec<_> = match fs::read_dir(dir) {
        Ok(l) => l.flatten().collect(),
        Err(e) => return bad.push((shown(dir), e.to_string())),
    };
    list.sort_by_key(|e| e.file_name().to_string_lossy().to_lowercase());
    // (a port's folder holds its game, and dumps of memory: nothing to make a port of)
    if dir.join(crate::pipeline::GAME).is_file() && list.iter().any(|e| has_ext(&e.path(), "exe")) { return }
    for e in list {
        // (file_type does not follow links: a folder linked into itself is not walked for ever)
        match e.file_type() {
            Ok(t) if t.is_dir() => if deep { walk(&e.path(), deep, found, bad) },
            Ok(_) => take(&e.path(), false, found, bad),
            Err(_) => {}
        }
    }
}
fn shown(p: &Path) -> String { p.file_name().unwrap_or(p.as_os_str()).to_string_lossy().into_owned() }
/// `named`: the user chose this very file, so anything that is no game is worth saying; in a folder, only near misses are.
fn take(p: &Path, named: bool, found: &mut Vec<Source>, bad: &mut Vec<(String, String)>) {
    if is_card(p) {
        // .bin and .md are many things: in a folder, only what begins as a cartridge does counts
        if named || fs::File::open(p).is_ok_and(|f| { let n = f.metadata().map_or(0, |m| m.len()); like_cartridge(f, n) }) { found.push(Source { path: p.into(), member: None }); }
    } else if has_ext(p, "zip") {
        match in_zip(p) {
            Ok(l) if l.is_empty() => if named { bad.push((shown(p), "no Mega Drive cartridge's image in it".into())) },
            Ok(l) => found.extend(l.into_iter().map(|m| Source { path: p.into(), member: Some(m) })),
            Err(e) => bad.push((shown(p), e)),
        }
    } else if has_ext(p, "7z") || has_ext(p, "rar") {
        bad.push((shown(p), "only .zip archives can be read".into()));
    } else if named {
        bad.push((shown(p), other_console(p).unwrap_or("not a .bin, .md, .gen or .smd image, or a .zip").into()));
    }
}
/// Whether an image's first bytes are a cartridge's. An interleaved one begins with the odd bytes ("EA" of "SEGA") after its 512.
fn like_cartridge(f: impl Read, size: u64) -> bool {
    let mut b = Vec::new();
    if f.take(0x2400).read_to_end(&mut b).is_err() { return false }
    let sega = |at: usize| b.get(at..at + 5).is_some_and(|s| s.starts_with(b"SEGA") || s.ends_with(b"SEGA"));
    let odd = |at: usize| b.get(at..at + 2).is_some_and(|s| s == b"EA" || s == b"SG");
    sega(0x100) || size % 16384 == 512 && (sega(0x300) || odd(0x280))
}
fn open_zip(p: &Path) -> Result<zip::ZipArchive<std::io::BufReader<fs::File>>, String> {
    let f = fs::File::open(p).map_err(|e| e.to_string())?;
    zip::ZipArchive::new(std::io::BufReader::new(f)).map_err(|e| format!("cannot read the ZIP: {e}"))
}
fn in_zip(p: &Path) -> Result<Vec<String>, String> {
    let z = open_zip(p)?;
    let mut l: Vec<String> = z.file_names().flatten().filter(|n| is_card(Path::new(&**n))).map(|n| n.into_owned()).collect();
    l.sort();
    keep_cartridges(z, l)
}
/// A file of a ZIP that cannot be read stays: reading it says why.
fn keep_cartridges(mut z: zip::ZipArchive<impl Read + Seek>, l: Vec<String>) -> Result<Vec<String>, String> {
    Ok(l.into_iter().filter(|n| z.by_name(n).map_or(true, |f| { let size = f.size(); like_cartridge(f, size) })).collect())
}

pub fn read(s: &Source) -> Result<Image, String> {
    let mut data = Vec::new();
    let r: Result<u64, String> = match &s.member {
        None => fs::File::open(&s.path).and_then(|f| f.take(MAX_IMAGE + 1).read_to_end(&mut data)).map(|n| n as u64).map_err(|e| format!("Cannot read {}: {e}", s.path.display())),
        Some(m) => open_zip(&s.path).and_then(|mut z| {
            let f = z.by_name(m).map_err(|e| format!("Cannot read {m} in the ZIP: {e}"))?;
            f.take(MAX_IMAGE + 1).read_to_end(&mut data).map(|n| n as u64).map_err(|e| format!("Cannot read {m} in the ZIP: {e}"))
        }),
    };
    if r? > MAX_IMAGE { return Err("Too large for a Mega Drive cartridge.".into()) }
    let interleaved = s.member.as_deref().map_or_else(|| has_ext(&s.path, "smd"), |m| has_ext(Path::new(m), "smd"));
    parse(data, &s.name(), interleaved)
}

/// A copier's order: 16 KB blocks with the odd bytes in the first half and the even ones in the second.
fn deinterleave(body: &[u8]) -> Result<Vec<u8>, String> {
    if body.is_empty() || body.len() % 16384 != 0 { return Err("An .smd image that is not a whole number of 16 KB blocks: cut short, or not one.".into()) }
    Ok(body.chunks(16384).flat_map(|b| (0..8192).flat_map(|i| [b[8192 + i], b[i]])).collect())
}

/// `name`: the file's, without its extension; `smd`: its extension says the order.
pub fn parse(mut data: Vec<u8>, name: &str, smd: bool) -> Result<Image, String> {
    let sega = |d: &[u8], at: usize| d.get(at..at + 5).is_some_and(|s| s.starts_with(b"SEGA") || s.ends_with(b"SEGA"));
    let copied = data.len() % 16384 == 512;
    let form = if copied && sega(&data, 0x300) { Form::Headed } else if !sega(&data, 0x100) && (smd || copied) { Form::Interleaved } else { Form::Plain };
    match form {
        Form::Plain => {}
        Form::Headed => { data.drain(..512); }
        Form::Interleaved => data = deinterleave(if copied { &data[512..] } else { &data })?,
    }
    if !sega(&data, 0x100) || data.len() < 0x400 { return Err("No \"SEGA\" at $100: not a Mega Drive cartridge's image.".into()) }
    let text = |a: usize, b: usize| data[a..b].iter().filter(|c| (0x20..0x7F).contains(*c)).map(|&c| c as char).collect::<String>().split_whitespace().collect::<Vec<_>>().join(" ");
    let system = text(0x100, 0x110);
    if system.contains("32X") { return Err("It is a 32X game, which segagenesisrecomp has no engine for.".into()) }
    if data.len() > MAX_ROM {
        return Err(format!("It has {} KB, and more than 4096 KB takes a bank mapper (as in Super Street Fighter II), which segagenesisrecomp has no engine for.", data.len() / 1024));
    }
    let image = Image { title: title_of(name), serial: text(0x180, 0x18E), region: text(0x1F0, 0x200), console: console_of(name), form, crc32: crc32(&data), data };
    let entry = image.vector(1);
    if entry & 1 == 1 || !(0x200..image.data.len() as u32).contains(&entry) { return Err(format!("Its first instruction would be at ${entry:06X}, which is not in the cartridge: a damaged dump, or one with hardware that is not known.")) }
    Ok(image)
}

fn crc32(data: &[u8]) -> u32 {
    let table: Vec<u32> = (0..256u32).map(|n| (0..8).fold(n, |c, _| if c & 1 == 1 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 })).collect();
    !data.iter().fold(!0, |c, b| table[((c ^ *b as u32) & 255) as usize] ^ (c >> 8))
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use std::io::Write;

    /// A cartridge with a proper header that stays at  bra.s *.
    pub fn image(size: usize, system: &str, region: &str) -> Vec<u8> {
        let mut d = vec![0xFF; size];
        d[..4].copy_from_slice(&0xFF_FE00u32.to_be_bytes());
        for v in 1..64 { d[v * 4..v * 4 + 4].copy_from_slice(&0x200u32.to_be_bytes()); }
        d[0x100..0x200].fill(b' ');
        d[0x100..0x100 + system.len()].copy_from_slice(system.as_bytes());
        d[0x180..0x18E].copy_from_slice(b"GM 00001009-00");
        d[0x1F0..0x1F0 + region.len()].copy_from_slice(region.as_bytes());
        d[0x200..0x202].copy_from_slice(&[0x60, 0xFE]);
        d
    }
    fn interleave(d: &[u8]) -> Vec<u8> {
        d.chunks(16384).flat_map(|b| (0..8192).map(|i| b[2 * i + 1]).chain((0..8192).map(|i| b[2 * i])).collect::<Vec<u8>>()).collect()
    }
    #[test]
    fn names() {
        assert_eq!(title_of("Revenge of Shinobi, The (USA, Europe)"), "The Revenge of Shinobi");
        assert_eq!(title_of("Story of Thor, The - Hikari o Tsugumono (Japan)"), "The Story of Thor - Hikari o Tsugumono");
        assert_eq!(title_of("(untitled)"), "(untitled)");
        assert_eq!(safe_name("Earth Defense ~ Earth Defend, The (USA)"), "Earth Defense ~ Earth Defend, The (USA)");
        assert_eq!(safe_name("What? Now*."), "What_ Now_");
        assert_eq!((safe_name("..."), safe_name("..\\evil")), ("Mega Drive game".into(), "_evil".into()));
        for (name, want) in [("A (Japan)", Some('J')), ("A (USA, Europe) (Rev A)", Some('U')), ("A (Japan, USA)", None), ("A (Japan) (En)", Some('J')), ("A", None), ("A (Unl)", None), ("A (USA, Asia) (Unl)", Some('U'))] {
            assert_eq!(console_of(name), want, "{name}");
        }
    }
    #[test]
    fn cartridges() {
        let d = image(0x2_0000, "SEGA MEGA DRIVE", "JUE");
        let i = parse(d.clone(), "Alpha (Japan)", false).unwrap();
        assert_eq!((i.title.as_str(), i.serial.as_str(), i.region.as_str(), i.console, i.form, i.vector(1)), ("Alpha", "GM 00001009-00", "JUE", Some('J'), Form::Plain, 0x200));
        for (bytes, smd, form) in [([vec![0; 512], d.clone()].concat(), false, Form::Headed), ([vec![0; 512], interleave(&d)].concat(), true, Form::Interleaved),
                                   ([vec![0; 512], interleave(&d)].concat(), false, Form::Interleaved), (interleave(&d), true, Form::Interleaved), (d.clone(), true, Form::Plain)] {
            let i = parse(bytes, "x", smd).unwrap();
            assert!(i.form == form && i.data == d, "{form:?}");
        }
        assert!(parse(image(0x2_0000, " SEGA GENESIS", "U"), "x", false).is_ok()); // (a few begin a byte late)
        let no = |d: Vec<u8>| parse(d, "x", false).unwrap_err();
        assert!(no(image(0x2_0000, "SEGA 32X", "U")).contains("32X"));
        assert!(no(image(0x50_0000, "SEGA MEGA DRIVE", "U")).contains("mapper"));
        for bad in [vec![], vec![0; 100], vec![0; 512], vec![0; 0x2_0000], vec![0xFF; 0x2_0200]] { no(bad); }
        let mut lost = image(0x2_0000, "SEGA MEGA DRIVE", "U");
        lost[4..8].copy_from_slice(&0x90_0000u32.to_be_bytes());
        assert!(no(lost).contains("first instruction"));
        assert!(parse(vec![0; 700], "x", true).is_err());
        assert!(parse(image(0x2_0000, "SEGA MEGA DRIVE", "E"), "x", false).unwrap().pal());
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
    }
    #[test]
    fn folders_and_zips() {
        let root = std::env::temp_dir().join(format!("nm-roms-{}", std::process::id()));
        for d in ["sub", "port"] { fs::create_dir_all(root.join(d)).unwrap(); }
        let game = image(0x1_0000, "SEGA GENESIS", "U");
        for f in ["b.bin", "A.GEN", "sub/c.md", "port/rom.bin"] { fs::write(root.join(f), &game).unwrap(); }
        fs::write(root.join("d.smd"), [vec![0; 512], interleave(&game)].concat()).unwrap();
        for f in ["README.md", "track01.bin", "old.7z", "port/GenesisPort.exe", "mario.nes"] { fs::write(root.join(f), b"x").unwrap(); }
        let mut z = zip::ZipWriter::new(fs::File::create(root.join("two.zip")).unwrap());
        for n in ["One (USA).bin", "dir/Two (USA).md"] {
            z.start_file(n, zip::write::SimpleFileOptions::default()).unwrap();
            z.write_all(&game).unwrap();
        }
        z.start_file("readme.md", zip::write::SimpleFileOptions::default()).unwrap();
        z.write_all(b"text").unwrap();
        z.finish().unwrap();
        let (found, bad) = find(&[root.clone()], true);
        let mut names: Vec<_> = found.iter().map(Source::name).collect();
        names.sort();
        assert_eq!(names, ["A", "One (USA)", "Two (USA)", "b", "c", "d"]);
        assert_eq!(bad.len(), 1);
        assert!(find(&[root.join("mario.nes")], true).1[0].1.contains("a NES game"));
        assert_eq!(find(&[root.join("track01.bin")], true).0.len(), 1); // (chosen by name: reading it says what is wrong)
        assert_eq!(find(&[root.clone()], false).0.len(), 5);
        for (name, title) in [("Two (USA)", "Two"), ("d", "d")] { assert_eq!(read(found.iter().find(|s| s.name() == name).unwrap()).unwrap().title, title); }
        fs::remove_dir_all(root).unwrap();
    }
}
