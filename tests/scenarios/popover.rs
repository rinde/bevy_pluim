//! Scenario tests of `Popover`.

use bevy::prelude::*;
use bevy::ui::{ComputedNode, UiGlobalTransform};
use bevy::window::PrimaryWindow;
use bevy_pluim::popover::{Popover, PopoverState};
use bevy_stagecraft::AppSetup;

use crate::common::widgets_app;
use crate::widgets_setup::WidgetsSetup;

/// The logical rectangle of a laid-out node.
fn node_rect(app: &App, entity: Entity) -> Rect {
    let node = app.world().get::<ComputedNode>(entity).unwrap();
    let scale = node.inverse_scale_factor();
    let center = app
        .world()
        .get::<UiGlobalTransform>(entity)
        .unwrap()
        .translation;
    Rect::from_center_size(center * scale, node.size() * scale)
}

#[test]
fn a_popover_stays_inside_the_window_beside_an_anchor_at_each_edge() {
    let mut app = widgets_app();
    WidgetsSetup::Popover.build(app.world_mut()).unwrap();
    for _ in 0..3 {
        app.update();
    }
    let window = app
        .world_mut()
        .query_filtered::<&Window, With<PrimaryWindow>>()
        .single(app.world())
        .map(|window| Vec2::new(window.width(), window.height()))
        .unwrap();
    let popovers: Vec<(Entity, Entity, String)> = app
        .world_mut()
        .query::<(Entity, &Popover, &Name)>()
        .iter(app.world())
        .map(|(entity, popover, name)| (entity, popover.anchor, name.to_string()))
        .collect();
    let mut checked = 0;
    for (popover, anchor, name) in popovers {
        if !name.starts_with("top") && !name.starts_with("bottom") {
            continue;
        }
        app.world_mut()
            .entity_mut(popover)
            .insert(PopoverState::Open);
        for _ in 0..3 {
            app.update();
        }
        let (popup, button) = (node_rect(&app, popover), node_rect(&app, anchor));
        let margin = 10.0;
        assert!(
            popup.min.cmpge(Vec2::splat(margin - 0.5)).all()
                && popup.max.cmple(window - Vec2::splat(margin - 0.5)).all(),
            "{name}: {popup:?} in {window}"
        );
        if name.starts_with("top") {
            assert!(popup.min.y >= button.max.y, "{name}: below, {popup:?}");
        } else {
            assert!(popup.max.y <= button.min.y, "{name}: above, {popup:?}");
        }
        app.world_mut()
            .entity_mut(popover)
            .insert(PopoverState::Closed);
        app.update();
        checked += 1;
    }
    assert_eq!(checked, 4);
}

#[test]
fn an_open_popover_follows_its_anchor() {
    let mut app = widgets_app();
    WidgetsSetup::Popover.build(app.world_mut()).unwrap();
    for _ in 0..3 {
        app.update();
    }
    let (popover, anchor) = app
        .world_mut()
        .query::<(Entity, &Popover, &Name)>()
        .iter(app.world())
        .find(|(.., name)| name.as_str() == "filters popover")
        .map(|(entity, popover, _)| (entity, popover.anchor))
        .unwrap();
    app.world_mut()
        .entity_mut(popover)
        .insert(PopoverState::Open);
    for _ in 0..3 {
        app.update();
    }
    let gap = |app: &App| node_rect(app, popover).center() - node_rect(app, anchor).center();
    let before = gap(&app);

    app.world_mut().get_mut::<Node>(anchor).unwrap().left = px(700);
    for _ in 0..3 {
        app.update();
    }

    assert!(gap(&app).abs_diff_eq(before, 0.5), "{} {before}", gap(&app));
}
