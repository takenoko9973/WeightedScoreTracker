use eframe::egui;

pub trait ImeFocusExtension {
    fn handle_ime_focus(&self, ui: &egui::Ui);
}

impl ImeFocusExtension for egui::Response {
    fn handle_ime_focus(&self, ui: &egui::Ui) {
        if !self.lost_focus() {
            return;
        }

        // IME の変換操作に使う Enter/Tab でフォーカスが外れたら、入力欄へ戻す。
        let should_restore_focus = ui.input(|i| {
            let is_ime = i.events.iter().any(|e| matches!(e, egui::Event::Ime(_)));
            let is_confirm_key = i.key_pressed(egui::Key::Enter) || i.key_pressed(egui::Key::Tab);
            is_ime && is_confirm_key
        });
        if should_restore_focus {
            self.request_focus();
        }
    }
}
