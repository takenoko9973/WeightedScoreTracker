use super::{Modal, ModalResult};
use crate::ui::action::Action;
use eframe::egui;

pub struct ConfirmationModal {
    title: String,
    message: String,
    ok_action: Action,
}

impl ConfirmationModal {
    pub fn new(title: impl Into<String>, message: impl Into<String>, action: Action) -> Self {
        Self {
            title: title.into(),
            message: message.into(),
            ok_action: action,
        }
    }

    // =================================================================
    // カテゴリ・項目・スコアの削除確認
    // =================================================================

    pub fn new_delete_category(cat_name: String) -> Self {
        Self::new(
            "カテゴリ削除",
            format!(
                "カテゴリ「{}」を削除しますか？\n含まれるすべての項目と履歴が失われます。",
                cat_name
            ),
            Action::ExecuteDeleteCategory(cat_name),
        )
    }

    pub fn new_delete_item(cat_name: String, item_name: String) -> Self {
        Self::new(
            "項目削除",
            format!(
                "項目「{}」を削除しますか？\nこの項目の履歴データもすべて失われます。",
                item_name
            ),
            Action::ExecuteDeleteItem {
                category: cat_name,
                item: item_name,
            },
        )
    }

    pub fn new_delete_score(index: usize) -> Self {
        Self::new(
            "スコア削除",
            format!("{}個目のスコアを削除しますか？", index + 1),
            Action::ExecuteDeleteScore(index),
        )
    }
}

impl Modal for ConfirmationModal {
    fn show(&mut self, ctx: &egui::Context) -> ModalResult {
        let mut result = ModalResult::KeepOpen;

        egui::Window::new(&self.title)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .show(ctx, |ui| {
                ui.label(&self.message);

                ui.add_space(20.0);

                ui.horizontal(|ui| {
                    let delete_button =
                        ui.button(egui::RichText::new("削除").color(egui::Color32::RED));
                    let cancel_button = ui.button("キャンセル");

                    if cancel_button.clicked() {
                        result = ModalResult::Close;
                    }
                    if delete_button.clicked() {
                        result = ModalResult::Dispatch(self.ok_action.clone());
                    }
                });
            });

        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn delete_score_confirmation_displays_one_based_number_and_keeps_action_index() {
        let modal = ConfirmationModal::new_delete_score(0);

        assert_eq!(modal.message, "1個目のスコアを削除しますか？");
        assert!(matches!(modal.ok_action, Action::ExecuteDeleteScore(0)));
    }
}
