pub mod actions;
pub mod shell;
pub mod theme;
pub mod views;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AppPage {
    #[default]
    Tasks,
    WebDav,
    Updater,
    Settings,
}

impl AppPage {
    pub fn label(self) -> &'static str {
        match self {
            Self::Tasks => "任务清单",
            Self::WebDav => "WebDAV 同步",
            Self::Updater => "应用更新",
            Self::Settings => "外观与存储",
        }
    }
}
