use std::{
    collections::HashMap,
    env,
    io::Cursor,
    path::{Component, Path, PathBuf},
    sync::{Mutex as StdMutex, OnceLock},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use cloud_catalog::{
    Catalog, CatalogEntry, CatalogListing, CatalogStats, CatalogView, MAX_LIST_ENTRIES,
    default_catalog_path, unix_time_ms,
};
use cloud_storage::{LocalVault, SnapshotEntry};
use iced::{
    Alignment, Color, Element, Length, Task, Theme,
    border::Border,
    widget::{Space, button, column, container, row, rule, scrollable, text, text_input},
};
use rfd::AsyncFileDialog;

fn main() -> iced::Result {
    iced::application(App::boot, App::update, App::view)
        .title(|_: &App| String::from("Cloud"))
        .window_size((1480.0, 920.0))
        .default_font(iced::font::Font::with_name(platform_font_name()))
        .theme(|_: &App| Theme::Light)
        .run()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Section {
    AllFiles,
    Recents,
    Favorites,
    Images,
    Documents,
    Media,
    Duplicates,
    Trash,
}

impl Section {
    fn title(self) -> &'static str {
        match self {
            Self::AllFiles => "All Files",
            Self::Recents => "Recents",
            Self::Favorites => "Favorites",
            Self::Images => "Images",
            Self::Documents => "Documents",
            Self::Media => "Media",
            Self::Duplicates => "Duplicates",
            Self::Trash => "Recently Deleted",
        }
    }

    fn catalog_view(self) -> CatalogView {
        match self {
            Self::AllFiles => CatalogView::All,
            Self::Recents => CatalogView::Recent,
            Self::Favorites => CatalogView::Favorites,
            Self::Images => CatalogView::Images,
            Self::Documents => CatalogView::Documents,
            Self::Media => CatalogView::Media,
            Self::Duplicates => CatalogView::All,
            Self::Trash => CatalogView::All,
        }
    }
}

#[derive(Debug, Clone)]
enum Message {
    FilesLoaded(u64, bool, Result<LoadedData, String>),
    SearchDebounced(u64),
    InitialScan,
    InitialScanFinished(Result<(cloud_catalog::ScanSummary, CatalogStats), String>),
    SectionChanged(Section),
    SearchChanged(String),
    NewFolderNameChanged(String),
    RenameNameChanged(String),
    SelectEntry(String),
    ToggleFavorite(String, bool),
    EnterDirectory(String),
    NavigateTo(PathBuf),
    NavigateRoot,
    NavigateUp,
    Refresh,
    PickFiles,
    FilesPicked(Option<Vec<PathBuf>>),
    ImportFinished(Result<(usize, Vec<String>), String>),
    CreateFolder,
    RenameSelected,
    RequestDelete,
    ConfirmDelete,
    RestoreSelected,
    CreateSnapshot,
    RestoreSnapshot(String),
    SelectionLoaded(String, String, Vec<SnapshotEntry>, Option<Vec<u8>>),
    CancelDelete,
    OperationFinished(Result<String, String>),
}

#[derive(Debug, Clone)]
struct LoadedData {
    listing: CatalogListing,
    stats: CatalogStats,
    scan_summary: Option<u64>,
}

struct App {
    vault_root: PathBuf,
    current_dir: PathBuf,
    catalog: Option<Catalog>,
    listing: CatalogListing,
    stats: CatalogStats,
    section: Section,
    search: String,
    new_folder_name: String,
    rename_name: String,
    selected: Option<String>,
    confirm_delete: bool,
    preview: String,
    thumbnail: Option<iced::widget::image::Handle>,
    snapshots: Vec<SnapshotEntry>,
    loading: bool,
    status: String,
    load_generation: u64,
    search_revision: u64,
    scan_in_progress: bool,
    initial_scan_started: bool,
    initial_scan_pending: bool,
    duplicate_cache: Vec<CatalogEntry>,
    duplicate_cache_truncated: bool,
}

impl App {
    fn boot() -> (Self, Task<Message>) {
        let vault_root = default_vault_root();
        let (catalog, initial_status) = match Catalog::open(default_catalog_path()) {
            Ok(catalog) => (Some(catalog), String::from("Preparing your local drive…")),
            Err(error) => {
                eprintln!("Cloud catalog initialization failed: {error}");
                (
                    None,
                    format!("Could not open local metadata catalog: {error}"),
                )
            }
        };
        let initially_loading = catalog.is_some();

        let app = Self {
            vault_root,
            current_dir: PathBuf::new(),
            catalog,
            listing: CatalogListing {
                entries: Vec::new(),
                truncated: false,
            },
            stats: CatalogStats::default(),
            section: Section::AllFiles,
            search: String::new(),
            new_folder_name: String::new(),
            rename_name: String::new(),
            selected: None,
            confirm_delete: false,
            preview: String::new(),
            thumbnail: None,
            snapshots: Vec::new(),
            loading: initially_loading,
            status: initial_status,
            load_generation: 0,
            search_revision: 0,
            scan_in_progress: false,
            initial_scan_started: false,
            initial_scan_pending: false,
            duplicate_cache: Vec::new(),
            duplicate_cache_truncated: false,
        };
        let mut app = app;
        // Reuse the last committed catalog on startup. Full reconciliation is explicit
        // (Refresh), so opening the app never waits for a complete filesystem walk.
        let task = app.refresh_task(false);
        (app, task)
    }

    fn refresh_task(&mut self, scan: bool) -> Task<Message> {
        if scan && self.scan_in_progress {
            return Task::none();
        }
        if scan {
            self.scan_in_progress = true;
        }
        self.load_generation = self.load_generation.wrapping_add(1);
        let generation = self.load_generation;
        let Some(catalog) = self.catalog.clone() else {
            if scan {
                self.scan_in_progress = false;
            }
            return Task::none();
        };
        if self.section == Section::Trash {
            Task::perform(
                load_trash(catalog, self.vault_root.clone(), self.search.clone(), scan),
                move |result| Message::FilesLoaded(generation, scan, result),
            )
        } else if self.section == Section::Duplicates {
            Task::perform(
                load_duplicates(catalog, self.vault_root.clone(), self.search.clone(), scan),
                move |result| Message::FilesLoaded(generation, scan, result),
            )
        } else {
            Task::perform(
                load_catalog(
                    catalog,
                    self.vault_root.clone(),
                    self.current_dir.clone(),
                    self.search.clone(),
                    self.section,
                    scan,
                ),
                move |result| Message::FilesLoaded(generation, scan, result),
            )
        }
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::FilesLoaded(generation, did_scan, result) => {
                if did_scan {
                    self.scan_in_progress = false;
                }
                if generation != self.load_generation {
                    return Task::none();
                }
                let should_schedule_initial_scan = !self.initial_scan_started && result.is_ok();
                if should_schedule_initial_scan {
                    self.initial_scan_started = true;
                    self.initial_scan_pending = true;
                }
                self.loading = false;
                match result {
                    Ok(data) => {
                        if self.section == Section::Duplicates {
                            self.duplicate_cache = data.listing.entries.clone();
                            self.duplicate_cache_truncated = data.listing.truncated;
                        }
                        self.listing = data.listing;
                        self.stats = data.stats;
                        self.status = match data.scan_summary {
                            Some(count) => format!(
                                "Library updated · {count} items indexed · local vault ready"
                            ),
                            None => format!(
                                "{} items · {} files · local metadata ready",
                                self.listing.entries.len(),
                                self.stats.file_count
                            ),
                        };
                        if self.selected.as_ref().is_some_and(|selected| {
                            !self
                                .listing
                                .entries
                                .iter()
                                .any(|entry| &entry.relative_path == selected)
                        }) {
                            self.selected = None;
                        }
                    }
                    Err(error) => self.status = error,
                }
                if should_schedule_initial_scan {
                    return Task::perform(
                        async {
                            tokio::time::sleep(Duration::from_millis(700)).await;
                        },
                        |_| Message::InitialScan,
                    );
                }
                Task::none()
            }
            Message::InitialScan => {
                if !self.initial_scan_pending || self.scan_in_progress {
                    return Task::none();
                }
                self.initial_scan_pending = false;
                self.scan_in_progress = true;
                self.status = String::from("Updating your local index in the background…");
                let Some(catalog) = self.catalog.clone() else {
                    self.scan_in_progress = false;
                    self.loading = false;
                    return Task::none();
                };
                let root = self.vault_root.clone();
                Task::perform(
                    async move {
                        tokio::task::spawn_blocking(move || {
                            let summary = catalog
                                .scan_root(&root)
                                .map_err(|error| error.to_string())?;
                            let stats = catalog.stats().map_err(|error| error.to_string())?;
                            Ok::<_, String>((summary, stats))
                        })
                        .await
                        .map_err(|error| error.to_string())?
                    },
                    Message::InitialScanFinished,
                )
            }
            Message::InitialScanFinished(result) => {
                self.scan_in_progress = false;
                self.loading = false;
                match result {
                    Ok((summary, stats)) => {
                        self.stats = stats;
                        self.status = format!(
                            "Local index refreshed · {} items checked",
                            summary.indexed_entries
                        );
                        if self.section == Section::Duplicates {
                            Task::none()
                        } else {
                            self.refresh_task(false)
                        }
                    }
                    Err(error) => {
                        self.status = format!("Local index refresh failed: {error}");
                        Task::none()
                    }
                }
            }
            Message::SectionChanged(section) => {
                self.load_generation = self.load_generation.wrapping_add(1);
                self.search_revision = self.search_revision.wrapping_add(1);
                self.section = section;
                self.selected = None;
                self.preview.clear();
                self.thumbnail = None;
                self.snapshots.clear();
                if self.section == Section::Duplicates {
                    self.listing = CatalogListing {
                        entries: self.duplicate_cache.clone(),
                        truncated: self.duplicate_cache_truncated,
                    };
                    self.loading = false;
                    self.status = if self.duplicate_cache.is_empty() {
                        String::from("Run Scan again to detect exact duplicate content.")
                    } else {
                        String::from(
                            "Showing the last duplicate scan. Select Scan again to refresh it.",
                        )
                    };
                    Task::none()
                } else {
                    self.loading = true;
                    self.refresh_task(false)
                }
            }
            Message::SearchChanged(search) => {
                self.search = search;
                self.load_generation = self.load_generation.wrapping_add(1);
                self.search_revision = self.search_revision.wrapping_add(1);
                self.selected = None;
                self.preview.clear();
                self.snapshots.clear();
                let revision = self.search_revision;
                Task::perform(
                    async move {
                        tokio::time::sleep(Duration::from_millis(180)).await;
                        revision
                    },
                    Message::SearchDebounced,
                )
            }
            Message::SearchDebounced(revision) => {
                if revision != self.search_revision {
                    return Task::none();
                }
                if self.section == Section::Duplicates {
                    let query = self.search.trim().to_lowercase();
                    self.listing.entries = self
                        .duplicate_cache
                        .iter()
                        .filter(|entry| {
                            query.is_empty() || entry.name.to_lowercase().contains(&query)
                        })
                        .cloned()
                        .collect();
                    self.listing.truncated = query.is_empty() && self.duplicate_cache_truncated;
                    self.loading = false;
                    self.status = format!(
                        "Showing {} cached duplicate match(es).",
                        self.listing.entries.len()
                    );
                    Task::none()
                } else {
                    self.loading = true;
                    self.refresh_task(false)
                }
            }
            Message::NewFolderNameChanged(name) => {
                self.new_folder_name = name;
                Task::none()
            }
            Message::RenameNameChanged(name) => {
                self.rename_name = name;
                Task::none()
            }
            Message::SelectEntry(path) => {
                self.selected = Some(path.clone());
                self.preview = String::from("Loading preview…");
                self.snapshots.clear();
                let Some(entry) = self
                    .listing
                    .entries
                    .iter()
                    .find(|entry| entry.relative_path == path)
                    .cloned()
                else {
                    return Task::none();
                };
                self.rename_name = entry.name.clone();
                let root = self.vault_root.clone();
                let catalog = self.catalog.clone();
                let in_trash = self.section == Section::Trash;
                Task::perform(
                    load_selection_data(root, catalog, path.clone(), !entry.is_directory, in_trash),
                    move |result| match result {
                        Ok((preview, snapshots, thumbnail)) => {
                            Message::SelectionLoaded(path, preview, snapshots, thumbnail)
                        }
                        Err(error) => Message::SelectionLoaded(
                            path,
                            format!("Preview unavailable: {error}"),
                            Vec::new(),
                            None,
                        ),
                    },
                )
            }
            Message::SelectionLoaded(path, preview, snapshots, thumbnail) => {
                if self.selected.as_deref() == Some(path.as_str()) {
                    self.preview = preview;
                    self.thumbnail = thumbnail.map(iced::widget::image::Handle::from_bytes);
                    self.snapshots = snapshots;
                }
                Task::none()
            }
            Message::ToggleFavorite(path, starred) => {
                let Some(catalog) = self.catalog.clone() else {
                    self.status = String::from("The local metadata catalog is unavailable.");
                    return Task::none();
                };
                self.loading = true;
                self.load_generation = self.load_generation.wrapping_add(1);
                let generation = self.load_generation;
                let root = self.vault_root.clone();
                let directory = self.current_dir.clone();
                let search = self.search.clone();
                let section = self.section;
                Task::perform(
                    async move {
                        tokio::task::spawn_blocking(move || {
                            catalog
                                .set_starred(&path, starred)
                                .map_err(|error| error.to_string())?;
                            load_catalog_sync(&catalog, &root, &directory, &search, section, false)
                        })
                        .await
                        .map_err(|error| error.to_string())?
                    },
                    move |result| Message::FilesLoaded(generation, false, result),
                )
            }
            Message::EnterDirectory(path) => {
                self.search_revision = self.search_revision.wrapping_add(1);
                self.current_dir = PathBuf::from(path);
                self.section = Section::AllFiles;
                self.selected = None;
                self.search.clear();
                self.loading = true;
                self.refresh_task(false)
            }
            Message::NavigateTo(path) => {
                self.search_revision = self.search_revision.wrapping_add(1);
                self.current_dir = path;
                self.section = Section::AllFiles;
                self.selected = None;
                self.loading = true;
                self.refresh_task(false)
            }
            Message::NavigateRoot => {
                self.search_revision = self.search_revision.wrapping_add(1);
                self.current_dir.clear();
                self.section = Section::AllFiles;
                self.selected = None;
                self.search.clear();
                self.loading = true;
                self.refresh_task(false)
            }
            Message::NavigateUp => {
                self.search_revision = self.search_revision.wrapping_add(1);
                self.current_dir.pop();
                self.selected = None;
                self.loading = true;
                self.refresh_task(false)
            }
            Message::Refresh => {
                self.search_revision = self.search_revision.wrapping_add(1);
                if self.scan_in_progress {
                    self.status = String::from("A local index scan is already running.");
                    return Task::none();
                }
                self.initial_scan_pending = false;
                self.initial_scan_started = true;
                self.loading = true;
                self.status = String::from("Checking local files…");
                self.refresh_task(true)
            }
            Message::PickFiles => Task::perform(
                async {
                    AsyncFileDialog::new()
                        .set_title("Add files to Cloud")
                        .pick_files()
                        .await
                        .map(|files| {
                            files
                                .into_iter()
                                .map(|file| file.path().to_path_buf())
                                .collect::<Vec<_>>()
                        })
                },
                Message::FilesPicked,
            ),
            Message::FilesPicked(Some(files)) if !files.is_empty() => {
                self.loading = true;
                let root = self.vault_root.clone();
                let directory = self.current_dir.clone();
                Task::perform(
                    import_files(root, directory, files, self.catalog.clone()),
                    Message::ImportFinished,
                )
            }
            Message::FilesPicked(_) => Task::none(),
            Message::ImportFinished(result) => {
                self.loading = false;
                match result {
                    Ok((count, skipped)) => {
                        self.status = if skipped.is_empty() {
                            format!("Imported {count} file(s) successfully.")
                        } else {
                            format!(
                                "Imported {count}; skipped {} file(s): {}",
                                skipped.len(),
                                skipped.join(", ")
                            )
                        };
                        self.loading = true;
                        self.refresh_task(false)
                    }
                    Err(error) => {
                        self.status = error;
                        Task::none()
                    }
                }
            }
            Message::CreateFolder => {
                let name = self.new_folder_name.trim().to_owned();
                if !valid_item_name(&name) {
                    self.status =
                        String::from("Enter a valid folder name without path separators.");
                    return Task::none();
                }
                self.loading = true;
                let root = self.vault_root.clone();
                let index_root = root.clone();
                let catalog = self.catalog.clone();
                let destination = self.current_dir.join(name);
                let index_path = normalize_path(&destination);
                Task::perform(
                    async move {
                        let vault = LocalVault::open(root)
                            .await
                            .map_err(|error| error.to_string())?;
                        vault
                            .create_directory(&destination)
                            .await
                            .map_err(|error| error.to_string())?;
                        if let Some(catalog) = catalog {
                            tokio::task::spawn_blocking(move || {
                                catalog
                                    .upsert_path(&index_root, &index_path)
                                    .map_err(|error| error.to_string())
                            })
                            .await
                            .map_err(|error| error.to_string())??;
                        }
                        Ok::<_, String>(String::from("Folder created."))
                    },
                    Message::OperationFinished,
                )
            }
            Message::RenameSelected => {
                let Some(source) = self.selected.clone() else {
                    self.status = String::from("Select a file first.");
                    return Task::none();
                };
                let name = self.rename_name.trim().to_owned();
                if !valid_item_name(&name) {
                    self.status = String::from("Enter a valid name without path separators.");
                    return Task::none();
                }
                let root = self.vault_root.clone();
                let catalog = self.catalog.clone();
                let source_path = PathBuf::from(&source);
                let destination = source_path
                    .parent()
                    .map(PathBuf::from)
                    .unwrap_or_default()
                    .join(name);
                let old_catalog_path = normalize_path(&source_path);
                let new_catalog_path = normalize_path(&destination);
                self.loading = true;
                Task::perform(
                    async move {
                        let vault = LocalVault::open(root)
                            .await
                            .map_err(|error| error.to_string())?;
                        vault
                            .rename(&source_path, &destination)
                            .await
                            .map_err(|error| error.to_string())?;
                        if let Some(catalog) = catalog {
                            tokio::task::spawn_blocking(move || {
                                catalog
                                    .rename_prefix(&old_catalog_path, &new_catalog_path)
                                    .map_err(|error| error.to_string())
                            })
                            .await
                            .map_err(|error| error.to_string())??;
                        }
                        Ok::<_, String>(String::from("Name updated."))
                    },
                    Message::OperationFinished,
                )
            }
            Message::RequestDelete => {
                if self.selected.is_some() {
                    self.confirm_delete = true;
                }
                Task::none()
            }
            Message::ConfirmDelete => {
                let Some(path) = self.selected.clone() else {
                    self.confirm_delete = false;
                    return Task::none();
                };
                let root = self.vault_root.clone();
                let catalog = self.catalog.clone();
                let in_trash = self.section == Section::Trash;
                self.confirm_delete = false;
                self.loading = true;
                Task::perform(
                    async move {
                        let vault = LocalVault::open(root)
                            .await
                            .map_err(|error| error.to_string())?;
                        if in_trash {
                            vault
                                .remove_from_trash(&path)
                                .await
                                .map_err(|error| error.to_string())?;
                            Ok::<_, String>(String::from("Permanently deleted."))
                        } else {
                            vault
                                .move_to_trash(&path)
                                .await
                                .map_err(|error| error.to_string())?;
                            if let Some(catalog) = catalog {
                                tokio::task::spawn_blocking(move || {
                                    catalog
                                        .remove_prefix(&path)
                                        .map_err(|error| error.to_string())
                                })
                                .await
                                .map_err(|error| error.to_string())??;
                            }
                            Ok::<_, String>(String::from("Moved to Recently Deleted."))
                        }
                    },
                    Message::OperationFinished,
                )
            }
            Message::RestoreSelected => {
                let Some(id) = self.selected.clone() else {
                    return Task::none();
                };
                let root = self.vault_root.clone();
                let index_root = root.clone();
                let catalog = self.catalog.clone();
                let original_path = self
                    .listing
                    .entries
                    .iter()
                    .find(|entry| entry.relative_path == id)
                    .map(|entry| entry.parent_path.clone())
                    .unwrap_or_default();
                self.loading = true;
                Task::perform(
                    async move {
                        let vault = LocalVault::open(root)
                            .await
                            .map_err(|error| error.to_string())?;
                        vault
                            .restore_from_trash(&id)
                            .await
                            .map_err(|error| error.to_string())?;
                        if let Some(catalog) = catalog {
                            tokio::task::spawn_blocking(move || {
                                catalog
                                    .upsert_subtree(&index_root, &original_path)
                                    .map_err(|error| error.to_string())
                            })
                            .await
                            .map_err(|error| error.to_string())??;
                        }
                        Ok::<_, String>(String::from("Item restored to its original location."))
                    },
                    Message::OperationFinished,
                )
            }
            Message::CreateSnapshot => {
                let Some(path) = self.selected.clone() else {
                    return Task::none();
                };
                let root = self.vault_root.clone();
                self.loading = true;
                Task::perform(
                    async move {
                        let vault = LocalVault::open(root)
                            .await
                            .map_err(|error| error.to_string())?;
                        vault
                            .create_snapshot(&path)
                            .await
                            .map_err(|error| error.to_string())?;
                        Ok::<_, String>(String::from("A local snapshot was created."))
                    },
                    Message::OperationFinished,
                )
            }
            Message::RestoreSnapshot(id) => {
                let root = self.vault_root.clone();
                let index_root = root.clone();
                let catalog = self.catalog.clone();
                let selected_path = self.selected.clone().unwrap_or_default();
                self.loading = true;
                Task::perform(
                    async move {
                        let vault = LocalVault::open(root)
                            .await
                            .map_err(|error| error.to_string())?;
                        vault
                            .restore_snapshot(&id)
                            .await
                            .map_err(|error| error.to_string())?;
                        if let Some(catalog) = catalog {
                            tokio::task::spawn_blocking(move || {
                                catalog
                                    .upsert_path(&index_root, &selected_path)
                                    .map_err(|error| error.to_string())
                            })
                            .await
                            .map_err(|error| error.to_string())??;
                        }
                        Ok::<_, String>(String::from(
                            "Snapshot restored. The previous file version was preserved.",
                        ))
                    },
                    Message::OperationFinished,
                )
            }
            Message::CancelDelete => {
                self.confirm_delete = false;
                Task::none()
            }
            Message::OperationFinished(result) => {
                self.loading = false;
                match result {
                    Ok(message) => self.status = message,
                    Err(error) => self.status = error,
                }
                self.selected = None;
                self.preview.clear();
                self.thumbnail = None;
                self.snapshots.clear();
                self.rename_name.clear();
                self.new_folder_name.clear();
                self.loading = true;
                self.refresh_task(false)
            }
        }
    }

    fn view(&self) -> Element<'_, Message> {
        let sidebar = self.sidebar();
        let main = self.main_panel();
        container(row![sidebar, main].spacing(0))
            .width(Length::Fill)
            .height(Length::Fill)
            .style(|_| container::Style::default().background(Color::WHITE))
            .into()
    }

    fn sidebar(&self) -> Element<'_, Message> {
        let nav_button =
            |label: &'static str, icon_name: &'static str, section: Section, active: bool| {
                let icon = phosphor_icon(icon_name, 21.0);

                button(
                    row![
                        icon,
                        text(label).size(13).color(Color::from_rgb8(48, 55, 66))
                    ]
                    .spacing(11)
                    .align_y(Alignment::Center),
                )
                .width(Length::Fill)
                .padding([7, 9])
                .style(if active {
                    button::secondary
                } else {
                    button::text
                })
                .on_press(Message::SectionChanged(section))
            };

        let storage_card = container(
            column![
                row![
                    text("LOCAL STORAGE")
                        .size(10)
                        .color(Color::from_rgb8(119, 130, 147)),
                    Space::new().width(Length::Fill),
                    text("●").size(9).color(Color::from_rgb8(52, 127, 231)),
                ]
                .align_y(Alignment::Center),
                text(format_size(self.stats.used_bytes))
                    .size(25)
                    .color(Color::from_rgb8(27, 42, 65)),
                text(format!(
                    "{} files  ·  {} folders",
                    self.stats.file_count, self.stats.folder_count
                ))
                .size(11)
                .color(Color::from_rgb8(111, 124, 143)),
                container(
                    text("Available on this device")
                        .size(10)
                        .color(Color::from_rgb8(33, 116, 208))
                )
                .padding([5, 8])
                .style(|_| {
                    container::Style::default()
                        .background(Color::from_rgb8(235, 245, 255))
                        .border(Border::default().rounded(8.0))
                }),
            ]
            .spacing(9),
        )
        .padding(14)
        .width(Length::Fill)
        .style(card_style);

        let brand_icon = iced::widget::svg(iced::widget::svg::Handle::from_memory(
            include_bytes!("../../../assets/brand/cloud-mark.svg").to_vec(),
        ))
        .width(Length::Fixed(44.0))
        .height(Length::Fixed(44.0));

        container(
            column![
                row![
                    brand_icon,
                    column![
                        text("Cloud").size(22).color(Color::from_rgb8(28, 40, 61)),
                        text("YOUR PERSONAL DRIVE")
                            .size(9)
                            .color(Color::from_rgb8(132, 145, 163)),
                    ]
                    .spacing(2),
                ]
                .align_y(Alignment::Center)
                .spacing(11),
                rule::horizontal(1),
                text("LIBRARY")
                    .size(10)
                    .color(Color::from_rgb8(139, 150, 166)),
                nav_button(
                    "All Files",
                    "all",
                    Section::AllFiles,
                    self.section == Section::AllFiles,
                ),
                nav_button(
                    "Recents",
                    "recent",
                    Section::Recents,
                    self.section == Section::Recents,
                ),
                nav_button(
                    "Favorites",
                    "favorite",
                    Section::Favorites,
                    self.section == Section::Favorites,
                ),
                rule::horizontal(1),
                text("COLLECTIONS")
                    .size(10)
                    .color(Color::from_rgb8(139, 150, 166)),
                nav_button(
                    "Images",
                    "images",
                    Section::Images,
                    self.section == Section::Images,
                ),
                nav_button(
                    "Documents",
                    "documents",
                    Section::Documents,
                    self.section == Section::Documents,
                ),
                nav_button(
                    "Media",
                    "media",
                    Section::Media,
                    self.section == Section::Media,
                ),
                nav_button(
                    "Duplicates",
                    "duplicates",
                    Section::Duplicates,
                    self.section == Section::Duplicates,
                ),
                nav_button(
                    "Recently Deleted",
                    "trash",
                    Section::Trash,
                    self.section == Section::Trash,
                ),
                Space::new().height(Length::Fill),
                text("STORAGE")
                    .size(10)
                    .color(Color::from_rgb8(139, 150, 166)),
                storage_card,
                text("Local-first · Sync not connected")
                    .size(10)
                    .color(Color::from_rgb8(151, 160, 175)),
                text("Cloud Desktop · 0.4.2")
                    .size(10)
                    .color(Color::from_rgb8(151, 160, 175)),
            ]
            .spacing(12)
            .padding([22, 17]),
        )
        .width(Length::Fixed(252.0))
        .height(Length::Fill)
        .style(|_| {
            container::Style::default().background(Color::WHITE).border(
                Border::default()
                    .color(Color::from_rgb8(236, 240, 246))
                    .width(1.0),
            )
        })
        .into()
    }

    fn main_panel(&self) -> Element<'_, Message> {
        let location = if self.current_dir.as_os_str().is_empty() {
            String::from("Cloud Drive")
        } else {
            format!(
                "Cloud Drive  /  {}",
                self.current_dir.to_string_lossy().replace('\\', "  /  ")
            )
        };
        let title = self.section.title();
        let subtitle = match self.section {
            Section::AllFiles if self.search.trim().is_empty() => location,
            Section::AllFiles => String::from("Search across your Cloud Drive"),
            Section::Recents => String::from("Your recently opened files"),
            Section::Favorites => String::from("The files and folders you have starred"),
            Section::Images => String::from("A smart collection of image files"),
            Section::Documents => String::from("A smart collection of documents and notes"),
            Section::Media => String::from("A smart collection of video and audio files"),
            Section::Duplicates => String::from("Exact-content matches found by file hashing"),
            Section::Trash => String::from("Restore items or remove them permanently"),
        };

        let add_action = if self.section == Section::Trash {
            Message::SectionChanged(Section::AllFiles)
        } else if self.section == Section::Duplicates {
            Message::Refresh
        } else {
            Message::PickFiles
        };
        let add_label = if self.section == Section::Trash {
            "Back to Drive"
        } else if self.section == Section::Duplicates {
            "Scan again"
        } else {
            "Add files"
        };
        let add_icon = if self.section == Section::Trash {
            "folder"
        } else if self.section == Section::Duplicates {
            "refresh"
        } else {
            "upload"
        };

        let header = row![
            column![
                text(title).size(29).color(Color::from_rgb8(27, 42, 65)),
                text(subtitle)
                    .size(12)
                    .color(Color::from_rgb8(132, 145, 163)),
            ]
            .spacing(5),
            Space::new().width(Length::Fill),
            row![
                phosphor_icon("search", 16.0),
                text_input("Search files and folders", &self.search)
                    .on_input(Message::SearchChanged)
                    .width(Length::Fixed(230.0)),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
            button(
                row![phosphor_icon(add_icon, 17.0), text(add_label).size(12)]
                    .spacing(7)
                    .align_y(Alignment::Center),
            )
            .style(button::primary)
            .padding([10, 15])
            .on_press(add_action),
        ]
        .align_y(Alignment::Center)
        .spacing(12);

        let mut breadcrumbs = row![
            button(text("Cloud Drive").size(12))
                .style(button::text)
                .on_press(Message::NavigateRoot),
        ]
        .spacing(8)
        .align_y(Alignment::Center);
        let mut accumulated = PathBuf::new();
        if self.section == Section::AllFiles {
            for component in self.current_dir.components() {
                if let Component::Normal(name) = component {
                    accumulated.push(name);
                    let destination = accumulated.clone();
                    breadcrumbs = breadcrumbs
                        .push(text("›").size(12).color(Color::from_rgb8(164, 174, 189)))
                        .push(
                            button(text(name.to_string_lossy().to_string()).size(12))
                                .style(button::text)
                                .on_press(Message::NavigateTo(destination)),
                        );
                }
            }
        }

        let folder_tools: Element<'_, Message> = if self.section != Section::AllFiles {
            row![
                text(match self.section {
                    Section::Duplicates => "Matching content is grouped by exact BLAKE3 digest.",
                    Section::Images | Section::Documents | Section::Media => {
                        "Smart collections update from the local file catalog."
                    }
                    Section::Trash => "Items stay here until restored or permanently removed.",
                    _ => "This collection is generated from your local library.",
                })
                .size(11)
                .color(Color::from_rgb8(132, 145, 163)),
                Space::new().width(Length::Fill),
                button(
                    row![phosphor_icon("refresh", 15.0), text("Refresh").size(11)]
                        .spacing(5)
                        .align_y(Alignment::Center),
                )
                .style(button::text)
                .on_press(Message::Refresh),
            ]
            .spacing(10)
            .align_y(Alignment::Center)
            .into()
        } else {
            row![
                button(text("‹").size(17))
                    .style(button::text)
                    .on_press(Message::NavigateUp)
                    .width(Length::Fixed(32.0)),
                breadcrumbs,
                Space::new().width(Length::Fill),
                text_input("New folder name", &self.new_folder_name)
                    .on_input(Message::NewFolderNameChanged)
                    .width(Length::Fixed(165.0)),
                button(
                    row![phosphor_icon("folder", 15.0), text("Folder").size(11)]
                        .spacing(6)
                        .align_y(Alignment::Center),
                )
                .style(button::secondary)
                .padding([8, 12])
                .on_press(Message::CreateFolder),
                button(
                    row![phosphor_icon("refresh", 15.0), text("Refresh").size(11)]
                        .spacing(5)
                        .align_y(Alignment::Center),
                )
                .style(button::text)
                .on_press(Message::Refresh),
            ]
            .spacing(8)
            .align_y(Alignment::Center)
            .into()
        };

        let mut file_rows = column![
            row![
                text("NAME").size(10).color(Color::from_rgb8(145, 156, 172)),
                Space::new().width(Length::Fill),
                text("MODIFIED")
                    .size(10)
                    .width(Length::Fixed(105.0))
                    .color(Color::from_rgb8(145, 156, 172)),
                text("SIZE")
                    .size(10)
                    .width(Length::Fixed(78.0))
                    .color(Color::from_rgb8(145, 156, 172)),
                text("").width(Length::Fixed(30.0)),
            ]
            .spacing(12)
            .padding([9, 13]),
        ]
        .spacing(4);

        for entry in &self.listing.entries {
            file_rows = file_rows.push(self.file_row(entry));
        }

        if self.listing.entries.is_empty() {
            file_rows = file_rows.push(
                container(
                    column![
                        Space::new().height(Length::Fixed(26.0)),
                        text(if self.loading {
                            "Loading your library…"
                        } else if self.search.is_empty() {
                            match self.section {
                                Section::AllFiles => "Your drive is ready",
                                Section::Recents => "No recent activity yet",
                                Section::Favorites => "No favorites yet",
                                Section::Images => "No images found",
                                Section::Documents => "No documents found",
                                Section::Media => "No media found",
                                Section::Duplicates => "No exact duplicates found",
                                Section::Trash => "Recently Deleted is empty",
                            }
                        } else {
                            "No matching items"
                        })
                        .size(18)
                        .color(Color::from_rgb8(58, 73, 94)),
                        text(match self.section {
                            Section::Trash =>
                                "Deleted items will appear here so you can restore them later.",
                            Section::Duplicates =>
                                "No exact-content matches were found in the indexed library.",
                            Section::Images | Section::Documents | Section::Media =>
                                "This collection will populate when matching local files are indexed.",
                            _ => "Add files or create a folder to start organizing your library.",
                        })
                        .size(12)
                        .color(Color::from_rgb8(141, 152, 168)),
                        Space::new().height(Length::Fixed(26.0)),
                    ]
                    .spacing(8)
                    .align_x(Alignment::Center),
                )
                .width(Length::Fill)
                .padding(42),
            );
        }

        let table_content = column![
            container(file_rows)
                .width(Length::Fill)
                .padding(9),
            if self.listing.truncated {
                text(format!("Showing the first {MAX_LIST_ENTRIES} items. Refine your search to narrow the list."))
                    .size(10)
            } else {
                text("").size(1)
            },
        ]
        .spacing(8);

        let table = container(table_content)
            .width(Length::Fill)
            .height(Length::Fill)
            .style(card_style);

        let details = self.details_panel();
        let footer = row![
            text(if self.loading {
                "●  Updating library"
            } else {
                "●  Local library ready"
            })
            .size(10)
            .color(Color::from_rgb8(52, 127, 231)),
            Space::new().width(Length::Fill),
            text(&self.status)
                .size(10)
                .color(Color::from_rgb8(132, 145, 163)),
        ]
        .align_y(Alignment::Center);

        container(
            column![
                header,
                folder_tools,
                row![
                    scrollable(table).height(Length::Fill).width(Length::Fill),
                    details,
                ]
                .spacing(16)
                .height(Length::Fill),
                footer,
            ]
            .spacing(18)
            .padding(30)
            .height(Length::Fill),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .style(|_| container::Style::default().background(Color::WHITE))
        .into()
    }

    fn file_row(&self, entry: &CatalogEntry) -> Element<'_, Message> {
        let is_selected = self.selected.as_deref() == Some(entry.relative_path.as_str());
        let action = if self.section == Section::Trash {
            Message::SelectEntry(entry.relative_path.clone())
        } else if entry.is_directory && self.section == Section::AllFiles && self.search.is_empty()
        {
            Message::EnterDirectory(entry.relative_path.clone())
        } else {
            Message::SelectEntry(entry.relative_path.clone())
        };

        let row_button = button(
            row![
                file_icon(entry, 38.0),
                column![
                    text(entry.name.clone())
                        .size(13)
                        .color(Color::from_rgb8(43, 57, 77)),
                    text(if self.section == Section::Trash {
                        format!("Original: {}", entry.parent_path)
                    } else if self.section == Section::Duplicates {
                        format!("{} exact copies", entry.duplicate_count)
                    } else if entry.is_directory {
                        "Folder".to_owned()
                    } else {
                        file_type_label(&entry.name).to_owned()
                    })
                    .size(10)
                    .color(Color::from_rgb8(139, 151, 169)),
                ]
                .spacing(3),
                Space::new().width(Length::Fill),
                text(relative_modified(entry.modified_unix_ms))
                    .size(11)
                    .width(Length::Fixed(105.0))
                    .color(Color::from_rgb8(116, 130, 149)),
                text(if entry.is_directory {
                    "—".to_owned()
                } else {
                    format_size(entry.size_bytes)
                })
                .size(11)
                .width(Length::Fixed(78.0))
                .color(Color::from_rgb8(116, 130, 149)),
            ]
            .spacing(12)
            .align_y(Alignment::Center)
            .padding([8, 12]),
        )
        .width(Length::Fill)
        .style(if is_selected {
            button::secondary
        } else {
            button::text
        })
        .on_press(action);

        let trailing: Element<'_, Message> =
            if self.section == Section::Trash || self.section == Section::Duplicates {
                text("↗")
                    .size(14)
                    .color(Color::from_rgb8(145, 156, 172))
                    .into()
            } else {
                button(text(if entry.starred { "★" } else { "☆" }).size(17).color(
                    if entry.starred {
                        Color::from_rgb8(52, 127, 231)
                    } else {
                        Color::from_rgb8(160, 166, 175)
                    },
                ))
                .style(button::text)
                .on_press(Message::ToggleFavorite(
                    entry.relative_path.clone(),
                    !entry.starred,
                ))
                .into()
            };

        container(
            row![row_button, trailing]
                .align_y(Alignment::Center)
                .spacing(4),
        )
        .width(Length::Fill)
        .padding([1, 2])
        .style(row_style)
        .into()
    }

    fn details_panel(&self) -> Element<'_, Message> {
        if self.section == Section::Trash {
            return self.trash_details_panel();
        }

        let selected = self.selected.as_ref().and_then(|path| {
            self.listing
                .entries
                .iter()
                .find(|entry| &entry.relative_path == path)
        });

        let content = if let Some(entry) = selected {
            let mut panel = column![
                text("DETAILS")
                    .size(10)
                    .color(Color::from_rgb8(140, 147, 157)),
                file_icon(entry, 52.0),
                text(entry.name.clone())
                    .size(16)
                    .color(Color::from_rgb8(35, 40, 49)),
                text(if entry.is_directory {
                    "Folder"
                } else {
                    file_type_label(&entry.name)
                })
                .size(11)
                .color(Color::from_rgb8(130, 137, 147)),
                rule::horizontal(1),
                text("LOCATION")
                    .size(10)
                    .color(Color::from_rgb8(140, 147, 157)),
                text(entry.relative_path.clone())
                    .size(11)
                    .color(Color::from_rgb8(73, 80, 90)),
                text("SIZE").size(10).color(Color::from_rgb8(140, 147, 157)),
                text(if entry.is_directory {
                    "—".to_owned()
                } else {
                    format_size(entry.size_bytes)
                })
                .size(12),
                text("MODIFIED")
                    .size(10)
                    .color(Color::from_rgb8(140, 147, 157)),
                text(relative_modified(entry.modified_unix_ms)).size(12),
                text("AVAILABILITY")
                    .size(10)
                    .color(Color::from_rgb8(140, 147, 157)),
                text("Stored on this device")
                    .size(12)
                    .color(Color::from_rgb8(73, 80, 90)),
                if self.section == Section::Duplicates {
                    text("Exact duplicate group")
                        .size(11)
                        .color(Color::from_rgb8(52, 127, 231))
                } else {
                    text("").size(1)
                },
                button(text(if entry.starred {
                    "Remove from Favorites"
                } else {
                    "Add to Favorites"
                }))
                .style(button::secondary)
                .width(Length::Fill)
                .on_press(Message::ToggleFavorite(
                    entry.relative_path.clone(),
                    !entry.starred,
                )),
            ]
            .spacing(9);

            if let Some(thumbnail) = self.thumbnail.clone() {
                panel = panel
                    .push(
                        text("IMAGE PREVIEW")
                            .size(10)
                            .color(Color::from_rgb8(140, 147, 157)),
                    )
                    .push(
                        container(
                            iced::widget::image(thumbnail)
                                .width(Length::Fill)
                                .height(Length::Fixed(150.0)),
                        )
                        .width(Length::Fill)
                        .padding(6)
                        .style(|_| {
                            container::Style::default()
                                .background(Color::from_rgb8(247, 250, 255))
                                .border(Border::default().rounded(10.0))
                        }),
                    );
            }

            if !entry.is_directory && self.section != Section::Duplicates {
                panel = panel
                    .push(rule::horizontal(1))
                    .push(
                        text("PREVIEW")
                            .size(10)
                            .color(Color::from_rgb8(140, 147, 157)),
                    )
                    .push(
                        scrollable(
                            container(
                                text(if self.preview.is_empty() {
                                    "Select a text-based file to view a small preview.".to_owned()
                                } else {
                                    self.preview.clone()
                                })
                                .size(11)
                                .color(Color::from_rgb8(73, 80, 90)),
                            )
                            .padding(9)
                            .width(Length::Fill)
                            .style(|_| {
                                container::Style::default()
                                    .background(Color::from_rgb8(247, 250, 255))
                            }),
                        )
                        .height(Length::Fixed(112.0)),
                    )
                    .push(
                        row![
                            text("LOCAL VERSIONS")
                                .size(10)
                                .color(Color::from_rgb8(140, 147, 157)),
                            Space::new().width(Length::Fill),
                            button(text("＋ Snapshot").size(10))
                                .style(button::secondary)
                                .on_press(Message::CreateSnapshot),
                        ]
                        .align_y(Alignment::Center),
                    );

                if self.snapshots.is_empty() {
                    panel = panel.push(
                        text("No snapshots yet")
                            .size(10)
                            .color(Color::from_rgb8(140, 147, 157)),
                    );
                } else {
                    for snapshot in &self.snapshots {
                        panel = panel.push(
                            row![
                                column![
                                    text(relative_modified(snapshot.created_unix_ms))
                                        .size(10)
                                        .color(Color::from_rgb8(73, 80, 90)),
                                    text(format_size(snapshot.size_bytes))
                                        .size(9)
                                        .color(Color::from_rgb8(140, 147, 157)),
                                ]
                                .spacing(2),
                                Space::new().width(Length::Fill),
                                button(text("Restore").size(10))
                                    .style(button::text)
                                    .on_press(Message::RestoreSnapshot(snapshot.id.clone())),
                            ]
                            .align_y(Alignment::Center),
                        );
                    }
                }
            }

            if self.section == Section::AllFiles {
                panel = panel
                    .push(rule::horizontal(1))
                    .push(
                        text("RENAME")
                            .size(10)
                            .color(Color::from_rgb8(140, 147, 157)),
                    )
                    .push(
                        text_input("New name", &self.rename_name)
                            .on_input(Message::RenameNameChanged),
                    )
                    .push(
                        button(text("Save name").size(11))
                            .style(button::secondary)
                            .width(Length::Fill)
                            .on_press(Message::RenameSelected),
                    )
                    .push(
                        button(text("Move to Recently Deleted").size(11))
                            .style(button::text)
                            .width(Length::Fill)
                            .on_press(Message::RequestDelete),
                    );
            }

            if self.confirm_delete {
                panel = panel.push(
                    column![
                        text(if self.section == Section::Trash {
                            "Permanently delete this item?"
                        } else {
                            "Move this item to Recently Deleted?"
                        })
                        .size(12),
                        text("Non-empty folders are kept safe.").size(10),
                        row![
                            button("Cancel")
                                .style(button::text)
                                .on_press(Message::CancelDelete),
                            button("Confirm")
                                .style(button::danger)
                                .on_press(Message::ConfirmDelete),
                        ]
                        .spacing(8),
                    ]
                    .spacing(8),
                );
            }
            panel
        } else {
            column![
                text("DETAILS")
                    .size(10)
                    .color(Color::from_rgb8(140, 147, 157)),
                Space::new().height(Length::Fixed(18.0)),
                text("Select an item")
                    .size(16)
                    .color(Color::from_rgb8(57, 64, 74)),
                text("Choose a file or folder to preview it, inspect its versions or manage it.")
                    .size(11)
                    .color(Color::from_rgb8(140, 147, 157)),
            ]
            .spacing(10)
        };

        container(content)
            .padding(16)
            .width(Length::Fixed(245.0))
            .height(Length::Fill)
            .style(card_style)
            .into()
    }

    fn trash_details_panel(&self) -> Element<'_, Message> {
        let selected = self.selected.as_ref().and_then(|path| {
            self.listing
                .entries
                .iter()
                .find(|entry| &entry.relative_path == path)
        });

        let content = if let Some(entry) = selected {
            column![
                text("RECENTLY DELETED")
                    .size(10)
                    .color(Color::from_rgb8(145, 156, 172)),
                file_icon(entry, 58.0),
                text(entry.name.clone())
                    .size(16)
                    .color(Color::from_rgb8(43, 57, 77)),
                text(if entry.is_directory { "Folder" } else { file_type_label(&entry.name) })
                    .size(11)
                    .color(Color::from_rgb8(132, 145, 163)),
                rule::horizontal(1),
                text("ORIGINAL LOCATION")
                    .size(10)
                    .color(Color::from_rgb8(145, 156, 172)),
                text(entry.parent_path.clone())
                    .size(11)
                    .color(Color::from_rgb8(64, 82, 108)),
                text("SIZE")
                    .size(10)
                    .color(Color::from_rgb8(145, 156, 172)),
                text(if entry.is_directory { "Folder".to_owned() } else { format_size(entry.size_bytes) })
                    .size(12)
                    .color(Color::from_rgb8(64, 82, 108)),
                text("Items are kept in the local trash until you restore or permanently delete them.")
                    .size(10)
                    .color(Color::from_rgb8(132, 145, 163)),
                button(text("Restore item").size(12))
                    .style(button::primary)
                    .width(Length::Fill)
                    .on_press(Message::RestoreSelected),
                button(text("Delete permanently").size(11))
                    .style(button::text)
                    .width(Length::Fill)
                    .on_press(Message::RequestDelete),
                if self.confirm_delete {
                    column![
                        text("Permanently delete this item?").size(12),
                        text("This cannot be undone.").size(10),
                        row![
                            button("Cancel")
                                .style(button::text)
                                .on_press(Message::CancelDelete),
                            button("Confirm")
                                .style(button::danger)
                                .on_press(Message::ConfirmDelete),
                        ]
                        .spacing(8),
                    ]
                    .spacing(8)
                } else {
                    column![text("").size(1)]
                },
            ]
            .spacing(10)
        } else {
            column![
                text("RECENTLY DELETED")
                    .size(10)
                    .color(Color::from_rgb8(145, 156, 172)),
                Space::new().height(Length::Fixed(18.0)),
                text("Select a deleted item")
                    .size(16)
                    .color(Color::from_rgb8(58, 73, 94)),
                text("Restore it to its original location or remove it permanently.")
                    .size(11)
                    .color(Color::from_rgb8(139, 151, 169)),
            ]
            .spacing(10)
        };

        container(content)
            .padding(16)
            .width(Length::Fixed(258.0))
            .height(Length::Fill)
            .style(card_style)
            .into()
    }
}

async fn load_trash(
    catalog: Catalog,
    root: PathBuf,
    search: String,
    scan: bool,
) -> Result<LoadedData, String> {
    let scan_root = root.clone();
    let stats = tokio::task::spawn_blocking(move || {
        if scan {
            catalog
                .scan_root(&scan_root)
                .map_err(|error| error.to_string())?;
        }
        catalog.stats().map_err(|error| error.to_string())
    })
    .await
    .map_err(|error| error.to_string())??;

    let vault = LocalVault::open(root.clone())
        .await
        .map_err(|error| error.to_string())?;
    let query = search.trim().to_lowercase();
    let mut trash = vault
        .list_trash()
        .await
        .map_err(|error| error.to_string())?;
    trash.retain(|entry| query.is_empty() || entry.name.to_lowercase().contains(&query));

    let truncated = trash.len() > MAX_LIST_ENTRIES;
    trash.truncate(MAX_LIST_ENTRIES);
    let entries = trash
        .into_iter()
        .map(|entry| CatalogEntry {
            id: entry.id.clone(),
            name: entry.name,
            relative_path: entry.id,
            parent_path: entry.original_path,
            is_directory: entry.is_directory,
            size_bytes: entry.size_bytes,
            modified_unix_ms: entry.modified_unix_ms,
            last_activity_unix_ms: 0,
            starred: false,
            duplicate_count: 0,
        })
        .collect();

    Ok(LoadedData {
        listing: CatalogListing { entries, truncated },
        stats,
        scan_summary: None,
    })
}

async fn load_catalog(
    catalog: Catalog,
    root: PathBuf,
    directory: PathBuf,
    search: String,
    section: Section,
    scan: bool,
) -> Result<LoadedData, String> {
    tokio::task::spawn_blocking(move || {
        load_catalog_sync(&catalog, &root, &directory, &search, section, scan)
    })
    .await
    .map_err(|error| error.to_string())?
}

fn load_catalog_sync(
    catalog: &Catalog,
    root: &Path,
    directory: &Path,
    search: &str,
    section: Section,
    scan: bool,
) -> Result<LoadedData, String> {
    let scan_summary = if scan {
        Some(
            catalog
                .scan_root(root)
                .map_err(|error| error.to_string())?
                .indexed_entries,
        )
    } else {
        None
    };

    let parent = if section == Section::AllFiles && search.trim().is_empty() {
        Some(normalize_path(directory))
    } else {
        None
    };
    let listing = catalog
        .list(parent.as_deref(), search, section.catalog_view())
        .map_err(|error| error.to_string())?;
    let stats = catalog.stats().map_err(|error| error.to_string())?;

    Ok(LoadedData {
        listing,
        stats,
        scan_summary,
    })
}

async fn import_files(
    root: PathBuf,
    directory: PathBuf,
    sources: Vec<PathBuf>,
    catalog: Option<Catalog>,
) -> Result<(usize, Vec<String>), String> {
    let index_root = root.clone();
    let vault = LocalVault::open(root)
        .await
        .map_err(|error| error.to_string())?;
    let mut imported = 0usize;
    let mut skipped = Vec::new();
    let mut imported_paths = Vec::new();

    for source in sources {
        let Some(name) = source.file_name() else {
            skipped.push(source.display().to_string());
            continue;
        };
        let destination = directory.join(name);
        let relative_path = normalize_path(&destination);
        match vault.import_file(&source, destination).await {
            Ok(()) => {
                imported += 1;
                imported_paths.push(relative_path);
            }
            Err(error) => skipped.push(format!("{} ({error})", name.to_string_lossy())),
        }
    }

    if imported > 0 {
        if let Some(catalog) = catalog {
            tokio::task::spawn_blocking(move || {
                for relative_path in imported_paths {
                    catalog
                        .upsert_path(&index_root, &relative_path)
                        .map_err(|error| error.to_string())?;
                }
                Ok::<_, String>(())
            })
            .await
            .map_err(|error| error.to_string())??;
        }
    }

    if imported == 0 && !skipped.is_empty() {
        Err(format!("No files imported: {}", skipped.join(", ")))
    } else {
        Ok((imported, skipped))
    }
}

fn default_vault_root() -> PathBuf {
    if let Some(path) = env::var_os("CLOUD_VAULT_DIR") {
        return PathBuf::from(path);
    }

    if cfg!(target_os = "windows") {
        if let Some(local) = env::var_os("LOCALAPPDATA") {
            return PathBuf::from(local).join("Cloud").join("Vault");
        }
    }

    if cfg!(target_os = "macos") {
        if let Some(home) = env::var_os("HOME") {
            return PathBuf::from(home)
                .join("Library")
                .join("Application Support")
                .join("Cloud")
                .join("Vault");
        }
    }

    if let Some(data_home) = env::var_os("XDG_DATA_HOME") {
        return PathBuf::from(data_home).join("Cloud").join("Vault");
    }

    env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(env::temp_dir)
        .join(".local")
        .join("share")
        .join("Cloud")
        .join("Vault")
}

fn platform_font_name() -> &'static str {
    #[cfg(target_os = "macos")]
    {
        "SF Pro Text"
    }
    #[cfg(target_os = "windows")]
    {
        "Segoe UI"
    }
    #[cfg(target_os = "linux")]
    {
        "Inter"
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
    {
        "Inter"
    }
}

async fn load_duplicates(
    catalog: Catalog,
    root: PathBuf,
    search: String,
    scan: bool,
) -> Result<LoadedData, String> {
    tokio::task::spawn_blocking(move || {
        let scan_summary = if scan {
            Some(
                catalog
                    .scan_root(&root)
                    .map_err(|error| error.to_string())?
                    .indexed_entries,
            )
        } else {
            None
        };
        let stats = catalog.stats().map_err(|error| error.to_string())?;
        let listing = catalog
            .duplicate_listing(&root, &search)
            .map_err(|error| error.to_string())?;
        Ok::<_, String>(LoadedData {
            listing,
            stats,
            scan_summary,
        })
    })
    .await
    .map_err(|error| error.to_string())?
}

async fn load_selection_data(
    root: PathBuf,
    catalog: Option<Catalog>,
    path: String,
    is_file: bool,
    in_trash: bool,
) -> Result<(String, Vec<SnapshotEntry>, Option<Vec<u8>>), String> {
    let vault = LocalVault::open(root.clone())
        .await
        .map_err(|error| error.to_string())?;

    let preview = if !is_file {
        String::from("Folder preview is not applicable.")
    } else if is_previewable_text(&path) {
        let (bytes, truncated) = vault
            .read_preview(&path, 8 * 1024)
            .await
            .map_err(|error| error.to_string())?;
        match String::from_utf8(bytes) {
            Ok(mut contents) => {
                if truncated {
                    contents.push_str("\n… Preview limited to 8 KiB.");
                }
                contents
            }
            Err(_) => String::from("This file is not valid UTF-8 text."),
        }
    } else {
        String::from("Inline preview is currently available for text, Markdown and source files.")
    };

    let snapshots = if is_file && !in_trash {
        vault
            .list_snapshots(&path)
            .await
            .map_err(|error| error.to_string())?
    } else {
        Vec::new()
    };

    let thumbnail = if is_file && !in_trash && is_thumbnail_image(&path) {
        let thumbnail_root = root.clone();
        let thumbnail_path = path.clone();
        tokio::task::spawn_blocking(move || {
            create_image_thumbnail(&thumbnail_root, &thumbnail_path)
        })
        .await
        .map_err(|error| error.to_string())??
    } else {
        None
    };

    if is_file && !in_trash {
        if let Some(catalog) = catalog {
            let recent_path = path.clone();
            tokio::task::spawn_blocking(move || {
                catalog
                    .record_recent(&recent_path, unix_time_ms())
                    .map_err(|error| error.to_string())
            })
            .await
            .map_err(|error| error.to_string())??;
        }
    }

    Ok((preview, snapshots, thumbnail))
}

fn is_thumbnail_image(path: &str) -> bool {
    matches!(
        Path::new(path)
            .extension()
            .and_then(|extension| extension.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase()
            .as_str(),
        "png" | "jpg" | "jpeg" | "webp" | "gif" | "bmp"
    )
}

fn create_image_thumbnail(root: &Path, relative: &str) -> Result<Option<Vec<u8>>, String> {
    const MAX_SOURCE_BYTES: u64 = 32 * 1024 * 1024;
    const MAX_SOURCE_PIXELS: u64 = 20_000_000;
    const MAX_CACHE_BYTES: u64 = 512 * 1024;
    const MAX_CACHE_ENTRIES: usize = 256;

    let root = std::fs::canonicalize(root).map_err(|error| error.to_string())?;
    let source = root.join(relative);
    let link_metadata = std::fs::symlink_metadata(&source).map_err(|error| error.to_string())?;
    if link_metadata.file_type().is_symlink() || !link_metadata.is_file() {
        return Ok(None);
    }
    let source = std::fs::canonicalize(source).map_err(|error| error.to_string())?;
    if !source.starts_with(&root) {
        return Ok(None);
    }
    let metadata = std::fs::metadata(&source).map_err(|error| error.to_string())?;
    if metadata.len() > MAX_SOURCE_BYTES {
        return Ok(None);
    }

    let (width, height) = image::image_dimensions(&source).map_err(|error| error.to_string())?;
    if width == 0
        || height == 0
        || width > 12_000
        || height > 12_000
        || u64::from(width) * u64::from(height) > MAX_SOURCE_PIXELS
    {
        return Ok(None);
    }

    let modified = metadata
        .modified()
        .ok()
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
        .map(|time| time.as_nanos())
        .unwrap_or_default();
    let cache_key =
        blake3::hash(format!("{}:{}:{}", relative, metadata.len(), modified).as_bytes())
            .to_hex()
            .to_string();

    let control = root.join(".cloud");
    match std::fs::symlink_metadata(&control) {
        Ok(meta) if meta.file_type().is_symlink() || !meta.is_dir() => return Ok(None),
        Ok(_) => {}
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            std::fs::create_dir(&control).map_err(|error| error.to_string())?;
        }
        Err(error) => return Err(error.to_string()),
    }
    let cache = control.join("thumbnails");
    match std::fs::symlink_metadata(&cache) {
        Ok(meta) if meta.file_type().is_symlink() || !meta.is_dir() => return Ok(None),
        Ok(_) => {}
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            std::fs::create_dir(&cache).map_err(|error| error.to_string())?;
        }
        Err(error) => return Err(error.to_string()),
    }
    let cache = std::fs::canonicalize(&cache).map_err(|error| error.to_string())?;
    if !cache.starts_with(&root) {
        return Ok(None);
    }

    let thumbnail_path = cache.join(format!("{cache_key}.png"));
    if let Ok(cache_metadata) = std::fs::metadata(&thumbnail_path) {
        if cache_metadata.is_file() && cache_metadata.len() <= MAX_CACHE_BYTES {
            if let Ok(bytes) = std::fs::read(&thumbnail_path) {
                return Ok(Some(bytes));
            }
        }
    }

    let mut limits = image::Limits::default();
    limits.max_image_width = Some(12_000);
    limits.max_image_height = Some(12_000);
    limits.max_alloc = Some(96 * 1024 * 1024);
    let mut reader = image::ImageReader::open(&source).map_err(|error| error.to_string())?;
    reader.limits(limits);
    let decoded = reader.decode().map_err(|error| error.to_string())?;
    let resized = image::imageops::thumbnail(&decoded, 360, 220);
    let thumbnail = image::DynamicImage::ImageRgba8(resized);
    let mut bytes = Vec::new();
    thumbnail
        .write_to(&mut Cursor::new(&mut bytes), image::ImageFormat::Png)
        .map_err(|error| error.to_string())?;
    if bytes.len() as u64 > MAX_CACHE_BYTES {
        return Ok(None);
    }

    let temporary = cache.join(format!(
        ".{cache_key}-{}-{}.partial",
        std::process::id(),
        unix_time_ms()
    ));
    std::fs::write(&temporary, &bytes).map_err(|error| error.to_string())?;
    if let Err(error) = std::fs::rename(&temporary, &thumbnail_path) {
        let _ = std::fs::remove_file(&temporary);
        if !thumbnail_path.is_file() {
            return Err(error.to_string());
        }
    }
    prune_thumbnail_cache(&cache, MAX_CACHE_ENTRIES)?;

    Ok(Some(bytes))
}

fn prune_thumbnail_cache(cache: &Path, max_entries: usize) -> Result<(), String> {
    let mut entries = Vec::new();
    for item in std::fs::read_dir(cache).map_err(|error| error.to_string())? {
        let item = item.map_err(|error| error.to_string())?;
        let path = item.path();
        if path.extension().and_then(|value| value.to_str()) != Some("png") {
            continue;
        }
        let metadata = item.metadata().map_err(|error| error.to_string())?;
        if !metadata.is_file() {
            continue;
        }
        let modified = metadata.modified().unwrap_or(UNIX_EPOCH);
        entries.push((modified, path));
    }

    if entries.len() > max_entries {
        entries.sort_by_key(|entry| entry.0);
        let remove_count = entries.len() - max_entries;
        for (_, path) in entries.into_iter().take(remove_count) {
            std::fs::remove_file(path).map_err(|error| error.to_string())?;
        }
    }
    Ok(())
}

fn is_previewable_text(path: &str) -> bool {
    matches!(
        Path::new(path)
            .extension()
            .and_then(|extension| extension.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase()
            .as_str(),
        "txt"
            | "md"
            | "markdown"
            | "rs"
            | "py"
            | "js"
            | "jsx"
            | "ts"
            | "tsx"
            | "json"
            | "csv"
            | "toml"
            | "yaml"
            | "yml"
            | "xml"
            | "html"
            | "css"
            | "log"
            | "ini"
            | "sh"
            | "go"
            | "c"
            | "h"
            | "cpp"
            | "hpp"
    )
}

fn normalize_path(path: &Path) -> String {
    path.components()
        .filter_map(|component| match component {
            Component::Normal(value) => Some(value.to_string_lossy().into_owned()),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join("/")
}

fn valid_item_name(name: &str) -> bool {
    !name.is_empty()
        && name != "."
        && name != ".."
        && !name.contains('/')
        && !name.contains('\\')
        && !name.contains('\0')
}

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

fn phosphor_icon(kind: &str, size: f32) -> Element<'static, Message> {
    let (bytes, tint): (&[u8], [u8; 3]) = match kind {
        "all" => (
            include_bytes!("../../../assets/phosphor-duotone/squares-four-duotone.svg"),
            [37, 99, 235],
        ),
        "recent" => (
            include_bytes!("../../../assets/phosphor-duotone/clock-counter-clockwise-duotone.svg"),
            [100, 116, 139],
        ),
        "favorite" | "star" => (
            include_bytes!("../../../assets/phosphor-duotone/star-duotone.svg"),
            [217, 119, 6],
        ),
        "images" => (
            include_bytes!("../../../assets/phosphor-duotone/image-duotone.svg"),
            [5, 150, 105],
        ),
        "documents" => (
            include_bytes!("../../../assets/phosphor-duotone/file-text-duotone.svg"),
            [14, 165, 233],
        ),
        "media" => (
            include_bytes!("../../../assets/phosphor-duotone/video-camera-duotone.svg"),
            [139, 92, 246],
        ),
        "duplicates" => (
            include_bytes!("../../../assets/phosphor-duotone/copy-duotone.svg"),
            [100, 116, 139],
        ),
        "trash" => (
            include_bytes!("../../../assets/phosphor-duotone/trash-duotone.svg"),
            [225, 29, 72],
        ),
        "folder" => (
            include_bytes!("../../../assets/phosphor-duotone/folder-duotone.svg"),
            [59, 130, 246],
        ),
        "search" => (
            include_bytes!("../../../assets/phosphor-duotone/magnifying-glass-duotone.svg"),
            [100, 116, 139],
        ),
        "refresh" => (
            include_bytes!("../../../assets/phosphor-duotone/arrows-clockwise-duotone.svg"),
            [100, 116, 139],
        ),
        "upload" => (
            include_bytes!("../../../assets/phosphor-duotone/cloud-arrow-up-duotone.svg"),
            [37, 99, 235],
        ),
        _ => (
            include_bytes!("../../../assets/phosphor-duotone/folder-duotone.svg"),
            [59, 130, 246],
        ),
    };

    let handle = cached_svg_handle(&format!("phosphor:{kind}:{size}"), || {
        let hex = format!("#{:02X}{:02X}{:02X}", tint[0], tint[1], tint[2]);
        let mut svg = String::from_utf8_lossy(bytes).into_owned();
        svg = svg.replace("fill=\"currentColor\"", &format!("fill=\"{hex}\""));
        svg.into_bytes()
    });

    iced::widget::svg(handle)
        .width(Length::Fixed(size))
        .height(Length::Fixed(size))
        .into()
}

fn file_icon(entry: &CatalogEntry, size: f32) -> Element<'static, Message> {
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

fn card_style(_: &Theme) -> container::Style {
    container::Style::default().background(Color::WHITE).border(
        Border::default()
            .color(Color::from_rgb8(231, 237, 245))
            .width(1.0)
            .rounded(16.0),
    )
}

fn row_style(_: &Theme) -> container::Style {
    container::Style::default().background(Color::WHITE).border(
        Border::default()
            .color(Color::from_rgb8(239, 243, 248))
            .width(0.7)
            .rounded(11.0),
    )
}

fn file_type_label(name: &str) -> &'static str {
    match Path::new(name)
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase()
        .as_str()
    {
        "pdf" => "PDF document",
        "png" | "jpg" | "jpeg" | "webp" | "gif" | "svg" => "Image",
        "mp4" | "mov" | "mkv" => "Video",
        "mp3" | "wav" | "flac" => "Audio",
        "zip" | "7z" | "rar" | "tar" | "gz" => "Archive",
        "rs" => "Rust source",
        "py" => "Python source",
        "js" | "ts" => "JavaScript / TypeScript",
        "go" => "Go source",
        "csv" => "CSV spreadsheet",
        "xls" | "xlsx" => "Spreadsheet",
        "md" => "Markdown",
        "txt" => "Text document",
        "doc" | "docx" => "Word document",
        "json" => "JSON file",
        _ => "File",
    }
}

fn format_size(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} B")
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}

fn relative_modified(timestamp_ms: u64) -> String {
    let now_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64;
    let age = now_ms.saturating_sub(timestamp_ms);
    match age {
        0..=60_000 => "Just now".to_owned(),
        60_001..=3_600_000 => format!("{} min ago", age / 60_000),
        3_600_001..=86_400_000 => format!("{} hr ago", age / 3_600_000),
        86_400_001..=172_800_000 => "Yesterday".to_owned(),
        _ => format!("{} days ago", age / 86_400_000),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn image_thumbnail_is_cached_and_stays_within_preview_bounds() {
        let root = std::env::temp_dir().join(format!(
            "cloud-thumbnail-test-{}-{}",
            std::process::id(),
            unix_time_ms()
        ));
        std::fs::create_dir_all(&root).expect("test vault");
        let source = root.join("sample.png");
        image::DynamicImage::new_rgba8(640, 420)
            .save(&source)
            .expect("sample image");

        let first = create_image_thumbnail(&root, "sample.png")
            .expect("thumbnail generation")
            .expect("thumbnail bytes");
        let decoded = image::load_from_memory(&first).expect("thumbnail decodes");
        assert!(decoded.width() <= 360);
        assert!(decoded.height() <= 220);

        let second = create_image_thumbnail(&root, "sample.png")
            .expect("cached thumbnail")
            .expect("cached bytes");
        assert_eq!(first, second);

        std::fs::remove_dir_all(root).expect("remove test vault");
    }

    #[test]
    fn previewable_text_is_limited_to_known_text_extensions() {
        assert!(is_previewable_text("notes.md"));
        assert!(is_previewable_text("src/main.rs"));
        assert!(!is_previewable_text("script.exe"));
        assert!(!is_previewable_text("photo.png"));
    }
}
