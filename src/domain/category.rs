use chrono::{DateTime, Utc};
use serde::{Deserialize, Deserializer, Serialize};
use std::collections::HashMap;

use super::item::validate_decay_rate_range;
use super::{DomainError, ItemData};

#[derive(Serialize, Clone, Debug)]
pub struct CategoryData {
    pub items: HashMap<String, ItemData>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    #[serde(skip)]
    missing_created_at: bool,
    #[serde(skip)]
    missing_updated_at: bool,
}

impl CategoryData {
    pub fn new() -> Self {
        let now = Utc::now();
        Self {
            items: HashMap::new(),
            created_at: now,
            updated_at: now,
            missing_created_at: false,
            missing_updated_at: false,
        }
    }

    // =================================================================
    // カテゴリ日時の補正と更新
    // =================================================================

    pub(crate) fn normalize_timestamps(&mut self) {
        if self.missing_created_at {
            self.created_at = self
                .items
                .values()
                .flat_map(|item| item.scores.iter().map(|score| score.timestamp))
                .min()
                .unwrap_or_else(Utc::now);
            self.missing_created_at = false;
        }
        if self.missing_updated_at {
            self.updated_at = self
                .items
                .values()
                .map(|item| item.updated_at)
                .max()
                .unwrap_or(self.created_at);
            self.missing_updated_at = false;
        }
    }

    pub(crate) fn touch(&mut self) {
        self.updated_at = Utc::now();
    }

    // =================================================================
    // 項目の追加・削除と名前の重複確認
    // =================================================================

    pub fn add_item(
        &mut self,
        name: String,
        subtitle: String,
        decay_rate: f64,
        tag_ids: Vec<super::TagId>,
    ) -> Result<(), DomainError> {
        let name = normalize_item_name(&name)?;
        validate_decay_rate_range(decay_rate)?;
        self.ensure_item_name_available(name)?;

        let now = Utc::now();
        self.items.insert(
            name.to_owned(),
            ItemData {
                scores: Vec::new(),
                decay_rate,
                subtitle,
                tag_ids,
                updated_at: now,
            },
        );
        self.touch();
        Ok(())
    }

    pub fn remove_item(&mut self, item_name: &str) -> Result<ItemData, DomainError> {
        let item = self
            .items
            .remove(item_name)
            .ok_or_else(|| DomainError::NotFound("削除対象の項目が見つかりません。".to_string()))?;
        self.touch();
        Ok(item)
    }

    pub fn item_exists(&self, item: &str) -> bool {
        self.items.contains_key(item)
    }

    pub(super) fn ensure_item_name_available(&self, item_name: &str) -> Result<(), DomainError> {
        if self.items.contains_key(item_name) {
            return Err(DomainError::AlreadyExists(format!(
                "項目「{}」は既に存在します。",
                item_name
            )));
        }
        Ok(())
    }
}

// =================================================================
// 旧データの日時欠落を記録する読み込み
// =================================================================

#[derive(Deserialize)]
struct StoredCategoryData {
    items: HashMap<String, ItemData>,
    #[serde(default)]
    created_at: Option<DateTime<Utc>>,
    #[serde(default)]
    updated_at: Option<DateTime<Utc>>,
}

impl<'de> Deserialize<'de> for CategoryData {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let stored = StoredCategoryData::deserialize(deserializer)?;
        // 日時の欠落を記録し、読み込み後に項目の更新日時やスコア履歴から補う。
        let now = Utc::now();
        Ok(Self {
            items: stored.items,
            created_at: stored.created_at.unwrap_or(now),
            updated_at: stored.updated_at.unwrap_or(now),
            missing_created_at: stored.created_at.is_none(),
            missing_updated_at: stored.updated_at.is_none(),
        })
    }
}

// =================================================================
// 項目名の正規化と空欄の検証
// =================================================================

pub(super) fn normalize_item_name(name: &str) -> Result<&str, DomainError> {
    let name = name.trim();
    if name.is_empty() {
        return Err(DomainError::Validation(
            "項目名を入力してください。".to_string(),
        ));
    }
    Ok(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn add_item_trims_name_and_rejects_duplicate() {
        let mut category = CategoryData::new();
        category
            .add_item("  A  ".to_string(), String::new(), 0.9, Vec::new())
            .unwrap();
        assert!(category.item_exists("A"));

        let err = category
            .add_item("A".to_string(), String::new(), 0.9, Vec::new())
            .unwrap_err();
        assert!(matches!(err, DomainError::AlreadyExists(_)));
    }

    #[test]
    fn add_item_rejects_invalid_decay_rates() {
        let mut category = CategoryData::new();
        for rate in [0.0, 1.01, -0.5, f64::NAN, f64::INFINITY] {
            assert!(
                matches!(
                    category.add_item("Item".to_string(), String::new(), rate, Vec::new()),
                    Err(DomainError::Validation(_))
                ),
                "rate: {rate}"
            );
        }
        assert!(category.items.is_empty());
    }

    #[test]
    fn add_item_rejects_whitespace_only_name() {
        let mut category = CategoryData::new();
        assert!(matches!(
            category.add_item(" \t　".to_string(), String::new(), 0.9, Vec::new()),
            Err(DomainError::Validation(_))
        ));
        assert!(category.items.is_empty());
    }

    #[test]
    fn remove_item_returns_error_when_missing() {
        let mut category = CategoryData::new();
        let err = category.remove_item("Nope").unwrap_err();
        assert!(matches!(err, DomainError::NotFound(_)));
    }
}
