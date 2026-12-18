//! Uses the operating system's own UI font where one is found, so text looks
//! native and stays readable. egui's bundled fonts remain in every family as
//! a fallback, so a missing file only changes the look.

use std::{fs, path::PathBuf, sync::Arc};

use eframe::egui::{FontData, FontDefinitions, FontFamily};

pub const SEMIBOLD_FAMILY: &str = "semibold";

const REGULAR_FONT: &str = "system-regular";
const SEMIBOLD_FONT: &str = "system-semibold";
const MONOSPACE_FONT: &str = "system-monospace";

struct FontCandidates {
    regular: Vec<PathBuf>,
    semibold: Vec<PathBuf>,
    monospace: Vec<PathBuf>,
}

pub fn definitions() -> FontDefinitions {
    let mut definitions = FontDefinitions::default();
    let candidates = font_candidates();

    if let Some(bytes) = read_first_font(&candidates.regular) {
        install_font(
            &mut definitions,
            REGULAR_FONT,
            bytes,
            FontFamily::Proportional,
        );
    }

    if let Some(bytes) = read_first_font(&candidates.monospace) {
        install_font(
            &mut definitions,
            MONOSPACE_FONT,
            bytes,
            FontFamily::Monospace,
        );
    }

    let mut semibold_chain = definitions
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    if let Some(bytes) = read_first_font(&candidates.semibold) {
        definitions.font_data.insert(
            SEMIBOLD_FONT.to_string(),
            Arc::new(FontData::from_owned(bytes)),
        );
        semibold_chain.insert(0, SEMIBOLD_FONT.to_string());
    }
    definitions
        .families
        .insert(FontFamily::Name(SEMIBOLD_FAMILY.into()), semibold_chain);

    definitions
}

fn install_font(definitions: &mut FontDefinitions, name: &str, bytes: Vec<u8>, family: FontFamily) {
    definitions
        .font_data
        .insert(name.to_string(), Arc::new(FontData::from_owned(bytes)));
    definitions
        .families
        .entry(family)
        .or_default()
        .insert(0, name.to_string());
}

fn read_first_font(paths: &[PathBuf]) -> Option<Vec<u8>> {
    paths.iter().find_map(|path| fs::read(path).ok())
}

#[cfg(target_os = "windows")]
fn font_candidates() -> FontCandidates {
    let windows_dir = std::env::var_os("WINDIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
    let fonts_dir = windows_dir.join("Fonts");

    FontCandidates {
        regular: vec![fonts_dir.join("segoeui.ttf")],
        semibold: vec![fonts_dir.join("seguisb.ttf")],
        monospace: vec![fonts_dir.join("consola.ttf")],
    }
}

#[cfg(target_os = "macos")]
fn font_candidates() -> FontCandidates {
    FontCandidates {
        regular: paths(&["/System/Library/Fonts/Helvetica.ttc"]),
        semibold: Vec::new(),
        monospace: paths(&["/System/Library/Fonts/Menlo.ttc"]),
    }
}

#[cfg(not(any(target_os = "windows", target_os = "macos")))]
fn font_candidates() -> FontCandidates {
    FontCandidates {
        regular: paths(&[
            "/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf",
            "/usr/share/fonts/noto/NotoSans-Regular.ttf",
            "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
            "/usr/share/fonts/TTF/DejaVuSans.ttf",
        ]),
        semibold: paths(&[
            "/usr/share/fonts/truetype/noto/NotoSans-SemiBold.ttf",
            "/usr/share/fonts/noto/NotoSans-SemiBold.ttf",
            "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf",
            "/usr/share/fonts/TTF/DejaVuSans-Bold.ttf",
        ]),
        monospace: paths(&[
            "/usr/share/fonts/truetype/noto/NotoSansMono-Regular.ttf",
            "/usr/share/fonts/noto/NotoSansMono-Regular.ttf",
            "/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf",
            "/usr/share/fonts/TTF/DejaVuSansMono.ttf",
        ]),
    }
}

#[cfg(not(target_os = "windows"))]
fn paths(candidates: &[&str]) -> Vec<PathBuf> {
    candidates.iter().map(PathBuf::from).collect()
}
