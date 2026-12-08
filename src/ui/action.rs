use crate::domain::TagId;

/// アプリケーション内で発生する操作
#[derive(Debug, Clone)]
pub enum Action {
    // --- モーダル表示リクエスト ---
    ShowAddCategoryModal,
    ShowEditCategoryModal(String),
    ShowAddItemModal(String),
    ShowEditItemModal {
        category: String,
        item: String,
    },
    ShowDeleteCategoryConfirm(String),
    ShowDeleteItemConfirm {
        category: String,
        item: String,
    },
    ShowDeleteScoreConfirm(usize),
    ShowTagManagerModal,

    // --- データ操作リクエスト ---
    SelectItem {
        category: String,
        item: String,
    },
    AddCategory(String),
    RenameCategory {
        old_name: String,
        new_name: String,
    },
    AddItem {
        category: String,
        name: String,
        subtitle: String,
        decay_input: String,
        tag_ids: Vec<TagId>,
    },
    AddScore(String),
    ExecuteDeleteCategory(String),
    ExecuteDeleteItem {
        category: String,
        item: String,
    },
    ExecuteDeleteScore(usize),
    UpdateItem {
        old_category: String,
        old_item: String,
        new_category: String,
        new_name: String,
        subtitle: String,
        decay_input: String,
        tag_ids: Vec<TagId>,
    },
    CreateTag {
        name: String,
        color: [u8; 3],
    },
    UpdateTag {
        id: TagId,
        name: String,
        color: [u8; 3],
    },
    DeleteTag(TagId),
}
