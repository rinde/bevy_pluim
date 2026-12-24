//! Scenario tests of popups inside an app's own `Float`.

use bevy::input_focus::{InputFocus, InputFocusVisible};
use bevy::prelude::*;
use bevy::ui::ComputedStackIndex;
use bevy_pluim::color_palette_combo::ColorPaletteCombo;
use bevy_pluim::combo::{Combo, ComboState};
use bevy_pluim::filter_combo::FilterCombo;
use bevy_pluim::float::Float;
use bevy_pluim::popover::Popover;
use bevy_pluim::select::{Item, Selection};
use bevy_pluim::tooltip::{Tooltip, TooltipPopup};

use crate::common::{spawn_camera_and_root, widgets_app};

fn update(app: &mut App, frames: usize) {
    for _ in 0..frames {
        app.update();
    }
}

fn subtree(app: &App, root: Entity) -> Vec<Entity> {
    let mut all = vec![root];
    let mut next = 0;
    while let Some(&entity) = all.get(next) {
        if let Some(children) = app.world().get::<Children>(entity) {
            all.extend(children.iter());
        }
        next += 1;
    }
    all
}

/// Asserts that every node of `popup` is drawn above every other node of `float`.
fn assert_above(app: &App, popup: Entity, float: Entity, case: &str) {
    let index = |&entity: &Entity| app.world().get::<ComputedStackIndex>(entity).map(|i| i.0);
    let inner = subtree(app, popup);
    let lowest = inner.iter().filter_map(index).min().unwrap();
    let highest = subtree(app, float)
        .iter()
        .filter(|entity| !inner.contains(entity))
        .filter_map(index)
        .max()
        .unwrap();
    assert!(lowest > highest, "{case}: {lowest} under {highest}");
}

fn popup_of(app: &mut App, combo: Entity) -> Entity {
    let floats: Vec<Entity> = app
        .world_mut()
        .query_filtered::<Entity, With<Float>>()
        .iter(app.world())
        .collect();
    subtree(app, combo)
        .into_iter()
        .find(|entity| floats.contains(entity))
        .unwrap()
}

fn items() -> impl Bundle {
    Selection::builder()
        .zero_or_one()
        .build_with_items([Item::new("One".to_owned()), Item::new("Two".to_owned())])
}

fn colors() -> impl Bundle {
    Selection::builder()
        .zero_or_one()
        .build_with_items([Color::WHITE, Color::BLACK].map(|data| Item { data }))
}

#[test]
fn a_combo_popup_inside_an_app_float_draws_above_it() {
    for z in [None, Some(1200)] {
        let mut app = widgets_app();
        let root = spawn_camera_and_root(app.world_mut());
        let float = app.world_mut().spawn((Float, ChildOf(root))).id();
        if let Some(z) = z {
            app.world_mut().entity_mut(float).insert(GlobalZIndex(z));
        }
        let combos = [
            app.world_mut().spawn((Combo, items(), ChildOf(float))).id(),
            app.world_mut()
                .spawn((FilterCombo::default(), items(), ChildOf(float)))
                .id(),
            app.world_mut()
                .spawn((ColorPaletteCombo, colors(), ChildOf(float)))
                .id(),
        ];
        update(&mut app, 3);
        for (number, combo) in combos.into_iter().enumerate() {
            // An app bringing its float to the front must not cover a popup opened later.
            let front = *app.world().get::<GlobalZIndex>(float).unwrap();
            app.world_mut().entity_mut(float).insert(front);
            update(&mut app, 1);
            app.world_mut().entity_mut(combo).insert(ComboState::Open);
            update(&mut app, 4);
            let popup = popup_of(&mut app, combo);
            assert_above(&app, popup, float, &format!("combo {number} at {z:?}"));
            app.world_mut().entity_mut(combo).insert(ComboState::Closed);
            update(&mut app, 2);
        }
    }
}

#[test]
fn a_tooltip_inside_an_app_float_draws_above_it() {
    for z in [None, Some(1200)] {
        let mut app = widgets_app();
        let root = spawn_camera_and_root(app.world_mut());
        let float = app.world_mut().spawn((Float, ChildOf(root))).id();
        if let Some(z) = z {
            app.world_mut().entity_mut(float).insert(GlobalZIndex(z));
        }
        let node = app
            .world_mut()
            .spawn((
                Node {
                    width: px(40),
                    height: px(40),
                    ..default()
                },
                Tooltip::new("Tip"),
                ChildOf(float),
            ))
            .id();
        update(&mut app, 3);
        app.world_mut()
            .insert_resource(InputFocus::from_entity(node));
        app.world_mut().insert_resource(InputFocusVisible(true));
        update(&mut app, 60);
        let popup = app
            .world_mut()
            .query_filtered::<Entity, With<TooltipPopup>>()
            .single(app.world())
            .unwrap();
        assert_above(&app, popup, float, &format!("tooltip at {z:?}"));
    }
}

#[test]
fn a_popover_inside_an_app_float_or_a_combo_popup_draws_above_it() {
    for z in [None, Some(1200)] {
        let mut app = widgets_app();
        let root = spawn_camera_and_root(app.world_mut());
        let float = app.world_mut().spawn((Float, ChildOf(root))).id();
        if let Some(z) = z {
            app.world_mut().entity_mut(float).insert(GlobalZIndex(z));
        }
        let combo = app.world_mut().spawn((Combo, items(), ChildOf(float))).id();
        update(&mut app, 3);
        app.world_mut().entity_mut(combo).insert(ComboState::Open);
        update(&mut app, 4);
        let popup = popup_of(&mut app, combo);
        for (around, parent) in [("float", float), ("combo popup", popup)] {
            // Spawned as a child, and beside a node inside while under the root.
            for spawned_in in [parent, root] {
                let anchor = app
                    .world_mut()
                    .spawn((Node::default(), ChildOf(parent)))
                    .id();
                update(&mut app, 2);
                let popover = app
                    .world_mut()
                    .spawn((Popover::new(anchor), ChildOf(spawned_in)))
                    .with_child((
                        Node {
                            width: px(20),
                            height: px(20),
                            ..default()
                        },
                        BackgroundColor(Color::WHITE),
                    ))
                    .id();
                update(&mut app, 4);
                let case = format!("popover in {around} at {z:?}, spawned in {spawned_in}");
                assert_above(&app, popover, parent, &case);
                app.world_mut().entity_mut(popover).despawn();
                app.world_mut().entity_mut(anchor).despawn();
                app.world_mut().entity_mut(combo).insert(ComboState::Open);
                update(&mut app, 4);
            }
        }
    }
}
