use crate::domain::{TagData, TagId};
use eframe::egui;

// =================================================================
// 項目フォームの入力値
// =================================================================

pub(super) struct ItemFormFields {
    pub(super) name: String,
    pub(super) subtitle: String,
    pub(super) decay_input: String,
    pub(super) selected_tag_ids: Vec<TagId>,
}

// =================================================================
// タグ候補の表示と選択
// =================================================================

pub(super) fn show_tag_chips(
    ui: &mut egui::Ui,
    available_tags: &[TagData],
    selected_tag_ids: &mut Vec<TagId>,
) {
    ui.horizontal_wrapped(|ui| {
        for tag in available_tags {
            let selected = selected_tag_ids.contains(&tag.id);
            if tag_chip(ui, tag, selected).clicked() {
                toggle_tag(selected_tag_ids, tag.id, !selected);
            }
        }
    });
}

fn tag_chip(ui: &mut egui::Ui, tag: &TagData, selected: bool) -> egui::Response {
    let color = egui::Color32::from_rgb(tag.color[0], tag.color[1], tag.color[2]);
    ui.add(
        egui::Button::new((egui::RichText::new("●").color(color), tag.name.as_str()))
            .selected(selected)
            .corner_radius(ui.spacing().interact_size.y / 2.0)
            .truncate(),
    )
    .on_hover_text(&tag.name)
}

fn toggle_tag(selected_tag_ids: &mut Vec<TagId>, id: TagId, selected: bool) {
    if selected {
        if !selected_tag_ids.contains(&id) {
            selected_tag_ids.push(id);
        }
    } else {
        selected_tag_ids.retain(|tag_id| *tag_id != id);
    }
}

#[cfg(test)]
mod tests {
    use super::toggle_tag;

    #[test]
    fn toggling_tag_adds_and_removes_id_without_duplicates() {
        let mut selected_tag_ids = Vec::new();
        toggle_tag(&mut selected_tag_ids, 3, true);
        toggle_tag(&mut selected_tag_ids, 3, true);
        assert_eq!(selected_tag_ids, vec![3]);
        toggle_tag(&mut selected_tag_ids, 3, false);
        assert!(selected_tag_ids.is_empty());
    }
}
