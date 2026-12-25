use std::{
    env,
    future::Future,
    path::{Component, Path, PathBuf},
    pin::Pin,
    sync::{Arc, OnceLock},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use cloud_catalog::{
    Catalog, CatalogEntry, CatalogListing, CatalogStats, CatalogView, JournalOperation,
    MAX_LIST_ENTRIES, default_catalog_path, unix_time_ms,
};
use cloud_storage::LocalVault;
use cloud_watcher::{ChangeBatch, FsChange, VaultWatcher, WatchReceiver};
use iced::{
    Alignment, Color, Element, Length, Subscription, Task, Theme,
    border::Border,
    widget::{Space, button, column, container, row, rule, scrollable, text, text_input},
};
use rfd::AsyncFileDialog;

static BACKGROUND_RUNTIME: OnceLock<tokio::runtime::Runtime> = OnceLock::new();

fn background_runtime() -> &'static tokio::runtime::Runtime {
    BACKGROUND_RUNTIME.get_or_init(|| {
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .max_blocking_threads(4)
            .thread_name("cloud-background")
            .enable_all()
            .build()
            .expect("Cloud background runtime")
    })
}

fn spawn_blocking<F, R>(operation: F) -> tokio::task::JoinHandle<R>
where
    F: FnOnce() -> R + Send + 'static,
    R: Send + 'static,
{
    background_runtime().spawn_blocking(operation)
}

fn perform_on_background<F, T>(future: F, mapper: fn(Result<T, String>) -> Message) -> Task<Message>
where
    F: Future<Output = Result<T, String>> + Send + 'static,
    T: Send + 'static,
{
    let (sender, receiver) = iced::futures::channel::oneshot::channel();
    background_runtime().spawn(async move {
        let _ = sender.send(future.await);
    });
    Task::perform(
        async move {
            receiver
                .await
                .unwrap_or_else(|_| Err(String::from("Background service stopped unexpectedly.")))
        },
        mapper,
    )
}

fn main() -> iced::Result {
    background_runtime();
    iced::application(App::boot, App::update, App::view)
        .title(|_: &App| String::from("Cloud"))
        .window_size((1360.0, 860.0))
        .theme(|_: &App| Theme::Light)
        .subscription(App::subscription)
        .default_font(iced::Font::with_name("Inter"))
        .run()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Section {
    AllFiles,
    Recents,
    Favorites,
}

impl Section {
    fn title(self) -> &'static str {
        match self {
            Self::AllFiles => "All Files",
            Self::Recents => "Recents",
            Self::Favorites => "Favorites",
        }
    }

    fn catalog_view(self) -> CatalogView {
        match self {
            Self::AllFiles => CatalogView::All,
            Self::Recents => CatalogView::Recent,
            Self::Favorites => CatalogView::Favorites,
        }
    }
}

#[derive(Debug, Clone)]
enum Message {
    FilesLoaded(Result<LoadedData, String>),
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
    CancelDelete,
    OperationFinished(Result<String, String>),
    RecentRecorded,
    WatcherBatch(ChangeBatch),
    WatcherFailed(String),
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
    loading: bool,
    status: String,
}

impl App {
    fn subscription(&self) -> Subscription<Message> {
        Subscription::run_with(
            Arc::<Path>::from(self.vault_root.as_path()),
            watch_vault_stream,
        )
    }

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
            loading: initially_loading,
            status: initial_status,
        };
        let task = app.refresh_task(true);
        (app, task)
    }

    fn refresh_task(&self, scan: bool) -> Task<Message> {
        let Some(catalog) = self.catalog.clone() else {
            return Task::none();
        };
        Task::perform(
            load_catalog(
                catalog,
                self.vault_root.clone(),
                self.current_dir.clone(),
                self.search.clone(),
                self.section,
                scan,
            ),
            Message::FilesLoaded,
        )
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::FilesLoaded(result) => {
                self.loading = false;
                match result {
                    Ok(data) => {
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
                Task::none()
            }
            Message::SectionChanged(section) => {
                self.section = section;
                self.selected = None;
                self.loading = true;
                self.refresh_task(false)
            }
            Message::SearchChanged(search) => {
                self.search = search;
                self.selected = None;
                self.loading = true;
                self.refresh_task(false)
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
                if let Some(entry) = self
                    .listing
                    .entries
                    .iter()
                    .find(|entry| entry.relative_path == path)
                {
                    self.rename_name = entry.name.clone();
                    if !entry.is_directory
                        && let Some(catalog) = self.catalog.clone()
                    {
                        return Task::perform(
                            async move {
                                spawn_blocking(move || {
                                    catalog
                                        .record_recent(&path, unix_time_ms())
                                        .map_err(|error| error.to_string())
                                })
                                .await
                                .map_err(|error| error.to_string())?
                            },
                            |_| Message::RecentRecorded,
                        );
                    }
                }
                Task::none()
            }
            Message::RecentRecorded => Task::none(),
            Message::WatcherFailed(error) => {
                self.status = format!("Filesystem watcher reconnecting: {error}");
                Task::none()
            }
            Message::WatcherBatch(batch) => {
                let Some(catalog) = self.catalog.clone() else {
                    self.status = String::from(
                        "Filesystem watcher is active, but the catalog is unavailable.",
                    );
                    return Task::none();
                };
                let root = self.vault_root.clone();
                let directory = self.current_dir.clone();
                let search = self.search.clone();
                let section = self.section;
                self.loading = true;
                Task::perform(
                    async move {
                        spawn_blocking(move || {
                            let now = unix_time_ms();
                            for change in batch.changes {
                                match change {
                                    FsChange::Upsert { path } => {
                                        catalog
                                            .record_upsert(&root, &path, now)
                                            .map_err(|error| error.to_string())?;
                                    }
                                    FsChange::Remove { path } => {
                                        catalog
                                            .record_remove(&path, now)
                                            .map_err(|error| error.to_string())?;
                                    }
                                    FsChange::Rename { from, to } => {
                                        catalog
                                            .rename_prefix(&from, &to)
                                            .map_err(|error| error.to_string())?;
                                    }
                                }
                            }
                            if batch.rescan_required {
                                catalog
                                    .append_change(JournalOperation::Rescan, None, None, now)
                                    .map_err(|error| error.to_string())?;
                                catalog
                                    .scan_root(&root)
                                    .map_err(|error| error.to_string())?;
                            }
                            load_catalog_sync(&catalog, &root, &directory, &search, section, false)
                        })
                        .await
                        .map_err(|error| error.to_string())?
                    },
                    Message::FilesLoaded,
                )
            }
            Message::ToggleFavorite(path, starred) => {
                let Some(catalog) = self.catalog.clone() else {
                    self.status = String::from("The local metadata catalog is unavailable.");
                    return Task::none();
                };
                self.loading = true;
                let root = self.vault_root.clone();
                let directory = self.current_dir.clone();
                let search = self.search.clone();
                let section = self.section;
                Task::perform(
                    async move {
                        spawn_blocking(move || {
                            catalog
                                .set_starred(&path, starred)
                                .map_err(|error| error.to_string())?;
                            load_catalog_sync(&catalog, &root, &directory, &search, section, false)
                        })
                        .await
                        .map_err(|error| error.to_string())?
                    },
                    Message::FilesLoaded,
                )
            }
            Message::EnterDirectory(path) => {
                self.current_dir = PathBuf::from(path);
                self.section = Section::AllFiles;
                self.selected = None;
                self.search.clear();
                self.loading = true;
                self.refresh_task(false)
            }
            Message::NavigateTo(path) => {
                self.current_dir = path;
                self.section = Section::AllFiles;
                self.selected = None;
                self.loading = true;
                self.refresh_task(false)
            }
            Message::NavigateRoot => {
                self.current_dir.clear();
                self.section = Section::AllFiles;
                self.selected = None;
                self.search.clear();
                self.loading = true;
                self.refresh_task(false)
            }
            Message::NavigateUp => {
                self.current_dir.pop();
                self.selected = None;
                self.loading = true;
                self.refresh_task(false)
            }
            Message::Refresh => {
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
                perform_on_background(
                    import_files(root, directory, files),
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
                        self.refresh_task(true)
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
                let destination = self.current_dir.join(name);
                perform_on_background(
                    async move {
                        let vault = LocalVault::open(root)
                            .await
                            .map_err(|error| error.to_string())?;
                        vault
                            .create_directory(destination)
                            .await
                            .map_err(|error| error.to_string())?;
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
                perform_on_background(
                    async move {
                        let vault = LocalVault::open(root)
                            .await
                            .map_err(|error| error.to_string())?;
                        vault
                            .rename(&source_path, &destination)
                            .await
                            .map_err(|error| error.to_string())?;
                        if let Some(catalog) = catalog {
                            spawn_blocking(move || {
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
                let journal_path = normalize_path(Path::new(&path));
                self.confirm_delete = false;
                self.loading = true;
                perform_on_background(
                    async move {
                        let vault = LocalVault::open(&root)
                            .await
                            .map_err(|error| error.to_string())?;
                        vault
                            .remove(&path)
                            .await
                            .map_err(|error| error.to_string())?;
                        if let Some(catalog) = catalog {
                            spawn_blocking(move || {
                                catalog
                                    .record_remove(&journal_path, unix_time_ms())
                                    .map_err(|error| error.to_string())
                            })
                            .await
                            .map_err(|error| error.to_string())??;
                        }
                        Ok::<_, String>(String::from("Item deleted."))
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
                self.rename_name.clear();
                self.new_folder_name.clear();
                self.loading = true;
                self.refresh_task(true)
            }
        }
    }

    fn view(&self) -> Element<'_, Message> {
        let sidebar = self.sidebar();
        let main = self.main_panel();
        container(row![sidebar, main].spacing(0))
            .width(Length::Fill)
            .height(Length::Fill)
            .style(|_| container::Style::default().background(Color::from_rgb8(247, 248, 250)))
            .into()
    }

    fn sidebar(&self) -> Element<'_, Message> {
        let nav_button =
            |label: &'static str, icon_path: &'static str, section: Section, active: bool| {
                let icon_color = match section {
                    Section::AllFiles => Color::from_rgb8(70, 139, 244),
                    Section::Recents => Color::from_rgb8(127, 104, 232),
                    Section::Favorites => Color::from_rgb8(231, 157, 55),
                };
                button(
                    row![icon(icon_path, 18.0, icon_color), text(label).size(13),]
                        .align_y(Alignment::Center)
                        .spacing(12),
                )
                .width(Length::Fill)
                .style(if active {
                    button::secondary
                } else {
                    button::text
                })
                .on_press(Message::SectionChanged(section))
            };

        let storage_card = container(
            column![
                text("ON THIS DEVICE")
                    .size(10)
                    .color(Color::from_rgb8(121, 128, 139)),
                text(format_size(self.stats.used_bytes))
                    .size(23)
                    .color(Color::from_rgb8(30, 35, 43)),
                text(format!(
                    "{} files · {} folders",
                    self.stats.file_count, self.stats.folder_count
                ))
                .size(11)
                .color(Color::from_rgb8(110, 117, 128)),
                text("Available offline")
                    .size(10)
                    .color(Color::from_rgb8(140, 146, 156)),
            ]
            .spacing(8),
        )
        .padding(14)
        .width(Length::Fill)
        .style(card_style);

        container(
            column![
                row![
                    container(icon("assets/icons/cloud.svg", 32.0, Color::WHITE))
                        .padding([1, 1])
                        .style(|_| container::Style::default()),
                    column![
                        text("Cloud").size(21).color(Color::from_rgb8(25, 30, 38)),
                        text("PERSONAL DRIVE")
                            .size(9)
                            .color(Color::from_rgb8(129, 136, 147)),
                    ]
                    .spacing(1),
                ]
                .align_y(Alignment::Center)
                .spacing(10),
                rule::horizontal(1),
                text("LIBRARY")
                    .size(10)
                    .color(Color::from_rgb8(133, 140, 150)),
                nav_button(
                    "All Files",
                    "assets/icons/files.svg",
                    Section::AllFiles,
                    self.section == Section::AllFiles,
                ),
                nav_button(
                    "Recents",
                    "assets/icons/clock.svg",
                    Section::Recents,
                    self.section == Section::Recents,
                ),
                nav_button(
                    "Favorites",
                    "assets/icons/star.svg",
                    Section::Favorites,
                    self.section == Section::Favorites,
                ),
                Space::new().height(Length::Fill),
                text("STORAGE")
                    .size(10)
                    .color(Color::from_rgb8(133, 140, 150)),
                storage_card,
                text("Files are available on this device.")
                    .size(10)
                    .color(Color::from_rgb8(151, 157, 166)),
                text(format!("Cloud · {}", env!("CARGO_PKG_VERSION")))
                    .size(10)
                    .color(Color::from_rgb8(151, 157, 166)),
            ]
            .spacing(12)
            .padding([24, 18]),
        )
        .width(Length::Fixed(238.0))
        .height(Length::Fill)
        .style(|_| {
            container::Style::default().background(Color::WHITE).border(
                Border::default()
                    .color(Color::from_rgb8(232, 234, 238))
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
            Section::Recents => String::from("Files you opened recently"),
            Section::Favorites => String::from("Your starred files and folders"),
        };

        let header = row![
            column![
                text(title).size(28).color(Color::from_rgb8(27, 32, 40)),
                text(subtitle)
                    .size(12)
                    .color(Color::from_rgb8(130, 137, 147)),
            ]
            .spacing(4),
            Space::new().width(Length::Fill),
            text_input("Search your drive", &self.search)
                .on_input(Message::SearchChanged)
                .width(Length::Fixed(245.0)),
            button(
                row![
                    icon("assets/icons/upload.svg", 15.0, Color::WHITE),
                    text("Add files").size(12),
                ]
                .align_y(Alignment::Center)
                .spacing(8),
            )
            .style(button::primary)
            .on_press(Message::PickFiles),
        ]
        .align_y(Alignment::Center)
        .spacing(12);

        let mut breadcrumbs = row![
            button(text("Cloud").size(12))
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
                    breadcrumbs = breadcrumbs.push(text("/").size(12)).push(
                        button(text(name.to_string_lossy().to_string()).size(12))
                            .style(button::text)
                            .on_press(Message::NavigateTo(destination)),
                    );
                }
            }
        }

        let toolbar = row![
            button(text("←").size(15))
                .style(button::text)
                .on_press(Message::NavigateUp)
                .width(Length::Fixed(34.0)),
            breadcrumbs,
            Space::new().width(Length::Fill),
            text_input("New folder name", &self.new_folder_name)
                .on_input(Message::NewFolderNameChanged)
                .width(Length::Fixed(160.0)),
            button(text("New folder").size(11))
                .style(button::secondary)
                .on_press(Message::CreateFolder),
            button(text("↻").size(15))
                .style(button::text)
                .on_press(Message::Refresh),
        ]
        .spacing(8)
        .align_y(Alignment::Center);

        let mut file_rows = column![
            row![
                text("NAME").size(10).color(Color::from_rgb8(143, 149, 158)),
                Space::new().width(Length::Fill),
                text("MODIFIED")
                    .size(10)
                    .width(Length::Fixed(105.0))
                    .color(Color::from_rgb8(143, 149, 158)),
                text("SIZE")
                    .size(10)
                    .width(Length::Fixed(78.0))
                    .color(Color::from_rgb8(143, 149, 158)),
                text("").width(Length::Fixed(30.0)),
            ]
            .spacing(12)
            .padding([7, 12]),
        ]
        .spacing(4);

        for entry in &self.listing.entries {
            file_rows = file_rows.push(self.file_row(entry));
        }

        if self.listing.entries.is_empty() {
            file_rows = file_rows.push(
                container(
                    column![
                        Space::new().height(Length::Fixed(24.0)),
                        text(if self.loading {
                            "Loading your library…"
                        } else if self.search.is_empty() {
                            match self.section {
                                Section::AllFiles => "This folder is empty",
                                Section::Recents => "Nothing opened recently",
                                Section::Favorites => "No favorites yet",
                            }
                        } else {
                            "No matching items"
                        })
                        .size(17)
                        .color(Color::from_rgb8(67, 74, 84)),
                        text(if self.section == Section::AllFiles {
                            "Add files or create a folder to get started."
                        } else {
                            "Items will appear here as you use your drive."
                        })
                        .size(12)
                        .color(Color::from_rgb8(139, 145, 155)),
                        Space::new().height(Length::Fixed(24.0)),
                    ]
                    .spacing(8)
                    .align_x(Alignment::Center),
                )
                .width(Length::Fill)
                .padding(36),
            );
        }

        let table_content = column![
            container(file_rows)
                .width(Length::Fill)
                .padding(8),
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
                "Working…"
            } else {
                "●  Local library ready"
            })
            .size(10)
            .color(Color::from_rgb8(112, 126, 148)),
            Space::new().width(Length::Fill),
            text(&self.status)
                .size(10)
                .color(Color::from_rgb8(132, 139, 149)),
        ]
        .align_y(Alignment::Center);

        container(
            column![
                header,
                toolbar,
                row![
                    scrollable(table).height(Length::Fill).width(Length::Fill),
                    details,
                ]
                .spacing(16)
                .height(Length::Fill),
                footer,
            ]
            .spacing(18)
            .padding(28)
            .height(Length::Fill),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
    }

    fn file_row(&self, entry: &CatalogEntry) -> Element<'_, Message> {
        let is_selected = self.selected.as_deref() == Some(entry.relative_path.as_str());
        let icon_path = file_icon_path(&entry.name, entry.is_directory);
        let label = if entry.is_directory {
            "Folder"
        } else {
            file_type_label(&entry.name)
        };
        let action =
            if entry.is_directory && self.section == Section::AllFiles && self.search.is_empty() {
                Message::EnterDirectory(entry.relative_path.clone())
            } else {
                Message::SelectEntry(entry.relative_path.clone())
            };

        let row_button = button(
            row![
                icon(icon_path, 23.0, Color::WHITE),
                column![
                    text(entry.name.clone())
                        .size(13)
                        .color(Color::from_rgb8(38, 43, 51)),
                    text(label).size(10).color(Color::from_rgb8(139, 145, 155)),
                ]
                .spacing(2),
                Space::new().width(Length::Fill),
                text(relative_modified(entry.modified_unix_ms))
                    .size(11)
                    .width(Length::Fixed(105.0))
                    .color(Color::from_rgb8(116, 123, 133)),
                text(if entry.is_directory {
                    String::new()
                } else {
                    format_size(entry.size_bytes)
                })
                .size(11)
                .width(Length::Fixed(78.0))
                .color(Color::from_rgb8(116, 123, 133)),
            ]
            .spacing(12)
            .align_y(Alignment::Center)
            .padding([9, 12]),
        )
        .width(Length::Fill)
        .style(if is_selected {
            button::secondary
        } else {
            button::text
        })
        .on_press(action);

        let favorite_button = button(text(if entry.starred { "★" } else { "☆" }).size(17).color(
            if entry.starred {
                Color::from_rgb8(225, 164, 48)
            } else {
                Color::from_rgb8(160, 166, 175)
            },
        ))
        .style(button::text)
        .on_press(Message::ToggleFavorite(
            entry.relative_path.clone(),
            !entry.starred,
        ));

        container(
            row![row_button, favorite_button]
                .align_y(Alignment::Center)
                .spacing(4),
        )
        .width(Length::Fill)
        .padding([1, 2])
        .style(row_style)
        .into()
    }

    fn details_panel(&self) -> Element<'_, Message> {
        let selected = self.selected.as_ref().and_then(|path| {
            self.listing
                .entries
                .iter()
                .find(|entry| &entry.relative_path == path)
        });

        let content = if let Some(entry) = selected {
            column![
                text("DETAILS")
                    .size(10)
                    .color(Color::from_rgb8(140, 147, 157)),
                icon(
                    file_icon_path(&entry.name, entry.is_directory),
                    32.0,
                    Color::from_rgb8(67, 132, 226),
                ),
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
                Space::new().height(Length::Fixed(4.0)),
                text("RENAME")
                    .size(10)
                    .color(Color::from_rgb8(140, 147, 157)),
                text_input("New name", &self.rename_name).on_input(Message::RenameNameChanged),
                button(text("Save name").size(11))
                    .style(button::secondary)
                    .width(Length::Fill)
                    .on_press(Message::RenameSelected),
                button(text("Delete").size(11))
                    .style(button::text)
                    .width(Length::Fill)
                    .on_press(Message::RequestDelete),
                if self.confirm_delete {
                    column![
                        text("Delete this item?").size(12),
                        text("Folders with files are kept safe.").size(10),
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
                text("DETAILS")
                    .size(10)
                    .color(Color::from_rgb8(140, 147, 157)),
                Space::new().height(Length::Fixed(18.0)),
                text("Select an item")
                    .size(16)
                    .color(Color::from_rgb8(57, 64, 74)),
                text("Choose a file or folder to see its details and available actions.")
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
}

enum WatchStreamState {
    Start(PathBuf),
    Retry(PathBuf),
    Active(PathBuf, VaultWatcher, WatchReceiver),
}

fn watch_vault_stream(
    root: &Arc<Path>,
) -> Pin<Box<dyn iced::futures::Stream<Item = Message> + Send + 'static>> {
    use iced::futures::stream;

    Box::pin(stream::unfold(
        WatchStreamState::Start(root.to_path_buf()),
        |state| async move {
            match state {
                WatchStreamState::Start(root) => match VaultWatcher::watch(&root, 512) {
                    Ok((watcher, mut receiver)) => match receiver.recv_batch().await {
                        Some(batch) => Some((
                            Message::WatcherBatch(batch),
                            WatchStreamState::Active(root, watcher, receiver),
                        )),
                        None => Some((
                            Message::WatcherFailed(String::from("watch stream closed")),
                            WatchStreamState::Retry(root),
                        )),
                    },
                    Err(error) => Some((
                        Message::WatcherFailed(error.to_string()),
                        WatchStreamState::Retry(root),
                    )),
                },
                WatchStreamState::Retry(root) => {
                    futures_timer::Delay::new(Duration::from_secs(5)).await;
                    Some((
                        Message::WatcherFailed(String::from("retrying watcher startup")),
                        WatchStreamState::Start(root),
                    ))
                }
                WatchStreamState::Active(root, watcher, mut receiver) => {
                    match receiver.recv_batch().await {
                        Some(batch) => Some((
                            Message::WatcherBatch(batch),
                            WatchStreamState::Active(root, watcher, receiver),
                        )),
                        None => Some((
                            Message::WatcherFailed(String::from("watch stream closed")),
                            WatchStreamState::Retry(root),
                        )),
                    }
                }
            }
        },
    ))
}

async fn load_catalog(
    catalog: Catalog,
    root: PathBuf,
    directory: PathBuf,
    search: String,
    section: Section,
    scan: bool,
) -> Result<LoadedData, String> {
    spawn_blocking(move || load_catalog_sync(&catalog, &root, &directory, &search, section, scan))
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
) -> Result<(usize, Vec<String>), String> {
    let vault = LocalVault::open(root)
        .await
        .map_err(|error| error.to_string())?;
    let mut imported = 0usize;
    let mut skipped = Vec::new();

    for source in sources {
        let Some(name) = source.file_name() else {
            skipped.push(source.display().to_string());
            continue;
        };
        let destination = directory.join(name);
        match vault.import_file(&source, destination).await {
            Ok(()) => imported += 1,
            Err(error) => skipped.push(format!("{} ({error})", name.to_string_lossy())),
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

    #[cfg(target_os = "windows")]
    if let Some(local) = env::var_os("LOCALAPPDATA") {
        return PathBuf::from(local).join("Cloud").join("Vault");
    }

    #[cfg(target_os = "macos")]
    if let Some(home) = env::var_os("HOME") {
        return PathBuf::from(home)
            .join("Library")
            .join("Application Support")
            .join("Cloud")
            .join("Vault");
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

fn icon(path: &'static str, size: f32, color: Color) -> iced::widget::Svg<'static> {
    let file_name = Path::new(path).file_name().unwrap_or_default().to_owned();
    let resolved = env::var_os("CLOUD_ASSET_DIR")
        .map(PathBuf::from)
        .map(|directory| directory.join(&file_name))
        .or_else(|| {
            let executable = env::current_exe().ok()?;
            let bundled = executable
                .parent()?
                .join("assets")
                .join("icons")
                .join(&file_name);
            bundled.exists().then_some(bundled)
        })
        .unwrap_or_else(|| PathBuf::from(path));

    iced::widget::Svg::from_path(resolved)
        .width(Length::Fixed(size))
        .height(Length::Fixed(size))
        .style(move |_, _| iced::widget::svg::Style { color: Some(color) })
}

fn card_style(_: &Theme) -> container::Style {
    container::Style::default().background(Color::WHITE).border(
        Border::default()
            .color(Color::from_rgb8(231, 233, 237))
            .width(1.0)
            .rounded(13.0),
    )
}

fn row_style(_: &Theme) -> container::Style {
    container::Style::default().background(Color::WHITE).border(
        Border::default()
            .color(Color::from_rgb8(244, 245, 247))
            .width(0.5)
            .rounded(8.0),
    )
}

fn file_icon_path(name: &str, is_directory: bool) -> &'static str {
    if is_directory {
        return "assets/icons/folder.svg";
    }
    match Path::new(name)
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase()
        .as_str()
    {
        "pdf" => "assets/icons/pdf.svg",
        "doc" | "docx" | "odt" | "rtf" | "txt" | "md" => "assets/icons/document.svg",
        "png" | "jpg" | "jpeg" | "webp" | "gif" | "svg" | "heic" | "avif" => {
            "assets/icons/image.svg"
        }
        "mp4" | "mov" | "mkv" | "webm" | "avi" => "assets/icons/video.svg",
        "mp3" | "wav" | "flac" | "m4a" | "aac" | "ogg" => "assets/icons/audio.svg",
        "zip" | "7z" | "rar" | "tar" | "gz" | "bz2" | "xz" => "assets/icons/archive.svg",
        "rs" | "py" | "js" | "ts" | "tsx" | "jsx" | "go" | "json" | "toml" | "yaml" | "yml"
        | "html" | "css" | "sh" | "sql" | "java" | "c" | "cpp" | "h" => "assets/icons/code.svg",
        "csv" | "xls" | "xlsx" | "ods" => "assets/icons/spreadsheet.svg",
        "ppt" | "pptx" | "key" => "assets/icons/presentation.svg",
        _ => "assets/icons/files.svg",
    }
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
        "png" | "jpg" | "jpeg" | "webp" | "gif" | "svg" | "heic" | "avif" => "Image",
        "mp4" | "mov" | "mkv" | "webm" | "avi" => "Video",
        "mp3" | "wav" | "flac" | "m4a" | "aac" | "ogg" => "Audio",
        "zip" | "7z" | "rar" | "tar" | "gz" | "bz2" | "xz" => "Archive",
        "rs" => "Rust source",
        "py" => "Python source",
        "js" | "ts" | "tsx" | "jsx" => "JavaScript / TypeScript",
        "go" => "Go source",
        "java" => "Java source",
        "c" | "cpp" | "h" => "C/C++ source",
        "sql" => "SQL file",
        "yaml" | "yml" => "YAML file",
        "toml" => "TOML file",
        "json" => "JSON file",
        "csv" => "CSV spreadsheet",
        "xls" | "xlsx" | "ods" => "Spreadsheet",
        "ppt" | "pptx" | "key" => "Presentation",
        "md" => "Markdown",
        "txt" | "rtf" | "odt" => "Text document",
        "doc" | "docx" => "Word document",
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
mod icon_tests {
    use super::file_icon_path;

    #[test]
    fn common_file_types_have_distinct_color_icons() {
        assert_eq!(
            file_icon_path("Quarterly.PDF", false),
            "assets/icons/pdf.svg"
        );
        assert_eq!(
            file_icon_path("portrait.HEIC", false),
            "assets/icons/image.svg"
        );
        assert_eq!(
            file_icon_path("launch.MP4", false),
            "assets/icons/video.svg"
        );
        assert_eq!(
            file_icon_path("theme.FLAC", false),
            "assets/icons/audio.svg"
        );
        assert_eq!(
            file_icon_path("backup.ZIP", false),
            "assets/icons/archive.svg"
        );
        assert_eq!(file_icon_path("main.RS", false), "assets/icons/code.svg");
        assert_eq!(
            file_icon_path("budget.XLSX", false),
            "assets/icons/spreadsheet.svg"
        );
        assert_eq!(
            file_icon_path("slides.PPTX", false),
            "assets/icons/presentation.svg"
        );
    }

    #[test]
    fn folders_and_unknown_files_have_safe_fallbacks() {
        assert_eq!(file_icon_path("Photos", true), "assets/icons/folder.svg");
        assert_eq!(
            file_icon_path("data.unknown", false),
            "assets/icons/files.svg"
        );
    }
}
