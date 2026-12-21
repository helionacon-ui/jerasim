//! The two looks of the app, chosen at start. «Banco de trabajo»: a white sheet with a dotted
//! grid, the component bins on the left and coloured wires, for those who come from a workbench
//! style simulator. «Esquema clásico»: one flat bar, a grey sheet and dark-blue drawings, for
//! those who come from a classic SPICE schematic editor. Both are our own design.

use egui::Color32;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Skin {
    Banco,
    Trazo,
}

pub struct Palette {
    pub accent: Color32,
    pub chrome: Color32,
    pub panel: Color32,
    pub canvas: Color32,
    pub grid: Color32,
    /// A wire at 0 and at 1.
    pub wire: Color32,
    pub wire_on: Color32,
    pub part: Color32,
    pub part_fill: Color32,
    pub text: Color32,
    pub dim: Color32,
    pub error: Color32,
    pub ok: Color32,
    pub rounding: u8,
}

const fn rgb(h: u32) -> Color32 {
    Color32::from_rgb((h >> 16) as u8, (h >> 8) as u8, h as u8)
}

impl Skin {
    pub fn title(self) -> &'static str {
        match self {
            Skin::Banco => "Banco de trabajo",
            Skin::Trazo => "Esquema clásico",
        }
    }
    pub fn about(self) -> &'static str {
        match self {
            Skin::Banco => "Si vienes de Multisim: componentes por familias a la izquierda, hoja blanca con puntos, cables de color.",
            Skin::Trazo => "Si vienes de LTspice: una sola barra, hoja gris, dibujo en azul oscuro y todo a un toque.",
        }
    }
    pub fn palette(self) -> Palette {
        match self {
            Skin::Banco => Palette {
                accent: rgb(0x1f4fd1),
                chrome: rgb(0xeef1f6),
                panel: rgb(0xffffff),
                canvas: rgb(0xffffff),
                grid: rgb(0xc9d1de),
                wire: rgb(0xb23a3a),
                wire_on: rgb(0x12a150),
                part: rgb(0x1f3fa8),
                part_fill: rgb(0xf6f8fd),
                text: rgb(0x141a24),
                dim: rgb(0x6b7686),
                error: rgb(0xc62828),
                ok: rgb(0x1e8e3e),
                rounding: 6,
            },
            Skin::Trazo => Palette {
                accent: rgb(0x000080),
                chrome: rgb(0xd4d0c8),
                panel: rgb(0xe8e6e0),
                canvas: rgb(0xc4c4c4),
                grid: rgb(0xa8a8a8),
                wire: rgb(0x000080),
                wire_on: rgb(0xd01010),
                part: rgb(0x000080),
                part_fill: rgb(0xd6d6d6),
                text: rgb(0x000000),
                dim: rgb(0x505050),
                error: rgb(0xb00000),
                ok: rgb(0x006000),
                rounding: 0,
            },
        }
    }
}

/// Group colours for Karnaugh maps and signals.
pub const SERIES: [Color32; 8] =
    [rgb(0x1f5fc8), rgb(0xe06c1a), rgb(0x2a9d4a), rgb(0x9b3cb8), rgb(0xd1a313), rgb(0x1fa7c0), rgb(0xc0304a), rgb(0x6b7686)];

pub fn apply(ctx: &egui::Context, skin: Skin, touch: bool) {
    let pal = skin.palette();
    ctx.set_theme(egui::ThemePreference::Light);
    ctx.all_styles_mut(|style| {
        style.visuals = egui::Visuals::light();
        style.visuals.override_text_color = Some(pal.text);
        style.visuals.selection.bg_fill = pal.accent.gamma_multiply(0.30);
        style.visuals.selection.stroke.color = pal.accent;
        style.visuals.hyperlink_color = pal.accent;
        style.visuals.panel_fill = pal.chrome;
        style.visuals.window_fill = pal.panel;
        style.visuals.extreme_bg_color = Color32::WHITE;
        let r = egui::CornerRadius::same(pal.rounding);
        style.visuals.window_corner_radius = r;
        style.visuals.menu_corner_radius = r;
        for w in [
            &mut style.visuals.widgets.noninteractive,
            &mut style.visuals.widgets.inactive,
            &mut style.visuals.widgets.hovered,
            &mut style.visuals.widgets.active,
            &mut style.visuals.widgets.open,
        ] {
            w.corner_radius = r;
        }
        if skin == Skin::Trazo {
            style.visuals.widgets.inactive.weak_bg_fill = rgb(0xdedad2);
            style.visuals.widgets.inactive.bg_stroke = egui::Stroke::new(1.0, rgb(0x808080));
            style.visuals.widgets.hovered.weak_bg_fill = rgb(0xf0eee8);
            style.visuals.window_shadow = egui::Shadow::NONE;
        }
        style.visuals.widgets.hovered.bg_stroke.color = pal.accent;
        if touch {
            style.spacing.interact_size.y = 40.0;
            style.spacing.button_padding = egui::vec2(10.0, 6.0);
            style.spacing.item_spacing = egui::vec2(8.0, 8.0);
            style.spacing.scroll.bar_width = 10.0;
        }
        let mono = skin == Skin::Trazo;
        for (ts, font) in style.text_styles.iter_mut() {
            font.size = match ts {
                egui::TextStyle::Heading => 19.0,
                egui::TextStyle::Body | egui::TextStyle::Button => {
                    if touch {
                        16.0
                    } else {
                        14.5
                    }
                }
                egui::TextStyle::Monospace => 14.0,
                egui::TextStyle::Small => 12.0,
                _ => font.size,
            };
            if mono && matches!(ts, egui::TextStyle::Button) {
                font.family = egui::FontFamily::Monospace;
                font.size -= 1.0;
            }
        }
    });
}
