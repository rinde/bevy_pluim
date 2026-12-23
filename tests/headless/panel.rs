//! `panel` tests.

use crate::helpers::{app_with_stack_child, headless_app, settle, single_entity_with};
use bevy::MinimalPlugins;
use bevy::a11y::AccessibilityNode;
use bevy::asset::AssetPlugin;
use bevy::camera::ClearColor;
use bevy::input::InputPlugin;
use bevy::picking::DefaultPickingPlugins;
use bevy::prelude::*;
use bevy::ui_widgets::Activate;
use bevy::window::WindowPlugin;
use bevy_pluim::WidgetsPlugin;
use bevy_pluim::icon_button::IconButtonRefs;
use bevy_pluim::label::Label;
use bevy_pluim::panel::{Panel, PanelClosed, PanelRefs};
use bevy_pluim::stack::{StackChildSpawner, StackItem};
use bevy_pluim::theme::Theme;

#[test]
fn a_panel_scene_with_an_invalid_maximum_body_height_fails_to_build_and_spawns_no_panel() {
    for height in [f32::NAN, f32::INFINITY, 0.0, -5.0] {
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
        let result = app
            .world_mut()
            .spawn_scene(bsn! { Panel { title: "Bad", max_body_height: {height} } });
        assert!(result.is_err(), "height {height} should not build");
        for _ in 0..3 {
            app.update();
        }
        let world = app.world_mut();
        assert_eq!(world.query::<&Panel>().iter(world).count(), 0);
        assert_eq!(world.query::<&PanelRefs>().iter(world).count(), 0);
    }
}

fn spawn_real_panel_scene(spawner: In<StackChildSpawner>, mut commands: Commands) {
    spawner.spawn_scene(&mut commands, bsn! { Panel { title: "Trains" } });
}

#[test]
fn a_panel_scene_spawned_through_a_stack_keeps_its_own_width() {
    let mut app =
        app_with_stack_child(|world| StackItem::new(world.register_system(spawn_real_panel_scene)));
    let panel = single_entity_with::<Panel>(&mut app);
    let width = app.world().entity(panel).get::<Node>().unwrap().width;
    assert_eq!(width, Val::Px(bevy_pluim::panel::PANEL_WIDTH_PX));
}

#[derive(Resource, Default)]
struct PanelsClosed(Vec<Entity>);

#[test]
fn a_panel_spawns_its_header_parts_and_hides_the_empty_sections() {
    let mut app = headless_app();
    let icon: Handle<Image> = bevy::asset::uuid_handle!("1c7d2e3f-4051-4b62-9c73-8d94ea5f6a07");
    let panel = app
        .world_mut()
        .spawn(
            Panel::new("Trains")
                .with_subtitle("4 on the network")
                .with_close_icon(icon.clone()),
        )
        .id();
    app.update();
    app.update();

    let refs = *app.world().get::<PanelRefs>(panel).unwrap();
    let text = |app: &App, e: Entity| app.world().get::<Text>(e).unwrap().0.clone();
    let display = |app: &App, e: Entity| app.world().get::<Node>(e).unwrap().display;
    assert_eq!(text(&app, refs.title()), "Trains");
    assert_eq!(text(&app, refs.subtitle()), "4 on the network");
    assert_eq!(display(&app, refs.subtitle()), Display::Flex);
    assert_eq!(display(&app, refs.close()), Display::Flex);
    let close_icon = app
        .world()
        .get::<IconButtonRefs>(refs.close())
        .unwrap()
        .icon();
    assert_eq!(
        app.world().get::<ImageNode>(close_icon).unwrap().image,
        icon
    );
    assert_eq!(display(&app, refs.strip()), Display::None);
    assert_eq!(display(&app, refs.footer()), Display::None);
    assert_eq!(
        app.world()
            .get::<Node>(refs.scroll_area())
            .unwrap()
            .max_height,
        // The 620 px of the body plus the 12 px corner radius it stops short of the bottom edge.
        Val::Px(632.0)
    );

    let footer_text = app
        .world_mut()
        .spawn((Label::caption("Pick a train."), ChildOf(refs.footer())))
        .id();
    app.update();
    assert_eq!(display(&app, refs.footer()), Display::Flex);
    app.world_mut().despawn(footer_text);
    app.update();
    assert_eq!(display(&app, refs.footer()), Display::None);

    let plain = app.world_mut().spawn(Panel::new("Stops")).id();
    app.update();
    app.update();
    let plain_refs = *app.world().get::<PanelRefs>(plain).unwrap();
    assert_eq!(display(&app, plain_refs.subtitle()), Display::None);
    assert_eq!(display(&app, plain_refs.close()), Display::None);
}

#[test]
fn a_panel_body_stops_a_corner_radius_short_of_the_bottom_unless_a_footer_holds_the_corner() {
    let mut app = headless_app();
    let radius = app.world().get_resource::<Theme>().unwrap().panel_radius;
    let panel = app.world_mut().spawn(Panel::new("Trains")).id();
    app.update();
    app.update();
    let refs = *app.world().get::<PanelRefs>(panel).unwrap();
    let margin = |app: &App| {
        app.world()
            .get::<Node>(refs.scroll_area())
            .unwrap()
            .margin
            .bottom
    };
    assert_ne!(radius, Val::ZERO);
    assert_eq!(margin(&app), radius);

    let footer_text = app
        .world_mut()
        .spawn((Label::caption("Pick a train."), ChildOf(refs.footer())))
        .id();
    app.update();
    assert_eq!(margin(&app), Val::ZERO);
    app.world_mut().despawn(footer_text);
    app.update();
    assert_eq!(margin(&app), radius);
}

#[test]
fn activating_the_close_button_of_a_panel_triggers_panel_closed_on_it() {
    let mut app = headless_app();
    app.init_resource::<PanelsClosed>();
    app.add_observer(|t: On<PanelClosed>, mut closed: ResMut<PanelsClosed>| {
        closed.0.push(t.event().event_target());
    });
    let panel = app
        .world_mut()
        .spawn(Panel::new("Warnings").with_close_icon(Handle::default()))
        .id();
    let other = app
        .world_mut()
        .spawn(Panel::new("Schedules").with_close_icon(Handle::default()))
        .id();
    app.update();
    app.update();

    let close = app.world().get::<PanelRefs>(panel).unwrap().close();
    app.world_mut().trigger(Activate { entity: close });
    app.update();

    assert_eq!(
        app.world().get_resource::<PanelsClosed>().unwrap().0,
        vec![panel]
    );
    assert!(app.world().get::<PanelRefs>(other).is_some());
}

#[test]
fn changing_the_subtitle_of_a_live_panel_updates_its_text() {
    let mut app = headless_app();
    let panel = app
        .world_mut()
        .spawn(Panel::new("Warnings").with_subtitle("3 open"))
        .id();
    app.update();
    app.update();
    let refs = *app.world().get::<PanelRefs>(panel).unwrap();
    let text = |app: &App, e: Entity| app.world().get::<Text>(e).unwrap().0.clone();
    assert_eq!(text(&app, refs.subtitle()), "3 open");

    app.world_mut()
        .entity_mut(panel)
        .insert(Panel::new("Alerts").with_subtitle("2 open"));
    app.update();
    app.update();
    assert_eq!(text(&app, refs.subtitle()), "2 open");
    assert_eq!(text(&app, refs.title()), "Alerts");
    assert_eq!(
        app.world().get::<Children>(refs.header()).unwrap().len(),
        3,
        "the parts are spawned once"
    );

    app.world_mut()
        .entity_mut(panel)
        .insert(Panel::new("Alerts"));
    app.update();
    app.update();
    assert_eq!(
        app.world().get::<Node>(refs.subtitle()).unwrap().display,
        Display::None
    );
}

#[test]
fn a_panels_close_button_is_named_close_unless_the_app_names_it() {
    let mut app = headless_app();
    let close_label = |app: &App, panel: Entity| {
        let close = app.world().get::<PanelRefs>(panel).unwrap().close();
        app.world()
            .get::<AccessibilityNode>(close)
            .unwrap()
            .label()
            .map(str::to_owned)
    };
    let plain = app
        .world_mut()
        .spawn(Panel::new("A").with_close_icon(Handle::default()))
        .id();
    let named = app
        .world_mut()
        .spawn(
            Panel::new("B")
                .with_close_icon(Handle::default())
                .with_close_name("Sluiten"),
        )
        .id();
    app.update();
    app.update();
    assert_eq!(close_label(&app, plain).as_deref(), Some("Close"));
    assert_eq!(close_label(&app, named).as_deref(), Some("Sluiten"));

    app.world_mut().entity_mut(plain).insert(
        Panel::new("A")
            .with_close_icon(Handle::default())
            .with_close_name("Fermer"),
    );
    app.update();
    app.update();
    assert_eq!(close_label(&app, plain).as_deref(), Some("Fermer"));

    app.world_mut()
        .entity_mut(plain)
        .insert(Panel::new("A").with_close_icon(Handle::default()));
    app.update();
    app.update();
    assert_eq!(close_label(&app, plain).as_deref(), Some("Close"));
}

#[test]
fn inserting_a_panel_again_keeps_its_parts_content_and_one_close_notification() {
    let mut app = headless_app();
    app.init_resource::<PanelsClosed>();
    app.add_observer(|t: On<PanelClosed>, mut closed: ResMut<PanelsClosed>| {
        closed.0.push(t.event().event_target());
    });
    let panel = app
        .world_mut()
        .spawn(Panel::new("Trains").with_close_icon(Handle::default()))
        .id();
    app.update();
    app.update();
    let refs = *app.world().get::<PanelRefs>(panel).unwrap();
    let content = app
        .world_mut()
        .spawn((Label::caption("Pick a train."), ChildOf(refs.footer())))
        .id();

    app.world_mut().entity_mut(panel).insert(
        Panel::new("Stops")
            .with_subtitle("6 stops")
            .with_close_icon(Handle::default())
            .with_close_name("Sluiten")
            .with_max_body_height(200.0)
            .unwrap(),
    );
    app.update();
    app.update();

    assert_eq!(*app.world().get::<PanelRefs>(panel).unwrap(), refs);
    assert_eq!(app.world().get::<Text>(refs.title()).unwrap().0, "Stops");
    assert_eq!(
        app.world().get::<Text>(refs.subtitle()).unwrap().0,
        "6 stops"
    );
    assert!(
        app.world()
            .get::<Children>(refs.footer())
            .unwrap()
            .contains(&content)
    );
    assert!(matches!(
        app.world().get::<Node>(refs.scroll_area()).unwrap().max_height,
        Val::Px(px) if (200.0..200.0 + 100.0).contains(&px)
    ));
    app.world_mut().trigger(Activate {
        entity: refs.close(),
    });
    app.update();
    assert_eq!(
        app.world().get_resource::<PanelsClosed>().unwrap().0,
        vec![panel],
        "one notification per activation"
    );
}

#[test]
fn inserting_a_panel_again_sets_the_body_maximum_height_and_keeps_the_corner_margin() {
    let mut app = headless_app();
    let radius = app.world().get_resource::<Theme>().unwrap().panel_radius;
    let radius_px = 12.0;
    assert_eq!(radius, Val::Px(radius_px));
    let panel = app.world_mut().spawn(Panel::new("Trains")).id();
    app.update();
    app.update();
    let refs = *app.world().get::<PanelRefs>(panel).unwrap();
    let area = |app: &App| {
        let node = app.world().get::<Node>(refs.scroll_area()).unwrap();
        (node.max_height, node.margin.bottom)
    };
    assert_eq!(area(&app), (Val::Px(620.0 + radius_px), radius));

    app.world_mut()
        .entity_mut(panel)
        .insert(Panel::new("Trains").with_max_body_height(150.0).unwrap());
    app.update();
    app.update();
    assert_eq!(area(&app), (Val::Px(150.0 + radius_px), radius));

    let footer_text = app
        .world_mut()
        .spawn((Label::caption("Pick a train."), ChildOf(refs.footer())))
        .id();
    app.update();
    assert_eq!(area(&app), (Val::Px(150.0), Val::ZERO));
    app.world_mut()
        .entity_mut(panel)
        .insert(Panel::new("Trains").with_max_body_height(90.0).unwrap());
    app.update();
    app.update();
    assert_eq!(area(&app), (Val::Px(90.0), Val::ZERO));

    app.world_mut().despawn(footer_text);
    app.update();
    app.world_mut()
        .entity_mut(panel)
        .insert(Panel::new("Trains").with_max_body_height(70.0).unwrap());
    app.update();
    app.update();
    assert_eq!(area(&app), (Val::Px(70.0 + radius_px), radius));
}

#[test]
fn inserting_a_panel_again_adds_and_removes_its_close_button() {
    let mut app = headless_app();
    let icon: Handle<Image> = bevy::asset::uuid_handle!("2d8e3f40-5162-4c73-8da4-9fa5fb607a18");
    let panel = app.world_mut().spawn(Panel::new("Trains")).id();
    app.update();
    app.update();
    let refs = *app.world().get::<PanelRefs>(panel).unwrap();
    let display = |app: &App| app.world().get::<Node>(refs.close()).unwrap().display;
    assert_eq!(display(&app), Display::None);

    app.world_mut()
        .entity_mut(panel)
        .insert(Panel::new("Trains").with_close_icon(icon.clone()));
    app.update();
    app.update();
    assert_eq!(display(&app), Display::Flex);
    let close_icon = app
        .world()
        .get::<IconButtonRefs>(refs.close())
        .unwrap()
        .icon();
    assert_eq!(
        app.world().get::<ImageNode>(close_icon).unwrap().image,
        icon
    );

    app.world_mut()
        .entity_mut(panel)
        .insert(Panel::new("Trains"));
    app.update();
    app.update();
    assert_eq!(display(&app), Display::None);
    assert_eq!(*app.world().get::<PanelRefs>(panel).unwrap(), refs);
}

#[test]
fn a_panel_stays_labeled_by_its_title_after_it_is_inserted_again_with_other_parts() {
    let mut app = headless_app();
    let panel = app.world_mut().spawn(Panel::new("Trains")).id();
    app.update();
    app.update();
    let title = app.world().get::<PanelRefs>(panel).unwrap().title();

    app.world_mut().entity_mut(panel).insert(
        Panel::new("Stops")
            .with_subtitle("6 stops")
            .with_close_icon(Handle::default())
            .with_max_body_height(200.0)
            .unwrap(),
    );
    app.update();
    app.update();

    let node = app.world().get::<AccessibilityNode>(panel).unwrap();
    assert_eq!(node.role(), accesskit::Role::Group);
    assert_eq!(node.label(), None);
    assert_eq!(node.labelled_by(), [accesskit::NodeId(title.to_bits())]);
    assert_eq!(
        app.world().get::<PanelRefs>(panel).unwrap().title(),
        title,
        "the title is the same entity"
    );
    assert_eq!(app.world().get::<Text>(title).unwrap().0, "Stops");
}

#[test]
fn a_panel_is_a_group_labeled_by_its_title_which_follows_a_new_panel() {
    let mut app = headless_app();
    let panel = app.world_mut().spawn(Panel::new("Trains")).id();
    app.update();
    app.update();
    let node = |app: &App| {
        let node = app.world().get::<AccessibilityNode>(panel).unwrap();
        let title = app.world().get::<PanelRefs>(panel).unwrap().title();
        (
            node.role(),
            node.label().map(str::to_owned),
            node.labelled_by() == [accesskit::NodeId(title.to_bits())],
            app.world().get::<Text>(title).unwrap().0.clone(),
        )
    };
    assert_eq!(
        node(&app),
        (accesskit::Role::Group, None, true, "Trains".to_owned())
    );

    app.world_mut()
        .entity_mut(panel)
        .insert(Panel::new("Stops"));
    app.update();
    app.update();
    assert_eq!(
        node(&app),
        (accesskit::Role::Group, None, true, "Stops".to_owned())
    );
}

#[test]
fn a_panel_keeps_its_sections_and_corner_margin_across_theme_changes_and_quiet_frames() {
    let mut app = headless_app();
    let panel = app.world_mut().spawn(Panel::new("Trains")).id();
    settle(&mut app);
    let refs = *app.world().get::<PanelRefs>(panel).unwrap();
    let margin = |app: &App| {
        app.world()
            .get::<Node>(refs.scroll_area())
            .unwrap()
            .margin
            .bottom
    };
    let strip_text = app
        .world_mut()
        .spawn((Label::caption("Filter"), ChildOf(refs.strip())))
        .id();
    settle(&mut app);
    let display = |app: &App, e: Entity| app.world().get::<Node>(e).unwrap().display;
    assert_eq!(display(&app, refs.strip()), Display::Flex);
    app.world_mut().despawn(strip_text);
    settle(&mut app);
    assert_eq!(display(&app, refs.strip()), Display::None);

    let new_radius = Val::Px(20.0);
    app.world_mut()
        .get_resource_mut::<Theme>()
        .unwrap()
        .panel_radius = new_radius;
    settle(&mut app);
    assert_eq!(margin(&app), new_radius);
    assert_eq!(
        app.world()
            .get::<Node>(refs.scroll_area())
            .unwrap()
            .max_height,
        Val::Px(640.0)
    );

    app.world_mut()
        .entity_mut(panel)
        .insert(Panel::new("Trains").with_max_body_height(100.0).unwrap());
    settle(&mut app);
    assert_eq!(
        app.world()
            .get::<Node>(refs.scroll_area())
            .unwrap()
            .max_height,
        Val::Px(120.0)
    );
}

#[test]
fn two_inserts_of_a_panel_in_one_command_batch_build_one_set_of_parts_and_one_close_observer() {
    let mut app = headless_app();
    app.init_resource::<PanelsClosed>();
    app.add_observer(|t: On<PanelClosed>, mut closed: ResMut<PanelsClosed>| {
        closed.0.push(t.event().event_target());
    });
    let panel = app.world_mut().spawn_empty().id();
    let app_child = app
        .world_mut()
        .spawn((Node::default(), ChildOf(panel)))
        .id();
    app.world_mut().commands().queue(move |world: &mut World| {
        // Both inserts happen before the hooks' own commands run.
        world.insert_batch([
            (
                panel,
                Panel::new("First").with_close_icon(Handle::default()),
            ),
            (
                panel,
                Panel::new("Second").with_close_icon(Handle::default()),
            ),
        ]);
    });
    app.world_mut().flush();
    app.update();
    app.update();

    let refs = *app.world().get::<PanelRefs>(panel).unwrap();
    assert_eq!(app.world().get::<Children>(panel).unwrap().len(), 7);
    assert!(
        app.world()
            .get::<Children>(panel)
            .unwrap()
            .contains(&app_child)
    );
    assert_eq!(app.world().get::<Text>(refs.title()).unwrap().0, "Second");
    app.world_mut().trigger(Activate {
        entity: refs.close(),
    });
    app.update();
    assert_eq!(
        app.world().get_resource::<PanelsClosed>().unwrap().0,
        vec![panel],
        "one notification per activation"
    );
}
