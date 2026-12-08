use crate::action::Action;
use crate::application::TrackerService;
use crate::constants::DATA_FILENAME;
use crate::infrastructure::JsonFileStore;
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

// アプリケーション状態保存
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
                state.error_message = Some(err.to_string());
                TrackerService::empty(JsonFileStore::new(DATA_FILENAME))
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

    fn handle_action(&mut self, action: Action) {
        match action {
            // モーダル表示系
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
            Action::ShowEditItemModal(cat_name, item_name) => {
                // モデルからデータを取得してモーダルに渡す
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
            Action::ShowDeleteItemConfirm(cat_name, item_name) => {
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

            // データ操作系
            Action::SelectItem(cat, item) => {
                let is_actual_change = self.service.model().selection.category.as_deref()
                    != Some(cat.as_str())
                    || self.service.model().selection.item.as_deref() != Some(item.as_str());
                self.service.select_item(cat, item);

                // カテゴリが変わったら入力欄をリセット
                self.central_panel.clear_input();
                if is_actual_change {
                    self.central_panel.clear_history_selection();
                }
            }
            Action::AddCategory(name) => {
                if let Err(err) = self.service.add_category(name) {
                    self.state.error_message = Some(err.to_string());
                }
            }
            Action::RenameCategory(old_name, new_name) => {
                if let Err(err) = self.service.rename_category(&old_name, new_name) {
                    self.state.error_message = Some(err.to_string());
                }
            }
            Action::AddItem(cat, name, subtitle, decay, tag_ids) => {
                if let Err(err) = self.service.add_item(&cat, name, subtitle, &decay, tag_ids) {
                    self.state.error_message = Some(err.to_string());
                }
            }
            Action::AddScore(text) => self.add_score(text),
            Action::UpdateItem(
                old_cat,
                old_item,
                new_cat,
                new_name,
                subtitle,
                decay_str,
                tag_ids,
            ) => {
                let old_loc = (old_cat.as_str(), old_item.as_str());
                let new_loc = (new_cat.as_str(), new_name.as_str());

                if let Err(err) = self
                    .service
                    .update_item(old_loc, new_loc, subtitle, &decay_str, tag_ids)
                {
                    self.state.error_message = Some(err.to_string());
                }
            }
            Action::ExecuteDeleteCategory(name) => {
                if let Err(err) = self.service.delete_category(&name) {
                    self.state.error_message = Some(err.to_string());
                }
            }
            Action::ExecuteDeleteItem(cat, item) => {
                if let Err(err) = self.service.delete_item(&cat, &item) {
                    self.state.error_message = Some(err.to_string());
                }
            }
            Action::ExecuteDeleteScore(idx) => {
                match self.service.delete_score_from_selection(idx) {
                    Ok(()) => self.central_panel.clear_history_selection(),
                    Err(err) => self.state.error_message = Some(err.to_string()),
                }
            }
            Action::CreateTag(name, color) => self.create_tag(name, color),
            Action::UpdateTag(id, name, color) => self.update_tag(id, name, color),
            Action::DeleteTag(id) => self.delete_tag(id),
        };
    }

    // ======================================
    // データ操作
    // ======================================

    /// スコア追加
    fn add_score(&mut self, text: String) {
        match self.service.add_score_to_selection(&text) {
            Ok(_) => {
                self.central_panel.clear_input();
            }
            Err(err) => self.state.error_message = Some(err.to_string()),
        }
    }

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

fn disable_label_selection(ctx: &egui::Context) {
    // システムテーマ切替後も表示専用ラベルを選択不可に保つため、両テーマのスタイルへ適用する。
    ctx.all_styles_mut(|style| {
        style.interaction.selectable_labels = false;
        style.interaction.multi_widget_text_select = false;
    });
}

impl eframe::App for WeightedScoreTracker {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        // モーダルが開いているかどうか（通常モーダル or エラーメッセージ）
        let is_modal_open = self.modal_layer.is_open() || self.state.error_message.is_some();
        let is_panel_enabled = !is_modal_open; // 開いている場合は無効化

        let side_act =
            self.side_panel
                .show(ui, self.service.model(), &mut self.state, is_panel_enabled);
        let central_act = self
            .central_panel
            .show(ui, self.service.model(), is_panel_enabled);

        let modal_act = self.modal_layer.show(ui.ctx(), &mut self.state);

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
    use crate::ui::central_panel::{
        CHART_SETTINGS_STORAGE_KEY, ChartSettings, WeightedAverageMode,
    };
    use eframe::Storage;
    use std::collections::HashMap;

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
    fn label_selection_is_disabled_for_both_themes() {
        let ctx = egui::Context::default();

        disable_label_selection(&ctx);

        for theme in [egui::Theme::Dark, egui::Theme::Light] {
            let interaction = &ctx.style_of(theme).interaction;
            assert!(!interaction.selectable_labels);
            assert!(!interaction.multi_widget_text_select);
        }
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
}
