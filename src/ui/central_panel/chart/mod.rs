mod cache;
mod model;

pub(super) use self::cache::CachedItemChartData;
use self::model::PlotParams;
use self::model::{
    BAR_BASE_COLOR, BandPoints, BarClick, ChartModel, fallback_y_bounds, fallback_y_transform,
    find_clicked_bar,
};
use crate::domain::{ScoreEntry, StatsPoint, WeightedStats};
use crate::ui::format::CommaDisplay;
use eframe::egui;
use egui_plot::{
    Bar, BarChart, Corner, FilledArea, Legend, Plot, PlotMemory, PlotResponse, PlotUi,
};
use serde::{Deserialize, Serialize};

// =================================================================
// 加重平均の表示モードと標準偏差帯の設定
// =================================================================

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

// =================================================================
// グラフ描画と履歴行の選択
// =================================================================

pub(super) struct ChartViewProps<'a> {
    pub(super) scores: &'a [ScoreEntry],
    pub(super) stats: &'a WeightedStats,
    pub(super) plot_params: &'a PlotParams,
    pub(super) stats_series: &'a [StatsPoint],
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

    // =================================================================
    // グラフの表示とクリックから履歴行への連動
    // =================================================================

    pub(super) fn show(&self, ui: &mut egui::Ui, props: ChartViewProps<'_>) {
        let model = ChartModel::new(
            props.scores,
            props.stats,
            props.stats_series,
            props.settings,
            *props.selected_index,
        );
        let bar_click = self.draw_plot(ui, model, props.plot_params, props.reset_bounds);

        if let Some(bar_click) = bar_click {
            let selection = match bar_click {
                BarClick::Select(index) => Some(index),
                BarClick::ClearSelection => None,
            };
            *props.selected_index = selection;
            *props.scroll_req_index = selection;
        }
    }

    fn check_click(
        &self,
        plot_response: &PlotResponse<()>,
        boundaries: &[f64],
        width: f64,
    ) -> Option<BarClick> {
        if plot_response.response.clicked()
            && let Some(position) = plot_response.response.interact_pointer_pos()
        {
            let pos = plot_response.transform.value_from_position(position);
            return find_clicked_bar(pos.x, width, boundaries);
        }
        None
    }

    // =================================================================
    // グラフの描画と Y 軸リセット操作
    // =================================================================

    fn draw_plot(
        &self,
        ui: &mut egui::Ui,
        model: ChartModel,
        y_range: &PlotParams,
        reset_bounds: bool,
    ) -> Option<BarClick> {
        let ChartModel {
            bars,
            boundaries,
            mean_points,
            band_points,
        } = model;
        // 入力欄と履歴を下に表示するため、パネルの残り高さの 60% をグラフに割り当てる。
        let plot_height = ui.available_height() * 0.6;
        let plot_id = ui.make_persistent_id("score_plot");
        let uses_default_y_bounds = y_range.min_y < y_range.max_y;

        if !uses_default_y_bounds {
            restore_fallback_y_bounds(ui, plot_id, y_range.min_y, y_range.max_y, reset_bounds);
        }

        let mut plot = Plot::new("score_plot")
            .id(plot_id)
            .height(plot_height)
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
            plot = plot.default_y_bounds(y_range.min_y, y_range.max_y);
        } else {
            // 主に空履歴で、Y 軸の上下限に有効な幅がない場合は default_y_bounds を使えない。
            plot = plot.include_y(y_range.max_y).include_y(y_range.min_y);
        }

        let total_width = bars.iter().map(|bar| bar.bar_width).sum();
        let plot_response = plot.show(ui, |plot_ui| {
            if reset_bounds && uses_default_y_bounds {
                plot_ui.set_auto_bounds(egui::Vec2b::new(true, true));
            }
            if let Some(points) = band_points {
                self.show_standard_deviation_band(plot_ui, &points);
            }
            self.show_bars(plot_ui, bars);
            self.show_average_line(plot_ui, mean_points);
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

    // =================================================================
    // 棒・加重平均線・標準偏差帯の描画
    // =================================================================

    fn show_standard_deviation_band(&self, plot_ui: &mut PlotUi, points: &BandPoints) {
        let band_color = egui::Color32::ORANGE.linear_multiply(0.2);

        plot_ui.add(
            FilledArea::new("加重標準偏差", &points.xs, &points.lower, &points.upper)
                .id(("weighted_std_band", 0usize))
                .fill_color(band_color)
                .stroke(egui::Stroke::new(1.0, band_color))
                .allow_hover(false),
        );
    }

    fn show_bars(&self, plot_ui: &mut PlotUi, bars: Vec<Bar>) {
        plot_ui.bar_chart(
            BarChart::new("スコア", bars)
                .highlight(false)
                .color(BAR_BASE_COLOR)
                .element_formatter(Box::new(|bar, _| {
                    format!("{}\nスコア: {}", bar.name, bar.value.to_comma_fmt(0))
                })),
        );
    }

    fn show_average_line(&self, plot_ui: &mut PlotUi, mean_points: Vec<[f64; 2]>) {
        if mean_points.is_empty() {
            return;
        }

        plot_ui.line(
            egui_plot::Line::new("加重平均", egui_plot::PlotPoints::new(mean_points))
                .color(egui::Color32::ORANGE)
                .style(egui_plot::LineStyle::Dashed { length: 10.0 })
                .highlight(false)
                .allow_hover(false),
        );
    }
}

// =================================================================
// Y 軸の上下限に有効な幅がない場合の表示範囲の復帰
// =================================================================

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

    // Y 軸を初期表示と同じ範囲に戻し、X 軸の表示範囲を保つ。
    let bounds = fallback_y_bounds(*memory.bounds(), *memory.transform().frame(), min_y, max_y);
    memory.set_bounds(bounds);
    memory.auto_bounds.x |= reset_bounds;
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
