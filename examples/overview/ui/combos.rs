//! The combos page(s) of the overview.

#[cfg_attr(
    not(test),
    expect(
        clippy::wildcard_imports,
        reason = "the pages share the imports of `ui`; clippy exempts it in a test target"
    )
)]
use super::*;

pub(super) fn combos(spawner: In<StackChildSpawner>, mut commands: Commands) {
    let shared = commands
        .spawn(
            Selection::builder()
                .zero_or_more()
                .build_with_items(countries()),
        )
        .id();
    spawner.spawn_scene(
        &mut commands,
        bsn! {
            #Page
            ~{page()}
            Children [
                ~{Label::header("Combos")}
                --
                ~{groups()}
                Children [
                    @variant("None or one, with a placeholder", bsn! {
                        ~{Combo}
                        ~{AccessibleLabel::new("Country")}
                        ~{ComboPlaceholder("Pick a country".to_string())}
                        @{Selection::builder().zero_or_one().scene_with_items(countries())}
                    })
                    --
                    @variant("Exactly one", bsn! {
                        ~{Combo}
                        ~{AccessibleLabel::new("Country")}
                        @{Selection::builder().one().scene_with_items(countries())}
                    })
                    --
                    @variant("A long list: 100 options, the popup scrolls", bsn! {
                        ~{Combo}
                        ~{AccessibleLabel::new("Option")}
                        @{Selection::builder().zero_or_one().scene_with_items((1..=100).map(|n| Item::new(format!("Option {n}"))))}
                    })
                    --
                    @variant("Options with a note", bsn! {
                        ~{Combo}
                        ~{AccessibleLabel::new("Station")}
                        @{Selection::builder().zero_or_one().scene_with_items(stations())}
                    })
                    @variant("Options under headers", bsn! {
                        ~{Combo}
                        ~{AccessibleLabel::new("Country")}
                        @{Selection::builder().zero_or_one().scene_with_items(grouped_countries())}
                    })
                    --
                    @variant("One or more", bsn! {
                        ~{Combo}
                        ~{AccessibleLabel::new("Countries")}
                        @{Selection::builder().one_or_more().scene_with_items(countries())}
                    })
                    --
                    @variant("None or more", bsn! {
                        ~{Combo}
                        ~{AccessibleLabel::new("Countries")}
                        @{Selection::builder().zero_or_more().scene_with_items(countries())}
                    })
                    --
                    @variant("A list and combos sharing one selection; the buttons add more", bsn! {
                        Node {
                            width: px(300.0),
                            flex_direction: FlexDirection::Row,
                            flex_wrap: FlexWrap::Wrap,
                            align_items: AlignItems::FlexStart,
                            column_gap: px(8.0),
                            row_gap: px(8.0),
                        }
                        Children [
                            List
                            ~{Selection::reference(shared)}
                            --
                            ~{Combo}
                            ~{AccessibleLabel::new("Country")}
                            ~{Selection::reference(shared)}
                            --
                            ~{Combo}
                            ~{AccessibleLabel::new("Country")}
                            ~{Selection::reference(shared)}
                            --
                            ~{PushButton::from_label("Add List")}
                            on(move |activate: On<Activate>, parents: Query<&ChildOf>, mut commands: Commands| {
                                if let Ok(parent) = parents.get(activate.event_target()) {
                                    commands
                                        .entity(parent.parent())
                                        .with_child((List, Selection::reference(shared)));
                                }
                            })
                            --
                            ~{PushButton::from_label("Add Combo")}
                            on(move |activate: On<Activate>, parents: Query<&ChildOf>, mut commands: Commands| {
                                if let Ok(parent) = parents.get(activate.event_target()) {
                                    commands
                                        .entity(parent.parent())
                                        .with_child((
                                            Combo,
                                            AccessibleLabel::new("Country"),
                                            Selection::reference(shared),
                                        ));
                                }
                            })
                            --
                            ~{PushButton::from_label("Add PushButton")}
                            on(|activate: On<Activate>, parents: Query<&ChildOf>, mut commands: Commands| {
                                if let Ok(parent) = parents.get(activate.event_target()) {
                                    commands
                                        .entity(parent.parent())
                                        .with_child(PushButton::from_label("Hello"));
                                }
                            })
                        ]
                    })
                ]
            ]
        },
    );
}

pub(super) fn filter_combos(spawner: In<StackChildSpawner>, mut commands: Commands) {
    let shared = commands
        .spawn(
            Selection::builder()
                .zero_or_one()
                .build_with_items(countries()),
        )
        .id();
    spawner.spawn_scene(
        &mut commands,
        bsn! {
            #Page
            ~{page()}
            Children [
                ~{Label::header("Filter combos")}
                --
                ~{Label::caption("Type to filter the options, Arrow Down and Up to move through the matches, Enter to pick.")}
                --
                ~{groups()}
                Children [
                    @variant("Shares its selection with the combo beside it", bsn! {
                        ~{row()}
                        Children [
                            ~{FilterCombo::default().with_name("Country")}
                            ~{Selection::reference(shared)}
                            --
                            ~{Combo}
                            ~{AccessibleLabel::new("Country")}
                            ~{Selection::reference(shared)}
                        ]
                    })
                    --
                    @variant("Exactly one", bsn! {
                        ~{FilterCombo::default().with_name("Country")}
                        @{Selection::builder().one().scene_with_items(countries())}
                    })
                    --
                    @variant("None or more, stays open for the next pick", bsn! {
                        ~{FilterCombo::default().with_name("Stations")}
                        @{Selection::builder().zero_or_more().scene_with_items(countries())}
                    })
                    --
                    @variant("A long list: 80 options, the popup scrolls", bsn! {
                        ~{FilterCombo::default().with_name("Number")}
                        @{Selection::builder().zero_or_one().scene_with_items((1..=80).map(|n| Item::new(format!("Option {n}"))))}
                    })
                ]
            ]
        },
    );
}
