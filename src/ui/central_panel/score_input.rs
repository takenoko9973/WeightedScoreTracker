use eframe::egui;

use crate::ui::action::Action;

// スコア入力欄が極端に狭くなるのを防ぐ最小幅。
const SCORE_FIELD_MIN_WIDTH: f32 = 24.0;

pub struct ScoreInput;

impl ScoreInput {
    pub fn new() -> Self {
        Self
    }

    pub fn show(&mut self, ui: &mut egui::Ui, input_text: &mut String) -> Option<Action> {
        let mut action = None;

        ui.vertical(|ui| {
            ui.label("スコア入力");
            ui.horizontal(|ui| {
                let button_label = "追加";
                let button_text = egui::WidgetText::from(button_label).into_galley(
                    ui,
                    Some(egui::TextWrapMode::Extend),
                    f32::INFINITY,
                    egui::TextStyle::Button,
                );
                let spacing = ui.spacing();
                let button_padding = egui::Margin::from(spacing.button_padding);
                let button_width = button_text.size().x + button_padding.sum().x;
                let field_width =
                    Self::field_width(ui.available_width(), button_width, spacing.item_spacing.x);
                let res = ui.add(
                    egui::TextEdit::singleline(input_text)
                        .desired_width(field_width)
                        .return_key(None),
                );

                let is_clicked_button = ui.button(button_label).clicked();
                let is_enter = res.has_focus()
                    && ui.input(|input| {
                        input.events.iter().any(|event| {
                            matches!(
                                event,
                                egui::Event::Key {
                                    key: egui::Key::Enter,
                                    pressed: true,
                                    repeat: false,
                                    ..
                                }
                            )
                        })
                    });

                let submitted = is_clicked_button || is_enter;
                if submitted && !input_text.is_empty() {
                    action = Some(Action::AddScore(input_text.clone()));
                }
            });
        });

        action
    }

    fn field_width(available_width: f32, button_width: f32, spacing: f32) -> f32 {
        (available_width - button_width - spacing).max(SCORE_FIELD_MIN_WIDTH)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key_press(key: egui::Key) -> egui::Event {
        key_event(key, true, false)
    }

    fn key_repeat(key: egui::Key) -> egui::Event {
        key_event(key, true, true)
    }

    fn key_release(key: egui::Key) -> egui::Event {
        key_event(key, false, false)
    }

    fn key_event(key: egui::Key, pressed: bool, repeat: bool) -> egui::Event {
        egui::Event::Key {
            key,
            physical_key: None,
            pressed,
            repeat,
            modifiers: egui::Modifiers::NONE,
        }
    }

    fn run_frame(
        ctx: &egui::Context,
        score_input: &mut ScoreInput,
        input_text: &mut String,
        events: Vec<egui::Event>,
    ) -> Option<Action> {
        let raw_input = egui::RawInput {
            events,
            ..Default::default()
        };

        let mut action = None;
        let output = ctx.run_ui(raw_input, |ui| {
            action = score_input.show(ui, input_text);
        });
        output.drop_without_applying_deltas();
        action
    }

    #[test]
    fn field_width_reserves_button_space_and_respects_the_minimum() {
        assert_eq!(ScoreInput::field_width(150.0, 40.0, 8.0), 102.0);
        assert_eq!(
            ScoreInput::field_width(60.0, 40.0, 8.0),
            SCORE_FIELD_MIN_WIDTH
        );
    }

    #[test]
    fn enter_adds_score_once_and_keeps_input_focus() {
        let ctx = egui::Context::default();
        let mut score_input = ScoreInput::new();
        let mut input_text = String::new();

        assert!(run_frame(&ctx, &mut score_input, &mut input_text, vec![]).is_none());
        assert!(
            run_frame(
                &ctx,
                &mut score_input,
                &mut input_text,
                vec![key_press(egui::Key::Tab)]
            )
            .is_none()
        );
        assert!(
            run_frame(
                &ctx,
                &mut score_input,
                &mut input_text,
                vec![egui::Event::Text("100".to_string())]
            )
            .is_none()
        );
        assert_eq!(input_text, "100");
        let focused_input = ctx.memory(|memory| memory.focused());
        assert!(focused_input.is_some());

        assert!(matches!(
            run_frame(
                &ctx,
                &mut score_input,
                &mut input_text,
                vec![key_press(egui::Key::Enter)]
            ),
            Some(Action::AddScore(score)) if score == "100"
        ));
        assert_eq!(ctx.memory(|memory| memory.focused()), focused_input);

        assert!(
            run_frame(
                &ctx,
                &mut score_input,
                &mut input_text,
                vec![key_repeat(egui::Key::Enter)]
            )
            .is_none()
        );
        assert_eq!(ctx.memory(|memory| memory.focused()), focused_input);
        assert!(
            run_frame(
                &ctx,
                &mut score_input,
                &mut input_text,
                vec![key_release(egui::Key::Enter)]
            )
            .is_none()
        );

        input_text.clear();
        assert!(
            run_frame(
                &ctx,
                &mut score_input,
                &mut input_text,
                vec![egui::Event::Text("200".to_string())]
            )
            .is_none()
        );
        assert_eq!(input_text, "200");
        assert!(matches!(
            run_frame(
                &ctx,
                &mut score_input,
                &mut input_text,
                vec![key_press(egui::Key::Enter)]
            ),
            Some(Action::AddScore(score)) if score == "200"
        ));
        assert_eq!(ctx.memory(|memory| memory.focused()), focused_input);
        assert!(
            run_frame(
                &ctx,
                &mut score_input,
                &mut input_text,
                vec![key_release(egui::Key::Enter)]
            )
            .is_none()
        );

        input_text.clear();
        assert!(
            run_frame(
                &ctx,
                &mut score_input,
                &mut input_text,
                vec![key_press(egui::Key::Tab)]
            )
            .is_none()
        );
        let focused_other = ctx.memory(|memory| memory.focused());
        assert!(focused_other.is_some());
        assert_ne!(focused_other, focused_input);
        assert!(
            run_frame(
                &ctx,
                &mut score_input,
                &mut input_text,
                vec![key_press(egui::Key::Enter)]
            )
            .is_none()
        );
        assert_eq!(ctx.memory(|memory| memory.focused()), focused_other);
    }

    #[test]
    fn enter_with_empty_input_does_not_add_score_or_change_focus() {
        let ctx = egui::Context::default();
        let mut score_input = ScoreInput::new();
        let mut input_text = String::new();

        assert!(run_frame(&ctx, &mut score_input, &mut input_text, vec![]).is_none());
        assert!(
            run_frame(
                &ctx,
                &mut score_input,
                &mut input_text,
                vec![key_press(egui::Key::Tab)]
            )
            .is_none()
        );
        let focused_input = ctx.memory(|memory| memory.focused());
        assert!(focused_input.is_some());

        assert!(
            run_frame(
                &ctx,
                &mut score_input,
                &mut input_text,
                vec![key_press(egui::Key::Enter)]
            )
            .is_none()
        );
        assert_eq!(ctx.memory(|memory| memory.focused()), focused_input);
    }
}
