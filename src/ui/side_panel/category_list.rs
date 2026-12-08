use super::filter::{
    category_matches_query, filtered_item_names, should_force_category_open, sort_item_names,
};
use super::item_row::draw_single_item;
use crate::domain::{AppData, CategoryData, SelectionState, TagData, TagId};
use crate::ui::action::Action;
use crate::ui::state::{ItemSort, UiState};
use eframe::egui::{self, Align, Layout, Sense, UiKind};
use std::collections::HashMap;

// =================================================================
// カテゴリ一覧と項目行の描画
// =================================================================

pub fn show(
    ui: &mut egui::Ui,
    data: &AppData,
    selection: &SelectionState,
    state: &UiState,
) -> Option<Action> {
    let lowercase_query = state.search_query.to_lowercase();
    let has_filter = !lowercase_query.is_empty() || !state.selected_tag_ids.is_empty();
    let mut action = None;

    egui::ScrollArea::vertical()
        .max_height(ui.available_height())
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            for cat_name in data.ordered_category_names() {
                let Some(cat_data) = data.categories.get(cat_name) else {
                    continue;
                };
                let filtered_names = if has_filter {
                    let category_matches = category_matches_query(cat_name, &lowercase_query);
                    let names = filtered_item_names(
                        cat_data,
                        category_matches,
                        &lowercase_query,
                        &state.selected_tag_ids,
                        &data.tags,
                    );
                    if !category_matches && names.is_empty() {
                        continue;
                    }
                    Some(names)
                } else {
                    None
                };

                if let Some(next_action) = draw_single_category(
                    ui,
                    cat_name,
                    cat_data,
                    filtered_names,
                    &data.tags,
                    selection,
                    state.item_sort,
                ) {
                    action = Some(next_action);
                }
            }
        });

    action
}

fn draw_single_category(
    ui: &mut egui::Ui,
    cat_name: &str,
    cat_data: &CategoryData,
    filtered_names: Option<Vec<&str>>,
    tags: &HashMap<TagId, TagData>,
    selection: &SelectionState,
    sort: ItemSort,
) -> Option<Action> {
    let mut action = None;
    let item_count = filtered_names
        .as_ref()
        .map_or(cat_data.items.len(), Vec::len);
    let id = ui.make_persistent_id(("category", cat_name));
    let mut state =
        egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), id, true);
    if should_force_category_open(filtered_names.is_some(), item_count) {
        state.set_open(true);
    }

    let (_, header, _) = state
        .show_header(ui, |ui| {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.menu_button("⋯", |ui| {
                    if let Some(next_action) = show_category_menu(ui, cat_name) {
                        action = Some(next_action);
                    }
                });
                if ui.small_button("＋").on_hover_text("項目を追加").clicked() {
                    action = Some(Action::ShowAddItemModal(cat_name.to_string()));
                }
                ui.label(item_count.to_string());

                let name_width = ui.available_width().max(0.0);
                ui.allocate_ui_with_layout(
                    egui::vec2(name_width, ui.spacing().interact_size.y),
                    Layout::left_to_right(Align::Center),
                    |ui| {
                        ui.add(
                            egui::Label::new(egui::RichText::new(cat_name).strong())
                                .truncate()
                                .sense(Sense::hover())
                                .halign(Align::Min),
                        )
                        .on_hover_text(cat_name);
                    },
                );
            });
        })
        .body(|ui| {
            let mut item_names = filtered_names
                .unwrap_or_else(|| cat_data.items.keys().map(String::as_str).collect());
            sort_item_names(&mut item_names, cat_data, sort);
            for item_name in item_names {
                let Some(item) = cat_data.items.get(item_name) else {
                    continue;
                };
                if let Some(next_action) =
                    draw_single_item(ui, cat_name, item_name, item, tags, selection)
                {
                    action = Some(next_action);
                }
            }
        });

    header.response.context_menu(|ui| {
        if let Some(next_action) = show_category_menu(ui, cat_name) {
            action = Some(next_action);
        }
    });

    action
}

// =================================================================
// カテゴリメニューの描画と操作
// =================================================================

fn show_category_menu(ui: &mut egui::Ui, cat_name: &str) -> Option<Action> {
    let add = ui.button("＋ 項目を追加").clicked();
    let edit = ui.button("✏ 名前を変更").clicked();
    let delete = ui.button("🗑 カテゴリを削除").clicked();
    let action = category_menu_action(cat_name, add, edit, delete);
    if action.is_some() {
        ui.close_kind(UiKind::Menu);
    }
    action
}

fn category_menu_action(
    cat_name: &str,
    add_item_clicked: bool,
    edit_clicked: bool,
    delete_clicked: bool,
) -> Option<Action> {
    if add_item_clicked {
        Some(Action::ShowAddItemModal(cat_name.to_string()))
    } else if edit_clicked {
        Some(Action::ShowEditCategoryModal(cat_name.to_string()))
    } else if delete_clicked {
        Some(Action::ShowDeleteCategoryConfirm(cat_name.to_string()))
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn category_menu_preserves_the_delete_target() {
        assert!(matches!(
            category_menu_action("Cat", false, false, true),
            Some(Action::ShowDeleteCategoryConfirm(name)) if name == "Cat"
        ));
    }
}
