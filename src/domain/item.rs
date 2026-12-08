use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use super::DomainError;

pub const MIN_DECAY_RATE: f64 = 0.01;
pub const MAX_DECAY_RATE: f64 = 1.00;
pub const DEFAULT_DECAY_RATE: f64 = 0.90;

pub fn validate_decay_rate_range(rate: f64) -> Result<(), DomainError> {
    if rate.is_finite() && (MIN_DECAY_RATE..=MAX_DECAY_RATE).contains(&rate) {
        Ok(())
    } else {
        Err(DomainError::Validation(format!(
            "減衰率は {:.2} ～ {:.2} の範囲で指定してください。",
            MIN_DECAY_RATE, MAX_DECAY_RATE
        )))
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct ScoreEntry {
    pub score: i64,
    pub timestamp: DateTime<Utc>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct ItemData {
    pub scores: Vec<ScoreEntry>,
    pub decay_rate: f64,

    /// 一覧でタイトルの下に表示する任意の補足情報。
    #[serde(default)]
    pub subtitle: String,

    /// アプリケーション共有タグへの参照。タグ実体は AppData が保持する。
    #[serde(default)]
    pub tag_ids: Vec<super::TagId>,

    #[serde(alias = "created_at", default = "Utc::now")]
    // 「最近更新」の順序はスコア追加だけで動かし、設定編集やスコア削除では維持する。
    pub updated_at: DateTime<Utc>,
}

impl ItemData {
    // =================================================================
    // スコア履歴と最近更新順
    // =================================================================

    pub fn add_score(&mut self, score: i64) -> Result<(), DomainError> {
        if score < 0 {
            return Err(DomainError::Validation(
                "スコアにマイナスの値は入力できません。".to_string(),
            ));
        }

        let now = Utc::now();
        let score_entry = ScoreEntry {
            score,
            timestamp: now,
        };

        self.scores.push(score_entry);
        self.updated_at = now;

        Ok(())
    }

    pub fn remove_score(&mut self, index: usize) -> Result<(), DomainError> {
        if index >= self.scores.len() {
            return Err(DomainError::Validation(
                "指定されたスコアのインデックスが範囲外です。".to_string(),
            ));
        }

        self.scores.remove(index);

        Ok(())
    }

    // =================================================================
    // 減衰率・補足情報・タグの編集
    // =================================================================

    pub fn update_decay_rate(&mut self, new_rate: f64) -> Result<(), DomainError> {
        validate_decay_rate_range(new_rate)?;
        self.decay_rate = new_rate;
        Ok(())
    }

    pub fn update_metadata(&mut self, subtitle: String, tag_ids: Vec<super::TagId>) {
        self.subtitle = subtitle;
        self.tag_ids = tag_ids;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_item() -> ItemData {
        ItemData {
            scores: Vec::new(),
            decay_rate: 0.9,
            subtitle: String::new(),
            tag_ids: Vec::new(),
            updated_at: Utc::now(),
        }
    }

    #[test]
    fn validate_decay_rate_accepts_boundaries_and_rejects_out_of_range() {
        assert!(validate_decay_rate_range(MIN_DECAY_RATE).is_ok());
        assert!(validate_decay_rate_range(MAX_DECAY_RATE).is_ok());
        assert!(matches!(
            validate_decay_rate_range(MIN_DECAY_RATE - 0.001),
            Err(DomainError::Validation(_))
        ));
        assert!(matches!(
            validate_decay_rate_range(MAX_DECAY_RATE + 0.001),
            Err(DomainError::Validation(_))
        ));
    }

    #[test]
    fn add_score_rejects_negative_value() {
        let mut item = sample_item();
        let err = item.add_score(-1).unwrap_err();
        assert!(matches!(err, DomainError::Validation(_)));
        assert!(item.scores.is_empty());
    }

    #[test]
    fn remove_score_rejects_out_of_bounds_index() {
        let mut item = sample_item();
        item.add_score(42).unwrap();

        let err = item.remove_score(1).unwrap_err();
        assert!(matches!(err, DomainError::Validation(_)));
        assert_eq!(item.scores.len(), 1);
    }

    #[test]
    fn update_decay_rate_changes_value_on_success() {
        let mut item = sample_item();
        item.update_decay_rate(0.5).unwrap();
        assert_eq!(item.decay_rate, 0.5);
    }

    #[test]
    fn only_adding_score_updates_recency_timestamp() {
        let mut item = sample_item();
        item.updated_at = Utc::now() - chrono::Duration::seconds(1);
        let initial = item.updated_at;

        item.update_decay_rate(0.5).unwrap();
        item.update_metadata("memo".to_string(), vec![1]);
        assert_eq!(item.updated_at, initial);

        item.add_score(42).unwrap();
        assert!(item.updated_at > initial);
        let after_add = item.updated_at;

        item.remove_score(0).unwrap();
        assert_eq!(item.updated_at, after_add);
    }
}
