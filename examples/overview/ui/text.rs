//! The text page(s) of the overview.

#[cfg_attr(
    not(test),
    expect(
        clippy::wildcard_imports,
        reason = "the pages share the imports of `ui`; clippy exempts it in a test target"
    )
)]
use super::*;

pub(super) fn labels(spawner: In<StackChildSpawner>, mut commands: Commands) {
    spawner.spawn_scene(
        &mut commands,
        bsn! {
            #Page
            ~{page()}
            Children [
                ~{Label::header("Labels")}
                --
                ~{groups()}
                Children [
                    @variant("Header", bsn! { ~{Label::header("Header")} })
                    --
                    @variant("Title", bsn! { ~{Label::title("Title")} })
                    --
                    @variant("Regular", bsn! { ~{Label::regular("Regular text")} })
                    --
                    @variant("Secondary", bsn! { ~{Label::secondary("Secondary text")} })
                    --
                    @variant("Caption", bsn! { ~{Label::caption("Caption")} })
                    --
                    @variant("Overline", bsn! { ~{Label::overline("Overline")} })
                    --
                    @variant("Ellipsis: too narrow", bsn! {
                        Node { width: px(160.0) }
                        Children [
                            ~{EllipsisLabel::new(Label::regular("Freight from the harbor to the mill"))}
                        ]
                    })
                    --
                    @variant("Divider", bsn! {
                        @{Divider::horizontal_scene()}
                        Node { width: px(200.0) }
                    })
                    --
                    @variant("Key caps", bsn! {
                        ~{row()}
                        Children [
                            ~{Label::regular("Press")}
                            --
                            ~{Kbd::new("Esc")}
                            --
                            ~{Label::regular("to cancel, or")}
                            --
                            ~{Kbd::new("R")}
                            --
                            ~{Label::regular("to rotate")}
                        ]
                    })
                ]
            ]
        },
    );
}

pub(super) fn tags(spawner: In<StackChildSpawner>, icon: Res<Icon>, mut commands: Commands) {
    let icon = icon.0.clone();
    let (neutral, warning, plain) = (icon.clone(), icon.clone(), icon);
    spawner.spawn_scene(
        &mut commands,
        bsn! {
            #Page
            ~{page()}
            Children [
                ~{Label::header("Tags")}
                --
                ~{groups()}
                Children [
                    @variant("Spinner", bsn! { ~{Spinner::new("Loading")} })
                    --
                    @variant("Spinner: large, accent", bsn! {
                        ~{Spinner::new("Saving").with_size(32.0).with_color(IconColor::AccentSubtleText)}
                    })
                    --
                    @variant("Pill: neutral", bsn! { ~{Pill::new("Idle")} })
                    --
                    @variant("Pill: info", bsn! { ~{Pill::new("Running").with_tone(PillTone::Info)} })
                    --
                    @variant("Pill: warning (waiting)", bsn! {
                        ~{Pill::new("Waiting").with_tone(PillTone::Warning)}
                    })
                    --
                    @variant("Pill: problem", bsn! {
                        ~{Pill::new("No path").with_tone(PillTone::Problem)}
                    })
                    --
                    @variant("Line badge: circle", bsn! {
                        ~{LineBadge::new("L3", Srgba::rgb(0.15, 0.39, 0.92)).with_label("Line 3")}
                    })
                    --
                    @variant("Line badge: pill", bsn! {
                        ~{LineBadge::new("IC12", Srgba::rgb(0.98, 0.80, 0.08))}
                    })
                    --
                    @variant("Line badge: small", bsn! {
                        ~{LineBadge::new("7", Srgba::rgb(0.86, 0.15, 0.15)).with_size(LineBadgeSize::Small)}
                    })
                    --
                    @variant("Badge: neutral count", bsn! {
                        IconButton { icon: {neutral}, name: "Trains", size: IconButtonSize::Large }
                        ~{Badge::count(3)}
                        Counted
                    })
                    --
                    @variant("Badge: raise the count", bsn! {
                        ~{PushButton::from_label("Add one")}
                        on(add_one)
                    })
                    --
                    @variant("Badge: none", bsn! {
                        IconButton { icon: {plain}, name: "Stops", size: IconButtonSize::Large }
                    })
                    --
                    @variant("Badge: warning count", bsn! {
                        IconButton { icon: {warning}, name: "Warnings", size: IconButtonSize::Large }
                        ~{Badge::count(12).with_tone(BadgeTone::Warning)}
                    })
                ]
            ]
        },
    );
}

#[derive(Component, Default, Clone)]
pub(super) struct Counted;

fn add_one(
    _: On<Activate>,
    mut commands: Commands,
    badges: Query<(Entity, &Badge), With<Counted>>,
) {
    for (entity, badge) in &badges {
        let count = badge.text.parse::<usize>().unwrap_or(0);
        commands.entity(entity).insert(Badge {
            text: (count + 1).to_string(),
            ..badge.clone()
        });
    }
}
