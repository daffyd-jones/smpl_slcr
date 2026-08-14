use crate::synth::{SampleData, VoicePool};
use crate::SampleSynthParams;
use nih_plug::prelude::*;
use nih_plug_egui::egui::{self};
use parking_lot::RwLock;
use std::sync::Arc;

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
    pub const WAVEFORM_INACTIVE: Color32 = Color32::from_rgba_premultiplied(60, 80, 120, 160);
    pub const WAVEFORM_ACTIVE: Color32 = Color32::from_rgb(92, 168, 255);
}

pub fn build_ui(
    ctx: &egui::Context,
    setter: &ParamSetter,
    params: &Arc<SampleSynthParams>,
    sample_data: &Arc<RwLock<Option<SampleData>>>,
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

    egui::CentralPanel::default()
        .frame(egui::Frame::new().fill(palette::BG_DARK))
        .show(ctx, |ui| {
            ui.set_width(ui.available_width());
            ui.add_space(8.0);

            ui.horizontal(|ui| {
                ui.add_space(12.0);
                ui.label(
                    egui::RichText::new("Sample Slicer")
                        .size(14.0)
                        .color(palette::ACCENT_BLUE)
                        .strong(),
                );
            });
            ui.add_space(8.0);
            ui.separator();
            ui.add_space(8.0);

            ui.horizontal(|ui| {
                ui.add_space(12.0);
                let sample_guard = sample_data.read();
                let sample_ref = sample_guard.as_ref();
                draw_waveform_panel(ui, sample_ref, params, *selected);
                ui.add_space(12.0);
            });
            ui.add_space(8.0);

            ui.horizontal(|ui| {
                ui.add_space(12.0);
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
                {
                    let sample_guard = sample_data.read();
                    if let Some(s) = sample_guard.as_ref() {
                        ui.add_space(10.0);
                        ui.label(
                            egui::RichText::new(format!("● {}", s.name))
                                .size(11.0)
                                .color(palette::ACCENT_GREEN),
                        );
                    }
                }
            });
            ui.add_space(12.0);

            ui.separator();
            ui.add_space(10.0);

            ui.horizontal(|ui| {
                ui.add_space(12.0);
                for i in 0..8 {
                    let is_selected = *selected == i;
                    let btn_text = format!("{}", i + 1);
                    let btn_color = if is_selected {
                        palette::ACCENT_BLUE
                    } else {
                        palette::TEXT_DIM
                    };
                    let btn = egui::Button::new(
                        egui::RichText::new(&btn_text)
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
            ui.add_space(12.0);

            ui.separator();
            ui.add_space(10.0);
            match *selected {
                0 => draw_voice_controls(ui, setter, params, 0),
                1 => draw_voice_controls(ui, setter, params, 1),
                2 => draw_voice_controls(ui, setter, params, 2),
                3 => draw_voice_controls(ui, setter, params, 3),
                4 => draw_voice_controls(ui, setter, params, 4),
                5 => draw_voice_controls(ui, setter, params, 5),
                6 => draw_voice_controls(ui, setter, params, 6),
                7 => draw_voice_controls(ui, setter, params, 7),
                _ => {}
            }
        });
}

fn draw_voice_controls(
    ui: &mut egui::Ui,
    setter: &ParamSetter,
    params: &Arc<SampleSynthParams>,
    // voice_pool: &VoicePool,
    voice_idx: usize,
) {
    let (
        start,
        end,
        speed,
        loop_param,
        reverse,
        hold,
        filter_cutoff,
        filter_q,
        volume,
        grain_size,
        grain_pitch,
        grain_density,
        grain_spray,
        grain_feedback,
        grain_direction,
        grain_mix,
    ) = match voice_idx {
        0 => (
            &params.v0_start,
            &params.v0_end,
            &params.v0_speed,
            &params.v0_loop,
            &params.v0_reverse,
            &params.v0_hold,
            &params.v0_filter_cutoff,
            &params.v0_filter_q,
            &params.v0_volume,
            &params.v0_grain_size,
            &params.v0_grain_pitch,
            &params.v0_grain_density,
            &params.v0_grain_spray,
            &params.v0_grain_feedback,
            &params.v0_grain_direction,
            &params.v0_grain_mix,
        ),
        1 => (
            &params.v1_start,
            &params.v1_end,
            &params.v1_speed,
            &params.v1_loop,
            &params.v1_reverse,
            &params.v1_hold,
            &params.v1_filter_cutoff,
            &params.v1_filter_q,
            &params.v1_volume,
            &params.v1_grain_size,
            &params.v1_grain_pitch,
            &params.v1_grain_density,
            &params.v1_grain_spray,
            &params.v1_grain_feedback,
            &params.v1_grain_direction,
            &params.v1_grain_mix,
        ),
        2 => (
            &params.v2_start,
            &params.v2_end,
            &params.v2_speed,
            &params.v2_loop,
            &params.v2_reverse,
            &params.v2_hold,
            &params.v2_filter_cutoff,
            &params.v2_filter_q,
            &params.v2_volume,
            &params.v2_grain_size,
            &params.v2_grain_pitch,
            &params.v2_grain_density,
            &params.v2_grain_spray,
            &params.v2_grain_feedback,
            &params.v2_grain_direction,
            &params.v2_grain_mix,
        ),
        3 => (
            &params.v3_start,
            &params.v3_end,
            &params.v3_speed,
            &params.v3_loop,
            &params.v3_reverse,
            &params.v3_hold,
            &params.v3_filter_cutoff,
            &params.v3_filter_q,
            &params.v3_volume,
            &params.v3_grain_size,
            &params.v3_grain_pitch,
            &params.v3_grain_density,
            &params.v3_grain_spray,
            &params.v3_grain_feedback,
            &params.v3_grain_direction,
            &params.v3_grain_mix,
        ),
        4 => (
            &params.v4_start,
            &params.v4_end,
            &params.v4_speed,
            &params.v4_loop,
            &params.v4_reverse,
            &params.v4_hold,
            &params.v4_filter_cutoff,
            &params.v4_filter_q,
            &params.v4_volume,
            &params.v4_grain_size,
            &params.v4_grain_pitch,
            &params.v4_grain_density,
            &params.v4_grain_spray,
            &params.v4_grain_feedback,
            &params.v4_grain_direction,
            &params.v4_grain_mix,
        ),
        5 => (
            &params.v5_start,
            &params.v5_end,
            &params.v5_speed,
            &params.v5_loop,
            &params.v5_reverse,
            &params.v5_hold,
            &params.v5_filter_cutoff,
            &params.v5_filter_q,
            &params.v5_volume,
            &params.v5_grain_size,
            &params.v5_grain_pitch,
            &params.v5_grain_density,
            &params.v5_grain_spray,
            &params.v5_grain_feedback,
            &params.v5_grain_direction,
            &params.v5_grain_mix,
        ),
        6 => (
            &params.v6_start,
            &params.v6_end,
            &params.v6_speed,
            &params.v6_loop,
            &params.v6_reverse,
            &params.v6_hold,
            &params.v6_filter_cutoff,
            &params.v6_filter_q,
            &params.v6_volume,
            &params.v6_grain_size,
            &params.v6_grain_pitch,
            &params.v6_grain_density,
            &params.v6_grain_spray,
            &params.v6_grain_feedback,
            &params.v6_grain_direction,
            &params.v6_grain_mix,
        ),
        _ => (
            &params.v7_start,
            &params.v7_end,
            &params.v7_speed,
            &params.v7_loop,
            &params.v7_reverse,
            &params.v7_hold,
            &params.v7_filter_cutoff,
            &params.v7_filter_q,
            &params.v7_volume,
            &params.v7_grain_size,
            &params.v7_grain_pitch,
            &params.v7_grain_density,
            &params.v7_grain_spray,
            &params.v7_grain_feedback,
            &params.v7_grain_direction,
            &params.v7_grain_mix,
        ),
    };
    // let available = ui.available_width();
    let available_height = ui.available_height();
    // let ratio = 0.4;
    // let left_panel_width = available * ratio;
    let gap = 10.0;
    let left_margin = 12.0;
    let right_margin = 12.0;

    let available = ui.available_width();

    let usable = available - gap - left_margin - right_margin;

    let left_width = usable * 0.53;
    let right_width = usable * 0.35;
    ui.horizontal(|ui| {
        ui.allocate_ui(egui::vec2(left_width, available_height), |ui| {
            egui::Frame::new()
                .fill(palette::BG_PANEL)
                .corner_radius(6.0)
                .inner_margin(egui::Margin::symmetric(40, 30))
                .outer_margin(egui::Margin {
                    left: 15,
                    right: 0,
                    top: 4,
                    bottom: 14,
                })
                .stroke(egui::Stroke::new(1.0, palette::BORDER))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.set_height(ui.available_height());
                    ui.vertical(|ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                egui::RichText::new("SAMPLE REGION")
                                    .size(11.5)
                                    .color(palette::TEXT_DIM)
                                    .strong(),
                            );
                            ui.add_space(90.0);
                            ui.label(
                                egui::RichText::new("FILTER")
                                    .size(11.5)
                                    .color(palette::TEXT_DIM)
                                    .strong(),
                            );
                            ui.add_space(93.0);
                            ui.label(
                                egui::RichText::new("OUTPUT")
                                    .size(11.5)
                                    .color(palette::TEXT_DIM)
                                    .strong(),
                            );
                        });
                        ui.add_space(28.0);
                        ui.horizontal(|ui| {
                            simple_knob(ui, setter, start, "Start", palette::ACCENT_GREEN);
                            simple_knob(ui, setter, end, "End", palette::ACCENT_RED);
                            simple_knob(ui, setter, speed, "Speed", palette::ACCENT_BLUE);
                            ui.add_space(6.0);
                            ui.separator();
                            ui.add_space(6.0);
                            simple_knob(ui, setter, filter_cutoff, "Cutoff", palette::ACCENT_TEAL);
                            simple_knob(ui, setter, filter_q, "Resonance", palette::ACCENT_TEAL);
                            ui.add_space(6.0);
                            ui.separator();
                            ui.add_space(6.0);
                            simple_knob(ui, setter, volume, "Volume", palette::ACCENT_BLUE);
                        });
                        ui.add_space(32.0);
                        ui.horizontal(|ui| {
                            let mut loop_val = loop_param.value();
                            if ui.checkbox(&mut loop_val, "Loop").changed() {
                                setter.set_parameter(loop_param, loop_val);
                            }
                            ui.add_space(8.0);
                            let mut reverse_val = reverse.value();
                            if ui.checkbox(&mut reverse_val, "Reverse").changed() {
                                setter.set_parameter(reverse, reverse_val);
                            }
                            ui.add_space(8.0);
                            let mut hold_val = hold.value();
                            if ui.checkbox(&mut hold_val, "Hold").changed() {
                                setter.set_parameter(hold, hold_val);
                            }
                        });
                    });
                });
        });
        ui.add_space(gap);
        ui.allocate_ui(egui::vec2(right_width, available_height), |ui| {
            egui::Frame::new()
                .fill(palette::BG_PANEL)
                .corner_radius(6.0)
                .inner_margin(egui::Margin::symmetric(40, 30))
                .outer_margin(egui::Margin {
                    left: 0,
                    right: 12,
                    top: 4,
                    bottom: 14,
                })
                .stroke(egui::Stroke::new(1.0, palette::BORDER))
                .show(ui, |ui| {
                    // ui.set_width(ui.available_width());
                    ui.set_width(right_width);
                    ui.set_height(ui.available_height());
                    ui.vertical(|ui| {
                        ui.label(
                            egui::RichText::new("GRANULAR SYNTH")
                                .size(11.5)
                                .color(palette::TEXT_DIM)
                                .strong(),
                        );
                        ui.add_space(28.0);
                        ui.horizontal(|ui| {
                            let knob_count = 6;
                            let knob_width = 55.0; // whatever your knob occupies

                            let total_knob_width = knob_width * knob_count as f32;
                            let remaining = (ui.available_width() - total_knob_width).max(0.0);

                            let gap = remaining / (knob_count - 1) as f32;

                            simple_knob(ui, setter, grain_size, "Size", palette::ACCENT_AMBER);
                            ui.add_space(gap);
                            simple_knob(ui, setter, grain_pitch, "Pitch", palette::ACCENT_AMBER);
                            ui.add_space(gap);
                            simple_knob(
                                ui,
                                setter,
                                grain_density,
                                "Density",
                                palette::ACCENT_AMBER,
                            );
                            ui.add_space(gap);
                            simple_knob(ui, setter, grain_spray, "Spray", palette::ACCENT_AMBER);
                            ui.add_space(gap);
                            simple_knob(
                                ui,
                                setter,
                                grain_feedback,
                                "Feedback",
                                palette::ACCENT_AMBER,
                            );
                            ui.add_space(gap);
                            simple_knob(ui, setter, grain_mix, "Mix", palette::ACCENT_TEAL);
                        });
                        ui.add_space(28.0);
                        ui.vertical(|ui| {
                            ui.label(
                                egui::RichText::new("Direction")
                                    .size(10.5)
                                    .color(palette::TEXT_DIM),
                            );
                            ui.add_space(10.0);
                            ui.horizontal(|ui| {
                                for dir_val in 0..=2 {
                                    let label = match dir_val {
                                        0 => "->",
                                        1 => "<-",
                                        _ => "<>",
                                    };
                                    if ui.button(label).clicked() {
                                        setter.set_parameter(grain_direction, dir_val);
                                    }
                                    ui.add_space(8.0);
                                }
                            });
                        });
                    });
                });
        });

        // ui.add_space(right_margin);
    });
}

fn simple_knob(
    ui: &mut egui::Ui,
    setter: &ParamSetter,
    param: &FloatParam,
    label: &str,
    color: egui::Color32,
) {
    ui.vertical(|ui| {
        ui.set_max_width(50.0);
        let normalized = param.unmodulated_normalized_value();
        let size = 48.0;
        let (rect, response) =
            ui.allocate_exact_size(egui::vec2(size, size), egui::Sense::click_and_drag());

        if response.double_clicked() {
            setter.begin_set_parameter(param);
            setter.set_parameter_normalized(param, param.default_normalized_value());
            setter.end_set_parameter(param);
        }

        if response.drag_started() {
            setter.begin_set_parameter(param);
        }
        if response.dragged() {
            let speed = if ui.input(|i| i.modifiers.shift) {
                0.0015
            } else {
                0.005
            };
            let delta = -response.drag_delta().y * speed;
            let new_val = (normalized + delta).clamp(0.0, 1.0);
            setter.set_parameter_normalized(param, new_val);
        }
        if response.drag_stopped() {
            setter.end_set_parameter(param);
        }

        if ui.is_rect_visible(rect) {
            draw_simple_knob(ui.painter(), rect, normalized, color);
        }

        ui.add_space(3.0);
        ui.label(
            egui::RichText::new(label)
                .size(10.0)
                .color(palette::TEXT_DIM),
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

#[derive(Clone, Copy)]
struct WaveformView {
    zoom: f32,
    scroll: f32,
}

impl Default for WaveformView {
    fn default() -> Self {
        Self {
            zoom: 1.0,
            scroll: 0.0,
        }
    }
}

impl WaveformView {
    /// Visible (start, end) window in normalized 0.0..=1.0 sample space.
    fn window(&self) -> (f32, f32) {
        let zoom = self.zoom.max(1.0);
        let width = (1.0 / zoom).clamp(0.0001, 1.0);
        let max_start = (1.0 - width).max(0.0);
        let start = self.scroll.clamp(0.0, max_start);
        (start, start + width)
    }
}

fn draw_waveform_panel(
    ui: &mut egui::Ui,
    sample: Option<&SampleData>,
    params: &Arc<SampleSynthParams>,
    selected_voice: usize,
) {
    let height = 140.0;
    let available_width = ui.available_width();
    let (rect, response) = ui.allocate_exact_size(
        egui::vec2(available_width, height),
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

    let samples = &data.samples;
    let n = samples.len();
    if n == 0 {
        return;
    }

    // Zoom (scroll wheel, centered on the cursor) + pan (click-drag).
    // Double-click resets the view. Stored in egui's temp memory so it
    // persists across frames without needing extra plugin state.
    let view_id = egui::Id::new("sample_slicer_waveform_view");
    let mut view = ui
        .ctx()
        .memory_mut(|mem| mem.data.get_temp::<WaveformView>(view_id))
        .unwrap_or_default();

    if let Some(hover_pos) = response.hover_pos() {
        let scroll_delta = ui.input(|i| i.raw_scroll_delta.y);
        if scroll_delta.abs() > 0.0 {
            let (old_start, old_end) = view.window();
            let old_width = (old_end - old_start).max(0.0001);
            let cursor_frac = ((hover_pos.x - rect.left()) / rect.width()).clamp(0.0, 1.0);
            let hover_norm = old_start + cursor_frac * old_width;

            let zoom_factor = (1.0 + scroll_delta * 0.0025).clamp(0.5, 2.0);
            view.zoom = (view.zoom * zoom_factor).clamp(1.0, 50.0);

            let new_width = (1.0 / view.zoom).clamp(0.0001, 1.0);
            view.scroll = hover_norm - cursor_frac * new_width;
        }
    }

    if response.dragged() {
        let (start, end) = view.window();
        let width = end - start;
        view.scroll -= response.drag_delta().x / rect.width().max(1.0) * width;
    }

    if response.double_clicked() {
        view = WaveformView::default();
    }

    ui.ctx()
        .memory_mut(|mem| mem.data.insert_temp(view_id, view));

    let (view_start, view_end) = view.window();
    let view_width = (view_end - view_start).max(0.0001);

    let (start_norm, end_norm) = get_voice_start_end(params, selected_voice);

    let pad = egui::vec2(4.0, 4.0);
    let inner = egui::Rect::from_min_max(rect.min + pad, rect.max - pad);
    let w = inner.width();
    let mid_y = inner.center().y;
    let half_h = inner.height() * 0.5;

    let to_screen_x = |norm: f32| inner.left() + ((norm - view_start) / view_width) * w;

    let start_x = to_screen_x(start_norm);
    let end_x = to_screen_x(end_norm);
    let num_px = w.max(1.0) as usize;

    let all_points: Vec<egui::Pos2> = (0..num_px)
        .map(|px| {
            let ratio = view_start + (px as f32 / num_px as f32) * view_width;
            let idx = (ratio.clamp(0.0, 1.0) * (n - 1) as f32).round() as usize;
            let idx = idx.min(n - 1);
            let amp = samples[idx];
            egui::pos2(inner.left() + px as f32, mid_y - amp * half_h)
        })
        .collect();

    if all_points.len() >= 2 {
        painter.add(egui::Shape::line(
            all_points.clone(),
            egui::Stroke::new(1.0, palette::WAVEFORM_INACTIVE),
        ));
    }

    let region_start_frac = ((start_norm - view_start) / view_width).clamp(0.0, 1.0);
    let region_end_frac = ((end_norm - view_start) / view_width).clamp(0.0, 1.0);
    let start_px = (region_start_frac * num_px as f32) as usize;
    let end_px = (region_end_frac * num_px as f32).ceil() as usize;
    let end_px = end_px.min(all_points.len());
    if start_px < end_px && end_px <= all_points.len() {
        painter.add(egui::Shape::line(
            all_points[start_px..end_px].to_vec(),
            egui::Stroke::new(1.5, palette::WAVEFORM_ACTIVE),
        ));
    }

    let dim = egui::Color32::from_rgba_premultiplied(0, 0, 0, 110);
    if start_x > inner.left() + 1.0 {
        painter.rect_filled(
            egui::Rect::from_min_max(
                inner.min,
                egui::pos2(start_x.min(inner.right()), inner.max.y),
            ),
            0.0,
            dim,
        );
    }
    if end_x < inner.right() - 1.0 {
        painter.rect_filled(
            egui::Rect::from_min_max(egui::pos2(end_x.max(inner.left()), inner.min.y), inner.max),
            0.0,
            dim,
        );
    }

    if start_x >= inner.left() - 1.0 && start_x <= inner.right() + 1.0 {
        painter.line_segment(
            [
                egui::pos2(start_x, inner.top()),
                egui::pos2(start_x, inner.bottom()),
            ],
            egui::Stroke::new(2.0, palette::ACCENT_GREEN),
        );
        let ts = 6.0f32;
        painter.add(egui::Shape::convex_polygon(
            vec![
                egui::pos2(start_x, inner.top() + 2.0),
                egui::pos2(start_x + ts, inner.top() + ts / 1.5),
                egui::pos2(start_x, inner.top() + ts * 1.3),
            ],
            palette::ACCENT_GREEN,
            egui::Stroke::NONE,
        ));
    }

    if end_x >= inner.left() - 1.0 && end_x <= inner.right() + 1.0 {
        painter.line_segment(
            [
                egui::pos2(end_x, inner.top()),
                egui::pos2(end_x, inner.bottom()),
            ],
            egui::Stroke::new(2.0, palette::ACCENT_RED),
        );
        let ts = 6.0f32;
        painter.add(egui::Shape::convex_polygon(
            vec![
                egui::pos2(end_x, inner.top() + 2.0),
                egui::pos2(end_x - ts, inner.top() + ts / 1.5),
                egui::pos2(end_x, inner.top() + ts * 1.3),
            ],
            palette::ACCENT_RED,
            egui::Stroke::NONE,
        ));
    }

    let label = format!("{}  |  {} samples @ {} Hz", data.name, n, data.sample_rate);
    painter.text(
        inner.min + egui::vec2(8.0, 6.0),
        egui::Align2::LEFT_TOP,
        &label,
        egui::FontId::proportional(10.0),
        palette::TEXT_DIM,
    );

    let hint = if view.zoom > 1.01 {
        format!(
            "{:.1}x  ·  scroll to zoom  ·  drag to pan  ·  double-click to reset",
            view.zoom
        )
    } else {
        "scroll to zoom".to_string()
    };
    painter.text(
        inner.max - egui::vec2(8.0, 6.0),
        egui::Align2::RIGHT_BOTTOM,
        hint,
        egui::FontId::proportional(9.0),
        palette::TEXT_DIM,
    );
}

// fn draw_waveform_panel(
//     ui: &mut egui::Ui,
//     sample: Option<&SampleData>,
//     params: &Arc<SampleSynthParams>,
//     selected_voice: usize,
// ) {
//     let height = 140.0;
//     let available_width = ui.available_width();
//     let (rect, _response) =
//         ui.allocate_exact_size(egui::vec2(available_width, height), egui::Sense::hover());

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

//     let (start_norm, end_norm) = get_voice_start_end(params, selected_voice);

//     let pad = egui::vec2(4.0, 4.0);
//     let inner = egui::Rect::from_min_max(rect.min + pad, rect.max - pad);
//     let w = inner.width();
//     let mid_y = inner.center().y;
//     let half_h = inner.height() * 0.5;

//     let start_x = inner.left() + start_norm * w;
//     let end_x = inner.left() + end_norm * w;
//     let num_px = w as usize;

//     let all_points: Vec<egui::Pos2> = (0..num_px)
//         .map(|px| {
//             let ratio = px as f32 / num_px as f32;
//             let idx = (ratio * n as f32) as usize;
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

//     let start_px = (start_norm * num_px as f32) as usize;
//     let end_px = (end_norm * num_px as f32).ceil() as usize;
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
//             egui::Rect::from_min_max(inner.min, egui::pos2(start_x, inner.max.y)),
//             0.0,
//             dim,
//         );
//     }
//     if end_x < inner.right() - 1.0 {
//         painter.rect_filled(
//             egui::Rect::from_min_max(egui::pos2(end_x, inner.min.y), inner.max),
//             0.0,
//             dim,
//         );
//     }

//     painter.line_segment(
//         [
//             egui::pos2(start_x, inner.top()),
//             egui::pos2(start_x, inner.bottom()),
//         ],
//         egui::Stroke::new(2.0, palette::ACCENT_GREEN),
//     );

//     let ts = 6.0f32;
//     painter.add(egui::Shape::convex_polygon(
//         vec![
//             egui::pos2(start_x, inner.top() + 2.0),
//             egui::pos2(start_x + ts, inner.top() + ts / 1.5),
//             egui::pos2(start_x, inner.top() + ts * 1.3),
//         ],
//         palette::ACCENT_GREEN,
//         egui::Stroke::NONE,
//     ));

//     painter.line_segment(
//         [
//             egui::pos2(end_x, inner.top()),
//             egui::pos2(end_x, inner.bottom()),
//         ],
//         egui::Stroke::new(2.0, palette::ACCENT_RED),
//     );

//     painter.add(egui::Shape::convex_polygon(
//         vec![
//             egui::pos2(end_x, inner.top() + 2.0),
//             egui::pos2(end_x - ts, inner.top() + ts / 1.5),
//             egui::pos2(end_x, inner.top() + ts * 1.3),
//         ],
//         palette::ACCENT_RED,
//         egui::Stroke::NONE,
//     ));

//     let label = format!("{}  |  {} samples @ {} Hz", data.name, n, data.sample_rate);
//     painter.text(
//         inner.min + egui::vec2(8.0, 6.0),
//         egui::Align2::LEFT_TOP,
//         &label,
//         egui::FontId::proportional(10.0),
//         palette::TEXT_DIM,
//     );
// }

fn get_voice_start_end(params: &Arc<SampleSynthParams>, voice_idx: usize) -> (f32, f32) {
    match voice_idx {
        0 => (
            params.v0_start.unmodulated_plain_value(),
            params.v0_end.unmodulated_plain_value(),
        ),
        1 => (
            params.v1_start.unmodulated_plain_value(),
            params.v1_end.unmodulated_plain_value(),
        ),
        2 => (
            params.v2_start.unmodulated_plain_value(),
            params.v2_end.unmodulated_plain_value(),
        ),
        3 => (
            params.v3_start.unmodulated_plain_value(),
            params.v3_end.unmodulated_plain_value(),
        ),
        4 => (
            params.v4_start.unmodulated_plain_value(),
            params.v4_end.unmodulated_plain_value(),
        ),
        5 => (
            params.v5_start.unmodulated_plain_value(),
            params.v5_end.unmodulated_plain_value(),
        ),
        6 => (
            params.v6_start.unmodulated_plain_value(),
            params.v6_end.unmodulated_plain_value(),
        ),
        _ => (
            params.v7_start.unmodulated_plain_value(),
            params.v7_end.unmodulated_plain_value(),
        ),
    }
}
