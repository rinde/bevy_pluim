//! What the `UIKit` backend decides before and after a dialog: which types a
//! picker offers, where a typed name is saved and which answer a button is.
//! Plain functions, so the tests run on any host.

use super::{Answer, FileFilter, normalized_filters};
use std::path::{Path, PathBuf};

/// One type a picker is asked to offer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum TypeSpec {
    /// A file name extension, without the dot, to map to a type.
    Extension(String),
    /// A type identifier such as `com.example.map`, declared by the app.
    Identifier(String),
}

/// The types of `filters`, in order and without repeats. An entry with a dot
/// inside it is an identifier, the others are extensions.
pub(crate) fn type_specs(filters: &[FileFilter]) -> Vec<TypeSpec> {
    let mut specs = Vec::new();
    for (_, entries) in normalized_filters(filters) {
        for entry in entries {
            let spec = if entry.contains('.') {
                TypeSpec::Identifier(entry)
            } else {
                TypeSpec::Extension(entry)
            };
            if !specs.contains(&spec) {
                specs.push(spec);
            }
        }
    }
    specs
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
    let extension = type_specs(filters).into_iter().find_map(|spec| match spec {
        TypeSpec::Extension(extension) => Some(extension),
        TypeSpec::Identifier(_) => None,
    });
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

    #[test]
    fn extensions_and_identifiers_are_told_apart_and_not_repeated() {
        let filters = [
            FileFilter::new("Maps", [".map", "com.example.map"]),
            FileFilter::new("More", ["map", "txt"]),
        ];
        assert_eq!(
            type_specs(&filters),
            [
                TypeSpec::Extension("map".into()),
                TypeSpec::Identifier("com.example.map".into()),
                TypeSpec::Extension("txt".into()),
            ]
        );
    }

    #[test]
    fn no_filters_mean_no_types() {
        assert!(type_specs(&[]).is_empty());
    }

    #[test]
    fn a_saved_name_gets_the_first_extension() {
        let filters = [FileFilter::new("Map", ["com.example.map", "map", "bak"])];
        assert_eq!(
            save_path(Some(Path::new("/docs")), " level ", &filters),
            Some(PathBuf::from("/docs/level.map"))
        );
    }

    #[test]
    fn a_name_that_has_the_extension_keeps_it() {
        let filters = [FileFilter::new("Map", ["map"])];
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
        let identifiers_only = [FileFilter::new("Map", ["com.example.map"])];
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
