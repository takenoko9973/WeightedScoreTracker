use super::item_form::{ItemFormFields, show_tag_chips};
use super::{Modal, ModalResult};
use crate::domain::{DEFAULT_DECAY_RATE, MAX_DECAY_RATE, MIN_DECAY_RATE, TagData};
use crate::ui::action::Action;
use crate::ui::ime::ImeFocusExtension;
use eframe::egui;

const MODAL_DEFAULT_WIDTH: f32 = 360.0;
const MODAL_MAX_WIDTH: f32 = 420.0;

pub struct AddItemModal {
    target_cat: String,
    fields: ItemFormFields,
    available_tags: Vec<TagData>,
}

impl AddItemModal {
    pub fn new(cat_name: String, tags: Vec<TagData>) -> Self {
        Self {
            target_cat: cat_name,
            fields: ItemFormFields {
                name: String::new(),
                subtitle: String::new(),
                decay_input: DEFAULT_DECAY_RATE.to_string(),
                selected_tag_ids: Vec::new(),
            },
            available_tags: tags,
        }
    }
}

impl Modal for AddItemModal {
    fn show(&mut self, ctx: &egui::Context) -> ModalResult {
        let mut result = ModalResult::KeepOpen;

        super::modal_window("項目追加")
            .default_width(MODAL_DEFAULT_WIDTH)
            .max_width(MODAL_MAX_WIDTH)
            .show(ctx, |ui| {
                let target_width = ui.available_width();
                ui.add_sized(
                    [target_width, ui.spacing().interact_size.y],
                    egui::Label::new(format!("追加先カテゴリ: {}", self.target_cat)).truncate(),
                );

                ui.label("項目名:");
                let response = ui.text_edit_singleline(&mut self.fields.name);
                response.handle_ime_focus(ui);

                ui.label("メモ:");
                ui.add_sized(
                    [ui.available_width(), ui.spacing().interact_size.y],
                    egui::TextEdit::singleline(&mut self.fields.subtitle),
                );

                ui.label(format!(
                    "減衰率 ({:.2} - {:.2}):",
                    MIN_DECAY_RATE, MAX_DECAY_RATE
                ));
                ui.add_sized(
                    [ui.available_width(), ui.spacing().interact_size.y],
                    egui::TextEdit::singleline(&mut self.fields.decay_input),
                );

                ui.label("タグ:");
                egui::ScrollArea::vertical()
                    .max_height(100.0)
                    .show(ui, |ui| {
                        show_tag_chips(ui, &self.available_tags, &mut self.fields.selected_tag_ids);
                    });

                ui.add_space(10.0);

                ui.horizontal(|ui| {
                    if ui.button("追加").clicked() {
                        result = ModalResult::Dispatch(Action::AddItem {
                            category: self.target_cat.clone(),
                            name: self.fields.name.clone(),
                            subtitle: self.fields.subtitle.clone(),
                            decay_input: self.fields.decay_input.clone(),
                            tag_ids: self.fields.selected_tag_ids.clone(),
                        });
                    }
                    if ui.button("キャンセル").clicked() {
                        result = ModalResult::Close;
                    }
                });
            });
        result
    }
}
