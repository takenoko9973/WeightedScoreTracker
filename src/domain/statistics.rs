use super::ScoreEntry;

pub struct WeightedStats {
    pub mean: f64,
    pub std: f64,
    pub count: usize,
    pub weights: Vec<f64>,
}

// =================================================================
// 現在の加重平均と加重標準偏差
// =================================================================

pub fn calculate_stats(scores: &[ScoreEntry], decay_rate: f64) -> WeightedStats {
    if scores.is_empty() {
        return WeightedStats {
            mean: 0.0,
            std: 0.0,
            count: 0,
            weights: Vec::new(),
        };
    }

    let count = scores.len();
    let weights = generate_weight(decay_rate, count);
    let base = scores[count - 1].score;
    let offsets: Vec<_> = scores.iter().map(|s| score_offset(s.score, base)).collect();

    let weight_sum = weights.iter().sum();
    let mean_offset = weighted_mean(&offsets, &weights, weight_sum);
    let std = weighted_std(&offsets, &weights, weight_sum, mean_offset);

    WeightedStats {
        mean: mean_from_offset(base, mean_offset),
        std,
        count,
        weights,
    }
}

fn score_offset(score: i64, base: i64) -> f64 {
    // f64 に変換する前に差を取り、大きな整数同士の小さな差を保持する。
    (i128::from(score) - i128::from(base)) as f64
}

fn mean_from_offset(base: i64, mean_offset: f64) -> f64 {
    let rounded_base = base as f64;
    // 基準値の丸めで失った分も足してから、絶対値の平均を丸める。
    let rounding_residual = (i128::from(base) - rounded_base as i128) as f64;
    rounded_base + (mean_offset + rounding_residual)
}

fn generate_weight(decay_rate: f64, n: usize) -> Vec<f64> {
    // 最新のスコアを重み 1 とし、古いスコアほど減衰を重ねる。
    (0..n)
        .map(|i| decay_rate.powi(i as i32))
        .rev()
        .collect::<Vec<_>>()
}

fn weighted_mean(values: &[f64], weights: &[f64], weight_sum: f64) -> f64 {
    assert_eq!(values.len(), weights.len());

    values.iter().zip(weights).map(|(x, w)| x * w).sum::<f64>() / weight_sum
}

fn weighted_std(values: &[f64], weights: &[f64], weight_sum: f64, mean: f64) -> f64 {
    assert_eq!(values.len(), weights.len());

    // 大きなスコアの差も保持できるよう、平均からの偏差を先に求める。
    let squared_deviation_sum = values
        .iter()
        .zip(weights)
        .map(|(x, w)| w * (x - mean).powi(2))
        .sum::<f64>();
    (squared_deviation_sum / weight_sum).sqrt()
}

// =================================================================
// 履歴の各時点における加重平均と加重標準偏差
// =================================================================

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StatsPoint {
    pub mean: f64,
    pub std: f64,
}

pub fn calculate_stats_series(scores: &[ScoreEntry], decay_rate: f64) -> Vec<StatsPoint> {
    let mut series = Vec::with_capacity(scores.len());
    let mut weight_sum = 0.0;
    let mut previous_score = 0;
    let mut mean_offset = 0.0;
    let mut weighted_m2 = 0.0;

    for entry in scores {
        let previous_weight_sum = weight_sum * decay_rate;
        let new_weight_sum = previous_weight_sum + 1.0;
        let previous_weight_fraction = previous_weight_sum / new_weight_sum;
        // 最新スコアを基準にすると、過去の大きなスコアが減衰しても最新値の精度を保てる。
        let previous_offset = score_offset(previous_score, entry.score) + mean_offset;
        mean_offset = previous_offset * previous_weight_fraction;
        weighted_m2 = weighted_m2 * decay_rate + previous_offset.powi(2) * previous_weight_fraction;

        previous_score = entry.score;
        weight_sum = new_weight_sum;
        // 重み付き偏差平方和を直接更新するため、分散の差し引きによる負値を生じさせない。
        let variance = weighted_m2 / weight_sum;
        series.push(StatsPoint {
            mean: mean_from_offset(entry.score, mean_offset),
            std: variance.sqrt(),
        });
    }

    series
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
    // 現在の加重統計と大きなスコアの精度
    // =================================================================

    #[test]
    fn calculate_stats_returns_default_for_empty_scores() {
        let WeightedStats {
            mean,
            std,
            count,
            weights,
        } = calculate_stats(&[], 0.9);
        assert_eq!(mean, 0.0);
        assert_eq!(std, 0.0);
        assert_eq!(count, 0);
        assert!(weights.is_empty());
    }

    #[test]
    fn calculate_stats_generates_decay_weights_and_statistics() {
        let scores = score_entries(&[10, 20, 30]);
        let WeightedStats {
            mean,
            std,
            count,
            weights,
        } = calculate_stats(&scores, 0.5);

        assert_eq!(count, 3);
        assert_eq!(weights, vec![0.25, 0.5, 1.0]);
        assert_close(mean, 24.285714285714285);
        assert_close(std, 7.284313590846315);
    }

    #[test]
    fn calculate_stats_retains_small_deviations_between_large_scores() {
        let scores = score_entries(&[999_999_999_998, 1_000_000_000_002]);

        let stats = calculate_stats(&scores, 1.0);

        assert_eq!(stats.mean, 1_000_000_000_000.0);
        assert_eq!(stats.std, 2.0);
    }

    #[test]
    fn weighted_mean_returns_expected_value() {
        let values = [10.0, 20.0, 30.0];
        let weights = [1.0, 2.0, 1.0];
        let mean = weighted_mean(&values, &weights, 4.0);
        assert_close(mean, 20.0);
    }

    #[test]
    fn weighted_std_returns_expected_value() {
        let values = [1.0, 3.0];
        let weights = [1.0, 3.0];
        let std = weighted_std(&values, &weights, 4.0, 2.5);
        assert_close(std, 0.8660254037844386);
    }

    #[test]
    #[should_panic]
    fn weighted_mean_panics_on_length_mismatch() {
        let values = [1.0, 2.0];
        let weights = [1.0];
        let _ = weighted_mean(&values, &weights, 1.0);
    }

    // =================================================================
    // 履歴の加重統計と各時点での現在値との一致
    // =================================================================

    #[test]
    fn calculate_stats_series_returns_empty_for_empty_scores() {
        let series = calculate_stats_series(&[], 0.9);

        assert!(series.is_empty());
    }

    #[test]
    fn calculate_stats_series_returns_score_and_zero_std_for_one_score() {
        let scores = score_entries(&[42]);

        let series = calculate_stats_series(&scores, 0.9);

        assert_eq!(
            series,
            vec![StatsPoint {
                mean: 42.0,
                std: 0.0
            }]
        );
    }

    #[test]
    fn calculate_stats_series_is_independent_for_each_prefix() {
        let prefix_scores = score_entries(&[10, 20]);
        let scores_with_suffix = score_entries(&[10, 20, 100]);

        let prefix_series = calculate_stats_series(&prefix_scores, 0.5);
        let series_with_suffix = calculate_stats_series(&scores_with_suffix, 0.5);

        for (prefix_point, full_point) in prefix_series.iter().zip(&series_with_suffix) {
            assert_close(prefix_point.mean, full_point.mean);
            assert_close(prefix_point.std, full_point.std);
            assert!(prefix_point.mean.is_finite());
            assert!(prefix_point.std.is_finite());
        }
    }

    #[test]
    fn calculate_stats_series_final_point_matches_calculate_stats() {
        let scores = score_entries(&[10, 20, 30]);
        let decay_rate = 0.5;

        let series = calculate_stats_series(&scores, decay_rate);
        let WeightedStats { mean, std, .. } = calculate_stats(&scores, decay_rate);
        let final_point = series.last().expect("複数スコアの系列には最終点がある");

        assert_close(final_point.mean, mean);
        assert_close(final_point.std, std);
    }

    #[test]
    fn adjacent_scores_above_f64_integer_precision_have_nonzero_std() {
        let scores = score_entries(&[1_i64 << 53, (1_i64 << 53) + 1]);

        assert_close(calculate_stats(&scores, 1.0).std, 0.5);
        assert_close(calculate_stats_series(&scores, 1.0)[1].std, 0.5);
    }

    #[test]
    fn large_scores_keep_a_representable_mean_when_the_base_is_rounded() {
        let base = 1_i64 << 53;
        let scores = score_entries(&[base + 3, base + 1]);
        let mean = (base + 2) as f64;

        assert_eq!(calculate_stats(&scores, 1.0).mean, mean);
        assert_eq!(calculate_stats_series(&scores, 1.0)[1].mean, mean);
    }

    #[test]
    fn calculate_stats_series_reflects_decay_rate() {
        let scores = score_entries(&[10, 30]);

        let decayed = calculate_stats_series(&scores, 0.5);
        let equally_weighted = calculate_stats_series(&scores, 1.0);

        assert_close(decayed[1].mean, 70.0 / 3.0);
        assert_close(equally_weighted[1].mean, 20.0);
        assert_ne!(decayed[1].mean, equally_weighted[1].mean);
    }

    #[test]
    fn calculate_stats_series_matches_calculate_stats_for_long_history() {
        let values: Vec<_> = (0..128_usize)
            .map(|index| ((index * 37 + 11) % 101) as i64)
            .collect();
        let scores = score_entries(&values);
        let decay_rate = 0.87;

        let series = calculate_stats_series(&scores, decay_rate);

        for (index, point) in series.iter().enumerate() {
            let WeightedStats { mean, std, .. } = calculate_stats(&scores[..=index], decay_rate);
            assert_close(point.mean, mean);
            assert_close(point.std, std);
        }
    }
}
