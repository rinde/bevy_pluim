//! Scenario tests of `ColorPaletteCombo`.

use bevy::prelude::*;
use bevy_pluim::color_palette_combo::{ColorPaletteDefault, ColorPaletteDefaultButton};
use bevy_pluim::combo::ComboState;

use crate::{ComboKind, ResizedCombo, a_capped_popup_moves_above_once_it_fits_there};

#[test]
fn a_capped_palette_combo_popup_moves_above_once_the_window_has_grown() {
    a_capped_popup_moves_above_once_it_fits_there(ComboKind::Palette, false);
}

#[test]
fn a_palette_combo_popup_opens_above_after_being_capped_while_open_before() {
    a_capped_popup_moves_above_once_it_fits_there(ComboKind::Palette, true);
}

#[test]
fn the_default_entry_of_a_palette_taller_than_the_popup_stays_in_view() {
    let mut scene = ResizedCombo::new(ComboKind::Palette, 2000.0, 20.0);
    scene
        .app
        .world_mut()
        .entity_mut(scene.combo)
        .insert(ColorPaletteDefault::default());
    scene.set_state(ComboState::Open);
    let world = scene.app.world_mut();
    let entry = world
        .query_filtered::<Entity, With<ColorPaletteDefaultButton>>()
        .single(world)
        .unwrap();
    let in_view = |scene: &ResizedCombo| {
        let (popup, entry) = (scene.edges(scene.popup), scene.edges(entry));
        assert!(
            entry.0 >= popup.0 && entry.1 <= popup.1,
            "{entry:?} in {popup:?}"
        );
        assert!((popup.1 - popup.0 - 250.0).abs() < 1.0, "{popup:?}");
    };
    in_view(&scene);
    // Capped by a small window, it still shows.
    scene.resize(220.0, 0.0);
    let (popup, entry_edges) = (scene.edges(scene.popup), scene.edges(entry));
    assert!(popup.1 - popup.0 < 249.0, "capped: {popup:?}");
    assert!(
        entry_edges.0 >= popup.0 && entry_edges.1 <= popup.1,
        "{entry_edges:?} in {popup:?}"
    );
}
