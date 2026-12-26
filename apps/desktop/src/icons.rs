use std::{
    collections::HashMap,
    path::Path,
    sync::{Mutex as StdMutex, OnceLock},
};

use iced::{
    Color, Element, Length, Theme,
    border::Border,
    widget::{button, container},
};

use crate::{CatalogEntry, Message};

fn cached_svg_handle(key: &str, create: impl FnOnce() -> Vec<u8>) -> iced::widget::svg::Handle {
    static CACHE: OnceLock<StdMutex<HashMap<String, iced::widget::svg::Handle>>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| StdMutex::new(HashMap::new()));
    let mut cache = cache
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if let Some(handle) = cache.get(key) {
        return handle.clone();
    }
    let handle = iced::widget::svg::Handle::from_memory(create());
    cache.insert(key.to_owned(), handle.clone());
    handle
}

pub(crate) fn color_icon(kind: &str, size: f32) -> Element<'static, Message> {
    let bytes: &'static [u8] = match kind {
        "all" => include_bytes!("../../../assets/cloud-color/all-files.svg"),
        "recent" => include_bytes!("../../../assets/cloud-color/recents.svg"),
        "favorite" | "star" => include_bytes!("../../../assets/cloud-color/favorites.svg"),
        "images" => include_bytes!("../../../assets/cloud-color/images.svg"),
        "documents" => include_bytes!("../../../assets/cloud-color/documents.svg"),
        "media" => include_bytes!("../../../assets/cloud-color/media.svg"),
        "duplicates" => include_bytes!("../../../assets/cloud-color/duplicates.svg"),
        "trash" => include_bytes!("../../../assets/cloud-color/trash.svg"),
        "folder" => include_bytes!("../../../assets/cloud-color/folder.svg"),
        "search" => include_bytes!("../../../assets/cloud-color/search.svg"),
        "refresh" => include_bytes!("../../../assets/cloud-color/refresh.svg"),
        "upload" => include_bytes!("../../../assets/cloud-color/upload.svg"),
        _ => include_bytes!("../../../assets/cloud-color/folder.svg"),
    };
    let handle = cached_svg_handle(&format!("cloud-color:{kind}"), || bytes.to_vec());

    iced::widget::svg(handle)
        .width(Length::Fixed(size))
        .height(Length::Fixed(size))
        .into()
}

pub(crate) fn file_icon(entry: &CatalogEntry, size: f32) -> Element<'static, Message> {
    let extension = Path::new(&entry.name)
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();

    let (start, end, label, artwork) = if entry.is_directory {
        (
            "#83D4FF",
            "#367FE8",
            "FOLDER",
            r##"<path d="M11 23h9l5 5h16c2 0 4 2 4 4v15c0 2-2 4-4 4H12c-2 0-4-2-4-4V27c0-2 1-4 3-4Z" fill="#FFFFFF" opacity=".98"/><path d="M8 32h38l-4 17H12c-2 0-4-2-4-4V32Z" fill="#DCEEFF"/><path d="M15 37h23" stroke="#76BFFF" stroke-width="2.5" stroke-linecap="round"/>"##,
        )
    } else {
        match extension.as_str() {
            "pdf" => (
                "#FDA4AF",
                "#E11D48",
                "PDF",
                r##"<path d="M20 13h17l9 9v29H20V13Z" fill="#FFFFFF"/><path d="M37 13v10h9" fill="#DCEEFF"/><path d="M25 32h16M25 38h13M25 44h10" stroke="#E11D48" stroke-width="2.6" stroke-linecap="round"/>"##,
            ),
            "png" | "jpg" | "jpeg" | "webp" | "gif" | "svg" | "bmp" | "heic" => (
                "#A7F3D0",
                "#059669",
                "IMAGE",
                r##"<rect x="16" y="15" width="32" height="32" rx="6" fill="#FFFFFF"/><circle cx="39" cy="24" r="4" fill="#34D399"/><path d="m19 42 10-11 7 7 5-5 6 9H19Z" fill="#86EFAC"/>"##,
            ),
            "mp4" | "mov" | "mkv" | "webm" | "avi" => (
                "#C4B5FD",
                "#7C3AED",
                "VIDEO",
                r##"<rect x="15" y="17" width="34" height="29" rx="6" fill="#FFFFFF"/><path d="m28 23 14 8.5L28 40V23Z" fill="#7C3AED"/><path d="M18 20h5M18 42h5M42 20h4M42 42h4" stroke="#DDD6FE" stroke-width="2" stroke-linecap="round"/>"##,
            ),
            "mp3" | "wav" | "flac" | "aac" | "ogg" | "m4a" => (
                "#FDBA74",
                "#EA580C",
                "AUDIO",
                r##"<path d="M31 17v22.5a6.5 6.5 0 1 1-4-6V23l19-4v17.5a6.5 6.5 0 1 1-4-6V17l-11 2Z" fill="#FFFFFF"/><path d="M34 24v4M38 22v7M42 21v8" stroke="#EA580C" stroke-width="2" stroke-linecap="round"/>"##,
            ),
            "zip" | "7z" | "rar" | "tar" | "gz" => (
                "#FDE68A",
                "#D97706",
                "ARCHIVE",
                r##"<path d="M22 14h20v36H22z" fill="#FFFFFF"/><path d="M30 14v5h4v5h-4v5h4v5h-4v5h4v5h-4v6" stroke="#D97706" stroke-width="3" stroke-linejoin="round"/><path d="M25 19h3M39 19h2" stroke="#A1CFFF" stroke-width="2" stroke-linecap="round"/>"##,
            ),
            "rs" | "py" | "js" | "ts" | "go" | "toml" | "json" | "html" | "css" | "yaml"
            | "yml" => (
                "#C7D2FE",
                "#4F46E5",
                "CODE",
                r##"<path d="m28 22-10 10 10 10M38 22l10 10-10 10M35 18l-6 28" fill="none" stroke="#FFFFFF" stroke-width="4" stroke-linecap="round" stroke-linejoin="round"/>"##,
            ),
            "csv" | "xls" | "xlsx" | "ods" => (
                "#86EFAC",
                "#16A34A",
                "SHEET",
                r##"<rect x="17" y="15" width="31" height="34" rx="4" fill="#FFFFFF"/><path d="M17 26h31M17 37h31M28 26v23M38 26v23" stroke="#16A34A" stroke-width="2"/>"##,
            ),
            "md" | "txt" | "doc" | "docx" | "rtf" | "odt" => (
                "#BAE6FD",
                "#0284C7",
                "DOC",
                r##"<path d="M21 13h17l9 9v27H21V13Z" fill="#FFFFFF"/><path d="M38 13v10h9" fill="#DCEEFF"/><path d="M26 31h15M26 37h15M26 43h11" stroke="#0284C7" stroke-width="2.5" stroke-linecap="round"/>"##,
            ),
            _ => (
                "#CBD5E1",
                "#64748B",
                "FILE",
                r##"<path d="M21 13h17l9 9v27H21V13Z" fill="#FFFFFF"/><path d="M38 13v10h9" fill="#E4F0FC"/><path d="M26 33h14M26 39h10" stroke="#64748B" stroke-width="2.5" stroke-linecap="round"/>"##,
            ),
        }
    };

    let cache_key = format!("file:{label}:{start}:{end}");
    let handle = cached_svg_handle(&cache_key, || {
        format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="64" height="64" viewBox="0 0 64 64"><defs><linearGradient id="g" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="{start}"/><stop offset="1" stop-color="{end}"/></linearGradient><linearGradient id="gloss" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#FFFFFF" stop-opacity=".3"/><stop offset="1" stop-color="#FFFFFF" stop-opacity="0"/></linearGradient></defs><rect x="1" y="1" width="62" height="62" rx="17" fill="url(#g)"/><path d="M18 2h28c9 0 16 7 16 16v3H2v-3C2 9 9 2 18 2Z" fill="url(#gloss)"/>{artwork}<text x="32" y="58" text-anchor="middle" font-family="Inter,Segoe UI,sans-serif" font-size="5.8" font-weight="700" letter-spacing=".5" fill="#FFFFFF" opacity=".9">{label}</text></svg>"##
        )
        .into_bytes()
    });

    iced::widget::svg(handle)
        .width(Length::Fixed(size))
        .height(Length::Fixed(size))
        .into()
}

pub(crate) fn card_style(_: &Theme) -> container::Style {
    container::Style::default().background(Color::WHITE).border(
        Border::default()
            .color(Color::from_rgb8(231, 237, 245))
            .width(1.0)
            .rounded(16.0),
    )
}

pub(crate) fn row_style(_: &Theme) -> container::Style {
    container::Style::default().background(Color::WHITE).border(
        Border::default()
            .color(Color::from_rgb8(239, 243, 248))
            .width(0.7)
            .rounded(11.0),
    )
}

