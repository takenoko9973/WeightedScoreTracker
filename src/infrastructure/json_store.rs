use std::fs;
use std::io::{self, BufReader, BufWriter, Write};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::application::{AppError, DataStore};
use crate::domain::AppData;

pub struct JsonFileStore {
    path: PathBuf,
}

impl JsonFileStore {
    pub fn new<P: Into<PathBuf>>(path: P) -> Self {
        Self { path: path.into() }
    }

    // =================================================================
    // 同じディレクトリでの一時ファイル作成と同期
    // =================================================================

    fn create_temp_file(&self) -> Result<(PathBuf, fs::File), AppError> {
        static SEQUENCE: AtomicU64 = AtomicU64::new(0);
        let pid = std::process::id();

        loop {
            let seq = SEQUENCE.fetch_add(1, Ordering::Relaxed);
            let mut path = self.path.as_os_str().to_os_string();
            path.push(format!(".{pid}.{seq}.tmp"));
            let path = PathBuf::from(path);

            match fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&path)
            {
                Ok(file) => return Ok((path, file)),
                Err(err) if err.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(err) => {
                    return Err(AppError::Persistence(format!(
                        "一時ファイル作成に失敗しました: {err}"
                    )));
                }
            }
        }
    }

    fn write_temp_file(file: fs::File, data: &AppData) -> Result<(), AppError> {
        let mut writer = BufWriter::new(file);
        serde_json::to_writer_pretty(&mut writer, data)
            .map_err(|e| AppError::Persistence(format!("JSON保存に失敗しました: {e}")))?;
        writer
            .flush()
            .map_err(|e| AppError::Persistence(format!("一時ファイル書込に失敗しました: {e}")))?;

        let file = writer.into_inner().map_err(|e| {
            AppError::Persistence(format!("一時ファイル書込に失敗しました: {}", e.error()))
        })?;
        let result = file
            .sync_all()
            .map_err(|e| AppError::Persistence(format!("一時ファイルの同期に失敗しました: {e}")));
        // Windows での置換や失敗時の削除に先立ってハンドルを閉じる。
        drop(file);
        result
    }
}

impl DataStore for JsonFileStore {
    // =================================================================
    // 保存ファイルの読み込み
    // =================================================================

    fn load(&self) -> Result<Option<AppData>, AppError> {
        let file = match fs::File::open(&self.path) {
            Ok(file) => file,
            Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(err) => {
                return Err(AppError::Persistence(format!(
                    "ファイルを開けません: {err}"
                )));
            }
        };
        let reader = BufReader::new(file);

        let data = serde_json::from_reader(reader)
            .map_err(|e| AppError::Persistence(format!("JSON読込に失敗しました: {}", e)))?;

        Ok(Some(data))
    }

    // =================================================================
    // 一時ファイルによる保存先の置換
    // =================================================================

    fn save(&self, data: &AppData) -> Result<(), AppError> {
        // 書き込みと同期を済ませた一時ファイルで置き換え、途中で失敗しても保存先の内容を保つ。
        let (tmp_path, file) = self.create_temp_file()?;
        let result = Self::write_temp_file(file, data).and_then(|()| {
            fs::rename(&tmp_path, &self.path).map_err(|e| {
                AppError::Persistence(format!(
                    "ファイルの置換に失敗しました ({} -> {}): {}",
                    tmp_path.display(),
                    self.path.display(),
                    e
                ))
            })
        });

        if result.is_err() {
            let _ = fs::remove_file(tmp_path);
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::TrackerService;
    use crate::domain::{AppData, ItemKeyRef, MAX_DECAY_RATE, MIN_DECAY_RATE};
    use std::time::{SystemTime, UNIX_EPOCH};

    fn unique_path(name: &str) -> PathBuf {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("time went backwards")
            .as_nanos();
        std::env::temp_dir().join(format!("{name}-{unique}.json"))
    }

    struct TempJsonFile {
        path: PathBuf,
    }

    impl TempJsonFile {
        fn new(name: &str) -> Self {
            Self {
                path: unique_path(name),
            }
        }
    }

    impl Drop for TempJsonFile {
        fn drop(&mut self) {
            let _ = fs::remove_file(&self.path);
        }
    }

    // =================================================================
    // 保存先の作成・置換・再読み込み
    // =================================================================

    #[test]
    fn json_store_roundtrip() {
        let path = unique_path("weighted-score");
        let store = JsonFileStore::new(&path);

        let mut data = AppData::default();
        data.add_category("test".to_string())
            .expect("failed to add category for test");
        let tag_id = data
            .create_tag("練習中".to_string(), [255, 200, 0])
            .expect("failed to add tag for test");
        data.add_item(
            "test",
            "item".to_string(),
            "毎週更新".to_string(),
            0.9,
            vec![tag_id],
        )
        .expect("failed to add item for test");

        store.save(&data).expect("failed to save test data");

        let loaded = store
            .load()
            .expect("failed to load test data")
            .expect("expected data");
        assert!(loaded.categories.contains_key("test"));
        assert_eq!(loaded.ordered_category_names(), vec!["test"]);
        assert_eq!(loaded.tags.get(&tag_id).unwrap().color, [255, 200, 0]);
        let item = loaded.get_item(ItemKeyRef::new("test", "item")).unwrap();
        assert_eq!(item.subtitle, "毎週更新");
        assert_eq!(item.tag_ids, vec![tag_id]);

        let _ = fs::remove_file(path);
    }

    #[test]
    fn save_overwrites_existing_file_without_extension() {
        let path = unique_path("weighted-score-overwrite").with_extension("");
        let temp_file = TempJsonFile { path };
        let store = JsonFileStore::new(&temp_file.path);
        let mut data = AppData::default();
        data.add_category("First".to_string()).unwrap();
        store.save(&data).unwrap();

        data.rename_category("First", "Second".to_string()).unwrap();
        store.save(&data).unwrap();

        let loaded = store.load().unwrap().unwrap();
        assert_eq!(loaded.ordered_category_names(), vec!["Second"]);
    }

    #[test]
    fn save_removes_temp_file_when_replacement_fails() {
        let parent = unique_path("weighted-score-replacement-failure");
        let target = parent.join("scores.json");
        fs::create_dir(&parent).unwrap();
        fs::create_dir(&target).unwrap();

        let result = JsonFileStore::new(&target).save(&AppData::default());

        assert!(matches!(
            result,
            Err(AppError::Persistence(message)) if message.starts_with("ファイルの置換に失敗しました")
        ));
        fs::remove_dir(&target).unwrap();
        // 置換失敗時に一時ファイルが残っていると空ディレクトリとして削除できない。
        fs::remove_dir(&parent).unwrap();
    }

    #[test]
    fn updated_item_tags_survive_service_reload() {
        let temp_file = TempJsonFile::new("weighted-score-tag-update");
        let path = &temp_file.path;

        let mut data = AppData::default();
        data.add_category("test".to_string())
            .expect("failed to add category for test");
        let first = data
            .create_tag("first".to_string(), [255, 0, 0])
            .expect("failed to add first tag for test");
        let second = data
            .create_tag("second".to_string(), [0, 0, 255])
            .expect("failed to add second tag for test");
        data.add_item(
            "test",
            "item".to_string(),
            "before".to_string(),
            0.9,
            vec![first],
        )
        .expect("failed to add item for test");

        JsonFileStore::new(path)
            .save(&data)
            .expect("failed to seed test data");

        let mut service =
            TrackerService::new(JsonFileStore::new(path)).expect("failed to load seeded test data");
        service
            .update_item(
                ItemKeyRef::new("test", "item"),
                ItemKeyRef::new("test", "item"),
                "after".to_string(),
                "0.9",
                vec![second],
            )
            .expect("failed to update item for test");
        drop(service);

        let service = TrackerService::new(JsonFileStore::new(path))
            .expect("failed to reload updated test data");
        let item = service
            .model()
            .get_item(ItemKeyRef::new("test", "item"))
            .expect("expected updated item");
        assert_eq!(item.subtitle, "after");
        assert_eq!(item.tag_ids, vec![second]);
    }

    // =================================================================
    // 未保存データ・破損ファイルの読み込み
    // =================================================================

    #[test]
    fn load_returns_none_when_file_does_not_exist() {
        let path = unique_path("weighted-score-missing");
        let store = JsonFileStore::new(path);
        let loaded = store.load().unwrap();
        assert!(loaded.is_none());
    }

    #[test]
    fn load_returns_error_for_invalid_json() {
        let path = unique_path("weighted-score-invalid");
        fs::write(&path, "{ not-json }").unwrap();

        let store = JsonFileStore::new(&path);
        let result = store.load();
        assert!(matches!(result, Err(AppError::Persistence(_))));

        let _ = fs::remove_file(path);
    }

    #[test]
    fn locked_service_preserves_invalid_json_bytes() {
        let temp_file = TempJsonFile::new("weighted-score-locked");
        let invalid_json = b"{broken JSON\r\n";
        fs::write(&temp_file.path, invalid_json).unwrap();
        assert!(matches!(
            TrackerService::new(JsonFileStore::new(&temp_file.path)),
            Err(AppError::Persistence(_))
        ));

        let mut service = TrackerService::persistence_locked(JsonFileStore::new(&temp_file.path));
        let result = service.add_category("New".to_string());

        assert!(matches!(result, Err(AppError::PersistenceLocked(_))));
        assert_eq!(fs::read(&temp_file.path).unwrap(), invalid_json);
    }

    // =================================================================
    // 旧形式の日時・減衰率・手動並び順との互換性
    // =================================================================

    #[test]
    fn loading_legacy_data_clamps_out_of_range_decay_rates() {
        let temp_file = TempJsonFile::new("weighted-score-legacy-decay");
        let json = r#"{"categories":{"Legacy":{"items":{
            "Zero":{"scores":[],"decay_rate":0.0},
            "Negative":{"scores":[],"decay_rate":-0.5},
            "High":{"scores":[],"decay_rate":1.01},
            "Valid":{"scores":[],"decay_rate":0.9}
        }}}}"#;
        fs::write(&temp_file.path, json).unwrap();

        let service = TrackerService::new(JsonFileStore::new(&temp_file.path)).unwrap();

        for (item, expected) in [
            ("Zero", MIN_DECAY_RATE),
            ("Negative", MIN_DECAY_RATE),
            ("High", MAX_DECAY_RATE),
            ("Valid", 0.9),
        ] {
            assert_eq!(
                service
                    .model()
                    .get_item(ItemKeyRef::new("Legacy", item))
                    .unwrap()
                    .decay_rate,
                expected
            );
        }
    }

    #[test]
    fn normalize_backfills_legacy_category_timestamps_from_items() {
        let json = r#"{"categories":{"Legacy":{"items":{"Old":{"scores":[{"score":1,"timestamp":"2020-01-01T00:00:00Z"}],"decay_rate":0.9,"updated_at":"2021-01-01T00:00:00Z"},"New":{"scores":[{"score":2,"timestamp":"2022-01-01T00:00:00Z"}],"decay_rate":0.9,"updated_at":"2023-01-01T00:00:00Z"}}}}}"#;
        let mut data: AppData = serde_json::from_str(json).unwrap();
        data.normalize();

        let category = data.get_category("Legacy").unwrap();
        assert_eq!(
            category.created_at.to_rfc3339(),
            "2020-01-01T00:00:00+00:00"
        );
        assert_eq!(
            category.updated_at.to_rfc3339(),
            "2023-01-01T00:00:00+00:00"
        );
    }

    #[test]
    fn normalize_uses_current_time_for_a_legacy_empty_category() {
        let before = SystemTime::now();
        let mut data: AppData =
            serde_json::from_str(r#"{"categories":{"Empty":{"items":{}}}}"#).unwrap();
        data.normalize();
        let after = SystemTime::now();

        let category = data.get_category("Empty").unwrap();
        let created_at = SystemTime::from(category.created_at);
        assert!(created_at >= before && created_at <= after);
        assert_eq!(category.updated_at, category.created_at);
    }

    #[test]
    fn serialization_drops_legacy_manual_order_fields() {
        let json = r#"{"category_order":["Legacy"],"categories":{"Legacy":{"item_order":["Item"],"items":{"Item":{"scores":[],"decay_rate":0.9,"updated_at":"2024-01-01T00:00:00Z"}},"created_at":"2024-01-01T00:00:00Z","updated_at":"2024-01-01T00:00:00Z"}}}"#;
        let mut data: AppData = serde_json::from_str(json).unwrap();
        data.normalize();
        let serialized = serde_json::to_value(data).unwrap();

        assert!(serialized.get("category_order").is_none());
        assert!(
            serialized["categories"]["Legacy"]
                .get("item_order")
                .is_none()
        );
    }
}
