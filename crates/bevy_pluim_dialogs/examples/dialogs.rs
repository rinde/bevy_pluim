//! Opens each native dialog from a button or a key press, for checking by
//! hand: Open (`O`), Save (`S`), Export (`E`) and Question (`Q`). Export writes
//! a file in the temporary folder first. Results go to the log.
//! Needs a window; `just ios-dialogs` runs it in the iOS Simulator.

use bevy::prelude::*;
use bevy::tasks::{IoTaskPool, Task, futures::check_ready};
use bevy::window::{MonitorSelection, WindowMode};
use bevy_pluim_dialogs::{
    Answer, ExportOptions, FileFilter, FileType, Level, OpenOptions, Question, SaveOptions, ask,
    export_file, open_file, save_file,
};
use std::path::PathBuf;

fn main() {
    // A UIKit dialog is centered in the window, so on iOS it must fill the screen.
    let mode = if cfg!(target_os = "ios") {
        WindowMode::BorderlessFullscreen(MonitorSelection::Primary)
    } else {
        WindowMode::Windowed
    };
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window { mode, ..default() }),
            ..default()
        }))
        .add_systems(Startup, spawn_buttons)
        .add_systems(Update, (keys, poll))
        .run();
}

#[derive(Component, Clone, Copy, PartialEq, Eq)]
enum Dialog {
    Open,
    Save,
    Export,
    Question,
}

/// A dialog in flight, and what to call it in the log.
#[derive(Component)]
enum Pending {
    Path(&'static str, Task<Option<PathBuf>>),
    Export(Task<std::io::Result<bool>>),
    Answer(Task<Answer>),
}

fn spawn_buttons(mut commands: Commands) {
    commands.spawn(Camera2d);
    commands
        .spawn(Node {
            width: percent(100),
            height: percent(100),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            row_gap: px(24),
            ..default()
        })
        .with_children(|parent| {
            for (dialog, label) in [
                (Dialog::Open, "Open (O)"),
                (Dialog::Save, "Save (S)"),
                (Dialog::Export, "Export (E)"),
                (Dialog::Question, "Question (Q)"),
            ] {
                parent
                    .spawn((
                        dialog,
                        Node {
                            width: px(220),
                            padding: UiRect::all(px(16)),
                            justify_content: JustifyContent::Center,
                            ..default()
                        },
                        BackgroundColor(Color::srgb(0.25, 0.25, 0.3)),
                    ))
                    .with_child(Text::new(label))
                    .observe(click);
            }
        });
}

fn keys(keys: Res<ButtonInput<KeyCode>>, pending: Query<(), With<Pending>>, commands: Commands) {
    let dialog = if keys.just_pressed(KeyCode::KeyO) {
        Dialog::Open
    } else if keys.just_pressed(KeyCode::KeyS) {
        Dialog::Save
    } else if keys.just_pressed(KeyCode::KeyE) {
        Dialog::Export
    } else if keys.just_pressed(KeyCode::KeyQ) {
        Dialog::Question
    } else {
        return;
    };
    start(dialog, &pending, commands);
}

fn click(
    click: On<PointerClick>,
    dialogs: Query<&Dialog>,
    pending: Query<(), With<Pending>>,
    commands: Commands,
) {
    if let Ok(dialog) = dialogs.get(click.event_target()) {
        start(*dialog, &pending, commands);
    }
}

fn start(dialog: Dialog, pending: &Query<(), With<Pending>>, mut commands: Commands) {
    if !pending.is_empty() {
        return;
    }
    let pool = IoTaskPool::get();
    let options = OpenOptions {
        title: Some("Pick a file".into()),
        // Desktop takes the extensions only; iOS takes the identifier too.
        filters: vec![FileFilter::new(
            "Text",
            [
                FileType::extension("txt"),
                FileType::extension("md"),
                FileType::identifier("public.plain-text"),
            ],
        )],
        // An iOS app's working directory is `/`; with no start folder, save
        // answers a path in the app's temporary folder.
        start_folder: std::env::current_dir()
            .ok()
            .filter(|_| !cfg!(target_os = "ios")),
    };
    match dialog {
        Dialog::Open => {
            commands.spawn(Pending::Path("open", pool.spawn(open_file(options))));
        }
        Dialog::Save => {
            let save = SaveOptions {
                picker: options,
                file_name: Some("note.txt".into()),
            };
            commands.spawn(Pending::Path("save", pool.spawn(save_file(save))));
        }
        Dialog::Export => {
            let export = ExportOptions {
                title: Some("Export".into()),
                file: std::env::temp_dir().join("exported.txt"),
                start_folder: options.start_folder,
            };
            commands.spawn(Pending::Export(pool.spawn(async move {
                std::fs::write(&export.file, "Exported by the dialogs example.\n")?;
                export_file(export).await
            })));
        }
        Dialog::Question => {
            let question = Question::new("Quit?", "Discard your changes?", Answer::No)
                .with_level(Level::Warning);
            commands.spawn(Pending::Answer(pool.spawn(ask(question))));
        }
    }
}

fn poll(mut pending: Query<(Entity, &mut Pending)>, mut commands: Commands) {
    for (entity, mut pending) in &mut pending {
        let done = match &mut *pending {
            Pending::Path(what, task) => check_ready(task).map(|path| info!("{what}: {path:?}")),
            Pending::Export(task) => check_ready(task).map(|done| info!("export: {done:?}")),
            Pending::Answer(task) => check_ready(task).map(|answer| info!("question: {answer:?}")),
        };
        if done.is_some() {
            commands.entity(entity).despawn();
        }
    }
}
