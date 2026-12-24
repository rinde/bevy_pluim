//! Scenario tests of `Gallery`.

use bevy::prelude::*;
use bevy_pluim::gallery::{Gallery, GalleryCard};
use bevy_pluim::select::{Item, Selection};
use bevy_stagecraft::{Scenario, Step, Target, WidgetRole};

use crate::common::spawn_camera_and_root;
use crate::widgets_check::AccessibleState;
use crate::{
    accessible_step, composite_app, focus_of, focus_on, item_buttons, named, play, press,
    selected_texts,
};

#[test]
fn a_gallery_moves_linearly_through_its_cards_across_groups_and_wraps() {
    let mut app = composite_app();
    let gallery = named(&mut app, "gallery");
    let cards = item_buttons(&app, gallery);
    assert_eq!(cards.len(), 3);
    focus_on(&mut app, cards[1]);
    press(&mut app, KeyCode::ArrowRight);
    assert_eq!(focus_of(&app), Some(cards[2]), "on into the next group");
    assert_eq!(selected_texts(&app, gallery), ["R"]);
    press(&mut app, KeyCode::ArrowRight);
    assert_eq!(focus_of(&app), Some(cards[0]), "round to the first");
    press(&mut app, KeyCode::End);
    assert_eq!(focus_of(&app), Some(cards[2]));
}

#[test]
fn a_gallery_is_a_radio_group_whose_toggle_follows_the_picked_card() {
    let card = |label: &str| {
        Target::within(
            Target::name("vehicles"),
            Target::role(WidgetRole::Button, label),
        )
    };
    let scenario = Scenario::new("a gallery is a radio group")
        .setup(|world| {
            let root = spawn_camera_and_root(world);
            world.spawn((
                Gallery,
                Name::new("vehicles"),
                AccessibleLabel::new("Vehicles"),
                Selection::builder().one().build_with_items(
                    [
                        ("Steam", "Locomotives"),
                        ("Diesel", "Locomotives"),
                        ("Boxcar", "Wagons"),
                    ]
                    .map(|(label, group)| Item {
                        data: GalleryCard::new(Handle::default(), label, group),
                    }),
                ),
                ChildOf(root),
            ));
        })
        .steps([
            Step::wait(2),
            accessible_step(
                Target::name("vehicles"),
                "RadioGroup",
                Some("Vehicles"),
                &[],
            ),
            accessible_step(
                card("Steam"),
                "RadioButton",
                Some("Steam"),
                &[AccessibleState::Toggled],
            ),
            accessible_step(
                card("Boxcar"),
                "RadioButton",
                Some("Boxcar"),
                &[AccessibleState::NotToggled],
            ),
            Step::move_to(card("Boxcar")),
            Step::click(),
            Step::wait(1),
            accessible_step(
                card("Boxcar"),
                "RadioButton",
                Some("Boxcar"),
                &[AccessibleState::Toggled],
            ),
            accessible_step(
                card("Steam"),
                "RadioButton",
                Some("Steam"),
                &[AccessibleState::NotToggled],
            ),
        ]);
    let report = play(&scenario);
    assert!(report.passed(), "{:?}", report.failures());
}
