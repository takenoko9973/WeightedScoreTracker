pub mod add_category;
pub mod add_item;
pub mod confirm;
pub mod edit_category;
pub mod edit_item;
pub mod error;
mod item_form;
pub mod tag_manager;

use crate::ui::action::Action;
use crate::ui::modals::error::ErrorModal;
use crate::ui::state::UiState;
use eframe::egui;

// =================================================================
// モーダルの起動・描画と操作結果
// =================================================================

pub struct ModalLayer {
    active_modal: Option<Box<dyn Modal>>,
}

impl ModalLayer {
    pub fn new() -> Self {
        Self { active_modal: None }
    }

    // =================================================================
    // 通常モーダルの起動と開閉状態
    // =================================================================

    pub fn open<M: Modal + 'static>(&mut self, modal: M) {
        self.active_modal = Some(Box::new(modal));
    }

    pub fn is_open(&self) -> bool {
        self.active_modal.is_some()
    }

    // =================================================================
    // エラー表示・通常モーダルの描画と操作確定
    // =================================================================

    pub fn show(&mut self, ctx: &egui::Context, state: &mut UiState) -> Option<Action> {
        let mut action = None;
        let mut should_close = false;

        if let Some(msg) = &state.error_message {
            let mut error_modal = ErrorModal::new(msg.to_string());

            match error_modal.show(ctx) {
                ModalResult::KeepOpen => {}
                ModalResult::Close => {
                    state.error_message = None;
                }
                ModalResult::Dispatch(_) => {}
            }
        }

        if let Some(modal) = &mut self.active_modal {
            match modal.show(ctx) {
                ModalResult::KeepOpen => {}
                ModalResult::Close => should_close = true,
                ModalResult::Dispatch(act) => {
                    action = Some(act);
                    should_close = true;
                }
            }
        }

        if should_close {
            self.active_modal = None;
        }

        action
    }
}

pub enum ModalResult {
    KeepOpen,
    Close,
    // モーダルを閉じて、操作の実行を呼び出し元に任せる。
    Dispatch(Action),
}

pub trait Modal {
    fn show(&mut self, ctx: &egui::Context) -> ModalResult;
}

// =================================================================
// モーダルウィンドウの配置
// =================================================================

pub(super) fn modal_window(title: &str) -> egui::Window<'_> {
    egui::Window::new(title)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
}
