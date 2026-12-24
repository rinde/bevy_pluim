//! The feedback page(s) of the overview.

#[cfg_attr(
    not(test),
    expect(
        clippy::wildcard_imports,
        reason = "the pages share the imports of `ui`; clippy exempts it in a test target"
    )
)]
use super::*;

pub(super) fn feedback(spawner: In<StackChildSpawner>, icon: Res<Icon>, mut commands: Commands) {
    let icon = icon.0.clone();
    spawner.spawn_scene(
        &mut commands,
        bsn! {
            #Page
            ~{page()}
            Children [
                ~{Label::header("Tooltip and toast")}
                --
                ~{groups()}
                Children [
                    @variant("Tooltip on a push button", bsn! {
                        ~{PushButton::from_label("Hover me")}
                        ~{Tooltip::new("A tooltip appears after half a second")}
                    })
                    --
                    @variant("Tooltip with a long text", bsn! {
                        ~{PushButton::from_label("Why is this closed?")}
                        ~{Tooltip::new("The line is closed because the signal box at the junction is being replaced, so trains are diverted over the branch until the new one has been tested")}
                    })
                    --
                    @variant("The tooltip an icon button carries", bsn! {
                        IconButton { icon: {icon}, name: "Hover me too", size: IconButtonSize::Regular }
                    })
                    --
                    @variant("Toast", bsn! {
                        ~{PushButton::from_label("Raise a toast")}
                        on(|_: On<Activate>, mut commands: Commands, root: Single<Entity, With<UiRoot>>| {
                            commands.spawn((Toast::new("Saved to rails.ron"), ChildOf(*root)));
                        })
                    })
                    --
                    @variant("Toast: deleted", bsn! {
                        ~{PushButton::from_label("Delete")}
                        on(|_: On<Activate>, mut commands: Commands, root: Single<Entity, With<UiRoot>>| {
                            commands.spawn((Toast::new("Deleted 3 pieces"), ChildOf(*root)));
                        })
                    })
                    --
                    @variant("Toast: with an action and a close button", bsn! {
                        ~{PushButton::from_label("Delete train")}
                        on(|_: On<Activate>, mut commands: Commands, root: Single<Entity, With<UiRoot>>| {
                            let toast = Toast::new("Train deleted")
                                .with_action("Undo")
                                .dismissible()
                                .with_duration(8.0);
                            commands
                                .spawn((toast, ChildOf(*root)))
                                .observe(|_: On<ToastAction>, mut commands: Commands, root: Single<Entity, With<UiRoot>>| {
                                    commands.spawn((Toast::new("Train restored"), ChildOf(*root)));
                                });
                        })
                    })
                    --
                    @variant("Toast: refused", bsn! {
                        ~{PushButton::from_label("Refuse")}
                        on(|_: On<Activate>, mut commands: Commands, root: Single<Entity, With<UiRoot>>| {
                            commands.spawn((Toast::new("The platform cannot grow that way"), ChildOf(*root)));
                        })
                    })
                    --
                    @variant("Toast: information", bsn! {
                        ~{PushButton::from_label("Inform")}
                        on(|_: On<Activate>, mut commands: Commands, root: Single<Entity, With<UiRoot>>| {
                            commands.spawn((Toast::new("The timetable was updated").with_tone(ToastTone::Info), ChildOf(*root)));
                        })
                    })
                    --
                    @variant("Toast: warning", bsn! {
                        ~{PushButton::from_label("Warn")}
                        on(|_: On<Activate>, mut commands: Commands, root: Single<Entity, With<UiRoot>>| {
                            commands.spawn((Toast::new("A train waits at the junction").with_tone(ToastTone::Warning), ChildOf(*root)));
                        })
                    })
                    --
                    @variant("Toast: problem", bsn! {
                        ~{PushButton::from_label("Fail")}
                        on(|_: On<Activate>, mut commands: Commands, root: Single<Entity, With<UiRoot>>| {
                            commands.spawn((Toast::new("Could not save the file").with_tone(ToastTone::Problem), ChildOf(*root)));
                        })
                    })
                    --
                    @variant("Progress bar", bsn! {
                        ~{ProgressBar::new("Loading map")}
                        ~{Progress::Done(0.4)}
                    })
                    --
                    @variant("Progress bar: unknown length", bsn! {
                        ~{ProgressBar::new("Generating map")}
                        ~{Progress::Unknown}
                    })
                    --
                    @variant("Modal: a dialog over a backdrop", bsn! {
                        ~{PushButton::from_label("Open a modal")}
                        on(|_: On<Activate>, mut commands: Commands, cross: Res<Icon>, root: Single<Entity, With<UiRoot>>| {
                            let panel = Panel::new("Delete line 3?").with_close_icon(cross.0.clone());
                            commands
                                .spawn((Modal::new(panel), DemoModal, ChildOf(*root)))
                                .observe(|closed: On<ModalClosed>, mut commands: Commands| {
                                    commands.entity(closed.entity).despawn();
                                });
                        })
                    })
                    --
                    @variant("Confirm dialog", bsn! {
                        ~{PushButton::from_label("Publish")}
                        on(|_: On<Activate>, mut commands: Commands, root: Single<Entity, With<UiRoot>>| {
                            ask(&mut commands, *root, ConfirmDialog::new(
                                "Publish the timetable?",
                                "Passengers see the new departures at once.",
                                "Publish",
                                "Not yet",
                            ));
                        })
                    })
                    --
                    @variant("Confirm dialog: a dangerous action", bsn! {
                        ~{PushButton::from_label("Delete trains")}
                        on(|_: On<Activate>, mut commands: Commands, root: Single<Entity, With<UiRoot>>| {
                            ask(&mut commands, *root, ConfirmDialog::new(
                                "Delete 3 trains?",
                                "The trains and their timetables are removed. This cannot be undone.",
                                "Delete",
                                "Keep",
                            ).dangerous());
                        })
                    })
                    --
                    @variant("Popover: a popup beside its button", bsn! {
                        ~{PushButton::from_label("Filters")}
                        on(toggle_popover)
                    })
                    --
                    @variant("Menu: the actions of a row", bsn! {
                        ~{row()}
                        Children [
                            ~{Label::regular("Line 1")}
                            --
                            ~{PushButton::from_label("More")}
                            on(toggle_menu)
                        ]
                    })
                    --
                    @variant("Callout at the cursor", bsn! {
                        ~{PushButton::from_label("Show a callout at the cursor")}
                        on(|_: On<Activate>, mut commands: Commands, root: Single<Entity, With<UiRoot>>, callouts: Query<Entity, With<Callout>>| {
                            // A second press takes it away again.
                            if let Some(callout) = callouts.iter().next() {
                                commands.entity(callout).despawn();
                            } else {
                                commands.spawn((
                                    Callout::from_spans([
                                        CalloutSpan::new("Length 120 m ", CalloutTone::Info),
                                        CalloutSpan::new("(too steep)", CalloutTone::Error),
                                    ]),
                                    FollowCursor,
                                    ChildOf(*root),
                                ));
                            }
                        })
                    })
                ]
            ]
        },
    );
}

/// Asks `question`, then tells the answer in a toast.
fn ask(commands: &mut Commands, root: Entity, question: ConfirmDialog) {
    commands.spawn((question, ChildOf(root))).observe(
        move |answered: On<ConfirmAnswered>, mut commands: Commands| {
            let text = if answered.confirmed {
                "Confirmed"
            } else {
                "Canceled"
            };
            commands.spawn((Toast::new(text), ChildOf(root)));
            commands.entity(answered.entity).despawn();
        },
    );
}

/// Marks the popover of the overview.
#[derive(Component)]
struct DemoPopover;

/// Opens the popover beside the pressed button, or takes it away again.
fn toggle_popover(
    pressed: On<Activate>,
    mut commands: Commands,
    popovers: Query<Entity, With<DemoPopover>>,
    root: Single<Entity, With<UiRoot>>,
) {
    if let Some(popover) = popovers.iter().next() {
        commands.entity(popover).despawn();
        return;
    }
    commands
        .spawn((
            Popover::new(pressed.entity).with_name("Filters"),
            DemoPopover,
            ChildOf(*root),
            children![
                Label::regular("Show"),
                (
                    Combo,
                    AccessibleLabel::new("Show"),
                    Selection::builder()
                        .one()
                        .build_with_items(["All lines", "Open lines"].map(Item::new)),
                ),
            ],
        ))
        .observe(|closed: On<PopoverClosed>, mut commands: Commands| {
            commands.entity(closed.entity).despawn();
        });
}

/// Marks the menu popover of the overview.
#[derive(Component)]
struct DemoMenu;

/// Opens the menu beside the pressed button, or takes it away again.
fn toggle_menu(
    pressed: On<Activate>,
    mut commands: Commands,
    menus: Query<Entity, With<DemoMenu>>,
    root: Single<Entity, With<UiRoot>>,
) {
    if let Some(menu) = menus.iter().next() {
        commands.entity(menu).despawn();
        return;
    }
    let entries = [
        MenuEntry::new("Rename").with_shortcut("F2"),
        MenuEntry::new("Duplicate").with_shortcut("Ctrl+D"),
        MenuEntry::new("Archive").disabled(),
        MenuEntry::new("Delete").with_tone(Tone::Danger).in_group(1),
    ];
    commands
        .spawn((
            Popover::new(pressed.entity).with_name("Line 1"),
            DemoMenu,
            ChildOf(*root),
        ))
        .observe(|closed: On<PopoverClosed>, mut commands: Commands| {
            commands.entity(closed.entity).despawn();
        })
        .with_children(|popover| {
            popover
                .spawn((
                    Menu,
                    Selection::builder()
                        .zero_or_one()
                        .build_with_items(entries.map(|data| Item { data })),
                ))
                .observe(
                    |chosen: On<MenuActivated>,
                     entries: Query<&Item<MenuEntry>>,
                     root: Single<Entity, With<UiRoot>>,
                     mut commands: Commands| {
                        if let Ok(entry) = entries.get(chosen.item) {
                            let text = format!("Chose {}", entry.data.label);
                            commands.spawn((Toast::new(text), ChildOf(*root)));
                        }
                    },
                );
        });
}

/// Marks a modal of the overview whose body is still to be filled.
#[derive(Component)]
pub(super) struct DemoModal;

pub(super) fn fill_modals(
    mut commands: Commands,
    modals: Query<(Entity, &ModalRefs), With<DemoModal>>,
    panels: Query<&PanelRefs>,
) {
    for (modal, refs) in &modals {
        let Ok(panel) = panels.get(refs.panel()) else {
            continue;
        };
        commands.entity(modal).remove::<DemoModal>();
        commands.spawn((
            Label::regular("Trains on it stop at the next station."),
            Node {
                align_self: AlignSelf::Center,
                ..default()
            },
            ChildOf(panel.body()),
        ));
        commands.spawn((
            Combo,
            AccessibleLabel::new("Track"),
            Selection::builder()
                .one()
                .build_with_items(["Keep the track", "Remove the track"].map(Item::new)),
            ChildOf(panel.body()),
        ));
    }
}

/// Marks the callout of the overview that follows the cursor.
#[derive(Component)]
pub(super) struct FollowCursor;

pub(super) fn follow_cursor(
    window: Single<&Window, With<PrimaryWindow>>,
    mut callouts: Query<&mut CalloutAt, With<FollowCursor>>,
) {
    if let Some(cursor) = window.cursor_position() {
        for mut at in &mut callouts {
            at.0 = cursor;
        }
    }
}
