//! `collapsible_card` tests.

use crate::helpers::headless_app;
use bevy::a11y::AccessibilityNode;
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::prelude::*;
use bevy::ui::ComputedNode;
use bevy_pluim::push_button::PushButton;

use bevy::time::TimeUpdateStrategy;
use bevy_pluim::collapsible_card::{
    CollapsibleCard, CollapsibleCardRefs, FOLD_DURATION_SECS, FoldEdge, FoldState,
};
use std::time::Duration;

const NATURAL: f32 = 200.0;
const FRAME_MS: u64 = 30;

fn card_app(card: CollapsibleCard) -> (App, Entity, CollapsibleCardRefs) {
    let mut app = headless_app();
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
        FRAME_MS,
    )));
    let root = app.world_mut().spawn(Node::default()).id();
    let entity = app.world_mut().spawn((card, ChildOf(root))).id();
    app.update();
    app.update();
    let refs = *app.world().get::<CollapsibleCardRefs>(entity).unwrap();
    app.world_mut()
        .entity_mut(refs.body())
        .insert(ComputedNode {
            size: Vec2::new(100.0, NATURAL * 2.0),
            inverse_scale_factor: 0.5,
            ..default()
        });
    (app, entity, refs)
}

fn clip_of(app: &App, refs: CollapsibleCardRefs) -> Entity {
    app.world().get::<ChildOf>(refs.body()).unwrap().parent()
}

fn clip_node(app: &App, refs: CollapsibleCardRefs) -> Node {
    app.world().get::<Node>(clip_of(app, refs)).unwrap().clone()
}

fn height(app: &App, refs: CollapsibleCardRefs) -> f32 {
    let Val::Px(px) = clip_node(app, refs).height else {
        return f32::NAN;
    };
    px
}

fn state(app: &App, card: Entity) -> FoldState {
    *app.world().get::<FoldState>(card).unwrap()
}

fn request(app: &mut App, card: Entity, folded: bool) {
    let value = *app.world().get::<CollapsibleCard>(card).unwrap();
    app.world_mut()
        .entity_mut(card)
        .insert(value.with_folded(folded));
}

fn frames(app: &mut App, count: u32) {
    for _ in 0..count {
        app.update();
    }
}

#[test]
fn an_open_card_shows_its_body_at_its_natural_height() {
    let (app, card, refs) = card_app(CollapsibleCard::new(FoldEdge::Bottom));
    let clip = clip_node(&app, refs);
    assert_eq!((clip.display, clip.height), (Display::Flex, Val::Auto));
    assert_eq!(clip.overflow, Overflow::clip());
    assert_eq!(state(&app, card), FoldState::Open);
}

#[test]
fn a_card_spawned_folded_has_no_body() {
    let (app, card, refs) = card_app(CollapsibleCard::new(FoldEdge::Bottom).with_folded(true));
    assert_eq!(clip_node(&app, refs).display, Display::None);
    assert_eq!(state(&app, card), FoldState::Folded);
}

#[test]
fn folding_animates_the_height_to_zero_and_then_removes_the_body() {
    let (mut app, card, refs) = card_app(CollapsibleCard::new(FoldEdge::Bottom));
    request(&mut app, card, true);
    app.update();
    let first = height(&app, refs);
    assert!(first > 0.0 && first < NATURAL, "{first}");
    assert_eq!(state(&app, card), FoldState::Moving);
    let mut previous = first;
    for _ in 0..4 {
        app.update();
        let now = height(&app, refs);
        assert!(now < previous, "{now} !< {previous}");
        previous = now;
    }
    frames(&mut app, 3);
    let clip = clip_node(&app, refs);
    assert_eq!((clip.display, clip.height), (Display::None, Val::Px(0.0)));
    assert_eq!(state(&app, card), FoldState::Folded);
}

#[test]
fn unfolding_ends_at_an_automatic_height() {
    let (mut app, card, refs) = card_app(CollapsibleCard::new(FoldEdge::Bottom).with_folded(true));
    request(&mut app, card, false);
    app.update();
    assert_eq!(state(&app, card), FoldState::Moving);
    assert_eq!(clip_node(&app, refs).display, Display::Flex);
    frames(&mut app, 3);
    let mid = height(&app, refs);
    assert!(mid > 0.0 && mid < NATURAL, "{mid}");
    frames(&mut app, 6);
    let clip = clip_node(&app, refs);
    assert_eq!((clip.display, clip.height), (Display::Flex, Val::Auto));
    assert_eq!(state(&app, card), FoldState::Open);
}

#[test]
fn the_animation_takes_about_the_fold_duration() {
    let (mut app, card, _) = card_app(CollapsibleCard::new(FoldEdge::Top));
    request(&mut app, card, true);
    #[expect(clippy::cast_sign_loss, reason = "a frame count is not negative")]
    let needed = (FOLD_DURATION_SECS * 1000.0 / FRAME_MS as f32).ceil() as u32;
    frames(&mut app, needed - 2);
    assert_eq!(state(&app, card), FoldState::Moving);
    frames(&mut app, 3);
    assert_eq!(state(&app, card), FoldState::Folded);
}

#[test]
fn reversing_mid_animation_continues_from_the_current_height() {
    let (mut app, card, refs) = card_app(CollapsibleCard::new(FoldEdge::Bottom));
    request(&mut app, card, true);
    frames(&mut app, 3);
    let before = height(&app, refs);
    request(&mut app, card, false);
    app.update();
    let after = height(&app, refs);
    assert!(after > before, "{after} !> {before}");
    assert!(
        after - before < NATURAL * 0.4,
        "jumped from {before} to {after}"
    );
    assert_eq!(state(&app, card), FoldState::Moving);
    frames(&mut app, 6);
    assert_eq!(clip_node(&app, refs).height, Val::Auto);
    assert_eq!(state(&app, card), FoldState::Open);
}

#[test]
fn a_folded_body_takes_no_focus_and_the_header_keeps_its_own() {
    let (mut app, card, refs) = card_app(CollapsibleCard::new(FoldEdge::Bottom));
    let in_body = app
        .world_mut()
        .spawn((PushButton::from_label("Body"), ChildOf(refs.body())))
        .id();
    let in_header = app
        .world_mut()
        .spawn((PushButton::from_label("Header"), ChildOf(refs.header())))
        .id();
    let index = |app: &App, e: Entity| app.world().get::<TabIndex>(e).unwrap().0;
    frames(&mut app, 2);
    assert_eq!(index(&app, in_body), 0);
    request(&mut app, card, true);
    frames(&mut app, 10);
    assert_eq!(index(&app, in_body), -1);
    assert_eq!(index(&app, in_header), 0);
    assert_eq!(clip_node(&app, refs).display, Display::None);
    request(&mut app, card, false);
    frames(&mut app, 10);
    assert_eq!(index(&app, in_body), 0);
}

#[test]
fn the_header_is_on_the_anchored_side_of_the_body() {
    for (anchor, header_first) in [(FoldEdge::Top, true), (FoldEdge::Bottom, false)] {
        let (app, card, refs) = card_app(CollapsibleCard::new(anchor));
        let clip = clip_of(&app, refs);
        let children: Vec<Entity> = app.world().get::<Children>(card).unwrap().to_vec();
        let expected = if header_first {
            vec![refs.header(), clip]
        } else {
            vec![clip, refs.header()]
        };
        assert_eq!(children, expected, "{anchor:?}");
    }
}

#[test]
fn changing_the_anchor_moves_the_header() {
    let (mut app, card, refs) = card_app(CollapsibleCard::new(FoldEdge::Bottom));
    app.world_mut()
        .entity_mut(card)
        .insert(CollapsibleCard::new(FoldEdge::Top));
    frames(&mut app, 2);
    let children: Vec<Entity> = app.world().get::<Children>(card).unwrap().to_vec();
    assert_eq!(children[0], refs.header());
    assert_eq!(
        app.world().get::<CollapsibleCardRefs>(card).unwrap(),
        &refs,
        "the parts are built once"
    );
}

#[test]
fn the_card_is_exposed_as_expanded_or_collapsed() {
    let (mut app, card, _) = card_app(CollapsibleCard::new(FoldEdge::Bottom));
    let expanded = |app: &App| {
        app.world()
            .get::<AccessibilityNode>(card)
            .unwrap()
            .is_expanded()
    };
    frames(&mut app, 2);
    assert_eq!(expanded(&app), Some(true));
    request(&mut app, card, true);
    frames(&mut app, 2);
    assert_eq!(expanded(&app), Some(false));
    request(&mut app, card, false);
    frames(&mut app, 2);
    assert_eq!(expanded(&app), Some(true));
}
