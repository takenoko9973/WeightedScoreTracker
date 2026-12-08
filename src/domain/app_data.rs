use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

use super::{CategoryData, DomainError, ItemData, ItemKeyRef, MAX_DECAY_RATE, MIN_DECAY_RATE};

pub type TagId = u64;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct TagData {
    pub id: TagId,
    pub name: String,
    pub color: [u8; 3],
}

#[derive(Serialize, Deserialize, Clone)]
pub struct AppData {
    pub categories: HashMap<String, CategoryData>,
    #[serde(default)]
    pub tags: HashMap<TagId, TagData>,
    #[serde(default = "default_next_tag_id")]
    next_tag_id: TagId,
}

fn default_next_tag_id() -> TagId {
    1
}

impl Default for AppData {
    fn default() -> Self {
        Self {
            categories: HashMap::new(),
            tags: HashMap::new(),
            next_tag_id: default_next_tag_id(),
        }
    }
}

impl AppData {
    // =================================================================
    // 旧データの日時・減衰率・タグ参照の補正
    // =================================================================

    pub fn normalize(&mut self) {
        let valid_tag_ids: HashSet<_> = self.tags.keys().copied().collect();
        for category in self.categories.values_mut() {
            category.normalize_timestamps();
            for item in category.items.values_mut() {
                if item.decay_rate.is_finite() {
                    item.decay_rate = item.decay_rate.clamp(MIN_DECAY_RATE, MAX_DECAY_RATE);
                }
                item.tag_ids.retain(|id| valid_tag_ids.contains(id));
                deduplicate(&mut item.tag_ids);
            }
        }

        let max_known_id = self.tags.keys().copied().max().unwrap_or_default();
        self.next_tag_id = self.next_tag_id.max(1);
        if let Some(next_known_id) = max_known_id.checked_add(1) {
            self.next_tag_id = self.next_tag_id.max(next_known_id);
        }
    }

    // =================================================================
    // カテゴリの表示順・参照・更新
    // =================================================================

    pub fn ordered_category_names(&self) -> Vec<&str> {
        let mut names: Vec<_> = self.categories.keys().map(String::as_str).collect();
        names.sort_by(|a, b| {
            self.categories[*b]
                .updated_at
                .cmp(&self.categories[*a].updated_at)
                .then_with(|| compare_names(a, b))
        });
        names
    }

    pub fn get_category(&self, cat_name: &str) -> Result<&CategoryData, DomainError> {
        self.categories
            .get(cat_name)
            .ok_or_else(|| Self::category_not_found(cat_name))
    }

    pub fn add_category(&mut self, name: String) -> Result<(), DomainError> {
        let name = name.trim().to_string();
        if name.is_empty() {
            return Err(DomainError::Validation(
                "カテゴリ名を入力してください。".to_string(),
            ));
        }
        self.ensure_category_name_available(&name)?;
        self.categories.insert(name, CategoryData::new());
        Ok(())
    }

    pub fn rename_category(&mut self, old_name: &str, new_name: String) -> Result<(), DomainError> {
        let new_name = new_name.trim().to_string();
        if old_name == new_name {
            return Ok(());
        }
        if new_name.is_empty() {
            return Err(DomainError::Validation(
                "新しいカテゴリ名を入力してください。".to_string(),
            ));
        }
        self.ensure_category_name_available(&new_name)?;

        let mut category = self
            .categories
            .remove(old_name)
            .ok_or_else(|| Self::category_not_found(old_name))?;
        category.touch();
        self.categories.insert(new_name, category);
        Ok(())
    }

    pub fn remove_category(&mut self, name: &str) -> Result<CategoryData, DomainError> {
        self.categories.remove(name).ok_or_else(|| {
            DomainError::NotFound(format!("削除対象のカテゴリ「{}」が見つかりません。", name))
        })
    }

    fn get_category_mut(&mut self, cat_name: &str) -> Result<&mut CategoryData, DomainError> {
        self.categories
            .get_mut(cat_name)
            .ok_or_else(|| Self::category_not_found(cat_name))
    }

    fn category_not_found(cat_name: &str) -> DomainError {
        DomainError::NotFound(format!("カテゴリ「{}」が見つかりません。", cat_name))
    }

    fn ensure_category_name_available(&self, category_name: &str) -> Result<(), DomainError> {
        if self.categories.contains_key(category_name) {
            return Err(DomainError::AlreadyExists(format!(
                "カテゴリ「{}」は既に使用されています。",
                category_name
            )));
        }
        Ok(())
    }

    // =================================================================
    // 項目の参照・追加・編集・移動・削除
    // =================================================================

    pub fn get_item(&self, target: ItemKeyRef<'_>) -> Result<&ItemData, DomainError> {
        self.get_category(target.category)?
            .items
            .get(target.item)
            .ok_or_else(|| Self::item_not_found(target.item))
    }

    pub fn add_item(
        &mut self,
        cat: &str,
        name: String,
        subtitle: String,
        decay_rate: f64,
        tag_ids: Vec<TagId>,
    ) -> Result<(), DomainError> {
        self.validate_tag_ids(&tag_ids)?;
        self.get_category_mut(cat)?
            .add_item(name, subtitle, decay_rate, unique(tag_ids))
    }

    pub fn update_item_metadata(
        &mut self,
        target: ItemKeyRef<'_>,
        subtitle: String,
        tag_ids: Vec<TagId>,
    ) -> Result<(), DomainError> {
        self.validate_tag_ids(&tag_ids)?;
        let tag_ids = unique(tag_ids);
        let category = self.get_category_mut(target.category)?;
        let item_data = category
            .items
            .get_mut(target.item)
            .ok_or_else(|| Self::item_not_found(target.item))?;
        let changed = item_data.subtitle != subtitle || item_data.tag_ids != tag_ids;
        item_data.update_metadata(subtitle, tag_ids);
        if changed {
            category.touch();
        }
        Ok(())
    }

    pub fn update_decay(&mut self, target: ItemKeyRef<'_>, decay: f64) -> Result<(), DomainError> {
        let category = self.get_category_mut(target.category)?;
        let item_data = category
            .items
            .get_mut(target.item)
            .ok_or_else(|| Self::item_not_found(target.item))?;
        let changed = item_data.decay_rate != decay;
        item_data.update_decay_rate(decay)?;
        if changed {
            category.touch();
        }
        Ok(())
    }

    pub(super) fn relocate_item(
        &mut self,
        source: ItemKeyRef<'_>,
        destination: ItemKeyRef<'_>,
    ) -> Result<(), DomainError> {
        if !self.get_category(source.category)?.item_exists(source.item) {
            return Err(Self::item_not_found(source.item));
        }
        self.get_category(destination.category)?
            .ensure_item_name_available(destination.item)?;

        let item_data = self
            .get_category_mut(source.category)?
            .remove_item(source.item)?;
        let category = self.get_category_mut(destination.category)?;
        category
            .items
            .insert(destination.item.to_owned(), item_data);
        if source.category != destination.category {
            category.touch();
        }
        Ok(())
    }

    pub fn remove_item(&mut self, target: ItemKeyRef<'_>) -> Result<(), DomainError> {
        self.get_category_mut(target.category)?
            .remove_item(target.item)
            .map(|_| ())
    }

    fn item_not_found(item_name: &str) -> DomainError {
        DomainError::NotFound(format!("項目「{}」が見つかりません。", item_name))
    }

    fn validate_tag_ids(&self, tag_ids: &[TagId]) -> Result<(), DomainError> {
        if tag_ids.iter().all(|id| self.tags.contains_key(id)) {
            Ok(())
        } else {
            Err(DomainError::Validation(
                "存在しないタグは設定できません。".to_string(),
            ))
        }
    }

    // =================================================================
    // スコアの追加・削除とカテゴリ更新日時
    // =================================================================

    pub fn add_score(&mut self, target: ItemKeyRef<'_>, score: i64) -> Result<(), DomainError> {
        let category = self.get_category_mut(target.category)?;
        category
            .items
            .get_mut(target.item)
            .ok_or_else(|| Self::item_not_found(target.item))?
            .add_score(score)?;
        category.touch();
        Ok(())
    }

    pub fn remove_score(
        &mut self,
        target: ItemKeyRef<'_>,
        index: usize,
    ) -> Result<(), DomainError> {
        let category = self.get_category_mut(target.category)?;
        category
            .items
            .get_mut(target.item)
            .ok_or_else(|| Self::item_not_found(target.item))?
            .remove_score(index)?;
        category.touch();
        Ok(())
    }

    // =================================================================
    // 共通タグの表示順・更新・ID 割り当て
    // =================================================================

    pub fn ordered_tags(&self) -> Vec<TagData> {
        let mut tags: Vec<_> = self.tags.values().cloned().collect();
        tags.sort_by(|a, b| a.name.cmp(&b.name));
        tags
    }

    pub fn create_tag(&mut self, name: String, color: [u8; 3]) -> Result<TagId, DomainError> {
        let name = normalize_tag_name(name)?;
        self.ensure_tag_name_available(&name, None)?;
        let id = self.next_available_tag_id()?;
        self.tags.insert(id, TagData { id, name, color });
        Ok(id)
    }

    pub fn update_tag(
        &mut self,
        id: TagId,
        name: String,
        color: [u8; 3],
    ) -> Result<(), DomainError> {
        let name = normalize_tag_name(name)?;
        self.ensure_tag_name_available(&name, Some(id))?;
        let tag = self
            .tags
            .get_mut(&id)
            .ok_or_else(|| DomainError::NotFound("タグが見つかりません。".to_string()))?;
        tag.name = name;
        tag.color = color;
        Ok(())
    }

    pub fn delete_tag(&mut self, id: TagId) -> Result<(), DomainError> {
        self.tags
            .remove(&id)
            .ok_or_else(|| DomainError::NotFound("タグが見つかりません。".to_string()))?;
        for category in self.categories.values_mut() {
            let mut changed = false;
            for item in category.items.values_mut() {
                let original_len = item.tag_ids.len();
                item.tag_ids.retain(|tag_id| *tag_id != id);
                changed |= item.tag_ids.len() != original_len;
            }
            if changed {
                category.touch();
            }
        }
        Ok(())
    }

    fn ensure_tag_name_available(
        &self,
        tag_name: &str,
        except_id: Option<TagId>,
    ) -> Result<(), DomainError> {
        if self
            .tags
            .values()
            .any(|tag| Some(tag.id) != except_id && tag.name == tag_name)
        {
            return Err(DomainError::AlreadyExists(format!(
                "タグ「{}」は既に存在します。",
                tag_name
            )));
        }
        Ok(())
    }

    fn next_available_tag_id(&mut self) -> Result<TagId, DomainError> {
        let id = (self.next_tag_id..=TagId::MAX)
            .chain(1..self.next_tag_id)
            .find(|id| !self.tags.contains_key(id))
            .ok_or_else(|| {
                DomainError::Validation("利用できるタグ ID がありません。".to_string())
            })?;
        self.next_tag_id = id.checked_add(1).unwrap_or(1);
        Ok(id)
    }
}

// =================================================================
// カテゴリ名による表示順の比較
// =================================================================

fn compare_names(a: &str, b: &str) -> std::cmp::Ordering {
    a.to_lowercase()
        .cmp(&b.to_lowercase())
        .then_with(|| a.cmp(b))
}

// =================================================================
// タグ名の検証と参照の重複除去
// =================================================================

fn normalize_tag_name(name: String) -> Result<String, DomainError> {
    let name = name.trim().to_string();
    if name.is_empty() {
        Err(DomainError::Validation(
            "タグ名を入力してください。".to_string(),
        ))
    } else {
        Ok(name)
    }
}

fn unique(mut values: Vec<TagId>) -> Vec<TagId> {
    deduplicate(&mut values);
    values
}

fn deduplicate<T: Eq + std::hash::Hash + Copy>(values: &mut Vec<T>) {
    let mut seen = HashSet::new();
    values.retain(|value| seen.insert(*value));
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{DateTime, Utc};

    fn timestamp(value: &str) -> DateTime<Utc> {
        value.parse().unwrap()
    }

    #[test]
    fn categories_are_ordered_by_update_time_then_name() {
        let mut data = AppData::default();
        data.add_category("beta".to_string()).unwrap();
        data.add_category("Alpha".to_string()).unwrap();
        let same_time = timestamp("2024-01-01T00:00:00Z");
        data.categories.get_mut("beta").unwrap().updated_at = same_time;
        data.categories.get_mut("Alpha").unwrap().updated_at = same_time;

        assert_eq!(data.ordered_category_names(), vec!["Alpha", "beta"]);
    }

    #[test]
    fn normalize_removes_invalid_tag_references_and_deduplicates() {
        let mut data = AppData::default();
        data.add_category("Cat".to_string()).unwrap();
        let tag = data.create_tag("Pinned".to_string(), [1, 2, 3]).unwrap();
        data.add_item("Cat", "Item".to_string(), String::new(), 0.9, vec![tag])
            .unwrap();
        data.categories
            .get_mut("Cat")
            .unwrap()
            .items
            .get_mut("Item")
            .unwrap()
            .tag_ids = vec![tag, 999, tag];
        data.normalize();

        assert_eq!(
            data.get_item(ItemKeyRef::new("Cat", "Item"))
                .unwrap()
                .tag_ids,
            vec![tag]
        );
    }

    #[test]
    fn tags_support_multiple_assignment_and_deletion_only_unlinks_items() {
        let mut data = AppData::default();
        data.add_category("Cat".to_string()).unwrap();
        let first = data.create_tag("First".to_string(), [255, 0, 0]).unwrap();
        let second = data.create_tag("Second".to_string(), [0, 0, 255]).unwrap();
        data.add_item("Cat", "Item".to_string(), String::new(), 0.9, vec![])
            .unwrap();
        data.update_item_metadata(
            ItemKeyRef::new("Cat", "Item"),
            "note".to_string(),
            vec![first, second],
        )
        .unwrap();
        data.delete_tag(first).unwrap();

        let item = data.get_item(ItemKeyRef::new("Cat", "Item")).unwrap();
        assert_eq!(item.subtitle, "note");
        assert_eq!(item.tag_ids, vec![second]);
    }

    #[test]
    fn tag_names_are_trimmed_and_unique() {
        let mut data = AppData::default();
        data.create_tag("  Work  ".to_string(), [1, 1, 1]).unwrap();
        assert!(matches!(
            data.create_tag("Work".to_string(), [1, 1, 1]),
            Err(DomainError::AlreadyExists(_))
        ));
        assert!(matches!(
            data.create_tag("  ".to_string(), [1, 1, 1]),
            Err(DomainError::Validation(_))
        ));
    }

    #[test]
    fn create_tag_finds_free_ids_when_maximum_id_is_in_use() {
        let mut data = AppData::default();
        let first = data.create_tag("First".to_string(), [1, 2, 3]).unwrap();
        data.next_tag_id = TagId::MAX;
        let last = data.create_tag("Last".to_string(), [4, 5, 6]).unwrap();
        // 旧版では最大 ID を割り当てたあとも次の ID に最大値が保存される。
        data.next_tag_id = TagId::MAX;
        data.normalize();

        let wrapped = data.create_tag("Wrapped".to_string(), [7, 8, 9]).unwrap();

        assert_eq!(last, TagId::MAX);
        assert_eq!(wrapped, first + 1);
        assert_eq!(data.tags[&first].name, "First");
        assert_eq!(data.tags[&last].name, "Last");
        assert_eq!(data.tags[&wrapped].name, "Wrapped");
    }

    #[test]
    fn category_timestamp_updates_only_after_successful_data_changes() {
        let mut data = AppData::default();
        data.add_category("Cat".to_string()).unwrap();
        data.add_item("Cat", "Item".to_string(), String::new(), 0.9, vec![])
            .unwrap();
        data.categories.get_mut("Cat").unwrap().updated_at = timestamp("2020-01-01T00:00:00Z");

        data.update_decay(ItemKeyRef::new("Cat", "Item"), 0.8)
            .unwrap();
        let after_change = data.get_category("Cat").unwrap().updated_at;
        assert!(after_change > timestamp("2020-01-01T00:00:00Z"));

        data.update_decay(ItemKeyRef::new("Cat", "Item"), 0.8)
            .unwrap();
        assert_eq!(data.get_category("Cat").unwrap().updated_at, after_change);
        assert!(
            data.update_decay(ItemKeyRef::new("Cat", "Missing"), 0.5)
                .is_err()
        );
        assert_eq!(data.get_category("Cat").unwrap().updated_at, after_change);
    }
}
