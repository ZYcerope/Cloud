use std::{
    env,
    path::{Component, PathBuf},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use cloud_storage::{DirectoryListing, LocalVault};
use iced::{
    Alignment, Element, Length, Task, Theme,
    widget::{Space, button, column, container, row, scrollable, text, text_input},
};
use rfd::AsyncFileDialog;

fn main() -> iced::Result {
    iced::application(App::boot, App::update, App::view)
        .title(|_| String::from("Cloud"))
        .window_size((1360.0, 860.0))
        .theme(|_| Theme::Light)
        .run()
}

#[derive(Debug, Clone)]
enum Message {
    FilesLoaded(Result<DirectoryListing, String>),
    SearchChanged(String),
    NewFolderNameChanged(String),
    RenameNameChanged(String),
    SelectEntry(String),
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
}

struct App {
    vault_root: PathBuf,
    current_dir: PathBuf,
    listing: DirectoryListing,
    search: String,
    new_folder_name: String,
    rename_name: String,
    selected: Option<String>,
    confirm_delete: bool,
    loading: bool,
    status: String,
}

impl App {
    fn boot() -> (Self, Task<Message>) {
        let vault_root = default_vault_root();
        let status = match std::fs::create_dir_all(&vault_root) {
            Ok(()) => String::from("Your files stay on this device until cloud sync is connected."),
            Err(error) => format!("Could not prepare local vault: {error}"),
        };

        let app = Self {
            vault_root,
            current_dir: PathBuf::new(),
            listing: DirectoryListing {
                entries: Vec::new(),
                truncated: false,
            },
            search: String::new(),
            new_folder_name: String::new(),
            rename_name: String::new(),
            selected: None,
            confirm_delete: false,
            loading: true,
            status,
        };
        let task = app.refresh_task();
        (app, task)
    }

    fn refresh_task(&self) -> Task<Message> {
        let root = self.vault_root.clone();
        let directory = self.current_dir.clone();
        Task::perform(load_directory(root, directory), Message::FilesLoaded)
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::FilesLoaded(result) => {
                self.loading = false;
                match result {
                    Ok(listing) => {
                        self.listing = listing;
                        self.status = format!(
                            "{} items in this folder{}",
                            self.listing.entries.len(),
                            if self.listing.truncated { " · showing first 2,000" } else { "" }
                        );
                        if self
                            .selected
                            .as_ref()
                            .is_some_and(|selected| !self.listing.entries.iter().any(|entry| &entry.relative_path == selected))
                        {
                            self.selected = None;
                        }
                    }
                    Err(error) => self.status = error,
                }
                Task::none()
            }
            Message::SearchChanged(search) => {
                self.search = search;
                Task::none()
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
                if let Some(entry) = self.listing.entries.iter().find(|entry| entry.relative_path == path) {
                    self.rename_name = entry.name.clone();
                }
                Task::none()
            }
            Message::EnterDirectory(path) => {
                self.current_dir = PathBuf::from(path);
                self.selected = None;
                self.search.clear();
                self.loading = true;
                self.refresh_task()
            }
            Message::NavigateTo(path) => {
                self.current_dir = path;
                self.selected = None;
                self.loading = true;
                self.refresh_task()
            }
            Message::NavigateRoot => {
                self.current_dir.clear();
                self.selected = None;
                self.loading = true;
                self.refresh_task()
            }
            Message::NavigateUp => {
                self.current_dir.pop();
                self.selected = None;
                self.loading = true;
                self.refresh_task()
            }
            Message::Refresh => {
                self.loading = true;
                self.refresh_task()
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
                Task::perform(import_files(root, directory, files), Message::ImportFinished)
            }
            Message::FilesPicked(_) => Task::none(),
            Message::ImportFinished(result) => {
                self.loading = false;
                match result {
                    Ok((count, skipped)) => {
                        self.status = if skipped.is_empty() {
                            format!("Imported {count} file(s) successfully.")
                        } else {
                            format!("Imported {count}; skipped {} file(s): {}", skipped.len(), skipped.join(", "))
                        };
                        self.loading = true;
                        self.refresh_task()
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
                    self.status = String::from("Enter a valid folder name without path separators.");
                    return Task::none();
                }
                self.loading = true;
                let root = self.vault_root.clone();
                let destination = self.current_dir.join(name);
                Task::perform(
                    async move {
                        let vault = LocalVault::open(root).await.map_err(|error| error.to_string())?;
                        vault.create_directory(destination).await.map_err(|error| error.to_string())?;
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
                let source_path = PathBuf::from(&source);
                let destination = source_path.parent().map(PathBuf::from).unwrap_or_default().join(name);
                self.loading = true;
                Task::perform(
                    async move {
                        let vault = LocalVault::open(root).await.map_err(|error| error.to_string())?;
                        vault.rename(source_path, destination).await.map_err(|error| error.to_string())?;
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
                self.confirm_delete = false;
                self.loading = true;
                Task::perform(
                    async move {
                        let vault = LocalVault::open(root).await.map_err(|error| error.to_string())?;
                        vault.remove(path).await.map_err(|error| error.to_string())?;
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
                self.refresh_task()
            }
        }
    }

    fn view(&self) -> Element<'_, Message> {
        let sidebar = container(
            column![
                row![
                    text("☁").size(28),
                    column![
                        text("Cloud").size(22),
                        text("PERSONAL DRIVE").size(10),
                    ]
                    .spacing(0),
                ]
                .align_y(Alignment::Center)
                .spacing(10),
                Space::new().height(22),
                text("LIBRARY").size(10),
                button(row![text("▦").size(16), text("All Files").size(13)].spacing(12))
                    .width(Length::Fill)
                    .style(button::secondary)
                    .on_press(Message::NavigateRoot),
                Space::new().height(Length::Fill),
                container(
                    column![
                        text("LOCAL VAULT").size(10),
                        text("Available offline").size(13),
                        text("Remote sync is not connected").size(10),
                    ]
                    .spacing(6)
                )
                .padding(12)
                .width(Length::Fill)
                .style(container::rounded_box),
            ]
            .spacing(14)
            .padding(22)
            .height(Length::Fill),
        )
        .width(Length::Fixed(238.0))
        .height(Length::Fill);

        let mut breadcrumbs = row![
            button(text("Cloud").size(12))
                .style(button::text)
                .on_press(Message::NavigateRoot),
        ]
        .spacing(8)
        .align_y(Alignment::Center);

        let mut accumulated = PathBuf::new();
        for component in self.current_dir.components() {
            if let Component::Normal(name) = component {
                accumulated.push(name);
                let destination = accumulated.clone();
                breadcrumbs = breadcrumbs
                    .push(text("/").size(12))
                    .push(
                        button(text(name.to_string_lossy().to_string()).size(12))
                            .style(button::text)
                            .on_press(Message::NavigateTo(destination)),
                    );
            }
        }

        let header = row![
            column![
                text("Your files").size(28),
                text("A calm space for everything you keep.").size(12),
            ]
            .spacing(4),
            Space::new().width(Length::Fill),
            text_input("Search this folder", &self.search)
                .on_input(Message::SearchChanged)
                .width(Length::Fixed(250.0)),
            button(text("Add files").size(12))
                .style(button::primary)
                .on_press(Message::PickFiles),
        ]
        .align_y(Alignment::Center)
        .spacing(12);

        let toolbar = row![
            button(text("←").size(15))
                .style(button::text)
                .on_press(Message::NavigateUp)
                .width(Length::Fixed(34.0)),
            breadcrumbs,
            Space::new().width(Length::Fill),
            text_input("Folder name", &self.new_folder_name)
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

        let query = self.search.to_lowercase();
        let visible = self
            .listing
            .entries
            .iter()
            .filter(|entry| entry.name.to_lowercase().contains(&query));

        let mut file_rows = column![
            row![
                text("NAME").size(10),
                Space::new().width(Length::Fill),
                text("MODIFIED").size(10).width(Length::Fixed(105.0)),
                text("SIZE").size(10).width(Length::Fixed(85.0)),
            ]
            .spacing(12)
            .padding([6, 12]),
        ]
        .spacing(4);

        let mut visible_count = 0usize;
        for entry in visible {
            visible_count += 1;
            let is_selected = self.selected.as_deref() == Some(entry.relative_path.as_str());
            let icon = if entry.is_directory { "▰" } else { file_symbol(&entry.name) };
            let type_label = if entry.is_directory { "Folder" } else { file_type_label(&entry.name) };
            let row_button = button(
                row![
                    text(icon).size(18).width(Length::Fixed(28.0)),
                    column![
                        text(entry.name.clone()).size(13),
                        text(type_label).size(10),
                    ]
                    .spacing(2),
                    Space::new().width(Length::Fill),
                    text(relative_modified(entry.modified_unix_ms))
                        .size(11)
                        .width(Length::Fixed(105.0)),
                    text(if entry.is_directory { "—".to_owned() } else { format_size(entry.size_bytes) })
                        .size(11)
                        .width(Length::Fixed(85.0)),
                ]
                .spacing(12)
                .align_y(Alignment::Center)
                .padding([9, 12]),
            )
            .width(Length::Fill)
            .style(if is_selected { button::secondary } else { button::text })
            .on_press(Message::SelectEntry(entry.relative_path.clone()));
            file_rows = file_rows.push(row_button);
        }

        if visible_count == 0 {
            file_rows = file_rows.push(
                container(
                    column![
                        text(if self.loading { "Loading your files…" } else { "This folder is empty" }).size(17),
                        text("Upload a file or create a folder to get started.").size(12),
                    ]
                    .spacing(8)
                    .align_x(Alignment::Center)
                )
                .width(Length::Fill)
                .padding(36),
            );
        }

        let table = container(
            column![
                container(file_rows)
                    .width(Length::Fill)
                    .padding(8),
                if self.listing.truncated {
                    text("Showing the first 2,000 entries in this folder.").size(10)
                } else {
                    text("").size(1)
                },
            ]
            .spacing(8),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .style(container::rounded_box);

        let details = if let Some(selected) = self
            .selected
            .as_ref()
            .and_then(|path| self.listing.entries.iter().find(|entry| &entry.relative_path == path))
        {
            column![
                text("DETAILS").size(10),
                text(if selected.is_directory { "▰" } else { file_symbol(&selected.name) }).size(34),
                text(selected.name.clone()).size(17),
                text(if selected.is_directory { "Folder" } else { file_type_label(&selected.name) }).size(11),
                if selected.is_directory {
                    button(text("Open folder").size(11))
                        .style(button::secondary)
                        .width(Length::Fill)
                        .on_press(Message::EnterDirectory(selected.relative_path.clone()))
                } else {
                    button(text("File preview unavailable").size(10))
                        .style(button::text)
                        .width(Length::Fill)
                        .on_press(Message::Refresh)
                },
                text(format!("Size · {}", if selected.is_directory { "—".to_owned() } else { format_size(selected.size_bytes) })).size(11),
                text(format!("Modified · {}", relative_modified(selected.modified_unix_ms))).size(11),
                Space::new().height(10),
                text("RENAME").size(10),
                text_input("New name", &self.rename_name)
                    .on_input(Message::RenameNameChanged),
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
                        text("Non-empty folders are kept safe.").size(10),
                        row![
                            button("Cancel").style(button::text).on_press(Message::CancelDelete),
                            button("Confirm").style(button::danger).on_press(Message::ConfirmDelete),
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
                text("DETAILS").size(10),
                Space::new().height(12),
                text("Select an item").size(16),
                text("Choose a file or folder to see its details and available actions.")
                    .size(11),
            ]
            .spacing(10)
        };

        let main = container(
            column![
                header,
                toolbar,
                row![
                    scrollable(table).height(Length::Fill).width(Length::Fill),
                    container(details)
                        .padding(16)
                        .width(Length::Fixed(235.0))
                        .height(Length::Fill)
                        .style(container::rounded_box),
                ]
                .spacing(16)
                .height(Length::Fill),
                row![
                    text(if self.loading { "Working…" } else { "●  Local vault ready" }).size(10),
                    Space::new().width(Length::Fill),
                    text(&self.status).size(10),
                ]
                .align_y(Alignment::Center),
            ]
            .spacing(18)
            .padding(28)
            .height(Length::Fill),
        )
        .width(Length::Fill)
        .height(Length::Fill);

        container(row![sidebar, main])
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }
}

async fn load_directory(root: PathBuf, directory: PathBuf) -> Result<DirectoryListing, String> {
    let vault = LocalVault::open(root)
        .await
        .map_err(|error| error.to_string())?;
    vault
        .list_directory(directory)
        .await
        .map_err(|error| error.to_string())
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
    if let Some(home) = env::var_os("HOME") {
        return PathBuf::from(home)
            .join(".local")
            .join("share")
            .join("Cloud")
            .join("Vault");
    }

    env::current_dir()
        .unwrap_or_else(|_| PathBuf::from("."))
        .join(".cloud-vault")
}

fn valid_item_name(name: &str) -> bool {
    if name.is_empty() || name == "." || name == ".." {
        return false;
    }
    let mut components = PathBuf::from(name).components();
    matches!(components.next(), Some(Component::Normal(_))) && components.next().is_none()
}

fn file_type_label(name: &str) -> &'static str {
    match PathBuf::from(name)
        .extension()
        .and_then(|extension| extension.to_str())
        .unwrap_or("")
        .to_ascii_lowercase()
        .as_str()
    {
        "pdf" => "PDF document",
        "png" | "jpg" | "jpeg" | "webp" | "gif" => "Image",
        "mp4" | "mov" | "mkv" => "Video",
        "mp3" | "wav" | "flac" => "Audio",
        "rs" | "py" | "js" | "ts" | "go" | "toml" | "json" | "md" | "txt" => "Document",
        "zip" | "7z" | "tar" | "gz" => "Archive",
        "xlsx" | "csv" => "Spreadsheet",
        "docx" | "doc" => "Word document",
        "pptx" | "ppt" => "Presentation",
        _ => "File",
    }
}

fn file_symbol(name: &str) -> &'static str {
    match PathBuf::from(name)
        .extension()
        .and_then(|extension| extension.to_str())
        .unwrap_or("")
        .to_ascii_lowercase()
        .as_str()
    {
        "pdf" => "▤",
        "png" | "jpg" | "jpeg" | "webp" | "gif" => "▧",
        "mp4" | "mov" | "mkv" => "▷",
        "mp3" | "wav" | "flac" => "♫",
        "zip" | "7z" | "tar" | "gz" => "▣",
        "xlsx" | "csv" => "▦",
        _ => "▤",
    }
}

fn format_size(bytes: u64) -> String {
    const KIB: u64 = 1024;
    const MIB: u64 = KIB * 1024;
    const GIB: u64 = MIB * 1024;

    if bytes >= GIB {
        format!("{:.1} GB", bytes as f64 / GIB as f64)
    } else if bytes >= MIB {
        format!("{:.1} MB", bytes as f64 / MIB as f64)
    } else if bytes >= KIB {
        format!("{:.0} KB", bytes as f64 / KIB as f64)
    } else {
        format!("{bytes} B")
    }
}

fn relative_modified(unix_ms: u64) -> &'static str {
    if unix_ms == 0 {
        return "Unknown";
    }
    let modified = UNIX_EPOCH + Duration::from_millis(unix_ms);
    match SystemTime::now().duration_since(modified) {
        Ok(elapsed) if elapsed < Duration::from_secs(24 * 60 * 60) => "Today",
        Ok(elapsed) if elapsed < Duration::from_secs(48 * 60 * 60) => "Yesterday",
        Ok(elapsed) if elapsed < Duration::from_secs(7 * 24 * 60 * 60) => "This week",
        Ok(_) => "Earlier",
        Err(_) => "In the future",
    }
}
