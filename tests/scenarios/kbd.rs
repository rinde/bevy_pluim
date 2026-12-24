//! Scenario tests of `Kbd`.

use bevy::prelude::*;

use crate::{accessibility_node, text_widgets_app};

#[test]
fn a_kbd_is_a_label_with_the_key_as_value() {
    let mut app = text_widgets_app();
    let node = accessibility_node(&mut app, "kbd");
    assert_eq!(format!("{:?}", node.role()), "Label");
    assert_eq!(node.value(), Some("Esc"));
}
