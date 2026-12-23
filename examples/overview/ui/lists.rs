//! The lists page(s) of the overview.

#[cfg_attr(
    not(test),
    expect(
        clippy::wildcard_imports,
        reason = "the pages share the imports of `ui`; clippy exempts it in a test target"
    )
)]
use super::*;

pub(super) fn lists(spawner: In<StackChildSpawner>, mut commands: Commands) {
    spawner.spawn_scene(
        &mut commands,
        bsn! {
            #Page
            ~{page()}
            Children [
                ~{Label::header("Lists")}
                --
                ~{groups()}
                Children [
                    @variant("Right-click", bsn! {
                        List
                        DemoContextList
                        @{Selection::builder().one().scene_with_items(countries())}
                    })
                    --
                    @variant("Disabled", bsn! {
                        List
                        InteractionDisabled
                        @{Selection::builder().one().scene_with_items(countries())}
                    })
                    --
                    @variant("Separated, many selected", bsn! {
                        List
                        ~{CornerStyle::Separated}
                        @{Selection::builder().zero_or_more().scene_with_items(countries())}
                    })
                    --
                    @variant("Two-column grid, tabs corners, none or one", bsn! {
                        List
                        ~{ListLayout::VerticalGrid { columns: 2 }}
                        ~{CornerStyle::Tabs}
                        @{Selection::builder().zero_or_one().scene_with_items(countries())}
                    })
                    --
                    @variant("Virtual list, 10,000 rows", bsn! {
                        Node { width: px(220.0), height: px(260.0) }
                        @virtual_list_scroll_area(VirtualList::new(row_height(28.0)))
                    })
                    --
                    @variant("Disabled virtual list", bsn! {
                        ~{VirtualList::new(row_height(28.0))}
                        Node { width: px(220.0) }
                        InteractionDisabled
                        @{Selection::builder().one().scene_with_items((1..=5).map(|row| Item::new(format!("Row {row}"))))}
                    })
                    --
                    @variant("Virtual list, separated", bsn! {
                        Node { width: px(220.0), height: px(260.0) }
                        @virtual_list_scroll_area(
                            separated_virtual_list(44.0)
                        )
                    })
                ]
            ]
        },
    );
}

/// Marks a list of the overview whose context menu is still to be made.
#[derive(Component, Default, Clone)]
pub(super) struct DemoContextList;

/// Gives each new [`DemoContextList`] a menu that says what was chosen on which row.
pub(super) fn add_context_menus(
    mut commands: Commands,
    lists: Query<Entity, Added<DemoContextList>>,
    root: Single<Entity, With<UiRoot>>,
) {
    for list in &lists {
        let popover = commands
            .spawn((
                Popover::new(list).with_name("Country"),
                PopoverState::Closed,
                ChildOf(*root),
            ))
            .id();
        let entries = [
            MenuEntry::new("Show on the map"),
            MenuEntry::new("Delete").with_tone(Tone::Danger).in_group(1),
        ];
        let menu = commands
            .spawn((
                Menu,
                Selection::builder()
                    .zero_or_one()
                    .build_with_items(entries.map(|data| Item { data })),
                ChildOf(popover),
            ))
            .observe(say_chosen_country)
            .id();
        commands.entity(list).insert(ContextMenu::new(menu));
    }
}

fn say_chosen_country(
    chosen: On<MenuActivated>,
    targets: Query<&ContextTarget>,
    entries: Query<&Item<MenuEntry>>,
    countries: Query<&Item<String>>,
    root: Single<Entity, With<UiRoot>>,
    mut commands: Commands,
) {
    let Ok(entry) = entries.get(chosen.item) else {
        return;
    };
    let country = targets
        .get(chosen.entity)
        .ok()
        .and_then(ContextTarget::item)
        .and_then(|item| countries.get(item).ok());
    let on = country.map_or("no row", |country| country.data.as_str());
    let text = format!("Chose {} on {on}", entry.data.label);
    commands.spawn((Toast::new(text), ChildOf(*root)));
}

pub(super) fn virtual_list_scroll_area(list: VirtualList) -> impl Scene {
    ScrollArea::scene(
        move || {
            bsn_list! {
                ~{list}
                @{Selection::builder().one().scene_with_items((1..=10_000).map(|row| Item::new(format!("Row {row}"))))}
            }
        },
        true,
        false,
    )
}

#[expect(clippy::expect_used, reason = "the row heights are fixed valid values")]
pub(super) fn row_height(height: f32) -> RowHeight {
    RowHeight::new(height).expect("a valid row height")
}

#[expect(clippy::expect_used, reason = "the row height is a fixed valid value")]
fn separated_virtual_list(height: f32) -> VirtualList {
    VirtualList::separated(row_height(height)).expect("a row height above the chrome")
}
