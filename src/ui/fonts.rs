use eframe::egui;

const FONT_SCALE: f32 = 1.2;
// 優先順位順のフォントパス
const FONT_PATHS: &[&str] = &[
    "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
    "/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc",
    "C:\\Windows\\Fonts\\meiryo.ttc",
];

pub fn setup_custom_fonts(ctx: &egui::Context) {
    // 現在のフォント設定を取得
    let mut fonts = egui::FontDefinitions::default();

    let mut font_data_loaded = false;
    for path in FONT_PATHS {
        // パス確認
        if let Ok(font_data) = std::fs::read(path) {
            fonts.font_data.insert(
                "my_font".to_owned(),
                egui::FontData::from_owned(font_data)
                    .tweak(egui::FontTweak {
                        scale: FONT_SCALE,
                        ..Default::default()
                    })
                    .into(),
            );
            font_data_loaded = true;
            break;
        }
    }

    if font_data_loaded {
        fonts
            .families
            .get_mut(&egui::FontFamily::Proportional)
            .unwrap()
            .insert(0, "my_font".to_owned());
        fonts
            .families
            .get_mut(&egui::FontFamily::Monospace)
            .unwrap()
            .insert(0, "my_font".to_owned());
        ctx.set_fonts(fonts);
    } else {
        println!("日本語フォントが見つかりませんでした。");
    }
}
