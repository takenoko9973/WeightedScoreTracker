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
use egui_plot::{Bar, BarChart, FilledArea, Plot, PlotMemory, PlotResponse, PlotUi};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

// ウィンドウが低い場合でもグラフ領域が潰れないように確保する最小高さ。
const PLOT_MIN_HEIGHT: f32 = 120.0;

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
    pub(super) bottom_space: f32,
    pub(super) below_plot_legend: Option<&'a ChartLegend>,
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
        let bar_click = self.draw_plot(
            ui,
            model,
            props.plot_params,
            props.below_plot_legend,
            props.reset_bounds,
            props.bottom_space,
        );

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
        below_plot_legend: Option<&ChartLegend>,
        reset_bounds: bool,
        bottom_space: f32,
    ) -> Option<BarClick> {
        let ChartModel {
            bars,
            boundaries,
            mean_points,
            band_points,
        } = model;
        let legend_height = below_plot_legend.map_or(0.0, |legend| {
            // 凡例行の直前に加える余白と、凡例行自体の直後に入る縦間隔のみを加算する。
            legend.size().y + 2.0 * ui.spacing().item_spacing.y
        });
        let plot_height = Self::plot_height(ui.available_height(), legend_height, bottom_space);
        let plot_id = ui.make_persistent_id("score_plot");
        let uses_default_y_bounds = y_range.min_y < y_range.max_y;

        if !uses_default_y_bounds {
            restore_fallback_y_bounds(ui, plot_id, y_range.min_y, y_range.max_y, reset_bounds);
        }

        let mut plot = Plot::new("score_plot")
            .id(plot_id)
            .height(plot_height)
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
        if let Some(legend) = below_plot_legend {
            ui.add_space(ui.spacing().item_spacing.y);
            ui.horizontal(|ui| legend.show_right_aligned(ui));
        }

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

    fn plot_height(available_height: f32, legend_height: f32, bottom_space: f32) -> f32 {
        (available_height - legend_height - bottom_space).max(PLOT_MIN_HEIGHT)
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
// 凡例の寸法と描画
// =================================================================

pub(super) struct ChartLegend {
    entries: [Option<(Arc<egui::Galley>, LegendSwatch)>; 3],
    frame: egui::Frame,
    content_size: egui::Vec2,
}

impl ChartLegend {
    // 色見本と破線で同じ描画領域を確保する。
    const SWATCH_SIZE: egui::Vec2 = egui::vec2(14.0, 10.0);

    pub(super) fn new(ui: &egui::Ui, settings: ChartSettings) -> Self {
        let font = egui::TextStyle::Body.resolve(ui.style());
        let entries = legend_entries(settings).map(|entry| {
            entry.map(|(label, swatch)| {
                let galley = ui.painter().layout_no_wrap(
                    label.to_owned(),
                    font.clone(),
                    egui::Color32::PLACEHOLDER,
                );
                (galley, swatch)
            })
        });
        let spacing = ui.spacing();
        let mut content_size = egui::vec2(0.0, spacing.interact_size.y.max(Self::SWATCH_SIZE.y));
        for (label, _) in entries.iter().flatten() {
            // 各ラベルの丸め切り上げで幅を超過しないよう切り上げて合算する。
            content_size.x +=
                Self::SWATCH_SIZE.x + label.size().x.ceil() + 2.0 * spacing.item_spacing.x;
            content_size.y = content_size.y.max(label.size().y);
        }
        // 末尾のラベルの後ろには項目間隔が入らない。
        content_size.x -= spacing.item_spacing.x;
        let frame = egui::Frame::NONE
            .fill(ui.visuals().faint_bg_color)
            .stroke(ui.visuals().widgets.noninteractive.bg_stroke)
            .corner_radius(4.0)
            .inner_margin(egui::Margin::symmetric(8, 3));

        Self {
            entries,
            frame,
            content_size,
        }
    }

    pub(super) fn size(&self) -> egui::Vec2 {
        self.content_size + self.frame.total_margin().sum()
    }

    pub(super) fn show_right_aligned(&self, ui: &mut egui::Ui) {
        ui.add_space((ui.available_width() - self.size().x).max(0.0));
        self.frame.show(ui, |ui| {
            ui.allocate_ui_with_layout(
                self.content_size,
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                    for (label, swatch) in self.entries.iter().flatten() {
                        let (rect, _) =
                            ui.allocate_exact_size(Self::SWATCH_SIZE, egui::Sense::hover());
                        swatch.paint(ui.painter(), rect);
                        ui.label(Arc::clone(label));
                    }
                },
            );
        });
    }
}

enum LegendSwatch {
    Square {
        fill: egui::Color32,
        border: egui::Color32,
    },
    DashedLine,
}

impl LegendSwatch {
    fn paint(&self, painter: &egui::Painter, rect: egui::Rect) {
        match *self {
            Self::Square { fill, border } => {
                let square =
                    egui::Rect::from_center_size(rect.center(), egui::Vec2::splat(rect.height()));
                painter.rect(
                    square,
                    0.0,
                    fill,
                    egui::Stroke::new(1.0, border),
                    egui::StrokeKind::Inside,
                );
            }
            Self::DashedLine => {
                let center_y = rect.center().y;
                let stroke = egui::Stroke::new(1.0, egui::Color32::ORANGE);
                for x in [rect.left(), rect.right() - 5.0] {
                    painter.line_segment(
                        [egui::pos2(x, center_y), egui::pos2(x + 5.0, center_y)],
                        stroke,
                    );
                }
            }
        }
    }
}

fn legend_entries(settings: ChartSettings) -> [Option<(&'static str, LegendSwatch)>; 3] {
    let show_average = settings.average_mode != WeightedAverageMode::Hidden;
    let show_std_band = show_average && settings.show_std_band;
    let orange = egui::Color32::ORANGE;
    [
        Some((
            "スコア",
            LegendSwatch::Square {
                fill: BAR_BASE_COLOR.gamma_multiply(0.4),
                border: BAR_BASE_COLOR,
            },
        )),
        show_average.then_some(("加重平均", LegendSwatch::DashedLine)),
        show_std_band.then_some((
            "加重標準偏差",
            LegendSwatch::Square {
                fill: orange.linear_multiply(0.2),
                border: orange.linear_multiply(0.6),
            },
        )),
    ]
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legend_entries_follow_chart_settings_without_history() {
        use WeightedAverageMode::{Current, Hidden, History};

        let score_only = &["スコア"][..];
        let with_average = &["スコア", "加重平均"][..];
        let with_band = &["スコア", "加重平均", "加重標準偏差"][..];
        for (average_mode, show_std_band, expected) in [
            (Hidden, false, score_only),
            (Hidden, true, score_only),
            (Current, false, with_average),
            (Current, true, with_band),
            (History, false, with_average),
            (History, true, with_band),
        ] {
            let settings = ChartSettings {
                average_mode,
                show_std_band,
            };
            let labels: Vec<_> = legend_entries(settings)
                .into_iter()
                .flatten()
                .map(|(label, _)| label)
                .collect();
            assert_eq!(labels, expected, "{settings:?}");
        }
    }

    #[test]
    fn plot_height_grows_with_available_height_and_respects_the_minimum() {
        let height = WeightedScoreChart::plot_height(500.0, 30.0, 150.0);
        let taller_height = WeightedScoreChart::plot_height(600.0, 30.0, 150.0);

        assert_eq!(height, 320.0);
        assert_eq!(WeightedScoreChart::plot_height(500.0, 0.0, 150.0), 350.0);
        assert_eq!(taller_height - height, 100.0);
        assert_eq!(
            WeightedScoreChart::plot_height(200.0, 30.0, 150.0),
            PLOT_MIN_HEIGHT
        );
    }
}
