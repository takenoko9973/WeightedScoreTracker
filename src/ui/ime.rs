use eframe::egui;

pub trait ImeFocusExtension {
    fn handle_ime_focus(&self, ui: &egui::Ui);
}

impl ImeFocusExtension for egui::Response {
    fn handle_ime_focus(&self, ui: &egui::Ui) {
        let is_ime = ui.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::Ime(_))));

        // IME の変換操作に使う Enter/Tab でフォーカスが外れたら、入力欄へ戻す。
        if self.lost_focus()
            && is_ime
            && ui.input(|i| i.key_pressed(egui::Key::Enter) || i.key_pressed(egui::Key::Tab))
        {
            self.request_focus();
        }
    }
}
