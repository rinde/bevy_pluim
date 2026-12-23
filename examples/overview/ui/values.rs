//! The values page(s) of the overview.

#[cfg_attr(
    not(test),
    expect(
        clippy::wildcard_imports,
        reason = "the pages share the imports of `ui`; clippy exempts it in a test target"
    )
)]
use super::*;
use bevy::asset::HandleTemplate;
use bevy::ui::Checked;
use bevy::ui_widgets::{SliderValue, ValueChange};
use bevy_pluim::checkbox::Checkbox;
use bevy_pluim::numeric_stepper::{self, FloatValue, ValueFormat};
use bevy_pluim::text_field::{TextFieldChange, TextFieldCommit, TextFieldError};

#[derive(Component, Debug, Clone, Copy, Default)]
struct ReportLabel;

#[derive(Component, Debug, Clone, Copy)]
struct SharedSlider;

#[derive(Component, Debug, Clone, Copy)]
struct SharedStepper;

#[expect(clippy::expect_used, reason = "the constant ranges are valid")]
pub(super) fn values(spawner: In<StackChildSpawner>, mut commands: Commands) {
    let default_value = Value::new_u8(5, 0, 10, 1).expect("a valid default range");
    let float_value = Value::new_f32(10.0, 5.0, 15.0, 0.5).expect("a valid float range");
    let level_value = Value::new_u8(0, 0, 56, 7).expect("a valid level range");
    let u16_value = Value::new_u16(10, 5, 15, 1).expect("a valid u16 range");
    let u32_value = Value::new_u32(10, 5, 15, 1).expect("a valid u32 range");
    let disabled_value = Value::new_u8(3, 0, 10, 1).expect("a valid disabled range");
    let shared_value = Value::new_f32(5.0, 0.0, 20.0, 0.5).expect("a valid shared range");
    spawner.spawn_scene(
        &mut commands,
        bsn! {
            #Page
            ~{page()}
            Children [
                ~{Label::header("Slider and stepper")}
                --
                ~{groups()}
                Children [
                    @variant("Slider: continuous", bsn! {
                        ~{valid_slider(0.5, 0.0, 1.0, None).with_name("Volume")}
                    })
                    --
                    @variant("Slider: stepped and formatted", bsn! {
                        ~{valid_slider(60.0, 0.0, 120.0, Some(10.0)).with_format(kilometres_per_hour).with_name("Speed")}
                    })
                    --
                    @variant("Slider: disabled", bsn! {
                        ~{valid_slider(4.0, 0.0, 10.0, Some(1.0)).with_name("Locked")}
                        InteractionDisabled
                    })
                    --
                    @variant("Checkbox: off and on", bsn! {
                        ~{row()}
                        Children [
                            ~{Checkbox::new("Show signals")}
                            --
                            ~{Checkbox::new("Show stations")}
                            Checked
                        ]
                    })
                    --
                    @variant("Checkbox: disabled", bsn! {
                        ~{row()}
                        Children [
                            ~{Checkbox::new("Locked off")}
                            InteractionDisabled
                            --
                            ~{Checkbox::new("Locked on")}
                            Checked
                            InteractionDisabled
                        ]
                    })
                    --
                    @variant("Switch: off and on", bsn! {
                        ~{row()}
                        Children [
                            ~{Switch::new("Show signals")}
                            --
                            ~{Switch::new("Show stations")}
                            Checked
                        ]
                    })
                    --
                    @variant("Switch: disabled", bsn! {
                        ~{row()}
                        Children [
                            ~{Switch::new("Locked off")}
                            InteractionDisabled
                            --
                            ~{Switch::new("Locked on")}
                            Checked
                            InteractionDisabled
                        ]
                    })
                    --
                    @variant("Stepper: default", bsn! {
                        NumericStepper
                        ~{default_value}
                    })
                    --
                    @variant("Stepper: disabled", bsn! {
                        NumericStepper
                        ~{disabled_value}
                        InteractionDisabled
                    })
                    --
                    @variant("Stepper: float", bsn! {
                        NumericStepper
                        ~{float_value}
                    })
                    --
                    @variant("Stepper: u16", bsn! {
                        NumericStepper
                        ~{u16_value}
                    })
                    --
                    @variant("Stepper: u32", bsn! {
                        NumericStepper
                        ~{u32_value}
                    })
                    --
                    @variant("Stepper: u8 in steps of 7, own format and names", bsn! {
                        NumericStepper { format: {level as ValueFormat}, decrease_name: "Lower the level", increase_name: "Raise the level" }
                        ~{level_value}
                    })
                    --
                    @variant("Slider: stepped, narrow", bsn! {
                        ~{valid_slider(3.0, 0.0, 10.0, Some(1.0)).with_name("Cars")}
                        Node { width: px(160.0) }
                    })
                    --
                    @variant("Slider and stepper sharing a value", bsn! {
                        ~{row()}
                        Children [
                            ~{valid_slider(5.0, 0.0, 20.0, Some(0.5)).with_name("Shared")}
                            ~{SharedSlider}
                            on(slider_moved)
                            --
                            NumericStepper
                            ~{shared_value}
                            ~{SharedStepper}
                            on(stepper_stepped)
                        ]
                    })
                ]
            ]
        },
    );
}

pub(super) fn kilometres_per_hour(value: f32) -> String {
    format!("{value:.0} km/h")
}

/// A white magnifier on transparent: a ring and a handle toward the lower right.
fn search_icon(images: &mut Assets<Image>) -> Handle<Image> {
    use bevy::asset::RenderAssetUsages;
    use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

    const SIZE: u32 = 48;
    let mut data = vec![0u8; (SIZE * SIZE * 4) as usize];
    let (center, radius) = (Vec2::splat(20.0), 12.0);
    let handle_end = Vec2::splat(42.0);
    let handle_start = center + (handle_end - center).normalize() * radius;
    for y in 0..SIZE {
        for x in 0..SIZE {
            let at = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
            let on_ring = (at.distance(center) - radius).abs() < 2.5;
            let along = (handle_end - handle_start).normalize();
            let t = (at - handle_start)
                .dot(along)
                .clamp(0.0, (handle_end - handle_start).length());
            let on_handle = at.distance(handle_start + along * t) < 2.8;
            if on_ring || on_handle {
                let index = ((y * SIZE + x) * 4) as usize;
                if let Some(pixel) = data.get_mut(index..index + 4) {
                    pixel.copy_from_slice(&[255; 4]);
                }
            }
        }
    }
    images.add(Image::new(
        Extent3d {
            width: SIZE,
            height: SIZE,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    ))
}

pub(super) fn text_fields(
    spawner: In<StackChildSpawner>,
    mut images: ResMut<Assets<Image>>,
    mut commands: Commands,
) {
    let search = search_icon(&mut images);
    let locked_search = search.clone();
    spawner.spawn_scene(
        &mut commands,
        bsn! {
            #Page
            ~{page()}
            Children [
                ~{Label::header("Text field")}
                --
                ~{groups()}
                Children [
                    @variant("With text", bsn! {
                        TextField { value: {"Amsterdam Centraal".to_string()}, name: {Some("Name".to_string())} }
                    })
                    --
                    @variant("Placeholder, narrow", bsn! {
                        TextField {
                            placeholder: {Some("Seed".to_string())},
                            name: {Some("Seed".to_string())},
                            max_width: Val::Px(200.0),
                        }
                    })
                    --
                    @variant("Search icon", bsn! {
                        TextField {
                            placeholder: {Some("Filter by name or type".to_string())},
                            name: {Some("Filter".to_string())},
                            icon: {Some(HandleTemplate::Handle(search))},
                        }
                    })
                    --
                    @variant("Digits only, at most 6", bsn! {
                        TextField {
                            placeholder: {Some("Code".to_string())},
                            name: {Some("Code".to_string())},
                            max_characters: {Some(6)},
                            filter: {Some::<fn(char) -> bool>(|c| c.is_ascii_digit())},
                        }
                    })
                    --
                    @variant("Several lines", bsn! {
                        TextField {
                            value: {"Change at Utrecht.\nThe bicycle stays in the rear carriage, next to the door with the blue sign.\nCall on arrival.\nBring the signed form.".to_string()},
                            placeholder: {Some("Notes".to_string())},
                            name: {Some("Notes".to_string())},
                            lines: 3_u32,
                        }
                    })
                    --
                    @variant("Disabled", bsn! {
                        TextField {
                            placeholder: {Some("Unavailable".to_string())},
                            name: {Some("Locked".to_string())},
                            icon: {Some(HandleTemplate::Handle(locked_search))},
                        }
                        InteractionDisabled
                    })
                    --
                    @variant("Checked while typing", bsn! {
                        TextField { value: {"Jo".to_string()}, name: {Some("Station".to_string())} }
                        TextFieldError({NAME_TOO_SHORT.to_string()})
                        on(check_name)
                    })
                    --
                    @variant("Change and commit events", bsn! {
                        ~{row()}
                        Children [
                            TextField { placeholder: {Some("Type, then Enter".to_string())}, name: {Some("Report".to_string())} }
                            on(|change: On<TextFieldChange>, report: Single<Entity, With<ReportLabel>>, mut commands: Commands| {
                                commands.entity(*report).insert(Label::secondary(format!("Typing: {}", change.value)));
                            })
                            on(|commit: On<TextFieldCommit>, report: Single<Entity, With<ReportLabel>>, mut commands: Commands| {
                                commands.entity(*report).insert(Label::regular(format!("Committed: {}", commit.value)));
                            })
                            --
                            ~{Label::secondary("Nothing yet")}
                            ReportLabel
                        ]
                    })
                ]
            ]
        },
    );
}

const NAME_TOO_SHORT: &str = "Enter at least 3 characters, so the station can be told apart";

fn check_name(change: On<TextFieldChange>, mut commands: Commands) {
    let mut field = commands.entity(change.entity);
    if change.value.chars().count() < 3 {
        field.insert(TextFieldError::new(NAME_TOO_SHORT));
    } else {
        field.remove::<TextFieldError>();
    }
}

fn level(value: &Value) -> String {
    match value.as_u8() {
        Some(0) | None => "Ground".to_string(),
        Some(n) => format!("+{n}"),
    }
}

fn slider_moved(
    change: On<ValueChange<f32>>,
    mut stepper: Single<&mut Value, With<SharedStepper>>,
) {
    if let Value::F32(float_value) = **stepper
        && let Ok(moved) = FloatValue::new(
            change.value,
            float_value.min(),
            float_value.max(),
            float_value.step(),
        )
    {
        **stepper = Value::F32(moved);
    }
}

fn stepper_stepped(
    change: On<numeric_stepper::ValueChange>,
    slider: Single<Entity, With<SharedSlider>>,
    mut commands: Commands,
) {
    if let Some(value) = change.value.as_f32() {
        commands.entity(*slider).insert(SliderValue(value));
    }
}
