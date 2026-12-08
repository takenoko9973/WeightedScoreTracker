use super::model::calculate_plot_params;
use super::{PlotParams, WeightedAverageMode};
use crate::domain::{
    ItemData, ItemKey, ItemKeyRef, ScoreEntry, StatsPoint, WeightedStats, calculate_stats,
    calculate_stats_series,
};

// =================================================================
// 項目ごとの加重統計と表示範囲のキャッシュ
// =================================================================

pub(in crate::ui::central_panel) struct CachedItemChartData {
    item_key: ItemKey,
    decay_rate_bits: u64,
    scores: Vec<i64>,
    pub(in crate::ui::central_panel) stats: WeightedStats,
    pub(in crate::ui::central_panel) plot_params: PlotParams,
    pub(in crate::ui::central_panel) stats_series: Option<Vec<StatsPoint>>,
}

impl CachedItemChartData {
    fn new(target: ItemKeyRef<'_>, item_data: &ItemData) -> Self {
        let stats = calculate_stats(&item_data.scores, item_data.decay_rate);
        let plot_params = calculate_plot_params(&item_data.scores, &stats.weights);
        Self {
            item_key: target.into_owned(),
            decay_rate_bits: item_data.decay_rate.to_bits(),
            scores: item_data.scores.iter().map(|entry| entry.score).collect(),
            stats,
            plot_params,
            stats_series: None,
        }
    }

    // =================================================================
    // 統計キャッシュの再利用と履歴系列の更新
    // =================================================================

    pub(in crate::ui::central_panel) fn refresh<'a>(
        cache: &'a mut Option<Self>,
        target: ItemKeyRef<'_>,
        item_data: &ItemData,
        average_mode: WeightedAverageMode,
    ) -> (&'a Self, bool) {
        let reset_bounds = !cache
            .as_ref()
            .is_some_and(|cached| cached.matches(target, item_data));
        if reset_bounds {
            *cache = None;
        }

        let cached = cache.get_or_insert_with(|| Self::new(target, item_data));
        if average_mode == WeightedAverageMode::History {
            cached.stats_series.get_or_insert_with(|| {
                calculate_stats_series(&item_data.scores, item_data.decay_rate)
            });
        }

        (cached, reset_bounds)
    }

    // =================================================================
    // 項目と統計計算に使うデータの一致判定
    // =================================================================

    fn matches(&self, target: ItemKeyRef<'_>, item_data: &ItemData) -> bool {
        if self.item_key.as_key_ref() != target {
            return false;
        }

        // 日時・メモ・タグは統計値と表示範囲に影響しないため、比較から外して Y 軸の拡大状態を保つ。
        self.decay_rate_bits == item_data.decay_rate.to_bits()
            && self.matches_scores(&item_data.scores)
    }

    fn matches_scores(&self, scores: &[ScoreEntry]) -> bool {
        self.scores.len() == scores.len()
            && self
                .scores
                .iter()
                .copied()
                .eq(scores.iter().map(|entry| entry.score))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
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

    #[test]
    fn chart_bounds_reset_for_data_changes_and_ignore_metadata() {
        let mut cache = None;
        let mut reset_bounds = |target: ItemKeyRef<'_>, data: &ItemData| {
            CachedItemChartData::refresh(&mut cache, target, data, WeightedAverageMode::Current).1
        };
        let mut item = chart_item();

        assert!(reset_bounds(ItemKeyRef::new("Cat", "Item"), &item));
        assert!(!reset_bounds(ItemKeyRef::new("Cat", "Item"), &item));
        item.scores[0].timestamp += Duration::seconds(1);
        item.updated_at += Duration::seconds(1);
        assert!(!reset_bounds(ItemKeyRef::new("Cat", "Item"), &item));
        item.subtitle = "memo".to_owned();
        assert!(!reset_bounds(ItemKeyRef::new("Cat", "Item"), &item));
        item.tag_ids.push(1);
        assert!(!reset_bounds(ItemKeyRef::new("Cat", "Item"), &item));

        item.scores[0].score = 30;
        assert!(reset_bounds(ItemKeyRef::new("Cat", "Item"), &item));
        item.scores.swap(0, 1);
        assert!(reset_bounds(ItemKeyRef::new("Cat", "Item"), &item));
        item.scores.pop();
        assert!(reset_bounds(ItemKeyRef::new("Cat", "Item"), &item));
        item.decay_rate = 0.8;
        assert!(reset_bounds(ItemKeyRef::new("Cat", "Item"), &item));
        assert!(reset_bounds(ItemKeyRef::new("Cat", "Renamed"), &item));
        assert!(reset_bounds(ItemKeyRef::new("Other", "Renamed"), &item));
        assert!(!reset_bounds(ItemKeyRef::new("Other", "Renamed"), &item));
    }

    #[test]
    fn history_mode_fills_the_series_without_resetting_bounds() {
        let mut cache = None;
        let item = chart_item();
        let (current_data, reset_bounds) = CachedItemChartData::refresh(
            &mut cache,
            ItemKeyRef::new("Cat", "Item"),
            &item,
            WeightedAverageMode::Current,
        );
        assert!(reset_bounds);
        assert!(current_data.stats_series.is_none());

        let (history_data, reset_bounds) = CachedItemChartData::refresh(
            &mut cache,
            ItemKeyRef::new("Cat", "Item"),
            &item,
            WeightedAverageMode::History,
        );
        assert!(!reset_bounds);
        let series = history_data.stats_series.as_ref().unwrap();
        assert_eq!(series.len(), item.scores.len());
        assert_eq!(series[0].mean, 10.0);
        assert!((series[1].mean - history_data.stats.mean).abs() < 1e-9);
    }
}
