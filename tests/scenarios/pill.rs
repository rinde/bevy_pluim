//! Scenario tests of `Pill`.

use bevy::prelude::*;

use crate::{accessibility_node, text_widgets_app};

#[test]
fn a_pill_is_a_status_named_by_its_text_as_given() {
    let mut app = text_widgets_app();
    let node = accessibility_node(&mut app, "pill");
    assert_eq!(format!("{:?}", node.role()), "Status");
    assert_eq!(node.label(), Some("Running"));
}
