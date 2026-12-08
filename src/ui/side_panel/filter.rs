use crate::domain::{CategoryData, ItemData, TagData, TagId};
use crate::ui::state::ItemSort;
use std::collections::{HashMap, HashSet};

// =================================================================
// 検索語と選択タグによる絞り込み
// =================================================================

pub(super) fn filtered_item_names<'a>(
    cat_data: &'a CategoryData,
    category_matches: bool,
    lowercase_query: &str,
    selected_tag_ids: &HashSet<TagId>,
    tags: &HashMap<TagId, TagData>,
) -> Vec<&'a str> {
    cat_data
        .items
        .iter()
        .filter_map(|(name, item)| {
            // カテゴリ名が一致すれば項目名などの一致を省略できるが、選択タグは引き続き必須とする。
            let search_matches =
                category_matches || item_matches_query(name, item, tags, lowercase_query);
            (search_matches && matches_selected_tags(item, selected_tag_ids))
                .then_some(name.as_str())
        })
        .collect()
}

pub(super) fn category_matches_query(name: &str, lowercase_query: &str) -> bool {
    !lowercase_query.is_empty() && contains_lowercase_query(name, lowercase_query)
}

fn item_matches_query(
    item_name: &str,
    item: &ItemData,
    tags: &HashMap<TagId, TagData>,
    lowercase_query: &str,
) -> bool {
    if lowercase_query.is_empty() {
        return true;
    }

    let text_matches = contains_lowercase_query(item_name, lowercase_query)
        || contains_lowercase_query(&item.subtitle, lowercase_query);
    text_matches || matches_any_tag_name(&item.tag_ids, tags, lowercase_query)
}

fn matches_any_tag_name(
    tag_ids: &[TagId],
    tags: &HashMap<TagId, TagData>,
    lowercase_query: &str,
) -> bool {
    tag_ids
        .iter()
        .filter_map(|id| tags.get(id))
        .any(|tag| contains_lowercase_query(&tag.name, lowercase_query))
}

fn matches_selected_tags(item: &ItemData, selected_tag_ids: &HashSet<TagId>) -> bool {
    selected_tag_ids.iter().all(|id| item.tag_ids.contains(id))
}

fn contains_lowercase_query(text: &str, lowercase_query: &str) -> bool {
    text.to_lowercase().contains(lowercase_query)
}

// =================================================================
// 絞り込み時のカテゴリの展開
// =================================================================

pub(super) fn should_force_category_open(has_filter: bool, visible_item_count: usize) -> bool {
    has_filter && visible_item_count > 0
}

// =================================================================
// 最近更新順・名前順の並べ替え
// =================================================================

pub(super) fn sort_item_names(names: &mut [&str], cat_data: &CategoryData, sort: ItemSort) {
    match sort {
        ItemSort::Recent => names.sort_by(|a, b| {
            let item_a = &cat_data.items[*a];
            let item_b = &cat_data.items[*b];
            item_b.updated_at.cmp(&item_a.updated_at).then_with(|| {
                a.to_lowercase()
                    .cmp(&b.to_lowercase())
                    .then_with(|| a.cmp(b))
            })
        }),
        ItemSort::Name => names.sort_by_cached_key(|&name| (name.to_lowercase(), name)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Utc;

    fn item(name: &str, subtitle: &str, tag_ids: Vec<TagId>) -> (String, ItemData) {
        (
            name.to_string(),
            ItemData {
                scores: Vec::new(),
                decay_rate: 0.9,
                subtitle: subtitle.to_string(),
                tag_ids,
                updated_at: Utc::now(),
            },
        )
    }

    #[test]
    fn search_matches_title_subtitle_and_tag_name_case_insensitively() {
        let tags = HashMap::from([(
            1,
            TagData {
                id: 1,
                name: "Urgent".to_string(),
                color: [255, 0, 0],
            },
        )]);
        let (_, data) = item("Readme", "Weekly note", vec![1]);
        assert!(item_matches_query("Readme", &data, &tags, "read"));
        assert!(item_matches_query("Readme", &data, &tags, "weekly"));
        assert!(item_matches_query("Readme", &data, &tags, "urgent"));
    }

    #[test]
    fn selected_tags_are_an_and_filter() {
        let item = ItemData {
            scores: Vec::new(),
            decay_rate: 0.9,
            subtitle: String::new(),
            tag_ids: vec![1, 2],
            updated_at: Utc::now(),
        };
        assert!(matches_selected_tags(&item, &HashSet::from([1, 2])));
        assert!(!matches_selected_tags(&item, &HashSet::from([1, 3])));
    }

    #[test]
    fn category_match_returns_all_items_that_pass_tag_filter() {
        let mut category = CategoryData::new();
        category.items = HashMap::from([item("A", "", vec![1]), item("B", "", vec![2])]);
        let tags = HashMap::from([
            (
                1,
                TagData {
                    id: 1,
                    name: "One".to_string(),
                    color: [1, 1, 1],
                },
            ),
            (
                2,
                TagData {
                    id: 2,
                    name: "Two".to_string(),
                    color: [2, 2, 2],
                },
            ),
        ]);
        let names = filtered_item_names(&category, true, "category", &HashSet::from([2]), &tags);
        assert_eq!(names, vec!["B"]);
    }

    #[test]
    fn only_categories_with_filtered_items_are_forced_open() {
        assert!(should_force_category_open(true, 1));
        assert!(!should_force_category_open(false, 1));
        assert!(!should_force_category_open(true, 0));
    }
}
