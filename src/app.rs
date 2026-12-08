use crate::application::TrackerService;
use crate::infrastructure::JsonFileStore;
use crate::ui::action::Action;
use crate::ui::central_panel::CentralPanel;
use crate::ui::modals::ModalLayer;
use crate::ui::modals::add_category::AddCategoryModal;
use crate::ui::modals::add_item::AddItemModal;
use crate::ui::modals::confirm::ConfirmationModal;
use crate::ui::modals::edit_category::EditCategoryModal;
use crate::ui::modals::edit_item::EditItemModal;
use crate::ui::modals::tag_manager::TagManagerModal;
use crate::ui::side_panel::SidePanel;
use crate::ui::state::UiState;
use eframe::egui;

const DATA_FILENAME: &str = "scores_data.json";

pub struct WeightedScoreTracker {
    service: TrackerService<JsonFileStore>,
    state: UiState,

    side_panel: SidePanel,
    central_panel: CentralPanel,
    modal_layer: ModalLayer,
}

impl WeightedScoreTracker {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        disable_label_selection(&cc.egui_ctx);

        let mut state = UiState::default();

        let service = match TrackerService::new(JsonFileStore::new(DATA_FILENAME)) {
            Ok(service) => service,
            Err(err) => {
                state.error_message = Some(format!(
                    "{err}\n既存ファイルを保護するため、変更と保存をロックしています。"
                ));
                TrackerService::persistence_locked(JsonFileStore::new(DATA_FILENAME))
            }
        };

        Self {
            service,
            state,

            side_panel: SidePanel::new(),
            central_panel: CentralPanel::new(cc.storage),
            modal_layer: ModalLayer::new(),
        }
    }

    // =================================================================
    // モーダルの起動・項目選択・編集操作の振り分け
    // =================================================================

    fn handle_action(&mut self, action: Action) {
        match action {
            Action::ShowAddCategoryModal => {
                self.modal_layer.open(AddCategoryModal::new());
            }
            Action::ShowAddItemModal(cat_name) => {
                let tags = self.service.model().tags().values().cloned().collect();
                self.modal_layer.open(AddItemModal::new(cat_name, tags));
            }
            Action::ShowEditCategoryModal(cat_name) => {
                self.modal_layer.open(EditCategoryModal::new(cat_name));
            }
            Action::ShowEditItemModal {
                category: cat_name,
                item: item_name,
            } => {
                // モーダルに編集用の値を渡し、確定まではモデルに反映しない。
                match self.service.model().get_item(&cat_name, &item_name) {
                    Ok(item) => {
                        let decay_rate = item.decay_rate;
                        let subtitle = item.subtitle.clone();
                        let tag_ids = item.tag_ids.clone();
                        let categories: Vec<_> = self
                            .service
                            .model()
                            .data
                            .ordered_category_names()
                            .into_iter()
                            .map(str::to_owned)
                            .collect();
                        let tags = self.service.model().tags().values().cloned().collect();

                        self.modal_layer.open(EditItemModal::new(
                            cat_name, item_name, decay_rate, subtitle, tag_ids, categories, tags,
                        ));
                    }
                    Err(e) => self.state.error_message = Some(e.to_string()),
                }
            }
            Action::ShowDeleteCategoryConfirm(cat_name) => {
                self.modal_layer
                    .open(ConfirmationModal::new_delete_category(cat_name));
            }
            Action::ShowDeleteItemConfirm {
                category: cat_name,
                item: item_name,
            } => {
                self.modal_layer
                    .open(ConfirmationModal::new_delete_item(cat_name, item_name));
            }
            Action::ShowDeleteScoreConfirm(index) => {
                self.modal_layer
                    .open(ConfirmationModal::new_delete_score(index));
            }
            Action::ShowTagManagerModal => {
                self.open_tag_manager();
            }

            Action::SelectItem { category, item } => {
                let is_actual_change = self.service.model().selection.category.as_deref()
                    != Some(category.as_str())
                    || self.service.model().selection.item.as_deref() != Some(item.as_str());
                self.service.select_item(category, item);

                if is_actual_change {
                    self.central_panel.clear_score_state();
                }
            }
            Action::AddCategory(name) => {
                if let Err(err) = self.service.add_category(name) {
                    self.state.error_message = Some(err.to_string());
                }
            }
            Action::RenameCategory { old_name, new_name } => {
                if let Err(err) = self.service.rename_category(&old_name, new_name) {
                    self.state.error_message = Some(err.to_string());
                }
            }
            Action::AddItem {
                category,
                name,
                subtitle,
                decay_input,
                tag_ids,
            } => {
                if let Err(err) =
                    self.service
                        .add_item(&category, name, subtitle, &decay_input, tag_ids)
                {
                    self.state.error_message = Some(err.to_string());
                }
            }
            Action::AddScore(text) => self.add_score(text),
            Action::UpdateItem {
                old_category,
                old_item,
                new_category,
                new_name,
                subtitle,
                decay_input,
                tag_ids,
            } => {
                let old_loc = (old_category.as_str(), old_item.as_str());
                let new_loc = (new_category.as_str(), new_name.as_str());

                if let Err(err) =
                    self.service
                        .update_item(old_loc, new_loc, subtitle, &decay_input, tag_ids)
                {
                    self.state.error_message = Some(err.to_string());
                }
            }
            Action::ExecuteDeleteCategory(name) => {
                let previous_selection = self.service.model().selection.clone();
                if let Err(err) = self.service.delete_category(&name) {
                    self.state.error_message = Some(err.to_string());
                } else if self.service.model().selection != previous_selection {
                    self.central_panel.clear_score_state();
                }
            }
            Action::ExecuteDeleteItem { category, item } => {
                let previous_selection = self.service.model().selection.clone();
                if let Err(err) = self.service.delete_item(&category, &item) {
                    self.state.error_message = Some(err.to_string());
                } else if self.service.model().selection != previous_selection {
                    self.central_panel.clear_score_state();
                }
            }
            Action::ExecuteDeleteScore(idx) => {
                match self.service.delete_score_from_selection(idx) {
                    Ok(()) => self.central_panel.clear_score_state(),
                    Err(err) => self.state.error_message = Some(err.to_string()),
                }
            }
            Action::CreateTag { name, color } => self.create_tag(name, color),
            Action::UpdateTag { id, name, color } => self.update_tag(id, name, color),
            Action::DeleteTag(id) => self.delete_tag(id),
        };
    }

    // =================================================================
    // スコアの登録と入力欄のクリア
    // =================================================================

    fn add_score(&mut self, text: String) {
        match self.service.add_score_to_selection(&text) {
            Ok(_) => {
                self.central_panel.clear_input();
            }
            Err(err) => self.state.error_message = Some(err.to_string()),
        }
    }

    // =================================================================
    // タグの変更と管理モーダルの再表示
    // =================================================================

    fn create_tag(&mut self, name: String, color: [u8; 3]) {
        match self.service.create_tag(name, color) {
            Ok(_) => self.open_tag_manager(),
            Err(err) => self.state.error_message = Some(err.to_string()),
        }
    }

    fn update_tag(&mut self, id: crate::domain::TagId, name: String, color: [u8; 3]) {
        match self.service.update_tag(id, name, color) {
            Ok(()) => self.open_tag_manager(),
            Err(err) => self.state.error_message = Some(err.to_string()),
        }
    }

    fn delete_tag(&mut self, id: crate::domain::TagId) {
        if let Err(err) = self.service.delete_tag(id) {
            self.state.error_message = Some(err.to_string());
        } else {
            self.state.selected_tag_ids.remove(&id);
            self.open_tag_manager();
        }
    }

    fn open_tag_manager(&mut self) {
        let tags = self.service.model().tags().values().cloned().collect();
        self.modal_layer.open(TagManagerModal::new(tags));
    }
}

// =================================================================
// ライト・ダークテーマのラベル選択設定
// =================================================================

fn disable_label_selection(ctx: &egui::Context) {
    // システムテーマ切替後も表示専用ラベルを選択不可に保つため、両テーマのスタイルへ適用する。
    ctx.all_styles_mut(|style| {
        style.interaction.selectable_labels = false;
        style.interaction.multi_widget_text_select = false;
    });
}

// =================================================================
// フレーム描画とグラフ設定の保存
// =================================================================

impl eframe::App for WeightedScoreTracker {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let is_modal_open = self.modal_layer.is_open() || self.state.error_message.is_some();
        let is_panel_enabled = !is_modal_open;

        let side_act =
            self.side_panel
                .show(ui, self.service.model(), &mut self.state, is_panel_enabled);
        let central_act = self
            .central_panel
            .show(ui, self.service.model(), is_panel_enabled);

        let modal_act = self.modal_layer.show(ui.ctx(), &mut self.state);

        // 同じフレームに操作が重なった場合はモーダルを優先する。
        let action = modal_act.or(side_act).or(central_act);

        if let Some(act) = action {
            self.handle_action(act);
        }
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        self.central_panel.save(storage);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::DataStore;
    use crate::domain::AppData;
    use crate::ui::central_panel::{
        CHART_SETTINGS_STORAGE_KEY, ChartSettings, WeightedAverageMode,
    };
    use eframe::Storage;
    use std::collections::HashMap;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[test]
    fn label_selection_is_disabled_for_both_themes() {
        let ctx = egui::Context::default();

        disable_label_selection(&ctx);

        for theme in [egui::Theme::Dark, egui::Theme::Light] {
            let interaction = &ctx.style_of(theme).interaction;
            assert!(!interaction.selectable_labels);
            assert!(!interaction.multi_widget_text_select);
        }
    }

    // =================================================================
    // グラフ設定の保存と復元
    // =================================================================

    #[derive(Default)]
    struct TestStorage {
        values: HashMap<String, String>,
    }

    impl eframe::Storage for TestStorage {
        fn get_string(&self, key: &str) -> Option<String> {
            self.values.get(key).cloned()
        }

        fn set_string(&mut self, key: &str, value: String) {
            self.values.insert(key.to_owned(), value);
        }

        fn remove_string(&mut self, key: &str) {
            self.values.remove(key);
        }

        fn flush(&mut self) {}
    }

    #[test]
    fn chart_settings_restore_from_eframe_036_snapshot() {
        let expected = ChartSettings {
            average_mode: WeightedAverageMode::History,
            show_std_band: true,
        };
        let mut storage = TestStorage::default();
        // eframe 0.36.2 の set_value が保存した RON。
        storage.set_string(
            CHART_SETTINGS_STORAGE_KEY,
            "(average_mode:History,show_std_band:true)".to_owned(),
        );

        assert_eq!(
            eframe::get_value::<ChartSettings>(&storage, CHART_SETTINGS_STORAGE_KEY),
            Some(expected),
        );
    }

    #[test]
    fn chart_settings_survive_app_save_and_restart() {
        let expected = ChartSettings {
            average_mode: WeightedAverageMode::History,
            show_std_band: true,
        };
        let mut storage = TestStorage::default();
        eframe::set_value(&mut storage, CHART_SETTINGS_STORAGE_KEY, &expected);

        let mut cc = eframe::CreationContext::_new_kittest(egui::Context::default());
        cc.storage = Some(&storage);
        let mut app = WeightedScoreTracker::new(&cc);
        drop(cc);

        eframe::set_value(
            &mut storage,
            CHART_SETTINGS_STORAGE_KEY,
            &ChartSettings::default(),
        );
        <WeightedScoreTracker as eframe::App>::save(&mut app, &mut storage);

        let saved: ChartSettings = eframe::get_value(&storage, CHART_SETTINGS_STORAGE_KEY)
            .expect("chart settings should be saved");
        assert_eq!(saved, expected);

        let mut restart_cc = eframe::CreationContext::_new_kittest(egui::Context::default());
        restart_cc.storage = Some(&storage);
        let mut restarted_app = WeightedScoreTracker::new(&restart_cc);
        drop(restart_cc);

        let mut restored_storage = TestStorage::default();
        <WeightedScoreTracker as eframe::App>::save(&mut restarted_app, &mut restored_storage);

        let restored: ChartSettings =
            eframe::get_value(&restored_storage, CHART_SETTINGS_STORAGE_KEY)
                .expect("chart settings should be restored");
        assert_eq!(restored, expected);
    }

    // =================================================================
    // 選択・削除に伴うスコア入力と履歴選択のリセット
    // =================================================================

    struct TestDataFile(std::path::PathBuf);

    impl Drop for TestDataFile {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.0);
            let _ = std::fs::remove_file(self.0.with_extension("json.tmp"));
        }
    }

    fn app_with_selected_item() -> (WeightedScoreTracker, TestDataFile) {
        static NEXT_FILE: AtomicUsize = AtomicUsize::new(0);
        let sequence = NEXT_FILE.fetch_add(1, Ordering::Relaxed);
        let suffix = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let file = TestDataFile(std::env::temp_dir().join(format!(
            "weighted-score-app-{}-{suffix}-{sequence}.json",
            std::process::id()
        )));

        let mut data = AppData::default();
        for category in ["A", "B"] {
            data.add_category(category.to_owned()).unwrap();
            data.add_item(category, "Item".to_owned(), String::new(), 0.9, vec![])
                .unwrap();
        }
        data.add_item("A", "Other".to_owned(), String::new(), 0.9, vec![])
            .unwrap();
        data.add_score("A", "Item", 10).unwrap();

        let store = JsonFileStore::new(&file.0);
        store.save(&data).unwrap();
        let mut service = TrackerService::new(store).unwrap();
        service.select_item("A".to_owned(), "Item".to_owned());
        let mut central_panel = CentralPanel::new(None);
        central_panel.seed_score_state();

        (
            WeightedScoreTracker {
                service,
                state: UiState::default(),
                side_panel: SidePanel::new(),
                central_panel,
                modal_layer: ModalLayer::new(),
            },
            file,
        )
    }

    #[test]
    fn select_item_resets_score_state_on_actual_change_only() {
        let (mut app, _file) = app_with_selected_item();

        app.handle_action(Action::SelectItem {
            category: "A".to_owned(),
            item: "Item".to_owned(),
        });
        assert_eq!(app.central_panel.score_state(), ("42", Some(0), Some(0)));

        app.handle_action(Action::SelectItem {
            category: "B".to_owned(),
            item: "Item".to_owned(),
        });
        assert_eq!(app.service.model().selection.category.as_deref(), Some("B"));
        assert_eq!(app.central_panel.score_state(), ("", None, None));
    }

    #[test]
    fn deleting_selected_item_or_category_resets_score_state() {
        for action in [
            Action::ExecuteDeleteItem {
                category: "A".to_owned(),
                item: "Item".to_owned(),
            },
            Action::ExecuteDeleteCategory("A".to_owned()),
        ] {
            let (mut app, _file) = app_with_selected_item();

            app.handle_action(action);

            assert!(app.state.error_message.is_none());
            assert!(app.service.model().get_item("A", "Item").is_err());
            assert!(app.service.model().selection.item.is_none());
            assert_eq!(app.central_panel.score_state(), ("", None, None));
        }
    }

    #[test]
    fn deleting_unselected_item_or_category_preserves_score_state() {
        let (mut app, _file) = app_with_selected_item();
        let selection = app.service.model().selection.clone();
        for action in [
            Action::ExecuteDeleteItem {
                category: "A".to_owned(),
                item: "Other".to_owned(),
            },
            Action::ExecuteDeleteCategory("B".to_owned()),
        ] {
            app.handle_action(action);

            assert!(app.state.error_message.is_none());
            assert_eq!(app.service.model().selection, selection);
            assert_eq!(app.central_panel.score_state(), ("42", Some(0), Some(0)));
        }
    }

    #[test]
    fn deleting_score_resets_score_state_on_success_only() {
        let (mut app, _file) = app_with_selected_item();

        app.handle_action(Action::ExecuteDeleteScore(1));
        assert!(app.state.error_message.take().is_some());
        assert_eq!(app.central_panel.score_state(), ("42", Some(0), Some(0)));

        app.handle_action(Action::ExecuteDeleteScore(0));
        assert!(app.state.error_message.is_none());
        assert!(
            app.service
                .model()
                .get_item("A", "Item")
                .unwrap()
                .scores
                .is_empty()
        );
        assert_eq!(app.service.model().selection.item.as_deref(), Some("Item"));
        assert_eq!(app.central_panel.score_state(), ("", None, None));
    }
}
