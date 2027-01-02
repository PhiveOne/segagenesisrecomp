//! settings.ini, beside the program: made to be edited by hand too. It is read at the start and again whenever it changes.
use crate::machine::Machine;
use crate::pipeline::Discovery;
use crate::queue::Options;
use std::path::{Path, PathBuf};

/// Where the program is; a ports folder written without a drive is meant from here, so the two can be moved together.
pub fn home() -> PathBuf { std::env::current_exe().ok().and_then(|p| p.parent().map(Path::to_path_buf)).unwrap_or_default() }
pub fn file() -> PathBuf { home().join("settings.ini") }
/// The folder offered first.
pub const PORTS: &str = "Ports";

#[derive(Clone, PartialEq, Debug)]
pub struct Saved {
    pub discovery: Discovery,
    /// As written in the file; empty: not chosen yet, so the first games ask for it.
    pub ports: String,
    pub game_exe: bool,
    pub subfolders: bool,
    /// How much of a game is played to find its code, in the game's own seconds.
    pub play_seconds: u32,
    /// Games made at a time; 0: as many as this PC can take.
    pub games_at_once: usize,
    pub theme: String,
}
impl Default for Saved { fn default() -> Saved { Saved { discovery: Discovery::Default, ports: String::new(), game_exe: false, subfolders: true, play_seconds: 60, games_at_once: 0, theme: "PortBox".into() } } }

impl Saved {
    /// The file's settings; the usual ones where it or a line of it is missing.
    pub fn read(path: &Path) -> Result<Saved, String> {
        match std::fs::read(path) {
            Ok(b) => Ok(Saved::parse(&String::from_utf8_lossy(&b))),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Saved::default()),
            Err(e) => Err(format!("Cannot read {}, so the usual settings are used: {e}", path.display())),
        }
    }
    fn parse(text: &str) -> Saved {
        let mut s = Saved::default();
        let mut section = String::new();
        for l in text.trim_start_matches('\u{feff}').lines().map(str::trim) {
            // (only whole lines are comments: a folder's name may hold a ';' or '#')
            if l.is_empty() || l.starts_with([';', '#']) { continue }
            if let Some(n) = l.strip_prefix('[').and_then(|l| l.strip_suffix(']')) { section = n.trim().to_lowercase(); continue }
            let Some((k, v)) = l.split_once('=') else { continue };
            let v = v.trim();
            let on = ["1", "true", "yes", "on"].iter().any(|x| v.eq_ignore_ascii_case(x));
            match (section.as_str(), k.trim().to_lowercase().as_str()) {
                ("discovery", "search") => s.discovery = Discovery::by_name(v),
                ("ports", "folder") => s.ports = v.trim_matches('"').trim().into(),
                ("ports", "name_program_after_game") => s.game_exe = on,
                ("games", "subfolders") => s.subfolders = on,
                ("games", "play_seconds") => if let Ok(n) = v.parse::<u32>() { s.play_seconds = n.clamp(5, 300) },
                ("games", "games_at_once") => s.games_at_once = v.parse().unwrap_or(0),
                ("appearance", "theme") => s.theme = crate::theme::by_name(v).name.into(),
                _ => {}
            }
        }
        s
    }
    fn text(&self) -> String {
        let themes: Vec<&str> = crate::theme::all().iter().map(|t| t.name).collect();
        format!("; NativeMD's settings. Changes made here count at once, also while it is open.\r\n\r\n\
            [discovery]\r\n; How a game's code is found. Default: what a test play runs, and what follows from that.\r\n\
            ; Thorough: that, and a search of the whole image; a bigger program, and a longer build.\r\nsearch = {}\r\n\r\n\
            [ports]\r\n; Where finished ports go, each in a folder of its own: a full path (C:\\Games\\MegaDrive), or one from NativeMD.exe's folder ({PORTS}).\r\n\
            ; Empty: NativeMD asks when games are added.\r\nfolder = {}\r\n\
            ; 0 GenesisPort.exe, the name PortBox knows Genesis ports by; 1 the game's name (Columns.exe)\r\nname_program_after_game = {}\r\n\r\n\
            [games]\r\n; 1 also takes games from the subfolders of a folder\r\nsubfolders = {}\r\n\
            ; Seconds of each game that are played, unseen, to find the code to recompile (5 to 300); more takes longer\r\nplay_seconds = {}\r\n\
            ; Games made at the same time; 0: as many as this PC can take, which is also the most ({} here)\r\ngames_at_once = {}\r\n\r\n\
            [appearance]\r\n; {}\r\ntheme = {}\r\n", self.discovery.name(), self.ports, self.game_exe as u8, self.subfolders as u8, self.play_seconds, Machine::get().games(), self.games_at_once, themes.join(", "), self.theme)
    }
    pub fn write(&self, path: &Path) -> Result<(), String> {
        std::fs::write(path, self.text()).map_err(|e| format!("Cannot save the settings in {}: {e}", path.display()))
    }
    /// The setting as it works on this PC.
    pub fn at_once(&self) -> usize {
        let most = Machine::get().games();
        if self.games_at_once == 0 { most } else { self.games_at_once.min(most) }
    }
    pub fn options(&self) -> Options {
        Options { ports: home().join(if self.ports.is_empty() { PORTS } else { &self.ports }), game_exe: self.game_exe, discovery: self.discovery, subfolders: self.subfolders, play_seconds: self.play_seconds, at_once: self.at_once() }
    }
}
/// The file's modified time and size: another mark means it was edited.
pub fn stamp(path: &Path) -> Option<(std::time::SystemTime, u64)> { std::fs::metadata(path).ok().and_then(|m| Some((m.modified().ok()?, m.len()))) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn settings_file() {
        let s = Saved { discovery: Discovery::Thorough, ports: "D:\\Games; MD #1\\é".into(), game_exe: true, subfolders: false, play_seconds: 120, games_at_once: 3, theme: "Cobalt".into() };
        assert_eq!(Saved::parse(&s.text()), s);
        assert_eq!(Saved::parse(&Saved::default().text()), Saved::default());
        assert_eq!(Saved::parse(""), Saved::default());
        let s = Saved::parse("\u{feff}[Ports]\nFolder=\"E:\\My Ports\"\n[games]\nsubfolders = no\nplay_seconds = 999\n[appearance]\ntheme = nonsense\n");
        assert_eq!((s.ports.as_str(), s.subfolders, s.play_seconds, s.theme.as_str()), ("E:\\My Ports", false, 300, "PortBox"));
        assert_eq!(s.options().ports, PathBuf::from("E:\\My Ports"));
        for (v, want) in [("thorough", Discovery::Thorough), ("THOROUGH", Discovery::Thorough), ("default", Discovery::Default), ("other", Discovery::Default)] {
            assert_eq!(Saved::parse(&format!("[discovery]\nsearch = {v}\n")).options().discovery, want, "{v}");
        }
        let most = Machine::get().games();
        for (v, want) in [("0", most), ("auto", most), ("-2", most), ("1", 1), ("9999", most)] {
            assert_eq!(Saved::parse(&format!("[games]\ngames_at_once = {v}\n")).at_once(), want, "{v}");
        }
        assert_eq!(Saved::default().options().ports, home().join("Ports"));
    }
}
