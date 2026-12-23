//! `label` tests.

use crate::helpers::{access_of, headless_app, settle};
use bevy::prelude::*;
use bevy::text::{DEFAULT_REM_SIZE_PX, LetterSpacing};
use bevy_pluim::kbd::Kbd;
use bevy_pluim::label::Label;
use bevy_pluim::pill::{Pill, PillTone};
use bevy_pluim::theme::{DEFAULT_LIGHT_THEME_COLORS, Theme};

#[test]
fn each_label_variant_gets_its_color_and_size_and_a_theme_change_restyles_it() {
    let mut app = headless_app();
    let root = app.world_mut().spawn(Node::default()).id();
    let mut spawn = |label: Label| app.world_mut().spawn((label, ChildOf(root))).id();
    let title = spawn(Label::title("Trains"));
    let regular = spawn(Label::regular("Row"));
    let secondary = spawn(Label::secondary("4 on the network"));
    let caption = spawn(Label::caption("A to B"));
    let overline = spawn(Label::overline("Locomotives"));
    app.update();
    app.update();

    let look = |app: &App, entity: Entity| {
        let e = app.world().entity(entity);
        (
            e.get::<TextColor>().unwrap().0,
            e.get::<TextFont>().unwrap().font_size,
        )
    };
    let check = |app: &App| {
        let theme = app.world().get_resource::<Theme>().unwrap();
        let c = theme.colors();
        assert_eq!(
            look(app, title),
            (
                c.text_primary,
                FontSize::Rem(theme.font_size_title / DEFAULT_REM_SIZE_PX)
            )
        );
        assert_eq!(
            look(app, regular),
            (
                c.text_primary,
                FontSize::Rem(theme.font_size_secondary / DEFAULT_REM_SIZE_PX)
            )
        );
        assert_eq!(
            look(app, secondary),
            (
                c.text_secondary,
                FontSize::Rem(theme.font_size_secondary / DEFAULT_REM_SIZE_PX)
            )
        );
        assert_eq!(
            look(app, caption),
            (
                c.text_tertiary,
                FontSize::Rem(theme.font_size_small / DEFAULT_REM_SIZE_PX)
            )
        );
        assert_eq!(
            look(app, overline),
            (
                c.text_secondary,
                FontSize::Rem(theme.font_size_overline / DEFAULT_REM_SIZE_PX)
            )
        );
    };
    check(&app);
    assert_eq!(
        app.world().entity(overline).get::<Text>().unwrap().0,
        "LOCOMOTIVES"
    );

    {
        let mut theme = app.world_mut().get_resource_mut::<Theme>().unwrap();
        theme.light_dark_toggle();
        theme.font_size_small = 13.0;
        theme.font_size_overline = 12.0;
    }
    app.update();
    app.update();
    check(&app);
    let overline_font = app.world().entity(overline).get::<TextFont>().unwrap();
    assert_eq!(overline_font.weight, FontWeight::SEMIBOLD);
    assert_eq!(
        app.world().entity(overline).get::<LetterSpacing>().unwrap(),
        &LetterSpacing::Px(0.5)
    );
    assert_eq!(
        app.world().entity(regular).get::<LetterSpacing>().unwrap(),
        &LetterSpacing::default()
    );
}

#[test]
fn replacing_a_kbd_pill_and_label_updates_text_and_accessibility_and_empty_text_keeps_the_node() {
    let mut app = headless_app();
    let root = app.world_mut().spawn(Node::default()).id();
    let kbd = app.world_mut().spawn((Kbd::new("Esc"), ChildOf(root))).id();
    let pill = app
        .world_mut()
        .spawn((Pill::new("running"), ChildOf(root)))
        .id();
    let label = app
        .world_mut()
        .spawn((Label::regular("Row"), ChildOf(root)))
        .id();
    settle(&mut app);

    let text = |app: &App, e: Entity| app.world().get::<Text>(e).unwrap().0.clone();
    assert_eq!(access_of(&app, kbd).2.as_deref(), Some("Esc"));
    assert_eq!(access_of(&app, pill).1.as_deref(), Some("running"));

    app.world_mut().entity_mut(kbd).insert(Kbd::new("Tab"));
    app.world_mut()
        .entity_mut(pill)
        .insert(Pill::new("waiting").with_tone(PillTone::Warning));
    app.world_mut()
        .entity_mut(label)
        .insert(Label::secondary("Other"));
    settle(&mut app);
    assert_eq!(text(&app, kbd), "Tab");
    assert_eq!(access_of(&app, kbd).2.as_deref(), Some("Tab"));
    assert_eq!(text(&app, pill), "WAITING");
    assert_eq!(access_of(&app, pill).1.as_deref(), Some("waiting"));
    assert_eq!(
        app.world().get::<BackgroundColor>(pill).unwrap().0,
        DEFAULT_LIGHT_THEME_COLORS.wait_background
    );
    assert_eq!(text(&app, label), "Other");
    assert_eq!(
        app.world().get::<TextColor>(label).unwrap().0,
        DEFAULT_LIGHT_THEME_COLORS.text_secondary
    );

    app.world_mut().entity_mut(kbd).insert(Kbd::new(""));
    app.world_mut().entity_mut(pill).insert(Pill::new(""));
    app.world_mut().entity_mut(label).insert(Label::regular(""));
    settle(&mut app);
    for e in [kbd, pill, label] {
        assert_eq!(text(&app, e), "");
        assert_ne!(app.world().get::<Node>(e).unwrap().display, Display::None);
    }
    // The label's accessibility node is Bevy's, made by its accessibility plugin, which the
    // headless app lacks.
    assert_eq!(access_of(&app, kbd).2.as_deref(), Some(""));
    assert_eq!(access_of(&app, pill).1.as_deref(), Some(""));

    app.world_mut().entity_mut(kbd).insert(Kbd::new("Esc"));
    app.world_mut().entity_mut(pill).insert(Pill::new("back"));
    app.world_mut()
        .entity_mut(label)
        .insert(Label::regular("Back"));
    settle(&mut app);
    assert_eq!(text(&app, kbd), "Esc");
    assert_eq!(text(&app, pill), "BACK");
    assert_eq!(text(&app, label), "Back");
}

#[test]
fn replacing_a_label_with_an_overline_uppercases_it_and_spaces_its_letters_and_back() {
    let mut app = headless_app();
    let root = app.world_mut().spawn(Node::default()).id();
    let label = app
        .world_mut()
        .spawn((Label::regular("Locomotives"), ChildOf(root)))
        .id();
    settle(&mut app);
    let state = |app: &App| {
        let e = app.world().entity(label);
        (
            e.get::<Text>().unwrap().0.clone(),
            *e.get::<LetterSpacing>().unwrap(),
            e.get::<TextFont>().unwrap().weight,
        )
    };
    assert_eq!(
        state(&app),
        (
            "Locomotives".to_string(),
            LetterSpacing::default(),
            FontWeight::default()
        )
    );

    app.world_mut()
        .entity_mut(label)
        .insert(Label::overline("Locomotives"));
    settle(&mut app);
    assert_eq!(
        state(&app),
        (
            "LOCOMOTIVES".to_string(),
            LetterSpacing::Px(0.5),
            FontWeight::SEMIBOLD
        )
    );

    app.world_mut()
        .entity_mut(label)
        .insert(Label::regular("Locomotives"));
    settle(&mut app);
    assert_eq!(
        state(&app),
        (
            "Locomotives".to_string(),
            LetterSpacing::default(),
            FontWeight::default()
        )
    );
}
