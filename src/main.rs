// No console window next to the app in release builds on Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::sync::Arc;

use eframe::egui;
use eframe::egui_wgpu::{WgpuConfiguration, WgpuSetup, WgpuSetupCreateNew};
use eframe::wgpu;
use worship_pads::ui::WorshipPadsApp;

const ICON_SIZE: u32 = 64;

/// A warm amber dot, drawn here so the app ships without image files.
fn app_icon() -> egui::IconData {
    let center = (ICON_SIZE as f32 - 1.0) / 2.0;
    let mut rgba_pixels = Vec::with_capacity((ICON_SIZE * ICON_SIZE * 4) as usize);
    for pixel_row in 0..ICON_SIZE {
        for pixel_column in 0..ICON_SIZE {
            let distance_from_center =
                ((pixel_column as f32 - center).powi(2) + (pixel_row as f32 - center).powi(2)).sqrt() / center;
            let brightness = (1.0 - distance_from_center * 0.45).clamp(0.0, 1.0);
            let coverage = ((1.0 - distance_from_center) * center).clamp(0.0, 1.0);
            rgba_pixels.extend_from_slice(&[
                (255.0 * brightness) as u8,
                (200.0 * brightness) as u8,
                (110.0 * brightness) as u8,
                (255.0 * coverage) as u8,
            ]);
        }
    }
    egui::IconData { rgba: rgba_pixels, width: ICON_SIZE, height: ICON_SIZE }
}

/// A few panels and sliders need neither the discrete GPU nor large up-front memory blocks.
fn lean_graphics_options() -> WgpuConfiguration {
    let mut graphics_setup = WgpuSetupCreateNew::without_display_handle();
    graphics_setup.power_preference = wgpu::PowerPreference::LowPower;
    let default_device_descriptor = graphics_setup.device_descriptor.clone();
    graphics_setup.device_descriptor = Arc::new(move |graphics_adapter| wgpu::DeviceDescriptor {
        memory_hints: wgpu::MemoryHints::MemoryUsage,
        ..default_device_descriptor(graphics_adapter)
    });
    WgpuConfiguration { wgpu_setup: WgpuSetup::CreateNew(graphics_setup), ..Default::default() }
}

fn main() -> eframe::Result {
    let native_options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Worship Pads")
            .with_inner_size([1180.0, 780.0])
            .with_min_inner_size([760.0, 560.0])
            .with_icon(Arc::new(app_icon())),
        centered: true,
        wgpu_options: lean_graphics_options(),
        // Fonts are installed by the app itself, including a symbol font for ♭.
        system_font_fallback: false,
        ..Default::default()
    };
    eframe::run_native(
        "Worship Pads",
        native_options,
        Box::new(|creation_context| Ok(Box::new(WorshipPadsApp::new(creation_context)))),
    )
}
