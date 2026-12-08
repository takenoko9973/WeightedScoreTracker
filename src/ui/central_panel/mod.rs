mod chart;
mod history;
mod score_input;

use crate::domain::{
    ItemData, StatsPoint, TrackerModel, WeightedStats, calculate_stats, calculate_stats_series,
};
use crate::ui::action::Action;
pub(crate) use crate::ui::central_panel::chart::{ChartSettings, WeightedAverageMode};
use crate::ui::central_panel::chart::{
    ChartViewProps, PlotParams, WeightedScoreChart, calculate_plot_params,
};
use crate::ui::central_panel::history::HistoryList;
use crate::ui::central_panel::score_input::ScoreInput;
use crate::ui::format::CommaDisplay;
use eframe::egui::{self};

// 通常の表示領域に設定欄まで収めつつ、入力欄と設定欄の間隔を保つ。
const INPUT_TO_ITEM_SETTINGS_GAP: f32 = 8.0;
const ITEM_TO_CHART_SETTINGS_GAP: f32 = 8.0;
pub(crate) const CHART_SETTINGS_STORAGE_KEY: &str = "weighted_score_tracker.chart_settings";

pub struct CentralPanel {
    score_input_text: String,
    weighted_average_mode: WeightedAverageMode,
    show_weighted_std_band: bool,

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
            weighted_average_mode: chart_settings.average_mode,
            show_weighted_std_band: chart_settings.show_std_band,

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

                let (Some(cat_name), Some(item_name)) =
                    (&model.selection.category, &model.selection.item)
                else {
                    self.cached_chart_data = None;
                    ui.centered_and_justified(|ui| {
                        ui.label("左のリストから項目を選択するか、追加してください");
                    });
                    return None;
                };

                let Ok(item_data) = model.data.get_item(cat_name, item_name) else {
                    self.cached_chart_data = None;
                    ui.label("項目データ読み込みエラー");
                    return None;
                };

                let (chart_data, reset_bounds) = CachedItemChartData::refresh(
                    &mut self.cached_chart_data,
                    cat_name,
                    item_name,
                    item_data,
                    self.weighted_average_mode,
                );
                Self::draw_header(ui, &chart_data.stats);
                ui.separator();

                WeightedScoreChart::new().show(
                    ui,
                    ChartViewProps {
                        scores: &item_data.scores,
                        stats: &chart_data.stats,
                        plot_params: &chart_data.plot_params,
                        stats_series: chart_data.stats_series.as_deref().unwrap_or_default(),
                        settings: ChartSettings {
                            average_mode: self.weighted_average_mode,
                            show_std_band: self.show_weighted_std_band,
                        },
                        reset_bounds,
                        selected_index: &mut self.selected_index,
                        scroll_req_index: &mut self.scroll_req_index,
                    },
                );

                ui.add_space(10.0);

                egui::Frame::NONE
                    .inner_margin(egui::Margin::symmetric(20, 0))
                    .show(ui, |ui| {
                        egui::Grid::new("input_history_col")
                            .min_row_height(ui.available_height())
                            .num_columns(2)
                            .spacing([20.0, 0.0])
                            .show(ui, |ui| {
                                let input_action = ui
                                    .vertical(|ui| {
                                        let input_action =
                                            ScoreInput::new().show(ui, &mut self.score_input_text);
                                        ui.add_space(INPUT_TO_ITEM_SETTINGS_GAP);
                                        let settings_action = self
                                            .draw_item_settings(ui, cat_name, item_name, item_data);
                                        ui.add_space(ITEM_TO_CHART_SETTINGS_GAP);
                                        ui.separator();
                                        self.draw_chart_settings(ui);
                                        input_action.or(settings_action)
                                    })
                                    .inner;

                                let history_action = HistoryList::new(&item_data.scores).show(
                                    ui,
                                    &mut self.selected_index,
                                    &mut self.scroll_req_index,
                                );
                                input_action.or(history_action)
                            })
                            .inner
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
    // 項目設定とグラフ設定の表示・保存
    // =================================================================

    fn draw_item_settings(
        &self,
        ui: &mut egui::Ui,
        cat_name: &str,
        item_name: &str,
        item_data: &ItemData,
    ) -> Option<Action> {
        let mut action = None;

        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("項目設定").strong());
            ui.label(format!("減衰率 {}", item_data.decay_rate.to_comma_fmt(2)));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let clicked = ui.button("設定…").clicked();
                action = item_settings_action(cat_name, item_name, clicked);
            });
        });

        action
    }

    fn draw_chart_settings(&mut self, ui: &mut egui::Ui) {
        ui.label(egui::RichText::new("グラフ設定").strong());
        ui.add_space(4.0);

        egui::Grid::new("chart_settings_summary")
            .num_columns(2)
            .spacing([12.0, 4.0])
            .show(ui, |ui| {
                ui.label("加重平均");
                egui::ComboBox::from_id_salt("weighted_average_mode")
                    .selected_text(self.weighted_average_mode.label())
                    .show_ui(ui, |ui| {
                        ui.selectable_value(
                            &mut self.weighted_average_mode,
                            WeightedAverageMode::Hidden,
                            WeightedAverageMode::Hidden.label(),
                        );
                        ui.selectable_value(
                            &mut self.weighted_average_mode,
                            WeightedAverageMode::Current,
                            WeightedAverageMode::Current.label(),
                        );
                        ui.selectable_value(
                            &mut self.weighted_average_mode,
                            WeightedAverageMode::History,
                            WeightedAverageMode::History.label(),
                        );
                    });
                ui.end_row();

                ui.label("加重標準偏差帯");
                ui.add_enabled(
                    self.weighted_average_mode != WeightedAverageMode::Hidden,
                    egui::Checkbox::new(&mut self.show_weighted_std_band, "表示"),
                );
                ui.end_row();
            });
    }

    pub(crate) fn save(&self, storage: &mut dyn eframe::Storage) {
        let chart_settings = ChartSettings {
            average_mode: self.weighted_average_mode,
            show_std_band: self.show_weighted_std_band,
        };
        eframe::set_value(storage, CHART_SETTINGS_STORAGE_KEY, &chart_settings);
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

fn item_settings_action(cat_name: &str, item_name: &str, clicked: bool) -> Option<Action> {
    clicked.then(|| Action::ShowEditItemModal {
        category: cat_name.to_string(),
        item: item_name.to_string(),
    })
}

// =================================================================
// 項目ごとの加重統計と表示範囲のキャッシュ
// =================================================================

struct CachedItemChartData {
    category_name: String,
    item_name: String,
    decay_rate_bits: u64,
    scores: Vec<i64>,
    stats: WeightedStats,
    plot_params: PlotParams,
    stats_series: Option<Vec<StatsPoint>>,
}

impl CachedItemChartData {
    fn new(category_name: &str, item_name: &str, item_data: &ItemData) -> Self {
        let stats = calculate_stats(&item_data.scores, item_data.decay_rate);
        let plot_params = calculate_plot_params(&item_data.scores, &stats.weights);
        Self {
            category_name: category_name.to_owned(),
            item_name: item_name.to_owned(),
            decay_rate_bits: item_data.decay_rate.to_bits(),
            scores: item_data.scores.iter().map(|entry| entry.score).collect(),
            stats,
            plot_params,
            stats_series: None,
        }
    }

    fn refresh<'a>(
        cache: &'a mut Option<Self>,
        cat_name: &str,
        item_name: &str,
        item_data: &ItemData,
        average_mode: WeightedAverageMode,
    ) -> (&'a Self, bool) {
        let reset_bounds = !cache
            .as_ref()
            .is_some_and(|cached| cached.matches(cat_name, item_name, item_data));
        if reset_bounds {
            *cache = None;
        }

        let cached = cache.get_or_insert_with(|| Self::new(cat_name, item_name, item_data));
        if average_mode == WeightedAverageMode::History {
            cached.stats_series.get_or_insert_with(|| {
                calculate_stats_series(&item_data.scores, item_data.decay_rate)
            });
        }

        (cached, reset_bounds)
    }

    fn matches(&self, category_name: &str, item_name: &str, item_data: &ItemData) -> bool {
        // 日時・メモ・タグは統計値と表示範囲に影響しないため、比較から外して Y 軸の拡大状態を保つ。
        self.category_name == category_name
            && self.item_name == item_name
            && self.decay_rate_bits == item_data.decay_rate.to_bits()
            && self.scores.len() == item_data.scores.len()
            && self
                .scores
                .iter()
                .copied()
                .eq(item_data.scores.iter().map(|entry| entry.score))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{AppData, ScoreEntry};
    use chrono::{Duration, Utc};

    fn chart_item() -> ItemData {
        let now = Utc::now();
        ItemData {
            scores: vec![
                ScoreEntry {
                    score: 10,
                    timestamp: now,
                },
                ScoreEntry {
                    score: 20,
                    timestamp: now,
                },
            ],
            decay_rate: 0.9,
            subtitle: String::new(),
            tag_ids: Vec::new(),
            updated_at: now,
        }
    }

    // =================================================================
    // 項目・グラフ設定欄の操作と初期値
    // =================================================================

    #[test]
    fn item_settings_button_dispatches_edit_item_action() {
        let action = item_settings_action("CatA", "ItemA", true);
        assert!(matches!(
            action,
            Some(Action::ShowEditItemModal { category: cat, item }) if cat == "CatA" && item == "ItemA"
        ));
    }

    #[test]
    fn item_settings_button_no_click_yields_no_action() {
        let action = item_settings_action("CatA", "ItemA", false);
        assert!(action.is_none());
    }

    #[test]
    fn central_panel_defaults_to_current_average_without_std_band() {
        let panel = CentralPanel::new(None);
        assert_eq!(panel.weighted_average_mode, WeightedAverageMode::Current);
        assert!(!panel.show_weighted_std_band);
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
    // 統計キャッシュとグラフ表示範囲の維持・復帰
    // =================================================================

    #[test]
    fn chart_bounds_reset_for_data_changes_and_ignore_metadata() {
        let mut cache = None;
        let mut reset_bounds = |category: &str, item: &str, data: &ItemData| {
            CachedItemChartData::refresh(
                &mut cache,
                category,
                item,
                data,
                WeightedAverageMode::Current,
            )
            .1
        };
        let mut item = chart_item();

        assert!(reset_bounds("Cat", "Item", &item));
        assert!(!reset_bounds("Cat", "Item", &item));
        item.scores[0].timestamp += Duration::seconds(1);
        item.updated_at += Duration::seconds(1);
        assert!(!reset_bounds("Cat", "Item", &item));
        item.subtitle = "memo".to_owned();
        assert!(!reset_bounds("Cat", "Item", &item));
        item.tag_ids.push(1);
        assert!(!reset_bounds("Cat", "Item", &item));

        item.scores[0].score = 30;
        assert!(reset_bounds("Cat", "Item", &item));
        item.scores.swap(0, 1);
        assert!(reset_bounds("Cat", "Item", &item));
        item.scores.pop();
        assert!(reset_bounds("Cat", "Item", &item));
        item.decay_rate = 0.8;
        assert!(reset_bounds("Cat", "Item", &item));
        assert!(reset_bounds("Cat", "Renamed", &item));
        assert!(reset_bounds("Other", "Renamed", &item));
        assert!(!reset_bounds("Other", "Renamed", &item));
    }

    #[test]
    fn unselected_or_missing_item_resets_bounds_on_reselection() {
        let mut model = TrackerModel::new(AppData::default());
        model.add_category("Cat".to_owned()).unwrap();
        model
            .add_item("Cat", "Item".to_owned(), String::new(), 0.9, Vec::new())
            .unwrap();
        model.add_score("Cat", "Item", 10).unwrap();
        let ctx = egui::Context::default();
        let mut panel = CentralPanel::new(None);

        for item_name in [None, Some("Missing".to_owned())] {
            model.select_item("Cat".to_owned(), "Item".to_owned());
            let output = ctx.run_ui(egui::RawInput::default(), |ui| {
                panel.show(ui, &model, true);
            });
            output.drop_without_applying_deltas();
            assert!(panel.cached_chart_data.is_some());

            model.selection.item = item_name;
            let output = ctx.run_ui(egui::RawInput::default(), |ui| {
                panel.show(ui, &model, true);
            });
            output.drop_without_applying_deltas();
            assert!(panel.cached_chart_data.is_none());

            model.select_item("Cat".to_owned(), "Item".to_owned());
            let (_, reset_bounds) = CachedItemChartData::refresh(
                &mut panel.cached_chart_data,
                "Cat",
                "Item",
                model.get_item("Cat", "Item").unwrap(),
                panel.weighted_average_mode,
            );
            assert!(reset_bounds);
        }
    }

    #[test]
    fn history_mode_fills_the_series_without_resetting_bounds() {
        let mut cache = None;
        let item = chart_item();
        let (current_data, reset_bounds) = CachedItemChartData::refresh(
            &mut cache,
            "Cat",
            "Item",
            &item,
            WeightedAverageMode::Current,
        );
        assert!(reset_bounds);
        assert!(current_data.stats_series.is_none());

        let (history_data, reset_bounds) = CachedItemChartData::refresh(
            &mut cache,
            "Cat",
            "Item",
            &item,
            WeightedAverageMode::History,
        );
        assert!(!reset_bounds);
        let series = history_data.stats_series.as_ref().unwrap();
        assert_eq!(series.len(), item.scores.len());
        assert_eq!(series[0].mean, 10.0);
        assert!((series[1].mean - history_data.stats.mean).abs() < 1e-9);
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
