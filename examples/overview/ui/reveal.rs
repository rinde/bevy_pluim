//! The reveal page of the overview.

#[cfg_attr(
    not(test),
    expect(
        clippy::wildcard_imports,
        reason = "the pages share the imports of `ui`; clippy exempts it in a test target"
    )
)]
use super::*;
use bevy_pluim::reveal::{RevealControl, RevealGroup};

pub(super) fn reveal(spawner: In<StackChildSpawner>, icon: Res<Icon>, mut commands: Commands) {
    let icon = icon.0.clone();
    spawner.spawn_scene(
        &mut commands,
        bsn! {
            #Page
            ~{page()}
            Children [
                ~{Label::header("Reveal")}
                --
                ~{groups()}
                Children [
                    @variant("Controls above cars in a scroll area", bsn! {
                        Node { width: px(360.0), height: px(150.0) }
                        @strip(icon)
                    })
                ]
            ]
        },
    );
}

fn strip(icon: Handle<Image>) -> impl Scene {
    ScrollArea::scene(
        move || {
            bsn_list! {
                Node {
                    flex_direction: FlexDirection::Row,
                    column_gap: px(16.0),
                    padding: UiRect::all(px(8.0)),
                }
                Children [
                    @car("Engine", icon.clone(), false)
                    --
                    @car("Wagon", icon.clone(), true)
                    --
                    @car("Tender", icon.clone(), true)
                ]
            }
        },
        false,
        true,
    )
}

#[expect(clippy::expect_used, reason = "the constant range is valid")]
fn car(name: &'static str, icon: Handle<Image>, paintable: bool) -> impl Scene {
    let swatches = COLORS
        .iter()
        .filter(|c| c.variant == bevy_pluim::tailwind::Variant::V500)
        .map(|c| Item { data: c.color })
        .collect::<Vec<_>>();
    let count = Value::new_u8(1, 0, 9, 1).expect("a valid car count range");
    bsn! {
        RevealGroup
        Node {
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            row_gap: px(6.0),
        }
        Children [
            RevealControl
            Node {
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                column_gap: px(6.0),
            }
            Children [
                NumericStepper
                ~{count}
                --
                IconButton { icon: {icon}, name: "Remove", size: IconButtonSize::Regular }
                --
                @paint(paintable, swatches)
            ]
            --
            ~{Card}
            Node {
                width: px(110.0),
                height: px(50.0),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
            }
            Children [ ~{Label::secondary(name)} ]
        ]
    }
}

fn paint(paintable: bool, swatches: Vec<Item<Color>>) -> impl Scene {
    bsn! {
        Node { display: {if paintable { Display::Flex } else { Display::None }} }
        Children [
            ColorPaletteCombo
            ~{AccessibleLabel::new("Paint color")}
            ~{ListLayout::VerticalGrid { columns: 11 }}
            @{Selection::builder().one().scene_with_items(swatches)}
        ]
    }
}
