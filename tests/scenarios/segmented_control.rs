//! Scenario tests of `SegmentedControl`.

use bevy::prelude::*;

use crate::{
    composite_app, focus_of, focus_on, item_buttons, named, press, selected_texts, tab_stops,
};

#[test]
fn arrows_move_wrap_and_pick_in_a_segmented_control_and_home_and_end_go_to_the_ends() {
    let mut app = composite_app();
    let seg = named(&mut app, "seg");
    let buttons = item_buttons(&app, seg);
    focus_on(&mut app, buttons[0]);

    press(&mut app, KeyCode::ArrowLeft);
    assert_eq!(focus_of(&app), Some(buttons[2]), "left wraps to the last");
    assert_eq!(selected_texts(&app, seg), ["C"]);
    press(&mut app, KeyCode::ArrowRight);
    assert_eq!(focus_of(&app), Some(buttons[0]), "right wraps to the first");
    assert_eq!(selected_texts(&app, seg), ["A"]);
    press(&mut app, KeyCode::ArrowDown);
    assert_eq!(focus_of(&app), Some(buttons[1]));
    press(&mut app, KeyCode::ArrowUp);
    assert_eq!(focus_of(&app), Some(buttons[0]));
    press(&mut app, KeyCode::End);
    assert_eq!(focus_of(&app), Some(buttons[2]));
    assert_eq!(selected_texts(&app, seg), ["C"]);
    press(&mut app, KeyCode::Home);
    assert_eq!(focus_of(&app), Some(buttons[0]));
    assert_eq!(selected_texts(&app, seg), ["A"]);
    assert_eq!(tab_stops(&app, seg), vec![buttons[0]]);
}
