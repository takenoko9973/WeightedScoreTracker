mod model;

use self::model::{
    BAR_BASE_COLOR, ChartModel, fallback_y_bounds, fallback_y_transform, find_clicked_bar,
};
use crate::domain::ScoreEntry;
use crate::ui::format::CommaDisplay;
use eframe::egui;
use egui_plot::{Bar, BarChart, Corner, Legend, Plot, PlotMemory, PlotResponse, PlotUi, Polygon};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
pub(crate) enum WeightedAverageMode {
    Hidden,
    Current,
    History,
}

impl WeightedAverageMode {
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Hidden => "非表示",
            Self::Current => "現在値",
            Self::History => "推移",
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
pub(crate) struct ChartSettings {
    pub(crate) average_mode: WeightedAverageMode,
    pub(crate) show_std_band: bool,
}

impl Default for ChartSettings {
    fn default() -> Self {
        Self {
            average_mode: WeightedAverageMode::Current,
            show_std_band: false,
        }
    }
}

pub(super) struct ChartViewProps<'a> {
    pub(super) scores: &'a [ScoreEntry],
    pub(super) decay_rate: f64,
    pub(super) settings: ChartSettings,
    pub(super) reset_bounds: bool,
    pub(super) selected_index: &'a mut Option<usize>,
    pub(super) scroll_req_index: &'a mut Option<usize>,
}

pub struct WeightedScoreChart;

impl WeightedScoreChart {
    pub fn new() -> Self {
        Self
    }

    pub(super) fn show(&self, ui: &mut egui::Ui, props: ChartViewProps<'_>) {
        let model = ChartModel::new(
            props.scores,
            props.decay_rate,
            props.settings,
            *props.selected_index,
        );
        let clicked_index = self.draw_plot(ui, model, props.reset_bounds);

        if let Some(index) = clicked_index {
            let selection = (index != usize::MAX).then_some(index);
            *props.selected_index = selection;
            *props.scroll_req_index = selection;
        }
    }

    // =================================================================
    // グラフ表示とポインター操作
    // =================================================================

    fn draw_plot(&self, ui: &mut egui::Ui, model: ChartModel, reset_bounds: bool) -> Option<usize> {
        let ChartModel {
            bars,
            boundaries,
            mean_points,
            band_polygons,
            y_range,
        } = model;
        let plot_height = ui.available_height() * 0.6; // 画面の縦幅6割を使用
        let plot_id = ui.make_persistent_id("score_plot");
        let uses_default_y_bounds = y_range.min_y < y_range.max_y;

        if !uses_default_y_bounds {
            restore_fallback_y_bounds(ui, plot_id, y_range.min_y, y_range.max_y, reset_bounds);
        }

        let mut plot = Plot::new("score_plot")
            .id(plot_id)
            .height(plot_height) // 固定の高さ
            .legend(Legend::default().position(Corner::RightBottom))
            .show_axes([false, true])
            .show_x(false)
            .allow_axis_zoom_drag([false, true])
            .allow_boxed_zoom(false)
            .allow_drag(false)
            .allow_zoom(false)
            .allow_scroll(false)
            .allow_double_click_reset(false)
            .auto_bounds(egui::Vec2b::new(true, false));

        if uses_default_y_bounds {
            // Y軸の復帰先はスコア由来の既存計算式だけに限定する。
            plot = plot.default_y_bounds(y_range.min_y, y_range.max_y);
        } else {
            // 空履歴・全同値では default_y_bounds が使えないため、従来の経路を保つ。
            plot = plot.include_y(y_range.max_y).include_y(y_range.min_y);
        }

        let total_width = bars.iter().map(|bar| bar.bar_width).sum();
        let plot_response = plot.show(ui, |plot_ui| {
            if reset_bounds && uses_default_y_bounds {
                plot_ui.set_auto_bounds(egui::Vec2b::new(true, true));
            }
            self.show_standard_deviation_band(plot_ui, &band_polygons);
            self.show_bars(plot_ui, bars);
            self.show_average_line(plot_ui, &mean_points);
        });

        let reset_button_response = PlotMemory::load(ui, plot_id)
            .filter(|memory| {
                if uses_default_y_bounds {
                    !memory.auto_bounds.y
                } else {
                    fallback_y_bounds_are_manual(memory, y_range.min_y, y_range.max_y)
                }
            })
            .map(|_| {
                let button_position =
                    plot_response.transform.frame().left_top() + egui::vec2(4.0, 4.0);
                egui::Area::new(ui.make_persistent_id("score_plot_y_reset"))
                    .fixed_pos(button_position)
                    .order(egui::Order::Foreground)
                    .movable(false)
                    .enabled(ui.is_enabled())
                    .show(ui, |ui| {
                        let response = ui
                            .add(egui::Button::new("↺"))
                            .on_hover_text("Y軸を自動調整に戻す");
                        response.widget_info(|| {
                            egui::WidgetInfo::labeled(
                                egui::Role::Button,
                                ui.is_enabled(),
                                "Y軸を自動調整に戻す",
                            )
                        });
                        response
                    })
                    .inner
            });

        let reset_button_clicked = reset_button_response
            .as_ref()
            .is_some_and(egui::Response::clicked);
        let button_blocks_plot = reset_button_response
            .as_ref()
            .is_some_and(egui::Response::contains_pointer);

        if reset_button_clicked && let Some(mut memory) = PlotMemory::load(ui, plot_id) {
            memory.auto_bounds.y = true;
            memory.store(ui, plot_id);
            ui.request_repaint();
        }

        (!button_blocks_plot)
            .then(|| self.check_click(&plot_response, &boundaries, total_width))
            .flatten()
    }

    /// 棒グラフ描画
    fn show_bars(&self, plot_ui: &mut PlotUi, bars: Vec<Bar>) {
        plot_ui.bar_chart(
            BarChart::new("スコア", bars)
                .highlight(false)
                .color(BAR_BASE_COLOR) // 凡例のカラー設定
                .element_formatter(Box::new(|bar, _| {
                    format!("{}\nスコア: {}", bar.name, bar.value.to_comma_fmt(0))
                })),
        );
    }

    /// 加重標準偏差帯描画
    fn show_standard_deviation_band(&self, plot_ui: &mut PlotUi, band_polygons: &[Vec<[f64; 2]>]) {
        let band_color = egui::Color32::ORANGE.linear_multiply(0.2);

        for (index, points) in band_polygons.iter().enumerate() {
            let name = if index == 0 { "加重標準偏差" } else { "" };
            plot_ui.polygon(
                Polygon::new(name, points.clone())
                    .id(("weighted_std_band", index))
                    .fill_color(band_color)
                    .stroke(egui::Stroke::new(1.0, band_color))
                    .highlight(false)
                    .allow_hover(false),
            );
        }
    }

    /// 平均線描画
    fn show_average_line(&self, plot_ui: &mut PlotUi, mean_points: &[[f64; 2]]) {
        if mean_points.is_empty() {
            return;
        }

        plot_ui.line(
            egui_plot::Line::new("加重平均", egui_plot::PlotPoints::new(mean_points.to_vec()))
                .color(egui::Color32::ORANGE)
                .style(egui_plot::LineStyle::Dashed { length: 10.0 })
                .highlight(false)
                .allow_hover(false),
        );
    }

    /// クリック判定
    fn check_click(
        &self,
        plot_response: &PlotResponse<()>,
        boundaries: &[f64],
        width: f64,
    ) -> Option<usize> {
        if plot_response.response.clicked()
            && let Some(position) = plot_response.response.interact_pointer_pos()
        {
            let pos = plot_response.transform.value_from_position(position);
            return find_clicked_bar(pos.x, width, boundaries);
        }
        None
    }
}

fn restore_fallback_y_bounds(
    ctx: &egui::Context,
    plot_id: egui::Id,
    min_y: f64,
    max_y: f64,
    reset_bounds: bool,
) {
    let Some(mut memory) = PlotMemory::load(ctx, plot_id) else {
        return;
    };

    if !reset_bounds && !memory.auto_bounds.y {
        return;
    }

    // include_y と同じ無効なY範囲を渡し、egui_plotの従来の初期化処理で表示範囲を復帰する。
    let bounds = fallback_y_bounds(*memory.bounds(), *memory.transform().frame(), min_y, max_y);
    memory.set_bounds(bounds);
    memory.auto_bounds.x = reset_bounds || memory.auto_bounds.x;
    memory.auto_bounds.y = false;
    memory.store(ctx, plot_id);
}

fn fallback_y_bounds_are_manual(memory: &PlotMemory, min_y: f64, max_y: f64) -> bool {
    !memory.auto_bounds.y
        && memory.bounds().range_y()
            != fallback_y_transform(*memory.transform().frame(), min_y, max_y)
                .bounds()
                .range_y()
}
