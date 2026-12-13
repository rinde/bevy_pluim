//! Native dialogs for a Bevy app: a file picker to open, a file picker to
//! save, and a Yes/No question.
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
//! linking GTK. rfd has no iOS backend, so on `target_os = "ios"` the crate
//! compiles without it: the pickers answer `None` and the question answers
//! [`Question::safe_answer`], until a `UIKit` backend replaces the stand-in.

use std::path::PathBuf;

/// A named group of file extensions in a picker's filter list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileFilter {
    /// What the picker shows, such as `"Images"`.
    pub name: String,
    /// The extensions, with or without a leading dot: `"png"` or `".png"`.
    pub extensions: Vec<String>,
}

impl FileFilter {
    /// A filter called `name` over `extensions`.
    #[must_use]
    pub fn new<S: Into<String>>(
        name: impl Into<String>,
        extensions: impl IntoIterator<Item = S>,
    ) -> Self {
        Self {
            name: name.into(),
            extensions: extensions.into_iter().map(Into::into).collect(),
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

/// Shows the question; the button chosen, or [`Question::safe_answer`] when the
/// dialog is dismissed.
pub async fn ask(question: Question) -> Answer {
    backend::ask(question).await
}

/// The filters a picker is given: leading dots and empty extensions dropped,
/// and a filter left with no extension omitted (rfd would show it as "all").
#[cfg(any(not(target_os = "ios"), test))]
fn normalized_filters(filters: &[FileFilter]) -> Vec<(String, Vec<String>)> {
    filters
        .iter()
        .filter_map(|filter| {
            let extensions: Vec<String> = filter
                .extensions
                .iter()
                .map(|extension| extension.trim_start_matches('.').to_owned())
                .filter(|extension| !extension.is_empty())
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
    use super::{Answer, Level, OpenOptions, Question, SaveOptions, normalized_filters};
    use rfd::{
        AsyncFileDialog, AsyncMessageDialog, MessageButtons, MessageDialogResult, MessageLevel,
    };
    use std::path::PathBuf;

    /// The rfd dialog for `options`: filters, start folder and title.
    pub(super) fn file_dialog(options: &OpenOptions) -> AsyncFileDialog {
        let mut dialog = AsyncFileDialog::new();
        if let Some(title) = &options.title {
            dialog = dialog.set_title(title.clone());
        }
        for (name, extensions) in normalized_filters(&options.filters) {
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

    pub(super) async fn open_file(options: OpenOptions) -> Option<PathBuf> {
        let handle = file_dialog(&options).pick_file().await?;
        Some(handle.path().to_path_buf())
    }

    pub(super) async fn save_file(options: SaveOptions) -> Option<PathBuf> {
        let handle = save_dialog(&options).save_file().await?;
        Some(handle.path().to_path_buf())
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
mod backend {
    use super::{Answer, OpenOptions, Question, SaveOptions, stand_in};
    use std::path::PathBuf;

    pub(super) async fn open_file(options: OpenOptions) -> Option<PathBuf> {
        stand_in::open_file(&options)
    }

    pub(super) async fn save_file(options: SaveOptions) -> Option<PathBuf> {
        stand_in::save_file(&options)
    }

    pub(super) async fn ask(question: Question) -> Answer {
        stand_in::ask(&question)
    }
}

/// The answers of the iOS stand-in, until the `UIKit` backend replaces it. Plain
/// functions, so the tests exercise them on any host.
#[cfg(any(target_os = "ios", test))]
#[expect(
    clippy::redundant_pub_crate,
    reason = "`pub` here would trip `unreachable_pub`"
)]
mod stand_in {
    use super::{Answer, OpenOptions, Question, SaveOptions};
    use std::path::PathBuf;

    /// No picker is shown, so nothing is chosen.
    pub(super) const fn open_file(_: &OpenOptions) -> Option<PathBuf> {
        None
    }

    /// No picker is shown, so nothing is chosen.
    pub(super) const fn save_file(_: &SaveOptions) -> Option<PathBuf> {
        None
    }

    /// No dialog is shown, so the safe answer stands.
    pub(super) const fn ask(question: &Question) -> Answer {
        question.safe_answer
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filters_lose_leading_dots_and_empty_extensions() {
        let filters = [FileFilter::new("Images", [".png", "jpg", "", "."])];
        assert_eq!(
            normalized_filters(&filters),
            [(
                "Images".to_owned(),
                vec!["png".to_owned(), "jpg".to_owned()]
            )]
        );
    }

    #[test]
    fn a_filter_without_extensions_is_omitted() {
        let filters = [
            FileFilter::new("Nothing", Vec::<String>::new()),
            FileFilter::new("Text", ["txt"]),
        ];
        let names: Vec<_> = normalized_filters(&filters)
            .into_iter()
            .map(|(name, _)| name)
            .collect();
        assert_eq!(names, ["Text"]);
    }

    #[test]
    fn the_stand_in_picks_nothing() {
        assert_eq!(stand_in::open_file(&OpenOptions::default()), None);
        assert_eq!(stand_in::save_file(&SaveOptions::default()), None);
    }

    #[test]
    fn the_stand_in_answers_the_safe_button() {
        for safe in [Answer::Yes, Answer::No] {
            let question =
                Question::new("Quit", "Discard changes?", safe).with_level(Level::Warning);
            assert_eq!(stand_in::ask(&question), safe);
        }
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
                filters: vec![FileFilter::new("Map", ["map"])],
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
        is_send(&ask(Question::new("t", "x", Answer::No)));
    }
}
