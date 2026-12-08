use crate::domain::TagId;

#[derive(Debug, Clone)]
pub enum Action {
    // =================================================================
    // 追加・編集・削除確認・タグ管理モーダルの起動
    // =================================================================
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

    // =================================================================
    // 項目の選択とデータの変更
    // =================================================================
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
