//! Windows' own file dialogs, each on a thread, owned by the window.
use std::path::PathBuf;

pub enum Ask { Folder(&'static str), Games(&'static str) }

#[cfg(windows)]
pub fn ask(frame: &eframe::Frame, q: Ask, then: impl FnOnce(Vec<PathBuf>) + Send + 'static) {
    let d = rfd::FileDialog::new().set_parent(frame);
    std::thread::spawn(move || then(match q {
        Ask::Folder(title) => d.set_title(title).pick_folder().into_iter().collect(),
        Ask::Games(title) => d.set_title(title).add_filter("Mega Drive games", &["bin", "md", "gen", "smd", "zip"]).pick_files().unwrap_or_default(),
    }));
}
#[cfg(not(windows))]
pub fn ask(_: &eframe::Frame, _: Ask, _: impl FnOnce(Vec<PathBuf>) + Send + 'static) {}
