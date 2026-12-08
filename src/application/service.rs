use crate::domain::{ItemKey, ItemKeyRef, TagId, TrackerModel};

use super::input_parser::{parse_f64, parse_i64};
use super::{AppError, DataStore};

pub struct TrackerService<S: DataStore> {
    model: TrackerModel,
    store: S,
    persistence_locked: bool,
}

impl<S: DataStore> TrackerService<S> {
    pub fn new(store: S) -> Result<Self, AppError> {
        let data = store.load()?.unwrap_or_default();
        Ok(Self {
            model: TrackerModel::new(data),
            store,
            persistence_locked: false,
        })
    }

    // 読み込みに失敗した既存ファイルを守るため、データ変更と保存を受け付けない状態で起動する。
    pub fn persistence_locked(store: S) -> Self {
        Self {
            model: TrackerModel::new(Default::default()),
            store,
            persistence_locked: true,
        }
    }

    // =================================================================
    // モデルの参照と項目選択
    // =================================================================

    pub fn model(&self) -> &TrackerModel {
        &self.model
    }

    pub fn select_item(&mut self, target: ItemKey) {
        self.model.select_item(target);
    }

    // =================================================================
    // カテゴリの追加・改名・削除
    // =================================================================

    pub fn add_category(&mut self, name: String) -> Result<(), AppError> {
        self.mutate(|model| Ok(model.add_category(name)?))
    }

    pub fn rename_category(&mut self, old_name: &str, new_name: String) -> Result<(), AppError> {
        self.mutate(|model| Ok(model.rename_category(old_name, new_name)?))
    }

    pub fn delete_category(&mut self, category_name: &str) -> Result<(), AppError> {
        self.mutate(|model| Ok(model.remove_category(category_name)?))
    }

    // =================================================================
    // 項目の追加・編集・削除
    // =================================================================

    pub fn add_item(
        &mut self,
        category: &str,
        item_name: String,
        subtitle: String,
        decay_input: &str,
        tag_ids: Vec<TagId>,
    ) -> Result<(), AppError> {
        self.mutate(|model| {
            let decay_rate = parse_f64(decay_input, "有効な数値を入力してください。")?;
            Ok(model.add_item(category, item_name, subtitle, decay_rate, tag_ids)?)
        })
    }

    pub fn update_item(
        &mut self,
        target: ItemKeyRef<'_>,
        destination: ItemKeyRef<'_>,
        subtitle: String,
        decay_input: &str,
        tag_ids: Vec<TagId>,
    ) -> Result<(), AppError> {
        self.mutate(|model| {
            let decay = parse_f64(decay_input, "有効な数値を入力してください。")?;
            Ok(model.update_item(target, destination, subtitle, decay, tag_ids)?)
        })
    }

    pub fn delete_item(&mut self, target: ItemKeyRef<'_>) -> Result<(), AppError> {
        self.mutate(|model| Ok(model.remove_item(target)?))
    }

    // =================================================================
    // 選択中の項目へのスコア追加・削除
    // =================================================================

    pub fn add_score_to_selection(&mut self, score_input: &str) -> Result<(), AppError> {
        self.mutate(|model| {
            let target = Self::selected_item(model)?;
            let score = parse_i64(score_input, "スコアには整数値を入力してください。")?;
            Ok(model.add_score(target.as_key_ref(), score)?)
        })
    }

    pub fn delete_score_from_selection(&mut self, index: usize) -> Result<(), AppError> {
        self.mutate(|model| {
            let target = Self::selected_item(model)?;
            Ok(model.remove_score(target.as_key_ref(), index)?)
        })
    }

    fn selected_item(model: &TrackerModel) -> Result<ItemKey, AppError> {
        model
            .selection
            .current()
            .map(ItemKeyRef::into_owned)
            .ok_or_else(|| AppError::Domain("項目が選択されていません。".into()))
    }

    // =================================================================
    // タグの作成・編集・削除
    // =================================================================

    pub fn create_tag(&mut self, name: String, color: [u8; 3]) -> Result<TagId, AppError> {
        self.mutate(|model| Ok(model.create_tag(name, color)?))
    }

    pub fn update_tag(&mut self, id: TagId, name: String, color: [u8; 3]) -> Result<(), AppError> {
        self.mutate(|model| Ok(model.update_tag(id, name, color)?))
    }

    pub fn delete_tag(&mut self, id: TagId) -> Result<(), AppError> {
        self.mutate(|model| Ok(model.delete_tag(id)?))
    }

    // =================================================================
    // 保存保護と変更の確定
    // =================================================================

    pub fn is_persistence_locked(&self) -> bool {
        self.persistence_locked
    }

    fn mutate<T>(
        &mut self,
        change: impl FnOnce(&mut TrackerModel) -> Result<T, AppError>,
    ) -> Result<T, AppError> {
        if self.is_persistence_locked() {
            return Err(AppError::PersistenceLocked(
                "既存ファイルを保護するため、変更と保存をロックしています。".into(),
            ));
        }

        // 保存が成功した時点でモデルを差し替え、失敗時はデータと選択状態を維持する。
        let mut candidate = self.model.clone();
        let result = change(&mut candidate)?;
        self.store.save(&candidate.data)?;
        self.model = candidate;
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::AppData;
    use std::cell::RefCell;
    use std::rc::Rc;

    struct MockStore {
        loaded: Option<AppData>,
        save_calls: Rc<RefCell<usize>>,
        fail_on_load: bool,
        fail_on_save: bool,
    }

    impl MockStore {
        fn new(loaded: Option<AppData>) -> Self {
            Self {
                loaded,
                save_calls: Rc::new(RefCell::new(0)),
                fail_on_load: false,
                fail_on_save: false,
            }
        }
    }

    impl DataStore for MockStore {
        fn load(&self) -> Result<Option<AppData>, AppError> {
            if self.fail_on_load {
                return Err(AppError::Persistence("load failed".to_string()));
            }
            Ok(self.loaded.clone())
        }

        fn save(&self, _data: &AppData) -> Result<(), AppError> {
            *self.save_calls.borrow_mut() += 1;
            if self.fail_on_save {
                return Err(AppError::Persistence("save failed".to_string()));
            }
            Ok(())
        }
    }

    fn seeded_data() -> AppData {
        let mut data = AppData::default();
        data.add_category("Cat".to_string()).unwrap();
        data.add_item("Cat", "Item".to_string(), String::new(), 0.9, vec![])
            .unwrap();
        data
    }

    // =================================================================
    // 起動時の保存データ読み込みと旧形式の補正
    // =================================================================

    #[test]
    fn new_loads_existing_data_from_store() {
        let store = MockStore::new(Some(seeded_data()));
        let service = TrackerService::new(store).unwrap();

        assert!(service.model().data.categories.contains_key("Cat"));
        assert!(
            service
                .model()
                .get_item(ItemKeyRef::new("Cat", "Item"))
                .is_ok()
        );
    }

    #[test]
    fn new_normalizes_legacy_data_through_the_model() {
        let mut data = seeded_data();
        let tag = data.create_tag("Pinned".to_string(), [1, 2, 3]).unwrap();
        data.categories
            .get_mut("Cat")
            .unwrap()
            .items
            .get_mut("Item")
            .unwrap()
            .tag_ids = vec![tag, 999, tag];

        let service = TrackerService::new(MockStore::new(Some(data))).unwrap();

        assert_eq!(
            service
                .model()
                .get_item(ItemKeyRef::new("Cat", "Item"))
                .unwrap()
                .tag_ids,
            vec![tag]
        );
    }

    // =================================================================
    // 項目とスコアの入力検証・保存
    // =================================================================

    #[test]
    fn add_item_returns_input_error_when_decay_is_invalid_number() {
        let store = MockStore::new(Some(seeded_data()));
        let mut service = TrackerService::new(store).unwrap();

        let err = service
            .add_item(
                "Cat",
                "New".to_string(),
                String::new(),
                "not-a-number",
                vec![],
            )
            .unwrap_err();
        assert!(matches!(err, AppError::Input(_)));
    }

    #[test]
    fn add_score_to_selection_requires_selection_before_parsing_input() {
        let store = MockStore::new(Some(seeded_data()));
        let mut service = TrackerService::new(store).unwrap();

        let err = service.add_score_to_selection("invalid").unwrap_err();
        assert!(matches!(err, AppError::Domain(_)));
    }

    #[test]
    fn add_score_to_selection_persists_on_success() {
        let store = MockStore::new(Some(seeded_data()));
        let save_calls = Rc::clone(&store.save_calls);
        let mut service = TrackerService::new(store).unwrap();
        service.select_item(ItemKey::new("Cat", "Item"));

        service.add_score_to_selection("10").unwrap();

        assert_eq!(
            service
                .model()
                .get_item(ItemKeyRef::new("Cat", "Item"))
                .unwrap()
                .scores
                .len(),
            1
        );
        assert_eq!(*save_calls.borrow(), 1);
    }

    #[test]
    fn add_score_to_selection_persists_canonical_formatted_integer() {
        let store = MockStore::new(Some(seeded_data()));
        let save_calls = Rc::clone(&store.save_calls);
        let mut service = TrackerService::new(store).unwrap();
        service.select_item(ItemKey::new("Cat", "Item"));

        service.add_score_to_selection("1,234,567").unwrap();

        assert_eq!(
            service
                .model()
                .get_item(ItemKeyRef::new("Cat", "Item"))
                .unwrap()
                .scores[0]
                .score,
            1_234_567
        );
        assert_eq!(*save_calls.borrow(), 1);
    }

    #[test]
    fn add_score_to_selection_does_not_persist_invalid_integer() {
        let store = MockStore::new(Some(seeded_data()));
        let save_calls = Rc::clone(&store.save_calls);
        let mut service = TrackerService::new(store).unwrap();
        service.select_item(ItemKey::new("Cat", "Item"));

        let err = service.add_score_to_selection("1,23").unwrap_err();

        assert!(matches!(err, AppError::Input(_)));
        assert!(
            service
                .model()
                .get_item(ItemKeyRef::new("Cat", "Item"))
                .unwrap()
                .scores
                .is_empty()
        );
        assert_eq!(*save_calls.borrow(), 0);
    }

    // =================================================================
    // 保存ロック・書き込み失敗時のデータ保護
    // =================================================================

    #[test]
    fn persistence_lock_rejects_changes_and_preserves_model_and_selection() {
        let mut store = MockStore::new(None);
        store.fail_on_load = true;
        let save_calls = Rc::clone(&store.save_calls);
        let mut service = TrackerService::persistence_locked(store);
        assert!(service.is_persistence_locked());
        assert!(matches!(
            service.delete_score_from_selection(0),
            Err(AppError::PersistenceLocked(_))
        ));

        service.select_item(ItemKey::new("Cat", "Item"));
        let previous_selection = service.model().selection.clone();

        assert!(matches!(
            service.add_category("Cat".to_string()),
            Err(AppError::PersistenceLocked(_))
        ));
        assert!(matches!(
            service.add_item("Cat", "Item".to_string(), String::new(), "invalid", vec![]),
            Err(AppError::PersistenceLocked(_))
        ));
        assert!(service.model().data.categories.is_empty());
        assert!(service.model().data.tags.is_empty());
        assert_eq!(service.model().selection, previous_selection);
        assert_eq!(*save_calls.borrow(), 0);
    }

    #[test]
    fn persistence_error_is_propagated() {
        let mut store = MockStore::new(None);
        store.fail_on_save = true;
        let mut service = TrackerService::new(store).unwrap();

        let err = service.add_category("Cat".to_string()).unwrap_err();
        assert!(matches!(err, AppError::Persistence(_)));
        assert!(!service.model().data.categories.contains_key("Cat"));
    }

    #[test]
    fn failed_save_after_adding_score_preserves_timestamps_and_model_state() {
        let mut store = MockStore::new(Some(seeded_data()));
        store.fail_on_save = true;
        let save_calls = Rc::clone(&store.save_calls);
        let mut service = TrackerService::new(store).unwrap();
        service.select_item(ItemKey::new("Cat", "Item"));

        let previous_selection = service.model().selection.clone();
        let previous_item_updated_at = service
            .model()
            .get_item(ItemKeyRef::new("Cat", "Item"))
            .unwrap()
            .updated_at;
        let previous_category_updated_at = service.model().data.categories["Cat"].updated_at;

        let err = service.add_score_to_selection("10").unwrap_err();

        assert!(matches!(err, AppError::Persistence(_)));
        assert!(
            service
                .model()
                .get_item(ItemKeyRef::new("Cat", "Item"))
                .unwrap()
                .scores
                .is_empty()
        );
        assert_eq!(service.model().selection, previous_selection);
        assert_eq!(
            service
                .model()
                .get_item(ItemKeyRef::new("Cat", "Item"))
                .unwrap()
                .updated_at,
            previous_item_updated_at
        );
        assert_eq!(
            service.model().data.categories["Cat"].updated_at,
            previous_category_updated_at
        );
        assert_eq!(*save_calls.borrow(), 1);
    }

    #[test]
    fn failed_save_after_deleting_selected_item_preserves_selection_and_data() {
        let mut store = MockStore::new(Some(seeded_data()));
        store.fail_on_save = true;
        let mut service = TrackerService::new(store).unwrap();
        service.select_item(ItemKey::new("Cat", "Item"));

        let previous_selection = service.model().selection.clone();

        let err = service
            .delete_item(ItemKeyRef::new("Cat", "Item"))
            .unwrap_err();

        assert!(matches!(err, AppError::Persistence(_)));

        assert_eq!(service.model().selection, previous_selection);
        assert!(
            service
                .model()
                .get_item(ItemKeyRef::new("Cat", "Item"))
                .is_ok()
        );
    }
}
