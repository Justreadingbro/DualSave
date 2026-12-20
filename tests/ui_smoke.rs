mod common;

use common::*;
use dualsave::app::DualSaveApp;
use dualsave::backups::BackupReason;
use dualsave::config::AppConfig;
use eframe::egui;
use std::time::Duration;

fn run_frames(app: &mut DualSaveApp, ctx: &egui::Context, frames: usize, width: f32) {
    for i in 0..frames {
        let input = egui::RawInput {
            time: Some(i as f64 * 0.05),
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(width, 700.0),
            )),
            ..Default::default()
        };
        let out = ctx.run(input, |ctx| app.ui_frame(ctx));
        assert!(!out.shapes.is_empty());
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn every_page_renders_with_data_in_both_themes_and_widths() {
    for dark in [true, false] {
        for width in [900.0_f32, 1500.0] {
            let e = env();
            write_saves(&e.target, &[("SGTA50000", "one"), ("SGTA50001", "two")]);
            e.ctx
                .import_from_active("A very long profile name truncated!!!!")
                .unwrap();
            e.ctx.create_profile("Second", IDENTITY).unwrap();
            e.ctx.manual_backup(BackupReason::Manual).unwrap();
            let paths = e.ctx.paths.clone();
            let cfg = AppConfig {
                dark_theme: dark,
                cloud_warning_acknowledged: true,
                ..AppConfig::default()
            };
            let ctx = egui::Context::default();
            let mut app = DualSaveApp::with_context(&ctx, paths, cfg);
            run_frames(&mut app, &ctx, 12, width);
            for page in 1..=6 {
                let input = egui::RawInput {
                    modifiers: egui::Modifiers::CTRL,
                    events: vec![egui::Event::Key {
                        key: [
                            egui::Key::Num1,
                            egui::Key::Num2,
                            egui::Key::Num3,
                            egui::Key::Num4,
                            egui::Key::Num5,
                            egui::Key::Num6,
                        ][page - 1],
                        physical_key: None,
                        pressed: true,
                        repeat: false,
                        modifiers: egui::Modifiers::CTRL,
                    }],
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::pos2(0.0, 0.0),
                        egui::vec2(width, 700.0),
                    )),
                    ..Default::default()
                };
                let _ = ctx.run(input, |ctx| app.ui_frame(ctx));
                run_frames(&mut app, &ctx, 6, width);
            }
        }
    }
}

#[test]
fn empty_state_and_cloud_dialog_render() {
    let e = env();
    let ctx = egui::Context::default();
    let mut app = DualSaveApp::with_context(&ctx, e.ctx.paths.clone(), AppConfig::default());
    run_frames(&mut app, &ctx, 10, 1000.0);
}
