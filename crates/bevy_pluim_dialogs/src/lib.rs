//! Native dialogs for a Bevy app: file pickers to open, to save and to export a
//! file, and a Yes/No question.
//!
//! The crate knows no Bevy and no application state. Each dialog is an `async`
//! function returning a [`Send`] future; the app spawns it on a task pool (for
//! example `IoTaskPool::get().spawn(open_file(options))`) and polls the
//! resulting `Task` with `bevy_tasks::futures::check_ready`, so no frame
//! blocks. A future, rather than a `Task`, because creating a `Task` needs an
//! initialised pool and the app already owns that choice.
//!
//! On desktop the dialogs are [rfd](https://docs.rs/rfd)'s. On Linux the
//! `xdg-portal` feature (on by default) asks the desktop portal instead of
//! linking GTK. rfd has no iOS backend, so on `target_os = "ios"` the dialogs
//! are `UIKit`'s:
//!
//! - **Question**: a `UIAlertController` with the title, the text and a Yes and
//!   a No button; [`Question::safe_answer`]'s is styled as cancel.
//! - **Open**: a `UIDocumentPickerViewController` over the filters' types,
//!   starting in the start folder. The system copies the picked file into the
//!   app's temporary folder, so the path answered is readable at once, with no
//!   security-scoped access to keep or release.
//! - **Save**: iOS has no save picker over an app's own folder, so a
//!   `UIAlertController` asks for the name in a text field prefilled with
//!   [`SaveOptions::file_name`]. The answer is the start folder (the temporary
//!   folder when there is none) joined with the name and the first extension of
//!   the filters; the app writes the file.
//! - **Export**: a `UIDocumentPickerViewController` that copies an existing file
//!   to the place the user picks, such as a folder in the Files app.
//!
//! A [`FileFilter`] lists [`FileType`]s. Every backend takes extensions; only
//! iOS takes type identifiers, and desktop leaves them out. Give an extension
//! next to an identifier for the file to be pickable everywhere. On iOS an
//! identifier is one the app declares in its `Info.plist`
//! (`UTExportedTypeDeclarations` or `UTImportedTypeDeclarations`), and a
//! compound extension such as `tar.gz` offers every `gz` file. A picker whose
//! filters name no type it can use offers any file. Button titles are English.

#[cfg(any(target_os = "ios", test))]
#[expect(
    clippy::redundant_pub_crate,
    reason = "`pub` here would trip `unreachable_pub`"
)]
mod mapping;
#[cfg(any(target_os = "ios", test))]
#[expect(
    clippy::redundant_pub_crate,
    reason = "`pub` here would trip `unreachable_pub`"
)]
mod oneshot;

use std::io;
use std::path::{Path, PathBuf};

/// One kind of file a [`FileFilter`] offers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FileType {
    /// A file name extension, with or without a leading dot: `"png"`,
    /// `".png"` or `"tar.gz"`.
    Extension(String),
    /// A type identifier such as `"com.example.map"`. Only iOS uses it.
    Identifier(String),
}

impl FileType {
    /// The [`FileType::Extension`] of `extension`.
    #[must_use]
    pub fn extension(extension: impl Into<String>) -> Self {
        Self::Extension(extension.into())
    }

    /// The [`FileType::Identifier`] of `identifier`.
    #[must_use]
    pub fn identifier(identifier: impl Into<String>) -> Self {
        Self::Identifier(identifier.into())
    }

    /// The extension without leading dots, if this is a non-empty one.
    fn bare_extension(&self) -> Option<&str> {
        match self {
            Self::Extension(extension) => {
                Some(extension.trim_start_matches('.')).filter(|extension| !extension.is_empty())
            }
            Self::Identifier(_) => None,
        }
    }
}

/// A named group of file types in a picker's filter list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileFilter {
    /// What the picker shows, such as `"Images"`.
    pub name: String,
    /// The types of file the filter offers.
    pub types: Vec<FileType>,
}

impl FileFilter {
    /// A filter called `name` over `types`.
    #[must_use]
    pub fn new(name: impl Into<String>, types: impl IntoIterator<Item = FileType>) -> Self {
        Self {
            name: name.into(),
            types: types.into_iter().collect(),
        }
    }
}

/// What the open picker is asked for.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OpenOptions {
    /// The picker's title, if the platform shows one.
    pub title: Option<String>,
    /// The file types the user can pick; empty means any.
    pub filters: Vec<FileFilter>,
    /// The folder the picker starts in; the platform chooses when `None`.
    pub start_folder: Option<PathBuf>,
}

/// What the save picker is asked for.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SaveOptions {
    /// The title, filters and start folder, as for the open picker.
    pub picker: OpenOptions,
    /// The file name the picker suggests.
    pub file_name: Option<String>,
}

/// What the export picker is asked for.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ExportOptions {
    /// The picker's title, if the platform shows one.
    pub title: Option<String>,
    /// The file to export, which must already be written. The picker suggests
    /// its name.
    pub file: PathBuf,
    /// The folder the picker starts in; the platform chooses when `None`.
    pub start_folder: Option<PathBuf>,
}

/// How serious a [`Question`] is.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Level {
    /// Information; the default.
    #[default]
    Info,
    /// A warning, for a question about something that cannot be undone.
    Warning,
}

/// A button of a [`Question`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    /// The Yes button.
    Yes,
    /// The No button.
    No,
}

/// A Yes/No question.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Question {
    /// The dialog's title.
    pub title: String,
    /// The question itself.
    pub text: String,
    /// How serious the question is.
    pub level: Level,
    /// The answer that does no harm. It is the answer when the dialog is
    /// dismissed without a choice or cannot be shown, and a backend with a
    /// cancel style gives this button it.
    pub safe_answer: Answer,
}

impl Question {
    /// An info-level question whose safe answer is `safe_answer`.
    #[must_use]
    pub fn new(title: impl Into<String>, text: impl Into<String>, safe_answer: Answer) -> Self {
        Self {
            title: title.into(),
            text: text.into(),
            level: Level::Info,
            safe_answer,
        }
    }

    /// The same question at `level`.
    #[must_use]
    pub const fn with_level(mut self, level: Level) -> Self {
        self.level = level;
        self
    }
}

/// Shows the open picker; the chosen path, or `None` when the user cancels.
pub async fn open_file(options: OpenOptions) -> Option<PathBuf> {
    backend::open_file(options).await
}

/// Shows the save picker; the chosen path, or `None` when the user cancels.
pub async fn save_file(options: SaveOptions) -> Option<PathBuf> {
    backend::save_file(options).await
}

/// Shows the export picker, which copies [`ExportOptions::file`] elsewhere.
///
/// The file itself stays where it is. `true` when a copy was made, `false`
/// when the user cancels or the picker cannot be shown.
///
/// # Errors
///
/// No picker is shown when [`ExportOptions::file`] cannot be found or is not a
/// file. On desktop, also when the copy cannot be written; on iOS the system
/// writes it and reports its own failures to the user.
pub async fn export_file(options: ExportOptions) -> io::Result<bool> {
    require_file(&options.file)?;
    backend::export_file(options).await
}

/// Shows the question; the button chosen, or [`Question::safe_answer`] when the
/// dialog is dismissed.
pub async fn ask(question: Question) -> Answer {
    backend::ask(question).await
}

fn require_file(path: &Path) -> io::Result<()> {
    if std::fs::metadata(path)?.is_file() {
        Ok(())
    } else {
        Err(io::Error::new(io::ErrorKind::InvalidInput, "not a file"))
    }
}

/// The filters rfd is given: its extensions, without leading dots. A filter
/// left with none is omitted, as an empty one may match no file.
#[cfg(not(target_os = "ios"))]
fn extension_filters(filters: &[FileFilter]) -> Vec<(String, Vec<String>)> {
    filters
        .iter()
        .filter_map(|filter| {
            let extensions: Vec<String> = filter
                .types
                .iter()
                .filter_map(FileType::bare_extension)
                .map(str::to_owned)
                .collect();
            (!extensions.is_empty()).then(|| (filter.name.clone(), extensions))
        })
        .collect()
}

#[cfg(not(target_os = "ios"))]
#[expect(
    clippy::redundant_pub_crate,
    reason = "`pub` here would trip `unreachable_pub`"
)]
mod backend {
    use super::{
        Answer, ExportOptions, Level, OpenOptions, Question, SaveOptions, extension_filters,
    };
    use rfd::{
        AsyncFileDialog, AsyncMessageDialog, MessageButtons, MessageDialogResult, MessageLevel,
    };
    use std::io;
    use std::path::{Path, PathBuf};

    /// The rfd dialog for `options`: filters, start folder and title.
    pub(super) fn file_dialog(options: &OpenOptions) -> AsyncFileDialog {
        let mut dialog = AsyncFileDialog::new();
        if let Some(title) = &options.title {
            dialog = dialog.set_title(title.clone());
        }
        for (name, extensions) in extension_filters(&options.filters) {
            dialog = dialog.add_filter(name, &extensions);
        }
        if let Some(folder) = &options.start_folder {
            dialog = dialog.set_directory(folder);
        }
        dialog
    }

    /// The rfd dialog for a save picker: [`file_dialog`] plus the file name.
    pub(super) fn save_dialog(options: &SaveOptions) -> AsyncFileDialog {
        let dialog = file_dialog(&options.picker);
        match &options.file_name {
            Some(name) => dialog.set_file_name(name.clone()),
            None => dialog,
        }
    }

    /// What the save picker of an export is asked for: the file's own name.
    pub(super) fn export_save_options(options: &ExportOptions) -> SaveOptions {
        SaveOptions {
            picker: OpenOptions {
                title: options.title.clone(),
                filters: Vec::new(),
                start_folder: options.start_folder.clone(),
            },
            file_name: options
                .file
                .file_name()
                .map(|name| name.to_string_lossy().into_owned()),
        }
    }

    /// Writes the contents of `from` to `to`, which may be the same file.
    pub(super) fn copy_contents(from: &Path, to: &Path) -> io::Result<()> {
        // Not `fs::copy`, which empties the file when `to` is `from`.
        std::fs::write(to, std::fs::read(from)?)
    }

    pub(super) async fn open_file(options: OpenOptions) -> Option<PathBuf> {
        let handle = file_dialog(&options).pick_file().await?;
        Some(handle.path().to_path_buf())
    }

    pub(super) async fn save_file(options: SaveOptions) -> Option<PathBuf> {
        let handle = save_dialog(&options).save_file().await?;
        Some(handle.path().to_path_buf())
    }

    pub(super) async fn export_file(options: ExportOptions) -> io::Result<bool> {
        let Some(to) = save_file(export_save_options(&options)).await else {
            return Ok(false);
        };
        copy_contents(&options.file, &to)?;
        Ok(true)
    }

    pub(super) async fn ask(question: Question) -> Answer {
        let level = match question.level {
            Level::Info => MessageLevel::Info,
            Level::Warning => MessageLevel::Warning,
        };
        let result = AsyncMessageDialog::new()
            .set_title(question.title)
            .set_description(question.text)
            .set_level(level)
            .set_buttons(MessageButtons::YesNo)
            .show()
            .await;
        match result {
            MessageDialogResult::Yes => Answer::Yes,
            MessageDialogResult::No => Answer::No,
            _ => question.safe_answer,
        }
    }
}

#[cfg(target_os = "ios")]
#[expect(
    clippy::redundant_pub_crate,
    reason = "`pub` here would trip `unreachable_pub`"
)]
mod uikit;

#[cfg(target_os = "ios")]
use uikit as backend;

#[cfg(test)]
mod tests {
    #![expect(clippy::unwrap_used, reason = "tests may abort loudly")]

    use super::*;

    #[cfg(not(target_os = "ios"))]
    #[test]
    fn rfd_gets_the_extensions_without_leading_dots() {
        let filters = [FileFilter::new(
            "Images",
            [".png", "tar.gz", "", "."].map(FileType::extension),
        )];
        assert_eq!(
            extension_filters(&filters),
            [(
                "Images".to_owned(),
                vec!["png".to_owned(), "tar.gz".to_owned()]
            )]
        );
    }

    #[cfg(not(target_os = "ios"))]
    #[test]
    fn rfd_leaves_identifiers_out() {
        let filters = [FileFilter::new(
            "Maps",
            [
                FileType::identifier("com.example.map"),
                FileType::extension("map"),
            ],
        )];
        assert_eq!(
            extension_filters(&filters),
            [("Maps".to_owned(), vec!["map".to_owned()])]
        );
    }

    #[cfg(not(target_os = "ios"))]
    #[test]
    fn a_filter_without_extensions_is_omitted() {
        let filters = [
            FileFilter::new("Nothing", []),
            FileFilter::new("Maps", [FileType::identifier("com.example.map")]),
        ];
        assert_eq!(extension_filters(&filters), []);
    }

    #[test]
    fn a_question_is_info_until_told_otherwise() {
        let question = Question::new("t", "x", Answer::No);
        assert_eq!(question.level, Level::Info);
        assert_eq!(question.with_level(Level::Warning).level, Level::Warning);
    }

    #[cfg(not(target_os = "ios"))]
    #[test]
    fn the_rfd_dialogs_build_from_options() {
        let options = SaveOptions {
            picker: OpenOptions {
                title: Some("Save".into()),
                filters: vec![FileFilter::new("Map", [FileType::extension("map")])],
                start_folder: Some(PathBuf::from("/tmp")),
            },
            file_name: Some("a.map".into()),
        };
        // rfd dialogs cannot be inspected; building them must not panic.
        drop(backend::save_dialog(&options));
        drop(backend::file_dialog(&options.picker));
    }

    #[test]
    fn the_dialog_futures_can_move_to_a_task_pool() {
        fn is_send<T: Send + 'static>(_: &T) {}
        is_send(&open_file(OpenOptions::default()));
        is_send(&save_file(SaveOptions::default()));
        is_send(&export_file(ExportOptions::default()));
        is_send(&ask(Question::new("t", "x", Answer::No)));
    }

    /// An empty folder of this test's own.
    fn scratch_folder(name: &str) -> PathBuf {
        let folder =
            std::env::temp_dir().join(format!("pluim-dialogs-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        folder
    }

    #[test]
    fn only_an_existing_file_can_be_exported() {
        let folder = scratch_folder("require");
        let file = folder.join("a.txt");
        assert_eq!(
            require_file(&file).unwrap_err().kind(),
            io::ErrorKind::NotFound
        );
        assert_eq!(
            require_file(&folder).unwrap_err().kind(),
            io::ErrorKind::InvalidInput
        );
        std::fs::write(&file, "x").unwrap();
        require_file(&file).unwrap();
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[cfg(not(target_os = "ios"))]
    #[test]
    fn an_export_suggests_the_name_of_the_file() {
        let save = backend::export_save_options(&ExportOptions {
            title: Some("Export".into()),
            file: PathBuf::from("/tmp/maps/level.map"),
            start_folder: Some(PathBuf::from("/home")),
        });
        assert_eq!(save.file_name.as_deref(), Some("level.map"));
        assert_eq!(save.picker.title.as_deref(), Some("Export"));
        assert_eq!(save.picker.start_folder, Some(PathBuf::from("/home")));
    }

    #[cfg(not(target_os = "ios"))]
    #[test]
    fn exporting_copies_the_file_even_onto_itself() {
        let folder = scratch_folder("copy");
        let (from, to) = (folder.join("a.txt"), folder.join("b.txt"));
        std::fs::write(&from, "contents").unwrap();
        backend::copy_contents(&from, &to).unwrap();
        backend::copy_contents(&from, &from).unwrap();
        assert_eq!(std::fs::read_to_string(&from).unwrap(), "contents");
        assert_eq!(std::fs::read_to_string(&to).unwrap(), "contents");
        std::fs::remove_dir_all(folder).unwrap();
    }
}
