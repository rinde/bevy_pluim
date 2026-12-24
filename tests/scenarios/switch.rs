//! Scenario tests of `Switch`.

use bevy::prelude::*;

use crate::common::{spawn_camera_and_root, widgets_app};

#[test]
fn a_switch_thumb_slides_by_transform_and_leaves_its_node_alone() {
    use bevy::ui::Checked;
    use bevy_pluim::switch::{Switch, SwitchRefs};

    let mut app = widgets_app();
    let world = app.world_mut();
    let root = spawn_camera_and_root(world);
    let switch = world
        .spawn((Switch::new("Show signals"), ChildOf(root)))
        .id();
    let on = world
        .spawn((Switch::new("Show stations"), Checked, ChildOf(root)))
        .id();
    for _ in 0..3 {
        app.update();
    }
    let thumb_of = |app: &App, switch| app.world().get::<SwitchRefs>(switch).unwrap().thumb();
    let (thumb, on_thumb) = (thumb_of(&app, switch), thumb_of(&app, on));
    let x = |app: &App, thumb| {
        let at = app.world().get::<UiTransform>(thumb).unwrap().translation.x;
        match at {
            Val::Px(px) => Some(px),
            _ => None,
        }
        .unwrap()
    };
    // Spawned on, it shows on without a slide.
    let goal = x(&app, on_thumb);
    assert!(goal > 0.0);
    let node = app.world().get::<Node>(thumb).unwrap().clone();

    app.world_mut().entity_mut(switch).insert(Checked);
    app.update();
    let midway = x(&app, thumb);
    assert!(midway > 0.0 && midway < goal, "{midway}");
    for _ in 0..60 {
        app.update();
    }
    assert!((x(&app, thumb) - goal).abs() < f32::EPSILON);
    assert_eq!(app.world().get::<Node>(thumb), Some(&node));
}

/// Spawned from inside the schedule, after the switches' own systems and before the first layout.
#[test]
fn a_switch_that_is_new_and_on_does_not_slide_in() {
    use bevy::ui::{Checked, UiSystems};
    use bevy_pluim::switch::{Switch, SwitchRefs};

    #[derive(Resource)]
    struct Spawn(Entity);

    for checked_later in [false, true] {
        let mut app = widgets_app();
        let root = spawn_camera_and_root(app.world_mut());
        app.add_systems(
            PostUpdate,
            (move |spawn: Option<Res<Spawn>>, mut commands: Commands| {
                let Some(spawn) = spawn else {
                    return;
                };
                let mut switch = commands.entity(spawn.0);
                if checked_later {
                    switch.insert((Switch::new("p"), ChildOf(root)));
                    switch.insert(Checked);
                } else {
                    switch.insert((Switch::new("p"), Checked, ChildOf(root)));
                }
                commands.remove_resource::<Spawn>();
            })
            .before(UiSystems::Prepare),
        );
        app.update();
        let switch = app.world_mut().spawn_empty().id();
        app.insert_resource(Spawn(switch));
        for frame in 0..4 {
            app.update();
            let thumb = app.world().get::<SwitchRefs>(switch).unwrap().thumb();
            let at = app.world().get::<UiTransform>(thumb).unwrap().translation;
            assert_eq!(
                at.x,
                Val::Px(16.0),
                "checked later: {checked_later}, {frame}"
            );
        }
    }
}
