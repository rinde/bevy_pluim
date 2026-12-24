//! `VirtualList`: a list that renders only the items in view, for lists of many thousands.

use accesskit::Role;
use bevy::a11y::AccessibilityNode;
use bevy::ecs::lifecycle::HookContext;
use bevy::ecs::system::SystemParam;
use bevy::ecs::world::DeferredWorld;
use bevy::input::ButtonState;
use bevy::input::keyboard::KeyboardInput;
use bevy::input_focus::{FocusLost, FocusedInput, InputFocus, InputFocusVisible};
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui::{FixedNode, InteractionDisabled, Selected, UiSystems};
use bevy::ui_widgets::{ActiveDescendant, Button, ListItem};

use crate::float::UiViewport;
use crate::focus::{
    AccessibilitySync, DrawFocusRing, FOCUS_RING_REACH, TabStop, clear_label, sync_label,
    sync_role, tab_just_pressed,
};
use crate::list::{
    CornerStyle, HeaderLabel, ItemLabel, ItemViewCreator, ItemViewSpawner, SEPARATED_ITEM_PADDING,
    SEPARATED_LIST_PADDING, SEPARATED_RING_WIDTH, SEPARATED_ROW_GAP, item_border, row_background,
    sync_selected,
};
use crate::scroll_area::{ScrollRectIntoView, max_scroll};
use crate::select::{Item, SelectionParam, SelectionValue};
use crate::theme::{Theme, one_or_all};
use crate::{HoverLock, MouseEvent, MouseKind};

/// The logical pixels of a [`Val::Px`], else 0.
const fn px(val: Val) -> f32 {
    match val {
        Val::Px(value) => value,
        _ => 0.0,
    }
}

const OVERSCAN_ROWS: usize = 2;

pub(crate) struct VirtualListPlugin;

impl Plugin for VirtualListPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            PostUpdate,
            (activate_on_focus, grow_pools, show_rows)
                .chain()
                .before(UiSystems::Layout)
                .before(DrawFocusRing),
        )
        .add_systems(
            PostUpdate,
            scroll_to_tabbed_row
                .run_if(tab_just_pressed)
                .after(UiSystems::PostLayout),
        )
        .add_systems(PostUpdate, sync_accessibility.in_set(AccessibilitySync))
        .add_systems(
            Update,
            (|| None::<Entity>)
                .pipe(theme_virtual_lists)
                .run_if(resource_changed::<Theme>),
        )
        .add_observer(navigate)
        .add_observer(pick_on_click)
        .add_observer(deactivate_on_focus_lost)
        .register_type::<VirtualList>()
        .register_type::<VirtualListHeaders>()
        .register_type::<VirtualListRow>()
        .register_type::<ShownItem>();
    }
}

/// Minimum accepted row height, in logical pixels.
pub const MIN_ROW_HEIGHT: f32 = 10.0;

/// A validated row height for a [`VirtualList`], in logical pixels.
#[derive(Debug, Copy, Clone, PartialEq, Reflect)]
#[reflect(opaque)]
pub struct RowHeight(f32);

impl RowHeight {
    /// Validates a row height in logical pixels.
    ///
    /// # Errors
    ///
    /// Returns [`RowHeightError::NotFinite`] for NaN or infinity and
    /// [`RowHeightError::BelowMinimum`] for a height below [`MIN_ROW_HEIGHT`].
    pub const fn new(height: f32) -> Result<Self, RowHeightError> {
        if !height.is_finite() {
            Err(RowHeightError::NotFinite)
        } else if height < MIN_ROW_HEIGHT {
            Err(RowHeightError::BelowMinimum)
        } else {
            Ok(Self(height))
        }
    }

    /// The height in logical pixels.
    #[must_use]
    pub const fn get(self) -> f32 {
        self.0
    }
}

/// Why a [`RowHeight`] or separated [`VirtualList`] could not be constructed.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum RowHeightError {
    /// The height is NaN or infinite.
    NotFinite,
    /// The height is below [`MIN_ROW_HEIGHT`].
    BelowMinimum,
    /// A separated row must be taller than its 22 px of padding and ring.
    SeparatedTooShort,
}

impl std::fmt::Display for RowHeightError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotFinite => formatter.write_str("row height must be finite"),
            Self::BelowMinimum => {
                write!(formatter, "row height must be at least {MIN_ROW_HEIGHT} px")
            }
            Self::SeparatedTooShort => {
                formatter.write_str("a separated row height must exceed 22 px")
            }
        }
    }
}

impl std::error::Error for RowHeightError {}

fn own_node() -> Node {
    Node {
        width: Val::Percent(100.0),
        ..default()
    }
}

/// A list of rows of one height that renders only the items in view.
///
/// Put it in a vertically scrolling [`ScrollArea`](crate::scroll_area::ScrollArea). An
/// [`ItemViewCreator`] added with the list fills each row; otherwise a row shows an
/// `Item<String>`. Selection and keys work as in a [`List`](crate::list::List).
#[derive(Component, Debug, Copy, Clone, Reflect)]
#[reflect(Component)]
#[component(on_insert = Self::on_insert, on_add = Self::on_add)]
#[require(
    Name::new("VirtualList"),
    Node = own_node(),
    AccessibilityNode = AccessibilityNode::from(accesskit::Node::new(Role::ListBox)),
    ActiveDescendant,
    TabStop,
    VirtualListState,
    Pickable {
        should_block_lower: false,
        ..default()
    },
)]
pub struct VirtualList {
    row_height: RowHeight,
    /// Whether the rows stand apart as in a [`CornerStyle::Separated`] list.
    separated: bool,
}

impl VirtualList {
    fn on_add(mut world: DeferredWorld, context: HookContext) {
        fill_unset_node!(world, context.entity, own_node(), width);
    }

    /// A list whose rows are `row_height` logical pixels high.
    #[must_use]
    pub const fn new(row_height: RowHeight) -> Self {
        Self {
            row_height,
            separated: false,
        }
    }

    /// A list with the look of [`CornerStyle::Separated`] and rows `row_height` logical pixels high.
    ///
    /// # Errors
    ///
    /// Returns [`RowHeightError::SeparatedTooShort`] if the row is not taller than its padding
    /// and ring.
    pub const fn separated(row_height: RowHeight) -> Result<Self, RowHeightError> {
        if row_height.0 <= SEPARATED_ROW_CHROME {
            return Err(RowHeightError::SeparatedTooShort);
        }
        Ok(Self {
            row_height,
            separated: true,
        })
    }

    /// The corner style whose row look this list has.
    const fn style(self) -> CornerStyle {
        if self.separated {
            CornerStyle::Separated
        } else {
            CornerStyle::FollowLayout
        }
    }

    /// The space between the list's edge and its first and last row, in logical pixels.
    const fn padding(self) -> f32 {
        if self.separated {
            px(SEPARATED_LIST_PADDING)
        } else {
            0.0
        }
    }

    /// The distance between the tops of neighboring rows: a row and the gap after it.
    const fn pitch(self) -> f32 {
        if self.separated {
            self.row_height.0 + px(SEPARATED_ROW_GAP)
        } else {
            self.row_height.0
        }
    }

    /// Sets the look of one row's node: where it lies across the list, padding, ring width and
    /// corners.
    fn style_row(self, node: &mut Node, theme: &Theme) {
        let inset = Val::Px(self.padding());
        node.left = inset;
        node.right = inset;
        if self.separated {
            node.padding = SEPARATED_ITEM_PADDING;
            node.border = UiRect::all(SEPARATED_RING_WIDTH);
            node.border_radius = BorderRadius::all(theme.control_radius);
        } else {
            node.padding = theme.item_padding;
            node.border = UiRect::ZERO;
            node.border_radius = BorderRadius::ZERO;
        }
    }

    fn on_insert(mut world: DeferredWorld, context: HookContext) {
        world
            .commands()
            .run_system_cached_with(theme_virtual_lists, Some(context.entity));
    }
}

/// Which rows of a [`VirtualList`] are section headers, and how high they are.
///
/// A header is a heading: the user can neither pick it nor make it the active row. Give its item
/// [`ItemHeader(true)`](crate::list::ItemHeader) too, or a `One` or `OneOrMore` selection may pick
/// it on its own.
///
/// Insert it next to the list; item rows keep the list's own [`RowHeight`]. Looking up a row's
/// top, the list's height or the row at an offset takes a binary search over the headers, never
/// a walk over the rows. Insert a new value when the headers change: the rows' views are made
/// again. The app fills a row for a header index as it likes, `contains` says which those are.
#[derive(Component, Debug, Clone, PartialEq, Reflect)]
#[reflect(Component)]
#[component(immutable)]
pub struct VirtualListHeaders {
    indices: Vec<usize>,
    height: RowHeight,
}

impl VirtualListHeaders {
    /// Headers at `indices` (in any order, repeats dropped), each `height` logical pixels high.
    ///
    /// In a separated list the height is the whole row, as [`VirtualList::separated`] says.
    #[must_use]
    pub fn new(height: RowHeight, indices: impl IntoIterator<Item = usize>) -> Self {
        let mut indices: Vec<usize> = indices.into_iter().collect();
        indices.sort_unstable();
        indices.dedup();
        Self { indices, height }
    }

    /// The header indices, ascending.
    #[must_use]
    pub fn indices(&self) -> &[usize] {
        &self.indices
    }

    /// The height of a header row.
    #[must_use]
    pub const fn height(&self) -> RowHeight {
        self.height
    }

    /// Whether row `index` is a header.
    #[must_use]
    pub fn contains(&self, index: usize) -> bool {
        self.indices.binary_search(&index).is_ok()
    }
}

/// Where the rows of one [`VirtualList`] lie: every lookup is O(log h) in the number of headers.
#[derive(Debug, Copy, Clone)]
struct Rows<'a> {
    list: VirtualList,
    headers: &'a [usize],
    header_height: f32,
}

impl<'a> Rows<'a> {
    fn new(list: VirtualList, headers: Option<&'a VirtualListHeaders>) -> Self {
        Self {
            list,
            headers: headers.map_or(&[], |headers| &headers.indices),
            header_height: headers.map_or(list.row_height.0, |headers| headers.height.0),
        }
    }

    /// The gap after each row.
    const fn gap(&self) -> f32 {
        if self.list.separated {
            px(SEPARATED_ROW_GAP)
        } else {
            0.0
        }
    }

    /// The distance between the tops of a header and the row after it.
    fn header_pitch(&self) -> f32 {
        self.header_height + self.gap()
    }

    /// The smallest distance between the tops of neighboring rows.
    fn min_pitch(&self) -> f32 {
        if self.headers.is_empty() {
            self.list.pitch()
        } else {
            self.list.pitch().min(self.header_pitch())
        }
    }

    /// How many headers lie before row `index`.
    fn headers_before(&self, index: usize) -> usize {
        self.headers.partition_point(|header| *header < index)
    }

    fn is_header(&self, index: usize) -> bool {
        self.headers.binary_search(&index).is_ok()
    }

    /// The first row at or after `index` that is not a header, among `count` rows.
    fn item_from(&self, index: usize, count: usize) -> Option<usize> {
        let found = self.headers.binary_search(&index).map_or(index, |first| {
            // `header - k` never falls, so the run of neighboring headers ends at a partition.
            let (mut low, mut high) = (first + 1, self.headers.len());
            while low < high {
                let mid = low + (high - low) / 2;
                if self.headers.get(mid) == Some(&(index + (mid - first))) {
                    low = mid + 1;
                } else {
                    high = mid;
                }
            }
            index + (low - first)
        });
        (found < count).then_some(found)
    }

    /// The last row at or before `index` that is not a header.
    fn item_to(&self, index: usize) -> Option<usize> {
        let Ok(last) = self.headers.binary_search(&index) else {
            return Some(index);
        };
        let (mut low, mut high) = (0, last);
        while low < high {
            let mid = low + (high - low) / 2;
            if self
                .headers
                .get(mid)
                .is_some_and(|header| header + (last - mid) == index)
            {
                high = mid;
            } else {
                low = mid + 1;
            }
        }
        self.headers.get(low)?.checked_sub(1)
    }

    /// Row `index` of `count` if it is not a header, else the next such row, else the previous one.
    fn nearest_item(&self, index: usize, count: usize) -> Option<usize> {
        let index = index.min(count.checked_sub(1)?);
        self.item_from(index, count).or_else(|| self.item_to(index))
    }

    /// The height of row `index`.
    fn row_height(&self, index: usize) -> f32 {
        if self.is_header(index) {
            self.header_height
        } else {
            self.list.row_height.0
        }
    }

    /// The top of row `index` in the list, in logical pixels.
    fn row_top(&self, index: usize) -> f32 {
        let headers = self.headers_before(index);
        ((index - headers) as f32).mul_add(
            self.list.pitch(),
            (headers as f32).mul_add(self.header_pitch(), self.list.padding()),
        )
    }

    /// The height of the list with `count` rows: all rows, the gaps between them and the
    /// padding around.
    fn content_height(&self, count: usize) -> f32 {
        if count == 0 {
            return 0.0;
        }
        let headers = self.headers_before(count);
        ((count - headers) as f32).mul_add(
            self.list.pitch(),
            (headers as f32).mul_add(
                self.header_pitch(),
                2.0f32.mul_add(self.list.padding(), -self.gap()),
            ),
        )
    }

    /// The top of the `k`-th header, from the list's padding.
    fn header_top(&self, k: usize) -> Option<f32> {
        let header = *self.headers.get(k)?;
        Some(((header - k) as f32).mul_add(self.list.pitch(), k as f32 * self.header_pitch()))
    }

    /// The index of the row at `offset` logical pixels from the list's top; 0 above the first
    /// row, and not bounded by the item count below the last.
    #[expect(clippy::cast_sign_loss, reason = "the value is at least 0")]
    fn index_at(&self, offset: f32) -> usize {
        let offset = offset - self.list.padding();
        if offset <= 0.0 {
            return 0;
        }
        let (mut low, mut high) = (0, self.headers.len());
        while low < high {
            let mid = low + (high - low) / 2;
            if self.header_top(mid).is_some_and(|top| top <= offset) {
                low = mid + 1;
            } else {
                high = mid;
            }
        }
        let last_before_next = self.headers.get(low).map(|next| next.saturating_sub(1));
        let index = low.checked_sub(1).map_or_else(
            || (offset / self.list.pitch()).floor() as usize,
            |previous| {
                let header = self.headers.get(previous).copied().unwrap_or_default();
                let top = self.header_top(previous).unwrap_or_default();
                let below = offset - top - self.header_height;
                if below < 0.0 {
                    header
                } else {
                    header + 1 + (below / self.list.pitch()).floor() as usize
                }
            },
        );
        last_before_next.map_or(index, |last| index.min(last))
    }
}

/// The height of a separated row's vertical padding (top and bottom of `SEPARATED_ITEM_PADDING`)
/// and ring (twice `SEPARATED_RING_WIDTH`): its height must exceed it.
const SEPARATED_ROW_CHROME: f32 = 2.0f32.mul_add(
    px(SEPARATED_RING_WIDTH),
    px(SEPARATED_ITEM_PADDING.top) + px(SEPARATED_ITEM_PADDING.bottom),
);

/// One row of a [`VirtualList`]; `shown` is `None` when it has no item.
#[derive(Component, Debug, Copy, Clone, PartialEq, Eq, Reflect)]
#[reflect(Component)]
#[component(immutable)]
#[require(
    Name::new("VirtualListRow"),
    Hovered,
    ListItem,
    Pickable {
        should_block_lower: false,
        ..default()
    },
)]
pub struct VirtualListRow {
    /// The list this row belongs to.
    pub list: Entity,
    /// The item it shows and where that is in the list's items; `None` when it shows no item.
    pub shown: Option<ShownItem>,
}

/// What a [`VirtualListRow`] shows: an item and its index.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Reflect)]
pub struct ShownItem {
    /// Where the item is in the list's items.
    pub index: usize,
    /// The item.
    pub item: Entity,
}

/// The rows of a [`VirtualList`] and the index of the item the keyboard is on.
#[derive(Component, Debug, Clone, Default)]
pub(crate) struct VirtualListState {
    rows: Vec<Entity>,
    active: Option<usize>,
}

impl VirtualListState {
    /// The index of the item the keyboard is on.
    pub(crate) const fn active(&self) -> Option<usize> {
        self.active
    }
}

/// The text child of a row that shows an `Item<String>`.
#[derive(Component, Debug, Copy, Clone)]
struct RowLabel(Entity);

/// What of a [`VirtualList`] is in view, in logical pixels.
#[derive(Debug, Copy, Clone)]
struct View {
    /// The node that scrolls the list, if any.
    area: Option<Entity>,
    /// Where the list's top is in the scrolled contents of `area`.
    offset: f32,
    /// How far the contents of `area` are scrolled now.
    scroll: f32,
    /// How far they can scroll.
    max_scroll: f32,
    /// The height of the view.
    height: f32,
    /// The window y of the area's top, 0 without one.
    top: f32,
    /// The window x of the list's left and right edges.
    across: Vec2,
}

impl View {
    /// The first and last-but-one index of the rows to show, `rows` of them at most, for
    /// `count` items.
    fn rows_in_view(&self, rows_of: &Rows, count: usize, rows: usize) -> std::ops::Range<usize> {
        let top = rows_of.index_at(self.scroll - self.offset);
        let first = top
            .saturating_sub(OVERSCAN_ROWS)
            .min(count.saturating_sub(rows));
        first..first.saturating_add(rows).min(count)
    }

    /// How many whole item rows, with their gaps, fit in the view, one at least: how far
    /// Page Up and Page Down move.
    #[expect(clippy::cast_sign_loss, reason = "the value is at least 1")]
    fn rows_per_page(&self, rows: &Rows) -> usize {
        (self.height / rows.list.pitch()).floor().max(1.0) as usize
    }

    /// How many rows it takes to fill the view and the margin beyond it, for `count` items.
    #[expect(clippy::cast_sign_loss, reason = "the value is at least 0")]
    fn rows_needed(&self, rows: &Rows, count: usize) -> usize {
        let fitting = (self.height / rows.min_pitch()).ceil().max(0.0) as usize;
        fitting.saturating_add(1 + 2 * OVERSCAN_ROWS).min(count)
    }
}

/// Finds what of a [`VirtualList`] is in view.
#[derive(SystemParam)]
struct Views<'w, 's> {
    parents: Query<'w, 's, &'static ChildOf>,
    lists: Query<'w, 's, (&'static ComputedNode, &'static UiGlobalTransform), With<VirtualList>>,
    areas: Query<
        'w,
        's,
        (
            &'static Node,
            &'static ComputedNode,
            &'static UiGlobalTransform,
            &'static ScrollPosition,
        ),
        (Without<VirtualList>, Without<VirtualListRow>),
    >,
    fixed_nodes: Query<'w, 's, (), With<FixedNode>>,
    viewport: UiViewport<'w, 's>,
}

impl Views<'_, '_> {
    /// The nearest node above `list` that scrolls it, looking no further than a popup's
    /// [`FixedNode`].
    fn area_of(&self, list: Entity) -> Option<Entity> {
        let mut current = list;
        while !self.fixed_nodes.contains(current) {
            current = self.parents.get(current).ok()?.parent();
            let scrolls = self
                .areas
                .get(current)
                .is_ok_and(|(node, ..)| node.overflow.y == OverflowAxis::Scroll);
            if scrolls {
                return Some(current);
            }
        }
        None
    }

    /// What of `list` is in view, from the last layout and the current [`ScrollPosition`].
    fn of(&self, list: Entity) -> Option<View> {
        let (computed, transform) = self.lists.get(list).ok()?;
        let scale = computed.inverse_scale_factor();
        let list_top = computed.size().y.mul_add(-0.5, transform.translation.y) * scale;
        let left = computed.size().x.mul_add(-0.5, transform.translation.x) * scale;
        let across = Vec2::new(left, computed.size().x.mul_add(scale, left));
        let area = self.area_of(list);
        let Some((area, (_, area_computed, area_transform, scroll))) =
            area.and_then(|area| Some((area, self.areas.get(area).ok()?)))
        else {
            let height = self.viewport.size_of(list).map_or(0.0, |size| size.y);
            return Some(View {
                area: None,
                offset: list_top,
                scroll: 0.0,
                max_scroll: 0.0,
                height,
                top: 0.0,
                across,
            });
        };
        let area_scale = area_computed.inverse_scale_factor();
        let area_height = area_computed.size().y * area_scale;
        let area_top = area_transform
            .translation
            .y
            .mul_add(area_scale, -0.5 * area_height);
        let laid_out_scroll = area_computed.scroll_position.y * area_scale;
        Some(View {
            area: Some(area),
            offset: list_top - area_top + laid_out_scroll,
            scroll: scroll.y,
            max_scroll: max_scroll(area_computed).y,
            height: area_height,
            top: area_top,
            across,
        })
    }
}

/// Spawns the rows a [`VirtualList`] lacks to fill its view, never more than it has items.
fn grow_pools(
    mut lists: Query<(
        Entity,
        &VirtualList,
        Option<&VirtualListHeaders>,
        &mut VirtualListState,
        Option<&ItemViewCreator>,
    )>,
    views: Views,
    selections: SelectionParam,
    theme: Res<Theme>,
    mut commands: Commands,
) {
    for (list, virtual_list, headers, mut state, creator) in &mut lists {
        let Some(count) = selections
            .get_item_values(list)
            .map(|(_, items)| items.len())
        else {
            continue;
        };
        let Some(view) = views.of(list) else {
            continue;
        };
        let needed = view.rows_needed(&Rows::new(*virtual_list, headers), count);
        while state.rows.len() < needed {
            let row = commands.spawn((
                VirtualListRow { list, shown: None },
                {
                    let mut node = Node {
                        display: Display::None,
                        position_type: PositionType::Absolute,
                        height: Val::Px(virtual_list.row_height.get()),
                        align_items: AlignItems::Center,
                        overflow: Overflow::clip(),
                        ..default()
                    };
                    virtual_list.style_row(&mut node, &theme);
                    node
                },
                BorderColor::all(Color::NONE),
                ChildOf(list),
            ));
            let row = row.id();
            if creator.is_none() {
                // `ChildOf` in the spawn: the label is themed by what its row and list are.
                let label = commands
                    .spawn((Text::default(), ItemLabel, Pickable::IGNORE, ChildOf(row)))
                    .id();
                commands.entity(row).insert(RowLabel(label));
            }
            state.rows.push(row);
        }
    }
}

/// A pooled row that showed a header, whose heading role must not pass to its next contents.
#[derive(Component)]
struct HeaderHeading;

/// Hands the rows of each [`VirtualList`] to the items in view, touching rows only, never all items.
fn show_rows(
    mut lists: Query<(
        Entity,
        &VirtualList,
        Option<Ref<VirtualListHeaders>>,
        &mut VirtualListState,
        &ActiveDescendant,
        &mut Node,
        Option<&ItemViewCreator>,
    )>,
    mut rows: Query<
        (
            &VirtualListRow,
            &mut Node,
            &mut BackgroundColor,
            &mut BorderColor,
            &Hovered,
            Has<Selected>,
            Option<&RowLabel>,
            &mut AccessibilityNode,
            Has<AccessibleLabel>,
            Has<HeaderHeading>,
        ),
        Without<VirtualList>,
    >,
    mut labels: Query<(&mut Text, Has<HeaderLabel>)>,
    texts: Query<&Item<String>>,
    views: Views,
    selections: SelectionParam,
    theme: Res<Theme>,
    mut headers_removed: RemovedComponents<VirtualListHeaders>,
    disabled: Query<(), With<InteractionDisabled>>,
    mut commands: Commands,
    hover_lock: Res<HoverLock>,
) {
    let headers_removed: Vec<Entity> = headers_removed.read().collect();
    for (list, virtual_list, headers, mut state, active, mut list_node, creator) in &mut lists {
        let headers_changed = headers.as_ref().is_some_and(DetectChanges::is_changed)
            || headers_removed.contains(&list);
        let layout = Rows::new(*virtual_list, headers.as_deref());
        let items = selections
            .get_items(list)
            .map_or(&[][..], |(_, items)| items);
        if let Some(active) = state.active
            && (layout.is_header(active) || layout.item_from(0, items.len()).is_none())
        {
            state.active = layout.nearest_item(active, items.len());
        }
        let Some(view) = views.of(list) else {
            continue;
        };
        let height = Val::Px(layout.content_height(items.len()));
        if list_node.height != height {
            list_node.height = height;
        }
        let selection = selections.get(list);
        let list_disabled = disabled.contains(list);

        let pool = state.rows.len();
        let range = view.rows_in_view(
            &layout,
            items.len(),
            view.rows_needed(&layout, items.len()).min(pool),
        );

        let mut active_row = None;
        for (slot, &row) in state.rows.iter().enumerate() {
            // Item `i` is shown by row `i % pool`, so a scroll hands on only the rows that move.
            let index = Some(range.start + (slot + pool - range.start % pool) % pool)
                .filter(|index| *index < range.end);
            let Ok((
                current,
                mut node,
                mut background,
                mut border,
                hovered,
                was_selected,
                label,
                mut accessibility,
                has_accessible_label,
                was_header,
            )) = rows.get_mut(row)
            else {
                continue;
            };
            let shown =
                index.and_then(|index| items.get(index).map(|&item| ShownItem { index, item }));
            let item = shown.map(|shown| shown.item);
            let wanted = VirtualListRow { list, shown };
            let handed_on = *current != wanted || (headers_changed && item.is_some());
            if handed_on {
                if *current != wanted {
                    commands.entity(row).insert(wanted);
                }
                // Before the creator runs, which may give the row a role of its own.
                if was_header {
                    sync_role(&mut accessibility, Role::ListItem);
                    commands.entity(row).remove::<HeaderHeading>();
                }
                if creator.is_some() {
                    // The app's name is for the old contents; clear it before the creator runs.
                    clear_label(&mut accessibility);
                    if has_accessible_label {
                        commands.entity(row).remove::<AccessibleLabel>();
                    }
                }
                if let (Some(creator), Some(item)) = (creator, item) {
                    commands.entity(row).despawn_related::<Children>();
                    commands.run_system_with(creator.create, ItemViewSpawner { item, view: row });
                }
            }

            let display = if item.is_some() {
                Display::Flex
            } else {
                Display::None
            };
            let top = Val::Px(layout.row_top(index.unwrap_or_default()));
            let row_height = Val::Px(layout.row_height(index.unwrap_or_default()));
            if node.display != display || node.top != top || node.height != row_height {
                node.display = display;
                node.top = top;
                node.height = row_height;
            }

            let is_header = index.is_some_and(|index| layout.is_header(index));
            if creator.is_none()
                && let Some(&RowLabel(label)) = label
                && let Ok((mut label_text, captioned)) = labels.get_mut(label)
            {
                let text = item
                    .and_then(|item| texts.get(item).ok())
                    .map_or("", |text| text.data.as_str());
                if label_text.0 != text {
                    text.clone_into(&mut label_text.0);
                }
                // Inserting `ItemLabel` again themes it.
                if is_header && !captioned {
                    commands.entity(label).insert((ItemLabel, HeaderLabel));
                } else if !is_header && captioned {
                    commands
                        .entity(label)
                        .remove::<HeaderLabel>()
                        .insert(ItemLabel);
                }
            }

            let is_selected = !is_header
                && item.is_some_and(|item| {
                    selection.is_some_and(|selection| selection.is_selected(item))
                });
            sync_selected(&mut commands, row, was_selected, is_selected);
            background.set_if_neq(BackgroundColor(row_background(
                theme.colors(),
                virtual_list.style(),
                is_selected,
                !is_header && hover_lock.hovered(*hovered),
                list_disabled,
            )));
            border.set_if_neq(BorderColor::all(item_border(
                theme.colors(),
                virtual_list.style(),
                is_selected,
            )));
            if index.is_some() && index == state.active {
                active_row = Some(row);
            }
        }
        if active.0 != active_row {
            commands.entity(list).insert(ActiveDescendant(active_row));
        }
    }
}

/// Picks the item of a row clicked with the primary button, like a [`List`](crate::list::List).
///
/// A click inside a [`Button`] in a row is the button's; other buttons keep bubbling.
fn pick_on_click(
    t: On<MouseEvent>,
    parents: Query<&ChildOf>,
    rows: Query<&VirtualListRow>,
    buttons: Query<(), With<Button>>,
    headers: Query<&VirtualListHeaders>,
    mut states: Query<&mut VirtualListState>,
    disabled: Query<(), With<InteractionDisabled>>,
    mut selections: SelectionParam,
) {
    if !matches!(t.event().kind, MouseKind::Click(PointerButton::Primary)) {
        return;
    }
    let mut current = t.event().event_target();
    let row = loop {
        if let Ok(row) = rows.get(current) {
            break *row;
        }
        if buttons.contains(current) {
            return;
        }
        let Ok(child_of) = parents.get(current) else {
            return;
        };
        current = child_of.parent();
    };
    let Some(ShownItem { index, item }) = row.shown else {
        return;
    };
    let is_header = headers
        .get(row.list)
        .is_ok_and(|headers| headers.contains(index));
    if is_header || disabled.contains(row.list) {
        return;
    }
    if let Ok(mut state) = states.get_mut(row.list) {
        state.active = Some(index);
    }
    selections.pick(row.list, Some(item), |selection| {
        selection.toggle_selected(item)
    });
}

/// Moves the active row with the navigation keys and selects its item on Enter or Space.
fn navigate(
    mut input: On<FocusedInput<KeyboardInput>>,
    focus: Res<InputFocus>,
    mut focus_visible: ResMut<InputFocusVisible>,
    mut lists: Query<(
        &VirtualList,
        Option<&VirtualListHeaders>,
        &mut VirtualListState,
    )>,
    views: Views,
    disabled: Query<(), With<InteractionDisabled>>,
    mut selections: SelectionParam,
    mut commands: Commands,
) {
    let list = input.event_target();
    if focus.get() != Some(list) {
        return;
    }
    let Ok((virtual_list, headers, mut state)) = lists.get_mut(list) else {
        return;
    };
    let key = &input.event().input;
    let is_move = matches!(
        key.key_code,
        KeyCode::ArrowUp
            | KeyCode::ArrowDown
            | KeyCode::ArrowLeft
            | KeyCode::ArrowRight
            | KeyCode::PageUp
            | KeyCode::PageDown
            | KeyCode::Home
            | KeyCode::End
    );
    let is_pick = matches!(key.key_code, KeyCode::Enter | KeyCode::Space);
    if !is_move && !is_pick {
        return;
    }
    // Keep these keys from the app's navigation.
    input.propagate(false);
    let key = input.event().input.clone();
    let repeats = !matches!(
        key.key_code,
        KeyCode::Home | KeyCode::End | KeyCode::Enter | KeyCode::Space
    );
    if key.state != ButtonState::Pressed || (key.repeat && !repeats) {
        return;
    }
    let Some((_, items)) = selections.get_item_values(list) else {
        return;
    };
    let count = items.len();
    let Some(last_index) = count.checked_sub(1) else {
        return;
    };
    let layout = Rows::new(*virtual_list, headers);
    let current = state
        .active
        .and_then(|index| layout.nearest_item(index, count))
        .or_else(|| first_selected_item(&layout, items, selections.get(list)?));

    if is_pick {
        if disabled.contains(list) {
            return;
        }
        let Some(item) = current.and_then(|index| items.get(index).copied()) else {
            return;
        };
        selections.pick(list, Some(item), |selection| {
            selection.toggle_selected(item)
        });
        return;
    }

    let view = views.of(list);
    let page = view.map_or(1, |view| view.rows_per_page(&layout));
    let first_item = || layout.item_from(0, count);
    let last_item = || layout.item_to(last_index);
    let next = match key.key_code {
        KeyCode::ArrowUp | KeyCode::ArrowLeft => current
            .and_then(|index| layout.item_to(index.checked_sub(1)?))
            .or_else(last_item),
        KeyCode::ArrowDown | KeyCode::ArrowRight => current
            .and_then(|index| layout.item_from(index + 1, count))
            .or_else(first_item),
        KeyCode::PageUp => {
            let target = current.unwrap_or(0).saturating_sub(page);
            layout
                .item_to(target)
                .or_else(|| layout.item_from(target, count))
        }
        KeyCode::PageDown => {
            let target = current.map_or(0, |index| index.saturating_add(page).min(last_index));
            layout.nearest_item(target, count)
        }
        KeyCode::Home => first_item(),
        _ => last_item(),
    };
    // Only headers: there is no row to move to.
    let Some(next) = next else {
        return;
    };
    state.active = Some(next);
    focus_visible.0 = true;

    if let Some(view) = view {
        scroll_to_row(list, view, &layout, next, count, &views, &mut commands);
    }
}

/// The first selected row that is not a header.
fn first_selected_item(
    layout: &Rows,
    items: &[Entity],
    selection: &SelectionValue,
) -> Option<usize> {
    items
        .iter()
        .enumerate()
        .position(|(index, item)| selection.is_selected(*item) && !layout.is_header(index))
}

/// Scrolls the areas around a list just far enough to show row `index` and its focus ring.
fn scroll_to_row(
    list: Entity,
    view: View,
    layout: &Rows,
    index: usize,
    count: usize,
    views: &Views,
    commands: &mut Commands,
) {
    let row_top = view.offset + layout.row_top(index) - FOCUS_RING_REACH;
    let row_bottom = 2.0f32.mul_add(FOCUS_RING_REACH, row_top + layout.row_height(index));
    let mut scrolled = view.scroll;
    if let Some(area) = view.area {
        let wanted = if row_top < view.scroll {
            Some(row_top)
        } else if row_bottom > view.scroll + view.height {
            Some(row_bottom - view.height)
        } else {
            None
        };
        if let Some(wanted) = wanted {
            let max_scroll = view
                .max_scroll
                .max(view.offset + layout.content_height(count) + FOCUS_RING_REACH - view.height);
            scrolled = wanted.clamp(0.0, max_scroll.max(0.0));
            let mut position = ScrollPosition(Vec2::new(0.0, scrolled));
            if let Ok((_, _, _, current_position)) = views.areas.get(area) {
                position.x = current_position.x;
            }
            commands.entity(area).insert(position);
        }
    }
    let shift = view.top - scrolled;
    commands.trigger(ScrollRectIntoView {
        entity: list,
        rect: Rect::new(
            view.across.x - FOCUS_RING_REACH,
            row_top + shift,
            view.across.y + FOCUS_RING_REACH,
            row_bottom + shift,
        ),
    });
}

/// Scrolls to the active row of a list that Tab gave the focus, also when no row shows it yet.
fn scroll_to_tabbed_row(
    focus: Res<InputFocus>,
    lists: Query<(&VirtualList, Option<&VirtualListHeaders>, &VirtualListState)>,
    views: Views,
    selections: SelectionParam,
    mut commands: Commands,
) {
    let Some(list) = focus.get() else {
        return;
    };
    let Ok((virtual_list, headers, state)) = lists.get(list) else {
        return;
    };
    let (Some(index), Some((_, items)), Some(view)) = (
        state.active,
        selections.get_item_values(list),
        views.of(list),
    ) else {
        return;
    };
    let layout = Rows::new(*virtual_list, headers);
    scroll_to_row(
        list,
        view,
        &layout,
        index,
        items.len(),
        &views,
        &mut commands,
    );
}

/// Makes the first selected item row (else the first item row) the active row when the list gets
/// the focus.
///
/// Reads [`InputFocus`], not `FocusGained`: Bevy sends that after layout, a frame late.
fn activate_on_focus(
    focus: Res<InputFocus>,
    mut lists: Query<(
        &VirtualList,
        Option<&VirtualListHeaders>,
        &mut VirtualListState,
    )>,
    selections: SelectionParam,
) {
    if !focus.is_changed() {
        return;
    }
    let Some(list) = focus.get() else {
        return;
    };
    let Ok((virtual_list, headers, mut state)) = lists.get_mut(list) else {
        return;
    };
    if state.active.is_some() {
        return;
    }
    let Some((_, items)) = selections.get_item_values(list) else {
        return;
    };
    let layout = Rows::new(*virtual_list, headers);
    state.active = selections
        .get(list)
        .and_then(|selection| first_selected_item(&layout, items, selection))
        .or_else(|| layout.item_from(0, items.len()));
}

/// Clears the active row when the list loses the focus.
fn deactivate_on_focus_lost(
    focus_lost: On<FocusLost>,
    focus: Res<InputFocus>,
    mut lists: Query<&mut VirtualListState>,
) {
    let list = focus_lost.event_target();
    if focus.get() == Some(list) {
        return;
    }
    if let Ok(mut state) = lists.get_mut(list) {
        state.active = None;
    }
}

/// Gives each pooled row its role and, unless it is a header, its position among the items that are
/// not headers, and names a row that shows an `Item<String>`.
fn sync_accessibility(
    mut lists: Query<(
        Entity,
        &VirtualList,
        Option<&VirtualListHeaders>,
        &VirtualListState,
        &mut AccessibilityNode,
    )>,
    mut rows: Query<
        (
            &VirtualListRow,
            &mut AccessibilityNode,
            Has<RowLabel>,
            Has<HeaderHeading>,
        ),
        Without<VirtualList>,
    >,
    texts: Query<&Item<String>>,
    selections: SelectionParam,
    mut commands: Commands,
) {
    for (list, virtual_list, headers, state, mut node) in &mut lists {
        let count = selections
            .get_item_values(list)
            .map_or(0, |(_, items)| items.len());
        let layout = Rows::new(*virtual_list, headers);
        let options = count - layout.headers_before(count);
        if node.size_of_set() != Some(options) {
            node.set_size_of_set(options);
        }
        for &entity in &state.rows {
            let Ok((row, mut node, has_default_view, marked)) = rows.get_mut(entity) else {
                continue;
            };
            if has_default_view {
                match row.shown.and_then(|shown| texts.get(shown.item).ok()) {
                    Some(text) => sync_label(&mut node, &text.data),
                    None => clear_label(&mut node),
                }
            }
            let is_header = row
                .shown
                .is_some_and(|shown| headers.is_some_and(|headers| headers.contains(shown.index)));
            if is_header {
                sync_role(&mut node, Role::Heading);
                if !marked {
                    commands.entity(entity).insert(HeaderHeading);
                }
            }
            let position = row
                .shown
                .filter(|_| !is_header)
                .map(|shown| shown.index + 1 - layout.headers_before(shown.index));
            match position {
                Some(position) if node.position_in_set() != Some(position) => {
                    node.set_position_in_set(position);
                }
                None if node.position_in_set().is_some() => node.clear_position_in_set(),
                _ => {}
            }
            let size = position.map(|_| options);
            match size {
                Some(size) if node.size_of_set() != Some(size) => node.set_size_of_set(size),
                None if node.size_of_set().is_some() => node.clear_size_of_set(),
                _ => {}
            }
        }
    }
}

fn theme_virtual_lists(
    list: In<Option<Entity>>,
    theme: Res<Theme>,
    mut lists: Query<(&mut BackgroundColor, &VirtualList, &VirtualListState)>,
    mut rows: Query<&mut Node, With<VirtualListRow>>,
) {
    for (mut background, virtual_list, state) in one_or_all(&mut lists, list.0) {
        background.0 = theme.colors().background_primary;
        for &row in &state.rows {
            if let Ok(mut node) = rows.get_mut(row) {
                let mut wanted = node.clone();
                virtual_list.style_row(&mut wanted, &theme);
                node.set_if_neq(wanted);
            }
        }
    }
}

#[cfg(test)]
#[expect(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::float_cmp,
    reason = "tests may abort loudly and compare exact sums"
)]
mod tests {
    use super::*;

    fn height(value: f32) -> RowHeight {
        RowHeight::new(value).unwrap()
    }

    fn rows(list: VirtualList, headers: Option<&VirtualListHeaders>) -> Rows<'_> {
        Rows::new(list, headers)
    }

    fn headers(indices: &[usize]) -> VirtualListHeaders {
        VirtualListHeaders::new(height(40.0), indices.iter().copied())
    }

    /// Row tops and heights by walking every row.
    fn walk(rows: &Rows, count: usize) -> Vec<(f32, f32)> {
        let mut top = rows.list.padding();
        (0..count)
            .map(|index| {
                let row_height = rows.row_height(index);
                let at = top;
                top += row_height + rows.gap();
                (at, row_height)
            })
            .collect()
    }

    fn assert_matches_a_walk(rows: &Rows, count: usize) {
        let walked = walk(rows, count);
        for (index, (top, row_height)) in walked.iter().enumerate() {
            assert!((rows.row_top(index) - top).abs() < 0.01, "top of {index}");
            assert!((rows.row_height(index) - row_height).abs() < 0.01);
            assert_eq!(rows.index_at(*top), index, "at the top of {index}");
            assert_eq!(rows.index_at(top + row_height - 0.5), index);
            assert_eq!(rows.index_at(top + row_height / 2.0), index);
        }
        let end = walked
            .last()
            .map_or(0.0, |(top, row_height)| top + row_height);
        let expected = if count == 0 {
            0.0
        } else {
            end + rows.list.padding()
        };
        assert!((rows.content_height(count) - expected).abs() < 0.01);
    }

    #[test]
    fn a_list_without_headers_is_the_single_height_list() {
        let list = VirtualList::new(height(28.0));
        let rows = rows(list, None);
        assert_eq!(rows.row_top(0), 0.0);
        assert_eq!(rows.row_top(10), 280.0);
        assert_eq!(rows.content_height(100), 2800.0);
        assert_eq!(rows.content_height(0), 0.0);
        assert_eq!(rows.index_at(-5.0), 0);
        assert_eq!(rows.index_at(279.9), 9);
        assert_eq!(rows.index_at(280.0), 10);
        assert_matches_a_walk(&rows, 50);
    }

    #[test]
    fn headers_at_the_start_the_middle_and_the_end_place_rows_by_their_own_heights() {
        let list = VirtualList::new(height(20.0));
        for indices in [
            &[0][..],
            &[5],
            &[9],
            &[0, 4, 9],
            &[],
            &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9],
        ] {
            let headers = headers(indices);
            let rows = rows(list, Some(&headers));
            assert_matches_a_walk(&rows, 10);
        }
        let headers = headers(&[0, 4]);
        let rows = rows(list, Some(&headers));
        assert_eq!(rows.row_top(0), 0.0);
        assert_eq!(rows.row_top(1), 40.0);
        assert_eq!(rows.row_top(4), 100.0);
        assert_eq!(rows.row_top(5), 140.0);
        assert_eq!(rows.content_height(10), 80.0 + 160.0);
        assert_eq!(rows.index_at(39.0), 0);
        assert_eq!(rows.index_at(40.0), 1);
        assert_eq!(rows.index_at(139.0), 4);
        assert_eq!(rows.index_at(140.0), 5);
    }

    #[test]
    fn every_row_a_header_uses_the_header_height_alone() {
        let list = VirtualList::new(height(20.0));
        let headers = headers(&[0, 1, 2, 3]);
        let rows = rows(list, Some(&headers));
        assert_eq!(rows.content_height(4), 160.0);
        assert_eq!(rows.row_top(3), 120.0);
        assert_eq!(rows.index_at(121.0), 3);
        assert_matches_a_walk(&rows, 4);
    }

    #[test]
    fn headers_unordered_repeated_or_beyond_the_rows_are_cleaned_up_or_ignored() {
        let list = VirtualList::new(height(20.0));
        let headers = headers(&[7, 2, 2, 50]);
        assert_eq!(headers.indices(), [2, 7, 50]);
        assert!(headers.contains(7) && !headers.contains(3));
        let rows = rows(list, Some(&headers));
        assert_eq!(rows.content_height(10), 8.0f32.mul_add(20.0, 80.0));
        assert_matches_a_walk(&rows, 10);
    }

    #[test]
    fn a_separated_list_with_headers_keeps_its_padding_and_gaps() {
        let list = VirtualList::separated(height(44.0)).unwrap();
        let headers = headers(&[0, 3, 4]);
        let rows = rows(list, Some(&headers));
        assert_matches_a_walk(&rows, 8);
        assert_eq!(rows.row_top(0), px(SEPARATED_LIST_PADDING));
    }

    #[test]
    fn the_pool_is_sized_for_the_smaller_pitch() {
        let list = VirtualList::new(height(20.0));
        let short_headers = VirtualListHeaders::new(height(10.0), [0]);
        assert_eq!(rows(list, Some(&short_headers)).min_pitch(), 10.0);
        assert_eq!(rows(list, Some(&headers(&[0]))).min_pitch(), 20.0);
    }

    #[test]
    fn a_hundred_thousand_rows_with_a_thousand_headers_match_a_walk_at_sampled_rows() {
        let list = VirtualList::new(height(36.0));
        let count = 100_000;
        let headers = VirtualListHeaders::new(height(52.0), (0..1_000).map(|k| k * 100));
        let rows = rows(list, Some(&headers));
        let walked = walk(&rows, count);
        for index in (0..count).step_by(7) {
            let (top, row_height) = walked[index];
            assert!((rows.row_top(index) - top).abs() < 2.0, "top of {index}");
            assert_eq!(rows.index_at(0.5f32.mul_add(row_height, top)), index);
        }
        let (top, row_height) = walked[count - 1];
        assert!((rows.content_height(count) - (top + row_height)).abs() < 8.0);
    }

    #[test]
    fn the_item_row_lookups_match_a_walk_over_every_set_of_headers() {
        let list = VirtualList::new(height(20.0));
        let count = 7;
        for set in 0..1_usize << count {
            let indices: Vec<usize> = (0..count).filter(|index| set & (1 << index) != 0).collect();
            let headers = headers(&indices);
            let rows = rows(list, Some(&headers));
            for index in 0..count {
                let after = (index..count).find(|row| !rows.is_header(*row));
                let before = (0..=index).rev().find(|row| !rows.is_header(*row));
                assert_eq!(rows.item_from(index, count), after, "{indices:?} {index}");
                assert_eq!(rows.item_to(index), before, "{indices:?} {index}");
                assert_eq!(rows.nearest_item(index, count), after.or(before));
            }
        }
    }

    #[test]
    fn lookups_do_not_walk_the_rows() {
        // Walking 4e9 rows would not finish; a binary search over the headers does at once.
        let list = VirtualList::new(height(20.0));
        let headers = VirtualListHeaders::new(height(30.0), (0..1_000).map(|k| k * 1_000_000));
        let rows = rows(list, Some(&headers));
        let count = 4_000_000_000;
        assert!(rows.content_height(count) > 8.0e10);
        assert!(rows.row_top(count - 1) > 8.0e10);
        let index = rows.index_at(4.0e10);
        assert!(index > 1_000_000_000 && index < count);
        assert!(rows.row_height(2_000_000) == 30.0 && rows.row_height(2_000_001) == 20.0);
    }
}
