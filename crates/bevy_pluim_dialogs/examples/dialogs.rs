//! Opens each native dialog on a key press, for checking by hand:
//! `O` the open picker, `S` the save picker, `Q` a question. Results go to the
//! log. Needs a window.

use bevy::prelude::*;
use bevy::tasks::{IoTaskPool, Task, futures::check_ready};
use bevy_pluim_dialogs::{
    Answer, FileFilter, Level, OpenOptions, Question, SaveOptions, ask, open_file, save_file,
};
use std::path::PathBuf;

fn main() {
    App::new()
        .add_plugins(DefaultPlugins)
        .add_systems(Update, (start, poll))
        .run();
}

/// A dialog in flight, and what to call it in the log.
#[derive(Component)]
enum Pending {
    Path(&'static str, Task<Option<PathBuf>>),
    Answer(Task<Answer>),
}

fn start(
    keys: Res<ButtonInput<KeyCode>>,
    pending: Query<(), With<Pending>>,
    mut commands: Commands,
) {
    if !pending.is_empty() {
        return;
    }
    let pool = IoTaskPool::get();
    let options = OpenOptions {
        title: Some("Pick a file".into()),
        filters: vec![FileFilter::new("Text", ["txt", "md"])],
        start_folder: std::env::current_dir().ok(),
    };
    if keys.just_pressed(KeyCode::KeyO) {
        commands.spawn(Pending::Path("open", pool.spawn(open_file(options))));
    } else if keys.just_pressed(KeyCode::KeyS) {
        let save = SaveOptions {
            picker: options,
            file_name: Some("note.txt".into()),
        };
        commands.spawn(Pending::Path("save", pool.spawn(save_file(save))));
    } else if keys.just_pressed(KeyCode::KeyQ) {
        let question =
            Question::new("Quit?", "Discard your changes?", Answer::No).with_level(Level::Warning);
        commands.spawn(Pending::Answer(pool.spawn(ask(question))));
    }
}

fn poll(mut pending: Query<(Entity, &mut Pending)>, mut commands: Commands) {
    for (entity, mut pending) in &mut pending {
        let done = match &mut *pending {
            Pending::Path(what, task) => check_ready(task).map(|path| info!("{what}: {path:?}")),
            Pending::Answer(task) => check_ready(task).map(|answer| info!("question: {answer:?}")),
        };
        if done.is_some() {
            commands.entity(entity).despawn();
        }
    }
}
