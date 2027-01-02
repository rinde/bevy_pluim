//! What the `UIKit` backend decides before and after a dialog: where it is
//! presented from, which pickers never showed, which types a picker offers,
//! where a typed name is saved and which answer a button is.
//! Plain functions, so the tests run on any host.

use super::{Answer, FileFilter, FileType};
use std::path::{Path, PathBuf};

/// The controller to present from: the last one `presented` leads to from
/// `root`, stopping before one that is `dismissing`.
pub(crate) fn topmost<C>(
    root: C,
    presented: impl Fn(&C) -> Option<C>,
    dismissing: impl Fn(&C) -> bool,
) -> C {
    let mut top = root;
    while let Some(next) = presented(&top).filter(|next| !dismissing(next)) {
        top = next;
    }
    top
}

/// Removes and returns the `sought` entry unless it is `shown`.
pub(crate) fn take_hidden<E>(
    entries: &mut Vec<E>,
    sought: impl Fn(&E) -> bool,
    shown: impl Fn(&E) -> bool,
) -> Option<E> {
    let index = entries.iter().position(sought)?;
    (!entries.get(index).is_some_and(shown)).then(|| entries.swap_remove(index))
}

/// The types of `filters` the picker is asked to offer, in order and without
/// repeats. It matches a file by the last part of its extension only, so
/// `tar.gz` asks for `gz`.
pub(crate) fn picker_types(filters: &[FileFilter]) -> Vec<FileType> {
    let mut types = Vec::new();
    for file_type in filters.iter().flat_map(|filter| &filter.types) {
        let file_type = match file_type {
            FileType::Extension(extension) => {
                FileType::extension(extension.rsplit('.').next().unwrap_or_default())
            }
            FileType::Identifier(identifier) => FileType::identifier(identifier),
        };
        let (FileType::Extension(text) | FileType::Identifier(text)) = &file_type;
        if !text.is_empty() && !types.contains(&file_type) {
            types.push(file_type);
        }
    }
    types
}

/// The file the save dialog answers for the name the user typed: `folder`
/// (the temporary folder when `None`) joined with the name, plus the first
/// extension of `filters` unless the name already ends with it. `None` for a
/// name that is empty, `.` or `..`; a `/` in the name becomes `_`, so the file
/// stays in `folder`.
pub(crate) fn save_path(
    folder: Option<&Path>,
    typed_name: &str,
    filters: &[FileFilter],
) -> Option<PathBuf> {
    let name = typed_name.trim().replace('/', "_");
    if matches!(name.as_str(), "" | "." | "..") {
        return None;
    }
    let extension = filters
        .iter()
        .flat_map(|filter| &filter.types)
        .find_map(FileType::bare_extension);
    let name = match extension {
        Some(extension)
            if !name
                .to_lowercase()
                .ends_with(&format!(".{}", extension.to_lowercase())) =>
        {
            format!("{name}.{extension}")
        }
        _ => name,
    };
    let folder = folder.map_or_else(std::env::temp_dir, Path::to_path_buf);
    Some(folder.join(name))
}

impl Answer {
    /// The other button.
    pub(crate) const fn opposite(self) -> Self {
        match self {
            Self::Yes => Self::No,
            Self::No => Self::Yes,
        }
    }
}

/// The answer for a tap on the button styled as cancel (`chose_safe`) or on
/// the other one.
pub(crate) const fn answer_for(safe_answer: Answer, chose_safe: bool) -> Answer {
    if chose_safe {
        safe_answer
    } else {
        safe_answer.opposite()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The topmost of the chain `0, 1, .., last`, `dismissed` being dismissed.
    fn top_of_chain(last: u8, dismissed: Option<u8>) -> u8 {
        topmost(0, |&c| (c < last).then(|| c + 1), |&c| dismissed == Some(c))
    }

    #[test]
    fn a_dialog_is_presented_from_the_last_presented_controller() {
        assert_eq!(top_of_chain(0, None), 0);
        assert_eq!(top_of_chain(2, None), 2);
    }

    #[test]
    fn a_controller_being_dismissed_and_those_above_it_are_skipped() {
        assert_eq!(top_of_chain(1, Some(1)), 0);
        assert_eq!(top_of_chain(3, Some(2)), 1);
    }

    #[test]
    fn only_the_sought_entry_that_is_not_shown_is_taken() {
        let mut entries = vec![(1, true), (2, false), (3, false)];
        let take = |entries: &mut Vec<(u8, bool)>, id| {
            take_hidden(entries, |entry| entry.0 == id, |entry| entry.1)
        };
        assert_eq!(take(&mut entries, 1), None);
        assert_eq!(take(&mut entries, 3), Some((3, false)));
        assert_eq!(take(&mut entries, 3), None);
        assert_eq!(entries, [(1, true), (2, false)]);
    }

    fn map_filter() -> FileFilter {
        FileFilter::new(
            "Map",
            [
                FileType::identifier("com.example.map"),
                FileType::extension(".map"),
                FileType::extension("bak"),
            ],
        )
    }

    #[test]
    fn the_picker_gets_both_kinds_without_repeats() {
        let filters = [
            map_filter(),
            FileFilter::new("More", ["map", "txt"].map(FileType::extension)),
        ];
        assert_eq!(
            picker_types(&filters),
            [
                FileType::identifier("com.example.map"),
                FileType::extension("map"),
                FileType::extension("bak"),
                FileType::extension("txt"),
            ]
        );
    }

    #[test]
    fn the_picker_gets_the_last_part_of_a_compound_extension() {
        let filters = [FileFilter::new(
            "Archives",
            [".tar.gz", "gz"].map(FileType::extension),
        )];
        assert_eq!(picker_types(&filters), [FileType::extension("gz")]);
    }

    #[test]
    fn an_entry_is_what_it_says_whatever_its_dots() {
        let filters = [FileFilter::new("Odd", [FileType::identifier("map")])];
        assert_eq!(picker_types(&filters), [FileType::identifier("map")]);
    }

    #[test]
    fn empty_entries_and_no_filters_mean_no_types() {
        assert!(picker_types(&[]).is_empty());
        let filters = [FileFilter::new(
            "Empty",
            [
                FileType::extension("."),
                FileType::extension(""),
                FileType::identifier(""),
            ],
        )];
        assert!(picker_types(&filters).is_empty());
    }

    #[test]
    fn a_saved_name_gets_the_first_extension() {
        assert_eq!(
            save_path(Some(Path::new("/docs")), " level ", &[map_filter()]),
            Some(PathBuf::from("/docs/level.map"))
        );
    }

    #[test]
    fn a_saved_name_gets_a_compound_extension_whole() {
        let filters = [FileFilter::new("Archive", [FileType::extension("tar.gz")])];
        assert_eq!(
            save_path(Some(Path::new("/docs")), "level", &filters),
            Some(PathBuf::from("/docs/level.tar.gz"))
        );
    }

    #[test]
    fn a_name_that_has_the_extension_keeps_it() {
        let filters = [FileFilter::new("Map", [FileType::extension("map")])];
        assert_eq!(
            save_path(Some(Path::new("/docs")), "Level.MAP", &filters),
            Some(PathBuf::from("/docs/Level.MAP"))
        );
    }

    #[test]
    fn without_an_extension_the_name_is_kept_as_typed() {
        assert_eq!(
            save_path(Some(Path::new("/docs")), "notes", &[]),
            Some(PathBuf::from("/docs/notes"))
        );
        let identifiers_only = [FileFilter::new(
            "Map",
            [FileType::identifier("com.example.map")],
        )];
        assert_eq!(
            save_path(Some(Path::new("/docs")), "notes", &identifiers_only),
            Some(PathBuf::from("/docs/notes"))
        );
    }

    #[test]
    fn without_a_start_folder_the_file_goes_to_the_temporary_folder() {
        assert_eq!(
            save_path(None, "a.txt", &[]),
            Some(std::env::temp_dir().join("a.txt"))
        );
    }

    #[test]
    fn an_empty_or_dot_name_saves_nothing() {
        for name in ["", "   ", ".", "..", " .. "] {
            assert_eq!(save_path(Some(Path::new("/docs")), name, &[]), None);
        }
    }

    #[test]
    fn a_slash_in_a_name_cannot_leave_the_folder() {
        assert_eq!(
            save_path(Some(Path::new("/docs")), "../x", &[]),
            Some(PathBuf::from("/docs/.._x"))
        );
    }

    #[test]
    fn the_safe_button_answers_the_safe_answer_and_the_other_its_opposite() {
        for safe in [Answer::Yes, Answer::No] {
            assert_eq!(answer_for(safe, true), safe);
            assert_ne!(answer_for(safe, false), safe);
        }
        assert_eq!(answer_for(Answer::No, false), Answer::Yes);
        assert_eq!(answer_for(Answer::Yes, false), Answer::No);
    }
}
