//! Interface language (English / Arabic).
//!
//! egui draws text strictly left to right and without Arabic letter joining, so Arabic
//! interface strings are converted here into joined presentation forms in visual order.
//! Song titles and other user text keep using the native Windows shaper in `text.rs`.
use eframe::egui;
use std::{cell::RefCell, collections::HashMap, sync::atomic::{AtomicBool, Ordering}};

static ARABIC: AtomicBool = AtomicBool::new(false);

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Language { #[default] English, Arabic }
impl Language {
    pub fn label(self) -> &'static str { match self { Language::English => "English", Language::Arabic => "العربية" } }
    /// Arabic when Windows itself is shown in Arabic; English otherwise.
    pub fn system() -> Self {
        let id = unsafe { windows::Win32::Globalization::GetUserDefaultUILanguage() };
        if id & 0x3ff == 0x01 { Language::Arabic } else { Language::English }
    }
}

pub fn set(language: Language) { ARABIC.store(language == Language::Arabic, Ordering::Relaxed); }
pub fn arabic() -> bool { ARABIC.load(Ordering::Relaxed) }

thread_local! { static CACHE: RefCell<HashMap<String, String>> = RefCell::new(HashMap::new()); }

fn lookup(english: &str) -> Option<&'static str> {
    static INDEX: std::sync::OnceLock<HashMap<&'static str, &'static str>> = std::sync::OnceLock::new();
    INDEX.get_or_init(|| crate::i18n_ar::AR.iter().copied().collect()).get(english).copied()
}

/// Translate a fixed interface string. Unknown strings stay in English.
pub fn t(english: &str) -> String {
    if !arabic() { return english.to_owned(); }
    CACHE.with(|cache| {
        if let Some(done) = cache.borrow().get(english) { return done.clone(); }
        let done = lookup(english).map(visual).unwrap_or_else(|| english.to_owned());
        let mut cache = cache.borrow_mut();
        if cache.len() > 4096 { cache.clear(); }
        cache.insert(english.to_owned(), done.clone());
        done
    })
}

/// Translate for native Windows text (menus, taskbar tips): logical order, Windows shapes it.
pub fn plain(english: &str) -> String {
    if arabic() { lookup(english).unwrap_or(english).to_owned() } else { english.to_owned() }
}

/// Translate a template with `{}` placeholders, then fill them in order.
pub fn tf(english: &str, args: &[&dyn std::fmt::Display]) -> String {
    let template = if arabic() { lookup(english).unwrap_or(english) } else { english };
    let mut out = String::new();
    let mut rest = template;
    for arg in args {
        let Some((head, tail)) = rest.split_once("{}") else { break };
        out.push_str(head); out.push_str(&arg.to_string()); rest = tail;
    }
    out.push_str(rest);
    if arabic() { visual(&out) } else { out }
}

/// Translate a message that may carry a dynamic tail (an error from Windows, a file name).
pub fn message(text: &str) -> String {
    if !arabic() { return text.to_owned(); }
    if lookup(text).is_some() { return t(text); }
    for (english, arabic) in crate::i18n_ar::PREFIXES {
        if let Some(rest) = text.strip_prefix(english) { return visual(&format!("{arabic}{rest}")); }
    }
    text.to_owned()
}

/// A row of controls that runs right to left in Arabic.
pub fn row<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> egui::InnerResponse<R> {
    if arabic() && measured(ui) {
        // One row high, full width, filled from the right.
        let size = egui::vec2(ui.available_width(), ui.spacing().interact_size.y);
        ui.allocate_ui_with_layout(size, egui::Layout::right_to_left(egui::Align::Center), add)
    } else { ui.horizontal(add) }
}
/// A taller row (for a picture beside its buttons), top-aligned, right to left in Arabic.
pub fn tall_row<R>(ui: &mut egui::Ui, height: f32, add: impl FnOnce(&mut egui::Ui) -> R) -> egui::InnerResponse<R> {
    if arabic() && measured(ui) {
        let size = egui::vec2(ui.available_width(), height);
        ui.allocate_ui_with_layout(size, egui::Layout::right_to_left(egui::Align::Min), add)
    } else { ui.horizontal_top(add) }
}
/// A column of controls, right-aligned in Arabic.
pub fn column<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> egui::InnerResponse<R> {
    if arabic() && measured(ui) { ui.with_layout(egui::Layout::top_down(egui::Align::Max), add) } else { ui.vertical(add) }
}
/// A window body whose controls line up on the right in Arabic.
pub fn body<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    if arabic() && measured(ui) { ui.with_layout(egui::Layout::top_down(egui::Align::Max), add).inner } else { add(ui) }
}
/// Right-aligned layouts need a known width. While a window first measures its content the
/// width is open-ended, so that one pass is laid out left to right.
fn measured(ui: &egui::Ui) -> bool { !ui.is_sizing_pass() && ui.available_width().is_finite() && ui.available_width() < 10_000. }

// ---------------------------------------------------------------------------------------------
// Arabic shaping (logical order -> joined presentation forms) and visual reordering.

/// (letter, isolated, final, initial, medial); 0 means the letter never joins forward.
const FORMS: &[(char, u32, u32, u32, u32)] = &[
    ('\u{621}', 0xFE80, 0, 0, 0), ('\u{622}', 0xFE81, 0xFE82, 0, 0), ('\u{623}', 0xFE83, 0xFE84, 0, 0),
    ('\u{624}', 0xFE85, 0xFE86, 0, 0), ('\u{625}', 0xFE87, 0xFE88, 0, 0), ('\u{626}', 0xFE89, 0xFE8A, 0xFE8B, 0xFE8C),
    ('\u{627}', 0xFE8D, 0xFE8E, 0, 0), ('\u{628}', 0xFE8F, 0xFE90, 0xFE91, 0xFE92), ('\u{629}', 0xFE93, 0xFE94, 0, 0),
    ('\u{62A}', 0xFE95, 0xFE96, 0xFE97, 0xFE98), ('\u{62B}', 0xFE99, 0xFE9A, 0xFE9B, 0xFE9C), ('\u{62C}', 0xFE9D, 0xFE9E, 0xFE9F, 0xFEA0),
    ('\u{62D}', 0xFEA1, 0xFEA2, 0xFEA3, 0xFEA4), ('\u{62E}', 0xFEA5, 0xFEA6, 0xFEA7, 0xFEA8), ('\u{62F}', 0xFEA9, 0xFEAA, 0, 0),
    ('\u{630}', 0xFEAB, 0xFEAC, 0, 0), ('\u{631}', 0xFEAD, 0xFEAE, 0, 0), ('\u{632}', 0xFEAF, 0xFEB0, 0, 0),
    ('\u{633}', 0xFEB1, 0xFEB2, 0xFEB3, 0xFEB4), ('\u{634}', 0xFEB5, 0xFEB6, 0xFEB7, 0xFEB8), ('\u{635}', 0xFEB9, 0xFEBA, 0xFEBB, 0xFEBC),
    ('\u{636}', 0xFEBD, 0xFEBE, 0xFEBF, 0xFEC0), ('\u{637}', 0xFEC1, 0xFEC2, 0xFEC3, 0xFEC4), ('\u{638}', 0xFEC5, 0xFEC6, 0xFEC7, 0xFEC8),
    ('\u{639}', 0xFEC9, 0xFECA, 0xFECB, 0xFECC), ('\u{63A}', 0xFECD, 0xFECE, 0xFECF, 0xFED0), ('\u{640}', 0x640, 0x640, 0x640, 0x640),
    ('\u{641}', 0xFED1, 0xFED2, 0xFED3, 0xFED4), ('\u{642}', 0xFED5, 0xFED6, 0xFED7, 0xFED8), ('\u{643}', 0xFED9, 0xFEDA, 0xFEDB, 0xFEDC),
    ('\u{644}', 0xFEDD, 0xFEDE, 0xFEDF, 0xFEE0), ('\u{645}', 0xFEE1, 0xFEE2, 0xFEE3, 0xFEE4), ('\u{646}', 0xFEE5, 0xFEE6, 0xFEE7, 0xFEE8),
    ('\u{647}', 0xFEE9, 0xFEEA, 0xFEEB, 0xFEEC), ('\u{648}', 0xFEED, 0xFEEE, 0, 0), ('\u{649}', 0xFEEF, 0xFEF0, 0, 0),
    ('\u{64A}', 0xFEF1, 0xFEF2, 0xFEF3, 0xFEF4),
];
fn forms(c: char) -> Option<(u32, u32, u32, u32)> { FORMS.iter().find(|f| f.0 == c).map(|f| (f.1, f.2, f.3, f.4)) }
fn transparent(c: char) -> bool { matches!(c as u32, 0x610..=0x61A | 0x64B..=0x65F | 0x670 | 0x6D6..=0x6ED) }
fn joins_back(c: char) -> bool { forms(c).is_some_and(|f| f.1 != 0) }
fn joins_forward(c: char) -> bool { forms(c).is_some_and(|f| f.2 != 0) }
fn lam_alef(alef: char) -> Option<(u32, u32)> {
    match alef { '\u{622}' => Some((0xFEF5, 0xFEF6)), '\u{623}' => Some((0xFEF7, 0xFEF8)), '\u{625}' => Some((0xFEF9, 0xFEFA)), '\u{627}' => Some((0xFEFB, 0xFEFC)), _ => None }
}

/// Join Arabic letters into presentation forms. The result is still in logical order.
pub fn shape(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let neighbour = |mut i: isize, step: isize| -> Option<char> {
        loop { i += step; if i < 0 || i as usize >= chars.len() { return None; } let c = chars[i as usize]; if !transparent(c) { return Some(c); } }
    };
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        let Some(f) = forms(c) else { out.push(c); i += 1; continue };
        let back = neighbour(i as isize, -1).is_some_and(joins_forward) && joins_back(c);
        if c == '\u{644}' {
            if let Some(next) = neighbour(i as isize, 1) {
                if let Some((iso, fin)) = lam_alef(next) {
                    out.push(char::from_u32(if back { fin } else { iso }).unwrap());
                    // Keep vowel marks that sat between lam and alef, then skip the alef.
                    i += 1;
                    while i < chars.len() && transparent(chars[i]) { out.push(chars[i]); i += 1; }
                    i += 1;
                    continue;
                }
            }
        }
        let forward = joins_forward(c) && neighbour(i as isize, 1).is_some_and(joins_back);
        let code = match (back, forward) { (false, false) => f.0, (true, false) => f.1, (false, true) => f.2, (true, true) => f.3 };
        out.push(char::from_u32(code).unwrap_or(c));
        i += 1;
    }
    out
}

#[derive(Clone, Copy, PartialEq)]
enum Dir { L, R, N }
fn class(c: char) -> Dir {
    let u = c as u32;
    if matches!(u, 0x590..=0x8FF | 0xFB1D..=0xFDFF | 0xFE70..=0xFEFF) { Dir::R }
    else if c.is_alphanumeric() { Dir::L } else { Dir::N }
}
fn mirror(c: char) -> char { match c { '(' => ')', ')' => '(', '[' => ']', ']' => '[', '<' => '>', '>' => '<', '{' => '}', '}' => '{', '«' => '»', '»' => '«', _ => c } }

/// Shape Arabic and reorder one paragraph per line into the left-to-right visual order egui draws.
pub fn visual(text: &str) -> String {
    text.split('\n').map(visual_line).collect::<Vec<_>>().join("\n")
}
fn visual_line(line: &str) -> String {
    let shaped = shape(line);
    let chars: Vec<char> = shaped.chars().collect();
    if !chars.iter().any(|c| class(*c) == Dir::R) { return shaped; }
    let base = chars.iter().map(|c| class(*c)).find(|d| *d != Dir::N).unwrap_or(Dir::R);
    let mut strong: Vec<Dir> = chars.iter().map(|c| class(*c)).collect();
    // Brackets take the direction of what they enclose when that is only one direction, so
    // "(Speaker (Realtek) Audio)" stays intact inside Arabic text.
    let mut open = Vec::new();
    for i in 0..chars.len() {
        match chars[i] {
            '(' | '[' | '{' => open.push(i),
            ')' | ']' | '}' => if let Some(start) = open.pop() {
                let inside: Vec<Dir> = strong[start + 1..i].iter().copied().filter(|d| *d != Dir::N).collect();
                if let Some(first) = inside.first().copied() { if inside.iter().all(|d| *d == first) { strong[start] = first; strong[i] = first; } }
            },
            _ => {}
        }
    }
    let mut resolved = strong.clone();
    for i in 0..chars.len() {
        if strong[i] != Dir::N { continue; }
        let before = strong[..i].iter().rev().find(|d| **d != Dir::N).copied();
        let after = strong[i + 1..].iter().find(|d| **d != Dir::N).copied();
        resolved[i] = if before.is_some() && before == after { before.unwrap() } else { base };
    }
    let mut runs: Vec<(Dir, Vec<char>)> = Vec::new();
    for (c, d) in chars.into_iter().zip(resolved) {
        match runs.last_mut() { Some((dir, run)) if *dir == d => run.push(c), _ => runs.push((d, vec![c])) }
    }
    if base == Dir::R { runs.reverse(); }
    runs.into_iter().map(|(d, run)| if d == Dir::R { run.into_iter().rev().map(mirror).collect::<String>() } else { run.into_iter().collect() }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn arabic_letters_join_and_read_right_to_left() {
        // "سلام": seen initial, lam-alef final ligature, final meem; drawn right to left.
        assert_eq!(shape("سلام"), "\u{FEB3}\u{FEFC}\u{FEE1}");
        assert_eq!(visual("سلام"), "\u{FEE1}\u{FEFC}\u{FEB3}");
        // Numbers and Latin words keep their own order inside Arabic text.
        let mixed = visual("الصوت 50%");
        assert!(mixed.starts_with("50%") || mixed.starts_with("%50") || mixed.contains("50"));
        assert!(visual("افتح EQ الآن").contains("EQ"));
        assert_eq!(visual("Play"), "Play");
        assert_eq!(visual("(مرحبا)").chars().next(), Some('('));
        assert!(visual("افتراضي Windows (Speaker (Realtek(R) Audio))").starts_with("Windows (Speaker (Realtek(R) Audio))"));
    }
    #[test]
    fn every_translation_has_arabic_and_matching_placeholders() {
        let mut seen = std::collections::HashSet::new();
        for (en, ar) in crate::i18n_ar::AR {
            assert!(seen.insert(*en), "duplicate translation key: {en}");
            assert!(ar.chars().any(|c| ('\u{600}'..='\u{6ff}').contains(&c)), "not Arabic: {en}");
            assert_eq!(en.matches("{}").count(), ar.matches("{}").count(), "placeholders differ: {en}");
            assert!(!visual(ar).chars().any(|c| ('\u{621}'..='\u{64a}').contains(&c)), "unshaped letter left in: {ar}");
        }
    }
    #[test]
    fn every_marked_interface_string_is_translated() {
        let sources = [include_str!("main.rs"), include_str!("features.rs"), include_str!("tray.rs"), include_str!("taskbar.rs"), include_str!("collection_ui.rs")];
        let mut missing = Vec::new();
        for source in sources {
            for (i, _) in source.match_indices("(\"") {
                let before = &source[..i];
                let name_start = before.rfind(|c: char| !(c.is_alphanumeric() || c == '_')).map(|n| n + 1).unwrap_or(0);
                if !["t", "tf", "plain", "menu_item(ui, "].contains(&&before[name_start..]) { continue; }
                let rest = &source[i + 2..];
                let Some(end) = rest.find("\"") else { continue };
                let key = rest[..end].replace("\\n", "\n");
                if lookup(&key).is_none() && key != "A string that is not translated" && key != "Winamp Craft" && !key.starts_with("{}") && key.chars().any(|c| c.is_alphabetic()) { missing.push(key); }
            }
            for (i, _) in source.match_indices("menu_item(ui, \"") {
                let rest = &source[i + 15..];
                let key = &rest[..rest.find('"').unwrap()];
                if lookup(key).is_none() { missing.push(key.to_owned()); }
            }
        }
        assert!(missing.is_empty(), "missing Arabic for: {missing:#?}");
    }
    #[test]
    fn language_switch_and_templates() {
        set(Language::English);
        assert_eq!(tf("Volume: {}%", &[&40]), "Volume: 40%");
        set(Language::Arabic);
        assert_ne!(t("Open music files…"), "Open music files…");
        assert!(tf("Volume: {}%", &[&40]).contains("40"));
        assert_eq!(t("A string that is not translated"), "A string that is not translated");
        assert!(message("Cannot read lyrics: access denied").contains("access denied"));
        set(Language::English);
    }
}
