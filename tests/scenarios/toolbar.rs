//! Scenario tests of `Toolbar`.

use bevy::prelude::*;
use bevy_pluim::select::{Item, Selection};
use bevy_pluim::toolbar::{Tool, Toolbar, ToolbarStyle};
use bevy_stagecraft::{Scenario, Step, Target, WidgetRole};

use crate::common::spawn_camera_and_root;
use crate::widgets_check::AccessibleState;
use crate::{
    accessible_step, composite_app, focus_of, focus_on, item_buttons, named, play, press,
    selected_texts, tab_stops,
};

#[test]
fn a_toolbar_re_enters_at_the_tool_that_had_the_focus_last() {
    let mut app = composite_app();
    let bar = named(&mut app, "bar");
    let after = named(&mut app, "After");
    let tools = item_buttons(&app, bar);
    focus_on(&mut app, tools[0]);
    press(&mut app, KeyCode::ArrowRight);
    press(&mut app, KeyCode::ArrowRight);
    assert_eq!(focus_of(&app), Some(tools[2]));
    assert_eq!(
        selected_texts(&app, bar),
        ["Select"],
        "moving picks nothing"
    );
    focus_on(&mut app, after);
    assert_eq!(
        tab_stops(&app, bar),
        vec![tools[2]],
        "Tab comes back to Bulldoze"
    );
    press(&mut app, KeyCode::ArrowLeft);
    focus_on(&mut app, tools[2]);
    press(&mut app, KeyCode::Enter);
    assert_eq!(selected_texts(&app, bar), ["Bulldoze"]);
}

#[test]
fn a_toolbar_is_a_toolbar_of_buttons_toggled_while_their_tool_is_active() {
    let tool = |label: &str| {
        Target::within(
            Target::name("tools"),
            Target::role(WidgetRole::Button, label),
        )
    };
    let scenario = Scenario::new("a toolbar is a toolbar of toggle buttons")
        .setup(|world| {
            let root = spawn_camera_and_root(world);
            world.spawn((
                Toolbar::new(ToolbarStyle::Filled),
                Name::new("tools"),
                Selection::builder()
                    .zero_or_one()
                    .build_with_items(["Rail", "Road"].map(|label| Item {
                        data: Tool::new(Handle::default(), label),
                    })),
                ChildOf(root),
            ));
        })
        .steps([
            Step::wait(2),
            accessible_step(Target::name("tools"), "Toolbar", None, &[]),
            accessible_step(
                tool("Rail"),
                "Button",
                Some("Rail"),
                &[AccessibleState::NotToggled],
            ),
            Step::move_to(tool("Rail")),
            Step::click(),
            Step::wait(1),
            accessible_step(
                tool("Rail"),
                "Button",
                Some("Rail"),
                &[AccessibleState::Toggled],
            ),
            accessible_step(
                tool("Road"),
                "Button",
                Some("Road"),
                &[AccessibleState::NotToggled],
            ),
            Step::click(),
            Step::wait(1),
            accessible_step(
                tool("Rail"),
                "Button",
                Some("Rail"),
                &[AccessibleState::NotToggled],
            ),
        ]);
    let report = play(&scenario);
    assert!(report.passed(), "{:?}", report.failures());
}
