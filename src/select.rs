//! The selection model: [`Selection`], its items and the helpers that reconcile views with them.

use std::sync::Arc;

use bevy::ecs::change_detection::ContiguousRef;
use bevy::ecs::entity::{EntityHashMap, EntityHashSet};
use bevy::ecs::query::{ArchetypeFilter, QueryData, QueryFilter, QuerySingleError, ROQueryItem};
use bevy::ecs::relationship::{RelatedSpawner, RelationshipTarget};
use bevy::ecs::spawn::SpawnIter;
use bevy::ecs::system::{SystemChangeTick, SystemParam};
use bevy::prelude::*;
use bevy::scene::{EmptySceneEffect, Scene, bsn};
use derive_more::Deref;
use itertools::{Either, Itertools};
use smallvec::{SmallVec, smallvec};

use crate::list::ItemHeader;

/// Registers the systems and observers of the selection model.
#[derive(Copy, Clone, Debug, Default)]
pub struct ItemsPlugin;

impl Plugin for ItemsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, items_change)
            .add_systems(PostUpdate, report_dangling_refs)
            .add_observer(report_missing_items)
            .add_observer(on_add_selection)
            .add_observer(repair_selections)
            .add_observer(on_replace_items_ref)
            .add_observer(on_add_items_ref)
            .register_type::<Item<String>>()
            .register_type::<ItemOf>()
            .register_type::<ItemValues>()
            .register_type::<ItemsRef>()
            .register_type::<ItemSelections>()
            .register_type::<Selection>();
    }
}

/// What is selected: a [`SelectionValue`] on this entity, or a reference to another entity's.
///
/// Immutable: change it through [`SelectionParam`].
#[derive(Component, Debug, Clone, Eq, PartialEq, Reflect)]
#[component(immutable)]
pub enum Selection {
    /// Use the selection on that entity.
    ///
    /// One hop only: a missing target, this entity or another `Ref` resolves to nothing. That is
    /// logged as an `error!` once when the reference is inserted or stops resolving, not per lookup.
    Ref(Entity),
    /// The selection itself.
    Value(SelectionValue),
}

impl Selection {
    /// A selection that refers to the selection on `selection_ref`.
    #[must_use]
    pub const fn reference(selection_ref: Entity) -> Self {
        Self::Ref(selection_ref)
    }

    /// The value, unless this is a reference.
    #[must_use]
    pub const fn as_selection(&self) -> Option<&SelectionValue> {
        match self {
            Self::Ref(_) => None,
            Self::Value(selection) => Some(selection),
        }
    }

    /// The referenced entity, unless this holds a value.
    #[must_use]
    pub const fn as_ref(&self) -> Option<&Entity> {
        match self {
            Self::Ref(entity) => Some(entity),
            Self::Value(_) => None,
        }
    }

    /// Whether `changed` holds for `owner`, the entity with this selection, or for the one it
    /// refers to.
    pub(crate) fn is_changed(&self, owner: Entity, changed: impl Fn(Entity) -> bool) -> bool {
        changed(owner) || self.as_ref().is_some_and(|target| changed(*target))
    }

    /// Starts a [`SelectionBuilder`].
    #[must_use]
    pub const fn builder() -> SelectionBuilder {
        SelectionBuilder
    }
}

/// Chooses the kind of [`SelectionValue`] to build.
#[derive(Copy, Clone, Debug)]
pub struct SelectionBuilder;
/// A [`SelectionValue`] chosen; finish it with an item source.
#[derive(Clone, Debug)]
pub struct SelectionBuilderWithValue {
    value: SelectionValue,
}

impl SelectionBuilder {
    /// Exactly one item is selected; the first non-header item until the user picks one.
    #[must_use]
    pub const fn one(self) -> SelectionBuilderWithValue {
        SelectionBuilderWithValue {
            value: SelectionValue::One(Entity::PLACEHOLDER),
        }
    }

    /// Exactly one item is selected, initially `selection`.
    #[must_use]
    pub const fn one_with(self, selection: Entity) -> SelectionBuilderWithValue {
        SelectionBuilderWithValue {
            value: SelectionValue::One(selection),
        }
    }

    /// At most one item is selected, initially none.
    #[must_use]
    pub const fn zero_or_one(self) -> SelectionBuilderWithValue {
        SelectionBuilderWithValue {
            value: SelectionValue::ZeroOrOne(None),
        }
    }

    /// Any number of items are selected, initially none.
    #[must_use]
    pub const fn zero_or_more(self) -> SelectionBuilderWithValue {
        SelectionBuilderWithValue {
            value: SelectionValue::ZeroOrMore(SmallVec::new_const()),
        }
    }

    /// At least one item is selected; the first non-header item until the user picks others.
    #[must_use]
    pub fn one_or_more(self) -> SelectionBuilderWithValue {
        SelectionBuilderWithValue {
            value: SelectionValue::OneOrMore(smallvec![]),
        }
    }
}

impl SelectionBuilderWithValue {
    /// The selection together with `items`, spawned as its [`ItemValues`].
    #[must_use]
    pub fn build_with_items<I, B>(self, items: I) -> impl Bundle
    where
        B: Bundle,
        I: IntoIterator<Item = B>,
        I::IntoIter: Send + Sync + 'static,
    {
        (
            Selection::Value(self.value),
            ItemValues::spawn(SpawnIter(items.into_iter())),
        )
    }

    /// [`build_with_items`](Self::build_with_items) as a scene, for `@{..}` in `bsn!`.
    #[must_use]
    pub fn scene_with_items<I, B>(self, items: I) -> impl Scene
    where
        B: Bundle + Clone,
        I: IntoIterator<Item = B>,
    {
        let items: Vec<B> = items.into_iter().collect();
        bsn! {
            template(move |context| {
                context.entity.insert(self.clone().build_with_items(items.clone()));
                Ok(EmptySceneEffect)
            })
        }
    }

    /// [`build_with_items_ref`](Self::build_with_items_ref) as a scene, for `@{..}` in `bsn!`.
    #[must_use]
    pub fn scene_with_items_ref(self, items_ref: Entity) -> impl Scene {
        bsn! {
            template(move |context| {
                context.entity.insert(self.clone().build_with_items_ref(items_ref));
                Ok(EmptySceneEffect)
            })
        }
    }

    /// The selection choosing from the items of `items_ref`, so several selections can share one set of items.
    #[must_use]
    pub fn build_with_items_ref(self, items_ref: Entity) -> impl Bundle {
        (Selection::Value(self.value), ItemsRef(items_ref))
    }
}

/// The first of `items` that a user can pick.
fn first_selectable(items: &[Entity], headers: &Query<&ItemHeader>) -> Option<Entity> {
    items
        .iter()
        .copied()
        .find(|item| !headers.get(*item).is_ok_and(|header| header.0))
}

/// `value` without the selected entities that are not in `items`. A `One` or `OneOrMore` that
/// would be left empty takes `fallback`, and is pending without one.
fn retain_items(
    value: &SelectionValue,
    items: &EntityHashSet,
    fallback: Option<Entity>,
) -> SelectionValue {
    let kept = |selected: &Entity| items.contains(selected);
    match value {
        SelectionValue::One(x) if kept(x) => SelectionValue::One(*x),
        SelectionValue::One(_) => SelectionValue::One(fallback.unwrap_or(Entity::PLACEHOLDER)),
        SelectionValue::ZeroOrOne(x) => SelectionValue::ZeroOrOne(x.filter(kept)),
        SelectionValue::OneOrMore(selected) => {
            let mut kept_items: SelectionVec = selected.iter().copied().filter(kept).collect();
            if kept_items.is_empty() {
                kept_items.extend(fallback);
            }
            SelectionValue::OneOrMore(kept_items)
        }
        SelectionValue::ZeroOrMore(selected) => {
            SelectionValue::ZeroOrMore(selected.iter().copied().filter(kept).collect())
        }
    }
}

/// On `Add` only: a source that lost its last item has no [`ItemValues`] either.
fn report_missing_items(
    t: On<Add<Selection>>,
    selections: Query<(&Selection, Has<ItemsRef>, Has<ItemValues>)>,
) {
    let entity = t.event_target();
    if matches!(
        selections.get(entity),
        Ok((Selection::Value(_), false, false))
    ) {
        error!("Selection has no item values {entity}");
    }
}

fn on_add_selection(
    t: On<Insert<Selection>>,
    selections: Query<(&Selection, Option<&ItemsRef>, Option<&ItemValues>)>,
    item_values_query: Query<&ItemValues>,
    headers: Query<&ItemHeader>,
    mut commands: Commands,
) {
    let selection_ref = t.event().event_target();
    let Ok((Selection::Value(value), items_ref, item_values)) = selections.get(selection_ref)
    else {
        return;
    };
    if items_ref.is_some() && item_values.is_some() {
        error!("Ambiguous selection config for {selection_ref}");
        return;
    }
    if !value.is_pending() {
        return;
    }
    let Some(values) = items_ref
        .and_then(|ItemsRef(items_ref)| item_values_query.get(*items_ref).ok())
        .or(item_values)
    else {
        return;
    };
    if let Some(first) = first_selectable(values, &headers) {
        let new_value = retain_items(value, &EntityHashSet::default(), Some(first));
        commands
            .entity(selection_ref)
            .insert(new_value.into_component());
    }
}

/// Logs each [`Selection::Ref`] once when it is found not to resolve.
///
/// Runs after `Update`, so a target may get its selection after the reference in the same frame.
fn report_dangling_refs(
    changed: Query<Entity, Changed<Selection>>,
    mut removed: RemovedComponents<Selection>,
    selections: Query<(Entity, &Selection)>,
    mut reported: Local<EntityHashSet>,
) {
    let mut targets: EntityHashSet = changed.iter().collect();
    for entity in &targets {
        reported.remove(entity);
    }
    let mut referrers = targets.clone();
    for entity in removed.read() {
        reported.remove(&entity);
        targets.insert(entity);
    }
    if targets.is_empty() {
        return;
    }
    referrers.extend(selections.iter().filter_map(|(entity, selection)| {
        matches!(selection, Selection::Ref(target) if targets.contains(target)).then_some(entity)
    }));
    for entity in referrers {
        let Ok((_, &Selection::Ref(target))) = selections.get(entity) else {
            continue;
        };
        let problem = match selections.get(target) {
            Ok((_, Selection::Value(_))) => {
                reported.remove(&entity);
                continue;
            }
            _ if target == entity => "itself",
            Ok(_) => "another Selection::Ref (chains are not followed)",
            Err(_) => "missing or without a Selection",
        };
        if reported.insert(entity) {
            error!(
                "Selection::Ref on {entity} points to {target}, which is {problem}; \
                 a Ref must point to an entity holding a Selection::Value"
            );
        }
    }
}

/// Starts a refresh of the selection on an entity whose [`ItemsRef`] was replaced.
///
/// Queued, because `Discard` runs before the new value is in.
fn on_replace_items_ref(t: On<Discard<ItemsRef>>, mut commands: Commands) {
    commands.run_system_cached_with(refresh_selection_items, t.event_target());
}

/// Starts a refresh of the selection on an entity that gets an [`ItemsRef`] it did not have.
fn on_add_items_ref(t: On<Add<ItemsRef>>, mut commands: Commands) {
    commands.run_system_cached_with(refresh_selection_items, t.event_target());
}

/// Points the selection on `entity` at the items of its (new) [`ItemsRef`].
///
/// Selected items not in the new source are dropped. The selection is inserted again whatever
/// the result, so the widgets that follow it redraw.
fn refresh_selection_items(
    In(entity): In<Entity>,
    selections: Query<(&Selection, Option<&ItemsRef>)>,
    referrers: Query<(Entity, &Selection)>,
    item_values: Query<&ItemValues>,
    headers: Query<&ItemHeader>,
    mut commands: Commands,
) {
    let Ok((selection, items_ref)) = selections.get(entity) else {
        return;
    };
    // Reinsert so widgets that follow this selection look up the source anew.
    for (referrer, referrer_selection) in &referrers {
        if matches!(referrer_selection, Selection::Ref(target) if *target == entity) {
            commands.entity(referrer).insert(referrer_selection.clone());
        }
    }
    let (Selection::Value(value), Some(ItemsRef(items_entity))) = (selection, items_ref) else {
        commands.entity(entity).insert(selection.clone());
        return;
    };
    let items: &[Entity] = item_values.get(*items_entity).map_or(&[], |v| &v.0);
    let new_value = retain_items(
        value,
        &items.iter().copied().collect(),
        first_selectable(items, &headers),
    );
    commands.entity(entity).insert(new_value.into_component());
}

/// Drops the items that left a source from every selection over it, and gives a `One` or
/// `OneOrMore` left without an item the first selectable one.
fn repair_selections(
    changed: On<ItemsChanged>,
    sources: Query<(Option<&ItemValues>, Option<&ItemSelections>)>,
    selections: Query<(&Selection, Has<ItemsRef>)>,
    headers: Query<&ItemHeader>,
    mut commands: Commands,
) {
    let source = changed.entity;
    let Ok((values, sharing)) = sources.get(source) else {
        return;
    };
    let own = matches!(selections.get(source), Ok((_, false))).then_some(source);
    let over_source: Vec<(Entity, &SelectionValue)> = own
        .into_iter()
        .chain(sharing.into_iter().flat_map(RelationshipTarget::iter))
        .filter_map(|entity| {
            let (selection, _) = selections.get(entity).ok()?;
            Some((entity, selection.as_selection()?))
        })
        .collect();
    if over_source.is_empty() {
        return;
    }
    // Read the live items: the event's snapshot can predate a newly selected item.
    let items: &[Entity] = values.map_or(&[], |v| &v.0);
    let fallback = first_selectable(items, &headers);
    let items: EntityHashSet = items.iter().copied().collect();
    for (entity, value) in over_source {
        let new_value = retain_items(value, &items, fallback);
        if new_value != *value {
            commands.entity(entity).insert(new_value.into_component());
        }
    }
}

const DANGLING_SELECTION_REF: &str = "a `Selection::Ref` that points to a `Selection::Value`";

type SelectionVec = SmallVec<[Entity; 4]>;

/// The selected items, and how many may be selected.
///
/// Methods that change it return the new value, or `None` when the change is refused or a no-op.
#[derive(Debug, Clone, Eq, PartialEq, Reflect)]
pub enum SelectionValue {
    /// Exactly one item.
    ///
    /// `One(Entity::PLACEHOLDER)` is the *pending* state; see [`SelectionValue::is_pending`].
    One(Entity),
    /// At most one item.
    ZeroOrOne(Option<Entity>),
    /// At least one item.
    ///
    /// An empty `OneOrMore` is the *pending* state; see [`SelectionValue::is_pending`].
    OneOrMore(SelectionVec),
    /// Any number of items.
    ZeroOrMore(SelectionVec),
}

impl Default for SelectionValue {
    fn default() -> Self {
        Self::ZeroOrOne(None)
    }
}

impl SelectionValue {
    /// Whether this is [`One`](Self::One).
    #[must_use]
    pub const fn is_one(&self) -> bool {
        matches!(self, Self::One(_))
    }

    /// Whether this is [`ZeroOrOne`](Self::ZeroOrOne).
    #[must_use]
    pub const fn is_zero_or_one(&self) -> bool {
        matches!(self, Self::ZeroOrOne(_))
    }

    /// Whether this is [`OneOrMore`](Self::OneOrMore).
    #[must_use]
    pub const fn is_one_or_more(&self) -> bool {
        matches!(self, Self::OneOrMore(_))
    }

    /// Whether this is [`ZeroOrMore`](Self::ZeroOrMore).
    #[must_use]
    pub const fn is_zero_or_more(&self) -> bool {
        matches!(self, Self::ZeroOrMore(_))
    }

    /// This value as a [`Selection`] component.
    #[must_use]
    pub const fn into_component(self) -> Selection {
        Selection::Value(self)
    }

    /// Whether more than one item can be selected.
    #[must_use]
    pub const fn allow_multiple(&self) -> bool {
        match self {
            Self::One(_) | Self::ZeroOrOne(_) => false,
            Self::OneOrMore(_) | Self::ZeroOrMore(_) => true,
        }
    }

    /// Whether this is a mandatory selection still waiting for its first item.
    ///
    /// A pending selection selects nothing and consumers never look up a view for the
    /// placeholder. The first `ItemsChanged` that brings a non-header
    /// item selects it.
    #[must_use]
    pub fn is_pending(&self) -> bool {
        match self {
            Self::One(selected) => *selected == Entity::PLACEHOLDER,
            Self::OneOrMore(items) => items.is_empty(),
            Self::ZeroOrOne(_) | Self::ZeroOrMore(_) => false,
        }
    }

    /// Whether `item` is selected.
    #[must_use]
    pub fn is_selected(&self, item: Entity) -> bool {
        match self {
            Self::One(selected) => *selected != Entity::PLACEHOLDER && selected == &item,
            Self::ZeroOrOne(selected) => selected.is_some_and(|s| s == item),
            Self::OneOrMore(items) | Self::ZeroOrMore(items) => items.contains(&item),
        }
    }

    /// The selected items, in selection order.
    pub fn iter(&self) -> impl Iterator<Item = Entity> {
        match self {
            Self::One(selected) => Either::Left(
                Some(*selected)
                    .filter(|selected| *selected != Entity::PLACEHOLDER)
                    .into_iter(),
            ),
            Self::ZeroOrOne(selected) => Either::Left((*selected).into_iter()),
            Self::OneOrMore(items) | Self::ZeroOrMore(items) => {
                Either::Right(items.iter().copied())
            }
        }
    }

    /// Whether no item is selected.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        match self {
            Self::One(selected) => *selected == Entity::PLACEHOLDER,
            Self::ZeroOrOne(selected) => selected.is_none(),
            Self::OneOrMore(items) | Self::ZeroOrMore(items) => items.is_empty(),
        }
    }

    /// The number of selected items.
    #[must_use]
    pub fn len(&self) -> usize {
        match self {
            Self::One(selected) => usize::from(*selected != Entity::PLACEHOLDER),
            Self::ZeroOrOne(selected) => usize::from(selected.is_some()),
            Self::OneOrMore(items) | Self::ZeroOrMore(items) => items.len(),
        }
    }

    /// The selected item, if exactly one item is selected.
    #[must_use]
    pub fn single(&self) -> Option<Entity> {
        match self {
            Self::One(selected) => Some(*selected).filter(|s| *s != Entity::PLACEHOLDER),
            Self::ZeroOrOne(selected) => *selected,
            Self::OneOrMore(items) | Self::ZeroOrMore(items) => match items.as_slice() {
                [only] => Some(*only),
                _ => None,
            },
        }
    }

    /// The item that was selected last.
    #[must_use]
    pub fn last(&self) -> Option<Entity> {
        match self {
            Self::One(selected) => Some(*selected).filter(|s| *s != Entity::PLACEHOLDER),
            Self::ZeroOrOne(selected) => *selected,
            Self::OneOrMore(items) | Self::ZeroOrMore(items) if items.is_empty() => None,
            Self::OneOrMore(items) | Self::ZeroOrMore(items) => items.last().copied(),
        }
    }

    /// Selects `new_selection`, or deselects it if it is selected.
    #[must_use]
    pub fn toggle_selected(&self, new_selection: Entity) -> Option<Self> {
        match self {
            Self::One(selected) => (*selected != new_selection).then_some(Self::One(new_selection)),
            Self::ZeroOrOne(selected) => match selected {
                Some(selected) if selected == &new_selection => Some(Self::ZeroOrOne(None)),
                _ => Some(Self::ZeroOrOne(Some(new_selection))),
            },
            Self::OneOrMore(selected) => {
                if let [only] = selected.as_slice() {
                    if *only == new_selection {
                        None
                    } else {
                        let mut clone = selected.clone();
                        clone.push(new_selection);
                        Some(Self::OneOrMore(clone))
                    }
                } else {
                    // more
                    let mut clone = selected.clone();
                    if self.is_selected(new_selection) {
                        clone.retain(|x| *x != new_selection);
                    } else {
                        clone.push(new_selection);
                    }
                    Some(Self::OneOrMore(clone))
                }
            }
            Self::ZeroOrMore(selected) => {
                let mut clone = selected.clone();
                if self.is_selected(new_selection) {
                    clone.retain(|x| *x != new_selection);
                } else {
                    clone.push(new_selection);
                }
                Some(Self::ZeroOrMore(clone))
            }
        }
    }

    /// Adds one item to the selection.
    #[must_use]
    pub fn push(&self, new_selection: Entity) -> Option<Self> {
        self.append([new_selection])
    }

    /// Adds items to the selection, skipping the ones already selected.
    #[must_use]
    pub fn append(&self, iter: impl IntoIterator<Item = Entity>) -> Option<Self> {
        match self {
            // A `One`, or a `ZeroOrOne` that already has a selection, has no room.
            Self::One(_) | Self::ZeroOrOne(Some(_)) => None,
            Self::ZeroOrOne(None) => {
                let res = iter.into_iter().unique().collect::<SelectionVec>();
                match res.as_slice() {
                    [only] => Some(Self::ZeroOrOne(Some(*only))),
                    // nothing to add, or more than a `ZeroOrOne` can hold
                    _ => None,
                }
            }
            Self::OneOrMore(selected) => {
                let new_selected = selected
                    .iter()
                    .copied()
                    .chain(iter)
                    .unique()
                    .collect::<SelectionVec>();
                if new_selected.len() == selected.len() {
                    None
                } else {
                    Some(Self::OneOrMore(new_selected))
                }
            }
            Self::ZeroOrMore(selected) => {
                let new_selected = selected
                    .iter()
                    .copied()
                    .chain(iter)
                    .unique()
                    .collect::<SelectionVec>();
                if new_selected.len() == selected.len() {
                    None
                } else {
                    Some(Self::ZeroOrMore(new_selected))
                }
            }
        }
    }

    /// Removes the item that was selected last.
    #[must_use]
    pub fn pop(&self) -> Option<Self> {
        match self {
            Self::One(_) | Self::ZeroOrOne(None) => None,
            Self::ZeroOrOne(Some(_)) => Some(Self::ZeroOrOne(None)),
            Self::OneOrMore(selection) if selection.len() <= 1 => None,
            Self::OneOrMore(s) => Some(Self::OneOrMore(
                s.iter().take(s.len() - 1).copied().collect(),
            )),
            Self::ZeroOrMore(selection) if selection.is_empty() => None,
            Self::ZeroOrMore(s) => Some(Self::ZeroOrMore(
                s.iter().take(s.len() - 1).copied().collect(),
            )),
        }
    }

    /// Keeps only the first `new_length` selected items.
    #[must_use]
    pub fn trim_to_length(&self, new_length: usize) -> Option<Self> {
        match self {
            Self::One(_) => None,
            Self::OneOrMore(_) if new_length == 0 => None,
            Self::ZeroOrOne(_) if new_length >= 1 => None,
            Self::ZeroOrOne(_) => Some(Self::ZeroOrOne(None)),
            Self::OneOrMore(small_vec) | Self::ZeroOrMore(small_vec)
                if new_length >= small_vec.len() =>
            {
                None
            }
            Self::OneOrMore(small_vec) => Some(Self::OneOrMore(
                small_vec.iter().take(new_length).copied().collect(),
            )),
            Self::ZeroOrMore(small_vec) => Some(Self::ZeroOrMore(
                small_vec.iter().take(new_length).copied().collect(),
            )),
        }
    }

    /// Deselects everything, where the variant allows an empty selection.
    ///
    /// `One` and `OneOrMore` must keep an item, so they refuse (`None`).
    #[must_use]
    pub fn clear(&self) -> Option<Self> {
        match self {
            Self::One(_) | Self::OneOrMore(_) | Self::ZeroOrOne(None) => None,
            Self::ZeroOrOne(Some(_)) => Some(Self::ZeroOrOne(None)),
            Self::ZeroOrMore(s) if s.is_empty() => None,
            Self::ZeroOrMore(_) => Some(Self::ZeroOrMore(smallvec![])),
        }
    }

    /// Replaces the selection with `iter`, keeping its order (duplicates dropped).
    ///
    /// Order matters: the same items in another order give `Some`.
    #[must_use]
    pub fn set_selection(&self, iter: impl IntoIterator<Item = Entity>) -> Option<Self> {
        let mut iter = iter.into_iter().unique();
        match self {
            Self::One(x) => {
                let value = iter.next()?;
                if iter.next().is_some() || *x == value {
                    None
                } else {
                    Some(Self::One(value))
                }
            }
            Self::ZeroOrOne(x) => {
                let value = iter.next();
                if iter.next().is_some() || *x == value {
                    None
                } else {
                    Some(Self::ZeroOrOne(value))
                }
            }
            Self::OneOrMore(x) => {
                let new_vals = iter.collect::<SelectionVec>();
                if new_vals.is_empty() {
                    // a `OneOrMore` must keep at least one element
                    None
                } else if x.as_slice() == new_vals.as_slice() {
                    None
                } else {
                    Some(Self::OneOrMore(new_vals))
                }
            }
            Self::ZeroOrMore(x) => {
                let new_vals = iter.collect::<SelectionVec>();
                if x.as_slice() == new_vals.as_slice() {
                    None
                } else {
                    Some(Self::ZeroOrMore(new_vals))
                }
            }
        }
    }
}

/// The user picked an item in a selection widget, or let one go, by pointer, finger or key.
///
/// Triggered once per pick, after the new [`Selection`] is in place. A change by the app, an item
/// that goes away and a pick that changes nothing trigger none.
#[derive(EntityEvent, Debug, Copy, Clone, PartialEq, Eq)]
pub struct SelectionPicked {
    /// The widget the user worked with: a combo, not the list in its popup, and with a
    /// [`Selection::Ref`] the widget rather than the entity holding the value.
    pub entity: Entity,
    /// The item picked or let go; `None` when the default entry of a
    /// [`ColorPaletteCombo`](crate::color_palette_combo::ColorPaletteCombo) clears the selection.
    pub item: Option<Entity>,
    /// Whether `item` is selected now.
    pub selected: bool,
}

/// On the list in a popup: the widget its picks are reported for.
#[derive(Component, Debug, Copy, Clone)]
pub(crate) struct PickedFor(pub(crate) Entity);

/// System parameter to read and change selections, following any [`Selection::Ref`].
///
/// `F` narrows the selections that [`Self::iter`] and [`Self::single`] see.
///
/// A change is a command, but the getters and later updates of this parameter see it at once,
/// also in a later run of its system or observer before then. Another system, or another `SelectionParam` of the same system, sees it once it is applied.
#[derive(SystemParam)]
pub struct SelectionParam<'w, 's, F: QueryFilter + 'static = ()> {
    selection_refs: Query<'w, 's, &'static Selection>,
    subset: Query<'w, 's, (Entity, &'static Selection), F>,
    item_values: Query<'w, 's, (Entity, &'static ItemValues)>,
    items_refs: Query<'w, 's, (Entity, &'static ItemsRef)>,
    entities: Query<'w, 's, Entity>,
    picked_for: Query<'w, 's, &'static PickedFor>,
    commands: Commands<'w, 's>,
    queued: Local<'s, QueuedSelections>,
}

/// The values a [`SelectionParam`] has queued, by the entity holding them.
#[derive(Default)]
struct QueuedSelections {
    values: EntityHashMap<QueuedSelection>,
    /// Cloned into every command; unshared once none is left.
    commands: Arc<()>,
}

// Not a `SystemBuffer`: an observer's is queued after every run, before its commands are applied.
struct QueuedSelection {
    value: SelectionValue,
    /// Shared with the command until it is applied or dropped.
    command: Arc<()>,
}

impl QueuedSelection {
    fn is_pending(&self) -> bool {
        Arc::strong_count(&self.command) > 1
    }
}

impl<F> SelectionParam<'_, '_, F>
where
    F: QueryFilter + 'static,
{
    /// The selections matching the filter, with the entity holding each value.
    pub fn iter(&self) -> impl Iterator<Item = (Entity, &SelectionValue)> {
        self.subset
            .iter()
            .filter_map(|(entity, selection)| self.find(entity, selection))
    }

    #[expect(
        clippy::disallowed_methods,
        reason = "passes the `Result` on to the caller instead of panicking"
    )]
    /// The one selection in the query, resolved through any `Selection::Ref`.
    ///
    /// # Errors
    ///
    /// If the query does not match exactly one entity, or that entity's
    /// `Selection::Ref` does not point to a value.
    pub fn single(&self) -> Result<(Entity, &SelectionValue), QuerySingleError> {
        self.subset.single().and_then(|(entity, selection)| {
            self.find(entity, selection)
                .ok_or(QuerySingleError::NoEntities(DebugName::borrowed(
                    DANGLING_SELECTION_REF,
                )))
        })
    }

    /// The entity that holds the value of [`Self::single`].
    ///
    /// # Errors
    ///
    /// See [`Self::single`].
    pub fn single_ref(&self) -> Result<Entity, QuerySingleError> {
        self.single().map(|(selection_ref, _)| selection_ref)
    }

    /// The value of the selection on `entity`, following a reference.
    #[must_use]
    pub fn get(&self, entity: Entity) -> Option<&SelectionValue> {
        self.get_with_ref(entity).map(|(_, s)| s)
    }

    /// The entity holding the value of the selection on `entity`.
    #[must_use]
    pub fn get_ref(&self, entity: Entity) -> Option<Entity> {
        self.get_with_ref(entity).map(|(e, _)| e)
    }

    /// [`Self::get_ref`] and [`Self::get`] in one.
    #[must_use]
    pub fn get_with_ref(&self, selection_ref: Entity) -> Option<(Entity, &SelectionValue)> {
        let selection = self.selection_refs.get(selection_ref).ok()?;
        self.find(selection_ref, selection)
    }

    /// Resolves `selection` to the entity holding the value and the value
    /// itself. `None` if a `Selection::Ref` does not point to a `Selection::Value`.
    fn find<'a>(
        &'a self,
        entity: Entity,
        selection: &'a Selection,
    ) -> Option<(Entity, &'a SelectionValue)> {
        let (holder, value) = match selection {
            Selection::Ref(entity_ref) => {
                let value = self.selection_refs.get(*entity_ref).ok()?.as_selection()?;
                (*entity_ref, value)
            }
            Selection::Value(value) => (entity, value),
        };
        let queued = self.queued.values.get(&holder).filter(|q| q.is_pending());
        Some((holder, queued.map_or(value, |q| &q.value)))
    }

    /// The items that the selection on `selection_ref` chooses from, with the entity holding them.
    #[must_use]
    pub fn get_item_values(&self, selection_ref: Entity) -> Option<(Entity, &ItemValues)> {
        let root_selection_ref = self.get_ref(selection_ref)?;
        let items_ref = self
            .items_refs
            .get(root_selection_ref)
            .map_or(root_selection_ref, |(_, ItemsRef(sel))| *sel);

        self.item_values.get(items_ref).ok()
    }

    /// The items that the selection on `selection_ref` chooses from, with the entity they are
    /// on; empty for a source without [`ItemValues`], where [`Self::get_item_values`] is `None`.
    pub(crate) fn get_items(&self, selection_ref: Entity) -> Option<(Entity, &[Entity])> {
        let (_, items_entity) = self.sources_of(selection_ref)?;
        let items = self
            .item_values
            .get(items_entity)
            .map_or(&[][..], |(_, values)| values.as_slice());
        Some((items_entity, items))
    }

    /// [`Selection::is_changed`] for the selection on `widget`; a widget without one is only
    /// changed itself.
    pub(crate) fn is_changed(&self, widget: Entity, changed: impl Fn(Entity) -> bool) -> bool {
        self.selection_refs.get(widget).map_or_else(
            |_| changed(widget),
            |selection| selection.is_changed(widget, &changed),
        )
    }

    /// Whether `widget` has a [`Selection::Ref`] that no longer resolves.
    pub(crate) fn is_dangling(&self, widget: Entity) -> bool {
        self.selection_refs
            .get(widget)
            .is_ok_and(|selection| matches!(selection, Selection::Ref(_)))
            && self.sources_of(widget).is_none()
    }

    /// The entity holding the value of the selection on `widget` and the entity its items are on.
    pub(crate) fn sources_of(&self, widget: Entity) -> Option<(Entity, Entity)> {
        let root = self.get_ref(widget)?;
        let items = self
            .items_refs
            .get(root)
            .map_or(root, |(_, ItemsRef(sel))| *sel);
        // Bevy drops an `ItemsRef` to a gone entity later; do not watch it meanwhile.
        self.entities.contains(items).then_some((root, items))
    }

    /// Changes the one selection matching the filter.
    ///
    /// `updater` returns the new value, or `None` to keep it. Returns whether it changed.
    pub fn update_selection_single(
        &mut self,
        updater: impl FnOnce(&SelectionValue) -> Option<SelectionValue>,
    ) -> bool {
        let Ok((selection_ref, selection)) = self.single() else {
            return false;
        };
        let Some(new_selection) = updater(selection) else {
            return false;
        };
        self.do_update_selection(selection_ref, new_selection);
        true
    }

    /// Changes the selection on `selection_ref`.
    ///
    /// `updater` returns the new value, or `None` to keep it. Returns whether it changed.
    pub fn update_selection(
        &mut self,
        selection_ref: Entity,
        updater: impl FnOnce(&SelectionValue) -> Option<SelectionValue>,
    ) -> bool {
        let Some((selection_ref, selection)) = self.get_with_ref(selection_ref) else {
            return false;
        };
        let Some(new_selection) = updater(selection) else {
            return false;
        };
        self.do_update_selection(selection_ref, new_selection);
        true
    }

    /// [`Self::update_selection`] for the user's pick of `item` on `source`, which also triggers
    /// [`SelectionPicked`].
    pub(crate) fn pick(
        &mut self,
        source: Entity,
        item: Option<Entity>,
        updater: impl FnOnce(&SelectionValue) -> Option<SelectionValue>,
    ) {
        let Some((holder, selection)) = self.get_with_ref(source) else {
            return;
        };
        let Some(new_selection) = updater(selection) else {
            return;
        };
        let selected = item.is_some_and(|item| new_selection.is_selected(item));
        let entity = self
            .picked_for
            .get(source)
            .map_or(source, |widget| widget.0);
        self.do_update_selection(holder, new_selection);
        self.commands.trigger(SelectionPicked {
            entity,
            item,
            selected,
        });
    }

    fn do_update_selection(&mut self, selection_ref: Entity, new_selection: SelectionValue) {
        // Forget all at once: looking for the applied ones would walk every value on each update.
        if Arc::strong_count(&self.queued.commands) == 1 {
            self.queued.values = EntityHashMap::default();
        }
        let command = Arc::new(());
        self.queued.values.insert(
            selection_ref,
            QueuedSelection {
                value: new_selection.clone(),
                command: command.clone(),
            },
        );
        let commands = self.queued.commands.clone();
        self.commands
            .entity(selection_ref)
            .queue(move |mut entity: EntityWorldMut| {
                // Before the insert, so its observers read the component.
                drop((command, commands));
                entity.insert(new_selection.into_component());
            });
    }
}

impl<F> std::fmt::Debug for SelectionParam<'_, '_, F>
where
    F: QueryFilter + 'static,
{
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SelectionParam").finish_non_exhaustive()
    }
}

/// Marks an entity as an item of the [`ItemValues`] on the given entity.
///
/// Bevy's relationship input: reinsert it to move the item to other items.
#[derive(Component, Debug, Clone, Copy, Reflect)]
#[relationship(relationship_target = ItemValues)]
pub struct ItemOf(pub Entity);

/// The items that a selection chooses from.
#[derive(Component, Debug, Default, Clone, Reflect, Deref)]
#[relationship_target(relationship = ItemOf, linked_spawn)]
#[require(Name::new("Items"))]
pub struct ItemValues(Vec<Entity>);

/// Spawns items into an [`ItemValues`].
pub type ItemSpawner<'w> = RelatedSpawner<'w, ItemOf>;

/// An item that can be selected, carrying `data`.
#[derive(Component, Debug, Clone, Reflect)]
#[component(summary_tick)]
#[require(Name::new("Item"))]
pub struct Item<T> {
    /// What the item shows or stands for.
    pub data: T,
}

impl Item<String> {
    /// A text item.
    pub fn new(label: impl Into<String>) -> Self {
        Self { data: label.into() }
    }
}

impl<T: Into<String>> From<T> for Item<String> {
    fn from(value: T) -> Self {
        Self { data: value.into() }
    }
}

/// The entities whose `C` was added or changed since the system last ran.
///
/// Use it instead of a `Changed<C>` filter, which looks at every `C` in every run; this skips
/// each table that the summary tick says is unchanged. `C` needs `#[component(summary_tick)]`.
#[derive(SystemParam)]
pub(crate) struct ChangedRows<'w, 's, C: Component, F: ArchetypeFilter + 'static = ()> {
    rows: Query<'w, 's, (Entity, Ref<'static, C>), F>,
    ticks: SystemChangeTick,
}

impl<C: Component, F: ArchetypeFilter + 'static> ChangedRows<'_, '_, C, F> {
    pub(crate) fn iter(&self) -> impl Iterator<Item = Entity> + '_ {
        let (last_run, this_run) = (self.ticks.last_run(), self.ticks.this_run());
        self.rows
            .contiguous_iter()
            .ok()
            .into_iter()
            .flatten()
            .flat_map(move |(entities, rows)| {
                let (_, ticks) = ContiguousRef::split(rows);
                let len = if ticks.summary_tick_is_changed() == Some(false) {
                    0
                } else {
                    entities.len()
                };
                entities
                    .iter()
                    .zip(ticks.changed())
                    .take(len)
                    .filter(move |(_, tick)| tick.is_newer_than(last_run, this_run))
                    .map(|(entity, _)| *entity)
            })
    }

    pub(crate) fn any(&self) -> bool {
        self.iter().next().is_some()
    }
}

/// The [`Item<T>`]s added or edited since the system last ran.
#[derive(SystemParam)]
pub(crate) struct ChangedItems<'w, 's, T: Send + Sync + 'static> {
    items: ChangedRows<'w, 's, Item<T>>,
    owners: Query<'w, 's, &'static ItemOf>,
}

impl<T: Send + Sync + 'static> ChangedItems<'_, '_, T> {
    /// Each changed item, with its [`ItemValues`] entity if it has one.
    pub(crate) fn iter(&self) -> impl Iterator<Item = (Entity, Option<Entity>)> + '_ {
        self.items
            .iter()
            .map(|item| (item, self.owners.get(item).ok().map(|owner| owner.0)))
    }
}

/// The item type of a [`StructureChanges`] whose widget's views ignore item data.
///
/// No entity has an `Item<NoData>`, so there is no scan of the items in any frame.
#[expect(clippy::empty_enums, reason = "a type no item can have")]
pub(crate) enum NoData {}

/// What changed since the system last ran that a widget `W` over items of type `T` builds its
/// children from, resolved to the widgets it affects.
///
/// [`Self::affected`] is empty in a frame where nothing changed, so a system does no per-item
/// work then.
#[derive(SystemParam)]
pub(crate) struct StructureChanges<'w, 's, W: Component, T: Send + Sync + 'static> {
    widgets: Query<'w, 's, Entity, Changed<W>>,
    all_widgets: Query<'w, 's, Entity, With<W>>,
    values: Query<'w, 's, Entity, Changed<ItemValues>>,
    items: ChangedItems<'w, 's, T>,
    selections: Query<'w, 's, Entity, Changed<Selection>>,
    items_refs: Query<'w, 's, Entity, Changed<ItemsRef>>,
    item_owners: Query<'w, 's, &'static ItemOf>,
    removed_values: RemovedComponents<'w, 's, ItemValues>,
    removed_selections: RemovedComponents<'w, 's, Selection>,
    removed_items: RemovedComponents<'w, 's, Item<T>>,
    removed_item_of: RemovedComponents<'w, 's, ItemOf>,
}

impl<W: Component, T: Send + Sync + 'static> StructureChanges<'_, '_, W, T> {
    /// The widgets that need to look at their items again this frame.
    pub(crate) fn affected(&mut self, selections: &SelectionParam) -> Vec<Entity> {
        // Drain both readers so neither keeps the result non-empty next frame.
        let removed: Vec<Entity> = self
            .removed_items
            .read()
            .chain(self.removed_item_of.read())
            .collect();

        // `ItemValues` goes when its last item does, which `Changed` does not see.
        let mut item_sources: EntityHashSet = EntityHashSet::default();
        item_sources.extend(self.values.iter());
        let unselected: Vec<Entity> = self.removed_selections.read().collect();
        let removed_sources = !unselected.is_empty();
        let before = item_sources.len();
        item_sources.extend(self.removed_values.read());
        let removed_sources = removed_sources || item_sources.len() > before;
        item_sources.extend(self.items.iter().filter_map(|(_, owner)| owner));
        item_sources.extend(
            removed
                .into_iter()
                .filter_map(|item| self.item_owners.get(item).ok().map(|owner| owner.0)),
        );
        // A widget that lost its selection has to clear.
        let selection_sources: EntityHashSet = self.selections.iter().chain(unselected).collect();
        let replaced: EntityHashSet = self.items_refs.iter().collect();

        let mut affected: EntityHashSet = self.widgets.iter().collect();
        if removed_sources
            || !(item_sources.is_empty() && selection_sources.is_empty() && replaced.is_empty())
        {
            for widget in &self.all_widgets {
                if affected.contains(&widget) {
                    continue;
                }
                let named = (removed_sources && selections.is_dangling(widget))
                    || item_sources.contains(&widget)
                    || replaced.contains(&widget)
                    || selections.is_changed(widget, |e| selection_sources.contains(&e))
                    || selections
                        .sources_of(widget)
                        .is_some_and(|(_, items)| item_sources.contains(&items));
                if named {
                    affected.insert(widget);
                }
            }
        }
        affected.into_iter().collect()
    }
}

/// Triggered on an [`ItemValues`] entity when its items change; holds the new items.
#[derive(EntityEvent, Debug, Clone)]
pub struct ItemsChanged {
    /// The [`ItemValues`] entity whose items changed.
    pub entity: Entity,
    /// The new items, shared by every observer.
    pub items: Arc<[Entity]>,
}

/// The `children` that show `items`, in item order, then every other child in its place.
/// `item_of` says which item a child shows, `None` for a child that is not a view.
pub(crate) fn items_in_order(
    children: impl IntoIterator<Item = Entity> + Clone,
    items: &[Entity],
    item_of: impl Fn(Entity) -> Option<Entity>,
) -> Vec<Entity> {
    let mut first_of = bevy::platform::collections::HashMap::new();
    for child in children.clone() {
        if let Some(item) = item_of(child) {
            first_of.entry(item).or_insert(child);
        }
    }
    let mut placed = bevy::platform::collections::HashSet::new();
    let mut wanted: Vec<Entity> = items
        .iter()
        .filter_map(|item| first_of.get(item).copied())
        .filter(|child| placed.insert(*child))
        .collect();
    wanted.extend(children.into_iter().filter(|c| !placed.contains(c)));
    wanted
}

/// What to do with the views of a widget when its wanted views change.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ViewPlan {
    pub(crate) slots: Vec<Option<Entity>>,
    pub(crate) stale: Vec<Entity>,
}

/// Matches the `existing` views with the `wanted` keys, so views of unchanged items keep their entity.
pub(crate) fn plan_views<K: Eq + std::hash::Hash>(
    existing: impl IntoIterator<Item = (Entity, Option<K>)>,
    wanted: &[K],
) -> ViewPlan {
    let mut pool: bevy::platform::collections::HashMap<K, std::collections::VecDeque<Entity>> =
        bevy::platform::collections::HashMap::new();
    let mut stale = Vec::new();
    for (view, key) in existing {
        match key {
            Some(key) => pool.entry(key).or_default().push_back(view),
            None => stale.push(view),
        }
    }
    let slots = wanted
        .iter()
        .map(|key| {
            pool.get_mut(key)
                .and_then(std::collections::VecDeque::pop_front)
        })
        .collect();
    stale.extend(pool.into_values().flatten());
    ViewPlan { slots, stale }
}

/// The children a widget must be given to put its `views` in order as one run, or `None` when
/// despawning the stale views and appending the new ones already does.
pub(crate) fn order_views(
    children: &[Entity],
    is_view: impl Fn(Entity) -> bool,
    views: &[Entity],
    stale: &[Entity],
) -> Option<Vec<Entity>> {
    let current: bevy::platform::collections::HashSet<Entity> = children.iter().copied().collect();
    let mut ordered = Vec::with_capacity(children.len() + views.len());
    let mut placed = false;
    for child in children {
        if is_view(*child) {
            if !placed {
                ordered.extend_from_slice(views);
                placed = true;
            }
        } else {
            ordered.push(*child);
        }
    }
    if !placed {
        ordered.extend_from_slice(views);
    }
    let stale: bevy::platform::collections::HashSet<Entity> = stale.iter().copied().collect();
    let without_stale = children
        .iter()
        .filter(|child| !stale.contains(*child))
        .copied()
        .chain(
            views
                .iter()
                .filter(|view| !current.contains(*view))
                .copied(),
        );
    (!ordered.iter().copied().eq(without_stale)).then_some(ordered)
}

/// Triggers [`ItemsChanged`] for every changed [`ItemValues`], and for an entity that lost its last item.
pub(crate) fn items_change(
    q: Query<(Entity, &ItemValues), Changed<ItemValues>>,
    mut removed: RemovedComponents<ItemValues>,
    values: Query<(), With<ItemValues>>,
    live: Query<Entity>,
    mut commands: Commands,
) {
    for (items_ref, items) in q {
        commands.trigger(ItemsChanged {
            entity: items_ref,
            items: items.iter().collect(),
        });
    }
    for entity in removed.read() {
        if !values.contains(entity) && live.contains(entity) {
            commands.trigger(ItemsChanged {
                entity,
                items: Arc::from([]),
            });
        }
    }
}

/// Lets a selection choose from the [`ItemValues`] on another entity.
///
/// Immutable: insert a new `ItemsRef` to change the item source, which refreshes the selection
/// on the entity. It cannot be queried mutably:
///
/// ```compile_fail
/// # use bevy::prelude::*;
/// # use bevy_pluim::select::ItemsRef;
/// fn edit(mut refs: Query<&mut ItemsRef>) {}
/// # let mut app = App::new();
/// # app.add_systems(Update, edit);
/// # app.update();
/// ```
#[derive(Component, Debug, Clone, Copy, Reflect)]
#[relationship(relationship_target = ItemSelections)]
pub struct ItemsRef(pub Entity);

/// The selections that choose from these items through [`ItemsRef`].
#[derive(Component, Debug, Default, Clone, Reflect, Deref)]
#[relationship_target(relationship = ItemsRef, linked_spawn)]
pub struct ItemSelections(Vec<Entity>);

/// T: The type of the item data.
/// D: Additional query data (optional).
/// F: Additional filter data (optional).
#[derive(SystemParam, Debug)]
pub struct ItemParam<'w, 's, T, D = (), F = ()>
where
    T: Send + Sync + 'static,
    D: QueryData + 'static,
    F: QueryFilter + 'static,
{
    items: Query<'w, 's, (Entity, &'static Item<T>, D), F>,
}

impl<T, D, F> ItemParam<'_, '_, T, D, F>
where
    T: Send + Sync + 'static,
    D: QueryData + 'static,
    F: QueryFilter + 'static,
{
    /// The first item, with its extra query data, for which `predicate` holds.
    pub fn find_item(
        &self,
        predicate: impl Fn(&Item<T>, &ROQueryItem<D>) -> bool,
    ) -> Option<(Entity, &Item<T>, ROQueryItem<'_, '_, D>)> {
        self.items
            .iter()
            .find(|(_, item, e_value)| predicate(item, e_value))
    }

    /// The entity of the first item for which `predicate` holds.
    pub fn find_item_ref(
        &self,
        predicate: impl Fn(&Item<T>, &ROQueryItem<D>) -> bool,
    ) -> Option<Entity> {
        self.find_item(predicate).map(|(item_ref, _, _)| item_ref)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::ecs::error::{FallbackErrorHandler, ignore};
    use bevy::ecs::relationship::RelationshipTarget;
    use bevy::ecs::system::{RunSystemOnce, SystemState};

    #[derive(Component)]
    struct Widget;

    fn e(n: u32) -> Entity {
        Entity::from_raw_u32(n).unwrap_or(Entity::PLACEHOLDER)
    }

    #[test]
    fn a_view_plan_keeps_the_view_of_each_wanted_key_and_drops_the_rest() {
        let plan = plan_views(
            [(e(1), Some('a')), (e(2), Some('b')), (e(3), Some('a'))],
            &['b', 'c', 'a'],
        );
        assert_eq!(plan.slots, vec![Some(e(2)), None, Some(e(1))]);
        assert_eq!(plan.stale, vec![e(3)]);
    }

    #[test]
    fn a_view_plan_never_keeps_a_view_without_a_key_and_reuses_equal_keys_in_order() {
        let plan = plan_views([(e(1), None), (e(2), Some(0)), (e(3), Some(0))], &[0, 0, 0]);
        assert_eq!(plan.slots, vec![Some(e(2)), Some(e(3)), None]);
        assert_eq!(plan.stale, vec![e(1)]);
    }

    #[test]
    fn views_are_ordered_as_one_run_at_the_first_view_around_the_apps_children() {
        // children: app(1), view(2), app(3), view(4); wanted views 4, 5 (new), 2.
        let views = [e(4), e(5), e(2)];
        let is_view = |c: Entity| c == e(2) || c == e(4);
        let ordered = order_views(&[e(1), e(2), e(3), e(4)], is_view, &views, &[]);
        assert_eq!(ordered, Some(vec![e(1), e(4), e(5), e(2), e(3)]));
    }

    #[test]
    fn no_reorder_is_asked_for_when_commands_alone_give_the_order() {
        let is_view = |c: Entity| c != e(1);
        // Stale view 3 despawned, new view 5 appended: 1, 2, 4, 5.
        assert_eq!(
            order_views(
                &[e(1), e(2), e(3), e(4)],
                is_view,
                &[e(2), e(4), e(5)],
                &[e(3)]
            ),
            None
        );
        // No views yet.
        assert_eq!(order_views(&[e(1)], is_view, &[e(5)], &[]), None);
    }

    #[test]
    #[expect(clippy::unwrap_used, reason = "tests may abort loudly")]
    fn a_selection_param_forgets_applied_and_dropped_values_at_the_next_update() {
        let mut world = World::new();
        // The command for the despawned `b` fails.
        world.insert_resource(FallbackErrorHandler(ignore));
        let [a, b, c] = [(); 3].map(|()| {
            world
                .spawn(Selection::Value(SelectionValue::ZeroOrOne(None)))
                .id()
        });
        let item = world.spawn_empty().id();
        let pick = |_: &SelectionValue| Some(SelectionValue::ZeroOrOne(Some(item)));
        let mut state = SystemState::<SelectionParam>::new(&mut world);

        let mut selections = state.get_mut(&mut world).unwrap();
        selections.update_selection(a, pick);
        selections.update_selection(b, pick);
        assert_eq!(selections.queued.values.len(), 2);
        world.despawn(b);
        state.apply(&mut world);

        let mut selections = state.get_mut(&mut world).unwrap();
        selections.update_selection(c, pick);
        assert_eq!(selections.queued.values.keys().collect::<Vec<_>>(), [&c]);
    }

    #[derive(Resource, Default)]
    struct Affected(Vec<Entity>);

    fn structure_app() -> App {
        let mut app = App::new();
        app.init_resource::<Affected>().add_systems(
            Update,
            |mut changes: StructureChanges<Widget, String>,
             selections: SelectionParam,
             mut affected: ResMut<Affected>| {
                affected.0 = changes.affected(&selections);
                affected.0.sort();
            },
        );
        app
    }

    /// The widgets named by the next frame, sorted.
    fn affected_in_next_frame(app: &mut App) -> Vec<Entity> {
        app.update();
        app.world()
            .get_resource::<Affected>()
            .map_or_default(|a| a.0.clone())
    }

    fn sorted<const N: usize>(mut entities: [Entity; N]) -> Vec<Entity> {
        entities.sort();
        entities.to_vec()
    }

    /// A widget over a selection of its own with one item.
    fn widget_with_items(app: &mut App, label: &str) -> (Entity, Entity) {
        let widget = app
            .world_mut()
            .spawn((Widget, Selection::Value(SelectionValue::ZeroOrOne(None))))
            .id();
        let item = app
            .world_mut()
            .spawn((Item::new(label), ItemOf(widget)))
            .id();
        (widget, item)
    }

    #[test]
    fn the_structure_changes_name_no_widget_in_a_frame_without_a_change_and_the_widget_after_one() {
        let mut app = structure_app();
        let (widget, item) = widget_with_items(&mut app, "a");
        assert_eq!(
            affected_in_next_frame(&mut app),
            vec![widget],
            "new entities are changes"
        );
        for _ in 0..3 {
            assert!(affected_in_next_frame(&mut app).is_empty());
        }

        if let Some(mut changed) = app.world_mut().get_mut::<Widget>(widget) {
            changed.set_changed();
        }
        assert_eq!(affected_in_next_frame(&mut app), vec![widget]);
        assert!(affected_in_next_frame(&mut app).is_empty());

        if let Some(mut changed) = app.world_mut().get_mut::<Item<String>>(item) {
            changed.set_changed();
        }
        assert_eq!(affected_in_next_frame(&mut app), vec![widget]);
        assert!(affected_in_next_frame(&mut app).is_empty());

        app.world_mut().entity_mut(item).despawn();
        assert_eq!(
            affected_in_next_frame(&mut app),
            vec![widget],
            "a removed item is a change"
        );
        assert!(affected_in_next_frame(&mut app).is_empty());
    }

    #[test]
    fn a_widget_that_loses_its_selection_is_named() {
        let mut app = structure_app();
        let (widget, _) = widget_with_items(&mut app, "a");
        let _ = affected_in_next_frame(&mut app);
        assert!(affected_in_next_frame(&mut app).is_empty());

        app.world_mut().entity_mut(widget).remove::<Selection>();
        assert_eq!(affected_in_next_frame(&mut app), vec![widget]);
        assert!(affected_in_next_frame(&mut app).is_empty());
    }

    #[test]
    fn a_change_to_one_source_names_only_the_widgets_that_draw_from_it() {
        let mut app = structure_app();
        let (first, first_item) = widget_with_items(&mut app, "a");
        let (second, _) = widget_with_items(&mut app, "b");
        // Two more widgets sharing the first one's selection and its items.
        let shared = app
            .world_mut()
            .spawn((Widget, Selection::reference(first)))
            .id();
        // One with a selection of its own over the first one's items.
        let own = app
            .world_mut()
            .spawn((
                Widget,
                Selection::Value(SelectionValue::ZeroOrOne(None)),
                ItemsRef(first),
            ))
            .id();
        let _ = affected_in_next_frame(&mut app);
        assert!(affected_in_next_frame(&mut app).is_empty());

        // A new item of the first source: its widget, the sharing one and the one over its items.
        app.world_mut().spawn((Item::new("c"), ItemOf(first)));
        assert_eq!(
            affected_in_next_frame(&mut app),
            sorted([first, shared, own])
        );

        // An item changed in place.
        if let Some(mut changed) = app.world_mut().get_mut::<Item<String>>(first_item) {
            changed.set_changed();
        }
        assert_eq!(
            affected_in_next_frame(&mut app),
            sorted([first, shared, own])
        );

        // The second source is independent of all of them.
        app.world_mut().spawn((Item::new("d"), ItemOf(second)));
        assert_eq!(affected_in_next_frame(&mut app), vec![second]);

        // A selection change on the one over the first items touches only it.
        app.world_mut()
            .entity_mut(own)
            .insert(Selection::Value(SelectionValue::ZeroOrOne(None)));
        assert_eq!(affected_in_next_frame(&mut app), vec![own]);

        // The shared one follows the selection it refers to.
        app.world_mut()
            .entity_mut(first)
            .insert(Selection::Value(SelectionValue::ZeroOrOne(None)));
        assert_eq!(affected_in_next_frame(&mut app), sorted([first, shared]));
    }

    #[test]
    fn replacing_the_items_ref_names_the_widget_and_a_removed_item_that_kept_its_owner_names_the_source()
     {
        let mut app = structure_app();
        let (first, first_item) = widget_with_items(&mut app, "a");
        let (second, _) = widget_with_items(&mut app, "b");
        let _ = affected_in_next_frame(&mut app);
        let own = app
            .world_mut()
            .spawn((
                Widget,
                Selection::Value(SelectionValue::ZeroOrOne(None)),
                ItemsRef(first),
            ))
            .id();
        let _ = affected_in_next_frame(&mut app);

        app.world_mut().entity_mut(own).insert(ItemsRef(second));
        assert_eq!(affected_in_next_frame(&mut app), vec![own]);
        assert!(affected_in_next_frame(&mut app).is_empty());

        // An item that stays under its owner but stops being an `Item<String>`.
        app.world_mut()
            .entity_mut(first_item)
            .remove::<Item<String>>();
        assert_eq!(affected_in_next_frame(&mut app), vec![first]);
        assert!(affected_in_next_frame(&mut app).is_empty());
    }

    fn entity(index: u32) -> Entity {
        Entity::from_raw_u32(index).unwrap_or(Entity::PLACEHOLDER)
    }

    // One

    #[test]
    fn toggling_the_current_selection_in_one_is_a_no_op() {
        let value = SelectionValue::One(entity(1));
        assert_eq!(value.toggle_selected(entity(1)), None);
    }

    #[test]
    fn toggling_a_different_entity_in_one_replaces_the_selection() {
        let value = SelectionValue::One(entity(1));
        assert_eq!(
            value.toggle_selected(entity(2)),
            Some(SelectionValue::One(entity(2)))
        );
    }

    #[test]
    fn one_is_never_empty() {
        assert!(!SelectionValue::One(entity(1)).is_empty());
        assert_eq!(SelectionValue::One(entity(1)).len(), 1);
    }

    #[test]
    fn one_reports_is_selected_only_for_its_entity() {
        let value = SelectionValue::One(entity(1));
        assert!(value.is_selected(entity(1)));
        assert!(!value.is_selected(entity(2)));
    }

    #[test]
    fn pushing_to_one_is_refused() {
        assert_eq!(SelectionValue::One(entity(1)).push(entity(2)), None);
    }

    #[test]
    fn popping_one_is_refused() {
        assert_eq!(SelectionValue::One(entity(1)).pop(), None);
    }

    #[test]
    fn trimming_one_is_refused() {
        assert_eq!(SelectionValue::One(entity(1)).trim_to_length(0), None);
    }

    #[test]
    fn clearing_one_is_refused() {
        assert_eq!(SelectionValue::One(entity(1)).clear(), None);
    }

    #[test]
    fn each_variant_query_is_true_for_its_variant_only() {
        let queries = |v: SelectionValue| {
            [
                v.is_one(),
                v.is_zero_or_one(),
                v.is_one_or_more(),
                v.is_zero_or_more(),
            ]
        };
        assert_eq!(
            queries(SelectionValue::One(entity(1))),
            [true, false, false, false]
        );
        assert_eq!(
            queries(SelectionValue::ZeroOrOne(None)),
            [false, true, false, false]
        );
        assert_eq!(
            queries(SelectionValue::OneOrMore(smallvec![])),
            [false, false, true, false]
        );
        assert_eq!(
            queries(SelectionValue::ZeroOrMore(smallvec![])),
            [false, false, false, true]
        );
    }

    // ZeroOrOne

    #[test]
    fn zero_or_one_defaults_to_no_selection() {
        assert_eq!(SelectionValue::default(), SelectionValue::ZeroOrOne(None));
    }

    #[test]
    fn selecting_in_an_empty_zero_or_one_sets_the_selection() {
        let value = SelectionValue::ZeroOrOne(None);
        assert_eq!(
            value.toggle_selected(entity(1)),
            Some(SelectionValue::ZeroOrOne(Some(entity(1))))
        );
    }

    #[test]
    fn toggling_the_current_selection_in_zero_or_one_clears_it() {
        let value = SelectionValue::ZeroOrOne(Some(entity(1)));
        assert_eq!(
            value.toggle_selected(entity(1)),
            Some(SelectionValue::ZeroOrOne(None))
        );
    }

    #[test]
    fn toggling_a_different_entity_in_zero_or_one_replaces_the_selection() {
        let value = SelectionValue::ZeroOrOne(Some(entity(1)));
        assert_eq!(
            value.toggle_selected(entity(2)),
            Some(SelectionValue::ZeroOrOne(Some(entity(2))))
        );
    }

    #[test]
    fn zero_or_one_is_empty_only_without_a_selection() {
        assert!(SelectionValue::ZeroOrOne(None).is_empty());
        assert!(!SelectionValue::ZeroOrOne(Some(entity(1))).is_empty());
    }

    #[test]
    fn appending_one_entity_to_an_empty_zero_or_one_selects_it() {
        let value = SelectionValue::ZeroOrOne(None);
        assert_eq!(
            value.append([entity(1)]),
            Some(SelectionValue::ZeroOrOne(Some(entity(1))))
        );
    }

    #[test]
    fn appending_nothing_to_zero_or_one_is_a_no_op() {
        let value = SelectionValue::ZeroOrOne(None);
        assert_eq!(value.append(std::iter::empty()), None);
    }

    #[test]
    fn appending_two_entities_to_zero_or_one_is_refused() {
        assert_eq!(
            SelectionValue::ZeroOrOne(None).append([entity(1), entity(2)]),
            None
        );
    }

    #[test]
    fn appending_to_an_occupied_zero_or_one_is_refused() {
        assert_eq!(
            SelectionValue::ZeroOrOne(Some(entity(1))).append([entity(2)]),
            None
        );
    }

    #[test]
    fn popping_an_empty_zero_or_one_is_a_no_op() {
        assert_eq!(SelectionValue::ZeroOrOne(None).pop(), None);
    }

    #[test]
    fn popping_zero_or_one_clears_the_selection() {
        assert_eq!(
            SelectionValue::ZeroOrOne(Some(entity(1))).pop(),
            Some(SelectionValue::ZeroOrOne(None))
        );
    }

    #[test]
    fn clearing_zero_or_one_removes_the_selection() {
        assert_eq!(
            SelectionValue::ZeroOrOne(Some(entity(1))).clear(),
            Some(SelectionValue::ZeroOrOne(None))
        );
        assert_eq!(SelectionValue::ZeroOrOne(None).clear(), None);
    }

    #[test]
    fn trimming_zero_or_one_to_zero_clears_it() {
        assert_eq!(
            SelectionValue::ZeroOrOne(Some(entity(1))).trim_to_length(0),
            Some(SelectionValue::ZeroOrOne(None))
        );
    }

    #[test]
    fn trimming_zero_or_one_to_one_is_a_no_op() {
        assert_eq!(
            SelectionValue::ZeroOrOne(Some(entity(1))).trim_to_length(1),
            None
        );
    }

    #[test]
    fn trimming_zero_or_one_beyond_one_is_refused() {
        assert_eq!(
            SelectionValue::ZeroOrOne(Some(entity(1))).trim_to_length(2),
            None
        );
    }

    // OneOrMore

    #[test]
    fn toggling_the_only_entity_in_one_or_more_is_a_no_op() {
        let value = SelectionValue::OneOrMore(smallvec![entity(1)]);
        assert_eq!(value.toggle_selected(entity(1)), None);
    }

    #[test]
    fn toggling_a_new_entity_into_one_or_more_adds_it() {
        let value = SelectionValue::OneOrMore(smallvec![entity(1)]);
        assert_eq!(
            value.toggle_selected(entity(2)),
            Some(SelectionValue::OneOrMore(smallvec![entity(1), entity(2)]))
        );
    }

    #[test]
    fn toggling_a_selected_entity_out_of_one_or_more_removes_it() {
        let value = SelectionValue::OneOrMore(smallvec![entity(1), entity(2)]);
        assert_eq!(
            value.toggle_selected(entity(2)),
            Some(SelectionValue::OneOrMore(smallvec![entity(1)]))
        );
    }

    #[test]
    fn toggling_an_unselected_entity_into_one_or_more_adds_it() {
        let value = SelectionValue::OneOrMore(smallvec![entity(1), entity(2)]);
        assert_eq!(
            value.toggle_selected(entity(3)),
            Some(SelectionValue::OneOrMore(smallvec![
                entity(1),
                entity(2),
                entity(3)
            ]))
        );
    }

    #[test]
    fn pushing_a_duplicate_entity_to_one_or_more_is_a_no_op() {
        let value = SelectionValue::OneOrMore(smallvec![entity(1)]);
        assert_eq!(value.push(entity(1)), None);
    }

    #[test]
    fn pushing_a_new_entity_to_one_or_more_appends_it() {
        let value = SelectionValue::OneOrMore(smallvec![entity(1)]);
        assert_eq!(
            value.push(entity(2)),
            Some(SelectionValue::OneOrMore(smallvec![entity(1), entity(2)]))
        );
    }

    #[test]
    fn popping_a_single_item_one_or_more_is_a_no_op() {
        assert_eq!(SelectionValue::OneOrMore(smallvec![entity(1)]).pop(), None);
    }

    #[test]
    fn popping_one_or_more_removes_the_last_entity() {
        assert_eq!(
            SelectionValue::OneOrMore(smallvec![entity(1), entity(2)]).pop(),
            Some(SelectionValue::OneOrMore(smallvec![entity(1)]))
        );
    }

    #[test]
    fn clearing_one_or_more_is_refused() {
        assert_eq!(
            SelectionValue::OneOrMore(smallvec![entity(1)]).clear(),
            None
        );
    }

    #[test]
    fn trimming_one_or_more_to_zero_is_refused() {
        assert_eq!(
            SelectionValue::OneOrMore(smallvec![entity(1)]).trim_to_length(0),
            None
        );
    }

    #[test]
    fn trimming_one_or_more_beyond_its_length_is_a_no_op() {
        assert_eq!(
            SelectionValue::OneOrMore(smallvec![entity(1), entity(2)]).trim_to_length(5),
            None
        );
    }

    #[test]
    fn trimming_one_or_more_truncates_the_trailing_entities() {
        assert_eq!(
            SelectionValue::OneOrMore(smallvec![entity(1), entity(2), entity(3)]).trim_to_length(1),
            Some(SelectionValue::OneOrMore(smallvec![entity(1)]))
        );
    }

    #[test]
    fn setting_one_or_more_to_an_empty_selection_is_refused() {
        assert_eq!(
            SelectionValue::OneOrMore(smallvec![entity(1)]).set_selection(std::iter::empty()),
            None
        );
    }

    #[test]
    fn setting_one_or_more_to_the_same_entities_in_the_same_order_is_a_no_op() {
        let value = SelectionValue::OneOrMore(smallvec![entity(1), entity(2)]);
        assert_eq!(value.set_selection([entity(1), entity(2)]), None);
    }

    #[test]
    fn setting_one_or_more_to_the_same_entities_in_another_order_reorders_it() {
        let value = SelectionValue::OneOrMore(smallvec![entity(1), entity(2)]);
        assert_eq!(
            value.set_selection([entity(2), entity(1)]),
            Some(SelectionValue::OneOrMore(smallvec![entity(2), entity(1)]))
        );
    }

    #[test]
    fn setting_one_or_more_to_different_entities_replaces_the_selection() {
        let value = SelectionValue::OneOrMore(smallvec![entity(1)]);
        assert_eq!(
            value.set_selection([entity(2)]),
            Some(SelectionValue::OneOrMore(smallvec![entity(2)]))
        );
    }

    // ZeroOrMore

    #[test]
    fn zero_or_more_is_empty_only_without_selected_entities() {
        assert!(SelectionValue::ZeroOrMore(smallvec![]).is_empty());
        assert!(!SelectionValue::ZeroOrMore(smallvec![entity(1)]).is_empty());
    }

    #[test]
    fn toggling_an_unselected_entity_into_zero_or_more_adds_it() {
        let value = SelectionValue::ZeroOrMore(smallvec![]);
        assert_eq!(
            value.toggle_selected(entity(1)),
            Some(SelectionValue::ZeroOrMore(smallvec![entity(1)]))
        );
    }

    #[test]
    fn toggling_a_selected_entity_out_of_zero_or_more_removes_it() {
        let value = SelectionValue::ZeroOrMore(smallvec![entity(1)]);
        assert_eq!(
            value.toggle_selected(entity(1)),
            Some(SelectionValue::ZeroOrMore(smallvec![]))
        );
    }

    #[test]
    fn popping_an_empty_zero_or_more_is_a_no_op() {
        assert_eq!(SelectionValue::ZeroOrMore(smallvec![]).pop(), None);
    }

    #[test]
    fn popping_zero_or_more_removes_the_last_entity() {
        assert_eq!(
            SelectionValue::ZeroOrMore(smallvec![entity(1), entity(2)]).pop(),
            Some(SelectionValue::ZeroOrMore(smallvec![entity(1)]))
        );
    }

    #[test]
    fn clearing_an_empty_zero_or_more_is_a_no_op() {
        assert_eq!(SelectionValue::ZeroOrMore(smallvec![]).clear(), None);
    }

    #[test]
    fn clearing_zero_or_more_empties_the_selection() {
        assert_eq!(
            SelectionValue::ZeroOrMore(smallvec![entity(1)]).clear(),
            Some(SelectionValue::ZeroOrMore(smallvec![]))
        );
    }

    #[test]
    fn trimming_zero_or_more_beyond_its_length_is_a_no_op() {
        assert_eq!(
            SelectionValue::ZeroOrMore(smallvec![entity(1)]).trim_to_length(5),
            None
        );
    }

    #[test]
    fn trimming_zero_or_more_truncates_the_trailing_entities() {
        assert_eq!(
            SelectionValue::ZeroOrMore(smallvec![entity(1), entity(2)]).trim_to_length(0),
            Some(SelectionValue::ZeroOrMore(smallvec![]))
        );
    }

    #[test]
    fn setting_zero_or_more_to_an_empty_selection_empties_it() {
        let value = SelectionValue::ZeroOrMore(smallvec![entity(1)]);
        assert_eq!(
            value.set_selection(std::iter::empty()),
            Some(SelectionValue::ZeroOrMore(smallvec![]))
        );
    }

    #[test]
    fn setting_zero_or_more_to_the_same_entities_in_the_same_order_is_a_no_op() {
        let value = SelectionValue::ZeroOrMore(smallvec![entity(1), entity(2)]);
        assert_eq!(value.set_selection([entity(1), entity(2)]), None);
    }

    #[test]
    fn setting_zero_or_more_to_the_same_entities_in_another_order_reorders_it() {
        let value = SelectionValue::ZeroOrMore(smallvec![entity(1), entity(2)]);
        assert_eq!(
            value.set_selection([entity(2), entity(1)]),
            Some(SelectionValue::ZeroOrMore(smallvec![entity(2), entity(1)]))
        );
    }

    // Cross-variant behavior

    #[test]
    fn single_returns_the_only_selected_entity() {
        assert_eq!(SelectionValue::One(entity(1)).single(), Some(entity(1)));
        assert_eq!(SelectionValue::ZeroOrOne(None).single(), None);
        assert_eq!(
            SelectionValue::OneOrMore(smallvec![entity(1)]).single(),
            Some(entity(1))
        );
        assert_eq!(
            SelectionValue::OneOrMore(smallvec![entity(1), entity(2)]).single(),
            None
        );
    }

    #[test]
    fn last_returns_the_most_recently_selected_entity() {
        assert_eq!(SelectionValue::ZeroOrMore(smallvec![]).last(), None);
        assert_eq!(
            SelectionValue::ZeroOrMore(smallvec![entity(1), entity(2)]).last(),
            Some(entity(2))
        );
    }

    #[test]
    fn iter_yields_all_selected_entities_in_order() {
        let value = SelectionValue::OneOrMore(smallvec![entity(1), entity(2)]);
        assert_eq!(value.iter().collect::<Vec<_>>(), vec![entity(1), entity(2)]);
    }

    // set_selection and append, the gaps of the first tests

    #[test]
    fn setting_one_to_a_different_entity_replaces_it() {
        let value = SelectionValue::One(entity(1));
        assert_eq!(
            value.set_selection([entity(2)]),
            Some(SelectionValue::One(entity(2)))
        );
    }

    #[test]
    fn setting_one_to_its_own_entity_is_a_no_op() {
        assert_eq!(
            SelectionValue::One(entity(1)).set_selection([entity(1)]),
            None
        );
    }

    #[test]
    fn setting_one_to_nothing_or_to_two_entities_is_refused() {
        let value = SelectionValue::One(entity(1));
        assert_eq!(value.set_selection([]), None);
        assert_eq!(value.set_selection([entity(2), entity(3)]), None);
    }

    #[test]
    fn setting_one_to_the_same_entity_twice_selects_it_once() {
        let value = SelectionValue::One(entity(1));
        assert_eq!(
            value.set_selection([entity(2), entity(2)]),
            Some(SelectionValue::One(entity(2)))
        );
    }

    #[test]
    fn setting_an_empty_zero_or_one_selects_the_entity() {
        assert_eq!(
            SelectionValue::ZeroOrOne(None).set_selection([entity(1)]),
            Some(SelectionValue::ZeroOrOne(Some(entity(1))))
        );
    }

    #[test]
    fn setting_zero_or_one_to_nothing_clears_it() {
        assert_eq!(
            SelectionValue::ZeroOrOne(Some(entity(1))).set_selection([]),
            Some(SelectionValue::ZeroOrOne(None))
        );
    }

    #[test]
    fn setting_zero_or_one_to_what_it_holds_is_a_no_op() {
        assert_eq!(SelectionValue::ZeroOrOne(None).set_selection([]), None);
        assert_eq!(
            SelectionValue::ZeroOrOne(Some(entity(1))).set_selection([entity(1)]),
            None
        );
    }

    #[test]
    fn setting_zero_or_one_to_two_entities_is_refused() {
        assert_eq!(
            SelectionValue::ZeroOrOne(None).set_selection([entity(1), entity(2)]),
            None
        );
    }

    #[test]
    fn appending_duplicates_to_one_or_more_adds_each_entity_once() {
        let value = SelectionValue::OneOrMore(smallvec![entity(1)]);
        assert_eq!(
            value.append([entity(2), entity(2), entity(1)]),
            Some(SelectionValue::OneOrMore(smallvec![entity(1), entity(2)]))
        );
    }

    #[test]
    fn appending_only_selected_entities_to_one_or_more_is_a_no_op() {
        let value = SelectionValue::OneOrMore(smallvec![entity(1), entity(2)]);
        assert_eq!(value.append([entity(2), entity(1)]), None);
    }

    #[test]
    fn appending_duplicates_to_zero_or_more_adds_each_entity_once() {
        let value = SelectionValue::ZeroOrMore(smallvec![entity(1)]);
        assert_eq!(
            value.append([entity(2), entity(2), entity(1)]),
            Some(SelectionValue::ZeroOrMore(smallvec![entity(1), entity(2)]))
        );
        assert_eq!(value.append([entity(1)]), None);
    }

    #[test]
    fn appending_the_same_entity_twice_to_an_empty_zero_or_one_selects_it() {
        assert_eq!(
            SelectionValue::ZeroOrOne(None).append([entity(1), entity(1)]),
            Some(SelectionValue::ZeroOrOne(Some(entity(1))))
        );
    }

    #[test]
    fn appending_to_one_is_refused() {
        assert_eq!(SelectionValue::One(entity(1)).append([entity(2)]), None);
    }

    // Pending selections

    fn pending_values() -> [SelectionValue; 2] {
        [
            SelectionValue::One(Entity::PLACEHOLDER),
            SelectionValue::OneOrMore(smallvec![]),
        ]
    }

    #[test]
    fn pending_selections_have_no_selected_items() {
        for value in pending_values() {
            assert!(value.is_pending(), "{value:?}");
            assert_eq!(value.iter().count(), 0, "{value:?}");
            assert_eq!(value.len(), 0, "{value:?}");
            assert!(value.is_empty(), "{value:?}");
            assert_eq!(value.single(), None, "{value:?}");
            assert_eq!(value.last(), None, "{value:?}");
            assert!(!value.is_selected(Entity::PLACEHOLDER), "{value:?}");
        }
    }

    #[test]
    fn initialized_selections_are_not_pending() {
        for value in [
            SelectionValue::One(entity(1)),
            SelectionValue::OneOrMore(smallvec![entity(1)]),
            SelectionValue::ZeroOrOne(None),
            SelectionValue::ZeroOrMore(smallvec![]),
        ] {
            assert!(!value.is_pending(), "{value:?}");
        }
    }

    #[test]
    fn a_pending_selection_cannot_be_cleared_back_to_pending_by_the_update_methods() {
        let initialized = [
            SelectionValue::One(entity(1)),
            SelectionValue::OneOrMore(smallvec![entity(1)]),
        ];
        for value in initialized {
            assert_eq!(value.clear(), None);
            assert_eq!(value.pop(), None);
            assert_eq!(value.trim_to_length(0), None);
            assert_eq!(value.set_selection([]), None);
            assert_eq!(value.toggle_selected(entity(1)), None);
        }
    }

    #[test]
    fn a_pending_selection_is_given_an_item_of_the_same_variant() {
        assert_eq!(
            SelectionValue::One(Entity::PLACEHOLDER).toggle_selected(entity(1)),
            Some(SelectionValue::One(entity(1)))
        );
        assert_eq!(
            SelectionValue::OneOrMore(smallvec![]).push(entity(1)),
            Some(SelectionValue::OneOrMore(smallvec![entity(1)]))
        );
    }

    #[test]
    fn a_pending_one_or_more_is_repaired_by_the_first_item_and_keeps_its_cardinality() {
        let mut app = items_app();
        let id = app
            .world_mut()
            .spawn(
                Selection::builder()
                    .one_or_more()
                    .build_with_items(std::iter::empty::<Item<String>>()),
            )
            .id();
        app.update();
        assert!(selection_value(&app, id).is_some_and(|v| v.is_pending() && v.is_empty()));

        let first = app.world_mut().spawn((Item::new("a"), ItemOf(id))).id();
        app.update();
        let repaired = SelectionValue::OneOrMore(smallvec![first]);
        assert_eq!(selection_value(&app, id), Some(repaired.clone()));
        assert!(!repaired.is_pending());
        // Still a `OneOrMore`: it refuses to clear.
        assert_eq!(repaired.clear(), None);
        assert_eq!(repaired.pop(), None);
        assert!(repaired.allow_multiple());
    }

    #[test]
    fn a_pending_one_repaired_by_the_first_item_stays_a_one() {
        let mut app = items_app();
        let id = app
            .world_mut()
            .spawn(
                Selection::builder()
                    .one()
                    .build_with_items(std::iter::empty::<Item<String>>()),
            )
            .id();
        app.update();
        assert!(selection_value(&app, id).is_some_and(|v| v.is_pending()));
        let first = app.world_mut().spawn((Item::new("a"), ItemOf(id))).id();
        app.update();
        let repaired = SelectionValue::One(first);
        assert_eq!(selection_value(&app, id), Some(repaired.clone()));
        assert_eq!(repaired.single(), Some(first));
        assert!(!repaired.allow_multiple());
        assert_eq!(repaired.clear(), None);
    }

    // The builder, the items and `ItemParam`, in an app with the selection model

    fn items_app() -> App {
        let mut app = App::new();
        app.add_plugins(ItemsPlugin);
        app
    }

    fn selection_value(app: &App, entity: Entity) -> Option<SelectionValue> {
        match app.world().get::<Selection>(entity) {
            Some(Selection::Value(value)) => Some(value.clone()),
            _ => None,
        }
    }

    fn item_entities(app: &App, owner: Entity) -> Vec<Entity> {
        app.world()
            .get::<ItemValues>(owner)
            .map_or_default(|items| items.iter().collect())
    }

    #[test]
    fn a_pending_one_is_repaired_by_the_first_item() {
        let mut app = items_app();
        let id = app
            .world_mut()
            .spawn(
                Selection::builder()
                    .one()
                    .build_with_items(std::iter::empty::<Item<String>>()),
            )
            .id();
        app.update();
        let item = app.world_mut().spawn((Item::new("a"), ItemOf(id))).id();
        app.update();
        assert_eq!(selection_value(&app, id), Some(SelectionValue::One(item)));
    }

    #[test]
    fn a_one_builder_selects_the_first_item() {
        let mut app = items_app();
        let id = app
            .world_mut()
            .spawn(
                Selection::builder()
                    .one()
                    .build_with_items(["a", "b"].map(Item::new)),
            )
            .id();
        app.update();
        let items = item_entities(&app, id);
        assert_eq!(items.len(), 2);
        assert_eq!(
            selection_value(&app, id),
            items.first().map(|first| SelectionValue::One(*first))
        );
    }

    #[test]
    fn a_one_with_builder_selects_the_given_item() {
        let mut app = items_app();
        let (source, [_, second]) = source_of(&mut app, [false, false]);
        let id = app
            .world_mut()
            .spawn(
                Selection::builder()
                    .one_with(second)
                    .build_with_items_ref(source),
            )
            .id();
        app.update();
        assert_eq!(selection_value(&app, id), Some(SelectionValue::One(second)));
    }

    #[test]
    fn a_zero_or_one_builder_starts_empty_with_its_items() {
        let mut app = items_app();
        let id = app
            .world_mut()
            .spawn(
                Selection::builder()
                    .zero_or_one()
                    .build_with_items(["a", "b"].map(Item::new)),
            )
            .id();
        app.update();
        assert_eq!(
            selection_value(&app, id),
            Some(SelectionValue::ZeroOrOne(None))
        );
        assert_eq!(item_entities(&app, id).len(), 2);
    }

    #[test]
    fn a_zero_or_more_builder_starts_empty_with_its_items() {
        let mut app = items_app();
        let id = app
            .world_mut()
            .spawn(
                Selection::builder()
                    .zero_or_more()
                    .build_with_items(["a", "b", "c"].map(Item::new)),
            )
            .id();
        app.update();
        assert_eq!(
            selection_value(&app, id),
            Some(SelectionValue::ZeroOrMore(smallvec![]))
        );
        assert_eq!(item_entities(&app, id).len(), 3);
    }

    #[test]
    fn a_one_or_more_builder_selects_the_first_item() {
        let mut app = items_app();
        let id = app
            .world_mut()
            .spawn(
                Selection::builder()
                    .one_or_more()
                    .build_with_items(["a", "b"].map(Item::new)),
            )
            .id();
        app.update();
        let items = item_entities(&app, id);
        assert_eq!(
            selection_value(&app, id),
            items
                .first()
                .map(|first| SelectionValue::OneOrMore(smallvec![*first]))
        );
    }

    #[test]
    fn a_builder_with_items_ref_chooses_from_the_items_of_another_entity() {
        let mut app = items_app();
        let owner = app
            .world_mut()
            .spawn(
                Selection::builder()
                    .zero_or_one()
                    .build_with_items(["a", "b"].map(Item::new)),
            )
            .id();
        let sharing = app
            .world_mut()
            .spawn(Selection::builder().one().build_with_items_ref(owner))
            .id();
        app.update();
        let items = item_entities(&app, owner);
        assert!(app.world().get::<ItemValues>(sharing).is_none());
        assert_eq!(
            app.world().get::<ItemsRef>(sharing).map(|r| r.0),
            Some(owner)
        );
        assert_eq!(
            app.world()
                .get::<ItemSelections>(owner)
                .map(RelationshipTarget::len),
            Some(1)
        );
        assert_eq!(
            selection_value(&app, sharing),
            items.first().map(|first| SelectionValue::One(*first))
        );
    }

    #[test]
    fn a_one_selection_over_no_items_selects_the_first_item_added_later() {
        let mut app = items_app();
        let id = app
            .world_mut()
            .spawn(
                Selection::builder()
                    .one()
                    .build_with_items(Vec::<Item<String>>::new()),
            )
            .id();
        app.update();
        assert_eq!(
            selection_value(&app, id),
            Some(SelectionValue::One(Entity::PLACEHOLDER))
        );
        let added = app.world_mut().spawn((Item::new("a"), ItemOf(id))).id();
        app.update();
        app.update();
        assert_eq!(selection_value(&app, id), Some(SelectionValue::One(added)));
    }

    #[test]
    fn changing_the_items_triggers_items_changed_with_the_new_items() {
        #[derive(Resource, Default)]
        struct Seen(Vec<(Entity, usize)>);

        fn seen(app: &App) -> Vec<(Entity, usize)> {
            app.world()
                .get_resource::<Seen>()
                .map_or_default(|seen| seen.0.clone())
        }

        let mut app = items_app();
        app.init_resource::<Seen>();
        app.add_observer(|changed: On<ItemsChanged>, mut seen: ResMut<Seen>| {
            seen.0.push((changed.entity, changed.items.len()));
        });
        let id = app
            .world_mut()
            .spawn(
                Selection::builder()
                    .zero_or_more()
                    .build_with_items(["a", "b"].map(Item::new)),
            )
            .id();
        app.update();
        assert_eq!(seen(&app), vec![(id, 2)]);

        app.world_mut().spawn((Item::new("c"), ItemOf(id)));
        app.update();
        assert_eq!(seen(&app), vec![(id, 2), (id, 3)]);

        app.update();
        assert_eq!(seen(&app).len(), 2);
    }

    #[test]
    fn every_observer_of_one_change_shares_one_snapshot_of_the_items() {
        #[derive(Resource, Default)]
        struct Snapshots(Vec<Arc<[Entity]>>);

        let mut app = items_app();
        app.init_resource::<Snapshots>();
        for _ in 0..3 {
            app.add_observer(|changed: On<ItemsChanged>, mut seen: ResMut<Snapshots>| {
                seen.0.push(Arc::clone(&changed.items));
            });
        }
        let id = app
            .world_mut()
            .spawn(
                Selection::builder()
                    .zero_or_more()
                    .build_with_items(["a", "b"].map(Item::new)),
            )
            .id();
        app.update();
        if let Some(mut seen) = app.world_mut().get_resource_mut::<Snapshots>() {
            seen.0.clear();
        }

        // Two additions in one frame reach the observers as one change holding both.
        let first = app.world_mut().spawn((Item::new("c"), ItemOf(id))).id();
        let second = app.world_mut().spawn((Item::new("d"), ItemOf(id))).id();
        app.update();
        let snapshots = app
            .world()
            .get_resource::<Snapshots>()
            .map_or_default(|seen| seen.0.clone());
        assert_eq!(snapshots.len(), 3);
        for snapshot in &snapshots {
            assert!(snapshots.iter().all(|other| Arc::ptr_eq(snapshot, other)));
            assert_eq!(snapshot.len(), 4);
            assert_eq!(snapshot.last_chunk::<2>(), Some(&[first, second]));
        }
    }

    #[test]
    fn a_snapshot_is_not_changed_by_a_later_mutation_of_the_items() {
        #[derive(Resource, Default)]
        struct Kept(Vec<Arc<[Entity]>>);

        let mut app = items_app();
        app.init_resource::<Kept>();
        app.add_observer(|changed: On<ItemsChanged>, mut kept: ResMut<Kept>| {
            kept.0.push(Arc::clone(&changed.items));
        });
        let id = app
            .world_mut()
            .spawn(
                Selection::builder()
                    .zero_or_more()
                    .build_with_items(["a", "b"].map(Item::new)),
            )
            .id();
        app.update();
        let added = app.world_mut().spawn((Item::new("c"), ItemOf(id))).id();
        app.update();
        app.world_mut().despawn(added);
        app.update();
        let kept = app
            .world()
            .get_resource::<Kept>()
            .map_or_default(|kept| kept.0.clone());
        assert_eq!(
            kept.iter().map(|items| items.len()).collect::<Vec<_>>(),
            vec![2, 3, 2]
        );
    }

    #[test]
    fn an_item_param_finds_the_first_item_matching_the_predicate() {
        let mut app = items_app();
        let id = app
            .world_mut()
            .spawn(
                Selection::builder()
                    .zero_or_more()
                    .build_with_items(["a", "b", "c"].map(Item::new)),
            )
            .id();
        app.update();
        let items = item_entities(&app, id);
        let found = app
            .world_mut()
            .run_system_once(|param: ItemParam<String>| {
                (
                    param.find_item_ref(|item, ()| item.data == "b"),
                    param.find_item_ref(|item, ()| item.data == "z"),
                    param
                        .find_item(|item, ()| item.data == "c")
                        .map(|(_, item, ())| item.data.clone()),
                )
            })
            .ok();
        assert_eq!(
            found,
            Some((items.get(1).copied(), None, Some("c".to_owned())))
        );
    }

    // Headers and items that leave their source

    /// An entity with one item per flag, a header where the flag is set, and no selection.
    fn source_of<const N: usize>(app: &mut App, headers: [bool; N]) -> (Entity, [Entity; N]) {
        let source = app.world_mut().spawn_empty().id();
        let items = headers.map(|header| {
            app.world_mut()
                .spawn((Item::new("item"), ItemHeader(header), ItemOf(source)))
                .id()
        });
        (source, items)
    }

    fn sharing(app: &mut App, source: Entity, value: SelectionValue) -> Entity {
        app.world_mut()
            .spawn((value.into_component(), ItemsRef(source)))
            .id()
    }

    #[test]
    fn a_header_in_front_is_skipped_by_own_and_shared_mandatory_selections() {
        let mut app = items_app();
        let (source, [_, first]) = source_of(&mut app, [true, false]);
        // Over existing items, so selected at once.
        let one = sharing(&mut app, source, SelectionValue::One(Entity::PLACEHOLDER));
        let more = sharing(&mut app, source, SelectionValue::OneOrMore(smallvec![]));
        // Over its own items, which arrive after the selection.
        let own = app
            .world_mut()
            .spawn(Selection::builder().one().build_with_items([
                (Item::new("header"), ItemHeader(true)),
                (Item::new("a"), ItemHeader(false)),
            ]))
            .id();
        app.update();
        assert_eq!(selection_value(&app, one), Some(SelectionValue::One(first)));
        assert_eq!(
            selection_value(&app, more),
            Some(SelectionValue::OneOrMore(smallvec![first]))
        );
        assert_eq!(
            selection_value(&app, own),
            item_entities(&app, own)
                .get(1)
                .map(|item| SelectionValue::One(*item))
        );
    }

    #[test]
    fn a_mandatory_selection_over_headers_only_stays_pending_until_an_option_arrives() {
        let mut app = items_app();
        let (source, _) = source_of(&mut app, [true, true]);
        let one = sharing(&mut app, source, SelectionValue::One(Entity::PLACEHOLDER));
        let more = sharing(&mut app, source, SelectionValue::OneOrMore(smallvec![]));
        app.update();
        assert!(selection_value(&app, one).is_some_and(|v| v.is_pending()));
        assert!(selection_value(&app, more).is_some_and(|v| v.is_pending()));

        let option = app.world_mut().spawn((Item::new("a"), ItemOf(source))).id();
        app.update();
        assert_eq!(
            selection_value(&app, one),
            Some(SelectionValue::One(option))
        );
        assert_eq!(
            selection_value(&app, more),
            Some(SelectionValue::OneOrMore(smallvec![option]))
        );
    }

    #[test]
    fn a_despawned_item_is_dropped_from_every_kind_of_selection_over_its_source() {
        let mut app = items_app();
        let (source, [_, a, b, c]) = source_of(&mut app, [true, false, false, false]);
        app.world_mut()
            .entity_mut(source)
            .insert(SelectionValue::One(b).into_component());
        let one = sharing(&mut app, source, SelectionValue::One(b));
        let kept_one = sharing(&mut app, source, SelectionValue::One(c));
        let zero_or_one = sharing(&mut app, source, SelectionValue::ZeroOrOne(Some(b)));
        let only = sharing(&mut app, source, SelectionValue::OneOrMore(smallvec![b]));
        let several = sharing(&mut app, source, SelectionValue::OneOrMore(smallvec![c, b]));
        let any = sharing(
            &mut app,
            source,
            SelectionValue::ZeroOrMore(smallvec![b, c]),
        );
        app.update();

        app.world_mut().despawn(b);
        app.update();

        assert_eq!(selection_value(&app, source), Some(SelectionValue::One(a)));
        assert_eq!(selection_value(&app, one), Some(SelectionValue::One(a)));
        assert_eq!(
            selection_value(&app, kept_one),
            Some(SelectionValue::One(c))
        );
        assert_eq!(
            selection_value(&app, zero_or_one),
            Some(SelectionValue::ZeroOrOne(None))
        );
        assert_eq!(
            selection_value(&app, only),
            Some(SelectionValue::OneOrMore(smallvec![a]))
        );
        assert_eq!(
            selection_value(&app, several),
            Some(SelectionValue::OneOrMore(smallvec![c]))
        );
        assert_eq!(
            selection_value(&app, any),
            Some(SelectionValue::ZeroOrMore(smallvec![c]))
        );
    }

    #[test]
    fn an_item_moved_to_another_source_is_dropped_from_the_selections_over_the_old_one() {
        let mut app = items_app();
        let (source, [a, b]) = source_of(&mut app, [false, false]);
        let (other, [c]) = source_of(&mut app, [false]);
        let one = sharing(&mut app, source, SelectionValue::One(a));
        let elsewhere = sharing(&mut app, other, SelectionValue::One(c));
        app.update();

        app.world_mut().entity_mut(a).insert(ItemOf(other));
        app.update();

        assert_eq!(selection_value(&app, one), Some(SelectionValue::One(b)));
        assert_eq!(
            selection_value(&app, elsewhere),
            Some(SelectionValue::One(c))
        );
    }

    #[test]
    fn a_source_that_loses_its_last_item_empties_its_selections_until_one_returns() {
        let mut app = items_app();
        let (source, [a]) = source_of(&mut app, [false]);
        app.world_mut()
            .entity_mut(source)
            .insert(SelectionValue::OneOrMore(smallvec![a]).into_component());
        let zero_or_more = sharing(&mut app, source, SelectionValue::ZeroOrMore(smallvec![a]));
        app.update();

        app.world_mut().despawn(a);
        app.update();
        assert!(selection_value(&app, source).is_some_and(|v| v.is_pending()));
        assert_eq!(
            selection_value(&app, zero_or_more),
            Some(SelectionValue::ZeroOrMore(smallvec![]))
        );

        let b = app.world_mut().spawn((Item::new("b"), ItemOf(source))).id();
        app.update();
        assert_eq!(
            selection_value(&app, source),
            Some(SelectionValue::OneOrMore(smallvec![b]))
        );
    }

    #[test]
    fn an_item_that_becomes_a_header_stays_selected_but_is_not_fallen_back_to() {
        let mut app = items_app();
        let (source, [a, b]) = source_of(&mut app, [false, false]);
        let holds_a = sharing(&mut app, source, SelectionValue::One(a));
        let holds_b = sharing(&mut app, source, SelectionValue::One(b));
        app.update();

        app.world_mut().entity_mut(a).insert(ItemHeader(true));
        let c = app.world_mut().spawn((Item::new("c"), ItemOf(source))).id();
        app.update();
        assert_eq!(selection_value(&app, holds_a), Some(SelectionValue::One(a)));

        app.world_mut().despawn(b);
        app.update();
        assert_eq!(selection_value(&app, holds_b), Some(SelectionValue::One(c)));
    }

    #[test]
    fn a_replaced_items_ref_falls_back_past_a_header() {
        let mut app = items_app();
        let (first, [a]) = source_of(&mut app, [false]);
        let (second, [_, b]) = source_of(&mut app, [true, false]);
        let one = sharing(&mut app, first, SelectionValue::One(a));
        app.update();

        app.world_mut().entity_mut(one).insert(ItemsRef(second));
        app.update();
        assert_eq!(selection_value(&app, one), Some(SelectionValue::One(b)));
    }

    #[test]
    fn the_components_read_as_changed_rows_keep_a_summary_tick() {
        let mut world = World::new();
        let ids = [
            world.register_component::<Item<String>>(),
            world.register_component::<crate::badge::Badge>(),
            world.register_component::<crate::color_palette::ColorName>(),
            world.register_component::<crate::list::ItemNote>(),
            world.register_component::<crate::segmented_control::ItemIcon>(),
        ];
        for id in ids {
            let info = world.components().get_info(id);
            assert!(info.is_some_and(bevy::ecs::component::ComponentInfo::summary_tick));
        }
    }

    #[test]
    fn changed_items_are_the_added_and_the_edited_ones_in_any_table() {
        let mut world = World::new();
        let source = world.spawn_empty().id();
        let changed = world.register_system(|items: ChangedItems<String>| {
            let mut found: Vec<_> = items.iter().collect();
            found.sort();
            found
        });
        let a = world.spawn((Item::new("a"), ItemOf(source))).id();
        let b = world.spawn((Item::new("b"), ItemOf(source))).id();
        let loose = world.spawn((Item::new("c"), Widget)).id();
        let mut added = vec![(a, Some(source)), (b, Some(source)), (loose, None)];
        added.sort();
        assert_eq!(world.run_system(changed).ok(), Some(added));
        assert_eq!(world.run_system(changed).ok(), Some(vec![]));

        if let Some(mut item) = world.get_mut::<Item<String>>(b) {
            item.data = "B".into();
        }
        assert_eq!(
            world.run_system(changed).ok(),
            Some(vec![(b, Some(source))])
        );

        let _ = world.modify_component(loose, |item: &mut Item<String>| item.data = "C".into());
        assert_eq!(world.run_system(changed).ok(), Some(vec![(loose, None)]));

        // An edit that moves before it is read lands in the destination table's summary tick.
        if let Some(mut item) = world.get_mut::<Item<String>>(b) {
            item.data = "b".into();
        }
        world.entity_mut(b).insert(Widget);
        assert_eq!(
            world.run_system(changed).ok(),
            Some(vec![(b, Some(source))])
        );

        // A move to another table is no change.
        world.entity_mut(a).insert(Widget);
        assert_eq!(world.run_system(changed).ok(), Some(vec![]));
    }
}
