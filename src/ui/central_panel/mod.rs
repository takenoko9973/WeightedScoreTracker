mod chart;
mod history;
mod score_input;

use crate::domain::{ItemData, ItemKeyRef, TrackerModel, WeightedStats};
use crate::ui::action::Action;
use crate::ui::central_panel::chart::{
    CachedItemChartData, ChartLegend, ChartViewProps, WeightedScoreChart,
};
pub(crate) use crate::ui::central_panel::chart::{ChartSettings, WeightedAverageMode};
use crate::ui::central_panel::history::HistoryList;
use crate::ui::central_panel::score_input::ScoreInput;
use crate::ui::format::CommaDisplay;
use eframe::egui::{self, TextStyle};

// 下部パネルの幅設定（左右の余白を含む）。
const INPUT_PANEL_DEFAULT_WIDTH: f32 = 270.0;
const INPUT_PANEL_MIN_WIDTH: f32 = 230.0;
const HISTORY_PANEL_MIN_WIDTH: f32 = 190.0;

// スコア入力欄と項目設定・グラフ設定の縦余白。
const INPUT_TO_ITEM_SETTINGS_GAP: f32 = 8.0;
const ITEM_TO_CHART_SETTINGS_GAP: f32 = 8.0;
const CHART_SETTINGS_SEPARATOR_HEIGHT: f32 = 6.0;
const CHART_SETTINGS_ROW_GAP: f32 = 4.0;

// eframe::Storage にグラフ設定を永続化する際のキー。
pub(crate) const CHART_SETTINGS_STORAGE_KEY: &str = "weighted_score_tracker.chart_settings";

pub struct CentralPanel {
    score_input_text: String,
    input_panel_width: f32,
    chart_settings: ChartSettings,

    selected_index: Option<usize>,
    scroll_req_index: Option<usize>,
    cached_chart_data: Option<CachedItemChartData>,
}

impl CentralPanel {
    pub fn new(storage: Option<&dyn eframe::Storage>) -> Self {
        let chart_settings: ChartSettings = storage
            .and_then(|storage| eframe::get_value(storage, CHART_SETTINGS_STORAGE_KEY))
            .unwrap_or_default();

        Self {
            score_input_text: String::new(),
            input_panel_width: INPUT_PANEL_DEFAULT_WIDTH,
            chart_settings,

            selected_index: None,
            scroll_req_index: None,
            cached_chart_data: None,
        }
    }

    // =================================================================
    // 統計の要約・グラフ・スコア履歴の表示
    // =================================================================

    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        model: &TrackerModel,
        enabled: bool,
    ) -> Option<Action> {
        egui::CentralPanel::default()
            .show(ui, |ui| {
                if !enabled {
                    ui.disable();
                }

                let Some(selected) = model.selection.current() else {
                    self.cached_chart_data = None;
                    ui.centered_and_justified(|ui| {
                        ui.label("左のリストから項目を選択するか、追加してください");
                    });
                    return None;
                };

                let Ok(item_data) = model.data.get_item(selected) else {
                    self.cached_chart_data = None;
                    ui.label("項目データ読み込みエラー");
                    return None;
                };

                let (chart_data, reset_bounds) = CachedItemChartData::refresh(
                    &mut self.cached_chart_data,
                    selected,
                    item_data,
                    self.chart_settings.average_mode,
                );
                Self::draw_header(ui, &chart_data.stats);
                ui.separator();

                let controls_height = Self::controls_height(ui);
                let controls_gap = 2.0 * ui.spacing().item_spacing.y;
                let controls_frame = egui::Frame::NONE.inner_margin(egui::Margin::symmetric(12, 0));
                let panel_frame = egui::Frame::NONE.inner_margin(egui::Margin::symmetric(8, 0));
                let controls_width =
                    (ui.available_width() - controls_frame.total_margin().sum().x).max(0.0);
                let input_width =
                    Self::clamped_input_panel_width(self.input_panel_width, controls_width);
                let history_width =
                    (controls_width - input_width - panel_frame.total_margin().sum().x).max(0.0);
                let legend = ChartLegend::new(ui, self.chart_settings);
                let legend_in_history =
                    HistoryList::heading_fits(ui, history_width, legend.size().x);

                WeightedScoreChart::new().show(
                    ui,
                    ChartViewProps {
                        scores: &item_data.scores,
                        stats: &chart_data.stats,
                        plot_params: &chart_data.plot_params,
                        stats_series: chart_data.stats_series.as_deref().unwrap_or_default(),
                        settings: self.chart_settings,
                        reset_bounds,
                        // プロット直後の縦レイアウト間隔も含めて下部領域を確保する。
                        bottom_space: controls_height + controls_gap + ui.spacing().item_spacing.y,
                        below_plot_legend: (!legend_in_history).then_some(&legend),
                        selected_index: &mut self.selected_index,
                        scroll_req_index: &mut self.scroll_req_index,
                    },
                );

                ui.add_space(controls_gap);

                controls_frame
                    .show(ui, |ui| {
                        ui.set_height(controls_height);
                        self.draw_controls(
                            ui,
                            selected,
                            item_data,
                            panel_frame,
                            &legend,
                            legend_in_history,
                        )
                    })
                    .inner
            })
            .inner
    }

    fn draw_header(ui: &mut egui::Ui, stats: &WeightedStats) {
        let WeightedStats {
            mean, std, count, ..
        } = stats;

        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new(format!("現在の加重平均: {}", mean.to_comma_fmt(2)))
                    .size(16.0)
                    .strong(),
            );
            ui.label(format!("加重標準偏差: {}", std.to_comma_fmt(2)));
            ui.label(format!("データ数: {}", count));
        });
    }

    // =================================================================
    // 下部エリアの配置と操作
    // =================================================================

    fn draw_controls(
        &mut self,
        ui: &mut egui::Ui,
        selected: ItemKeyRef<'_>,
        item_data: &ItemData,
        frame: egui::Frame,
        legend: &ChartLegend,
        legend_in_history: bool,
    ) -> Option<Action> {
        let controls_width = ui.available_width();
        let input_panel = egui::Panel::left("score_input_panel")
            .resizable(true)
            .default_size(INPUT_PANEL_DEFAULT_WIDTH)
            .min_size(INPUT_PANEL_MIN_WIDTH)
            .max_size(Self::max_input_panel_width(controls_width))
            .show_separator_line(true)
            .frame(frame)
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                let input_action = ScoreInput::new().show(ui, &mut self.score_input_text);
                ui.add_space(INPUT_TO_ITEM_SETTINGS_GAP);
                let settings_action = self.draw_item_settings(ui, selected, item_data);
                ui.add_space(ITEM_TO_CHART_SETTINGS_GAP);
                ui.add(egui::Separator::default().spacing(CHART_SETTINGS_SEPARATOR_HEIGHT));
                self.draw_chart_settings(ui);
                input_action.or(settings_action)
            });
        let input_panel_width = input_panel.response.rect.width();
        if self.input_panel_width != input_panel_width {
            self.input_panel_width = input_panel_width;
            let actual_history_width =
                (controls_width - input_panel_width - frame.total_margin().sum().x).max(0.0);
            if HistoryList::heading_fits(ui, actual_history_width, legend.size().x)
                != legend_in_history
            {
                // 配置条件をまたいだフレームで 1 フレーム遅れないよう同一フレームを再レイアウトする。
                ui.ctx().request_discard("legend placement changed");
            }
        }

        let heading_legend = legend_in_history.then_some(legend);
        let history_action = egui::CentralPanel::default()
            .frame(frame)
            .show(ui, |ui| {
                HistoryList::new(&item_data.scores).show(
                    ui,
                    &mut self.selected_index,
                    &mut self.scroll_req_index,
                    heading_legend.map(|legend| {
                        (legend.size().y, |ui: &mut egui::Ui| {
                            legend.show_right_aligned(ui)
                        })
                    }),
                )
            })
            .inner;

        input_panel.inner.or(history_action)
    }

    fn max_input_panel_width(available_width: f32) -> f32 {
        (available_width - HISTORY_PANEL_MIN_WIDTH).max(INPUT_PANEL_MIN_WIDTH)
    }

    fn clamped_input_panel_width(width: f32, controls_width: f32) -> f32 {
        width
            .clamp(
                INPUT_PANEL_MIN_WIDTH,
                Self::max_input_panel_width(controls_width),
            )
            .min(controls_width.max(0.0))
    }

    fn controls_height(ui: &egui::Ui) -> f32 {
        let spacing = ui.spacing();
        let body = ui.text_style_height(&TextStyle::Body) + spacing.extra_text_line_spacing;
        let button = ui.text_style_height(&TextStyle::Button) + spacing.extra_text_line_spacing;
        let padded_row = spacing
            .interact_size
            .y
            .max(body.max(button) + 2.0 * spacing.button_padding.y);
        let checkbox_row = spacing.interact_size.y.max(body.max(spacing.icon_width));
        let input = body + spacing.item_spacing.y + padded_row;
        let item_settings = padded_row;
        let chart_settings =
            body + CHART_SETTINGS_ROW_GAP + padded_row + CHART_SETTINGS_ROW_GAP + checkbox_row;

        // 入力欄、項目設定、区切り線、設定見出し、設定グリッドの間に縦間隔が入る。
        input
            + INPUT_TO_ITEM_SETTINGS_GAP
            + item_settings
            + ITEM_TO_CHART_SETTINGS_GAP
            + CHART_SETTINGS_SEPARATOR_HEIGHT
            + chart_settings
            + 4.0 * spacing.item_spacing.y
    }

    // =================================================================
    // 項目設定とグラフ設定の表示・保存
    // =================================================================

    fn draw_item_settings(
        &self,
        ui: &mut egui::Ui,
        selected: ItemKeyRef<'_>,
        item_data: &ItemData,
    ) -> Option<Action> {
        let mut action = None;

        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("項目設定").strong());
            ui.label(format!("減衰率 {}", item_data.decay_rate.to_comma_fmt(2)));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let clicked = ui.button("設定…").clicked();
                action = item_settings_action(selected, clicked);
            });
        });

        action
    }

    fn draw_chart_settings(&mut self, ui: &mut egui::Ui) {
        ui.label(egui::RichText::new("グラフ設定").strong());
        ui.add_space(CHART_SETTINGS_ROW_GAP);

        egui::Grid::new("chart_settings_summary")
            .num_columns(2)
            .spacing([12.0, CHART_SETTINGS_ROW_GAP])
            .show(ui, |ui| {
                ui.label("加重平均");
                egui::ComboBox::from_id_salt("weighted_average_mode")
                    .selected_text(self.chart_settings.average_mode.label())
                    .show_ui(ui, |ui| {
                        ui.selectable_value(
                            &mut self.chart_settings.average_mode,
                            WeightedAverageMode::Hidden,
                            WeightedAverageMode::Hidden.label(),
                        );
                        ui.selectable_value(
                            &mut self.chart_settings.average_mode,
                            WeightedAverageMode::Current,
                            WeightedAverageMode::Current.label(),
                        );
                        ui.selectable_value(
                            &mut self.chart_settings.average_mode,
                            WeightedAverageMode::History,
                            WeightedAverageMode::History.label(),
                        );
                    });
                ui.end_row();

                ui.label("加重標準偏差帯");
                ui.add_enabled(
                    self.chart_settings.average_mode != WeightedAverageMode::Hidden,
                    egui::Checkbox::new(&mut self.chart_settings.show_std_band, "表示"),
                );
                ui.end_row();
            });
    }

    pub(crate) fn save(&self, storage: &mut dyn eframe::Storage) {
        eframe::set_value(storage, CHART_SETTINGS_STORAGE_KEY, &self.chart_settings);
    }

    // =================================================================
    // スコア入力と履歴選択のリセット
    // =================================================================

    pub fn clear_input(&mut self) {
        self.score_input_text.clear();
    }

    pub(crate) fn clear_score_state(&mut self) {
        self.clear_input();
        self.clear_history_selection();
    }

    fn clear_history_selection(&mut self) {
        self.selected_index = None;
        self.scroll_req_index = None;
    }

    // =================================================================
    // テスト用のスコア入力・履歴選択状態
    // =================================================================

    #[cfg(test)]
    pub(crate) fn seed_score_state(&mut self) {
        self.score_input_text = "42".to_owned();
        self.selected_index = Some(0);
        self.scroll_req_index = Some(0);
    }

    #[cfg(test)]
    pub(crate) fn score_state(&self) -> (&str, Option<usize>, Option<usize>) {
        (
            &self.score_input_text,
            self.selected_index,
            self.scroll_req_index,
        )
    }
}

fn item_settings_action(target: ItemKeyRef<'_>, clicked: bool) -> Option<Action> {
    clicked.then(|| Action::ShowEditItemModal(target.into_owned()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{AppData, ItemKey};

    // =================================================================
    // 項目・グラフ設定欄の操作と初期値
    // =================================================================

    #[test]
    fn item_settings_button_dispatches_edit_item_action() {
        let target = ItemKeyRef::new("CatA", "ItemA");
        let action = item_settings_action(target, true);
        assert!(matches!(
            action,
            Some(Action::ShowEditItemModal(key)) if key.as_key_ref() == target
        ));
    }

    #[test]
    fn item_settings_button_no_click_yields_no_action() {
        let action = item_settings_action(ItemKeyRef::new("CatA", "ItemA"), false);
        assert!(action.is_none());
    }

    #[test]
    fn central_panel_defaults_to_current_average_without_std_band() {
        let panel = CentralPanel::new(None);
        assert_eq!(
            panel.chart_settings.average_mode,
            WeightedAverageMode::Current
        );
        assert!(!panel.chart_settings.show_std_band);
    }

    #[test]
    fn settings_gaps_keep_the_compact_layout() {
        const {
            assert!(INPUT_TO_ITEM_SETTINGS_GAP < 16.0);
            assert!(ITEM_TO_CHART_SETTINGS_GAP < 16.0);
            assert!(INPUT_TO_ITEM_SETTINGS_GAP > 0.0);
            assert!(ITEM_TO_CHART_SETTINGS_GAP > 0.0);
        }
    }

    // =================================================================
    // 入力パネルと履歴の幅の配分
    // =================================================================

    #[test]
    fn max_input_panel_width_reserves_history_space_and_respects_the_minimum() {
        let available_width = 800.0;
        assert_eq!(
            CentralPanel::max_input_panel_width(available_width),
            available_width - HISTORY_PANEL_MIN_WIDTH
        );
        assert_eq!(
            CentralPanel::max_input_panel_width(INPUT_PANEL_MIN_WIDTH),
            INPUT_PANEL_MIN_WIDTH
        );
    }

    #[test]
    fn clamped_input_panel_width_respects_min_max_and_narrow_container() {
        assert_eq!(
            CentralPanel::clamped_input_panel_width(0.0, 800.0),
            INPUT_PANEL_MIN_WIDTH
        );
        assert_eq!(
            CentralPanel::clamped_input_panel_width(900.0, 800.0),
            800.0 - HISTORY_PANEL_MIN_WIDTH
        );
        assert_eq!(CentralPanel::clamped_input_panel_width(270.0, 150.0), 150.0);
    }

    // =================================================================
    // 統計キャッシュとグラフ表示範囲の維持・復帰
    // =================================================================

    #[test]
    fn unselected_or_missing_item_resets_bounds_on_reselection() {
        let mut model = TrackerModel::new(AppData::default());
        model.add_category("Cat".to_owned()).unwrap();
        model
            .add_item("Cat", "Item".to_owned(), String::new(), 0.9, Vec::new())
            .unwrap();
        model.add_score(ItemKeyRef::new("Cat", "Item"), 10).unwrap();
        let ctx = egui::Context::default();
        let mut panel = CentralPanel::new(None);

        for selection in [None, Some(ItemKey::new("Cat", "Missing"))] {
            model.select_item(ItemKey::new("Cat", "Item"));
            let output = ctx.run_ui(egui::RawInput::default(), |ui| {
                panel.show(ui, &model, true);
            });
            output.drop_without_applying_deltas();
            assert!(panel.cached_chart_data.is_some());

            if let Some(target) = selection {
                model.selection.select(target);
            } else {
                model.selection.clear();
            }
            let output = ctx.run_ui(egui::RawInput::default(), |ui| {
                panel.show(ui, &model, true);
            });
            output.drop_without_applying_deltas();
            assert!(panel.cached_chart_data.is_none());

            model.select_item(ItemKey::new("Cat", "Item"));
            let selected = model.selection.current().unwrap();
            let (_, reset_bounds) = CachedItemChartData::refresh(
                &mut panel.cached_chart_data,
                selected,
                model.get_item(selected).unwrap(),
                panel.chart_settings.average_mode,
            );
            assert!(reset_bounds);
        }
    }

    // =================================================================
    // スコア入力と履歴選択のリセット
    // =================================================================

    #[test]
    fn clearing_score_state_clears_input_selection_and_scroll_request() {
        let mut panel = CentralPanel::new(None);
        panel.seed_score_state();

        panel.clear_score_state();

        assert_eq!(panel.score_state(), ("", None, None));
    }
}
