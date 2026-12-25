use iced::{
    widget::{button, column, container, row, scrollable, text, text_input, Space},
    Alignment, Element, Length, Theme,
};

fn main() -> iced::Result {
    iced::application(App::default, App::update, App::view)
        .title(|_| String::from("Cloud"))
        .window_size((1180.0, 760.0))
        .theme(|_| Theme::Light)
        .run()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Section {
    AllFiles,
    Recents,
    Starred,
    Shared,
}

impl Section {
    fn title(self) -> &'static str {
        match self {
            Self::AllFiles => "All Files",
            Self::Recents => "Recents",
            Self::Starred => "Starred",
            Self::Shared => "Shared",
        }
    }

    fn includes(self, item: &FileItem) -> bool {
        match self {
            Self::AllFiles => true,
            Self::Recents => matches!(item.modified, "Today" | "Yesterday"),
            Self::Starred => item.starred,
            Self::Shared => item.shared,
        }
    }
}

#[derive(Debug, Clone)]
enum Message {
    Navigate(Section),
    SearchChanged(String),
    SelectFile(usize),
}

#[derive(Debug, Clone)]
struct FileItem {
    name: &'static str,
    kind: &'static str,
    modified: &'static str,
    size: &'static str,
    symbol: &'static str,
    starred: bool,
    shared: bool,
}

struct App {
    section: Section,
    query: String,
    selected: Option<usize>,
    files: Vec<FileItem>,
}

impl Default for App {
    fn default() -> Self {
        Self {
            section: Section::AllFiles,
            query: String::new(),
            selected: None,
            files: vec![
                FileItem {
                    name: "Design system",
                    kind: "Folder",
                    modified: "Today",
                    size: "—",
                    symbol: "▰",
                    starred: true,
                    shared: false,
                },
                FileItem {
                    name: "Product brief.pdf",
                    kind: "PDF document",
                    modified: "Yesterday",
                    size: "2.4 MB",
                    symbol: "▤",
                    starred: false,
                    shared: true,
                },
                FileItem {
                    name: "Research notes.md",
                    kind: "Markdown document",
                    modified: "Dec 22",
                    size: "18 KB",
                    symbol: "≡",
                    starred: true,
                    shared: true,
                },
                FileItem {
                    name: "Brand assets",
                    kind: "Folder",
                    modified: "Dec 20",
                    size: "—",
                    symbol: "▰",
                    starred: false,
                    shared: false,
                },
                FileItem {
                    name: "Launch plan.xlsx",
                    kind: "Spreadsheet",
                    modified: "Dec 18",
                    size: "640 KB",
                    symbol: "▦",
                    starred: false,
                    shared: true,
                },
                FileItem {
                    name: "Prototype.sketch",
                    kind: "Design file",
                    modified: "Dec 16",
                    size: "8.1 MB",
                    symbol: "◇",
                    starred: true,
                    shared: false,
                },
            ],
        }
    }
}

impl App {
    fn update(&mut self, message: Message) {
        match message {
            Message::Navigate(section) => {
                self.section = section;
                self.selected = None;
            }
            Message::SearchChanged(query) => {
                self.query = query;
                self.selected = None;
            }
            Message::SelectFile(index) => {
                self.selected = Some(index);
            }
        }
    }

    fn view(&self) -> Element<'_, Message> {
        let sidebar = container(
            column![
                text("CLOUD").size(13),
                text("Personal drive").size(12),
                column![
                    button(text("▦  All Files"))
                        .width(Length::Fill)
                        .on_press(Message::Navigate(Section::AllFiles)),
                    button(text("◷  Recents"))
                        .width(Length::Fill)
                        .on_press(Message::Navigate(Section::Recents)),
                    button(text("☆  Starred"))
                        .width(Length::Fill)
                        .on_press(Message::Navigate(Section::Starred)),
                    button(text("↗  Shared"))
                        .width(Length::Fill)
                        .on_press(Message::Navigate(Section::Shared)),
                ]
                .spacing(6),
                Space::new().height(Length::Fill),
                text("SYNC STATUS").size(11),
                text("Local preview").size(12),
                text("Remote sync is not enabled in 0.1.2").size(10),
            ]
            .spacing(14)
            .padding(20),
        )
        .width(Length::Fixed(224.0))
        .height(Length::Fill);

        let heading = row![
            column![
                text(self.section.title()).size(27),
                text("Your files, organised in one place.").size(12),
            ]
            .spacing(4),
            Space::new().width(Length::Fill),
            text_input("Search files", &self.query)
                .on_input(Message::SearchChanged)
                .width(Length::Fixed(240.0)),
        ]
        .align_y(Alignment::Center)
        .spacing(16);

        let query = self.query.to_lowercase();
        let list = self
            .files
            .iter()
            .enumerate()
            .filter(|(_, item)| {
                self.section.includes(item) && item.name.to_lowercase().contains(&query)
            })
            .fold(
                column![
                    row![
                        text("NAME").size(10),
                        Space::new().width(Length::Fill),
                        text("MODIFIED").size(10),
                        text("SIZE").size(10),
                    ]
                    .spacing(16)
                ]
                .spacing(8),
                |items, (index, item)| {
                    items.push(
                        button(
                            row![
                                text(item.symbol).size(18),
                                column![
                                    text(item.name).size(13),
                                    text(item.kind).size(11),
                                ]
                                .spacing(2),
                                Space::new().width(Length::Fill),
                                text(item.modified).size(11),
                                text(item.size).size(11),
                            ]
                            .align_y(Alignment::Center)
                            .spacing(14),
                        )
                        .width(Length::Fill)
                        .on_press(Message::SelectFile(index)),
                    )
                },
            );

        let detail = match self.selected.and_then(|index| self.files.get(index)) {
            Some(item) => column![
                text("DETAILS").size(11),
                text(item.symbol).size(32),
                text(item.name).size(16),
                text(item.kind).size(12),
                text(format!("Modified {}", item.modified)).size(11),
                text(format!("Size {}", item.size)).size(11),
                text("Preview data only").size(10),
            ]
            .spacing(12),
            None => column![
                text("DETAILS").size(11),
                text("Select a file").size(15),
                text("File metadata will appear here.").size(11),
            ]
            .spacing(12),
        };

        let workspace = container(
            column![
                heading,
                row![
                    container(scrollable(list).height(Length::Fill)).width(Length::Fill),
                    container(detail).width(Length::Fixed(220.0)).padding(16),
                ]
                .spacing(16)
                .height(Length::Fill),
                text("Preview workspace · sample rows · remote sync is not connected").size(10),
            ]
            .spacing(20)
            .padding(26),
        )
        .width(Length::Fill)
        .height(Length::Fill);

        container(row![sidebar, workspace])
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }
}
