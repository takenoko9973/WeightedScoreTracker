use crate::domain::error::DomainError;

use super::category::normalize_item_name;
use super::{AppData, ItemData, SelectionState, TagData, TagId};

#[derive(Clone)]
pub struct TrackerModel {
    pub data: AppData,
    pub selection: SelectionState,
}

impl TrackerModel {
    pub fn new(mut data: AppData) -> Self {
        data.normalize();
        Self {
            data,
            selection: SelectionState::default(),
        }
    }

    // =================================================================
    // 項目の選択
    // =================================================================

    pub fn select_item(&mut self, cat: String, item: String) {
        self.selection.category = Some(cat);
        self.selection.item = Some(item);
    }

    // =================================================================
    // カテゴリの更新と選択の追従
    // =================================================================

    pub fn add_category(&mut self, name: String) -> Result<(), DomainError> {
        self.data.add_category(name)
    }

    pub fn rename_category(&mut self, old_name: &str, new_name: String) -> Result<(), DomainError> {
        let normalized_name = new_name.trim().to_string();
        self.data
            .rename_category(old_name, normalized_name.clone())?;

        if self.selection.category.as_deref() == Some(old_name) {
            self.selection.category = Some(normalized_name);
        }

        Ok(())
    }

    pub fn remove_category(&mut self, name: &str) -> Result<(), DomainError> {
        self.data.remove_category(name)?;

        if self.selection.category.as_deref() == Some(name) {
            self.selection.clear();
        }

        Ok(())
    }

    // =================================================================
    // 項目の参照・更新と選択の追従
    // =================================================================

    pub fn get_item(&self, cat: &str, item: &str) -> Result<&ItemData, DomainError> {
        self.data.get_item(cat, item)
    }

    pub fn add_item(
        &mut self,
        cat_name: &str,
        item_name: String,
        subtitle: String,
        decay: f64,
        tag_ids: Vec<TagId>,
    ) -> Result<(), DomainError> {
        self.data
            .add_item(cat_name, item_name, subtitle, decay, tag_ids)
    }

    pub fn update_item(
        &mut self,
        old_loc: (&str, &str),
        new_loc: (&str, &str),
        subtitle: String,
        decay: f64,
        tag_ids: Vec<TagId>,
    ) -> Result<(), DomainError> {
        let (old_cat, old_item) = old_loc;
        let (new_cat, new_item) = new_loc;
        let normalized_new_item = normalize_item_name(new_item)?;
        let destination = (new_cat, normalized_new_item);

        let mut temp_data = self.data.clone();

        if old_loc != destination {
            temp_data.relocate_item(old_loc, destination)?;
        }
        temp_data.update_decay(new_cat, normalized_new_item, decay)?;
        temp_data.update_item_metadata(new_cat, normalized_new_item, subtitle, tag_ids)?;

        // 移動や設定変更が途中で失敗しても、元データと選択を維持する。
        self.data = temp_data;

        if self.selection.category.as_deref() == Some(old_cat)
            && self.selection.item.as_deref() == Some(old_item)
        {
            self.select_item(new_cat.to_string(), normalized_new_item.to_string());
        }

        Ok(())
    }

    pub fn remove_item(&mut self, cat_name: &str, item_name: &str) -> Result<(), DomainError> {
        self.data.remove_item(cat_name, item_name)?;

        if self.selection.category.as_deref() == Some(cat_name)
            && self.selection.item.as_deref() == Some(item_name)
        {
            self.selection.clear();
        }

        Ok(())
    }

    // =================================================================
    // スコアの追加・削除
    // =================================================================

    pub fn add_score(
        &mut self,
        cat_name: &str,
        item_name: &str,
        score: i64,
    ) -> Result<(), DomainError> {
        self.data.add_score(cat_name, item_name, score)
    }

    pub fn remove_score(
        &mut self,
        cat_name: &str,
        item_name: &str,
        index: usize,
    ) -> Result<(), DomainError> {
        self.data.remove_score(cat_name, item_name, index)
    }

    // =================================================================
    // 共通タグの参照と更新
    // =================================================================

    pub fn tags(&self) -> &std::collections::HashMap<TagId, TagData> {
        &self.data.tags
    }

    pub fn create_tag(&mut self, name: String, color: [u8; 3]) -> Result<TagId, DomainError> {
        self.data.create_tag(name, color)
    }

    pub fn update_tag(
        &mut self,
        id: TagId,
        name: String,
        color: [u8; 3],
    ) -> Result<(), DomainError> {
        self.data.update_tag(id, name, color)
    }

    pub fn delete_tag(&mut self, id: TagId) -> Result<(), DomainError> {
        self.data.delete_tag(id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seed_model() -> TrackerModel {
        let mut model = TrackerModel::new(AppData::default());
        model.add_category("A".to_string()).unwrap();
        model.add_category("B".to_string()).unwrap();
        model
            .add_item("A", "item1".to_string(), String::new(), 0.9, vec![])
            .unwrap();
        model
    }

    #[test]
    fn rename_category_updates_selection() {
        let mut model = TrackerModel::new(AppData::default());
        model.add_category("Old".to_string()).unwrap();

        model.select_item("Old".to_string(), "Item".to_string());

        model.rename_category("Old", "New".to_string()).unwrap();

        assert!(model.data.categories.contains_key("New"));
        assert!(!model.data.categories.contains_key("Old"));

        assert_eq!(model.selection.category.as_deref(), Some("New"));
    }

    #[test]
    fn remove_category_clears_selection_when_target_selected() {
        let mut model = seed_model();
        model.select_item("A".to_string(), "item1".to_string());

        model.remove_category("A").unwrap();

        assert_eq!(model.selection, SelectionState::default());
    }

    #[test]
    fn remove_item_clears_selection_when_target_selected() {
        let mut model = seed_model();
        model.select_item("A".to_string(), "item1".to_string());

        model.remove_item("A", "item1").unwrap();

        assert_eq!(model.selection, SelectionState::default());
    }

    #[test]
    fn update_item_moves_and_renames_when_old_name_exists_in_destination() {
        let mut model = seed_model();
        model.select_item("A".to_string(), "item1".to_string());

        model
            .add_item(
                "B",
                "item1".to_string(),
                "existing".to_string(),
                0.9,
                vec![],
            )
            .unwrap();
        model.add_score("A", "item1", 42).unwrap();

        model
            .update_item(
                ("A", "item1"),
                ("B", "item2"),
                "subtitle".to_string(),
                0.6,
                vec![],
            )
            .unwrap();

        assert!(model.get_item("A", "item1").is_err());
        let moved = model.get_item("B", "item2").unwrap();
        assert_eq!(moved.decay_rate, 0.6);
        assert_eq!(moved.subtitle, "subtitle");
        assert_eq!(moved.scores[0].score, 42);
        assert_eq!(model.get_item("B", "item1").unwrap().subtitle, "existing");
        assert_eq!(model.selection.category.as_deref(), Some("B"));
        assert_eq!(model.selection.item.as_deref(), Some("item2"));
    }

    #[test]
    fn update_item_trims_renamed_item_and_keeps_selection_in_sync() {
        let mut model = seed_model();
        model
            .add_item("A", "Before".to_string(), String::new(), 0.9, vec![])
            .unwrap();
        model.select_item("A".to_string(), "Before".to_string());
        let item_updated_at = model.get_item("A", "Before").unwrap().updated_at;
        let category_updated_at = chrono::Utc::now() - chrono::Duration::seconds(1);
        model.data.categories.get_mut("A").unwrap().updated_at = category_updated_at;

        model
            .update_item(
                ("A", "Before"),
                ("A", " After "),
                String::new(),
                0.9,
                vec![],
            )
            .unwrap();

        assert!(model.get_item("A", "Before").is_err());
        assert!(model.get_item("A", " After ").is_err());
        assert_eq!(
            model.get_item("A", "After").unwrap().updated_at,
            item_updated_at
        );
        assert!(model.data.categories["A"].updated_at > category_updated_at);
        assert_eq!(model.selection.category.as_deref(), Some("A"));
        assert_eq!(model.selection.item.as_deref(), Some("After"));
    }

    #[test]
    fn update_item_rejects_a_duplicate_final_name() {
        let mut model = seed_model();
        model
            .add_item("B", "Taken".to_string(), String::new(), 0.9, vec![])
            .unwrap();
        model.select_item("A".to_string(), "item1".to_string());
        let previous_selection = model.selection.clone();

        let result = model.update_item(
            ("A", "item1"),
            ("B", " Taken "),
            "updated".to_string(),
            0.5,
            vec![],
        );

        assert!(matches!(result, Err(DomainError::AlreadyExists(_))));
        assert!(model.get_item("A", "item1").is_ok());
        assert!(model.get_item("B", "Taken").unwrap().subtitle.is_empty());
        assert_eq!(model.selection, previous_selection);
    }

    #[test]
    fn update_item_is_atomic_when_destination_is_missing() {
        let mut model = seed_model();

        let err = model
            .update_item(
                ("A", "item1"),
                ("MissingCat", "item2"),
                String::new(),
                0.5,
                vec![],
            )
            .unwrap_err();
        assert!(matches!(err, DomainError::NotFound(_)));

        assert!(model.get_item("A", "item1").is_ok());
        assert!(model.get_item("MissingCat", "item2").is_err());
    }
}
