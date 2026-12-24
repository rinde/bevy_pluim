//! `Gallery`: image cards in titled groups or a flat grid over a [`Selection`](crate::select::Selection).

use accesskit::Role;
use bevy::a11y::AccessibilityNode;
use bevy::ecs::entity::EntityHashSet;
use bevy::ecs::lifecycle::HookContext;
use bevy::ecs::system::SystemParam;
use bevy::ecs::world::DeferredWorld;
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui::InteractionDisabled;
use bevy::ui::widget::Label as UiLabel;
use bevy::ui_widgets::{Activate, Button};

use crate::HoverLock;
use crate::disabled::faded;
use crate::divider::Divider;
use crate::focus::{
    AccessibilitySync, RovingGroup, RovingItem, TabStop, sync_label, sync_role, sync_toggled,
};
use crate::icon::{Icon, IconColor};
use crate::label::DisabledLabel;
use crate::label::Label;
use crate::select::{Item, SelectionParam, StructureChanges, plan_views};
use crate::theme::{Theme, ThemeColors};

const CARD_WIDTH: f32 = 104.0;
const CARD_HEIGHT: f32 = 92.0;
const IMAGE_WIDTH: f32 = 72.0;
const IMAGE_HEIGHT: f32 = 30.0;
const CARD_GAP: f32 = 6.0;
const CARD_PADDING: f32 = 6.0;
const CARDS_GAP: f32 = 6.0;
const HEADING_GAP: f32 = 8.0;
const GROUP_GAP: f32 = 14.0;
const RING_WIDTH: f32 = 2.0;
const GRID_COLUMN_WIDTH: f32 = 196.0;
const GRID_GAP: f32 = 8.0;
const GRID_IMAGE_HEIGHT: f32 = 64.0;

/// Registers the systems and observers of [`Gallery`].
#[derive(Copy, Clone, Debug)]
pub struct GalleryPlugin;

impl Plugin for GalleryPlugin {
    fn build(&self, app: &mut App) {
        app.register_type::<Item<GalleryCard>>()
            .register_type::<GalleryCard>()
            .register_type::<Gallery>()
            .register_type::<GalleryCardView>()
            .register_type::<GalleryLayer>()
            .register_type::<GalleryLayout>()
            .register_type::<GalleryActs>()
            .add_systems(Update, (sync_cards, update_cards).chain())
            .add_systems(PostUpdate, sync_accessibility.in_set(AccessibilitySync))
            .add_observer(on_activate);
    }
}

fn own_node() -> Node {
    Node {
        align_items: AlignItems::FlexStart,
        column_gap: Val::Px(GROUP_GAP),
        flex_shrink: 0.0,
        ..default()
    }
}

/// Image cards over a [`Selection`](crate::select::Selection) of [`Item<GalleryCard>`]s,
/// under titled groups: picking a card selects its item.
///
/// Put it on an entity with a [`Selection`](crate::select::Selection) of `GalleryCard`
/// items, or a [`Selection::Ref`](crate::select::Selection::Ref) to one. Neighboring items with the
/// same [`GalleryCard::group`] form a group. Children the app adds under it survive a rebuild.
#[derive(Component, Debug, Copy, Clone, Default, Reflect)]
#[reflect(Component)]
#[component(on_add = Self::on_add)]
#[require(
    Name::new("Gallery"),
    Node = own_node(),
    RovingGroup = RovingGroup::radio(),
    AccessibilityNode = AccessibilityNode::from(accesskit::Node::new(Role::RadioGroup)),
)]
pub struct Gallery;

impl Gallery {
    fn on_add(mut world: DeferredWorld, context: HookContext) {
        fill_unset_node!(
            world,
            context.entity,
            own_node(),
            align_items,
            column_gap,
            flex_shrink
        );
    }
}

/// What a card of a [`Gallery`] shows.
#[derive(Debug, Clone, PartialEq, Reflect)]
pub struct GalleryCard {
    /// The image, white on transparent (see [`Icon`]), so that it follows the theme.
    /// Not drawn when [`layers`](Self::layers) is not empty.
    pub image: Handle<Image>,
    /// The text under the image; also the accessible name of the card.
    pub label: String,
    /// The title of the group the card is under.
    pub group: String,
    /// Full-color picture layers, the first at the bottom; they replace [`image`](Self::image).
    pub layers: Vec<GalleryLayer>,
    /// A second line under the label, in the secondary text style.
    pub detail: Option<String>,
}

/// One image of a card's picture, stacked over the layers before it.
#[derive(Debug, Clone, PartialEq, Reflect)]
pub struct GalleryLayer {
    /// The image, drawn in its own colors.
    pub image: Handle<Image>,
    /// A color the image is multiplied by; `None` draws the image as it is.
    pub tint: Option<Color>,
}

impl GalleryLayer {
    /// A layer of `image` in its own colors.
    #[must_use]
    pub const fn new(image: Handle<Image>) -> Self {
        Self { image, tint: None }
    }

    /// This layer multiplied by `tint`.
    #[must_use]
    pub const fn with_tint(mut self, tint: Color) -> Self {
        self.tint = Some(tint);
        self
    }
}

impl GalleryCard {
    /// A card showing `image` and `label` in the group titled `group`.
    pub fn new(image: Handle<Image>, label: impl Into<String>, group: impl Into<String>) -> Self {
        Self {
            image,
            label: label.into(),
            group: group.into(),
            layers: Vec::new(),
            detail: None,
        }
    }

    /// This card with a full-color picture of `layers` instead of its image.
    #[must_use]
    pub fn with_layers(mut self, layers: impl IntoIterator<Item = GalleryLayer>) -> Self {
        self.layers = layers.into_iter().collect();
        self
    }

    /// This card with a second line `detail` under its label.
    #[must_use]
    pub fn with_detail(mut self, detail: impl Into<String>) -> Self {
        self.detail = Some(detail.into());
        self
    }
}

/// How the cards of a [`Gallery`] are laid out; without it, [`Grouped`](Self::Grouped).
#[derive(Component, Debug, Copy, Clone, Default, PartialEq, Eq, Reflect)]
#[reflect(Component)]
#[component(immutable)]
pub enum GalleryLayout {
    /// Titled groups side by side.
    #[default]
    Grouped,
    /// One grid without group titles: columns at least 196 px wide, 8 px apart, as many as the
    /// width allows. Give the gallery a width, such as 100%.
    Grid,
}

/// Makes the cards of a [`Gallery`] act: activating one triggers [`GalleryActivated`] and
/// picks nothing. A hovered card gets the accent ring.
#[derive(Component, Debug, Copy, Clone, Default, Reflect)]
#[reflect(Component)]
#[component(immutable)]
pub struct GalleryActs;

/// Triggered on a [`Gallery`] with [`GalleryActs`] when one of its cards is activated.
#[derive(EntityEvent, Debug, Copy, Clone)]
pub struct GalleryActivated {
    /// The [`Gallery`].
    pub entity: Entity,
    /// The [`Item<GalleryCard>`] of the activated card.
    pub item: Entity,
}

/// One card of a [`Gallery`]: picks its item when it is activated.
///
/// Read its fields with [`item`](Self::item) and [`owner`](Self::owner).
///
/// ```compile_fail
/// use bevy_pluim::gallery::GalleryCardView;
/// # let (item, gallery) = (bevy::prelude::Entity::PLACEHOLDER, bevy::prelude::Entity::PLACEHOLDER);
/// let _ = GalleryCardView { item, owner: gallery };
/// ```
///
/// ```compile_fail
/// use bevy::prelude::*;
/// use bevy_pluim::gallery::GalleryCardView;
/// fn change(mut cards: Query<&mut GalleryCardView>) {}
/// bevy::ecs::system::assert_is_system(change);
/// ```
#[derive(Component, Debug, Copy, Clone, Reflect)]
#[reflect(Component)]
#[component(immutable)]
pub struct GalleryCardView {
    item: Entity,
    owner: Entity,
}

impl GalleryCardView {
    pub(crate) const fn new(item: Entity, owner: Entity) -> Self {
        Self { item, owner }
    }

    /// The [`Item<GalleryCard>`] this card shows.
    #[must_use]
    pub const fn item(&self) -> Entity {
        self.item
    }

    /// The [`Gallery`] this card belongs to.
    #[must_use]
    pub const fn owner(&self) -> Entity {
        self.owner
    }
}

/// The children of a [`GalleryCardView`], for reading.
///
/// ```compile_fail
/// # use bevy::prelude::*;
/// # use bevy_pluim::gallery::GalleryCardRefs;
/// let _ = GalleryCardRefs { image: Entity::PLACEHOLDER, layers: Entity::PLACEHOLDER, label: Entity::PLACEHOLDER, detail: Entity::PLACEHOLDER };
/// ```
///
/// ```compile_fail
/// # use bevy::prelude::*;
/// # use bevy_pluim::gallery::GalleryCardRefs;
/// fn change(mut refs: Query<&mut GalleryCardRefs>) {}
/// bevy::ecs::system::assert_is_system(change);
/// ```
#[derive(Component, Debug, Copy, Clone, Reflect)]
#[reflect(Component)]
#[component(immutable)]
pub struct GalleryCardRefs {
    image: Entity,
    layers: Entity,
    label: Entity,
    detail: Entity,
}

impl GalleryCardRefs {
    /// The [`Icon`] showing the image.
    #[must_use]
    pub const fn image(&self) -> Entity {
        self.image
    }

    /// The box holding the picture layers.
    #[must_use]
    pub const fn layers(&self) -> Entity {
        self.layers
    }

    /// The label text.
    #[must_use]
    pub const fn label(&self) -> Entity {
        self.label
    }

    /// The second line.
    #[must_use]
    pub const fn detail(&self) -> Entity {
        self.detail
    }
}

/// The layout and groups a [`Gallery`] was built for.
#[derive(Component, Debug, Clone, PartialEq, Eq)]
struct BuiltGroups {
    layout: GalleryLayout,
    groups: Vec<(String, Vec<Entity>)>,
}

/// The galleries whose [`GalleryLayout`] or [`GalleryActs`] changed.
#[derive(SystemParam)]
struct ModeChanges<'w, 's> {
    layouts: Query<'w, 's, Entity, Changed<GalleryLayout>>,
    acts: Query<'w, 's, Entity, Changed<GalleryActs>>,
    removed_layouts: RemovedComponents<'w, 's, GalleryLayout>,
    removed_acts: RemovedComponents<'w, 's, GalleryActs>,
}

impl ModeChanges<'_, '_> {
    fn changed(&mut self) -> EntityHashSet {
        let mut changed: EntityHashSet = self.layouts.iter().collect();
        changed.extend(self.acts.iter());
        changed.extend(self.removed_layouts.read());
        changed.extend(self.removed_acts.read());
        changed
    }
}

/// Marks the second-line node of a card.
#[derive(Component, Debug, Copy, Clone)]
struct GalleryDetail;

/// Marks the groups and dividers the gallery spawned itself.
#[derive(Component, Debug, Copy, Clone)]
struct GalleryOwned;

fn label_font(theme: &Theme) -> TextFont {
    TextFont {
        font: theme.body_font.clone().into(),
        font_size: Theme::font_size(theme.font_size_small),
        weight: FontWeight::SEMIBOLD,
        ..default()
    }
}

/// Rebuilds the groups and dividers of a [`Gallery`] whose items or groups changed.
fn sync_cards(
    mut changes: StructureChanges<Gallery, GalleryCard>,
    mut modes: ModeChanges,
    galleries: Query<
        (
            Option<&Children>,
            Option<&BuiltGroups>,
            Option<&GalleryLayout>,
            Has<GalleryActs>,
        ),
        With<Gallery>,
    >,
    mut roving: Query<&mut RovingGroup>,
    owned: Query<(), With<GalleryOwned>>,
    nodes: Query<&Children>,
    cards: Query<&GalleryCardView>,
    items: Query<&Item<GalleryCard>>,
    selections: SelectionParam,
    theme: Res<Theme>,
    mut commands: Commands,
) {
    let mut affected: EntityHashSet = changes.affected(&selections).into_iter().collect();
    for gallery in modes.changed() {
        affected.insert(gallery);
    }
    for gallery in affected {
        let Ok((children, built, layout, acts)) = galleries.get(gallery) else {
            continue;
        };
        if let Ok(mut group) = roving.get_mut(gallery) {
            group.set_acting(acts);
        }
        let layout = layout.copied().unwrap_or_default();
        let values = selections
            .get_items(gallery)
            .map_or(&[][..], |(_, values)| values);
        let mut wanted: Vec<(String, Vec<Entity>)> = Vec::new();
        for item in values.iter().copied() {
            let Ok(card) = items.get(item) else {
                continue;
            };
            match wanted.last_mut() {
                Some((title, cards)) if *title == card.data.group => cards.push(item),
                _ => wanted.push((card.data.group.clone(), vec![item])),
            }
        }
        if layout == GalleryLayout::Grid {
            wanted = vec![(
                String::new(),
                wanted.into_iter().flat_map(|(_, cards)| cards).collect(),
            )];
        }
        let wanted = BuiltGroups {
            layout,
            groups: wanted,
        };
        if built == Some(&wanted) {
            continue;
        }
        // Move kept cards into the new rows as the same entities: they keep their focus and hover.
        let old = children
            .into_iter()
            .flat_map(RelationshipTarget::iter)
            .filter(|child| owned.contains(*child))
            .collect::<Vec<_>>();
        let plan = plan_views(
            old.iter()
                .flat_map(|group| nodes.iter_descendants(*group))
                .filter_map(|card| Some((card, Some(cards.get(card).ok()?.item())))),
            &wanted
                .groups
                .iter()
                .flat_map(|(_, items)| items.iter().copied())
                .collect::<Vec<_>>(),
        );
        let mut kept = plan.slots.into_iter();
        for (index, (title, group_cards)) in wanted.groups.iter().enumerate() {
            let row = if layout == GalleryLayout::Grid {
                commands
                    .spawn((
                        Name::new("GalleryCards"),
                        GalleryOwned,
                        Node {
                            display: Display::Grid,
                            width: Val::Percent(100.0),
                            min_width: Val::Px(0.0),
                            column_gap: Val::Px(GRID_GAP),
                            row_gap: Val::Px(GRID_GAP),
                            grid_template_columns: vec![RepeatedGridTrack::minmax(
                                GridTrackRepetition::AutoFill,
                                MinTrackSizingFunction::Px(GRID_COLUMN_WIDTH),
                                MaxTrackSizingFunction::Fraction(1.0),
                            )],
                            ..default()
                        },
                        ChildOf(gallery),
                    ))
                    .id()
            } else {
                if index > 0 {
                    commands.spawn((Divider::vertical(), GalleryOwned, ChildOf(gallery)));
                }
                let group = commands
                    .spawn((
                        Name::new("GalleryGroup"),
                        GalleryOwned,
                        Node {
                            flex_direction: FlexDirection::Column,
                            row_gap: Val::Px(HEADING_GAP),
                            flex_shrink: 0.0,
                            ..default()
                        },
                        ChildOf(gallery),
                    ))
                    .id();
                commands.spawn((
                    Label::overline(title.as_str()),
                    Node {
                        align_self: AlignSelf::Center,
                        ..default()
                    },
                    ChildOf(group),
                ));
                commands
                    .spawn((
                        Name::new("GalleryCards"),
                        Node {
                            column_gap: Val::Px(CARDS_GAP),
                            ..default()
                        },
                        ChildOf(group),
                    ))
                    .id()
            };
            for item in group_cards {
                match kept.next().flatten() {
                    Some(card) => {
                        commands.entity(card).insert(ChildOf(row));
                    }
                    None => spawn_card(&mut commands, &theme, gallery, row, *item),
                }
            }
        }
        for child in old {
            commands.entity(child).despawn();
        }
        commands.entity(gallery).insert(wanted);
    }
}

fn spawn_card(commands: &mut Commands, theme: &Theme, gallery: Entity, row: Entity, item: Entity) {
    let card = commands.spawn_empty().id();
    let image = commands
        .spawn((
            Icon::bundle(Handle::default(), IMAGE_HEIGHT),
            Pickable::IGNORE,
            ChildOf(card),
        ))
        .insert(Node {
            width: Val::Px(IMAGE_WIDTH),
            height: Val::Px(IMAGE_HEIGHT),
            flex_shrink: 0.0,
            ..default()
        })
        .id();
    let layers = commands
        .spawn((
            Name::new("GalleryLayers"),
            Node {
                display: Display::None,
                width: Val::Px(IMAGE_WIDTH),
                height: Val::Px(IMAGE_HEIGHT),
                flex_shrink: 0.0,
                ..default()
            },
            Pickable::IGNORE,
            ChildOf(card),
        ))
        .id();
    let label = commands
        .spawn((
            Text::new(""),
            TextLayout::justify(Justify::Center),
            label_font(theme),
            Node {
                max_width: Val::Percent(100.0),
                ..default()
            },
            Pickable::IGNORE,
            ChildOf(card),
        ))
        .id();
    let detail = commands
        .spawn((
            Name::new("GalleryDetail"),
            GalleryDetail,
            Node {
                display: Display::None,
                align_self: AlignSelf::Center,
                max_width: Val::Percent(100.0),
                ..default()
            },
            TextLayout::justify(Justify::Center),
            Pickable::IGNORE,
            ChildOf(card),
        ))
        .id();
    commands.entity(card).insert((
        Name::new("GalleryCard"),
        GalleryCardView::new(item, gallery),
        RovingItem::new(gallery, item),
        GalleryCardRefs {
            image,
            layers,
            label,
            detail,
        },
        Button,
        Hovered::default(),
        TabStop,
        Node {
            width: Val::Px(CARD_WIDTH),
            height: Val::Px(CARD_HEIGHT),
            padding: UiRect::all(Val::Px(CARD_PADDING)),
            border: UiRect::all(theme.border_thickness),
            border_radius: BorderRadius::all(theme.control_radius),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            row_gap: Val::Px(CARD_GAP),
            flex_shrink: 0.0,
            ..default()
        },
        BackgroundColor(theme.colors().card_surface),
        BorderColor::all(theme.colors().border),
        ChildOf(row),
    ));
}

#[derive(Debug, Copy, Clone, PartialEq)]
struct CardLook {
    background: Color,
    border: Color,
    ring: bool,
}

/// The look of a card from its state: picked, hovered or at rest. In a gallery that acts, a
/// hovered card has the accent ring and none is picked.
const fn card_look(colors: &ThemeColors, picked: bool, hovered: bool, acts: bool) -> CardLook {
    if acts && hovered {
        CardLook {
            background: colors.hovered_item,
            border: colors.accent,
            ring: true,
        }
    } else if picked {
        CardLook {
            background: colors.hovered_selected_item,
            border: colors.selection_ring,
            ring: true,
        }
    } else {
        CardLook {
            background: if hovered {
                colors.hovered_item
            } else {
                colors.card_surface
            },
            border: colors.border,
            ring: false,
        }
    }
}

// Compare before writing: a field borrowed from `Mut<Node>` marks it changed.
fn set_display(node: &mut Mut<Node>, display: Display) {
    if node.display != display {
        node.display = display;
    }
}

fn set_size(node: &mut Mut<Node>, width: Val, height: Val) {
    if node.width != width || node.height != height {
        node.width = width;
        node.height = height;
    }
}

/// Puts the picture, label, colors and fonts of every card in step with its item and state.
fn update_cards(
    theme: Res<Theme>,
    mut changes: StructureChanges<Gallery, GalleryCard>,
    mut modes: ModeChanges,
    changed_cards: Query<
        Entity,
        Or<(
            Changed<GalleryCardView>,
            Changed<GalleryCardRefs>,
            Changed<Hovered>,
            Added<InteractionDisabled>,
        )>,
    >,
    mut enabled: RemovedComponents<InteractionDisabled>,
    selections: SelectionParam,
    items: Query<&Item<GalleryCard>>,
    galleries: Query<(Option<&GalleryLayout>, Has<GalleryActs>), With<Gallery>>,
    mut cards: Query<(
        Entity,
        &GalleryCardView,
        Ref<GalleryCardRefs>,
        &Hovered,
        Has<InteractionDisabled>,
        &mut BackgroundColor,
        &mut BorderColor,
        &mut Node,
    )>,
    mut icons: Query<
        (&Icon, &mut ImageNode, &mut Node),
        (Without<GalleryCardView>, Without<GalleryDetail>),
    >,
    mut layer_boxes: Query<
        (&mut Node, Option<&Children>),
        (
            Without<GalleryCardView>,
            Without<Icon>,
            Without<GalleryDetail>,
            Without<Text>,
        ),
    >,
    mut layer_images: Query<&mut ImageNode, (Without<GalleryCardView>, Without<Icon>)>,
    mut labels: Query<
        (&mut Text, &mut TextColor, &mut TextFont),
        (Without<GalleryCardView>, Without<GalleryDetail>),
    >,
    mut details: Query<
        (Option<&Label>, &mut Node),
        (With<GalleryDetail>, Without<GalleryCardView>),
    >,
    mut commands: Commands,
    hover_lock: Res<HoverLock>,
) {
    let mut affected: EntityHashSet = changes.affected(&selections).into_iter().collect();
    affected.extend(modes.changed());
    let mut stale: EntityHashSet = changed_cards.iter().collect();
    stale.extend(enabled.read());
    if theme.is_changed() || !affected.is_empty() {
        stale.extend(
            cards
                .iter()
                .filter(|(_, view, ..)| theme.is_changed() || affected.contains(&view.owner()))
                .map(|(card, ..)| card),
        );
    }
    for card in stale {
        let Ok((_, view, refs, hovered, disabled, mut background, mut border, mut node)) =
            cards.get_mut(card)
        else {
            continue;
        };
        let Ok(item) = items.get(view.item) else {
            continue;
        };
        let (layout, acts) = galleries
            .get(view.owner())
            .map_or((GalleryLayout::Grouped, false), |(layout, acts)| {
                (layout.copied().unwrap_or_default(), acts)
            });
        let grid = layout == GalleryLayout::Grid;
        let picked = !acts
            && selections
                .get(view.owner())
                .is_some_and(|selection| selection.is_selected(view.item));
        let hovered = hover_lock.hovered(*hovered) && !disabled;
        let look = card_look(theme.colors(), picked, hovered, acts);
        background.set_if_neq(BackgroundColor(look.background));
        border.set_if_neq(BorderColor::all(look.border));
        let thickness = if look.ring {
            Val::Px(RING_WIDTH)
        } else {
            theme.border_thickness
        };
        if node.border.left != thickness {
            node.border = UiRect::all(thickness);
        }
        if theme.is_changed() {
            let radius = BorderRadius::all(theme.control_radius);
            node.reborrow()
                .map_unchanged(|node| &mut node.border_radius)
                .set_if_neq(radius);
        }
        let (width, height) = if grid {
            (Val::Percent(100.0), Val::Auto)
        } else {
            (Val::Px(CARD_WIDTH), Val::Px(CARD_HEIGHT))
        };
        set_size(&mut node, width, height);

        let layered = !item.data.layers.is_empty();
        let (picture_width, picture_height) = if grid {
            (Val::Percent(100.0), Val::Px(GRID_IMAGE_HEIGHT))
        } else {
            (Val::Px(IMAGE_WIDTH), Val::Px(IMAGE_HEIGHT))
        };
        if let Ok((icon, mut image, mut picture)) = icons.get_mut(refs.image) {
            let tint = if disabled {
                IconColor::TextDisabled
            } else {
                IconColor::TextPrimary
            };
            if icon.color != tint {
                commands.entity(refs.image).insert(Icon { color: tint });
            }
            if image.image != item.data.image {
                image.image = item.data.image.clone();
            }
            let display = if layered {
                Display::None
            } else {
                Display::Flex
            };
            set_display(&mut picture, display);
            set_size(&mut picture, picture_width, picture_height);
        }
        if let Ok((mut picture, children)) = layer_boxes.get_mut(refs.layers) {
            let display = if layered {
                Display::Flex
            } else {
                Display::None
            };
            set_display(&mut picture, display);
            set_size(&mut picture, picture_width, picture_height);
            sync_layers(
                &mut commands,
                refs.layers,
                children.map_or(&[][..], |children| &children[..]),
                &item.data.layers,
                disabled,
                &mut layer_images,
            );
        }
        if let Ok((mut text, mut color, mut font)) = labels.get_mut(refs.label) {
            if text.0 != item.data.label {
                item.data.label.clone_into(&mut text.0);
            }
            color.set_if_neq(TextColor(if disabled {
                theme.colors().text_disabled
            } else if picked || hovered {
                theme.colors().text_primary
            } else {
                theme.colors().text_secondary
            }));
            if theme.is_changed() || refs.is_added() {
                font.set_if_neq(label_font(&theme));
            }
        }
        if let Ok((label, mut detail_node)) = details.get_mut(refs.detail) {
            let display = if item.data.detail.is_some() {
                Display::Flex
            } else {
                Display::None
            };
            set_display(&mut detail_node, display);
            match (&item.data.detail, label) {
                (Some(wanted), Some(Label::Secondary(shown))) if shown == wanted => {}
                (Some(wanted), _) => {
                    commands
                        .entity(refs.detail)
                        .insert(Label::secondary(wanted.as_str()));
                }
                (None, Some(_)) => {
                    commands
                        .entity(refs.detail)
                        .remove::<(Label, Text, UiLabel)>();
                }
                (None, None) => {}
            }
            if disabled {
                commands.entity(refs.detail).insert_if_new(DisabledLabel);
            } else {
                commands.entity(refs.detail).remove::<DisabledLabel>();
            }
        }
    }
}

/// Makes `layers_box` hold one absolutely placed image per layer, in order.
fn sync_layers(
    commands: &mut Commands,
    layers_box: Entity,
    children: &[Entity],
    layers: &[GalleryLayer],
    disabled: bool,
    images: &mut Query<&mut ImageNode, (Without<GalleryCardView>, Without<Icon>)>,
) {
    for (index, layer) in layers.iter().enumerate() {
        let tint = layer.tint.unwrap_or(Color::WHITE);
        let tint = if disabled { faded(tint) } else { tint };
        match children.get(index).map(|child| images.get_mut(*child)) {
            Some(Ok(mut image)) => {
                if image.image != layer.image {
                    image.image = layer.image.clone();
                }
                if image.color != tint {
                    image.color = tint;
                }
            }
            Some(Err(_)) => {}
            None => {
                commands.spawn((
                    Name::new("GalleryLayer"),
                    ImageNode::new(layer.image.clone()).with_color(tint),
                    Node {
                        position_type: PositionType::Absolute,
                        width: Val::Percent(100.0),
                        height: Val::Percent(100.0),
                        ..default()
                    },
                    Pickable::IGNORE,
                    ChildOf(layers_box),
                ));
            }
        }
    }
    for extra in children.iter().skip(layers.len()) {
        commands.entity(*extra).despawn();
    }
}

const fn gallery_role(acts: bool) -> Role {
    if acts { Role::Group } else { Role::RadioGroup }
}

/// Keeps the gallery a radio group (a group when its cards act) and each card a radio button
/// (a button). Run after Bevy's button sync.
fn sync_accessibility(
    mut modes: ModeChanges,
    mut galleries: ParamSet<(
        Query<
            (&mut AccessibilityNode, Has<GalleryActs>),
            (
                With<Gallery>,
                Without<GalleryCardView>,
                Changed<AccessibilityNode>,
            ),
        >,
        Query<
            (&mut AccessibilityNode, Has<GalleryActs>),
            (With<Gallery>, Without<GalleryCardView>),
        >,
    )>,
    acting: Query<Has<GalleryActs>, With<Gallery>>,
    mut cards: ParamSet<(
        Query<
            (&GalleryCardView, &mut AccessibilityNode),
            Or<(Changed<AccessibilityNode>, Changed<GalleryCardView>)>,
        >,
        Query<(&GalleryCardView, &mut AccessibilityNode)>,
    )>,
    items: Query<&Item<GalleryCard>>,
    selections: SelectionParam,
    mut changes: StructureChanges<Gallery, GalleryCard>,
) {
    for (mut node, acts) in &mut galleries.p0() {
        sync_role(&mut node, gallery_role(acts));
    }
    let mode_changed = modes.changed();
    for gallery in &mode_changed {
        if let Ok((mut node, acts)) = galleries.p1().get_mut(*gallery) {
            sync_role(&mut node, gallery_role(acts));
        }
    }
    for (view, mut node) in &mut cards.p0() {
        sync_card(view, &mut node, &items, &selections, &acting);
    }
    let mut affected: EntityHashSet = changes.affected(&selections).into_iter().collect();
    affected.extend(mode_changed);
    if affected.is_empty() {
        return;
    }
    for (view, mut node) in &mut cards.p1() {
        if affected.contains(&view.owner()) {
            sync_card(view, &mut node, &items, &selections, &acting);
        }
    }
}

fn sync_card(
    view: &GalleryCardView,
    node: &mut Mut<AccessibilityNode>,
    items: &Query<&Item<GalleryCard>>,
    selections: &SelectionParam,
    acting: &Query<Has<GalleryActs>, With<Gallery>>,
) {
    let Ok(item) = items.get(view.item) else {
        return;
    };
    let acts = acting.get(view.owner()).unwrap_or(false);
    sync_label(node, &item.data.label);
    if acts {
        sync_role(node, Role::Button);
        sync_toggled(node, None);
    } else {
        let picked = selections
            .get(view.owner())
            .is_some_and(|selection| selection.is_selected(view.item));
        sync_role(node, Role::RadioButton);
        sync_toggled(node, Some(picked));
    }
}

/// Picks the card that was used (a click, or Enter or Space on it), or reports it when the
/// gallery acts.
fn on_activate(
    t: On<Activate>,
    views: Query<&GalleryCardView>,
    acting: Query<(), With<GalleryActs>>,
    mut selections: SelectionParam,
    mut commands: Commands,
) {
    let Ok(view) = views.get(t.event().event_target()) else {
        return;
    };
    if acting.contains(view.owner()) {
        commands.trigger(GalleryActivated {
            entity: view.owner(),
            item: view.item,
        });
        return;
    }
    selections.pick(view.owner(), Some(view.item), |selection| {
        selection.toggle_selected(view.item)
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::{DEFAULT_DARK_THEME_COLORS, DEFAULT_LIGHT_THEME_COLORS};

    #[test]
    fn the_picked_card_has_the_selection_ring_and_the_strong_hover_background() {
        for colors in [DEFAULT_LIGHT_THEME_COLORS, DEFAULT_DARK_THEME_COLORS] {
            let look = card_look(&colors, true, false, false);
            assert_eq!(look.background, colors.hovered_selected_item);
            assert_eq!(look.border, colors.selection_ring);
            assert!(look.ring);
        }
    }

    #[test]
    fn a_hovered_card_of_a_gallery_that_acts_has_the_accent_ring_and_is_never_picked() {
        let colors = DEFAULT_LIGHT_THEME_COLORS;
        let look = card_look(&colors, false, true, true);
        assert_eq!(look.border, colors.accent);
        assert!(look.ring);
        assert!(!card_look(&colors, false, false, true).ring);
    }

    #[test]
    fn a_card_that_is_not_picked_is_a_surface_and_hovers_to_the_hover_background() {
        let colors = DEFAULT_LIGHT_THEME_COLORS;
        let rest = card_look(&colors, false, false, false);
        assert_eq!(rest.background, colors.card_surface);
        assert_eq!(rest.border, colors.border);
        assert!(!rest.ring);
        assert_eq!(
            card_look(&colors, false, true, false).background,
            colors.hovered_item
        );
    }
}
