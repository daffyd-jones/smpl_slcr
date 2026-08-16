// // use crate::synth::{SampleData, VoicePool};
// // use crate::SampleSynthParams;
// // use nih_plug::prelude::*;
// // use nih_plug_egui::egui::{self};
// // use parking_lot::RwLock;
// // use std::sync::Arc;

// use crate::synth::{SampleData, PEAK_BLOCK};
// use crate::{PlayheadState, SampleSynthParams};
// use nih_plug::prelude::*;
// use nih_plug_egui::egui::{self};
// use parking_lot::RwLock;
// use std::sync::Arc;

// /// Pixels either side of a marker line that count as "grabbing" it.
// const MARKER_GRAB_PX: f32 = 8.0;
// /// Marker-drag movement multiplier while Shift is held.
// const FINE_DRAG_SCALE: f32 = 0.1;
// /// At maximum zoom, roughly this many samples span the panel.
// const MIN_VISIBLE_SAMPLES: f32 = 64.0;
// const MAX_WAVE_ZOOM: f32 = 4000.0;

use crate::synth::{
    quantize_semitones, quantize_speed, speed_to_semitones, SampleData, PEAK_BLOCK,
};
use crate::{PlayheadState, SampleSynthParams};
use nih_plug::prelude::*;
use nih_plug_egui::egui::{self};
use parking_lot::RwLock;
use std::sync::Arc;

/// Pixels either side of a marker line that count as "grabbing" it.
const MARKER_GRAB_PX: f32 = 8.0;
/// Marker-drag movement multiplier while Shift is held.
const FINE_DRAG_SCALE: f32 = 0.1;
/// At maximum zoom, roughly this many samples span the panel.
const MIN_VISIBLE_SAMPLES: f32 = 64.0;
const MAX_WAVE_ZOOM: f32 = 4000.0;
/// Uniform padding between the window edge and all content.
const WINDOW_PADDING: i8 = 12;
/// Approximate width of one knob column (knob + label + value text).
const KNOB_COL_W: f32 = 50.0;
/// Don't draw beat/bar lines closer together than this.
const MIN_BEAT_SPACING_PX: f64 = 6.0;

mod palette {
    use nih_plug_egui::egui::Color32;
    pub const BG_DARK: Color32 = Color32::from_rgb(18, 20, 26);
    pub const BG_PANEL: Color32 = Color32::from_rgb(26, 29, 38);
    pub const BG_WIDGET: Color32 = Color32::from_rgb(34, 38, 50);
    pub const BORDER: Color32 = Color32::from_rgb(52, 57, 75);
    pub const ACCENT_BLUE: Color32 = Color32::from_rgb(92, 168, 255);
    pub const ACCENT_TEAL: Color32 = Color32::from_rgb(72, 210, 190);
    pub const ACCENT_AMBER: Color32 = Color32::from_rgb(255, 192, 72);
    pub const ACCENT_RED: Color32 = Color32::from_rgb(230, 90, 80);
    pub const ACCENT_GREEN: Color32 = Color32::from_rgb(80, 210, 110);
    pub const TEXT_PRIMARY: Color32 = Color32::from_rgb(215, 220, 232);
    pub const TEXT_DIM: Color32 = Color32::from_rgb(110, 118, 140);
    // pub const WAVEFORM_INACTIVE: Color32 = Color32::from_rgba_premultiplied(60, 80, 120, 160);
    // pub const WAVEFORM_ACTIVE: Color32 = Color32::from_rgb(92, 168, 255);
    pub const WAVEFORM_INACTIVE: Color32 = Color32::from_rgb(70, 80, 105);
    pub const WAVEFORM_ACTIVE: Color32 = Color32::from_rgb(92, 168, 255);
    pub const WAVE_CENTER_LINE: Color32 = Color32::from_rgb(48, 53, 70);
    // Premultiplied ≈ ACCENT_BLUE at ~9% alpha.
    pub const REGION_TINT: Color32 = Color32::from_rgba_premultiplied(8, 14, 22, 22);
    pub const PLAYHEAD: Color32 = Color32::from_rgb(255, 192, 72);
    // Beat grid (premultiplied alpha).
    pub const BEAT_LINE: Color32 = Color32::from_rgba_premultiplied(55, 58, 66, 70);
    pub const BAR_LINE: Color32 = Color32::from_rgba_premultiplied(120, 120, 130, 140);
}

// pub fn build_ui(
//     ctx: &egui::Context,
//     setter: &ParamSetter,
//     params: &Arc<SampleSynthParams>,
//     sample_data: &Arc<RwLock<Option<SampleData>>>,
//     load_requested: &mut bool,
// ) {
//     let mut style = (*ctx.style()).clone();
//     style.visuals.window_fill = palette::BG_DARK;
//     style.visuals.panel_fill = palette::BG_DARK;
//     style.visuals.override_text_color = Some(palette::TEXT_PRIMARY);
//     style.visuals.widgets.inactive.bg_fill = palette::BG_WIDGET;
//     style.visuals.widgets.hovered.bg_fill = egui::Color32::from_rgb(44, 50, 66);
//     style.visuals.widgets.active.bg_fill = egui::Color32::from_rgb(52, 60, 80);
//     ctx.set_style(style);

//     let mut selected = params.selected_voice.lock();

//     egui::CentralPanel::default()
//         .frame(egui::Frame::new().fill(palette::BG_DARK))
//         .show(ctx, |ui| {
//             ui.set_width(ui.available_width());
//             ui.add_space(8.0);

//             ui.horizontal(|ui| {
//                 ui.add_space(12.0);
//                 ui.label(
//                     egui::RichText::new("Sample Slicer")
//                         .size(14.0)
//                         .color(palette::ACCENT_BLUE)
//                         .strong(),
//                 );
//             });
//             ui.add_space(8.0);
//             ui.separator();
//             ui.add_space(8.0);

//             ui.horizontal(|ui| {
//                 ui.add_space(12.0);
//                 let sample_guard = sample_data.read();
//                 let sample_ref = sample_guard.as_ref();
//                 draw_waveform_panel(ui, sample_ref, params, *selected);
//                 ui.add_space(12.0);
//             });
//             ui.add_space(8.0);

//             ui.horizontal(|ui| {
//                 ui.add_space(12.0);
//                 let btn = egui::Button::new(
//                     egui::RichText::new("⏧  Load Sample")
//                         .size(12.0)
//                         .color(palette::TEXT_PRIMARY),
//                 )
//                 .fill(palette::BG_WIDGET)
//                 .stroke(egui::Stroke::new(1.0, palette::ACCENT_BLUE))
//                 .min_size(egui::vec2(130.0, 28.0));
//                 if ui.add(btn).clicked() {
//                     *load_requested = true;
//                 }
//                 {
//                     let sample_guard = sample_data.read();
//                     if let Some(s) = sample_guard.as_ref() {
//                         ui.add_space(10.0);
//                         ui.label(
//                             egui::RichText::new(format!("● {}", s.name))
//                                 .size(11.0)
//                                 .color(palette::ACCENT_GREEN),
//                         );
//                     }
//                 }
//             });
//             ui.add_space(12.0);

//             ui.separator();
//             ui.add_space(10.0);

//             ui.horizontal(|ui| {
//                 ui.add_space(12.0);
//                 for i in 0..8 {
//                     let is_selected = *selected == i;
//                     let btn_text = format!("{}", i + 1);
//                     let btn_color = if is_selected {
//                         palette::ACCENT_BLUE
//                     } else {
//                         palette::TEXT_DIM
//                     };
//                     let btn = egui::Button::new(
//                         egui::RichText::new(&btn_text)
//                             .size(12.0)
//                             .color(btn_color)
//                             .strong(),
//                     )
//                     .fill(palette::BG_WIDGET)
//                     .stroke(egui::Stroke::new(1.5, btn_color))
//                     .min_size(egui::vec2(40.0, 28.0));
//                     if ui.add(btn).clicked() {
//                         *selected = i;
//                     }
//                 }
//                 ui.add_space(20.0);
//                 ui.label(
//                     egui::RichText::new("MASTER VOL")
//                         .size(10.0)
//                         .color(palette::TEXT_DIM)
//                         .strong(),
//                 );
//                 let mut master_val = params.master_volume.unmodulated_plain_value();
//                 if ui
//                     .add(egui::Slider::new(&mut master_val, 0.0..=1.2).show_value(false))
//                     .changed()
//                 {
//                     setter.begin_set_parameter(&params.master_volume);
//                     setter.set_parameter(&params.master_volume, master_val);
//                     setter.end_set_parameter(&params.master_volume);
//                 }
//             });
//             ui.add_space(12.0);

//             ui.separator();
//             ui.add_space(10.0);
//             match *selected {
//                 0 => draw_voice_controls(ui, setter, params, 0),
//                 1 => draw_voice_controls(ui, setter, params, 1),
//                 2 => draw_voice_controls(ui, setter, params, 2),
//                 3 => draw_voice_controls(ui, setter, params, 3),
//                 4 => draw_voice_controls(ui, setter, params, 4),
//                 5 => draw_voice_controls(ui, setter, params, 5),
//                 6 => draw_voice_controls(ui, setter, params, 6),
//                 7 => draw_voice_controls(ui, setter, params, 7),
//                 _ => {}
//             }
//         });
// }

// pub fn build_ui(
//     ctx: &egui::Context,
//     setter: &ParamSetter,
//     params: &Arc<SampleSynthParams>,
//     sample_data: &Arc<RwLock<Option<SampleData>>>,
//     playheads: &PlayheadState,
//     load_requested: &mut bool,
// ) {
//     let mut style = (*ctx.style()).clone();
//     style.visuals.window_fill = palette::BG_DARK;
//     style.visuals.panel_fill = palette::BG_DARK;
//     style.visuals.override_text_color = Some(palette::TEXT_PRIMARY);
//     style.visuals.widgets.inactive.bg_fill = palette::BG_WIDGET;
//     style.visuals.widgets.hovered.bg_fill = egui::Color32::from_rgb(44, 50, 66);
//     style.visuals.widgets.active.bg_fill = egui::Color32::from_rgb(52, 60, 80);
//     ctx.set_style(style);

//     let mut selected = params.selected_voice.lock();

//     egui::CentralPanel::default()
//         .frame(egui::Frame::new().fill(palette::BG_DARK))
//         .show(ctx, |ui| {
//             ui.set_width(ui.available_width());
//             ui.add_space(8.0);
//             ui.horizontal(|ui| {
//                 ui.add_space(12.0);
//                 ui.label(
//                     egui::RichText::new("Sample Slicer")
//                         .size(14.0)
//                         .color(palette::ACCENT_BLUE)
//                         .strong(),
//                 );
//             });
//             ui.add_space(8.0);
//             ui.separator();
//             ui.add_space(8.0);

//             ui.horizontal(|ui| {
//                 ui.add_space(12.0);
//                 let sample_guard = sample_data.read();
//                 let sample_ref = sample_guard.as_ref();
//                 draw_waveform_panel(ui, setter, sample_ref, params, playheads, *selected);
//                 ui.add_space(12.0);
//             });

//             ui.add_space(8.0);
//             ui.horizontal(|ui| {
//                 ui.add_space(12.0);
//                 let btn = egui::Button::new(
//                     egui::RichText::new("⏧  Load Sample")
//                         .size(12.0)
//                         .color(palette::TEXT_PRIMARY),
//                 )
//                 .fill(palette::BG_WIDGET)
//                 .stroke(egui::Stroke::new(1.0, palette::ACCENT_BLUE))
//                 .min_size(egui::vec2(130.0, 28.0));
//                 if ui.add(btn).clicked() {
//                     *load_requested = true;
//                 }
//                 {
//                     let sample_guard = sample_data.read();
//                     if let Some(s) = sample_guard.as_ref() {
//                         ui.add_space(10.0);
//                         ui.label(
//                             egui::RichText::new(format!("● {}", s.name))
//                                 .size(11.0)
//                                 .color(palette::ACCENT_GREEN),
//                         );
//                     }
//                 }
//             });

//             ui.add_space(12.0);
//             ui.separator();
//             ui.add_space(10.0);

//             ui.horizontal(|ui| {
//                 ui.add_space(12.0);
//                 for i in 0..8 {
//                     let is_selected = *selected == i;
//                     let btn_text = format!("{}", i + 1);
//                     let btn_color = if is_selected {
//                         palette::ACCENT_BLUE
//                     } else {
//                         palette::TEXT_DIM
//                     };
//                     let btn = egui::Button::new(
//                         egui::RichText::new(&btn_text)
//                             .size(12.0)
//                             .color(btn_color)
//                             .strong(),
//                     )
//                     .fill(palette::BG_WIDGET)
//                     .stroke(egui::Stroke::new(1.5, btn_color))
//                     .min_size(egui::vec2(40.0, 28.0));
//                     if ui.add(btn).clicked() {
//                         *selected = i;
//                     }
//                 }
//                 ui.add_space(20.0);
//                 ui.label(
//                     egui::RichText::new("MASTER VOL")
//                         .size(10.0)
//                         .color(palette::TEXT_DIM)
//                         .strong(),
//                 );
//                 let mut master_val = params.master_volume.unmodulated_plain_value();
//                 if ui
//                     .add(egui::Slider::new(&mut master_val, 0.0..=1.2).show_value(false))
//                     .changed()
//                 {
//                     setter.begin_set_parameter(&params.master_volume);
//                     setter.set_parameter(&params.master_volume, master_val);
//                     setter.end_set_parameter(&params.master_volume);
//                 }
//             });

//             ui.add_space(12.0);
//             ui.separator();
//             ui.add_space(10.0);

//             draw_voice_controls(ui, setter, params, (*selected).min(7));
//         });
// }

pub fn build_ui(
    ctx: &egui::Context,
    setter: &ParamSetter,
    params: &Arc<SampleSynthParams>,
    sample_data: &Arc<RwLock<Option<SampleData>>>,
    playheads: &PlayheadState,
    load_requested: &mut bool,
) {
    let mut style = (*ctx.style()).clone();
    style.visuals.window_fill = palette::BG_DARK;
    style.visuals.panel_fill = palette::BG_DARK;
    style.visuals.override_text_color = Some(palette::TEXT_PRIMARY);
    style.visuals.widgets.inactive.bg_fill = palette::BG_WIDGET;
    style.visuals.widgets.hovered.bg_fill = egui::Color32::from_rgb(44, 50, 66);
    style.visuals.widgets.active.bg_fill = egui::Color32::from_rgb(52, 60, 80);
    ctx.set_style(style);

    let mut selected = params.selected_voice.lock();
    *selected = (*selected).min(7);

    // All edge padding comes from this one margin, so every side matches.
    egui::CentralPanel::default()
        .frame(
            egui::Frame::new()
                .fill(palette::BG_DARK)
                .inner_margin(egui::Margin::same(WINDOW_PADDING)),
        )
        .show(ctx, |ui| {
            ui.label(
                egui::RichText::new("Sample Slicer")
                    .size(14.0)
                    .color(palette::ACCENT_BLUE)
                    .strong(),
            );
            ui.add_space(6.0);
            ui.separator();
            ui.add_space(8.0);

            {
                let sample_guard = sample_data.read();
                draw_waveform_panel(
                    ui,
                    setter,
                    sample_guard.as_ref(),
                    params,
                    playheads,
                    *selected,
                );
            }

            ui.add_space(8.0);
            ui.horizontal(|ui| {
                let btn = egui::Button::new(
                    egui::RichText::new("⏧  Load Sample")
                        .size(12.0)
                        .color(palette::TEXT_PRIMARY),
                )
                .fill(palette::BG_WIDGET)
                .stroke(egui::Stroke::new(1.0, palette::ACCENT_BLUE))
                .min_size(egui::vec2(130.0, 28.0));
                if ui.add(btn).clicked() {
                    *load_requested = true;
                }
                let sample_guard = sample_data.read();
                if let Some(s) = sample_guard.as_ref() {
                    ui.add_space(10.0);
                    ui.label(
                        egui::RichText::new(format!("● {}", s.name))
                            .size(11.0)
                            .color(palette::ACCENT_GREEN),
                    );
                }
            });

            ui.add_space(10.0);
            ui.separator();
            ui.add_space(8.0);

            ui.horizontal(|ui| {
                for i in 0..8 {
                    let is_selected = *selected == i;
                    let btn_color = if is_selected {
                        palette::ACCENT_BLUE
                    } else {
                        palette::TEXT_DIM
                    };
                    let btn = egui::Button::new(
                        egui::RichText::new(format!("{}", i + 1))
                            .size(12.0)
                            .color(btn_color)
                            .strong(),
                    )
                    .fill(palette::BG_WIDGET)
                    .stroke(egui::Stroke::new(1.5, btn_color))
                    .min_size(egui::vec2(40.0, 28.0));
                    if ui.add(btn).clicked() {
                        *selected = i;
                    }
                }
                ui.add_space(20.0);
                ui.label(
                    egui::RichText::new("MASTER VOL")
                        .size(10.0)
                        .color(palette::TEXT_DIM)
                        .strong(),
                );
                let mut master_val = params.master_volume.unmodulated_plain_value();
                if ui
                    .add(egui::Slider::new(&mut master_val, 0.0..=1.2).show_value(false))
                    .changed()
                {
                    setter.begin_set_parameter(&params.master_volume);
                    setter.set_parameter(&params.master_volume, master_val);
                    setter.end_set_parameter(&params.master_volume);
                }
            });

            ui.add_space(10.0);
            ui.separator();
            ui.add_space(8.0);

            draw_voice_controls(ui, setter, params, *selected);
        });
}

// fn draw_voice_controls(
//     ui: &mut egui::Ui,
//     setter: &ParamSetter,
//     params: &Arc<SampleSynthParams>,
//     voice_idx: usize,
// ) {
//     let (
//         start,
//         end,
//         speed,
//         loop_param,
//         reverse,
//         hold,
//         filter_cutoff,
//         filter_q,
//         volume,
//         grain_size,
//         grain_pitch,
//         grain_density,
//         grain_spray,
//         grain_feedback,
//         grain_direction,
//         grain_mix,
//     ) = match voice_idx {
//         0 => (
//             &params.v0_start,
//             &params.v0_end,
//             &params.v0_speed,
//             &params.v0_loop,
//             &params.v0_reverse,
//             &params.v0_hold,
//             &params.v0_filter_cutoff,
//             &params.v0_filter_q,
//             &params.v0_volume,
//             &params.v0_grain_size,
//             &params.v0_grain_pitch,
//             &params.v0_grain_density,
//             &params.v0_grain_spray,
//             &params.v0_grain_feedback,
//             &params.v0_grain_direction,
//             &params.v0_grain_mix,
//         ),
//         1 => (
//             &params.v1_start,
//             &params.v1_end,
//             &params.v1_speed,
//             &params.v1_loop,
//             &params.v1_reverse,
//             &params.v1_hold,
//             &params.v1_filter_cutoff,
//             &params.v1_filter_q,
//             &params.v1_volume,
//             &params.v1_grain_size,
//             &params.v1_grain_pitch,
//             &params.v1_grain_density,
//             &params.v1_grain_spray,
//             &params.v1_grain_feedback,
//             &params.v1_grain_direction,
//             &params.v1_grain_mix,
//         ),
//         2 => (
//             &params.v2_start,
//             &params.v2_end,
//             &params.v2_speed,
//             &params.v2_loop,
//             &params.v2_reverse,
//             &params.v2_hold,
//             &params.v2_filter_cutoff,
//             &params.v2_filter_q,
//             &params.v2_volume,
//             &params.v2_grain_size,
//             &params.v2_grain_pitch,
//             &params.v2_grain_density,
//             &params.v2_grain_spray,
//             &params.v2_grain_feedback,
//             &params.v2_grain_direction,
//             &params.v2_grain_mix,
//         ),
//         3 => (
//             &params.v3_start,
//             &params.v3_end,
//             &params.v3_speed,
//             &params.v3_loop,
//             &params.v3_reverse,
//             &params.v3_hold,
//             &params.v3_filter_cutoff,
//             &params.v3_filter_q,
//             &params.v3_volume,
//             &params.v3_grain_size,
//             &params.v3_grain_pitch,
//             &params.v3_grain_density,
//             &params.v3_grain_spray,
//             &params.v3_grain_feedback,
//             &params.v3_grain_direction,
//             &params.v3_grain_mix,
//         ),
//         4 => (
//             &params.v4_start,
//             &params.v4_end,
//             &params.v4_speed,
//             &params.v4_loop,
//             &params.v4_reverse,
//             &params.v4_hold,
//             &params.v4_filter_cutoff,
//             &params.v4_filter_q,
//             &params.v4_volume,
//             &params.v4_grain_size,
//             &params.v4_grain_pitch,
//             &params.v4_grain_density,
//             &params.v4_grain_spray,
//             &params.v4_grain_feedback,
//             &params.v4_grain_direction,
//             &params.v4_grain_mix,
//         ),
//         5 => (
//             &params.v5_start,
//             &params.v5_end,
//             &params.v5_speed,
//             &params.v5_loop,
//             &params.v5_reverse,
//             &params.v5_hold,
//             &params.v5_filter_cutoff,
//             &params.v5_filter_q,
//             &params.v5_volume,
//             &params.v5_grain_size,
//             &params.v5_grain_pitch,
//             &params.v5_grain_density,
//             &params.v5_grain_spray,
//             &params.v5_grain_feedback,
//             &params.v5_grain_direction,
//             &params.v5_grain_mix,
//         ),
//         6 => (
//             &params.v6_start,
//             &params.v6_end,
//             &params.v6_speed,
//             &params.v6_loop,
//             &params.v6_reverse,
//             &params.v6_hold,
//             &params.v6_filter_cutoff,
//             &params.v6_filter_q,
//             &params.v6_volume,
//             &params.v6_grain_size,
//             &params.v6_grain_pitch,
//             &params.v6_grain_density,
//             &params.v6_grain_spray,
//             &params.v6_grain_feedback,
//             &params.v6_grain_direction,
//             &params.v6_grain_mix,
//         ),
//         _ => (
//             &params.v7_start,
//             &params.v7_end,
//             &params.v7_speed,
//             &params.v7_loop,
//             &params.v7_reverse,
//             &params.v7_hold,
//             &params.v7_filter_cutoff,
//             &params.v7_filter_q,
//             &params.v7_volume,
//             &params.v7_grain_size,
//             &params.v7_grain_pitch,
//             &params.v7_grain_density,
//             &params.v7_grain_spray,
//             &params.v7_grain_feedback,
//             &params.v7_grain_direction,
//             &params.v7_grain_mix,
//         ),
//     };
//     let available_height = ui.available_height();
//     let gap = 10.0;
//     let left_margin = 12.0;
//     let right_margin = 12.0;

//     let available = ui.available_width();

//     let usable = available - gap - left_margin - right_margin;

//     let left_width = usable * 0.53;
//     let right_width = usable * 0.35;
//     ui.horizontal(|ui| {
//         ui.allocate_ui(egui::vec2(left_width, available_height), |ui| {
//             egui::Frame::new()
//                 .fill(palette::BG_PANEL)
//                 .corner_radius(6.0)
//                 .inner_margin(egui::Margin::symmetric(40, 30))
//                 .outer_margin(egui::Margin {
//                     left: 15,
//                     right: 0,
//                     top: 4,
//                     bottom: 14,
//                 })
//                 .stroke(egui::Stroke::new(1.0, palette::BORDER))
//                 .show(ui, |ui| {
//                     ui.set_width(ui.available_width());
//                     ui.set_height(ui.available_height());
//                     ui.vertical(|ui| {
//                         ui.horizontal(|ui| {
//                             ui.label(
//                                 egui::RichText::new("SAMPLE REGION")
//                                     .size(11.5)
//                                     .color(palette::TEXT_DIM)
//                                     .strong(),
//                             );
//                             ui.add_space(90.0);
//                             ui.label(
//                                 egui::RichText::new("FILTER")
//                                     .size(11.5)
//                                     .color(palette::TEXT_DIM)
//                                     .strong(),
//                             );
//                             ui.add_space(93.0);
//                             ui.label(
//                                 egui::RichText::new("OUTPUT")
//                                     .size(11.5)
//                                     .color(palette::TEXT_DIM)
//                                     .strong(),
//                             );
//                         });
//                         ui.add_space(28.0);
//                         ui.horizontal(|ui| {
//                             simple_knob(ui, setter, start, "Start", palette::ACCENT_GREEN);
//                             simple_knob(ui, setter, end, "End", palette::ACCENT_RED);
//                             simple_knob(ui, setter, speed, "Speed", palette::ACCENT_BLUE);
//                             ui.add_space(6.0);
//                             ui.separator();
//                             ui.add_space(6.0);
//                             simple_knob(ui, setter, filter_cutoff, "Cutoff", palette::ACCENT_TEAL);
//                             simple_knob(ui, setter, filter_q, "Resonance", palette::ACCENT_TEAL);
//                             ui.add_space(6.0);
//                             ui.separator();
//                             ui.add_space(6.0);
//                             simple_knob(ui, setter, volume, "Volume", palette::ACCENT_BLUE);
//                         });
//                         ui.add_space(32.0);
//                         ui.horizontal(|ui| {
//                             let mut loop_val = loop_param.value();
//                             if ui.checkbox(&mut loop_val, "Loop").changed() {
//                                 setter.set_parameter(loop_param, loop_val);
//                             }
//                             ui.add_space(8.0);
//                             let mut reverse_val = reverse.value();
//                             if ui.checkbox(&mut reverse_val, "Reverse").changed() {
//                                 setter.set_parameter(reverse, reverse_val);
//                             }
//                             ui.add_space(8.0);
//                             let mut hold_val = hold.value();
//                             if ui.checkbox(&mut hold_val, "Hold").changed() {
//                                 setter.set_parameter(hold, hold_val);
//                             }
//                         });
//                     });
//                 });
//         });
//         ui.add_space(gap);
//         ui.allocate_ui(egui::vec2(right_width, available_height), |ui| {
//             egui::Frame::new()
//                 .fill(palette::BG_PANEL)
//                 .corner_radius(6.0)
//                 .inner_margin(egui::Margin::symmetric(40, 30))
//                 .outer_margin(egui::Margin {
//                     left: 0,
//                     right: 12,
//                     top: 4,
//                     bottom: 14,
//                 })
//                 .stroke(egui::Stroke::new(1.0, palette::BORDER))
//                 .show(ui, |ui| {
//                     ui.set_width(right_width);
//                     ui.set_height(ui.available_height());
//                     ui.vertical(|ui| {
//                         ui.label(
//                             egui::RichText::new("GRANULAR SYNTH")
//                                 .size(11.5)
//                                 .color(palette::TEXT_DIM)
//                                 .strong(),
//                         );
//                         ui.add_space(28.0);
//                         ui.horizontal(|ui| {
//                             let knob_count = 6;
//                             let knob_width = 55.0; // whatever your knob occupies

//                             let total_knob_width = knob_width * knob_count as f32;
//                             let remaining = (ui.available_width() - total_knob_width).max(0.0);

//                             let gap = remaining / (knob_count - 1) as f32;

//                             simple_knob(ui, setter, grain_size, "Size", palette::ACCENT_AMBER);
//                             ui.add_space(gap);
//                             simple_knob(ui, setter, grain_pitch, "Pitch", palette::ACCENT_AMBER);
//                             ui.add_space(gap);
//                             simple_knob(
//                                 ui,
//                                 setter,
//                                 grain_density,
//                                 "Density",
//                                 palette::ACCENT_AMBER,
//                             );
//                             ui.add_space(gap);
//                             simple_knob(ui, setter, grain_spray, "Spray", palette::ACCENT_AMBER);
//                             ui.add_space(gap);
//                             simple_knob(
//                                 ui,
//                                 setter,
//                                 grain_feedback,
//                                 "Feedback",
//                                 palette::ACCENT_AMBER,
//                             );
//                             ui.add_space(gap);
//                             simple_knob(ui, setter, grain_mix, "Mix", palette::ACCENT_TEAL);
//                         });
//                         ui.add_space(28.0);
//                         ui.vertical(|ui| {
//                             ui.label(
//                                 egui::RichText::new("Direction")
//                                     .size(10.5)
//                                     .color(palette::TEXT_DIM),
//                             );
//                             ui.add_space(10.0);
//                             ui.horizontal(|ui| {
//                                 for dir_val in 0..=2 {
//                                     let label = match dir_val {
//                                         0 => "->",
//                                         1 => "<-",
//                                         _ => "<>",
//                                     };
//                                     if ui.button(label).clicked() {
//                                         setter.set_parameter(grain_direction, dir_val);
//                                     }
//                                     ui.add_space(8.0);
//                                 }
//                             });
//                         });
//                     });
//                 });
//         });
//     });
// }

fn draw_voice_controls(
    ui: &mut egui::Ui,
    setter: &ParamSetter,
    params: &SampleSynthParams,
    voice_idx: usize,
) {
    let voice = voice_controls(params, voice_idx);

    let gap = ui.spacing().item_spacing.x;
    let total_w = ui.available_width();
    let total_h = ui.available_height();
    let left_w = ((total_w - gap) * 0.55).floor();
    let right_w = (total_w - gap - left_w).floor();

    ui.horizontal_top(|ui| {
        ui.allocate_ui_with_layout(
            egui::vec2(left_w, total_h),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                panel_frame().show(ui, |ui| {
                    ui.set_min_size(ui.available_size());
                    draw_sampler_panel(ui, setter, &voice);
                });
            },
        );
        ui.allocate_ui_with_layout(
            egui::vec2(right_w, total_h),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                panel_frame().show(ui, |ui| {
                    ui.set_min_size(ui.available_size());
                    draw_granular_panel(ui, setter, &voice);
                });
            },
        );
    });
}

fn panel_frame() -> egui::Frame {
    egui::Frame::new()
        .fill(palette::BG_PANEL)
        .corner_radius(6.0)
        .inner_margin(egui::Margin::symmetric(20, 16))
        .stroke(egui::Stroke::new(1.0, palette::BORDER))
}

fn draw_sampler_panel(ui: &mut egui::Ui, setter: &ParamSetter, v: &VoiceControls) {
    ui.horizontal_top(|ui| {
        knob_section(ui, "SAMPLE REGION", |ui| {
            simple_knob(ui, setter, v.start, "Start", palette::ACCENT_GREEN);
            simple_knob(ui, setter, v.end, "End", palette::ACCENT_RED);
            let quant = if v.speed_step.value() {
                Quantize::SpeedSemitones
            } else {
                Quantize::None
            };
            knob(ui, setter, v.speed, "Speed", palette::ACCENT_BLUE, quant);
        });
        vertical_rule(ui);
        knob_section(ui, "FILTER", |ui| {
            simple_knob(ui, setter, v.filter_cutoff, "Cutoff", palette::ACCENT_TEAL);
            simple_knob(ui, setter, v.filter_q, "Resonance", palette::ACCENT_TEAL);
        });
        vertical_rule(ui);
        knob_section(ui, "OUTPUT", |ui| {
            simple_knob(ui, setter, v.volume, "Volume", palette::ACCENT_BLUE);
        });
    });

    ui.add_space(14.0);
    ui.horizontal(|ui| {
        param_checkbox(ui, setter, v.loop_param, "Loop");
        ui.add_space(6.0);
        param_checkbox(ui, setter, v.reverse, "Reverse");
        ui.add_space(6.0);
        param_checkbox(ui, setter, v.hold, "Hold");
        ui.add_space(18.0);
        if param_checkbox(ui, setter, v.speed_step, "Speed: Pitch Steps") == Some(true) {
            snap_param(setter, v.speed, Quantize::SpeedSemitones);
        }
    });
}

fn draw_granular_panel(ui: &mut egui::Ui, setter: &ParamSetter, v: &VoiceControls) {
    section_title(ui, "GRANULAR SYNTH");
    ui.add_space(10.0);

    ui.horizontal_top(|ui| {
        // Spread the six knobs evenly across whatever width the panel has.
        let knob_count = 6.0;
        let extra = (ui.available_width() - KNOB_COL_W * knob_count).max(0.0);
        ui.spacing_mut().item_spacing.x = (extra / (knob_count - 1.0)).min(24.0);

        simple_knob(ui, setter, v.grain_size, "Size", palette::ACCENT_AMBER);
        let quant = if v.grain_pitch_step.value() {
            Quantize::Semitones
        } else {
            Quantize::None
        };
        knob(
            ui,
            setter,
            v.grain_pitch,
            "Pitch",
            palette::ACCENT_AMBER,
            quant,
        );
        simple_knob(
            ui,
            setter,
            v.grain_density,
            "Density",
            palette::ACCENT_AMBER,
        );
        simple_knob(ui, setter, v.grain_spray, "Spray", palette::ACCENT_AMBER);
        simple_knob(
            ui,
            setter,
            v.grain_feedback,
            "Feedback",
            palette::ACCENT_AMBER,
        );
        simple_knob(ui, setter, v.grain_mix, "Mix", palette::ACCENT_TEAL);
    });

    ui.add_space(14.0);
    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new("Direction")
                .size(10.5)
                .color(palette::TEXT_DIM),
        );
        ui.add_space(6.0);

        let current = v.grain_direction.value();
        for (dir_val, text) in [(0, "->"), (1, "<-"), (2, "<>")] {
            let is_current = current == dir_val;
            let (fg, border) = if is_current {
                (palette::ACCENT_AMBER, palette::ACCENT_AMBER)
            } else {
                (palette::TEXT_DIM, palette::BORDER)
            };
            let btn = egui::Button::new(egui::RichText::new(text).color(fg).strong())
                .fill(palette::BG_WIDGET)
                .stroke(egui::Stroke::new(1.0, border))
                .min_size(egui::vec2(34.0, 22.0));
            if ui.add(btn).clicked() && !is_current {
                setter.begin_set_parameter(v.grain_direction);
                setter.set_parameter(v.grain_direction, dir_val);
                setter.end_set_parameter(v.grain_direction);
            }
        }

        ui.add_space(18.0);
        if param_checkbox(ui, setter, v.grain_pitch_step, "Pitch Steps") == Some(true) {
            snap_param(setter, v.grain_pitch, Quantize::Semitones);
        }
    });
}

fn section_title(ui: &mut egui::Ui, title: &str) {
    ui.label(
        egui::RichText::new(title)
            .size(11.0)
            .color(palette::TEXT_DIM)
            .strong(),
    );
}

fn knob_section(ui: &mut egui::Ui, title: &str, add_knobs: impl FnOnce(&mut egui::Ui)) {
    ui.vertical(|ui| {
        section_title(ui, title);
        ui.add_space(10.0);
        ui.horizontal_top(add_knobs);
    });
}

fn vertical_rule(ui: &mut egui::Ui) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(13.0, 100.0), egui::Sense::hover());
    let x = rect.center().x;
    ui.painter().line_segment(
        [
            egui::pos2(x, rect.top() + 2.0),
            egui::pos2(x, rect.bottom() - 2.0),
        ],
        egui::Stroke::new(1.0, palette::BORDER),
    );
}

/// Checkbox bound to a `BoolParam`. Returns `Some(new_value)` when toggled.
fn param_checkbox(
    ui: &mut egui::Ui,
    setter: &ParamSetter,
    param: &BoolParam,
    label: &str,
) -> Option<bool> {
    let mut value = param.value();
    if ui.checkbox(&mut value, label).changed() {
        setter.begin_set_parameter(param);
        setter.set_parameter(param, value);
        setter.end_set_parameter(param);
        Some(value)
    } else {
        None
    }
}

/// Snap a param's current value onto the quantizer's grid (used when a step
/// toggle is switched on).
fn snap_param(setter: &ParamSetter, param: &FloatParam, quant: Quantize) {
    let current = param.unmodulated_plain_value();
    let snapped = quant.apply(current);
    if (snapped - current).abs() > f32::EPSILON {
        setter.begin_set_parameter(param);
        setter.set_parameter(param, snapped);
        setter.end_set_parameter(param);
    }
}

// fn simple_knob(
//     ui: &mut egui::Ui,
//     setter: &ParamSetter,
//     param: &FloatParam,
//     label: &str,
//     color: egui::Color32,
// ) {
//     ui.vertical(|ui| {
//         ui.set_max_width(50.0);
//         let normalized = param.unmodulated_normalized_value();
//         let size = 48.0;
//         let (rect, response) =
//             ui.allocate_exact_size(egui::vec2(size, size), egui::Sense::click_and_drag());

//         if response.double_clicked() {
//             setter.begin_set_parameter(param);
//             setter.set_parameter_normalized(param, param.default_normalized_value());
//             setter.end_set_parameter(param);
//         }

//         if response.drag_started() {
//             setter.begin_set_parameter(param);
//         }
//         if response.dragged() {
//             let speed = if ui.input(|i| i.modifiers.shift) {
//                 0.0015
//             } else {
//                 0.005
//             };
//             let delta = -response.drag_delta().y * speed;
//             let new_val = (normalized + delta).clamp(0.0, 1.0);
//             setter.set_parameter_normalized(param, new_val);
//         }
//         if response.drag_stopped() {
//             setter.end_set_parameter(param);
//         }

//         if ui.is_rect_visible(rect) {
//             draw_simple_knob(ui.painter(), rect, normalized, color);
//         }

//         ui.add_space(3.0);
//         ui.label(
//             egui::RichText::new(label)
//                 .size(10.0)
//                 .color(palette::TEXT_DIM),
//         );
//     });
// }

// fn simple_knob(
//     ui: &mut egui::Ui,
//     setter: &ParamSetter,
//     param: &FloatParam,
//     label: &str,
//     color: egui::Color32,
// ) {
//     ui.vertical(|ui| {
//         ui.set_max_width(50.0);
//         let normalized = param.unmodulated_normalized_value();
//         let size = 48.0;
//         let (rect, response) =
//             ui.allocate_exact_size(egui::vec2(size, size), egui::Sense::click_and_drag());

//         if response.double_clicked() {
//             setter.begin_set_parameter(param);
//             setter.set_parameter_normalized(param, param.default_normalized_value());
//             setter.end_set_parameter(param);
//         }
//         if response.drag_started() {
//             setter.begin_set_parameter(param);
//         }
//         if response.dragged() {
//             // Shift (or Ctrl/Cmd) = fine adjustment.
//             let fine = ui.input(|i| i.modifiers.shift || i.modifiers.command);
//             let speed = if fine { 0.0004 } else { 0.003 };
//             let delta = -response.drag_delta().y * speed;
//             if delta != 0.0 {
//                 let new_val = (normalized + delta).clamp(0.0, 1.0);
//                 setter.set_parameter_normalized(param, new_val);
//             }
//         }
//         if response.drag_stopped() {
//             setter.end_set_parameter(param);
//         }

//         if ui.is_rect_visible(rect) {
//             draw_simple_knob(ui.painter(), rect, normalized, color);
//         }

//         response.on_hover_text(format!(
//             "{}: {}\nShift-drag for fine control, double-click to reset",
//             param.name(),
//             param
//         ));

//         ui.add_space(3.0);
//         ui.label(
//             egui::RichText::new(label)
//                 .size(10.0)
//                 .color(palette::TEXT_DIM),
//         );
//     });
// }

#[derive(Clone, Copy, PartialEq, Eq)]
enum Quantize {
    None,
    /// Playback-speed knob locked to exact semitone re-pitches.
    SpeedSemitones,
    /// A knob whose plain value is already in semitones, locked to whole steps.
    Semitones,
}

impl Quantize {
    fn apply(self, plain: f32) -> f32 {
        match self {
            Quantize::None => plain,
            Quantize::SpeedSemitones => quantize_speed(plain),
            Quantize::Semitones => quantize_semitones(plain),
        }
    }

    fn value_text(self, param: &FloatParam) -> String {
        let value = param.unmodulated_plain_value();
        match self {
            Quantize::None => param.to_string(),
            Quantize::SpeedSemitones => format_semitones(speed_to_semitones(value)),
            Quantize::Semitones => format_semitones(value),
        }
    }
}

fn format_semitones(semitones: f32) -> String {
    let st = semitones.round();
    if st == 0.0 {
        "0 st".to_string()
    } else {
        format!("{:+.0} st", st)
    }
}

fn simple_knob(
    ui: &mut egui::Ui,
    setter: &ParamSetter,
    param: &FloatParam,
    label: &str,
    color: egui::Color32,
) {
    knob(ui, setter, param, label, color, Quantize::None);
}

fn knob(
    ui: &mut egui::Ui,
    setter: &ParamSetter,
    param: &FloatParam,
    label: &str,
    color: egui::Color32,
    quant: Quantize,
) {
    ui.vertical(|ui| {
        ui.set_max_width(KNOB_COL_W);
        let normalized = param.unmodulated_normalized_value();
        let size = 48.0;
        let (rect, response) =
            ui.allocate_exact_size(egui::vec2(size, size), egui::Sense::click_and_drag());

        // The drag accumulates into an un-quantized "virtual" position stored
        // in egui memory; the param is set to the quantized version of that.
        // This keeps stepped knobs turning smoothly instead of getting stuck
        // re-rounding to the same step every frame.
        let accum_id = response.id.with("knob_drag_accum");

        if response.double_clicked() {
            setter.begin_set_parameter(param);
            setter.set_parameter(param, quant.apply(param.default_plain_value()));
            setter.end_set_parameter(param);
        }
        if response.drag_started() {
            setter.begin_set_parameter(param);
            ui.data_mut(|d| d.insert_temp(accum_id, normalized));
        }
        if response.dragged() {
            let fine = ui.input(|i| i.modifiers.shift || i.modifiers.command);
            let speed = if fine { 0.0004 } else { 0.003 };
            let delta = -response.drag_delta().y * speed;
            let accum = ui
                .data_mut(|d| d.get_temp::<f32>(accum_id))
                .unwrap_or(normalized);
            let target = (accum + delta).clamp(0.0, 1.0);
            ui.data_mut(|d| d.insert_temp(accum_id, target));
            if delta != 0.0 {
                let plain = quant.apply(param.preview_plain(target));
                setter.set_parameter(param, plain);
            }
        }
        if response.drag_stopped() {
            setter.end_set_parameter(param);
            ui.data_mut(|d| d.remove::<f32>(accum_id));
        }

        if ui.is_rect_visible(rect) {
            draw_simple_knob(ui.painter(), rect, normalized, color);
        }

        let value_text = quant.value_text(param);
        response.on_hover_text(format!(
            "{}: {}\nShift-drag for fine control, double-click to reset",
            param.name(),
            value_text
        ));

        ui.add_space(2.0);
        ui.add(
            egui::Label::new(
                egui::RichText::new(label)
                    .size(10.0)
                    .color(palette::TEXT_DIM),
            )
            .wrap_mode(egui::TextWrapMode::Extend)
            .selectable(false),
        );
        ui.add(
            egui::Label::new(egui::RichText::new(value_text).size(9.0).color(color))
                .wrap_mode(egui::TextWrapMode::Extend)
                .selectable(false),
        );
    });
}

fn draw_simple_knob(
    painter: &egui::Painter,
    rect: egui::Rect,
    normalized: f32,
    accent: egui::Color32,
) {
    let center = rect.center();
    let radius = rect.width().min(rect.height()) * 0.44;

    let start_angle: f32 = std::f32::consts::PI * 0.75;
    let sweep: f32 = std::f32::consts::PI * 1.5;
    let value_angle = start_angle + normalized * sweep;

    draw_arc(
        painter,
        center,
        radius - 3.5,
        start_angle,
        start_angle + sweep,
        2.5,
        palette::BG_WIDGET,
    );

    if normalized > 0.001 {
        draw_arc(
            painter,
            center,
            radius - 3.5,
            start_angle,
            value_angle,
            2.5,
            accent,
        );
    }

    let body_col = egui::Color32::from_rgb(36, 40, 54);
    painter.circle_filled(center, radius, body_col);
    painter.circle_stroke(center, radius, egui::Stroke::new(1.2, palette::BORDER));

    let (sin_a, cos_a) = value_angle.sin_cos();
    let inner = egui::pos2(
        center.x + radius * 0.35 * cos_a,
        center.y + radius * 0.35 * sin_a,
    );
    let outer = egui::pos2(
        center.x + radius * 0.80 * cos_a,
        center.y + radius * 0.80 * sin_a,
    );
    painter.line_segment(
        [inner, outer],
        egui::Stroke::new(2.2, palette::TEXT_PRIMARY),
    );
    painter.circle_filled(outer, 2.8, accent);
}

fn draw_arc(
    painter: &egui::Painter,
    center: egui::Pos2,
    radius: f32,
    start: f32,
    end: f32,
    width: f32,
    color: egui::Color32,
) {
    if (end - start).abs() < 0.001 {
        return;
    }
    let steps = ((end - start).abs() * radius / 1.5).clamp(8.0, 64.0) as usize;
    let points: Vec<egui::Pos2> = (0..=steps)
        .map(|i| {
            let t = i as f32 / steps as f32;
            let angle = start + t * (end - start);
            let (s, c) = angle.sin_cos();
            egui::pos2(center.x + radius * c, center.y + radius * s)
        })
        .collect();
    painter.add(egui::Shape::line(points, egui::Stroke::new(width, color)));
}

// #[derive(Clone, Copy)]
// struct WaveformView {
//     zoom: f32,
//     scroll: f32,
// }

// impl Default for WaveformView {
//     fn default() -> Self {
//         Self {
//             zoom: 1.0,
//             scroll: 0.0,
//         }
//     }
// }

// impl WaveformView {
//     /// Visible (start, end) window in normalized 0.0..=1.0 sample space.
//     fn window(&self) -> (f32, f32) {
//         let zoom = self.zoom.max(1.0);
//         let width = (1.0 / zoom).clamp(0.0001, 1.0);
//         let max_start = (1.0 - width).max(0.0);
//         let start = self.scroll.clamp(0.0, max_start);
//         (start, start + width)
//     }
// }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum WaveDrag {
    Pan,
    StartMarker,
    EndMarker,
}

#[derive(Clone, Copy)]
struct WaveformView {
    zoom: f32,
    scroll: f32,
    drag: Option<WaveDrag>,
}

impl Default for WaveformView {
    fn default() -> Self {
        Self {
            zoom: 1.0,
            scroll: 0.0,
            drag: None,
        }
    }
}

impl WaveformView {
    /// Visible (start, end) window in normalized 0.0..=1.0 sample space.
    fn window(&self) -> (f32, f32) {
        let width = 1.0 / self.zoom.max(1.0);
        let max_start = (1.0 - width).max(0.0);
        let start = self.scroll.clamp(0.0, max_start);
        (start, start + width)
    }
}

// fn draw_waveform_panel(
//     ui: &mut egui::Ui,
//     sample: Option<&SampleData>,
//     params: &Arc<SampleSynthParams>,
//     selected_voice: usize,
// ) {
//     let height = 140.0;
//     let available_width = ui.available_width();
//     let (rect, response) = ui.allocate_exact_size(
//         egui::vec2(available_width, height),
//         egui::Sense::click_and_drag(),
//     );

//     if !ui.is_rect_visible(rect) {
//         return;
//     }

//     let painter = ui.painter_at(rect);
//     painter.rect_filled(rect, 6.0, palette::BG_DARK);
//     painter.rect_stroke(
//         rect,
//         6.0,
//         egui::Stroke::new(1.0, palette::BORDER),
//         egui::StrokeKind::Outside,
//     );

//     let Some(data) = sample else {
//         painter.text(
//             rect.center(),
//             egui::Align2::CENTER_CENTER,
//             "No sample loaded",
//             egui::FontId::proportional(14.0),
//             palette::TEXT_DIM,
//         );
//         return;
//     };

//     let samples = &data.samples;
//     let n = samples.len();
//     if n == 0 {
//         return;
//     }

//     // Zoom (scroll wheel, centered on the cursor) + pan (click-drag).
//     // Double-click resets the view. Stored in egui's temp memory so it
//     // persists across frames without needing extra plugin state.
//     let view_id = egui::Id::new("sample_slicer_waveform_view");
//     let mut view = ui
//         .ctx()
//         .memory_mut(|mem| mem.data.get_temp::<WaveformView>(view_id))
//         .unwrap_or_default();

//     if let Some(hover_pos) = response.hover_pos() {
//         let scroll_delta = ui.input(|i| i.raw_scroll_delta.y);
//         if scroll_delta.abs() > 0.0 {
//             let (old_start, old_end) = view.window();
//             let old_width = (old_end - old_start).max(0.0001);
//             let cursor_frac = ((hover_pos.x - rect.left()) / rect.width()).clamp(0.0, 1.0);
//             let hover_norm = old_start + cursor_frac * old_width;

//             let zoom_factor = (1.0 + scroll_delta * 0.0025).clamp(0.5, 2.0);
//             view.zoom = (view.zoom * zoom_factor).clamp(1.0, 50.0);

//             let new_width = (1.0 / view.zoom).clamp(0.0001, 1.0);
//             view.scroll = hover_norm - cursor_frac * new_width;
//         }
//     }

//     if response.dragged() {
//         let (start, end) = view.window();
//         let width = end - start;
//         view.scroll -= response.drag_delta().x / rect.width().max(1.0) * width;
//     }

//     if response.double_clicked() {
//         view = WaveformView::default();
//     }

//     ui.ctx()
//         .memory_mut(|mem| mem.data.insert_temp(view_id, view));

//     let (view_start, view_end) = view.window();
//     let view_width = (view_end - view_start).max(0.0001);

//     let (start_norm, end_norm) = get_voice_start_end(params, selected_voice);

//     let pad = egui::vec2(4.0, 4.0);
//     let inner = egui::Rect::from_min_max(rect.min + pad, rect.max - pad);
//     let w = inner.width();
//     let mid_y = inner.center().y;
//     let half_h = inner.height() * 0.5;

//     let to_screen_x = |norm: f32| inner.left() + ((norm - view_start) / view_width) * w;

//     let start_x = to_screen_x(start_norm);
//     let end_x = to_screen_x(end_norm);
//     let num_px = w.max(1.0) as usize;

//     let all_points: Vec<egui::Pos2> = (0..num_px)
//         .map(|px| {
//             let ratio = view_start + (px as f32 / num_px as f32) * view_width;
//             let idx = (ratio.clamp(0.0, 1.0) * (n - 1) as f32).round() as usize;
//             let idx = idx.min(n - 1);
//             let amp = samples[idx];
//             egui::pos2(inner.left() + px as f32, mid_y - amp * half_h)
//         })
//         .collect();

//     if all_points.len() >= 2 {
//         painter.add(egui::Shape::line(
//             all_points.clone(),
//             egui::Stroke::new(1.0, palette::WAVEFORM_INACTIVE),
//         ));
//     }

//     let region_start_frac = ((start_norm - view_start) / view_width).clamp(0.0, 1.0);
//     let region_end_frac = ((end_norm - view_start) / view_width).clamp(0.0, 1.0);
//     let start_px = (region_start_frac * num_px as f32) as usize;
//     let end_px = (region_end_frac * num_px as f32).ceil() as usize;
//     let end_px = end_px.min(all_points.len());
//     if start_px < end_px && end_px <= all_points.len() {
//         painter.add(egui::Shape::line(
//             all_points[start_px..end_px].to_vec(),
//             egui::Stroke::new(1.5, palette::WAVEFORM_ACTIVE),
//         ));
//     }

//     let dim = egui::Color32::from_rgba_premultiplied(0, 0, 0, 110);
//     if start_x > inner.left() + 1.0 {
//         painter.rect_filled(
//             egui::Rect::from_min_max(
//                 inner.min,
//                 egui::pos2(start_x.min(inner.right()), inner.max.y),
//             ),
//             0.0,
//             dim,
//         );
//     }
//     if end_x < inner.right() - 1.0 {
//         painter.rect_filled(
//             egui::Rect::from_min_max(egui::pos2(end_x.max(inner.left()), inner.min.y), inner.max),
//             0.0,
//             dim,
//         );
//     }

//     if start_x >= inner.left() - 1.0 && start_x <= inner.right() + 1.0 {
//         painter.line_segment(
//             [
//                 egui::pos2(start_x, inner.top()),
//                 egui::pos2(start_x, inner.bottom()),
//             ],
//             egui::Stroke::new(2.0, palette::ACCENT_GREEN),
//         );
//         let ts = 6.0f32;
//         painter.add(egui::Shape::convex_polygon(
//             vec![
//                 egui::pos2(start_x, inner.top() + 2.0),
//                 egui::pos2(start_x + ts, inner.top() + ts / 1.5),
//                 egui::pos2(start_x, inner.top() + ts * 1.3),
//             ],
//             palette::ACCENT_GREEN,
//             egui::Stroke::NONE,
//         ));
//     }

//     if end_x >= inner.left() - 1.0 && end_x <= inner.right() + 1.0 {
//         painter.line_segment(
//             [
//                 egui::pos2(end_x, inner.top()),
//                 egui::pos2(end_x, inner.bottom()),
//             ],
//             egui::Stroke::new(2.0, palette::ACCENT_RED),
//         );
//         let ts = 6.0f32;
//         painter.add(egui::Shape::convex_polygon(
//             vec![
//                 egui::pos2(end_x, inner.top() + 2.0),
//                 egui::pos2(end_x - ts, inner.top() + ts / 1.5),
//                 egui::pos2(end_x, inner.top() + ts * 1.3),
//             ],
//             palette::ACCENT_RED,
//             egui::Stroke::NONE,
//         ));
//     }

//     let label = format!("{}  |  {} samples @ {} Hz", data.name, n, data.sample_rate);
//     painter.text(
//         inner.min + egui::vec2(8.0, 6.0),
//         egui::Align2::LEFT_TOP,
//         &label,
//         egui::FontId::proportional(10.0),
//         palette::TEXT_DIM,
//     );

//     let hint = if view.zoom > 1.01 {
//         format!(
//             "{:.1}x  ·  scroll to zoom  ·  drag to pan  ·  double-click to reset",
//             view.zoom
//         )
//     } else {
//         "scroll to zoom".to_string()
//     };
//     painter.text(
//         inner.max - egui::vec2(8.0, 6.0),
//         egui::Align2::RIGHT_BOTTOM,
//         hint,
//         egui::FontId::proportional(9.0),
//         palette::TEXT_DIM,
//     );
// }

// fn draw_waveform_panel(
//     ui: &mut egui::Ui,
//     setter: &ParamSetter,
//     sample: Option<&SampleData>,
//     params: &Arc<SampleSynthParams>,
//     playheads: &PlayheadState,
//     selected_voice: usize,
// ) {
//     let height = 160.0;
//     let available_width = ui.available_width();
//     let (rect, response) = ui.allocate_exact_size(
//         egui::vec2(available_width, height),
//         egui::Sense::click_and_drag(),
//     );
//     if !ui.is_rect_visible(rect) {
//         return;
//     }

//     let painter = ui.painter_at(rect);
//     painter.rect_filled(rect, 6.0, palette::BG_DARK);
//     painter.rect_stroke(
//         rect,
//         6.0,
//         egui::Stroke::new(1.0, palette::BORDER),
//         egui::StrokeKind::Outside,
//     );

//     let Some(data) = sample else {
//         painter.text(
//             rect.center(),
//             egui::Align2::CENTER_CENTER,
//             "No sample loaded",
//             egui::FontId::proportional(14.0),
//             palette::TEXT_DIM,
//         );
//         return;
//     };
//     let n = data.samples.len();
//     if n == 0 {
//         return;
//     }

//     // Keep repainting so the playhead animates even with no mouse activity.
//     ui.ctx()
//         .request_repaint_after(std::time::Duration::from_millis(30));

//     let (start_param, end_param) = get_voice_region_params(params, selected_voice);
//     let max_zoom = (n as f32 / MIN_VISIBLE_SAMPLES).clamp(1.0, MAX_WAVE_ZOOM);

//     let pad = egui::vec2(4.0, 4.0);
//     let inner = egui::Rect::from_min_max(rect.min + pad, rect.max - pad);
//     let w = inner.width().max(1.0);

//     // ------------------------------------------------------------------
//     // View state (zoom / scroll / active drag), persisted in egui memory.
//     // ------------------------------------------------------------------
//     let view_id = egui::Id::new("sample_slicer_waveform_view");
//     let mut view = ui
//         .ctx()
//         .memory_mut(|mem| mem.data.get_temp::<WaveformView>(view_id))
//         .unwrap_or_default();
//     view.zoom = view.zoom.clamp(1.0, max_zoom);

//     // Safety net: if a drag ended without us seeing drag_stopped (e.g. the
//     // window lost focus), don't stay stuck in drag mode.
//     if view.drag.is_some() && !response.dragged() && !response.drag_stopped() {
//         view.drag = None;
//     }

//     // ---- Scroll wheel: vertical = zoom around cursor, horizontal = pan ----
//     if let Some(hover_pos) = response.hover_pos() {
//         let scroll = ui.input(|i| i.raw_scroll_delta);
//         if scroll.y != 0.0 {
//             let (old_start, old_end) = view.window();
//             let old_width = old_end - old_start;
//             let cursor_frac = ((hover_pos.x - inner.left()) / w).clamp(0.0, 1.0);
//             let anchor = old_start + cursor_frac * old_width;
//             let factor = (1.0 + scroll.y * 0.004).clamp(0.5, 2.0);
//             view.zoom = (view.zoom * factor).clamp(1.0, max_zoom);
//             let new_width = 1.0 / view.zoom;
//             view.scroll = anchor - cursor_frac * new_width;
//         }
//         if scroll.x != 0.0 {
//             let (vs, ve) = view.window();
//             view.scroll -= scroll.x / w * (ve - vs);
//         }
//     }

//     // ---- Marker hit testing ----
//     let marker_at = |view: &WaveformView, x: f32| -> Option<WaveDrag> {
//         let (vs, ve) = view.window();
//         let vw = (ve - vs).max(f32::EPSILON);
//         let sx = inner.left() + (start_param.unmodulated_plain_value() - vs) / vw * w;
//         let ex = inner.left() + (end_param.unmodulated_plain_value() - vs) / vw * w;
//         let ds = (x - sx).abs();
//         let de = (x - ex).abs();
//         if ds > MARKER_GRAB_PX && de > MARKER_GRAB_PX {
//             None
//         } else if (ds - de).abs() < 0.5 {
//             // Markers (nearly) on top of each other: left side grabs start,
//             // right side grabs end, so they can always be pulled apart.
//             Some(if x < sx {
//                 WaveDrag::StartMarker
//             } else {
//                 WaveDrag::EndMarker
//             })
//         } else if ds < de {
//             Some(WaveDrag::StartMarker)
//         } else {
//             Some(WaveDrag::EndMarker)
//         }
//     };

//     let hovered_marker = if view.drag.is_none() {
//         response.hover_pos().and_then(|p| marker_at(&view, p.x))
//     } else {
//         None
//     };
//     if hovered_marker.is_some() {
//         ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
//     } else if view.drag.is_none() && response.hovered() && view.zoom > 1.001 {
//         ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
//     }

//     // ---- Drag begin ----
//     if response.drag_started() {
//         let press_x = ui
//             .input(|i| i.pointer.press_origin())
//             .or_else(|| response.interact_pointer_pos())
//             .map(|p| p.x);
//         let target = press_x
//             .and_then(|x| marker_at(&view, x))
//             .unwrap_or(WaveDrag::Pan);
//         match target {
//             WaveDrag::StartMarker => setter.begin_set_parameter(start_param),
//             WaveDrag::EndMarker => setter.begin_set_parameter(end_param),
//             WaveDrag::Pan => {}
//         }
//         view.drag = Some(target);
//     }

//     // ---- Drag update ----
//     if response.dragged() {
//         let dx = response.drag_delta().x;
//         let (vs, ve) = view.window();
//         let vw = ve - vs;
//         match view.drag {
//             Some(WaveDrag::Pan) => {
//                 ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
//                 view.scroll -= dx / w * vw;
//             }
//             Some(marker @ (WaveDrag::StartMarker | WaveDrag::EndMarker)) => {
//                 ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
//                 let fine = ui.input(|i| i.modifiers.shift);
//                 let mut delta_norm = dx / w * vw;
//                 if fine {
//                     delta_norm *= FINE_DRAG_SCALE;
//                 }
//                 if delta_norm != 0.0 {
//                     let s = start_param.unmodulated_plain_value();
//                     let e = end_param.unmodulated_plain_value();
//                     if marker == WaveDrag::StartMarker {
//                         let new_s = (s + delta_norm).clamp(0.0, e.max(0.0));
//                         setter.set_parameter(start_param, new_s);
//                     } else {
//                         let new_e = (e + delta_norm).clamp(s.min(1.0), 1.0);
//                         setter.set_parameter(end_param, new_e);
//                     }
//                 }
//             }
//             None => {}
//         }
//     }

//     // ---- Drag end ----
//     if response.drag_stopped() {
//         match view.drag {
//             Some(WaveDrag::StartMarker) => setter.end_set_parameter(start_param),
//             Some(WaveDrag::EndMarker) => setter.end_set_parameter(end_param),
//             _ => {}
//         }
//         view.drag = None;
//     }

//     // Double-click on empty waveform resets the view.
//     if response.double_clicked() && hovered_marker.is_none() {
//         view.zoom = 1.0;
//         view.scroll = 0.0;
//     }

//     ui.ctx()
//         .memory_mut(|mem| mem.data.insert_temp(view_id, view));

//     // ------------------------------------------------------------------
//     // Drawing
//     // ------------------------------------------------------------------
//     let (view_start, view_end) = view.window();
//     let view_width = (view_end - view_start).max(f32::EPSILON);
//     let to_x = |norm: f32| inner.left() + (norm - view_start) / view_width * w;

//     let start_norm = start_param.unmodulated_plain_value();
//     let end_norm = end_param.unmodulated_plain_value();
//     let start_x = to_x(start_norm);
//     let end_x = to_x(end_norm);

//     // Region tint.
//     let tint_l = start_x.max(inner.left());
//     let tint_r = end_x.min(inner.right());
//     if tint_r > tint_l {
//         painter.rect_filled(
//             egui::Rect::from_min_max(
//                 egui::pos2(tint_l, inner.top()),
//                 egui::pos2(tint_r, inner.bottom()),
//             ),
//             0.0,
//             palette::REGION_TINT,
//         );
//     }

//     // Zero line.
//     let mid_y = inner.center().y;
//     painter.line_segment(
//         [
//             egui::pos2(inner.left(), mid_y),
//             egui::pos2(inner.right(), mid_y),
//         ],
//         egui::Stroke::new(1.0, palette::WAVE_CENTER_LINE),
//     );

//     draw_waveform_body(
//         &painter, inner, data, view_start, view_width, start_norm, end_norm,
//     );

//     // Start / end markers with time readouts.
//     draw_region_marker(
//         &painter,
//         inner,
//         start_x,
//         palette::ACCENT_GREEN,
//         &format_time(data.norm_to_seconds(start_norm)),
//         true,
//     );
//     draw_region_marker(
//         &painter,
//         inner,
//         end_x,
//         palette::ACCENT_RED,
//         &format_time(data.norm_to_seconds(end_norm)),
//         false,
//     );

//     // Playhead for the selected voice.
//     if let Some(pos) = playheads.get(selected_voice) {
//         let x = to_x(pos);
//         if x >= inner.left() && x <= inner.right() {
//             painter.line_segment(
//                 [egui::pos2(x, inner.top()), egui::pos2(x, inner.bottom())],
//                 egui::Stroke::new(1.5, palette::PLAYHEAD),
//             );
//             let ts = 5.0;
//             painter.add(egui::Shape::convex_polygon(
//                 vec![
//                     egui::pos2(x - ts, inner.bottom()),
//                     egui::pos2(x + ts, inner.bottom()),
//                     egui::pos2(x, inner.bottom() - ts * 1.4),
//                 ],
//                 palette::PLAYHEAD,
//                 egui::Stroke::NONE,
//             ));
//         }
//     }

//     // Info line (bottom-left) and interaction hint (bottom-right).
//     let info = format!(
//         "{}  |  {}  |  {} Hz  |  voice {}",
//         data.name,
//         format_time(data.norm_to_seconds(1.0)),
//         data.sample_rate,
//         selected_voice + 1
//     );
//     painter.text(
//         egui::pos2(inner.left() + 8.0, inner.bottom() - 5.0),
//         egui::Align2::LEFT_BOTTOM,
//         info,
//         egui::FontId::proportional(10.0),
//         palette::TEXT_DIM,
//     );
//     let hint = if view.zoom > 1.01 {
//         format!(
//             "{:.1}x  ·  drag markers (shift = fine)  ·  drag to pan  ·  double-click to reset",
//             view.zoom
//         )
//     } else {
//         "drag markers (shift = fine)  ·  scroll to zoom".to_string()
//     };
//     painter.text(
//         egui::pos2(inner.right() - 8.0, inner.bottom() - 5.0),
//         egui::Align2::RIGHT_BOTTOM,
//         hint,
//         egui::FontId::proportional(9.0),
//         palette::TEXT_DIM,
//     );
// }

fn draw_waveform_panel(
    ui: &mut egui::Ui,
    setter: &ParamSetter,
    sample: Option<&SampleData>,
    params: &SampleSynthParams,
    playheads: &PlayheadState,
    selected_voice: usize,
) {
    let height = 160.0;
    let (rect, response) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), height),
        egui::Sense::click_and_drag(),
    );
    if !ui.is_rect_visible(rect) {
        return;
    }

    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 6.0, palette::BG_DARK);
    painter.rect_stroke(
        rect,
        6.0,
        egui::Stroke::new(1.0, palette::BORDER),
        egui::StrokeKind::Outside,
    );

    let Some(data) = sample else {
        painter.text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            "No sample loaded",
            egui::FontId::proportional(14.0),
            palette::TEXT_DIM,
        );
        return;
    };
    let n = data.samples.len();
    if n == 0 {
        return;
    }

    // Keep repainting so the playhead animates even with no mouse activity.
    ui.ctx()
        .request_repaint_after(std::time::Duration::from_millis(30));

    let voice = voice_controls(params, selected_voice);
    let (start_param, end_param) = (voice.start, voice.end);
    let max_zoom = (n as f32 / MIN_VISIBLE_SAMPLES).clamp(1.0, MAX_WAVE_ZOOM);

    let pad = egui::vec2(4.0, 4.0);
    let inner = egui::Rect::from_min_max(rect.min + pad, rect.max - pad);
    let w = inner.width().max(1.0);

    // ------------------------------------------------------------------
    // View state (zoom / scroll / active drag), persisted in egui memory.
    // ------------------------------------------------------------------
    let view_id = egui::Id::new("sample_slicer_waveform_view");
    let mut view = ui
        .ctx()
        .memory_mut(|mem| mem.data.get_temp::<WaveformView>(view_id))
        .unwrap_or_default();
    view.zoom = view.zoom.clamp(1.0, max_zoom);

    if view.drag.is_some() && !response.dragged() && !response.drag_stopped() {
        view.drag = None;
    }

    // ---- Scroll wheel: vertical = zoom around cursor, horizontal = pan ----
    if let Some(hover_pos) = response.hover_pos() {
        let scroll = ui.input(|i| i.raw_scroll_delta);
        if scroll.y != 0.0 {
            let (old_start, old_end) = view.window();
            let old_width = old_end - old_start;
            let cursor_frac = ((hover_pos.x - inner.left()) / w).clamp(0.0, 1.0);
            let anchor = old_start + cursor_frac * old_width;
            let factor = (1.0 + scroll.y * 0.004).clamp(0.5, 2.0);
            view.zoom = (view.zoom * factor).clamp(1.0, max_zoom);
            let new_width = 1.0 / view.zoom;
            view.scroll = anchor - cursor_frac * new_width;
        }
        if scroll.x != 0.0 {
            let (vs, ve) = view.window();
            view.scroll -= scroll.x / w * (ve - vs);
        }
    }

    // ---- Marker hit testing ----
    let marker_at = |view: &WaveformView, x: f32| -> Option<WaveDrag> {
        let (vs, ve) = view.window();
        let vw = (ve - vs).max(f32::EPSILON);
        let sx = inner.left() + (start_param.unmodulated_plain_value() - vs) / vw * w;
        let ex = inner.left() + (end_param.unmodulated_plain_value() - vs) / vw * w;
        let ds = (x - sx).abs();
        let de = (x - ex).abs();
        if ds > MARKER_GRAB_PX && de > MARKER_GRAB_PX {
            None
        } else if (ds - de).abs() < 0.5 {
            Some(if x < sx {
                WaveDrag::StartMarker
            } else {
                WaveDrag::EndMarker
            })
        } else if ds < de {
            Some(WaveDrag::StartMarker)
        } else {
            Some(WaveDrag::EndMarker)
        }
    };

    let hovered_marker = if view.drag.is_none() {
        response.hover_pos().and_then(|p| marker_at(&view, p.x))
    } else {
        None
    };
    if hovered_marker.is_some() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
    } else if view.drag.is_none() && response.hovered() && view.zoom > 1.001 {
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
    }

    if response.drag_started() {
        let press_x = ui
            .input(|i| i.pointer.press_origin())
            .or_else(|| response.interact_pointer_pos())
            .map(|p| p.x);
        let target = press_x
            .and_then(|x| marker_at(&view, x))
            .unwrap_or(WaveDrag::Pan);
        match target {
            WaveDrag::StartMarker => setter.begin_set_parameter(start_param),
            WaveDrag::EndMarker => setter.begin_set_parameter(end_param),
            WaveDrag::Pan => {}
        }
        view.drag = Some(target);
    }

    if response.dragged() {
        let dx = response.drag_delta().x;
        let (vs, ve) = view.window();
        let vw = ve - vs;
        match view.drag {
            Some(WaveDrag::Pan) => {
                ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
                view.scroll -= dx / w * vw;
            }
            Some(marker @ (WaveDrag::StartMarker | WaveDrag::EndMarker)) => {
                ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
                let fine = ui.input(|i| i.modifiers.shift);
                let mut delta_norm = dx / w * vw;
                if fine {
                    delta_norm *= FINE_DRAG_SCALE;
                }
                if delta_norm != 0.0 {
                    let s = start_param.unmodulated_plain_value();
                    let e = end_param.unmodulated_plain_value();
                    if marker == WaveDrag::StartMarker {
                        setter.set_parameter(start_param, (s + delta_norm).clamp(0.0, e.max(0.0)));
                    } else {
                        setter.set_parameter(end_param, (e + delta_norm).clamp(s.min(1.0), 1.0));
                    }
                }
            }
            None => {}
        }
    }

    if response.drag_stopped() {
        match view.drag {
            Some(WaveDrag::StartMarker) => setter.end_set_parameter(start_param),
            Some(WaveDrag::EndMarker) => setter.end_set_parameter(end_param),
            _ => {}
        }
        view.drag = None;
    }

    if response.double_clicked() && hovered_marker.is_none() {
        view.zoom = 1.0;
        view.scroll = 0.0;
    }

    ui.ctx()
        .memory_mut(|mem| mem.data.insert_temp(view_id, view));

    // ------------------------------------------------------------------
    // Drawing
    // ------------------------------------------------------------------
    let (view_start, view_end) = view.window();
    let view_width = (view_end - view_start).max(f32::EPSILON);
    let to_x = |norm: f32| inner.left() + (norm - view_start) / view_width * w;

    let start_norm = start_param.unmodulated_plain_value();
    let end_norm = end_param.unmodulated_plain_value();
    let start_x = to_x(start_norm);
    let end_x = to_x(end_norm);

    let tint_l = start_x.max(inner.left());
    let tint_r = end_x.min(inner.right());
    if tint_r > tint_l {
        painter.rect_filled(
            egui::Rect::from_min_max(
                egui::pos2(tint_l, inner.top()),
                egui::pos2(tint_r, inner.bottom()),
            ),
            0.0,
            palette::REGION_TINT,
        );
    }

    let mid_y = inner.center().y;
    painter.line_segment(
        [
            egui::pos2(inner.left(), mid_y),
            egui::pos2(inner.right(), mid_y),
        ],
        egui::Stroke::new(1.0, palette::WAVE_CENTER_LINE),
    );

    draw_waveform_body(
        &painter, inner, data, view_start, view_width, start_norm, end_norm,
    );

    // Host tempo grid, anchored to the start marker.
    let tempo = playheads.tempo();
    if let Some(bpm) = tempo {
        draw_beat_markers(
            &painter,
            inner,
            data,
            bpm,
            playheads.beats_per_bar(),
            voice.effective_speed(),
            start_norm,
            end_norm,
            view_start,
            view_width,
        );
    }

    draw_region_marker(
        &painter,
        inner,
        start_x,
        palette::ACCENT_GREEN,
        &format_time(data.norm_to_seconds(start_norm)),
        true,
    );
    draw_region_marker(
        &painter,
        inner,
        end_x,
        palette::ACCENT_RED,
        &format_time(data.norm_to_seconds(end_norm)),
        false,
    );

    if let Some(pos) = playheads.get(selected_voice) {
        let x = to_x(pos);
        if x >= inner.left() && x <= inner.right() {
            painter.line_segment(
                [egui::pos2(x, inner.top()), egui::pos2(x, inner.bottom())],
                egui::Stroke::new(1.5, palette::PLAYHEAD),
            );
            let ts = 5.0;
            painter.add(egui::Shape::convex_polygon(
                vec![
                    egui::pos2(x - ts, inner.bottom()),
                    egui::pos2(x + ts, inner.bottom()),
                    egui::pos2(x, inner.bottom() - ts * 1.4),
                ],
                palette::PLAYHEAD,
                egui::Stroke::NONE,
            ));
        }
    }

    let tempo_text = match tempo {
        Some(bpm) => format!("{:.1} BPM", bpm),
        None => "no host tempo".to_string(),
    };
    let info = format!(
        "{}  |  {}  |  {} Hz  |  voice {}  |  {}",
        data.name,
        format_time(data.norm_to_seconds(1.0)),
        data.sample_rate,
        selected_voice + 1,
        tempo_text
    );
    painter.text(
        egui::pos2(inner.left() + 8.0, inner.bottom() - 5.0),
        egui::Align2::LEFT_BOTTOM,
        info,
        egui::FontId::proportional(10.0),
        palette::TEXT_DIM,
    );
    let hint = if view.zoom > 1.01 {
        format!(
            "{:.1}x  ·  drag markers (shift = fine)  ·  drag to pan  ·  double-click to reset",
            view.zoom
        )
    } else {
        "drag markers (shift = fine)  ·  scroll to zoom".to_string()
    };
    painter.text(
        egui::pos2(inner.right() - 8.0, inner.bottom() - 5.0),
        egui::Align2::RIGHT_BOTTOM,
        hint,
        egui::FontId::proportional(9.0),
        palette::TEXT_DIM,
    );
}

/// Draws beat (thin) and bar (brighter, numbered) lines inside the selected
/// region, starting at the start marker. `playback_speed` is taken into
/// account so the grid shows where host beats land *as the voice plays back*.
#[allow(clippy::too_many_arguments)]
fn draw_beat_markers(
    painter: &egui::Painter,
    inner: egui::Rect,
    data: &SampleData,
    tempo_bpm: f32,
    beats_per_bar: u32,
    playback_speed: f32,
    region_start: f32,
    region_end: f32,
    view_start: f32,
    view_width: f32,
) {
    let n = data.samples.len();
    if n == 0 || data.sample_rate == 0 || tempo_bpm <= 0.0 {
        return;
    }

    // Sample frames consumed during one host beat at this playback speed.
    let beat_frames =
        60.0 / tempo_bpm as f64 * data.sample_rate as f64 * playback_speed.max(0.001) as f64;
    let beat_norm = beat_frames / n as f64;
    if !beat_norm.is_finite() || beat_norm <= 0.0 {
        return;
    }

    let w = inner.width() as f64;
    let vs = view_start as f64;
    let vw = view_width.max(f32::EPSILON) as f64;
    let bpb = beats_per_bar.max(1) as i64;
    let px_per_beat = beat_norm / vw * w;
    let px_per_bar = px_per_beat * bpb as f64;

    // Thin the grid out as we zoom out: every beat -> every bar -> every N bars.
    let step: i64 = if px_per_beat >= MIN_BEAT_SPACING_PX {
        1
    } else {
        let bars = (MIN_BEAT_SPACING_PX / px_per_bar).ceil();
        if !bars.is_finite() || bars > 1.0e6 {
            return;
        }
        bpb * bars.max(1.0) as i64
    };
    let bar_spacing_px = px_per_bar * (step / bpb).max(1) as f64;
    let show_numbers = bar_spacing_px >= 26.0;

    let rs = region_start as f64;
    let re = (region_end as f64).max(rs);
    let lo = rs.max(vs);
    let hi = re.min(vs + vw);
    if hi < lo {
        return;
    }

    let first_k = (((lo - rs) / beat_norm / step as f64).floor().max(0.0) as i64) * step;
    let y_top = inner.top() + 13.0;
    let y_bottom = inner.bottom();

    let mut k = first_k;
    for _ in 0..4096 {
        let pos = rs + k as f64 * beat_norm;
        if pos > hi {
            break;
        }
        let x = inner.left() + ((pos - vs) / vw * w) as f32;
        let is_bar = k % bpb == 0;

        // k == 0 coincides with the start marker itself; only label it.
        if k != 0 {
            let color = if is_bar {
                palette::BAR_LINE
            } else {
                palette::BEAT_LINE
            };
            painter.line_segment(
                [egui::pos2(x, y_top), egui::pos2(x, y_bottom)],
                egui::Stroke::new(1.0, color),
            );
        }
        if is_bar && show_numbers {
            painter.text(
                egui::pos2(x + 3.0, y_top + 1.0),
                egui::Align2::LEFT_TOP,
                format!("{}", k / bpb + 1),
                egui::FontId::proportional(8.5),
                palette::TEXT_DIM,
            );
        }
        k += step;
    }
}

/// Draws the waveform itself. Uses a per-pixel min/max envelope (filled
/// columns, like a DAW) when there are several samples per pixel, and a true
/// per-sample line once zoomed in far enough to see individual samples.
fn draw_waveform_body(
    painter: &egui::Painter,
    inner: egui::Rect,
    data: &SampleData,
    view_start: f32,
    view_width: f32,
    region_start: f32,
    region_end: f32,
) {
    let samples: &[f32] = &data.samples;
    let n = samples.len();
    if n == 0 {
        return;
    }
    let n_f = n as f64;
    let vs = view_start as f64;
    let vw = (view_width as f64).max(f64::EPSILON);

    let w = inner.width().max(1.0);
    let num_px = w.floor().max(1.0) as usize;
    let mid_y = inner.center().y;
    let half_h = (inner.height() * 0.5 - 3.0).max(1.0);
    let samples_per_px = vw * n_f / num_px as f64;

    let color_for = |active: bool| {
        if active {
            palette::WAVEFORM_ACTIVE
        } else {
            palette::WAVEFORM_INACTIVE
        }
    };

    if samples_per_px < 2.0 {
        // ---------- Per-sample line mode ----------
        let first = ((vs * n_f).floor().max(0.0) as usize)
            .saturating_sub(1)
            .min(n - 1);
        let last = (((vs + vw) * n_f).ceil().max(0.0) as usize + 1).min(n - 1);
        let draw_dots = samples_per_px < 0.15;

        let mut run: Vec<egui::Pos2> = Vec::with_capacity(last - first + 2);
        let mut run_active = false;
        for i in first..=last {
            let norm = i as f32 / n as f32;
            let active = norm >= region_start && norm <= region_end;
            let x = inner.left() + (((i as f64 / n_f) - vs) / vw) as f32 * w;
            let p = egui::pos2(x, mid_y - samples[i].clamp(-1.0, 1.0) * half_h);

            if run.is_empty() {
                run_active = active;
            } else if active != run_active {
                // Close the previous run at this point so the line is continuous.
                run.push(p);
                flush_wave_run(painter, &run, color_for(run_active));
                run.clear();
                run_active = active;
            }
            run.push(p);
            if draw_dots {
                painter.circle_filled(p, 2.0, color_for(active));
            }
        }
        flush_wave_run(painter, &run, color_for(run_active));
    } else {
        // ---------- Peak envelope mode ----------
        let peaks: &[(f32, f32)] = &data.peaks;
        let use_peaks = !peaks.is_empty() && samples_per_px >= (PEAK_BLOCK * 2) as f64;
        let mut mesh = egui::Mesh::default();

        for px in 0..num_px {
            let a_norm = vs + vw * (px as f64 / num_px as f64);
            let b_norm = vs + vw * ((px + 1) as f64 / num_px as f64);
            let a = (a_norm * n_f).floor().clamp(0.0, n_f) as usize;
            if a >= n {
                break;
            }
            let b = ((b_norm * n_f).ceil().clamp(0.0, n_f) as usize)
                .max(a + 1)
                .min(n);

            let (lo, hi) = if use_peaks {
                let pa = (a / PEAK_BLOCK).min(peaks.len() - 1);
                let pb = ((b + PEAK_BLOCK - 1) / PEAK_BLOCK)
                    .min(peaks.len())
                    .max(pa + 1);
                peaks[pa..pb]
                    .iter()
                    .fold((f32::MAX, f32::MIN), |(lo, hi), &(mn, mx)| {
                        (lo.min(mn), hi.max(mx))
                    })
            } else {
                samples[a..b]
                    .iter()
                    .fold((f32::MAX, f32::MIN), |(lo, hi), &s| (lo.min(s), hi.max(s)))
            };

            let center_norm = ((a_norm + b_norm) * 0.5) as f32;
            let active = center_norm >= region_start && center_norm <= region_end;

            let x = inner.left() + px as f32;
            let mut top = mid_y - hi.clamp(-1.0, 1.0) * half_h;
            let mut bottom = mid_y - lo.clamp(-1.0, 1.0) * half_h;
            if bottom - top < 1.0 {
                let c = (top + bottom) * 0.5;
                top = c - 0.5;
                bottom = c + 0.5;
            }
            mesh.add_colored_rect(
                egui::Rect::from_min_max(egui::pos2(x, top), egui::pos2(x + 1.0, bottom)),
                color_for(active),
            );
        }

        painter.add(egui::Shape::mesh(mesh));
    }
}

fn flush_wave_run(painter: &egui::Painter, run: &[egui::Pos2], color: egui::Color32) {
    if run.len() >= 2 {
        painter.add(egui::Shape::line(
            run.to_vec(),
            egui::Stroke::new(1.2, color),
        ));
    }
}

/// Vertical region marker with a grab tab and a time label. `label_right`
/// puts the tab/label on the right of the line (start marker) or left (end).
fn draw_region_marker(
    painter: &egui::Painter,
    inner: egui::Rect,
    x: f32,
    color: egui::Color32,
    label: &str,
    label_right: bool,
) {
    if x < inner.left() - 1.0 || x > inner.right() + 1.0 {
        return;
    }
    painter.line_segment(
        [egui::pos2(x, inner.top()), egui::pos2(x, inner.bottom())],
        egui::Stroke::new(2.0, color),
    );

    let tab_w = 7.0;
    let tab_h = 11.0;
    let tab = if label_right {
        egui::Rect::from_min_size(egui::pos2(x, inner.top()), egui::vec2(tab_w, tab_h))
    } else {
        egui::Rect::from_min_size(egui::pos2(x - tab_w, inner.top()), egui::vec2(tab_w, tab_h))
    };
    painter.rect_filled(tab, 1.0, color);

    let (pos, align) = if label_right {
        (
            egui::pos2(x + tab_w + 3.0, inner.top() + 1.0),
            egui::Align2::LEFT_TOP,
        )
    } else {
        (
            egui::pos2(x - tab_w - 3.0, inner.top() + 1.0),
            egui::Align2::RIGHT_TOP,
        )
    };
    painter.text(pos, align, label, egui::FontId::proportional(9.5), color);
}

fn format_time(seconds: f32) -> String {
    if seconds < 1.0 {
        format!("{:.1} ms", seconds * 1000.0)
    } else {
        format!("{:.3} s", seconds)
    }
}

// fn get_voice_start_end(params: &Arc<SampleSynthParams>, voice_idx: usize) -> (f32, f32) {
//     match voice_idx {
//         0 => (
//             params.v0_start.unmodulated_plain_value(),
//             params.v0_end.unmodulated_plain_value(),
//         ),
//         1 => (
//             params.v1_start.unmodulated_plain_value(),
//             params.v1_end.unmodulated_plain_value(),
//         ),
//         2 => (
//             params.v2_start.unmodulated_plain_value(),
//             params.v2_end.unmodulated_plain_value(),
//         ),
//         3 => (
//             params.v3_start.unmodulated_plain_value(),
//             params.v3_end.unmodulated_plain_value(),
//         ),
//         4 => (
//             params.v4_start.unmodulated_plain_value(),
//             params.v4_end.unmodulated_plain_value(),
//         ),
//         5 => (
//             params.v5_start.unmodulated_plain_value(),
//             params.v5_end.unmodulated_plain_value(),
//         ),
//         6 => (
//             params.v6_start.unmodulated_plain_value(),
//             params.v6_end.unmodulated_plain_value(),
//         ),
//         _ => (
//             params.v7_start.unmodulated_plain_value(),
//             params.v7_end.unmodulated_plain_value(),
//         ),
//     }
// }

// fn get_voice_region_params(
//     params: &Arc<SampleSynthParams>,
//     voice_idx: usize,
// ) -> (&FloatParam, &FloatParam) {
//     match voice_idx {
//         0 => (&params.v0_start, &params.v0_end),
//         1 => (&params.v1_start, &params.v1_end),
//         2 => (&params.v2_start, &params.v2_end),
//         3 => (&params.v3_start, &params.v3_end),
//         4 => (&params.v4_start, &params.v4_end),
//         5 => (&params.v5_start, &params.v5_end),
//         6 => (&params.v6_start, &params.v6_end),
//         _ => (&params.v7_start, &params.v7_end),
//     }
// }

/// All of one voice's params, so the UI code doesn't need 8-way matches.
struct VoiceControls<'a> {
    start: &'a FloatParam,
    end: &'a FloatParam,
    speed: &'a FloatParam,
    speed_step: &'a BoolParam,
    loop_param: &'a BoolParam,
    reverse: &'a BoolParam,
    hold: &'a BoolParam,
    filter_cutoff: &'a FloatParam,
    filter_q: &'a FloatParam,
    volume: &'a FloatParam,
    grain_size: &'a FloatParam,
    grain_pitch: &'a FloatParam,
    grain_pitch_step: &'a BoolParam,
    grain_density: &'a FloatParam,
    grain_spray: &'a FloatParam,
    grain_feedback: &'a FloatParam,
    grain_direction: &'a IntParam,
    grain_mix: &'a FloatParam,
}

impl VoiceControls<'_> {
    /// Speed as the audio thread will actually use it (respects step mode).
    fn effective_speed(&self) -> f32 {
        let speed = self.speed.unmodulated_plain_value();
        if self.speed_step.value() {
            quantize_speed(speed)
        } else {
            speed
        }
    }
}

fn voice_controls(params: &SampleSynthParams, voice_idx: usize) -> VoiceControls<'_> {
    macro_rules! vc {
        (
            $start:ident, $end:ident, $speed:ident, $speed_step:ident,
            $lp:ident, $reverse:ident, $hold:ident,
            $cutoff:ident, $q:ident, $volume:ident,
            $gsize:ident, $gpitch:ident, $gpitch_step:ident, $gdensity:ident,
            $gspray:ident, $gfeedback:ident, $gdir:ident, $gmix:ident
        ) => {
            VoiceControls {
                start: &params.$start,
                end: &params.$end,
                speed: &params.$speed,
                speed_step: &params.$speed_step,
                loop_param: &params.$lp,
                reverse: &params.$reverse,
                hold: &params.$hold,
                filter_cutoff: &params.$cutoff,
                filter_q: &params.$q,
                volume: &params.$volume,
                grain_size: &params.$gsize,
                grain_pitch: &params.$gpitch,
                grain_pitch_step: &params.$gpitch_step,
                grain_density: &params.$gdensity,
                grain_spray: &params.$gspray,
                grain_feedback: &params.$gfeedback,
                grain_direction: &params.$gdir,
                grain_mix: &params.$gmix,
            }
        };
    }

    match voice_idx {
        0 => vc!(
            v0_start,
            v0_end,
            v0_speed,
            v0_speed_step,
            v0_loop,
            v0_reverse,
            v0_hold,
            v0_filter_cutoff,
            v0_filter_q,
            v0_volume,
            v0_grain_size,
            v0_grain_pitch,
            v0_grain_pitch_step,
            v0_grain_density,
            v0_grain_spray,
            v0_grain_feedback,
            v0_grain_direction,
            v0_grain_mix
        ),
        1 => vc!(
            v1_start,
            v1_end,
            v1_speed,
            v1_speed_step,
            v1_loop,
            v1_reverse,
            v1_hold,
            v1_filter_cutoff,
            v1_filter_q,
            v1_volume,
            v1_grain_size,
            v1_grain_pitch,
            v1_grain_pitch_step,
            v1_grain_density,
            v1_grain_spray,
            v1_grain_feedback,
            v1_grain_direction,
            v1_grain_mix
        ),
        2 => vc!(
            v2_start,
            v2_end,
            v2_speed,
            v2_speed_step,
            v2_loop,
            v2_reverse,
            v2_hold,
            v2_filter_cutoff,
            v2_filter_q,
            v2_volume,
            v2_grain_size,
            v2_grain_pitch,
            v2_grain_pitch_step,
            v2_grain_density,
            v2_grain_spray,
            v2_grain_feedback,
            v2_grain_direction,
            v2_grain_mix
        ),
        3 => vc!(
            v3_start,
            v3_end,
            v3_speed,
            v3_speed_step,
            v3_loop,
            v3_reverse,
            v3_hold,
            v3_filter_cutoff,
            v3_filter_q,
            v3_volume,
            v3_grain_size,
            v3_grain_pitch,
            v3_grain_pitch_step,
            v3_grain_density,
            v3_grain_spray,
            v3_grain_feedback,
            v3_grain_direction,
            v3_grain_mix
        ),
        4 => vc!(
            v4_start,
            v4_end,
            v4_speed,
            v4_speed_step,
            v4_loop,
            v4_reverse,
            v4_hold,
            v4_filter_cutoff,
            v4_filter_q,
            v4_volume,
            v4_grain_size,
            v4_grain_pitch,
            v4_grain_pitch_step,
            v4_grain_density,
            v4_grain_spray,
            v4_grain_feedback,
            v4_grain_direction,
            v4_grain_mix
        ),
        5 => vc!(
            v5_start,
            v5_end,
            v5_speed,
            v5_speed_step,
            v5_loop,
            v5_reverse,
            v5_hold,
            v5_filter_cutoff,
            v5_filter_q,
            v5_volume,
            v5_grain_size,
            v5_grain_pitch,
            v5_grain_pitch_step,
            v5_grain_density,
            v5_grain_spray,
            v5_grain_feedback,
            v5_grain_direction,
            v5_grain_mix
        ),
        6 => vc!(
            v6_start,
            v6_end,
            v6_speed,
            v6_speed_step,
            v6_loop,
            v6_reverse,
            v6_hold,
            v6_filter_cutoff,
            v6_filter_q,
            v6_volume,
            v6_grain_size,
            v6_grain_pitch,
            v6_grain_pitch_step,
            v6_grain_density,
            v6_grain_spray,
            v6_grain_feedback,
            v6_grain_direction,
            v6_grain_mix
        ),
        _ => vc!(
            v7_start,
            v7_end,
            v7_speed,
            v7_speed_step,
            v7_loop,
            v7_reverse,
            v7_hold,
            v7_filter_cutoff,
            v7_filter_q,
            v7_volume,
            v7_grain_size,
            v7_grain_pitch,
            v7_grain_pitch_step,
            v7_grain_density,
            v7_grain_spray,
            v7_grain_feedback,
            v7_grain_direction,
            v7_grain_mix
        ),
    }
}
