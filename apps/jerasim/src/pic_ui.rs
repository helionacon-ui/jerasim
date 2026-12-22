//! The «Micro» page: a PIC16F84A in assembler on a virtual board. The user writes the program,
//! assembles it and runs or steps it; the input pins are switches and the output pins are LEDs.

use crate::Env;
use egui::{Color32, FontId, RichText};
use jerasim_engine::Project;
use jerasim_engine::pic::{Cpu, Program, assemble};

#[derive(Default)]
pub struct PicUi {
    cpu: Option<Cpu>,
    prog: Program,
    built: String,
    running: bool,
    speed: f32,
    last: Option<f64>,
    step_once: bool,
}

impl PicUi {
    pub fn reset(&mut self) {
        self.cpu = None;
        self.running = false;
        self.last = None;
    }

    fn rebuild(&mut self, src: &str) {
        self.prog = assemble(src);
        self.cpu = Some(Cpu::new());
        self.built = src.to_string();
    }

    pub fn show(&mut self, ui: &mut egui::Ui, project: &mut Project, env: &mut Env) {
        let pal = env.pal;
        if self.speed == 0.0 {
            self.speed = 8.0;
        }
        if self.cpu.is_none() {
            self.rebuild(&project.pic.source.clone());
        }

        self.top_bar(ui, project, env);
        self.board(ui, env);

        // Advance.
        let run_now = self.running && self.prog.errors.is_empty();
        let now = ui.input(|i| i.time);
        self.last = Some(now);
        let burst = if run_now { (self.speed * 6.0) as u32 } else { 0 };
        let step = std::mem::take(&mut self.step_once);
        if let Some(cpu) = &mut self.cpu {
            if step {
                cpu.step(&self.prog);
            }
            for _ in 0..burst {
                if cpu.halted {
                    break;
                }
                cpu.step(&self.prog);
            }
        }
        if run_now && !self.cpu.as_ref().is_some_and(|c| c.halted) {
            ui.ctx().request_repaint();
        }

        egui::CentralPanel::default().frame(egui::Frame::new().fill(pal.panel).inner_margin(egui::Margin::same(8))).show(ui, |ui| {
            ui.columns(2, |cols| {
                self.editor(&mut cols[0], project, env);
                self.registers(&mut cols[1], env);
            });
        });
    }

    fn top_bar(&mut self, ui: &mut egui::Ui, project: &mut Project, env: &mut Env) {
        let pal = env.pal;
        egui::Panel::top("pic_bar").frame(egui::Frame::new().fill(pal.chrome).inner_margin(egui::Margin::symmetric(8, 4))).show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                if ui.button("Ensamblar").clicked() {
                    self.rebuild(&project.pic.source.clone());
                    self.running = false;
                }
                let play = if self.running { "Pausa" } else { "Marcha" };
                if ui.button(play).clicked() {
                    self.running = !self.running;
                    self.last = None;
                }
                if ui.button("Paso").clicked() {
                    self.step_once = true;
                }
                if ui.button("Reiniciar").clicked() {
                    self.rebuild(&project.pic.source.clone());
                    self.running = false;
                }
                ui.separator();
                ui.label("Velocidad");
                ui.add(egui::Slider::new(&mut self.speed, 1.0..=60.0).logarithmic(true));
                if let Some(cpu) = &self.cpu {
                    ui.separator();
                    ui.label(
                        RichText::new(if cpu.halted {
                            "detenido"
                        } else if self.running {
                            "en marcha"
                        } else {
                            "en pausa"
                        })
                        .color(pal.dim),
                    );
                }
            });
        });
    }

    fn editor(&mut self, ui: &mut egui::Ui, project: &mut Project, env: &Env) {
        let pal = env.pal;
        ui.label(RichText::new("Programa (ensamblador PIC)").strong());
        let changed = egui::ScrollArea::vertical().id_salt("pic_src").max_height(360.0).show(ui, |ui| {
            ui.add(
                egui::TextEdit::multiline(&mut project.pic.source)
                    .font(egui::TextStyle::Monospace)
                    .code_editor()
                    .desired_rows(16)
                    .desired_width(f32::INFINITY),
            )
            .changed()
        });
        if changed.inner {
            // Edited: reassemble on the next frame but keep the user typing smoothly.
            self.built.clear();
        }
        if self.built != project.pic.source {
            self.rebuild(&project.pic.source.clone());
        }
        for e in self.prog.errors.iter().take(6) {
            ui.colored_label(pal.error, e);
        }
    }

    fn registers(&mut self, ui: &mut egui::Ui, env: &Env) {
        let pal = env.pal;
        let Some(cpu) = &self.cpu else { return };
        ui.label(RichText::new("Registros").strong());
        egui::Grid::new("pic_regs").spacing([14.0, 4.0]).show(ui, |ui| {
            let hex = |v: u8| format!("{v:#04X}  ({v})");
            ui.label("W");
            ui.label(hex(cpu.w));
            ui.end_row();
            ui.label("PC");
            ui.label(format!("{:#06X}", cpu.pc));
            ui.end_row();
            ui.label("STATUS");
            ui.horizontal(|ui| {
                for (name, on) in [("C", cpu.flag_c()), ("DC", cpu.flag_dc()), ("Z", cpu.flag_z())] {
                    ui.label(RichText::new(name).color(if on { pal.wire_on } else { pal.dim }).strong());
                }
                ui.label(RichText::new(format!("banco {}", cpu.bank())).color(pal.dim));
            });
            ui.end_row();
            ui.label("TMR0");
            ui.label(hex(cpu.tmr0));
            ui.end_row();
            ui.label("FSR");
            ui.label(hex(cpu.fsr));
            ui.end_row();
            ui.label("Pila");
            ui.label(format!("{} niveles", cpu.stack.len()));
            ui.end_row();
        });
        ui.separator();
        ui.label(RichText::new("Programa").strong());
        let cur = self.prog.line_at.get(cpu.pc as usize).copied().flatten();
        egui::ScrollArea::vertical().id_salt("pic_dis").max_height(240.0).show(ui, |ui| {
            for (i, raw) in self.built.lines().enumerate() {
                let mut txt = RichText::new(format!("{:>3}  {}", i + 1, raw)).font(FontId::monospace(12.0));
                if cur == Some(i) {
                    txt = txt.color(Color32::WHITE).background_color(pal.accent);
                } else {
                    txt = txt.color(pal.text);
                }
                ui.label(txt);
            }
        });
    }

    /// The virtual board: PORTA and PORTB. Input bits are switches, output bits are LEDs.
    fn board(&mut self, ui: &mut egui::Ui, env: &Env) {
        let pal = env.pal;
        let Some(cpu) = &mut self.cpu else { return };
        egui::Panel::bottom("pic_board").frame(egui::Frame::new().fill(pal.chrome).inner_margin(egui::Margin::same(8))).show(ui, |ui| {
            port_row(ui, cpu, 0, "PORTA", 5, pal);
            ui.add_space(4.0);
            port_row(ui, cpu, 1, "PORTB", 8, pal);
            ui.label(
                RichText::new("Las patillas de salida (TRIS=0) son LEDs; las de entrada (TRIS=1), interruptores que puedes pulsar.")
                    .color(pal.dim)
                    .small(),
            );
        });
    }
}

/// One port as a row of pins, most significant first.
fn port_row(ui: &mut egui::Ui, cpu: &mut Cpu, port: u8, name: &str, bits: u8, pal: &crate::theme::Palette) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(name).strong());
        for b in (0..bits).rev() {
            let output = cpu.is_output(port, b);
            let level = if port == 0 { cpu.porta() } else { cpu.portb() } >> b & 1 == 1;
            ui.vertical(|ui| {
                ui.label(RichText::new(format!("{}{b}", if port == 0 { 'A' } else { 'B' })).small().color(pal.dim));
                if output {
                    // An LED.
                    let (rect, _) = ui.allocate_exact_size(egui::Vec2::splat(22.0), egui::Sense::hover());
                    ui.painter().circle(rect.center(), 9.0, if level { pal.wire_on } else { pal.canvas }, egui::Stroke::new(1.5, pal.part));
                } else {
                    // A switch.
                    let text = RichText::new(if level { "1" } else { "0" }).strong().color(if level { pal.wire_on } else { pal.text });
                    if ui
                        .add(egui::Button::new(text).min_size(egui::Vec2::splat(22.0)).fill(if level {
                            pal.wire_on.gamma_multiply(0.22)
                        } else {
                            pal.panel
                        }))
                        .clicked()
                    {
                        cpu.set_pin(port, b, !level);
                    }
                }
            });
        }
    });
}
