use crate::domain::{ItemKey, TagId};

#[derive(Debug, Clone)]
pub enum Action {
    // =================================================================
    // 追加・編集・削除確認・タグ管理モーダルの起動
    // =================================================================
    ShowAddCategoryModal,
    ShowEditCategoryModal(String),
    ShowAddItemModal(String),
    ShowEditItemModal(ItemKey),
    ShowDeleteCategoryConfirm(String),
    ShowDeleteItemConfirm(ItemKey),
    ShowDeleteScoreConfirm(usize),
    ShowTagManagerModal,

    // =================================================================
    // 項目の選択とデータの変更
    // =================================================================
    SelectItem(ItemKey),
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
    ExecuteDeleteItem(ItemKey),
    ExecuteDeleteScore(usize),
    UpdateItem {
        target: ItemKey,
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
