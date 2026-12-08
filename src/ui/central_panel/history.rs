use crate::domain::ScoreEntry;
use crate::ui::action::Action;
use crate::ui::format::CommaDisplay;
use eframe::egui;
use eframe::egui::UiKind;
use std::sync::Arc;

// =================================================================
// 新しい順の履歴一覧とスクロール
// =================================================================

pub struct HistoryList<'a> {
    score_entries: &'a [ScoreEntry],
}

impl<'a> HistoryList<'a> {
    pub fn new(score_entries: &'a [ScoreEntry]) -> Self {
        Self { score_entries }
    }

    pub(super) fn show(
        &mut self,
        ui: &mut egui::Ui,
        selected_index: &mut Option<usize>,
        scroll_req_index: &mut Option<usize>,
        heading_end: Option<(f32, impl FnOnce(&mut egui::Ui))>,
    ) -> Option<Action> {
        ui.vertical(|ui| {
            let heading = Self::heading(ui);
            if let Some((height, draw_end)) = heading_end {
                let row_size = egui::vec2(ui.available_width(), height.max(heading.size().y));
                ui.allocate_ui_with_layout(
                    row_size,
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        ui.label(heading);
                        draw_end(ui);
                    },
                );
            } else {
                ui.label(heading);
            }
            ui.separator();

            let scroll_area = egui::ScrollArea::vertical().id_salt("history");
            let total = self.score_entries.len();
            if total == 0 {
                scroll_area.show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label("履歴はありません");
                });
                return None;
            }

            // カスタムフォントの拡大時も仮想スクロールの行高が実際の描画と一致するようにする。
            let spacing = ui.spacing();
            let row_height = spacing.interact_size.y.max(
                ui.text_style_height(&egui::TextStyle::Button) + 2.0 * spacing.button_padding.y,
            );
            let row_stride = row_height + spacing.item_spacing.y;
            scroll_area
                .show_rows(ui, row_height, total, |ui, visible_rows| {
                    ui.set_width(ui.available_width());
                    if let Some(target_index) =
                        scroll_req_index.take().filter(|&index| index < total)
                    {
                        // 古い順の履歴位置を新しい順の表示行に変換し、未描画の行も座標で指定する。
                        let display_row = total - 1 - target_index;
                        let first_visible_y = ui.max_rect().top();
                        // 仮想リストの描画範囲は途中から始まるため、先頭行の座標を逆算する。
                        let content_top = first_visible_y - visible_rows.start as f32 * row_stride;
                        let target_y = content_top + display_row as f32 * row_stride;
                        let target_rect = egui::Rect::from_min_size(
                            egui::pos2(ui.max_rect().left(), target_y),
                            egui::vec2(ui.available_width(), row_height),
                        );
                        ui.scroll_to_rect(target_rect, Some(egui::Align::Center));
                    }

                    visible_rows
                        .filter_map(|display_row| {
                            let score_index = total - 1 - display_row;
                            let entry = &self.score_entries[score_index];
                            let is_selected = Some(score_index) == *selected_index;
                            ui.push_id(score_index, |ui| {
                                HistoryRow::new(score_index, entry, is_selected).show(
                                    ui,
                                    selected_index,
                                    row_height,
                                )
                            })
                            .inner
                        })
                        .last()
                })
                .inner
        })
        .inner
    }

    pub(super) fn heading_fits(ui: &egui::Ui, available_width: f32, trailing_width: f32) -> bool {
        heading_fits_width(
            Self::heading(ui).size().x,
            ui.spacing().item_spacing.x,
            trailing_width,
            available_width,
        )
    }

    fn heading(ui: &egui::Ui) -> Arc<egui::Galley> {
        egui::WidgetText::from("履歴").into_galley(
            ui,
            Some(egui::TextWrapMode::Extend),
            f32::INFINITY,
            egui::TextStyle::Body,
        )
    }
}

// =================================================================
// 履歴行の表示・選択・コピー
// =================================================================

const COPY_SCORE_MENU_LABEL: &str = "📋 スコアをコピー";

struct HistoryRow<'a> {
    index: usize,
    entry: &'a ScoreEntry,
    is_selected: bool,
}

impl<'a> HistoryRow<'a> {
    pub fn new(index: usize, entry: &'a ScoreEntry, is_selected: bool) -> Self {
        Self {
            index,
            entry,
            is_selected,
        }
    }

    pub fn show(
        self,
        ui: &mut egui::Ui,
        selected_index: &mut Option<usize>,
        row_height: f32,
    ) -> Option<Action> {
        let mut action = None;

        ui.allocate_ui_with_layout(
            egui::vec2(ui.available_width(), row_height),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                ui.set_min_height(row_height);
                let del_button = ui.button("🗑").on_hover_text("削除");
                if del_button.clicked() {
                    action = Some(Action::ShowDeleteScoreConfirm(self.index));
                }

                let local_time = self.entry.timestamp.with_timezone(&chrono::Local);
                let date_str = local_time.format("%Y-%m-%d %H:%M").to_string();
                let label_text = format!(
                    "[{}] {}回目: {}",
                    date_str,
                    self.index + 1,
                    self.entry.score.to_comma()
                );

                let response_label =
                    ui.add(egui::Button::selectable(self.is_selected, label_text).truncate());
                if response_label.clicked() {
                    *selected_index = Some(self.index);
                }

                let mut copied_text = None;
                response_label.context_menu(|ui| {
                    let clicked = ui.button(COPY_SCORE_MENU_LABEL).clicked();
                    copied_text = copied_text_if_requested(clicked, self.entry.score);
                    if copied_text.is_some() {
                        ui.close_kind(UiKind::Menu);
                    }
                });
                if let Some(text) = copied_text {
                    ui.ctx().copy_text(text);
                }
            },
        );

        action
    }
}

fn heading_fits_width(
    heading_width: f32,
    spacing: f32,
    trailing_width: f32,
    available_width: f32,
) -> bool {
    heading_width + spacing + trailing_width <= available_width
}

fn copied_text_if_requested(clicked: bool, score: i64) -> Option<String> {
    clicked.then(|| score.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn heading_fits_when_there_is_room_for_the_trailing_widget_and_spacing() {
        assert!(heading_fits_width(32.0, 8.0, 120.0, 160.0));
        assert!(!heading_fits_width(32.0, 8.0, 120.0, 159.0));
    }

    #[test]
    fn offscreen_bar_scrolls_to_the_selected_history_row_and_deletes_that_index() {
        let ctx = egui::Context::default();
        ctx.global_style_mut(|style| {
            style
                .text_styles
                .get_mut(&egui::TextStyle::Button)
                .unwrap()
                .size *= 1.2;
        });
        let timestamp = chrono::Utc::now();
        let scores: Vec<_> = (0..1_200)
            .map(|score| ScoreEntry { score, timestamp })
            .collect();
        let target_index = 127;
        let mut selected_index = Some(target_index);
        let mut scroll_req_index = None;
        let mut run_frame = |time, events, scroll_req_index: &mut Option<usize>| {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(500.0, 260.0),
                )),
                time: Some(time),
                events,
                ..Default::default()
            };
            let mut action = None;
            let mut output = ctx.run_ui(input, |ui| {
                action = HistoryList::new(&scores).show(
                    ui,
                    &mut selected_index,
                    scroll_req_index,
                    None::<(f32, fn(&mut egui::Ui))>,
                );
            });
            output.textures_delta.clear();
            (output, action)
        };

        let find_row = |output: &egui::FullOutput, index: usize| {
            let suffix = format!("] {}回目: {}", index + 1, scores[index].score.to_comma());
            output.shapes.iter().find_map(|clipped| {
                let egui::Shape::Text(text) = &clipped.shape else {
                    return None;
                };
                text.galley
                    .text()
                    .ends_with(&suffix)
                    .then(|| (text.pos + text.galley.size() * 0.5, clipped.clip_rect))
            })
        };

        let (initial, _) = run_frame(0.0, vec![], &mut scroll_req_index);
        assert!(find_row(&initial, scores.len() - 1).is_some());
        assert!(find_row(&initial, target_index).is_none());

        scroll_req_index = Some(target_index);
        run_frame(0.1, vec![], &mut scroll_req_index);
        assert_eq!(scroll_req_index, None);
        run_frame(1.0, vec![], &mut scroll_req_index);
        let (scrolled, _) = run_frame(1.1, vec![], &mut scroll_req_index);
        let (target_pos, viewport) = find_row(&scrolled, target_index).unwrap();
        let (newer_pos, _) = find_row(&scrolled, target_index + 1).unwrap();
        let (older_pos, _) = find_row(&scrolled, target_index - 1).unwrap();
        assert!(newer_pos.y < target_pos.y && target_pos.y < older_pos.y);
        assert!((target_pos.y - viewport.center().y).abs() < 2.0);

        let selection_color = ctx.global_style().visuals.selection.bg_fill;
        let selection_covers = |pos| {
            scrolled.shapes.iter().any(|clipped| {
                matches!(&clipped.shape, egui::Shape::Rect(rect)
                    if rect.fill == selection_color && rect.rect.contains(pos))
            })
        };
        assert!(selection_covers(target_pos));
        assert!(!selection_covers(newer_pos));
        assert!(!selection_covers(older_pos));

        let delete_position = scrolled
            .shapes
            .iter()
            .find_map(|clipped| {
                let egui::Shape::Text(text) = &clipped.shape else {
                    return None;
                };
                let center = text.pos + text.galley.size() * 0.5;
                (text.galley.text() == "🗑" && (center.y - target_pos.y).abs() < 2.0)
                    .then_some(center)
            })
            .unwrap();
        let delete_click = |pressed| egui::Event::PointerButton {
            pos: delete_position,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        run_frame(
            1.2,
            vec![
                egui::Event::PointerMoved(delete_position),
                delete_click(true),
            ],
            &mut scroll_req_index,
        );
        let (_, action) = run_frame(1.3, vec![delete_click(false)], &mut scroll_req_index);
        assert!(
            matches!(action, Some(Action::ShowDeleteScoreConfirm(index)) if index == target_index)
        );
        assert_eq!(selected_index, Some(target_index));
    }

    #[test]
    fn copied_text_is_generated_when_copy_menu_is_clicked() {
        let copied = copied_text_if_requested(true, 12345);
        assert_eq!(copied, Some("12345".to_string()));
    }

    #[test]
    fn copied_text_is_none_when_copy_menu_is_not_clicked() {
        let copied = copied_text_if_requested(false, 12345);
        assert_eq!(copied, None);
    }

    #[test]
    fn copy_menu_label_is_expected_text() {
        assert_eq!(COPY_SCORE_MENU_LABEL, "📋 スコアをコピー");
    }
}
