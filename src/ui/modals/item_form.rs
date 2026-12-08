use crate::domain::TagId;

pub(super) struct ItemFormFields {
    pub(super) name: String,
    pub(super) subtitle: String,
    pub(super) decay_input: String,
    pub(super) selected_tag_ids: Vec<TagId>,
}
