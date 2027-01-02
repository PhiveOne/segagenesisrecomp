//! PortBox's eight themes, unchanged (its src/theme.rs).
use eframe::egui::Color32;

#[allow(dead_code)]
#[derive(Clone, Copy)]
pub struct Theme {
    pub name: &'static str,
    pub bg: Color32, pub bg2: Color32, pub panel: Color32, pub panel2: Color32, pub line: Color32,
    pub bar_top: Color32, pub bar_bottom: Color32, pub deep: Color32, pub field: Color32,
    pub raise1: Color32, pub raise2: Color32, pub raise3: Color32, pub raise3b: Color32, pub raise4: Color32,
    pub text: Color32, pub text2: Color32, pub text3: Color32, pub accent: Color32, pub accent2: Color32,
}
type C = [u8; 3];
const fn g(v: u8) -> Color32 { Color32::from_rgb(v, v, v) }
fn c(v: C) -> Color32 { Color32::from_rgb(v[0], v[1], v[2]) }
fn mix(a: C, b: C, t: f32) -> C { std::array::from_fn(|i| (a[i] as f32 + (b[i] as f32 - a[i] as f32) * t).round() as u8) }

pub const PORTBOX: Theme = Theme {
    name: "PortBox", bg: g(18), bg2: g(24), panel: g(30), panel2: g(38), line: g(46), bar_top: g(31), bar_bottom: g(26), deep: g(11), field: g(27),
    raise1: g(35), raise2: g(42), raise3: g(51), raise3b: g(58), raise4: g(68), text: g(232), text2: g(163), text3: g(111),
    accent: Color32::from_rgb(118, 185, 0), accent2: Color32::from_rgb(143, 212, 0),
};
// name, accent, accent2, text, text_dim, text_off, panel, card, back_top, back_mid
const P: [(&str, C, C, C, C, C, C, C, C, C); 7] = [
    ("Obsidian", [244, 91, 147], [122, 200, 255], [244, 246, 250], [174, 180, 194], [106, 112, 128], [18, 20, 26], [25, 28, 36], [11, 13, 18], [18, 21, 29]),
    ("Cobalt", [79, 158, 255], [130, 217, 255], [244, 247, 252], [172, 184, 204], [104, 116, 138], [15, 20, 29], [22, 29, 42], [10, 14, 21], [16, 23, 35]),
    ("Emerald", [52, 211, 153], [124, 236, 196], [243, 248, 246], [170, 188, 180], [102, 120, 112], [16, 22, 20], [22, 32, 28], [10, 15, 13], [16, 25, 21]),
    ("Amber", [245, 158, 11], [252, 211, 77], [248, 246, 242], [188, 180, 168], [120, 114, 104], [21, 19, 17], [30, 27, 23], [14, 12, 10], [23, 20, 16]),
    ("Crimson", [239, 68, 68], [252, 165, 165], [246, 246, 248], [180, 180, 188], [112, 112, 120], [18, 18, 21], [26, 26, 32], [11, 11, 14], [20, 18, 22]),
    ("Gold", [250, 204, 21], [254, 240, 138], [248, 247, 240], [190, 187, 170], [122, 118, 102], [23, 22, 15], [32, 31, 21], [15, 15, 10], [24, 23, 15]),
    ("Silver", [203, 213, 225], [241, 245, 249], [245, 246, 248], [181, 187, 197], [118, 124, 136], [24, 25, 28], [33, 34, 38], [15, 16, 18], [20, 21, 24]),
];
pub fn all() -> Vec<Theme> {
    let mut v = vec![PORTBOX];
    for (name, ac, ac2, text, dim, off, panel, card, top, mid) in P {
        let lift = |k| c(mix(panel, text, k));
        v.push(Theme {
            name, bg: c(mid), bg2: c(mix(mid, panel, 0.5)), panel: c(card), panel2: lift(0.07), line: lift(0.1), bar_top: c(mix(card, text, 0.02)),
            bar_bottom: c(panel), deep: c(top), field: c(top), raise1: lift(0.05), raise2: lift(0.08), raise3: lift(0.12), raise3b: lift(0.15),
            raise4: lift(0.22), text: c(text), text2: c(dim), text3: c(off), accent: c(ac), accent2: c(ac2),
        });
    }
    v
}
pub fn by_name(n: &str) -> Theme {
    all().into_iter().find(|t| t.name.eq_ignore_ascii_case(n)).unwrap_or(PORTBOX)
}
pub fn alpha(c: Color32, a: f32) -> Color32 { c.gamma_multiply(a) }
