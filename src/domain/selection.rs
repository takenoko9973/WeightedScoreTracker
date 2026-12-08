#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ItemKey {
    pub category: String,
    pub item: String,
}

impl ItemKey {
    pub fn new(category: impl Into<String>, item: impl Into<String>) -> Self {
        Self {
            category: category.into(),
            item: item.into(),
        }
    }

    pub fn as_key_ref(&self) -> ItemKeyRef<'_> {
        ItemKeyRef::new(&self.category, &self.item)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ItemKeyRef<'a> {
    pub category: &'a str,
    pub item: &'a str,
}

impl<'a> ItemKeyRef<'a> {
    pub const fn new(category: &'a str, item: &'a str) -> Self {
        Self { category, item }
    }

    pub fn into_owned(self) -> ItemKey {
        ItemKey::new(self.category, self.item)
    }
}

impl<'a> From<&'a ItemKey> for ItemKeyRef<'a> {
    fn from(key: &'a ItemKey) -> Self {
        key.as_key_ref()
    }
}

impl From<ItemKeyRef<'_>> for ItemKey {
    fn from(key: ItemKeyRef<'_>) -> Self {
        key.into_owned()
    }
}

#[derive(Default, Debug, Clone, PartialEq)]
pub struct SelectionState {
    selected: Option<ItemKey>,
}

impl SelectionState {
    // =================================================================
    // 選択中の項目とカテゴリの参照
    // =================================================================

    pub fn current(&self) -> Option<ItemKeyRef<'_>> {
        self.selected.as_ref().map(ItemKey::as_key_ref)
    }

    pub fn is_selected(&self, target: ItemKeyRef<'_>) -> bool {
        self.current() == Some(target)
    }

    pub fn is_in_category(&self, category: &str) -> bool {
        self.current().is_some_and(|key| key.category == category)
    }

    // =================================================================
    // 選択の切り替えとカテゴリ名の追従
    // =================================================================

    pub fn select(&mut self, key: ItemKey) {
        self.selected = Some(key);
    }

    pub fn clear(&mut self) {
        self.selected = None;
    }

    pub fn rename_category(&mut self, old_name: &str, new_name: String) {
        if let Some(key) = &mut self.selected
            && key.category == old_name
        {
            key.category = new_name;
        }
    }
}
