//! The toolbars page(s) of the overview.

#[cfg_attr(
    not(test),
    expect(
        clippy::wildcard_imports,
        reason = "the pages share the imports of `ui`; clippy exempts it in a test target"
    )
)]
use super::*;

pub(super) fn toolbars(spawner: In<StackChildSpawner>, icon: Res<Icon>, mut commands: Commands) {
    let tools = |icon: &Handle<Image>| {
        vec![
            Item {
                data: Tool::in_group(icon.clone(), "Select", 0).with_key_hint("1"),
            },
            Item {
                data: Tool::in_group(icon.clone(), "Rail", 1).with_key_hint("2"),
            },
            Item {
                data: Tool::in_group(icon.clone(), "Signal", 1).with_key_hint("3"),
            },
            Item {
                data: Tool::in_group(icon.clone(), "Bulldoze", 2).with_tone(Tone::Danger),
            },
        ]
    };
    let toned = vec![
        Item {
            data: Tool::in_group(icon.0.clone(), "Neutral", 0),
        },
        Item {
            data: Tool::in_group(icon.0.clone(), "Warning", 1).with_tone(Tone::Warning),
        },
        Item {
            data: Tool::in_group(icon.0.clone(), "Danger", 2).with_tone(Tone::Danger),
        },
    ];
    let (filled, hidden, underlined) = (tools(&icon.0), tools(&icon.0), tools(&icon.0));
    let (disabled, disabled_underlined) = (tools(&icon.0), tools(&icon.0));
    spawner.spawn_scene(
        &mut commands,
        bsn! {
            #Page
            ~{page()}
            Children [
                ~{Label::header("Toolbar")}
                --
                ~{groups()}
                Children [
                    @variant("Filled, with key hints and a danger tool", bsn! {
                        ~{Toolbar::new(ToolbarStyle::Filled)}
                        @{Selection::builder().one().scene_with_items(filled)}
                    })
                    --
                    @variant("Disabled", bsn! {
                        ~{Toolbar::new(ToolbarStyle::Filled)}
                        InteractionDisabled
                        @{Selection::builder().one().scene_with_items(disabled)}
                    })
                    --
                    @variant("Filled, labels hidden", bsn! {
                        ~{Toolbar::new(ToolbarStyle::Filled)}
                        ~{ToolbarLabels::Hidden}
                        @{Selection::builder().one().scene_with_items(hidden)}
                    })
                    --
                    @variant("Underlined, none or one, the label is the tooltip", bsn! {
                        ~{Toolbar::new(ToolbarStyle::Underlined)}
                        @{Selection::builder().zero_or_one().scene_with_items(underlined)}
                    })
                    --
                    @variant("Disabled underlined", bsn! {
                        ~{Toolbar::new(ToolbarStyle::Underlined)}
                        InteractionDisabled
                        @{Selection::builder().one().scene_with_items(disabled_underlined)}
                    })
                    --
                    @variant("Tool tones: neutral, warning, danger", bsn! {
                        ~{Toolbar::new(ToolbarStyle::Filled)}
                        @{Selection::builder().one().scene_with_items(toned)}
                    })
                ]
            ]
        },
    );
}

pub(super) fn galleries(spawner: In<StackChildSpawner>, icon: Res<Icon>, mut commands: Commands) {
    let cards = [
        ("Steam", "Locomotives"),
        ("Diesel", "Locomotives"),
        ("Electric", "Locomotives"),
        ("Passenger", "Wagons"),
        ("Box wagon", "Wagons"),
        ("Tank wagon", "Wagons"),
    ]
    .map(|(label, group)| Item {
        data: GalleryCard::new(icon.0.clone(), label, group),
    });
    let car = |label: &str, kind: &str, paint: Color| Item {
        data: GalleryCard::new(icon.0.clone(), label, "Cars")
            .with_layers([
                // The default handle is a white image: a plate for the cross on top.
                GalleryLayer::new(Handle::default()).with_tint(paint),
                GalleryLayer::new(icon.0.clone()).with_tint(Color::srgb(0.1, 0.1, 0.1)),
            ])
            .with_detail(kind),
    };
    let trains = vec![
        car("Steam tender", "Tender", Color::srgb(0.8, 0.2, 0.2)),
        car("Box wagon", "Freight", Color::srgb(0.2, 0.5, 0.8)),
        car("Tank wagon", "Freight", Color::srgb(0.9, 0.7, 0.1)),
    ];
    let parked: Vec<_> = trains.iter().take(2).cloned().collect();
    spawner.spawn_scene(
        &mut commands,
        bsn! {
            #Page
            ~{page()}
            Children [
                ~{Label::header("Gallery")}
                --
                ~{groups()}
                Children [
                    @variant("Two groups of cards, in a horizontal scroll area", bsn! {
                        Node { width: px(600.0) }
                        @gallery_scroll_area(cards)
                    })
                    --
                    @variant("Disabled", bsn! {
                        Gallery
                        InteractionDisabled
                        @{Selection::builder().one().scene_with_items(parked)}
                    })
                    --
                    @variant("A grid of layered, tinted pictures with a second line; a card acts", bsn! {
                        Node { width: px(600.0) }
                        Children [
                            Gallery
                            GalleryLayout::Grid
                            GalleryActs
                            @{Selection::builder().one().scene_with_items(trains)}
                            on(|t: On<GalleryActivated>, items: Query<&Item<GalleryCard>>, mut commands: Commands, root: Single<Entity, With<UiRoot>>| {
                                if let Ok(item) = items.get(t.item) {
                                    commands.spawn((Toast::new(format!("Added {}", item.data.label)), ChildOf(*root)));
                                }
                            })
                        ]
                    })
                ]
            ]
        },
    );
}

pub(super) fn gallery_scroll_area(cards: [Item<GalleryCard>; 6]) -> impl Scene {
    ScrollArea::scene(
        move || {
            bsn_list! {
                Gallery
                @{Selection::builder().one().scene_with_items(cards.clone())}
            }
        },
        false,
        true,
    )
}
