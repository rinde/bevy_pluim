//! `scene` tests.

use bevy::MinimalPlugins;
use bevy::asset::{AssetPlugin, HandleTemplate};
use bevy::camera::ClearColor;
use bevy::input::InputPlugin;
use bevy::picking::DefaultPickingPlugins;
use bevy::prelude::*;
use bevy::window::WindowPlugin;
use bevy_pluim::WidgetsPlugin;
use bevy_pluim::divider::Divider;
use bevy_pluim::icon_button::{IconButton, IconButtonSize, Tone};
use bevy_pluim::numeric_stepper::NumericStepper;
use bevy_pluim::panel::Panel;
use bevy_pluim::segmented_control::SegmentedControl;
use bevy_pluim::select::{Item, Selection};

#[test]
fn widgets_with_handles_and_scene_constructors_are_written_directly_in_a_scene() {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins);
    app.add_plugins(WindowPlugin {
        primary_window: None,
        ..default()
    });
    app.add_plugins(InputPlugin);
    app.add_plugins(DefaultPickingPlugins);
    app.add_plugins((AssetPlugin::default(), bevy::scene::ScenePlugin));
    app.init_resource::<ClearColor>();
    app.init_resource::<Assets<Image>>();
    app.add_plugins(WidgetsPlugin);
    app.finish();
    app.cleanup();
    let icon = app
        .world_mut()
        .get_resource_mut::<Assets<Image>>()
        .unwrap()
        .add(Image::default());
    app.world_mut()
        .spawn_scene(bsn! {
            Node
            Children [
                IconButton { icon: {icon.clone()}, name: "Close", size: IconButtonSize::Large, tone: Tone::Danger }
                --
                Panel { title: "Trains", close_icon: {HandleTemplate::Handle(icon.clone())} }
                --
                NumericStepper { decrease_name: "Lower" }
                --
                @{Divider::vertical_scene()}
                --
                SegmentedControl
                @{Selection::builder().one().scene_with_items(["Auto", "Manual"].map(Item::new))}
            ]
        })
        .unwrap();
    for _ in 0..3 {
        app.update();
    }
    let world = app.world_mut();
    let button = world
        .query::<&IconButton>()
        .iter(world)
        .find(|button| button.tone == Tone::Danger)
        .unwrap();
    assert_eq!(button.icon, icon);
    assert_eq!(button.name, "Close");
    assert_eq!(button.size, IconButtonSize::Large);
    let panel = world.query::<&Panel>().single(world).unwrap();
    assert_eq!(panel.close_icon.as_ref(), Some(&icon));
    assert!((panel.max_body_height() - Panel::new("").max_body_height()).abs() < f32::EPSILON);
    let stepper = world.query::<&NumericStepper>().single(world).unwrap();
    assert_eq!(stepper.decrease_name, "Lower");
    assert_eq!(stepper.increase_name, "Increase");
    assert_eq!(
        world
            .query::<(&Divider, &Node)>()
            .iter(world)
            .filter(|(_, node)| node.width == Val::Px(1.0))
            .count(),
        1
    );
    let selection = world.query::<&Selection>().single(world).unwrap();
    assert!(matches!(selection, Selection::Value(_)));
    assert_eq!(world.query::<&Item<String>>().iter(world).count(), 2);
}
