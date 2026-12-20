//! Native-feeling dark studio Editor Toolbar, Scene Outliner and Live Property
//! Inspector composited cleanly over the 3D viewport, with 1-click toggle to
//! pure Full-Screen Preview mode.
use crate::{
    catalog::Kind,
    pick::Pick,
    structure::{DeckStyle, RiserStyle, Support},
    ui_text::TextRasterizer,
    Mode, Viewer,
};
use protocol::StageObjectKind;

const TOP_BAR_H: i32 = 40;
const PANEL_W: i32 = 324;

const BG_PANEL: [u8; 4] = [14, 19, 27, 255];
const BG_BAR: [u8; 4] = [17, 23, 33, 255];
const BG_CARD: [u8; 4] = [21, 29, 42, 255];
const BG_ROW_ALT: [u8; 4] = [18, 25, 36, 255];
const BG_BTN: [u8; 4] = [29, 39, 55, 255];
const BG_BTN_HOVER: [u8; 4] = [43, 58, 82, 255];
const BG_BTN_DISABLED: [u8; 4] = [20, 26, 36, 255];
const BG_AMBER: [u8; 4] = [217, 119, 6, 255];
const BG_AMBER_HOVER: [u8; 4] = [245, 158, 11, 255];
const BG_CYAN: [u8; 4] = [2, 132, 199, 255];
const BG_CYAN_HOVER: [u8; 4] = [14, 165, 233, 255];
const BG_GREEN: [u8; 4] = [21, 128, 61, 255];
const BG_DANGER: [u8; 4] = [127, 29, 29, 255];
const BG_DANGER_HOVER: [u8; 4] = [153, 27, 27, 255];
const BG_FLOAT: [u8; 4] = [16, 22, 32, 218];
const BG_FLOAT_HOVER: [u8; 4] = [28, 40, 58, 240];
const BORDER: [u8; 4] = [39, 52, 72, 255];
const BORDER_BRIGHT: [u8; 4] = [71, 93, 126, 255];
const ACCENT_AMBER: [u8; 4] = [245, 158, 11, 255];
const ACCENT_CYAN: [u8; 4] = [56, 189, 248, 255];
const TXT_PRIMARY: [u8; 4] = [238, 243, 249, 255];
const TXT_SECONDARY: [u8; 4] = [152, 168, 190, 255];
const TXT_MUTED: [u8; 4] = [98, 114, 138, 255];
const TXT_DARK: [u8; 4] = [12, 16, 22, 255];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OutlinerFilter {
    All,
    Stage,
    Fixtures,
}

#[derive(Clone, Debug, PartialEq)]
pub enum UiAction {
    Command(&'static str),
    ToggleUi,
    SetFilter(OutlinerFilter),
    Select(Pick),
    InspectSelected,
    Nudge {
        delta: [f32; 3],
        yaw: f32,
        pitch: f32,
        size: [f32; 2],
    },
    HeightStep(f32),
    SetDeckStyle(DeckStyle),
    SetRiserStyle(RiserStyle),
    CycleModel(i32),
    ModelAuto,
}

struct Hit {
    rect: [i32; 4], // x, y, w, h
    action: UiAction,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tone {
    Normal,
    Amber,
    Cyan,
    Green,
    Danger,
    Disabled,
    Floating,
}

pub struct InspectorUi {
    pub open: bool,
    pub filter: OutlinerFilter,
    outliner_scroll: i32,
    inspector_scroll: i32,
    outliner_max_scroll: i32,
    inspector_max_scroll: i32,
    outliner_rect: [i32; 4],
    inspector_rect: [i32; 4],
    hover: Option<usize>,
    cursor: Option<[f32; 2]>,
    hits: Vec<Hit>,
    rgba: Vec<u8>,
    dims: [u32; 2],
    text: TextRasterizer,
}

impl InspectorUi {
    pub fn new(open: bool) -> Self {
        Self {
            open,
            filter: OutlinerFilter::All,
            outliner_scroll: 0,
            inspector_scroll: 0,
            outliner_max_scroll: 0,
            inspector_max_scroll: 0,
            outliner_rect: [0; 4],
            inspector_rect: [0; 4],
            hover: None,
            cursor: None,
            hits: Vec::new(),
            rgba: Vec::new(),
            dims: [0, 0],
            text: TextRasterizer::new(),
        }
    }

    pub fn viewport(&self, [w, h]: [u32; 2]) -> [u32; 4] {
        if !self.open || w < 520 || h < 240 {
            return [0, 0, w.max(1), h.max(1)];
        }
        let top = TOP_BAR_H as u32;
        let panel = PANEL_W as u32;
        [0, top, w.saturating_sub(panel).max(1), h.saturating_sub(top).max(1)]
    }

    pub fn contains(&self, full: [u32; 2], [x, y]: [f32; 2]) -> bool {
        let (xi, yi) = (x as i32, y as i32);
        if self.open && full[0] >= 520 && full[1] >= 240 {
            if yi < TOP_BAR_H || xi >= full[0] as i32 - PANEL_W {
                return true;
            }
        }
        self.hit_index([x, y]).is_some()
    }

    fn hit_index(&self, [x, y]: [f32; 2]) -> Option<usize> {
        let (xi, yi) = (x as i32, y as i32);
        self.hits
            .iter()
            .rposition(|h| {
                xi >= h.rect[0]
                    && xi < h.rect[0] + h.rect[2]
                    && yi >= h.rect[1]
                    && yi < h.rect[1] + h.rect[3]
            })
    }

    pub fn hover(&mut self, pos: [f32; 2]) -> bool {
        self.cursor = Some(pos);
        let next = self.hit_index(pos);
        if next != self.hover {
            self.hover = next;
            true
        } else {
            false
        }
    }

    pub fn click(&self, pos: [f32; 2]) -> Option<UiAction> {
        self.hit_index(pos).map(|i| self.hits[i].action.clone())
    }

    pub fn scroll(&mut self, full: [u32; 2], [x, y]: [f32; 2], dy: f32) -> bool {
        if !self.open || !self.contains(full, [x, y]) {
            return false;
        }
        let (xi, yi) = (x as i32, y as i32);
        let step = (-dy * 34.) as i32;
        if in_rect(self.outliner_rect, xi, yi) {
            let next = (self.outliner_scroll + step).clamp(0, self.outliner_max_scroll);
            let changed = next != self.outliner_scroll;
            self.outliner_scroll = next;
            return changed;
        }
        if in_rect(self.inspector_rect, xi, yi) {
            let next = (self.inspector_scroll + step).clamp(0, self.inspector_max_scroll);
            let changed = next != self.inspector_scroll;
            self.inspector_scroll = next;
            return changed;
        }
        true
    }

    pub fn render(&mut self, dims: [u32; 2], v: &Viewer, floating_toggle: bool) -> &[u8] {
        let len = dims[0] as usize * dims[1] as usize * 4;
        if self.dims != dims || self.rgba.len() != len {
            self.dims = dims;
            self.rgba = vec![0u8; len];
        } else {
            self.rgba.fill(0);
        }
        self.hits.clear();
        self.outliner_rect = [0; 4];
        self.inspector_rect = [0; 4];

        let (w, h) = (dims[0] as i32, dims[1] as i32);
        if !self.open || w < 520 || h < 240 {
            if floating_toggle && w >= 220 && h >= 80 {
                let bw = 148;
                let bh = 28;
                let bx = w - bw - 12;
                let by = 12;
                self.button(
                    [bx, by, bw, bh],
                    "インスペクター (V)",
                    Tone::Floating,
                    UiAction::ToggleUi,
                );
            }
            if let Some(pos) = self.cursor {
                self.hover = self.hit_index(pos);
            }
            return &self.rgba;
        }

        self.draw_toolbar(w, v);
        self.draw_sidebar(w, h, v);
        if let Some(pos) = self.cursor {
            self.hover = self.hit_index(pos);
        }
        &self.rgba
    }

    fn draw_toolbar(&mut self, w: i32, v: &Viewer) {
        fill_rect(&mut self.rgba, self.dims, [0, 0, w, TOP_BAR_H], BG_BAR);
        fill_rect(
            &mut self.rgba,
            self.dims,
            [0, TOP_BAR_H - 1, w, 1],
            BORDER,
        );

        let demo = v.mode == Mode::Demo;
        let bh = 26;
        let by = (TOP_BAR_H - bh) / 2;

        // Right-aligned Full-Screen Preview toggle & Undo/Save buttons.
        let mut rx = w - 10;
        let preview_w = 132;
        rx -= preview_w;
        self.button(
            [rx, by, preview_w, bh],
            "プレビューのみ (V)",
            Tone::Cyan,
            UiAction::ToggleUi,
        );
        rx -= 8;

        let full_w = 66;
        rx -= full_w;
        self.button(
            [rx, by, full_w, bh],
            "全画面",
            Tone::Normal,
            UiAction::Command("full"),
        );
        rx -= 10;

        if !demo && rx > 660 {
            for (label, bw, cmd) in [
                ("保存", 52, "save-layout"),
                ("やり直す", 66, "redo"),
                ("戻す", 52, "undo"),
            ] {
                rx -= bw;
                self.button(
                    [rx, by, bw, bh],
                    label,
                    Tone::Normal,
                    UiAction::Command(cmd),
                );
                rx -= 5;
            }
            rx -= 6;
        }

        // Left-aligned primary mode, camera and quick-add buttons.
        let mut lx = 10;
        let add_btn =
            |ui: &mut Self, lx: &mut i32, label: &str, bw: i32, tone: Tone, action: UiAction| {
                if *lx + bw <= rx {
                    ui.button([*lx, by, bw, bh], label, tone, action);
                    *lx += bw + 5;
                }
            };

        add_btn(
            self,
            &mut lx,
            if v.editor.enabled {
                "編集 ON (E)"
            } else {
                "編集 (E)"
            },
            82,
            if demo {
                Tone::Disabled
            } else if v.editor.enabled {
                Tone::Amber
            } else {
                Tone::Normal
            },
            UiAction::Command("edit"),
        );
        add_btn(
            self,
            &mut lx,
            if v.work { "作業灯 ON" } else { "作業灯" },
            72,
            if v.work { Tone::Cyan } else { Tone::Normal },
            UiAction::Command("work"),
        );
        add_btn(
            self,
            &mut lx,
            if v.show_lasers { "レーザー" } else { "レーザーOFF" },
            78,
            if v.show_lasers {
                Tone::Green
            } else {
                Tone::Normal
            },
            UiAction::Command("lasers"),
        );

        // Separator.
        if lx + 8 < rx {
            fill_rect(&mut self.rgba, self.dims, [lx + 2, 9, 1, TOP_BAR_H - 18], BORDER);
            lx += 10;
        }

        for (label, bw, cmd) in [
            ("全体", 46, "fit"),
            ("正面", 46, "front"),
            ("真上", 46, "top"),
            ("斜め", 46, "side"),
            ("周回", 46, "orbit"),
        ] {
            let tone = if cmd == "orbit" && v.orbit {
                Tone::Cyan
            } else {
                Tone::Normal
            };
            add_btn(self, &mut lx, label, bw, tone, UiAction::Command(cmd));
        }

        if !demo && lx + 10 < rx {
            fill_rect(&mut self.rgba, self.dims, [lx + 2, 9, 1, TOP_BAR_H - 18], BORDER);
            lx += 10;
            for (label, bw, cmd) in [
                ("+舞台", 54, "deck"),
                ("+ひな壇", 64, "riser"),
                ("+トラス", 62, "truss"),
                ("+LED", 52, "screen"),
                ("+幕", 44, "mask"),
                ("+M32R", 60, "prop-console"),
                ("+階段", 54, "prop-stairs"),
            ] {
                add_btn(self, &mut lx, label, bw, Tone::Normal, UiAction::Command(cmd));
            }
        }
    }

    fn draw_sidebar(&mut self, w: i32, h: i32, v: &Viewer) {
        let px = w - PANEL_W;
        let py = TOP_BAR_H;
        let ph = h - TOP_BAR_H;

        fill_rect(&mut self.rgba, self.dims, [px, py, PANEL_W, ph], BG_PANEL);
        fill_rect(&mut self.rgba, self.dims, [px, py, 1, ph], BORDER);

        // Split sidebar into Outliner (top ~38%) and Property Inspector (bottom ~62%).
        let split_y = py + ((ph as f32 * 0.38) as i32).clamp(156, 360);
        self.draw_outliner(px, py, PANEL_W, split_y - py, v);
        fill_rect(&mut self.rgba, self.dims, [px + 1, split_y, PANEL_W - 1, 1], BORDER_BRIGHT);
        self.draw_inspector(px, split_y + 1, PANEL_W, h - (split_y + 1), v);
    }

    fn draw_outliner(&mut self, x: i32, y: i32, w: i32, h: i32, v: &Viewer) {
        let pad = 10;
        let mut cy = y + 8;

        // Section title & counts.
        let stage_count = v.show.patch.stage_objects.len();
        let lamp_count = v.show.patch.fixtures.len();
        self.label(
            x + pad,
            cy,
            w - pad * 2,
            20,
            &format!("シーン一覧  ({} / {})", stage_count, lamp_count),
            13,
            true,
            TXT_PRIMARY,
            false,
        );
        cy += 24;

        // Filter pills: All / Stage / Fixtures.
        let gap = 5;
        let pill_w = (w - pad * 2 - gap * 2) / 3;
        for (i, (label, flt)) in [
            (format!("すべて {}", stage_count + lamp_count), OutlinerFilter::All),
            (format!("舞台物 {stage_count}"), OutlinerFilter::Stage),
            (format!("灯体 {lamp_count}"), OutlinerFilter::Fixtures),
        ]
        .into_iter()
        .enumerate()
        {
            let bx = x + pad + i as i32 * (pill_w + gap);
            let tone = if self.filter == flt {
                Tone::Cyan
            } else {
                Tone::Normal
            };
            self.button([bx, cy, pill_w, 22], &label, tone, UiAction::SetFilter(flt));
        }
        cy += 28;

        // Scrollable list area.
        let list_rect = [x + pad, cy, w - pad * 2, (y + h - cy - 6).max(20)];
        self.outliner_rect = list_rect;
        fill_rect(&mut self.rgba, self.dims, list_rect, BG_CARD);
        stroke_rect(&mut self.rgba, self.dims, list_rect, BORDER);

        // Gather visible items.
        struct Row {
            pick: Pick,
            badge: &'static str,
            badge_col: [u8; 4],
            title: String,
            meta: String,
        }
        let mut rows = Vec::new();
        if matches!(self.filter, OutlinerFilter::All | OutlinerFilter::Stage) {
            for o in &v.show.patch.stage_objects {
                let (badge, badge_col) = match o.kind {
                    StageObjectKind::Stage => ("STAGE", [56, 130, 210, 255]),
                    StageObjectKind::Truss => ("TRUSS", [202, 138, 4, 255]),
                    StageObjectKind::Screen => ("LED", [14, 165, 233, 255]),
                    StageObjectKind::Mask => ("MASK", [139, 92, 246, 255]),
                    StageObjectKind::Riser => match v.show.style.riser_style(o.id, &o.label) {
                        RiserStyle::Console => ("M32R", [16, 185, 129, 255]),
                        RiserStyle::Speaker => ("PA", [234, 88, 12, 255]),
                        RiserStyle::Subwoofer => ("SUB", [234, 88, 12, 255]),
                        RiserStyle::Stairs => ("STEP", [100, 116, 139, 255]),
                        RiserStyle::Mist => ("MIST", [56, 189, 248, 255]),
                        _ => ("RISER", [34, 197, 94, 255]),
                    },
                };
                rows.push(Row {
                    pick: Pick::Object(o.id),
                    badge,
                    badge_col,
                    title: o.label.clone(),
                    meta: format!("{:.1}×{:.1}m", o.width, o.depth),
                });
            }
        }
        if matches!(self.filter, OutlinerFilter::All | OutlinerFilter::Fixtures) {
            for (i, (f, &id)) in v
                .show
                .patch
                .fixtures
                .iter()
                .zip(&v.show.source_ids)
                .enumerate()
            {
                let kind = Kind::for_lamp(&v.show, i);
                let (badge, badge_col) = match kind {
                    Kind::Mega64Ep | Kind::Mega64Plus => ("M64", [14, 165, 233, 255]),
                    Kind::Par | Kind::MegaParEp | Kind::MegaParPlus | Kind::Saber | Kind::PinSpot => {
                        ("PAR", [59, 130, 246, 255])
                    }
                    Kind::Laser | Kind::F3200 => ("LASER", [16, 185, 129, 255]),
                    Kind::Bar | Kind::MegaBar | Kind::TiltBar => ("BAR", [168, 85, 247, 255]),
                    Kind::Smoke => ("SMOKE", [100, 116, 139, 255]),
                    Kind::UltrasonicMist => ("MIST", [56, 189, 248, 255]),
                    Kind::Strongpoint | Kind::Xenon | Kind::Blinder | Kind::Blinder4 => {
                        ("FX", [245, 158, 11, 255])
                    }
                    _ => ("MOV", [236, 72, 153, 255]),
                };
                rows.push(Row {
                    pick: Pick::Lamp(id),
                    badge,
                    badge_col,
                    title: f.label.clone(),
                    meta: format!("U{}/{}", f.universe, f.address),
                });
            }
        }

        let row_h = 24;
        let inner_h = list_rect[3] - 4;
        let total_h = rows.len() as i32 * row_h;
        self.outliner_max_scroll = (total_h - inner_h).max(0);
        self.outliner_scroll = self.outliner_scroll.clamp(0, self.outliner_max_scroll);

        let rx = list_rect[0] + 2;
        let rw = list_rect[2] - if self.outliner_max_scroll > 0 { 10 } else { 4 };
        let top_clip = list_rect[1] + 2;
        let bot_clip = list_rect[1] + list_rect[3] - 2;

        for (idx, row) in rows.iter().enumerate() {
            let ry = top_clip + idx as i32 * row_h - self.outliner_scroll;
            if ry + row_h <= top_clip || ry >= bot_clip {
                continue;
            }
            let clipped_y = ry.max(top_clip);
            let clipped_h = (ry + row_h).min(bot_clip) - clipped_y;
            if clipped_h < 14 {
                continue;
            }
            let selected = v.editor.selected == Some(row.pick);
            let hit_id = self.hits.len();
            let hovered = self.hover == Some(hit_id);
            let bg = if selected {
                [38, 52, 74, 255]
            } else if hovered {
                [30, 41, 59, 255]
            } else if idx % 2 == 1 {
                BG_ROW_ALT
            } else {
                BG_CARD
            };
            fill_rect(&mut self.rgba, self.dims, [rx, clipped_y, rw, clipped_h], bg);
            if selected {
                fill_rect(
                    &mut self.rgba,
                    self.dims,
                    [rx, clipped_y, 3, clipped_h],
                    ACCENT_AMBER,
                );
            }
            // Kind badge pill.
            let bx = rx + 6;
            let by = clipped_y + (clipped_h - 16) / 2;
            fill_rounded(&mut self.rgba, self.dims, [bx, by, 44, 16], row.badge_col, 3);
            self.label(bx, by, 44, 16, row.badge, 10, true, TXT_DARK, true);

            // Title & right meta.
            let meta_w = 64;
            self.label(
                bx + 50,
                clipped_y,
                (rw - 56 - meta_w).max(20),
                clipped_h,
                &row.title,
                12,
                selected,
                if selected { TXT_PRIMARY } else { [218, 226, 236, 255] },
                false,
            );
            self.label(
                rx + rw - meta_w - 4,
                clipped_y,
                meta_w,
                clipped_h,
                &row.meta,
                11,
                false,
                TXT_MUTED,
                false,
            );
            self.hits.push(Hit {
                rect: [rx, clipped_y, rw, clipped_h],
                action: UiAction::Select(row.pick),
            });
        }

        // Scrollbar thumb if needed.
        if self.outliner_max_scroll > 0 {
            let track_x = list_rect[0] + list_rect[2] - 7;
            let track_y = top_clip;
            let track_h = inner_h;
            fill_rect(&mut self.rgba, self.dims, [track_x, track_y, 5, track_h], [24, 32, 46, 255]);
            let thumb_h = ((inner_h as f32 / total_h as f32) * track_h as f32)
                .clamp(22., track_h as f32) as i32;
            let frac = self.outliner_scroll as f32 / self.outliner_max_scroll as f32;
            let thumb_y = track_y + ((track_h - thumb_h) as f32 * frac) as i32;
            fill_rounded(&mut self.rgba, self.dims, [track_x, thumb_y, 5, thumb_h], BORDER_BRIGHT, 2);
        }
    }

    fn draw_inspector(&mut self, x: i32, y: i32, w: i32, h: i32, v: &Viewer) {
        let pad = 10;
        self.inspector_rect = [x, y, w, h];
        let content_x = x + pad;
        let content_w = w - pad * 2;
        let mut cy = y + 8 - self.inspector_scroll;
        let clip_top = y;
        let clip_bot = y + h;

        let demo = v.mode == Mode::Demo;
        match v.editor.selected {
            Some(Pick::Object(id)) => {
                if let Some(o) = v.show.patch.stage_objects.iter().find(|o| o.id == id) {
                    // Header card.
                    let card = [content_x, cy, content_w, 46];
                    if visible(card, clip_top, clip_bot) {
                        fill_rounded(&mut self.rgba, self.dims, card, BG_CARD, 5);
                        stroke_rect(&mut self.rgba, self.dims, card, BORDER);
                        self.label(
                            content_x + 10,
                            cy + 4,
                            content_w - 76,
                            20,
                            &o.label,
                            14,
                            true,
                            TXT_PRIMARY,
                            false,
                        );
                        let sub = format!("{:?}  ·  ID {}", o.kind, o.id);
                        self.label(
                            content_x + 10,
                            cy + 24,
                            content_w - 76,
                            16,
                            &sub,
                            11,
                            false,
                            ACCENT_CYAN,
                            false,
                        );
                        if !demo {
                            self.button(
                                [content_x + content_w - 58, cy + 10, 50, 26],
                                "削除",
                                Tone::Danger,
                                UiAction::Command("remove"),
                            );
                        }
                    }
                    cy += 54;

                    // Position & Rotation.
                    self.section_header(content_x, &mut cy, content_w, "位置・回転", clip_top, clip_bot);
                    self.stepper_5(
                        content_x,
                        &mut cy,
                        content_w,
                        "X",
                        &format!("{:.2} m", o.x),
                        [-0.5, -0.1, 0.1, 0.5],
                        |d| UiAction::Nudge {
                            delta: [d, 0., 0.],
                            yaw: 0.,
                            pitch: 0.,
                            size: [0.; 2],
                        },
                        demo,
                        clip_top,
                        clip_bot,
                    );
                    self.stepper_5(
                        content_x,
                        &mut cy,
                        content_w,
                        "Z",
                        &format!("{:.2} m", o.z),
                        [-0.5, -0.1, 0.1, 0.5],
                        |d| UiAction::Nudge {
                            delta: [0., 0., d],
                            yaw: 0.,
                            pitch: 0.,
                            size: [0.; 2],
                        },
                        demo,
                        clip_top,
                        clip_bot,
                    );
                    self.stepper_5(
                        content_x,
                        &mut cy,
                        content_w,
                        "回転",
                        &format!("{:.0}°", o.rotation_deg),
                        [-45., -5., 5., 45.],
                        |d| UiAction::Nudge {
                            delta: [0.; 3],
                            yaw: d,
                            pitch: 0.,
                            size: [0.; 2],
                        },
                        demo,
                        clip_top,
                        clip_bot,
                    );

                    cy += 4;
                    self.section_header(content_x, &mut cy, content_w, "サイズ・高さ", clip_top, clip_bot);
                    self.stepper_5(
                        content_x,
                        &mut cy,
                        content_w,
                        "幅 W",
                        &format!("{:.2} m", o.width),
                        [-0.5, -0.1, 0.1, 0.5],
                        |d| UiAction::Nudge {
                            delta: [0.; 3],
                            yaw: 0.,
                            pitch: 0.,
                            size: [d, 0.],
                        },
                        demo,
                        clip_top,
                        clip_bot,
                    );
                    self.stepper_5(
                        content_x,
                        &mut cy,
                        content_w,
                        "奥行 D",
                        &format!("{:.2} m", o.depth),
                        [-0.5, -0.1, 0.1, 0.5],
                        |d| UiAction::Nudge {
                            delta: [0.; 3],
                            yaw: 0.,
                            pitch: 0.,
                            size: [0., d],
                        },
                        demo,
                        clip_top,
                        clip_bot,
                    );
                    let cur_h = match o.kind {
                        StageObjectKind::Stage => v.show.style.stage_height(o.id),
                        StageObjectKind::Riser => v.show.style.height(o.id, 0.52),
                        StageObjectKind::Screen => {
                            v.show.style.height(o.id, (o.width * 9. / 16.).max(1.))
                        }
                        StageObjectKind::Mask => {
                            v.show.style.height(o.id, v.stage.rig.truss_height)
                        }
                        StageObjectKind::Truss => {
                            let sec = o.width.min(o.depth).clamp(0.18, 0.6);
                            v.show
                                .style
                                .height(o.id, v.stage.rig.truss_height + sec * 0.5)
                        }
                    };
                    self.stepper_5(
                        content_x,
                        &mut cy,
                        content_w,
                        "高さ H",
                        &format!("{:.2} m", cur_h),
                        [-0.5, -0.1, 0.1, 0.5],
                        UiAction::HeightStep,
                        demo,
                        clip_top,
                        clip_bot,
                    );

                    // Contextual style & model controls.
                    cy += 6;
                    match o.kind {
                        StageObjectKind::Stage => {
                            self.section_header(
                                content_x,
                                &mut cy,
                                content_w,
                                "ステージ高さ・モデル",
                                clip_top,
                                clip_bot,
                            );
                            let sh = v.show.style.stage_height(o.id);
                            let pw = (content_w - 10) / 3;
                            if visible([content_x, cy, content_w, 26], clip_top, clip_bot) {
                                for (i, (lbl, target_h, cmd)) in [
                                    ("50cm (低)", 0.50_f32, "stage-50"),
                                    ("80cm (高)", 0.80, "stage-80"),
                                    ("100cm", 1.00, "stage-100"),
                                ]
                                .into_iter()
                                .enumerate()
                                {
                                    let active = (sh - target_h).abs() < 0.02;
                                    self.button(
                                        [content_x + i as i32 * (pw + 5), cy, pw, 26],
                                        lbl,
                                        if demo {
                                            Tone::Disabled
                                        } else if active {
                                            Tone::Amber
                                        } else {
                                            Tone::Normal
                                        },
                                        UiAction::Command(cmd),
                                    );
                                }
                            }
                            cy += 32;
                            let ds = v.show.style.deck_style(o.id, &o.label);
                            let hw = (content_w - 6) / 2;
                            if visible([content_x, cy, content_w, 26], clip_top, clip_bot) {
                                self.button(
                                    [content_x, cy, hw, 26],
                                    "折りたたみ脚",
                                    if demo {
                                        Tone::Disabled
                                    } else if ds == DeckStyle::Accordion {
                                        Tone::Cyan
                                    } else {
                                        Tone::Normal
                                    },
                                    UiAction::SetDeckStyle(DeckStyle::Accordion),
                                );
                                self.button(
                                    [content_x + hw + 6, cy, hw, 26],
                                    "スカート付き",
                                    if demo {
                                        Tone::Disabled
                                    } else if ds == DeckStyle::Skirted {
                                        Tone::Cyan
                                    } else {
                                        Tone::Normal
                                    },
                                    UiAction::SetDeckStyle(DeckStyle::Skirted),
                                );
                            }
                            cy += 34;
                        }
                        StageObjectKind::Riser => {
                            self.section_header(
                                content_x,
                                &mut cy,
                                content_w,
                                "ひな壇・備品モデル",
                                clip_top,
                                clip_bot,
                            );
                            let rs = v.show.style.riser_style(o.id, &o.label);
                            let styles = [
                                ("折りたたみ", RiserStyle::Accordion),
                                ("スカート", RiserStyle::Skirted),
                                ("M32R 卓", RiserStyle::Console),
                                ("PAスピーカー", RiserStyle::Speaker),
                                ("サブウーファー", RiserStyle::Subwoofer),
                                ("ステージ階段", RiserStyle::Stairs),
                                ("超音波ミスト", RiserStyle::Mist),
                            ];
                            let pw = (content_w - 10) / 3;
                            for chunk in styles.chunks(3) {
                                if visible([content_x, cy, content_w, 24], clip_top, clip_bot) {
                                    for (col, &(lbl, st)) in chunk.iter().enumerate() {
                                        self.button(
                                            [content_x + col as i32 * (pw + 5), cy, pw, 24],
                                            lbl,
                                            if demo {
                                                Tone::Disabled
                                            } else if rs == st {
                                                Tone::Cyan
                                            } else {
                                                Tone::Normal
                                            },
                                            UiAction::SetRiserStyle(st),
                                        );
                                    }
                                }
                                cy += 29;
                            }
                        }
                        StageObjectKind::Truss => {
                            self.section_header(
                                content_x,
                                &mut cy,
                                content_w,
                                "トラス形状・支柱",
                                clip_top,
                                clip_bot,
                            );
                            let flat = v.show.style.flat.contains(&o.id);
                            let sup = v.show.style.support(o.id, &o.label);
                            let hw = (content_w - 6) / 2;
                            if visible([content_x, cy, content_w, 24], clip_top, clip_bot) {
                                self.button(
                                    [content_x, cy, hw, 24],
                                    "ボックストラス",
                                    if demo {
                                        Tone::Disabled
                                    } else if !flat {
                                        Tone::Cyan
                                    } else {
                                        Tone::Normal
                                    },
                                    UiAction::Command("flat"),
                                );
                                self.button(
                                    [content_x + hw + 6, cy, hw, 24],
                                    "平トラス",
                                    if demo {
                                        Tone::Disabled
                                    } else if flat {
                                        Tone::Cyan
                                    } else {
                                        Tone::Normal
                                    },
                                    UiAction::Command("flat"),
                                );
                            }
                            cy += 29;
                            if sup != Support::Tower {
                                let pw = (content_w - 10) / 3;
                                let modes = [
                                    ("両端柱", Support::Both, "both"),
                                    ("始点柱", Support::Start, "start-post"),
                                    ("終点柱", Support::End, "end-post"),
                                    ("吊り", Support::Suspended, "suspend"),
                                    ("レール", Support::Rail, "rail"),
                                ];
                                for chunk in modes.chunks(3) {
                                    if visible([content_x, cy, content_w, 24], clip_top, clip_bot) {
                                        for (i, &(lbl, m, cmd)) in chunk.iter().enumerate() {
                                            self.button(
                                                [content_x + i as i32 * (pw + 5), cy, pw, 24],
                                                lbl,
                                                if demo {
                                                    Tone::Disabled
                                                } else if sup == m {
                                                    Tone::Amber
                                                } else {
                                                    Tone::Normal
                                                },
                                                UiAction::Command(cmd),
                                            );
                                        }
                                    }
                                    cy += 29;
                                }
                            }
                        }
                        _ => {}
                    }

                    if !demo && visible([content_x, cy + 4, content_w, 26], clip_top, clip_bot) {
                        cy += 4;
                        self.button(
                            [content_x, cy, content_w, 26],
                            "選択オブジェクトを2D配置に合わせる",
                            Tone::Normal,
                            UiAction::Command("align-one"),
                        );
                        cy += 32;
                    }
                }
            }
            Some(Pick::Lamp(id)) => {
                if let Some(i) = v.show.source_ids.iter().position(|&s| s == id) {
                    let f = &v.show.patch.fixtures[i];
                    let kind = Kind::for_lamp(&v.show, i);
                    let manual = v.show.style.models.contains_key(&id);
                    let has_tripod = v.show.style.tripods.contains(&id);

                    // Header card.
                    let card = [content_x, cy, content_w, 50];
                    if visible(card, clip_top, clip_bot) {
                        fill_rounded(&mut self.rgba, self.dims, card, BG_CARD, 5);
                        stroke_rect(&mut self.rgba, self.dims, card, BORDER);
                        self.label(
                            content_x + 10,
                            cy + 5,
                            content_w - 86,
                            20,
                            &f.label,
                            14,
                            true,
                            TXT_PRIMARY,
                            false,
                        );
                        self.label(
                            content_x + 10,
                            cy + 27,
                            content_w - 20,
                            16,
                            &format!("{}  ·  U{} / Ch {}", f.profile_name, f.universe, f.address),
                            11,
                            false,
                            ACCENT_CYAN,
                            false,
                        );
                        self.button(
                            [content_x + content_w - 68, cy + 8, 60, 22],
                            "接写",
                            Tone::Cyan,
                            UiAction::InspectSelected,
                        );
                    }
                    cy += 58;

                    self.section_header(content_x, &mut cy, content_w, "位置・向き", clip_top, clip_bot);
                    self.stepper_5(
                        content_x,
                        &mut cy,
                        content_w,
                        "X",
                        &format!("{:.2} m", f.position.x),
                        [-0.5, -0.1, 0.1, 0.5],
                        |d| UiAction::Nudge {
                            delta: [d, 0., 0.],
                            yaw: 0.,
                            pitch: 0.,
                            size: [0.; 2],
                        },
                        demo,
                        clip_top,
                        clip_bot,
                    );
                    self.stepper_5(
                        content_x,
                        &mut cy,
                        content_w,
                        "Y (高さ)",
                        &format!("{:.2} m", f.position.y),
                        [-0.5, -0.1, 0.1, 0.5],
                        |d| UiAction::Nudge {
                            delta: [0., d, 0.],
                            yaw: 0.,
                            pitch: 0.,
                            size: [0.; 2],
                        },
                        demo,
                        clip_top,
                        clip_bot,
                    );
                    self.stepper_5(
                        content_x,
                        &mut cy,
                        content_w,
                        "Z",
                        &format!("{:.2} m", f.position.z),
                        [-0.5, -0.1, 0.1, 0.5],
                        |d| UiAction::Nudge {
                            delta: [0., 0., d],
                            yaw: 0.,
                            pitch: 0.,
                            size: [0.; 2],
                        },
                        demo,
                        clip_top,
                        clip_bot,
                    );
                    self.stepper_5(
                        content_x,
                        &mut cy,
                        content_w,
                        "Yaw",
                        &format!("{:.0}°", f.rotation.yaw),
                        [-15., -5., 5., 15.],
                        |d| UiAction::Nudge {
                            delta: [0.; 3],
                            yaw: d,
                            pitch: 0.,
                            size: [0.; 2],
                        },
                        demo,
                        clip_top,
                        clip_bot,
                    );
                    self.stepper_5(
                        content_x,
                        &mut cy,
                        content_w,
                        "Pitch",
                        &format!("{:.0}°", f.rotation.pitch),
                        [-15., -5., 5., 15.],
                        |d| UiAction::Nudge {
                            delta: [0.; 3],
                            yaw: 0.,
                            pitch: d,
                            size: [0.; 2],
                        },
                        demo,
                        clip_top,
                        clip_bot,
                    );

                    cy += 6;
                    self.section_header(
                        content_x,
                        &mut cy,
                        content_w,
                        "3D灯体モデル・スタンド",
                        clip_top,
                        clip_bot,
                    );
                    if visible([content_x, cy, content_w, 26], clip_top, clip_bot) {
                        let nav_w = 28;
                        let auto_w = 46;
                        let mid_w = content_w - nav_w * 2 - auto_w - 12;
                        self.button(
                            [content_x, cy, nav_w, 26],
                            "◀",
                            if demo { Tone::Disabled } else { Tone::Normal },
                            UiAction::CycleModel(-1),
                        );
                        fill_rounded(
                            &mut self.rgba,
                            self.dims,
                            [content_x + nav_w + 4, cy, mid_w, 26],
                            BG_CARD,
                            4,
                        );
                        stroke_rect(
                            &mut self.rgba,
                            self.dims,
                            [content_x + nav_w + 4, cy, mid_w, 26],
                            BORDER,
                        );
                        self.label(
                            content_x + nav_w + 8,
                            cy,
                            mid_w - 8,
                            26,
                            kind.spec().name,
                            11,
                            true,
                            TXT_PRIMARY,
                            true,
                        );
                        self.button(
                            [content_x + nav_w + 8 + mid_w, cy, nav_w, 26],
                            "▶",
                            if demo { Tone::Disabled } else { Tone::Normal },
                            UiAction::CycleModel(1),
                        );
                        self.button(
                            [content_x + content_w - auto_w, cy, auto_w, 26],
                            "自動",
                            if demo {
                                Tone::Disabled
                            } else if !manual {
                                Tone::Cyan
                            } else {
                                Tone::Normal
                            },
                            UiAction::ModelAuto,
                        );
                    }
                    cy += 32;

                    if visible([content_x, cy, content_w, 26], clip_top, clip_bot) {
                        self.button(
                            [content_x, cy, content_w, 26],
                            if has_tripod {
                                "三脚スタンド: ON（クリックで解除）"
                            } else {
                                "三脚スタンド: OFF（クリックで追加）"
                            },
                            if demo {
                                Tone::Disabled
                            } else if has_tripod {
                                Tone::Amber
                            } else {
                                Tone::Normal
                            },
                            UiAction::Command("tripod"),
                        );
                    }
                    cy += 32;

                    if !demo && visible([content_x, cy, content_w, 26], clip_top, clip_bot) {
                        self.button(
                            [content_x, cy, content_w, 26],
                            "選択灯体を2Dマッピングに合わせる",
                            Tone::Normal,
                            UiAction::Command("align-one"),
                        );
                        cy += 32;
                    }
                }
            }
            None => {
                // Scene Overview when nothing is selected.
                let card = [content_x, cy, content_w, 54];
                if visible(card, clip_top, clip_bot) {
                    fill_rounded(&mut self.rgba, self.dims, card, BG_CARD, 5);
                    stroke_rect(&mut self.rgba, self.dims, card, BORDER);
                    self.label(
                        content_x + 10,
                        cy + 6,
                        content_w - 20,
                        20,
                        &v.name,
                        14,
                        true,
                        TXT_PRIMARY,
                        false,
                    );
                    let mode_label = match v.mode {
                        Mode::Demo => "デモモード（O で .sdc を開く）",
                        Mode::Saved => "保存レベル表示",
                        Mode::Cue(i) => v.show.cue_label(i).unwrap_or("Cue プレビュー"),
                        Mode::Live => "Art-Net ライブ受信中",
                    };
                    self.label(
                        content_x + 10,
                        cy + 28,
                        content_w - 20,
                        18,
                        &format!("{}  ·  {} 光線", mode_label, v.lights.len()),
                        11,
                        false,
                        ACCENT_CYAN,
                        false,
                    );
                }
                cy += 62;

                self.section_header(content_x, &mut cy, content_w, "プレビュー環境", clip_top, clip_bot);
                if visible([content_x, cy, content_w, 26], clip_top, clip_bot) {
                    self.label(content_x, cy, 80, 26, "ヘイズ濃度", 12, false, TXT_SECONDARY, false);
                    let bw = 38;
                    let right = content_x + content_w;
                    self.button([right - bw, cy, bw, 24], "+", Tone::Normal, UiAction::Command("more"));
                    self.label(
                        right - bw - 66,
                        cy,
                        62,
                        24,
                        &format!("{:.0}%", v.haze * 100.),
                        12,
                        true,
                        TXT_PRIMARY,
                        true,
                    );
                    self.button(
                        [right - bw - 66 - bw - 4, cy, bw, 24],
                        "−",
                        Tone::Normal,
                        UiAction::Command("less"),
                    );
                }
                cy += 32;

                let hw = (content_w - 6) / 2;
                if visible([content_x, cy, content_w, 26], clip_top, clip_bot) {
                    self.button(
                        [content_x, cy, hw, 26],
                        if v.work { "作業灯: ON" } else { "作業灯: OFF" },
                        if v.work { Tone::Cyan } else { Tone::Normal },
                        UiAction::Command("work"),
                    );
                    self.button(
                        [content_x + hw + 6, cy, hw, 26],
                        if v.show_lasers { "レーザー: ON" } else { "レーザー: OFF" },
                        if v.show_lasers { Tone::Green } else { Tone::Normal },
                        UiAction::Command("lasers"),
                    );
                }
                cy += 34;

                self.section_header(content_x, &mut cy, content_w, "舞台物を追加", clip_top, clip_bot);
                let items = [
                    ("+ ステージ (50cm)", "deck"),
                    ("+ ひな壇", "riser"),
                    ("+ 横トラス", "truss"),
                    ("+ 垂直トラス柱", "tower"),
                    ("+ LEDスクリーン", "screen"),
                    ("+ 幕（ドレープ）", "mask"),
                    ("+ 音響卓 (M32R)", "prop-console"),
                    ("+ PAスピーカー", "prop-speaker"),
                    ("+ サブウーファー", "prop-sub"),
                    ("+ ステージ階段", "prop-stairs"),
                    ("+ 超音波ミスト", "prop-mist"),
                ];
                for chunk in items.chunks(2) {
                    if visible([content_x, cy, content_w, 24], clip_top, clip_bot) {
                        for (i, &(lbl, cmd)) in chunk.iter().enumerate() {
                            self.button(
                                [content_x + i as i32 * (hw + 6), cy, hw, 24],
                                lbl,
                                if demo { Tone::Disabled } else { Tone::Normal },
                                UiAction::Command(cmd),
                            );
                        }
                    }
                    cy += 29;
                }

                cy += 6;
                if visible([content_x, cy, content_w, 34], clip_top, clip_bot) {
                    self.label(
                        content_x,
                        cy,
                        content_w,
                        16,
                        "上のリストか3D画面をクリックして選択",
                        11,
                        false,
                        TXT_MUTED,
                        false,
                    );
                    self.label(
                        content_x,
                        cy + 16,
                        content_w,
                        16,
                        "V: プレビュー切替  /  F11: OS全画面",
                        11,
                        false,
                        TXT_MUTED,
                        false,
                    );
                }
                cy += 38;
            }
        }

        let content_h = (cy + self.inspector_scroll) - (y + 8);
        self.inspector_max_scroll = (content_h - (h - 12)).max(0);
        self.inspector_scroll = self.inspector_scroll.clamp(0, self.inspector_max_scroll);
    }

    fn section_header(
        &mut self,
        x: i32,
        cy: &mut i32,
        w: i32,
        title: &str,
        clip_top: i32,
        clip_bot: i32,
    ) {
        if visible([x, *cy, w, 18], clip_top, clip_bot) {
            self.label(x, *cy, w, 18, title, 11, true, TXT_SECONDARY, false);
        }
        *cy += 22;
    }

    #[allow(clippy::too_many_arguments)]
    fn stepper_5(
        &mut self,
        x: i32,
        cy: &mut i32,
        w: i32,
        label: &str,
        value: &str,
        steps: [f32; 4],
        make: impl Fn(f32) -> UiAction,
        disabled: bool,
        clip_top: i32,
        clip_bot: i32,
    ) {
        let row_h = 24;
        if visible([x, *cy, w, row_h], clip_top, clip_bot) {
            self.label(x, *cy, 58, row_h, label, 12, false, TXT_SECONDARY, false);
            let tone = if disabled { Tone::Disabled } else { Tone::Normal };
            let bw = 38;
            let gap = 3;
            let val_w = (w - 58 - bw * 4 - gap * 4).max(52);
            let mut bx = x + 58;
            let fmt = |s: f32| {
                if s.fract().abs() < 1e-4 {
                    format!("{:+.0}", s)
                } else {
                    format!("{:+.1}", s)
                }
            };
            self.button([bx, *cy, bw, row_h], &fmt(steps[0]), tone, make(steps[0]));
            bx += bw + gap;
            self.button([bx, *cy, bw, row_h], &fmt(steps[1]), tone, make(steps[1]));
            bx += bw + gap;
            fill_rounded(&mut self.rgba, self.dims, [bx, *cy, val_w, row_h], BG_CARD, 4);
            self.label(bx, *cy, val_w, row_h, value, 12, true, TXT_PRIMARY, true);
            bx += val_w + gap;
            self.button([bx, *cy, bw, row_h], &fmt(steps[2]), tone, make(steps[2]));
            bx += bw + gap;
            self.button([bx, *cy, bw, row_h], &fmt(steps[3]), tone, make(steps[3]));
        }
        *cy += row_h + 4;
    }

    fn button(&mut self, rect: [i32; 4], label: &str, tone: Tone, action: UiAction) {
        let id = self.hits.len();
        let hovered = self.hover == Some(id) && tone != Tone::Disabled;
        let (bg, fg, border) = match tone {
            Tone::Normal => (
                if hovered { BG_BTN_HOVER } else { BG_BTN },
                TXT_PRIMARY,
                if hovered { BORDER_BRIGHT } else { BORDER },
            ),
            Tone::Amber => (
                if hovered { BG_AMBER_HOVER } else { BG_AMBER },
                TXT_DARK,
                ACCENT_AMBER,
            ),
            Tone::Cyan => (
                if hovered { BG_CYAN_HOVER } else { BG_CYAN },
                TXT_PRIMARY,
                ACCENT_CYAN,
            ),
            Tone::Green => (BG_GREEN, TXT_PRIMARY, [34, 197, 94, 255]),
            Tone::Danger => (
                if hovered { BG_DANGER_HOVER } else { BG_DANGER },
                TXT_PRIMARY,
                [185, 28, 28, 255],
            ),
            Tone::Disabled => (BG_BTN_DISABLED, TXT_MUTED, [28, 36, 48, 255]),
            Tone::Floating => (
                if hovered { BG_FLOAT_HOVER } else { BG_FLOAT },
                TXT_PRIMARY,
                ACCENT_CYAN,
            ),
        };
        fill_rounded(&mut self.rgba, self.dims, rect, bg, 4);
        stroke_rect(&mut self.rgba, self.dims, rect, border);
        let size = if rect[3] <= 22 { 11 } else { 12 };
        let bold = matches!(tone, Tone::Amber | Tone::Cyan | Tone::Floating);
        self.label(
            rect[0] + 4,
            rect[1],
            (rect[2] - 8).max(4),
            rect[3],
            label,
            size,
            bold,
            fg,
            true,
        );
        if tone != Tone::Disabled {
            self.hits.push(Hit { rect, action });
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn label(
        &mut self,
        x: i32,
        y: i32,
        max_w: i32,
        h: i32,
        text: &str,
        size: i32,
        bold: bool,
        color: [u8; 4],
        center: bool,
    ) {
        self.text.draw(
            &mut self.rgba,
            self.dims[0],
            self.dims[1],
            x,
            y,
            max_w,
            h,
            text,
            size,
            bold,
            color,
            center,
        );
    }
}

fn visible(rect: [i32; 4], top: i32, bot: i32) -> bool {
    rect[1] >= top && rect[1] + rect[3] <= bot
}

fn in_rect(r: [i32; 4], x: i32, y: i32) -> bool {
    x >= r[0] && x < r[0] + r[2] && y >= r[1] && y < r[1] + r[3]
}

fn fill_rect(buf: &mut [u8], [cw, ch]: [u32; 2], [x, y, w, h]: [i32; 4], col: [u8; 4]) {
    let x0 = x.max(0).min(cw as i32) as usize;
    let y0 = y.max(0).min(ch as i32) as usize;
    let x1 = (x + w).max(0).min(cw as i32) as usize;
    let y1 = (y + h).max(0).min(ch as i32) as usize;
    if x0 >= x1 || y0 >= y1 {
        return;
    }
    for py in y0..y1 {
        let row = py * cw as usize * 4;
        for px in x0..x1 {
            let i = row + px * 4;
            buf[i..i + 4].copy_from_slice(&col);
        }
    }
}

fn fill_rounded(
    buf: &mut [u8],
    [cw, ch]: [u32; 2],
    [x, y, w, h]: [i32; 4],
    col: [u8; 4],
    r: i32,
) {
    if r <= 0 || w < r * 2 || h < r * 2 {
        fill_rect(buf, [cw, ch], [x, y, w, h], col);
        return;
    }
    fill_rect(buf, [cw, ch], [x + r, y, w - r * 2, h], col);
    fill_rect(buf, [cw, ch], [x, y + r, r, h - r * 2], col);
    fill_rect(buf, [cw, ch], [x + w - r, y + r, r, h - r * 2], col);
    let r2 = (r * r) as f32;
    for dy in 0..r {
        for dx in 0..r {
            let fx = (r - 1 - dx) as f32 + 0.5;
            let fy = (r - 1 - dy) as f32 + 0.5;
            if fx * fx + fy * fy <= r2 {
                for (px, py) in [
                    (x + dx, y + dy),
                    (x + w - 1 - dx, y + dy),
                    (x + dx, y + h - 1 - dy),
                    (x + w - 1 - dx, y + h - 1 - dy),
                ] {
                    if px >= 0 && px < cw as i32 && py >= 0 && py < ch as i32 {
                        let i = (py as usize * cw as usize + px as usize) * 4;
                        buf[i..i + 4].copy_from_slice(&col);
                    }
                }
            }
        }
    }
}

fn stroke_rect(buf: &mut [u8], dims: [u32; 2], [x, y, w, h]: [i32; 4], col: [u8; 4]) {
    if w <= 1 || h <= 1 {
        return;
    }
    fill_rect(buf, dims, [x, y, w, 1], col);
    fill_rect(buf, dims, [x, y + h - 1, w, 1], col);
    fill_rect(buf, dims, [x, y, 1, h], col);
    fill_rect(buf, dims, [x + w - 1, y, 1, h], col);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inspector_toggles_between_docked_editor_and_fullscreen_preview() {
        let mut ui = InspectorUi::new(true);
        assert_eq!(ui.viewport([1280, 760]), [0, 40, 956, 720]);
        assert!(ui.contains([1280, 760], [100., 15.]));
        assert!(ui.contains([1280, 760], [1100., 300.]));
        assert!(!ui.contains([1280, 760], [400., 300.]));
        ui.open = false;
        assert_eq!(ui.viewport([1280, 760]), [0, 0, 1280, 760]);
    }
}
