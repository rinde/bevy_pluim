//! `toolbar` tests.

use crate::helpers::{
    AppOwnedChild, activate, background, despawns_the_source_of_a_widget, five, headless_app,
    headless_app_with, node_display, points_a_live_selection_at_items_that_are_gone, press,
    replaces_a_source_by_an_empty_one, settle_frames, spawn_toolbar, toggle_theme, toolbar_buttons,
    toolbar_children, tools,
};
use bevy::a11y::AccessibilityNode;
use bevy::ecs::system::RunSystemOnce;
use bevy::input_focus::pointer_focus::PointerFocusPlugin;
use bevy::input_focus::{FocusCause, InputFocus};
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui::InteractionDisabled;
use bevy::window::{PrimaryWindow, Window};
use bevy_pluim::divider::Divider;
use bevy_pluim::icon_button::Tone;
use bevy_pluim::select::{Item, Selection, SelectionParam};
use bevy_pluim::theme::{DEFAULT_DARK_THEME_COLORS, DEFAULT_LIGHT_THEME_COLORS, Theme};
use bevy_pluim::toolbar::{
    Tool, Toolbar, ToolbarButton, ToolbarButtonRefs, ToolbarLabels, ToolbarStyle,
};
use bevy_pluim::tooltip::Tooltip;

fn selected_label(app: &App, selection_holder: Entity) -> Option<String> {
    let selection = app
        .world()
        .entity(selection_holder)
        .get::<Selection>()
        .unwrap();
    let item = selection.as_selection().unwrap().single()?;
    Some(
        app.world()
            .entity(item)
            .get::<Item<Tool>>()
            .unwrap()
            .data
            .label
            .clone(),
    )
}

#[test]
fn a_press_on_a_disabled_tool_leaves_the_focus_where_it_was() {
    let mut app = headless_app_with(|app| {
        app.add_plugins(PointerFocusPlugin);
    });
    app.world_mut().spawn((Window::default(), PrimaryWindow));
    let toolbar = spawn_toolbar(&mut app, ToolbarStyle::Filled, Selection::builder().one());
    let buttons = toolbar_buttons(&app, toolbar);
    app.world_mut()
        .entity_mut(buttons[1])
        .insert(InteractionDisabled);
    app.world_mut()
        .get_resource_mut::<InputFocus>()
        .unwrap()
        .set(buttons[0], FocusCause::Navigated);
    settle_frames(&mut app);
    let focus = |app: &App| app.world().get_resource::<InputFocus>().unwrap().get();

    press(&mut app, buttons[1]);
    settle_frames(&mut app);
    assert_eq!(focus(&app), Some(buttons[0]));

    app.world_mut()
        .entity_mut(toolbar)
        .insert(InteractionDisabled);
    settle_frames(&mut app);
    let elsewhere = app.world_mut().spawn(Node::default()).id();
    app.world_mut()
        .get_resource_mut::<InputFocus>()
        .unwrap()
        .set(elsewhere, FocusCause::Navigated);
    for &button in &buttons {
        press(&mut app, button);
        settle_frames(&mut app);
        assert_eq!(focus(&app), Some(elsewhere));
    }
}

#[test]
fn toolbar_buttons_always_have_the_children_of_their_toolbars_style() {
    let mut app = headless_app();
    let toolbar = spawn_toolbar(&mut app, ToolbarStyle::Filled, Selection::builder().one());
    let check = |app: &App, style: ToolbarStyle| {
        let buttons = toolbar_buttons(app, toolbar);
        assert!(!buttons.is_empty());
        for button in buttons {
            let refs = app.world().get::<ToolbarButtonRefs>(button).unwrap();
            assert_eq!(refs.style(), style);
            assert_eq!(refs.label().is_some(), style == ToolbarStyle::Filled);
            assert_eq!(refs.bar().is_some(), style == ToolbarStyle::Underlined);
            assert_eq!(
                app.world().get::<ToolbarButton>(button).unwrap().owner(),
                toolbar
            );
        }
    };
    check(&app, ToolbarStyle::Filled);
    app.world_mut()
        .entity_mut(toolbar)
        .insert(Toolbar::new(ToolbarStyle::Underlined));
    for _ in 0..3 {
        app.update();
    }
    check(&app, ToolbarStyle::Underlined);
}

#[test]
fn a_tool_with_a_key_hint_gets_a_positioned_hint_text_and_one_without_gets_none() {
    let mut app = headless_app();
    let root = app.world_mut().spawn(Node::default()).id();
    let toolbar = app
        .world_mut()
        .spawn((
            Toolbar::new(ToolbarStyle::Filled),
            Selection::builder().one().build_with_items(
                [
                    Tool::new(Handle::default(), "Select").with_key_hint("1"),
                    Tool::new(Handle::default(), "Rail"),
                ]
                .map(|data| Item { data }),
            ),
            ChildOf(root),
        ))
        .id();
    for _ in 0..3 {
        app.update();
    }
    let buttons = toolbar_buttons(&app, toolbar);
    let hint_of = |button: Entity| {
        app.world()
            .entity(button)
            .get::<ToolbarButtonRefs>()
            .unwrap()
            .hint()
    };
    let hint = hint_of(buttons[0]).unwrap();
    assert_eq!(hint_of(buttons[1]), None);
    let entity = app.world().entity(hint);
    assert_eq!(entity.get::<Text>().unwrap().0, "1");
    let node = entity.get::<Node>().unwrap();
    assert_eq!(node.position_type, PositionType::Absolute);
    assert_eq!((node.top, node.right), (Val::Px(5.0), Val::Px(7.0)));
    assert!((entity.get::<TextColor>().unwrap().0.alpha() - 0.6).abs() < 1e-6);
}

#[test]
fn a_toolbar_has_a_button_per_item_with_a_divider_between_groups() {
    let mut app = headless_app();
    let toolbar = spawn_toolbar(&mut app, ToolbarStyle::Filled, Selection::builder().one());

    let children = toolbar_children(&app, toolbar);
    assert_eq!(children.len(), 6);
    let is_divider = |e: Entity| app.world().entity(e).contains::<Divider>();
    assert_eq!(
        children.iter().map(|c| is_divider(*c)).collect::<Vec<_>>(),
        [false, true, false, false, true, false]
    );
    let buttons = toolbar_buttons(&app, toolbar);
    let colors = *app.world().get_resource::<Theme>().unwrap().colors();
    assert_eq!(background(&app, buttons[0]), colors.accent);
    assert_eq!(background(&app, buttons[1]), Color::NONE);
    let node = app.world().entity(buttons[0]).get::<Node>().unwrap();
    assert_eq!((node.width, node.height), (Val::Px(66.0), Val::Px(60.0)));
}

#[test]
fn clicking_a_tool_of_a_one_toolbar_selects_it_and_fills_it() {
    let mut app = headless_app();
    let toolbar = spawn_toolbar(&mut app, ToolbarStyle::Filled, Selection::builder().one());
    let buttons = toolbar_buttons(&app, toolbar);
    let colors = *app.world().get_resource::<Theme>().unwrap().colors();

    activate(&mut app, buttons[2]);
    assert_eq!(selected_label(&app, toolbar).as_deref(), Some("Signal"));
    assert_eq!(background(&app, buttons[2]), colors.accent);
    assert_eq!(background(&app, buttons[0]), Color::NONE);

    activate(&mut app, buttons[2]);
    assert_eq!(selected_label(&app, toolbar).as_deref(), Some("Signal"));
    assert_eq!(background(&app, buttons[2]), colors.accent);
}

#[test]
fn the_label_of_a_filled_button_is_its_text_and_takes_the_accent_text_color_when_active() {
    let mut app = headless_app();
    let toolbar = spawn_toolbar(&mut app, ToolbarStyle::Filled, Selection::builder().one());
    let buttons = toolbar_buttons(&app, toolbar);
    let colors = *app.world().get_resource::<Theme>().unwrap().colors();
    let label = |app: &App, b: Entity| {
        let refs = app.world().entity(b).get::<ToolbarButtonRefs>().unwrap();
        let e = app.world().entity(refs.label().unwrap());
        (
            e.get::<Text>().unwrap().0.clone(),
            e.get::<TextColor>().unwrap().0,
        )
    };
    assert_eq!(
        label(&app, buttons[0]),
        ("Select".into(), colors.accent_text)
    );
    assert_eq!(
        label(&app, buttons[1]),
        ("Rail".into(), colors.text_secondary)
    );
}

#[test]
fn clicking_the_open_panel_of_a_zero_or_one_toolbar_closes_it() {
    let mut app = headless_app();
    let toolbar = spawn_toolbar(
        &mut app,
        ToolbarStyle::Underlined,
        Selection::builder().zero_or_one(),
    );
    let buttons = toolbar_buttons(&app, toolbar);
    let colors = *app.world().get_resource::<Theme>().unwrap().colors();
    assert_eq!(selected_label(&app, toolbar), None);

    activate(&mut app, buttons[1]);
    assert_eq!(selected_label(&app, toolbar).as_deref(), Some("Rail"));
    assert_eq!(background(&app, buttons[1]), colors.accent_subtle);
    let refs = *app
        .world()
        .entity(buttons[1])
        .get::<ToolbarButtonRefs>()
        .unwrap();
    assert_eq!(node_display(&app, refs.bar().unwrap()), Display::Flex);

    activate(&mut app, buttons[1]);
    assert_eq!(selected_label(&app, toolbar), None);
    assert_eq!(background(&app, buttons[1]), Color::NONE);
    assert_eq!(node_display(&app, refs.bar().unwrap()), Display::None);
}

#[test]
fn a_selection_changed_through_the_selection_param_restyles_the_buttons() {
    let mut app = headless_app();
    let toolbar = spawn_toolbar(&mut app, ToolbarStyle::Filled, Selection::builder().one());
    let buttons = toolbar_buttons(&app, toolbar);
    let colors = *app.world().get_resource::<Theme>().unwrap().colors();
    let target = app
        .world()
        .entity(buttons[3])
        .get::<ToolbarButton>()
        .unwrap()
        .item();

    app.world_mut()
        .run_system_once(move |mut selections: SelectionParam| {
            selections.update_selection(toolbar, |s| s.set_selection([target]));
        })
        .unwrap();
    app.update();
    app.update();

    assert_eq!(background(&app, buttons[3]), colors.accent);
    assert_eq!(background(&app, buttons[0]), Color::NONE);
}

#[test]
fn a_toolbar_shares_a_selection_by_reference() {
    let mut app = headless_app();
    let root = app.world_mut().spawn(Node::default()).id();
    let selection = app
        .world_mut()
        .spawn(
            Selection::builder()
                .one()
                .build_with_items(tools().map(|data| Item { data })),
        )
        .id();
    let toolbar = app
        .world_mut()
        .spawn((
            Toolbar::new(ToolbarStyle::Filled),
            Selection::reference(selection),
            ChildOf(root),
        ))
        .id();
    app.update();
    app.update();
    app.update();
    let buttons = toolbar_buttons(&app, toolbar);
    assert_eq!(buttons.len(), 4);

    activate(&mut app, buttons[3]);

    assert_eq!(selected_label(&app, selection).as_deref(), Some("Train"));
    let colors = *app.world().get_resource::<Theme>().unwrap().colors();
    assert_eq!(background(&app, buttons[3]), colors.accent);
}

#[test]
fn a_toolbar_button_is_named_after_its_tool_for_assistive_tech() {
    let mut app = headless_app();
    let toolbar = spawn_toolbar(
        &mut app,
        ToolbarStyle::Underlined,
        Selection::builder().zero_or_one(),
    );
    let buttons = toolbar_buttons(&app, toolbar);
    let node = app
        .world()
        .entity(buttons[1])
        .get::<AccessibilityNode>()
        .unwrap();
    assert_eq!(node.label(), Some("Rail"));
}

#[test]
fn a_theme_change_restyles_the_toolbar() {
    let mut app = headless_app();
    let toolbar = spawn_toolbar(&mut app, ToolbarStyle::Filled, Selection::builder().one());
    let buttons = toolbar_buttons(&app, toolbar);

    toggle_theme(&mut app);
    app.update();
    app.update();

    assert_eq!(
        background(&app, buttons[0]),
        DEFAULT_DARK_THEME_COLORS.accent
    );
}

#[test]
fn hiding_the_tool_labels_shrinks_the_buttons_and_showing_them_restores_it() {
    let mut app = headless_app();
    let toolbar = spawn_toolbar(&mut app, ToolbarStyle::Filled, Selection::builder().one());
    let buttons = toolbar_buttons(&app, toolbar);
    let state = |app: &App| {
        let world = app.world();
        let node = world.entity(buttons[0]).get::<Node>().unwrap();
        let refs = world.entity(buttons[0]).get::<ToolbarButtonRefs>().unwrap();
        let label = world.entity(refs.label().unwrap()).get::<Node>().unwrap();
        (node.width, node.height, label.display)
    };
    assert_eq!(state(&app), (Val::Px(66.0), Val::Px(60.0), Display::Flex));

    app.world_mut()
        .entity_mut(toolbar)
        .insert(ToolbarLabels::Hidden);
    app.update();
    app.update();
    assert_eq!(state(&app), (Val::Px(56.0), Val::Px(52.0), Display::None));
    assert_eq!(toolbar_buttons(&app, toolbar), buttons);

    app.world_mut()
        .entity_mut(toolbar)
        .insert(ToolbarLabels::Shown);
    app.update();
    app.update();
    assert_eq!(state(&app), (Val::Px(66.0), Val::Px(60.0), Display::Flex));
}

#[test]
fn only_the_buttons_of_an_underlined_toolbar_have_a_tooltip_with_their_label() {
    let mut app = headless_app();
    let underlined = spawn_toolbar(
        &mut app,
        ToolbarStyle::Underlined,
        Selection::builder().zero_or_one(),
    );
    let filled = spawn_toolbar(&mut app, ToolbarStyle::Filled, Selection::builder().one());
    app.update();
    let rail = toolbar_buttons(&app, underlined)[1];
    assert_eq!(
        app.world().get::<Tooltip>(rail).map(|t| t.text.as_str()),
        Some("Rail")
    );
    for button in toolbar_buttons(&app, filled) {
        assert!(app.world().get::<Tooltip>(button).is_none());
    }
}

#[test]
fn a_danger_tool_gets_the_danger_colors_at_rest_hovered_and_active() {
    for style in [ToolbarStyle::Filled, ToolbarStyle::Underlined] {
        let mut app = headless_app();
        let root = app.world_mut().spawn(Node::default()).id();
        let toolbar = app
            .world_mut()
            .spawn((
                Toolbar::new(style),
                Selection::builder().zero_or_one().build_with_items([
                    Item {
                        data: Tool::new(Handle::default(), "Select"),
                    },
                    Item {
                        data: Tool::new(Handle::default(), "Bulldoze").with_tone(Tone::Danger),
                    },
                ]),
                ChildOf(root),
            ))
            .id();
        for _ in 0..3 {
            app.update();
        }
        let buttons = toolbar_buttons(&app, toolbar);
        let bulldoze = buttons[1];
        let tint = |app: &App, b: Entity| {
            let icon = app.world().get::<ToolbarButtonRefs>(b).unwrap().icon();
            app.world().get::<ImageNode>(icon).unwrap().color
        };
        let light = DEFAULT_LIGHT_THEME_COLORS;
        assert_eq!(background(&app, bulldoze), Color::NONE);

        app.world_mut().entity_mut(bulldoze).insert(Hovered(true));
        app.world_mut().run_schedule(Update);
        app.world_mut().run_schedule(Update);
        assert_eq!(background(&app, bulldoze), light.hovered_item);
        assert_eq!(tint(&app, bulldoze), light.danger_hover_text);
        let refs = *app.world().get::<ToolbarButtonRefs>(bulldoze).unwrap();
        if let Some(label) = refs.label() {
            assert_eq!(
                app.world().get::<TextColor>(label).unwrap().0,
                light.danger_hover_text
            );
        }

        app.world_mut().entity_mut(bulldoze).insert(Hovered(false));
        activate(&mut app, bulldoze);
        app.update();
        assert_eq!(background(&app, bulldoze), light.danger);
        assert_eq!(tint(&app, bulldoze), light.danger_text);
        assert_eq!(background(&app, buttons[0]), Color::NONE);
    }
}

#[test]
fn a_toolbar_does_not_look_at_its_buttons_in_a_frame_without_a_change() {
    let mut app = headless_app();
    let toolbar = spawn_toolbar(&mut app, ToolbarStyle::Filled, Selection::builder().one());
    let buttons = toolbar_buttons(&app, toolbar);
    let item = app.world().get::<ToolbarButton>(buttons[0]).unwrap().item();

    app.world_mut().entity_mut(buttons[0]).despawn();
    for _ in 0..3 {
        app.update();
    }
    assert_eq!(toolbar_buttons(&app, toolbar).len(), buttons.len() - 1);

    app.world_mut()
        .get_mut::<Item<Tool>>(item)
        .unwrap()
        .set_changed();
    for _ in 0..3 {
        app.update();
    }
    assert_eq!(toolbar_buttons(&app, toolbar).len(), buttons.len());
}

#[test]
fn a_structural_change_to_a_toolbar_keeps_its_buttons_and_regroups_the_dividers() {
    let mut app = headless_app();
    let toolbar = spawn_toolbar(&mut app, ToolbarStyle::Filled, Selection::builder().one());
    let before = toolbar_buttons(&app, toolbar);
    let item_of = |app: &App, button: Entity| {
        app.world()
            .entity(button)
            .get::<ToolbarButton>()
            .unwrap()
            .item()
    };
    let dividers = |app: &App| {
        toolbar_children(app, toolbar)
            .into_iter()
            .filter(|child| app.world().entity(*child).contains::<Divider>())
            .count()
    };
    assert_eq!(dividers(&app), 2);
    let mine = app
        .world_mut()
        .spawn((AppOwnedChild, Node::default(), ChildOf(toolbar)))
        .id();
    app.world_mut()
        .insert_resource(InputFocus::from_entity(before[3]));

    let rail = item_of(&app, before[1]);
    app.world_mut().entity_mut(rail).despawn();
    for _ in 0..3 {
        app.update();
    }
    let after = toolbar_buttons(&app, toolbar);
    assert_eq!(after, [before[0], before[2], before[3]]);
    assert_eq!(dividers(&app), 2);
    assert!(toolbar_children(&app, toolbar).contains(&mine));
    assert_eq!(
        app.world().get_resource::<InputFocus>().unwrap().get(),
        Some(before[3])
    );

    let signal = item_of(&app, before[2]);
    app.world_mut().entity_mut(signal).despawn();
    for _ in 0..3 {
        app.update();
    }
    assert_eq!(toolbar_buttons(&app, toolbar), [before[0], before[3]]);
    assert_eq!(dividers(&app), 1);
    assert!(toolbar_children(&app, toolbar).contains(&mine));
}

#[test]
fn a_toolbar_clears_and_refills_as_its_source_is_replaced_emptied_and_restored() {
    replaces_a_source_by_an_empty_one(
        "toolbar",
        |app, source| {
            let root = app.world_mut().spawn(Node::default()).id();
            let toolbar = app
                .world_mut()
                .spawn((
                    Toolbar::new(ToolbarStyle::Filled),
                    Selection::builder().one().build_with_items_ref(source),
                    ChildOf(root),
                ))
                .id();
            settle_frames(app);
            toolbar
        },
        five(|label| Tool::in_group(Handle::default(), label, 0)),
        |app, toolbar| toolbar_buttons(app, toolbar).len(),
    );
}

#[test]
fn a_toolbar_is_cleared_when_the_source_behind_its_selection_is_despawned() {
    despawns_the_source_of_a_widget(
        "toolbar",
        |app, selection| {
            let root = app.world_mut().spawn(Node::default()).id();
            let toolbar = app
                .world_mut()
                .spawn((
                    Toolbar::new(ToolbarStyle::Filled),
                    Selection::reference(selection),
                    ChildOf(root),
                ))
                .id();
            settle_frames(app);
            toolbar
        },
        ["p", "q", "r"].map(|label| Tool::in_group(Handle::default(), label, 0)),
        |app, toolbar| toolbar_buttons(app, toolbar).len(),
    );
}

#[test]
fn a_toolbar_over_items_that_are_gone_shows_nothing_and_recovers() {
    points_a_live_selection_at_items_that_are_gone(
        "toolbar",
        |app, selection| {
            let root = app.world_mut().spawn(Node::default()).id();
            let toolbar = app
                .world_mut()
                .spawn((
                    Toolbar::new(ToolbarStyle::Filled),
                    Selection::reference(selection),
                    ChildOf(root),
                ))
                .id();
            settle_frames(app);
            toolbar
        },
        ["p", "q", "r", "s"].map(|label| Tool::in_group(Handle::default(), label, 0)),
        |app, toolbar| toolbar_buttons(app, toolbar).len(),
    );
}

#[test]
fn a_toolbar_that_loses_its_selection_loses_its_buttons() {
    let mut app = headless_app();
    let toolbar = spawn_toolbar(&mut app, ToolbarStyle::Filled, Selection::builder().one());
    assert!(!toolbar_buttons(&app, toolbar).is_empty());

    app.world_mut().entity_mut(toolbar).remove::<Selection>();
    settle_frames(&mut app);

    assert_eq!(toolbar_buttons(&app, toolbar).len(), 0);
}
