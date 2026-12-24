//! Scenario tests of `Badge`.

use bevy::a11y::AccessibilityNode;
use bevy_pluim::badge::Badge;

use crate::{accessibility_node, named, text_widgets_app};

#[test]
fn a_badge_describes_its_button_and_is_not_in_the_tree_itself() {
    let mut app = text_widgets_app();
    let node = accessibility_node(&mut app, "warnings");
    assert_eq!(node.label(), Some("Warnings"));
    assert_eq!(node.description(), Some("3"));
    let badge = named(&mut app, "Badge");
    assert!(app.world().get::<AccessibilityNode>(badge).is_none());

    let entity = named(&mut app, "warnings");
    app.world_mut().entity_mut(entity).insert(Badge::count(4));
    for _ in 0..3 {
        app.update();
    }
    assert_eq!(
        accessibility_node(&mut app, "warnings").description(),
        Some("4")
    );

    app.world_mut().entity_mut(entity).remove::<Badge>();
    for _ in 0..3 {
        app.update();
    }
    assert_eq!(accessibility_node(&mut app, "warnings").description(), None);
}
