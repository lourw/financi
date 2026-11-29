//! 3.59: The shared searchable category pickers.
//!
//! Every `Select` that picks a sub-category — the To categorize row
//! pickers, the Rules page Move bar and add-rule row, the Categories
//! page Delete form — uses these items: one [`SelectGroup`] per parent
//! category, its sub-categories as [`SubChoice`] rows, wrapped in a
//! [`SearchableVec`] so the menu opens with a focused search box
//! (gpui-component's own machinery; nothing hand-rolled). `Catalog`
//! builds the grouped list once per category change and every picker
//! shares one `Rc` of it (014 T1): the [`SubChoices`] delegate wraps the
//! `Rc` and keeps only the per-picker filter view.
//!
//! Why the *item* matches the query, not just the group title: a
//! `SearchableVec` of groups keeps a group whose title matches even when
//! no row matches — with an empty row list (`vec.rs`, `matched_rows`),
//! so typing "food" would show a bare "Food" header. `SubChoice::matches`
//! checks the parent name too, so every child of Food matches as well
//! and the sub-categories appear under their header, which is what the
//! task asks for ("typing a category name lists its subcategories").

use super::*;

use gpui_kit::component::IndexPath;
use gpui_kit::component::searchable_list::SearchableListDelegate;

pub(super) use gpui_kit::component::select::SelectGroup;

/// One sub-category row of a category picker. The value is the
/// sub-category's id, so a pick resolves without a positional lookup
/// into any side list; the parent name rides along for the menu row and
/// the search.
#[derive(Clone, Debug)]
pub(super) struct SubChoice {
    pub(super) category: SharedString,
    pub(super) name: SharedString,
    pub(super) id: i64,
}

impl SearchableListItem for SubChoice {
    type Value = i64;

    fn title(&self) -> SharedString {
        format!("{} › {}", self.category, self.name).into()
    }

    fn value(&self) -> &i64 {
        &self.id
    }

    /// Case-insensitive substring match on the sub-category name *or*
    /// the parent's name — "food" matches every child of Food (3.59).
    fn matches(&self, query: &str) -> bool {
        let q = query.to_lowercase();
        self.name.to_lowercase().contains(&q) || self.category.to_lowercase().contains(&q)
    }

    /// The menu row: the muted parent, then the sub-category name, which
    /// ellipsizes when the menu is at its cap (the parent part stays —
    /// same-named sub-categories are told apart by it). The debug
    /// selector carries the full "Category › Name" pair, so two
    /// same-named sub-categories have distinct selectors.
    fn render(&self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let probe = format!("{} › {}", self.category, self.name);
        h_flex()
            .id("sub-choice")
            .debug_selector(move || format!("cat:sub-choice:{probe}"))
            .w_full()
            .min_w_0()
            .overflow_hidden()
            .child(
                div()
                    .flex_shrink_0()
                    .text_color(cx.theme().muted_foreground)
                    .child(format!("{} › ", self.category)),
            )
            .child(
                div()
                    .min_w_0()
                    .overflow_hidden()
                    .text_ellipsis()
                    .child(self.name.clone()),
            )
    }
}

/// 014 T1: the pickers' delegate — the grouped items behind one shared
/// `Rc` (the `Catalog` cache) plus the picker's own filter view. Wraps
/// the `Rc` rather than using `SearchableVec`, which owns its `Vec`:
/// with hundreds of categories that copied the whole grouped list into
/// every picker. Now all pickers share one allocation and only the
/// matched view is per-picker; a tree change lands via `set_items` with
/// a newer `Rc` (`Rc::ptr_eq` on the accessor is the change test).
#[derive(Clone)]
pub(super) struct SubChoices {
    groups: Rc<Vec<SelectGroup<SubChoice>>>,
    /// One entry per visible group: its index into `groups` and, while
    /// searching, the indices of its matching rows (`None` = all rows).
    matched: Vec<MatchedGroup>,
}

/// The per-group slice of the filtered view (mirrors the crate's
/// private `Matched` in `searchable_list::vec`).
#[derive(Clone)]
struct MatchedGroup {
    ix: usize,
    rows: Option<Vec<usize>>,
}

impl SubChoices {
    /// Wrap the shared grouped list — every picker constructor takes
    /// the `Catalog`'s `Rc` (014 T1).
    pub(super) fn new(groups: Rc<Vec<SelectGroup<SubChoice>>>) -> Self {
        Self {
            matched: (0..groups.len())
                .map(|ix| MatchedGroup { ix, rows: None })
                .collect(),
            groups,
        }
    }

    fn matched_group(&self, ix: usize) -> Option<(&MatchedGroup, &SelectGroup<SubChoice>)> {
        let matched = self.matched.get(ix)?;
        Some((matched, self.groups.get(matched.ix)?))
    }
}

impl SearchableListDelegate for SubChoices {
    type Item = SubChoice;

    fn sections_count(&self, _: &App) -> usize {
        self.matched.len()
    }

    fn items_count(&self, section: usize) -> usize {
        self.matched_group(section).map_or(0, |(matched, group)| {
            matched.rows.as_ref().map_or(group.items.len(), Vec::len)
        })
    }

    #[allow(deprecated)]
    fn section(&self, section: usize) -> Option<AnyElement> {
        let (_, group) = self.matched_group(section)?;
        Some(group.title.clone().into_any_element())
    }

    fn item(&self, ix: IndexPath) -> Option<&Self::Item> {
        let (matched, group) = self.matched_group(ix.section)?;
        let row = match &matched.rows {
            Some(rows) => *rows.get(ix.row)?,
            None => ix.row,
        };
        group.items.get(row)
    }

    fn position<V>(&self, value: &V) -> Option<IndexPath>
    where
        Self::Item: SearchableListItem<Value = V>,
        V: PartialEq,
    {
        for section in 0..self.matched.len() {
            for row in 0..self.items_count(section) {
                let ix = IndexPath::default().section(section).row(row);
                if self.item(ix).is_some_and(|item| item.value() == value) {
                    return Some(ix);
                }
            }
        }
        None
    }

    /// The same matching `SearchableVec<SearchableGroup<_>>` did: keep
    /// a group when any row matches (with just those rows) or when the
    /// parent name matches (with all rows) — 3.59.
    fn perform_search(&mut self, query: &str, _: &mut Window, _: &mut App) -> Task<()> {
        let q = query.to_lowercase();
        self.matched = self
            .groups
            .iter()
            .enumerate()
            .filter_map(|(ix, group)| {
                let rows: Vec<usize> = group
                    .items
                    .iter()
                    .enumerate()
                    .filter(|(_, item)| item.matches(query))
                    .map(|(row, _)| row)
                    .collect();
                (!rows.is_empty() || group.title.to_lowercase().contains(&q)).then_some(
                    MatchedGroup {
                        ix,
                        rows: Some(rows),
                    },
                )
            })
            .collect();
        Task::ready(())
    }
}

/// 3.59: the picker items for a category tree — one group per parent
/// that has children (an empty group would be a header with no pickable
/// row), sub-categories in tree order like the flat list kept them.
pub(super) fn sub_choice_groups(tree: &[CategoryNode]) -> Vec<SelectGroup<SubChoice>> {
    tree.iter()
        .filter(|p| !p.children.is_empty())
        .map(|p| {
            SelectGroup::new(p.name.clone()).items(p.children.iter().map(|c| SubChoice {
                category: p.name.clone().into(),
                name: c.name.clone().into(),
                id: c.id,
            }))
        })
        .collect()
}

/// 3.59: floor for the grouped pickers' menus — the placeholder
/// ("Category…") must fit whatever the category names are; same spirit
/// as the 3.53 `SUBCATEGORY_MIN_W`.
pub(super) const SUB_PICKER_MENU_MIN_W: f32 = 130.;

/// 3.59: the grouped pickers' menu width — the longest
/// "Category › Subcategory" label at `text_sm` plus the Select chrome,
/// capped at [`RULE_CATEGORY_MENU_W`] (320 px); longer labels ellipsize
/// in the row. Estimated, never measured (like `subcategory_widths`).
pub(super) fn sub_choices_menu_width(groups: &[SelectGroup<SubChoice>]) -> Pixels {
    let longest = groups
        .iter()
        .flat_map(|g| g.items.iter())
        .map(|c| (c.category.chars().count() + c.name.chars().count() + 3) as f32)
        .fold(0., f32::max);
    menu_width_for(longest)
}

/// 3.59: the same width for a flat list of plain names — the Move
/// form's parent-category picker.
pub(super) fn names_menu_width<'a>(names: impl Iterator<Item = &'a str>) -> Pixels {
    let longest = names.map(|n| n.chars().count() as f32).fold(0., f32::max);
    menu_width_for(longest)
}

fn menu_width_for(longest_chars: f32) -> Pixels {
    let est = longest_chars * TEXT_SM_CHAR_PX + SELECT_CHROME_W;
    px(est.clamp(SUB_PICKER_MENU_MIN_W, RULE_CATEGORY_MENU_W))
}
