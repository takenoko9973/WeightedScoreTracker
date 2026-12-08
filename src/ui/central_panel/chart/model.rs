use super::{ChartSettings, WeightedAverageMode};
use crate::domain::{ScoreEntry, StatsPoint, WeightedStats};
use eframe::egui;
use egui_plot::{Bar, PlotBounds, PlotTransform};
use std::iter::zip;

const PLOT_WEIGHT_THRESHOLD: f64 = 0.1;
pub(super) const BAR_BASE_COLOR: egui::Color32 = egui::Color32::from_rgb(65, 105, 225);

pub(super) struct ChartModel {
    pub(super) bars: Vec<Bar>,
    pub(super) boundaries: Vec<f64>,
    pub(super) mean_points: Vec<[f64; 2]>,
    pub(super) band_points: Option<BandPoints>,
}

impl ChartModel {
    pub(super) fn new(
        scores: &[ScoreEntry],
        stats: &WeightedStats,
        history_stats: &[StatsPoint],
        settings: ChartSettings,
        selected_index: Option<usize>,
    ) -> Self {
        let weights = &stats.weights;
        let current_stats = StatsPoint {
            mean: stats.mean,
            std: stats.std,
        };

        let (bars, boundaries, centers) = create_bars(scores, weights, selected_index);
        let mean_points = mean_line_points(
            settings.average_mode,
            &centers,
            weights,
            current_stats,
            history_stats,
        );
        let band_points = standard_deviation_band_points(
            settings.average_mode,
            &centers,
            weights,
            current_stats,
            history_stats,
            settings.show_std_band,
        );
        Self {
            bars,
            boundaries,
            mean_points,
            band_points,
        }
    }
}

// =================================================================
// 重み付きの棒とクリック境界の座標
// =================================================================

fn create_bars(
    scores: &[ScoreEntry],
    weights: &[f64],
    selected_index: Option<usize>,
) -> (Vec<Bar>, Vec<f64>, Vec<f64>) {
    // 重みを棒の幅に使い、同じ累積座標から棒の中心とクリック境界を求める。
    let mut boundaries = Vec::new();
    let mut current_x = 0.0;
    let centers = bar_centers(weights);

    let base_color = BAR_BASE_COLOR;

    let bars = zip(scores.iter(), weights.iter())
        .enumerate()
        .map(|(i, (entry, &weight))| {
            let width = weight;
            let height = entry.score as f64;

            let center_x = centers[i];

            let is_selected = selected_index == Some(i);
            let bar_color = if is_selected {
                base_color
            } else {
                base_color.gamma_multiply(0.4)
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

// =================================================================
// 加重平均線と標準偏差帯の座標
// =================================================================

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

#[cfg_attr(test, derive(Debug, PartialEq))]
pub(super) struct BandPoints {
    pub(super) xs: Vec<f64>,
    pub(super) lower: Vec<f64>,
    pub(super) upper: Vec<f64>,
}

impl BandPoints {
    fn new(points: impl ExactSizeIterator<Item = (f64, StatsPoint)>) -> Self {
        let mut xs = Vec::with_capacity(points.len());
        let mut lower = Vec::with_capacity(points.len());
        let mut upper = Vec::with_capacity(points.len());
        for (x, stats) in points {
            xs.push(x);
            lower.push(stats.mean - stats.std);
            upper.push(stats.mean + stats.std);
        }
        Self { xs, lower, upper }
    }
}

fn standard_deviation_band_points(
    mode: WeightedAverageMode,
    centers: &[f64],
    widths: &[f64],
    current_stats: StatsPoint,
    history_stats: &[StatsPoint],
    show_band: bool,
) -> Option<BandPoints> {
    if !show_band || widths.is_empty() {
        return None;
    }

    match mode {
        WeightedAverageMode::Hidden => None,
        WeightedAverageMode::Current => {
            let total_width = widths.iter().sum();
            Some(BandPoints::new(
                [(0.0, current_stats), (total_width, current_stats)].into_iter(),
            ))
        }
        WeightedAverageMode::History => {
            let points = centers.iter().copied().zip(history_stats.iter().copied());
            match points.len() {
                0 => None,
                1 => {
                    // 履歴が 1 件でも帯に幅が出るよう、棒の両端に同じ統計値を置く。
                    let center = centers[0];
                    let half_width = widths[0] / 2.0;
                    let stats = history_stats[0];
                    Some(BandPoints::new(
                        [(center - half_width, stats), (center + half_width, stats)].into_iter(),
                    ))
                }
                _ => Some(BandPoints::new(points)),
            }
        }
    }
}

// =================================================================
// Y 軸の表示範囲
// =================================================================

pub(in crate::ui::central_panel) struct PlotParams {
    pub(super) max_y: f64,
    pub(super) min_y: f64,
}

pub(in crate::ui::central_panel) fn calculate_plot_params(
    scores: &[ScoreEntry],
    weights: &[f64],
) -> PlotParams {
    let first_score = scores.first().map_or(0, |entry| entry.score);
    let (mut min_all, mut max_all) = (first_score, first_score);
    let mut weighted_bounds: Option<(i64, i64)> = None;

    for (index, entry) in scores.iter().enumerate() {
        let score = entry.score;
        min_all = min_all.min(score);
        max_all = max_all.max(score);
        if weights
            .get(index)
            .is_some_and(|&weight| weight >= PLOT_WEIGHT_THRESHOLD)
        {
            let (min, max) = weighted_bounds.get_or_insert((score, score));
            *min = (*min).min(score);
            *max = (*max).max(score);
        }
    }
    // 重みの小さい過去のスコアが表示範囲を広げないよう、閾値以上があればその範囲を使う。
    let (min_score, max_score) = weighted_bounds.unwrap_or((min_all, max_all));

    let range = max_score.abs_diff(min_score) as f64;
    let padding = range * 0.1;
    let max_y = max_score as f64 + padding;
    let min_y = (min_score as f64 - padding).max(0.0);

    if !scores.is_empty() && min_y == max_y {
        let (min_y, max_y) = expanded_y_bounds(min_y);
        return PlotParams { max_y, min_y };
    }

    PlotParams { max_y, min_y }
}

fn expanded_y_bounds(center: f64) -> (f64, f64) {
    let min_y = center - 0.5;
    let max_y = center + 0.5;
    if min_y < center && center < max_y {
        return (min_y, max_y);
    }

    // 大きなスコアでは固定の半幅が丸めで消えるため、中心値に比例する幅を取る。
    let half_width = center.abs() * 1e-6;
    (center - half_width, center + half_width)
}

pub(super) fn fallback_y_transform(frame: egui::Rect, min_y: f64, max_y: f64) -> PlotTransform {
    let (min_y, max_y) = if min_y >= max_y {
        expanded_y_bounds(min_y.midpoint(max_y))
    } else {
        (min_y, max_y)
    };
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum BarClick {
    Select(usize),
    ClearSelection,
}

pub(super) fn find_clicked_bar(x: f64, width: f64, boundaries: &[f64]) -> Option<BarClick> {
    if !(0.0..=width).contains(&x) {
        return Some(BarClick::ClearSelection);
    }

    boundaries
        .iter()
        .position(|&end_x| x < end_x)
        .map(BarClick::Select)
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

    // =================================================================
    // 棒の位置とクリック判定
    // =================================================================

    #[test]
    fn bar_centers_follow_cumulative_bar_widths() {
        let centers = bar_centers(&[0.25, 0.5, 1.0]);

        assert_eq!(centers, vec![0.125, 0.5, 1.25]);
    }

    #[test]
    fn chart_click_distinguishes_bars_and_outside_plot() {
        let boundaries = [0.25, 0.75, 1.75];

        assert_eq!(
            find_clicked_bar(0.0, 1.75, &boundaries),
            Some(BarClick::Select(0))
        );
        assert_eq!(
            find_clicked_bar(0.25, 1.75, &boundaries),
            Some(BarClick::Select(1))
        );
        assert_eq!(
            find_clicked_bar(1.0, 1.75, &boundaries),
            Some(BarClick::Select(2))
        );
        assert_eq!(find_clicked_bar(1.75, 1.75, &boundaries), None);
        assert_eq!(
            find_clicked_bar(-0.1, 1.75, &boundaries),
            Some(BarClick::ClearSelection)
        );
        assert_eq!(
            find_clicked_bar(2.0, 1.75, &boundaries),
            Some(BarClick::ClearSelection)
        );
    }

    // =================================================================
    // 加重平均線と標準偏差帯の座標
    // =================================================================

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
        let band = standard_deviation_band_points(
            WeightedAverageMode::Current,
            &centers,
            &widths,
            current_stats,
            &[],
            true,
        );

        assert_eq!(line, vec![[0.0, 50.0], [1.75, 50.0]]);
        let band = band.unwrap();
        assert_eq!(band.xs, [0.0, 1.75]);
        assert_eq!(band.lower, [45.0, 45.0]);
        assert_eq!(band.upper, [55.0, 55.0]);
    }

    #[test]
    fn history_band_uses_each_point_std() {
        let band = standard_deviation_band_points(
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

        let band = band.unwrap();
        assert_eq!(band.xs, [0.5, 1.5, 2.5]);
        assert_eq!(band.lower, [9.0, 18.0, 27.0]);
        assert_eq!(band.upper, [11.0, 22.0, 33.0]);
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
        let empty_band = standard_deviation_band_points(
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
        let empty_current_band = standard_deviation_band_points(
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
        assert!(empty_band.is_none());
        assert!(empty_current_line.is_empty());
        assert!(empty_current_band.is_none());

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
        let one_band = standard_deviation_band_points(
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
        let one_current_band = standard_deviation_band_points(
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
        let one_band = one_band.unwrap();
        assert_eq!(one_band.xs, [0.0, 1.0]);
        assert_eq!(one_band.lower, [39.0, 39.0]);
        assert_eq!(one_band.upper, [45.0, 45.0]);
        assert_eq!(one_current_line, vec![[0.0, 42.0], [1.0, 42.0]]);
        assert_eq!(one_current_band, Some(one_band));
    }

    // =================================================================
    // Y 軸の初期範囲と既定の範囲への復帰
    // =================================================================

    #[test]
    fn calculate_plot_params_uses_only_scores_above_weight_threshold() {
        let scores = score_entries(&[10, 100, 20]);
        let weights = vec![0.05, 0.2, 1.0];

        let params = calculate_plot_params(&scores, &weights);
        assert_close(params.min_y, 12.0);
        assert_close(params.max_y, 108.0);
    }

    #[test]
    fn calculate_plot_params_falls_back_to_all_scores_when_filtered_empty() {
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
        let scores = score_entries(&[0, 5]);
        let weights = vec![1.0, 1.0];

        let params = calculate_plot_params(&scores, &weights);
        assert_close(params.min_y, 0.0);
        assert_close(params.max_y, 5.5);
    }

    #[test]
    fn single_large_scores_have_valid_y_bounds() {
        let frame = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(100.0, 100.0));
        for score in [1_i64 << 53, i64::MAX] {
            let center = score as f64;
            let params = calculate_plot_params(&score_entries(&[score]), &[1.0]);
            assert!(params.min_y.is_finite() && params.max_y.is_finite());
            assert!(params.min_y < params.max_y);
            assert!((params.min_y..=params.max_y).contains(&center));

            let transform = fallback_y_transform(frame, center, center);
            assert!(transform.bounds().is_valid());
            assert!(transform.bounds().range_y().contains(&center));
        }
    }

    #[test]
    fn fallback_y_bounds_keep_the_existing_y_initialization_and_current_x_range() {
        let frame = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(100.0, 100.0));
        let current_bounds = PlotBounds::from_min_max([10.0, 20.0], [30.0, 40.0]);

        let bounds = fallback_y_bounds(current_bounds, frame, 42.0, 42.0);

        assert_eq!(bounds.range_x(), 10.0..=30.0);
        assert_eq!(bounds.range_y(), 41.5..=42.5);
    }
}
