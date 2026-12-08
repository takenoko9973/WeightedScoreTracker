#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod application;
mod domain;
mod infrastructure;
mod ui;

use app::WeightedScoreTracker;
use eframe::egui;
use ui::fonts::setup_custom_fonts;

const WINDOW_WIDTH: f32 = 1000.0;
const WINDOW_HEIGHT: f32 = 600.0;

fn main() -> eframe::Result<()> {
    let mut options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([WINDOW_WIDTH, WINDOW_HEIGHT]),
        ..Default::default()
    };

    // 検証環境では Vulkan と DX12 でウィンドウ移動がカクつくため、wgpu のバックエンドを GL に固定する。
    let eframe::egui_wgpu::WgpuSetup::CreateNew(ref mut setup) = options.wgpu_options.wgpu_setup
    else {
        unreachable!("既定の wgpu 設定は新規インスタンスを作成する");
    };
    setup.instance_descriptor.backends = eframe::wgpu::Backends::GL;

    eframe::run_native(
        "Weighted Score Tracker",
        options,
        Box::new(|cc| {
            setup_custom_fonts(&cc.egui_ctx);
            Ok(Box::new(WeightedScoreTracker::new(cc)))
        }),
    )
}
