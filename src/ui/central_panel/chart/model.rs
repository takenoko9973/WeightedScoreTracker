use super::{ChartSettings, WeightedAverageMode};
use crate::domain::{
    ScoreEntry, StatsPoint, WeightedStats, calculate_stats, calculate_stats_series,
};
use eframe::egui;
use egui_plot::{Bar, PlotBounds, PlotTransform};
use std::iter::zip;

const PLOT_WEIGHT_THRESHOLD: f64 = 0.1;
pub(super) const BAR_BASE_COLOR: egui::Color32 = egui::Color32::from_rgb(65, 105, 225);

pub(super) struct ChartModel {
    pub(super) bars: Vec<Bar>,
    pub(super) boundaries: Vec<f64>,
    pub(super) mean_points: Vec<[f64; 2]>,
    pub(super) band_polygons: Vec<Vec<[f64; 2]>>,
    pub(super) y_range: PlotParams,
}

impl ChartModel {
    pub(super) fn new(
        scores: &[ScoreEntry],
        decay_rate: f64,
        settings: ChartSettings,
        selected_index: Option<usize>,
    ) -> Self {
        let WeightedStats {
            mean, std, weights, ..
        } = calculate_stats(scores, decay_rate);
        let current_stats = StatsPoint { mean, std };
        let history_stats = if settings.average_mode == WeightedAverageMode::History {
            calculate_stats_series(scores, decay_rate)
        } else {
            Vec::new()
        };
        let params = calculate_plot_params(scores, &weights);

        // バーとクリック判定境界の作成
        let (bars, boundaries, centers) = create_bars(scores, &weights, selected_index);
        let mean_points = mean_line_points(
            settings.average_mode,
            &centers,
            &weights,
            current_stats,
            &history_stats,
        );
        let band_polygons = standard_deviation_band_polygons(
            settings.average_mode,
            &centers,
            &weights,
            current_stats,
            &history_stats,
            settings.show_std_band,
        );
        Self {
            bars,
            boundaries,
            mean_points,
            band_polygons,
            y_range: params,
        }
    }
}

// =================================================================
// 棒・平均線・標準偏差帯の座標
// =================================================================

fn create_bars(
    scores: &[ScoreEntry],
    weights: &[f64],
    selected_index: Option<usize>,
) -> (Vec<Bar>, Vec<f64>, Vec<f64>) {
    let mut boundaries = Vec::new(); // クリック判定用のバー範囲記録
    let mut current_x = 0.0; // 棒グラフの合計横幅記録用
    let centers = bar_centers(weights);

    let base_color = BAR_BASE_COLOR; // バーカラー

    let bars = zip(scores.iter(), weights.iter())
        .enumerate()
        .map(|(i, (entry, &weight))| {
            let width = weight; // 重みがそのまま横幅
            let height = entry.score as f64;

            let center_x = centers[i];

            let is_selected = selected_index == Some(i);
            let bar_color = if is_selected {
                base_color // 選択時は濃く
            } else {
                base_color.gamma_multiply(0.4) // 通常は薄く
            };

            let bar = Bar::new(center_x, height.max(0.0))
                .width(width)
                .name(format!("{}回目", i + 1))
                .fill(bar_color)
                .stroke(egui::Stroke::new(1.0_f32, base_color));

            boundaries.push(current_x + weight);
            current_x += width;

            bar
        })
        .collect::<Vec<Bar>>();

    (bars, boundaries, centers)
}

fn bar_centers(weights: &[f64]) -> Vec<f64> {
    let mut current_x = 0.0;

    weights
        .iter()
        .map(|&width| {
            let center_x = current_x + (width / 2.0);
            current_x += width;
            center_x
        })
        .collect()
}

fn mean_line_points(
    mode: WeightedAverageMode,
    centers: &[f64],
    widths: &[f64],
    current_stats: StatsPoint,
    history_stats: &[StatsPoint],
) -> Vec<[f64; 2]> {
    match mode {
        WeightedAverageMode::Hidden => Vec::new(),
        WeightedAverageMode::Current => {
            if widths.is_empty() {
                Vec::new()
            } else {
                let total_width = widths.iter().sum();
                vec![[0.0, current_stats.mean], [total_width, current_stats.mean]]
            }
        }
        WeightedAverageMode::History => centers
            .iter()
            .zip(history_stats)
            .map(|(&center, stats)| [center, stats.mean])
            .collect(),
    }
}

fn standard_deviation_band_polygons(
    mode: WeightedAverageMode,
    centers: &[f64],
    widths: &[f64],
    current_stats: StatsPoint,
    history_stats: &[StatsPoint],
    show_band: bool,
) -> Vec<Vec<[f64; 2]>> {
    if !show_band {
        return Vec::new();
    }

    match mode {
        WeightedAverageMode::Hidden => Vec::new(),
        WeightedAverageMode::Current => current_band_polygons(widths, current_stats),
        WeightedAverageMode::History => history_band_polygons(centers, widths, history_stats),
    }
}

fn current_band_polygons(widths: &[f64], stats: StatsPoint) -> Vec<Vec<[f64; 2]>> {
    if widths.is_empty() {
        return Vec::new();
    }

    let total_width = widths.iter().sum();
    let polygon = band_between_points(0.0, stats, total_width, stats);

    vec![polygon]
}

fn history_band_polygons(
    centers: &[f64],
    widths: &[f64],
    stats_series: &[StatsPoint],
) -> Vec<Vec<[f64; 2]>> {
    let points = centers
        .iter()
        .copied()
        .zip(stats_series.iter().copied())
        .collect::<Vec<_>>();

    match points.as_slice() {
        [] => Vec::new(),
        [(center, stats)] => {
            vec![band_around_point(
                *center,
                widths.first().copied().unwrap_or(0.0),
                *stats,
            )]
        }
        _ => points
            .windows(2)
            .map(|pair| {
                let (left_center, left_stats) = pair[0];
                let (right_center, right_stats) = pair[1];
                band_between_points(left_center, left_stats, right_center, right_stats)
            })
            .collect(),
    }
}

fn band_around_point(center: f64, width: f64, stats: StatsPoint) -> Vec<[f64; 2]> {
    let half_width = width / 2.0;
    band_between_points(center - half_width, stats, center + half_width, stats)
}

fn band_between_points(
    left_x: f64,
    left_stats: StatsPoint,
    right_x: f64,
    right_stats: StatsPoint,
) -> Vec<[f64; 2]> {
    vec![
        [left_x, left_stats.mean - left_stats.std],
        [right_x, right_stats.mean - right_stats.std],
        [right_x, right_stats.mean + right_stats.std],
        [left_x, left_stats.mean + left_stats.std],
    ]
}

// =================================================================
// Y 軸の表示範囲
// =================================================================

pub(super) struct PlotParams {
    pub(super) max_y: f64,
    pub(super) min_y: f64,
}

fn filtered_scores(scores: &[ScoreEntry], weights: &[f64], threshold: f64) -> Option<Vec<i64>> {
    let v: Vec<_> = zip(scores.iter(), weights.iter())
        .filter_map(|(entry, &w)| (w >= threshold).then_some(entry.score))
        .collect();

    (!v.is_empty()).then_some(v) // フィルターによって要素がない場合は、すべて返す
}

/// 重みに基づいて、グラフの適切な表示範囲を計算する
fn calculate_plot_params(scores: &[ScoreEntry], weights: &[f64]) -> PlotParams {
    // 重みが一定以上のスコアだけを抽出（なければ全データ）
    let relevant_scores = filtered_scores(scores, weights, PLOT_WEIGHT_THRESHOLD)
        .unwrap_or_else(|| scores.iter().map(|s| s.score).collect());

    let min_score = *relevant_scores.iter().min().unwrap_or(&0);
    let max_score = *relevant_scores.iter().max().unwrap_or(&0);

    // 余白計算
    let range = max_score.abs_diff(min_score) as f64;
    let padding = range * 0.1;
    let max_y = max_score as f64 + padding;
    let min_y = (min_score as f64 - padding).max(0.0);

    PlotParams { max_y, min_y }
}

pub(super) fn fallback_y_transform(frame: egui::Rect, min_y: f64, max_y: f64) -> PlotTransform {
    let bounds = PlotBounds::from_min_max([f64::INFINITY, min_y], [f64::NEG_INFINITY, max_y]);
    PlotTransform::new(frame, bounds, false)
}

pub(super) fn fallback_y_bounds(
    current_bounds: PlotBounds,
    frame: egui::Rect,
    min_y: f64,
    max_y: f64,
) -> PlotBounds {
    let mut bounds = current_bounds;
    bounds.set_y(fallback_y_transform(frame, min_y, max_y).bounds());
    bounds
}

// =================================================================
// クリックした棒の判定
// =================================================================

pub(super) fn find_clicked_bar(x: f64, width: f64, boundaries: &[f64]) -> Option<usize> {
    // 棒が見つからない場合と区別し、範囲外クリックでは選択を解除する。
    if !(0.0..=width).contains(&x) {
        return Some(usize::MAX);
    }

    boundaries.iter().position(|&end_x| x < end_x)
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Utc;

    fn score_entries(values: &[i64]) -> Vec<ScoreEntry> {
        values
            .iter()
            .map(|&score| ScoreEntry {
                score,
                timestamp: Utc::now(),
            })
            .collect()
    }

    fn assert_close(actual: f64, expected: f64) {
        let diff = (actual - expected).abs();
        assert!(
            diff < 1e-9,
            "expected {expected}, got {actual}, diff {diff}"
        );
    }

    #[test]
    fn chart_click_distinguishes_bars_and_outside_plot() {
        let boundaries = [0.25, 0.75, 1.75];

        assert_eq!(find_clicked_bar(0.0, 1.75, &boundaries), Some(0));
        assert_eq!(find_clicked_bar(0.25, 1.75, &boundaries), Some(1));
        assert_eq!(find_clicked_bar(1.0, 1.75, &boundaries), Some(2));
        assert_eq!(find_clicked_bar(1.75, 1.75, &boundaries), None);
        assert_eq!(find_clicked_bar(-0.1, 1.75, &boundaries), Some(usize::MAX));
        assert_eq!(find_clicked_bar(2.0, 1.75, &boundaries), Some(usize::MAX));
    }

    #[test]
    fn bar_centers_follow_cumulative_bar_widths() {
        let centers = bar_centers(&[0.25, 0.5, 1.0]);

        assert_eq!(centers, vec![0.125, 0.5, 1.25]);
    }

    #[test]
    fn fallback_y_bounds_keep_the_existing_y_initialization_and_current_x_range() {
        let frame = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(100.0, 100.0));
        let current_bounds = PlotBounds::from_min_max([10.0, 20.0], [30.0, 40.0]);

        let bounds = fallback_y_bounds(current_bounds, frame, 42.0, 42.0);

        assert_eq!(bounds.range_x(), 10.0..=30.0);
        assert_eq!(bounds.range_y(), 41.5..=42.5);
    }

    #[test]
    fn current_line_and_band_cover_the_full_bar_width() {
        let centers = bar_centers(&[0.25, 0.5, 1.0]);
        let widths = [0.25, 0.5, 1.0];
        let current_stats = StatsPoint {
            mean: 50.0,
            std: 5.0,
        };
        let line = mean_line_points(
            WeightedAverageMode::Current,
            &centers,
            &widths,
            current_stats,
            &[],
        );
        let polygons = standard_deviation_band_polygons(
            WeightedAverageMode::Current,
            &centers,
            &widths,
            current_stats,
            &[],
            true,
        );

        assert_eq!(line, vec![[0.0, 50.0], [1.75, 50.0]]);
        assert_eq!(
            polygons,
            vec![vec![[0.0, 45.0], [1.75, 45.0], [1.75, 55.0], [0.0, 55.0],]]
        );
    }

    #[test]
    fn history_band_uses_each_point_std() {
        let polygons = standard_deviation_band_polygons(
            WeightedAverageMode::History,
            &[0.5, 1.5, 2.5],
            &[1.0, 1.0, 1.0],
            StatsPoint {
                mean: 0.0,
                std: 0.0,
            },
            &[
                StatsPoint {
                    mean: 10.0,
                    std: 1.0,
                },
                StatsPoint {
                    mean: 20.0,
                    std: 2.0,
                },
                StatsPoint {
                    mean: 30.0,
                    std: 3.0,
                },
            ],
            true,
        );

        assert_eq!(polygons.len(), 2);
        assert_eq!(
            polygons[0],
            vec![[0.5, 9.0], [1.5, 18.0], [1.5, 22.0], [0.5, 11.0],]
        );
        assert_eq!(
            polygons[1],
            vec![[1.5, 18.0], [2.5, 27.0], [2.5, 33.0], [1.5, 22.0],]
        );
    }

    #[test]
    fn chart_helpers_are_safe_for_empty_and_single_point_inputs() {
        let empty_centers = bar_centers(&[]);
        let empty_line = mean_line_points(
            WeightedAverageMode::History,
            &empty_centers,
            &[],
            StatsPoint {
                mean: 0.0,
                std: 0.0,
            },
            &[],
        );
        let empty_band = standard_deviation_band_polygons(
            WeightedAverageMode::History,
            &empty_centers,
            &[],
            StatsPoint {
                mean: 0.0,
                std: 0.0,
            },
            &[],
            true,
        );
        let empty_current_line = mean_line_points(
            WeightedAverageMode::Current,
            &empty_centers,
            &[],
            StatsPoint {
                mean: 0.0,
                std: 0.0,
            },
            &[],
        );
        let empty_current_band = standard_deviation_band_polygons(
            WeightedAverageMode::Current,
            &empty_centers,
            &[],
            StatsPoint {
                mean: 0.0,
                std: 0.0,
            },
            &[],
            true,
        );

        assert!(empty_line.is_empty());
        assert!(empty_band.is_empty());
        assert!(empty_current_line.is_empty());
        assert!(empty_current_band.is_empty());

        let one_center = bar_centers(&[1.0]);
        let one_line = mean_line_points(
            WeightedAverageMode::History,
            &one_center,
            &[1.0],
            StatsPoint {
                mean: 42.0,
                std: 3.0,
            },
            &[StatsPoint {
                mean: 42.0,
                std: 3.0,
            }],
        );
        let one_band = standard_deviation_band_polygons(
            WeightedAverageMode::History,
            &one_center,
            &[1.0],
            StatsPoint {
                mean: 42.0,
                std: 3.0,
            },
            &[StatsPoint {
                mean: 42.0,
                std: 3.0,
            }],
            true,
        );
        let one_current_line = mean_line_points(
            WeightedAverageMode::Current,
            &one_center,
            &[1.0],
            StatsPoint {
                mean: 42.0,
                std: 3.0,
            },
            &[],
        );
        let one_current_band = standard_deviation_band_polygons(
            WeightedAverageMode::Current,
            &one_center,
            &[1.0],
            StatsPoint {
                mean: 42.0,
                std: 3.0,
            },
            &[],
            true,
        );

        assert_eq!(one_line, vec![[0.5, 42.0]]);
        assert_eq!(one_band.len(), 1);
        assert_eq!(
            one_band[0],
            vec![[0.0, 39.0], [1.0, 39.0], [1.0, 45.0], [0.0, 45.0]]
        );
        assert!(one_band[0].iter().flatten().all(|value| value.is_finite()));
        assert_eq!(one_current_line, vec![[0.0, 42.0], [1.0, 42.0]]);
        assert_eq!(one_current_band, one_band);
    }

    #[test]
    fn calculate_plot_params_uses_only_scores_above_weight_threshold() {
        // 重み閾値以上のスコアのみを使って表示範囲が計算されることを確認する。
        let scores = score_entries(&[10, 100, 20]);
        let weights = vec![0.05, 0.2, 1.0];

        let params = calculate_plot_params(&scores, &weights);
        assert_close(params.min_y, 12.0);
        assert_close(params.max_y, 108.0);
    }

    #[test]
    fn calculate_plot_params_falls_back_to_all_scores_when_filtered_empty() {
        // 閾値フィルタ後に対象が空の場合は全スコアで表示範囲を再計算することを確認する。
        let scores = score_entries(&[10, 30]);
        let weights = vec![0.01, 0.02];

        let params = calculate_plot_params(&scores, &weights);
        assert_close(params.min_y, 8.0);
        assert_close(params.max_y, 32.0);
    }

    #[test]
    fn calculate_plot_params_supports_the_full_i64_range() {
        let scores = score_entries(&[i64::MIN, i64::MAX]);

        let params = calculate_plot_params(&scores, &[1.0, 1.0]);

        assert_eq!(params.min_y, 0.0);
        assert_eq!(params.max_y, i64::MAX as f64 * 1.2);
    }

    #[test]
    fn calculate_plot_params_clamps_min_y_to_zero() {
        // 表示範囲の下限が負値にならないよう 0.0 にクランプされることを確認する。
        let scores = score_entries(&[0, 5]);
        let weights = vec![1.0, 1.0];

        let params = calculate_plot_params(&scores, &weights);
        assert_close(params.min_y, 0.0);
        assert_close(params.max_y, 5.5);
    }
}
