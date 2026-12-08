use crate::domain::AppData;

use super::AppError;

pub trait DataStore {
    // 保存データが存在しない場合は Ok(None) を返し、読み込み失敗はエラーで返す。
    fn load(&self) -> Result<Option<AppData>, AppError>;
    fn save(&self, data: &AppData) -> Result<(), AppError>;
}
