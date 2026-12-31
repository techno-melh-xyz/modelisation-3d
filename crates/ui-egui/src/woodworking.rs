//! Furniture tools author ordinary, editable features in the current document.
//! The ribbon owns no model and takes the selection from the session at use time.
use crate::{SolveApp, i18n::tr, theme::Tokens, ui_kit};
use egui::{Rect, pos2, vec2};
use serde_json::{Value, json};
use solidcraft_engine::{Sel, geom::{Aabb3, Vec3}};

pub const TABS: &[&str] = &["wood.panels", "wood.furniture", "wood.joints", "wood.hardware", "wood.build"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Tool {
    Panel,
    Cabinet,
    Bookcase,
    Dowel,
    Tenon,
    Knob,
    Handle,
    Parts,
    CutList,
    Cnc,
    Native(&'static str),
}
use Tool::*;

fn tools(tab: &str) -> &'static [(Tool, &'static str, &'static str)] {
    match tab {
        "wood.panels" => &[
            (Panel, "wood.panel", "box"),
            (Native("solid.move"), "wood.move", "move"),
            (Native("solid.align"), "wood.align", "align"),
            (Native("solid.chamfer"), "wood.chamfer", "chamfer"),
            (Native("material.assign"), "wood.material", "material"),
        ],
        "wood.furniture" => &[
            (Cabinet, "wood.cabinet", "shell"),
            (Bookcase, "wood.bookcase", "pattern_rect"),
            (Native("parameters.change"), "wood.params", "parameters"),
        ],
        "wood.joints" => {
            &[(Dowel, "wood.dowel", "cylinder"), (Tenon, "wood.tenon", "combine"), (Native("inspect.interference"), "wood.check", "interference")]
        }
        "wood.hardware" => &[
            (Knob, "wood.knob", "revolve"),
            (Handle, "wood.handle", "sweep"),
            (Native("parts.fastener"), "wood.screws", "fastener"),
            (Native("parts.library"), "wood.library", "library"),
        ],
        "wood.build" => &[
            (CutList, "wood.cutlist", "bom"),
            (Native("inspect.measure"), "wood.measure", "measure"),
            (Native("inspect.section"), "wood.section", "section"),
            (Cnc, "wood.cnc", "settings"),
        ],
        _ => &[],
    }
}

pub(crate) fn lists(tab: &str, command: &str) -> bool {
    tools(tab).iter().any(|entry| matches!(entry.0, Native(id) if id == command))
}

fn selected(app: &SolveApp) -> Vec<String> {
    let mut names = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    for pick in &app.session.selection {
        let n = match pick {
            Sel::Body { name } => name,
            Sel::Face { body, .. } | Sel::Edge { body, .. } | Sel::Vertex { body, .. } => body,
            _ => continue,
        };
        if !n.is_empty() && seen.insert(n) {
            names.push(n.clone());
        }
    }
    names
}

fn ready(app: &SolveApp) -> bool {
    app.session.active_sketch.is_none()
        && app.dialog.is_none()
        && app.tool.is_none()
        && !app.file_load.busy()
        && !app.file_picker_busy()
        && app.applying.is_none()
}

pub(crate) fn ribbon(app: &mut SolveApp, ui: &mut egui::Ui, rect: Rect, labels: bool) {
    let t = Tokens::get();
    let tab = app.ui.tab.clone();
    let count = selected(app).len();
    let mut clicked = None;
    ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
        ui.set_clip_rect(ui.clip_rect().intersect(rect));
        egui::ScrollArea::horizontal().id_salt(("wood", &tab)).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = t.space_4;
                ui.add_space(t.space_4);
                for &(tool, key, icon) in tools(&tab).iter().chain(&[(Parts, "wood.parts", "select")]) {
                    if tool == Parts {
                        ui.separator();
                    }
                    let text = app.tr(key);
                    let label = if tool == Parts { format!("{text} ({count})") } else { text.to_string() };
                    let enabled = tool != Cnc && ready(app);
                    let width = if labels {
                        ui.painter().layout_no_wrap(label.clone(), egui::FontId::proportional(t.font_body), t.text).size().x.clamp(60., 136.) + 16.
                    } else {
                        46.
                    };
                    let (r, resp) = ui.allocate_exact_size(
                        vec2(width, rect.height() - t.space_8),
                        if enabled { egui::Sense::click() } else { egui::Sense::hover() },
                    );
                    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, enabled, &label));
                    if enabled && (resp.hovered() || app.ui.wood_form.as_ref().is_some_and(|f| f.tool == tool)) {
                        ui.painter().rect_filled(r, t.radius_sm, t.hover);
                    }
                    let at = pos2(r.center().x, if labels { r.top() + 20. } else { r.center().y });
                    let icon = if let Native(id) = tool { solidcraft_engine::find_command(id).map_or(icon, |c| c.icon) } else { icon };
                    crate::icons::paint_icon(ui.painter(), Rect::from_center_size(at, vec2(28., 28.)), icon, if enabled { 1. } else { 0.4 });
                    if labels {
                        let color = if enabled { t.text } else { t.text_dim };
                        let g = crate::toolbar::ribbon_button_galley(ui.painter(), &label, width - 4., color);
                        ui.painter().galley(pos2(at.x, r.top() + 38.), g, color);
                    }
                    crate::scenario::publish_target(key, r);
                    if enabled && resp.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    if enabled && resp.clicked() {
                        clicked = Some((tool, key, icon));
                    }
                    resp.on_hover_text(if tool == Cnc { app.tr("wood.later") } else { &label });
                }
            });
        });
    });
    if let Some((tool, key, icon)) = clicked {
        if tool == Cabinet || app.ui.wood_form.as_ref().is_some_and(|form| form.tool == Cabinet) {
            app.preview.reset();
        }
        app.ui.wood_form = None;
        match tool {
            Native(id) => {
                app.start(id);
            }
            Cnc => {}
            _ => {
                app.ui.wood_form = Some(Form::new(app, tool, key, icon));
            }
        }
    }
}

#[derive(Clone, Debug)]
struct GridOptions {
    pitch_mode: usize,
    custom_pitch: String,
    front: String,
    rear: String,
    align_rear: bool,
    start: String,
    start_reference: usize,
    top_clearance: String,
    double_front: bool,
    double_rear: bool,
}
impl Default for GridOptions {
    fn default() -> Self {
        Self {
            pitch_mode: 0,
            custom_pitch: "32".into(),
            front: "37".into(),
            rear: "37".into(),
            align_rear: false,
            start: "64".into(),
            start_reference: 1,
            top_clearance: "16".into(),
            double_front: false,
            double_rear: false,
        }
    }
}

#[derive(Clone, Debug)]
struct DoorOptions {
    pair: bool,
    left: String,
    right: String,
    top: String,
    bottom: String,
    gap: String,
}

impl Default for DoorOptions {
    fn default() -> Self {
        Self { pair: false, left: "0".into(), right: "0".into(), top: "0".into(), bottom: "0".into(), gap: "2".into() }
    }
}

struct DoorLayout {
    x: Dim,
    z: Dim,
    width: Dim,
    height: Dim,
    gap: Dim,
    lower_trim: Dim,
}

impl DoorOptions {
    fn fields(&mut self, ui: &mut egui::Ui) {
        ui_kit::section(ui, "wood_door_gaps", tr("wood.door_gaps"), true, |ui| {
            ui_kit::text_row(ui, tr("wood.door_top_gap"), &mut self.top, "mm");
            ui_kit::text_row(ui, tr("wood.door_bottom_gap"), &mut self.bottom, "mm");
            ui_kit::text_row(ui, tr("wood.door_left_gap"), &mut self.left, "mm");
            ui_kit::text_row(ui, tr("wood.door_right_gap"), &mut self.right, "mm");
            if self.pair {
                ui_kit::text_row(ui, tr("wood.door_centre_gap"), &mut self.gap, "mm");
            }
        });
    }

    fn layout(&self, x: &Dim, z: &Dim, span: &Dim, available: &Dim) -> Result<DoorLayout, String> {
        let left = number(&self.left, 0.0, span.v)?;
        let right = number(&self.right, 0.0, span.v)?;
        let bottom = number(&self.bottom, 0.0, available.v)?;
        let top = number(&self.top, 0.0, available.v)?;
        let gap = if self.pair { number(&self.gap, 0.0, span.v)? } else { 0.0 };
        let width = span.minus(&Dim::constant(left + right + gap)).div(if self.pair { 2 } else { 1 });
        let height = available.minus(&Dim::constant(bottom + top));
        if width.v < 0.1 || height.v < 0.1 {
            return Err(tr("wood.door_gap_error").into());
        }
        let lower_trim = Dim::constant(bottom);
        Ok(DoorLayout { x: x.plus(&Dim::constant(left)), z: z.plus(&lower_trim), width, height, gap: Dim::constant(gap), lower_trim })
    }
}

#[derive(Clone, Debug)]
struct HingeOptions {
    enabled: bool,
    pattern: usize,
    side: usize,
    count: String,
    bottom: String,
    top: String,
    cup_diameter: String,
    cup_depth: String,
    cup_edge: String,
    screw_diameter: String,
    screw_depth: String,
    screw_spacing: String,
    screw_offset: String,
}
impl Default for HingeOptions {
    fn default() -> Self {
        Self {
            enabled: false,
            pattern: 0,
            side: 0,
            count: "2".into(),
            bottom: "112".into(),
            top: "112".into(),
            cup_diameter: "35".into(),
            cup_depth: "13".into(),
            cup_edge: "22.5".into(),
            screw_diameter: "3.2".into(),
            screw_depth: "13".into(),
            screw_spacing: "48".into(),
            screw_offset: "6".into(),
        }
    }
}
impl HingeOptions {
    fn choose_pattern(&mut self, new: usize) {
        if new == self.pattern {
            return;
        }
        self.pattern = new;
        if new != 4 {
            let (diameter, edge) = if new == 3 { ("26", "20") } else { ("35", "22.5") };
            self.cup_diameter = diameter.into();
            self.cup_edge = edge.into();
            if let Ok((spacing, offset)) = self.screw_pattern() {
                self.screw_spacing = spacing.to_string();
                self.screw_offset = offset.to_string();
            }
        }
    }

    fn fields(&mut self, ui: &mut egui::Ui, pair: bool) {
        ui_kit::section(ui, "wood_hinges", tr("wood.hinges"), false, |ui| {
            ui_kit::checkbox(ui, tr("wood.hinges_enable"), &mut self.enabled);
            if !self.enabled {
                return;
            }
            let mut selected = self.pattern;
            ui_kit::choice_row(
                ui, tr("wood.hinge_pattern"), "wood_hinge_pattern", &mut selected,
                &[tr("wood.hinge_standard"), tr("wood.hinge_blum"), tr("wood.hinge_hettich"), tr("wood.hinge_mini"), tr("wood.custom")],
            );
            self.choose_pattern(selected);
            if !pair {
                ui_kit::choice_row(ui, tr("wood.hinge_side"), "wood_hinge_side", &mut self.side, &[tr("wood.left"), tr("wood.right")]);
            }
            ui_kit::text_row(ui, tr("wood.hinge_count"), &mut self.count, "2 – 8");
            ui_kit::text_row(ui, tr("wood.hinge_bottom"), &mut self.bottom, "mm");
            ui_kit::text_row(ui, tr("wood.hinge_top"), &mut self.top, "mm");
            ui_kit::text_row(ui, tr("wood.hinge_cup_diameter"), &mut self.cup_diameter, "mm");
            ui_kit::text_row(ui, tr("wood.hinge_cup_depth"), &mut self.cup_depth, "mm");
            ui_kit::text_row(ui, tr("wood.hinge_cup_edge"), &mut self.cup_edge, "mm");
            ui_kit::text_row(ui, tr("wood.hinge_screw_diameter"), &mut self.screw_diameter, "mm");
            ui_kit::text_row(ui, tr("wood.hinge_screw_depth"), &mut self.screw_depth, "mm");
            if self.pattern == 4 {
                ui_kit::text_row(ui, tr("wood.hinge_screw_spacing"), &mut self.screw_spacing, "mm");
                ui_kit::text_row(ui, tr("wood.hinge_screw_offset"), &mut self.screw_offset, "mm");
            } else if let Ok((spacing, offset)) = self.screw_pattern() {
                ui_kit::text(
                    ui, &format!("{}: {spacing} mm · {}: {offset} mm", tr("wood.hinge_screw_spacing"), tr("wood.hinge_screw_offset")),
                    ui_kit::Text::Note("wood_hinge_preset_dimensions"),
                );
            }
            ui_kit::text(ui, tr("wood.hinge_hint"), ui_kit::Text::Note("wood_hinge_hint"));
        });
    }

    fn screw_pattern(&self) -> Result<(f64, f64), String> {
        match self.pattern {
            0 => Ok((48.0, 6.0)),
            1 => Ok((45.0, 9.5)),
            2 => Ok((52.0, 5.5)),
            3 => Ok((38.0, 7.5)),
            4 => Ok((number(&self.screw_spacing, 2.0, 200.0)?, number(&self.screw_offset, -100.0, 100.0)?)),
            _ => Err(tr("wood.invalid").into()),
        }
    }
}

#[derive(Clone, Debug)]
struct CabinetOptions {
    top: usize,
    bottom: usize,
    back: usize,
    individual: bool,
    last_common: String,
    thickness: [String; 7],
    shelf_thickness: Vec<String>,
    divider_thickness: Vec<String>,
    dividers: String,
    shelf_manual: bool,
    divider_manual: bool,
    shelf_positions: Vec<String>,
    divider_positions: Vec<String>,
    plinth: usize,
    plinth_height: String,
    plinth_recess: String,
    system32: bool,
    hole_depth: String,
    grid: GridOptions,
    doors: DoorOptions,
    hinges: HingeOptions,
    framed: Option<(u64, Rect)>,
}
impl Default for CabinetOptions {
    fn default() -> Self {
        Self {
            top: 0,
            bottom: 1,
            back: 1,
            individual: false,
            last_common: "18".into(),
            thickness: std::array::from_fn(|_| "18".into()),
            shelf_thickness: vec!["18".into(); 12 * 13],
            divider_thickness: vec!["18".into(); 12],
            dividers: "0".into(),
            shelf_manual: false,
            divider_manual: false,
            shelf_positions: vec![String::new(); 12 * 13],
            divider_positions: vec![String::new(); 12],
            plinth: 0,
            plinth_height: "80".into(),
            plinth_recess: "50".into(),
            system32: false,
            hole_depth: "12".into(),
            grid: GridOptions::default(),
            doors: DoorOptions::default(),
            hinges: HingeOptions::default(),
            framed: None,
        }
    }
}
fn quantity(raw: &str) -> Result<usize, String> {
    raw.trim().parse::<usize>().ok().filter(|n| *n <= 12).ok_or_else(|| tr("wood.invalid").into())
}
impl CabinetOptions {
    /// Update inherited values when the common thickness changes, while leaving exceptions intact.
    fn sync_thickness(&mut self, common: &str, fill_blanks: bool) {
        if number(common, 1.0, 200.0).is_err() {
            return;
        }
        let changed = self.last_common != common;
        if !changed && !fill_blanks {
            return;
        }
        for value in self.thickness.iter_mut().chain(self.shelf_thickness.iter_mut()).chain(self.divider_thickness.iter_mut()) {
            if value.trim().is_empty() || (changed && *value == self.last_common) {
                *value = common.to_owned();
            }
        }
        self.last_common = common.to_owned();
    }

    fn fields(&mut self, ui: &mut egui::Ui, shelves: &str, common_thickness: &mut String, cabinet_depth: &str) {
        let ns = quantity(shelves).unwrap_or(0);
        ui_kit::text_row(ui, tr("wood.dividers"), &mut self.dividers, "0 – 12");
        let nd = quantity(&self.dividers).unwrap_or(0);
        ui_kit::section(ui, "wood_mount", tr("wood.mount"), true, |ui| {
            let modes = [tr("wood.overlay"), tr("wood.inset")];
            ui_kit::choice_row(ui, tr("wood.top"), "wood_top_mount", &mut self.top, &modes);
            ui_kit::choice_row(ui, tr("wood.bottom"), "wood_bottom_mount", &mut self.bottom, &modes);
            ui_kit::choice_row(ui, tr("wood.back"), "wood_back_mount", &mut self.back, &modes);
        });
        ui_kit::section(ui, "wood_thicknesses", tr("wood.thicknesses"), true, |ui| {
            ui_kit::text_row(ui, tr("wood.common_thickness"), common_thickness, "mm");
            let was_individual = self.individual;
            ui_kit::checkbox(ui, tr("wood.individual"), &mut self.individual);
            self.sync_thickness(common_thickness, self.individual && !was_individual);
            if self.individual {
                ui_kit::text(ui, tr("wood.thickness_prefill_hint"), ui_kit::Text::Note("wood_thickness_hint"));
                for (value, key) in
                    self.thickness.iter_mut().zip(["wood.left", "wood.right", "wood.top", "wood.bottom", "wood.back", "wood.plinth", "wood.facade"])
                {
                    ui_kit::text_row(ui, tr(key), value, "mm");
                }
                for bay in 0..=nd {
                    if nd > 0 {
                        ui.label(format!("{} {}", tr("wood.bay"), bay + 1));
                    }
                    for i in 0..ns {
                        ui.push_id(("shelf_thickness", bay, i), |ui| {
                            ui_kit::text_row(ui, &format!("{} {}", tr("wood.shelf"), i + 1), &mut self.shelf_thickness[bay * 12 + i], "mm");
                        });
                    }
                }
                for i in 0..nd {
                    ui.push_id(("divider_thickness", i), |ui| {
                        ui_kit::text_row(ui, &format!("{} {}", tr("wood.divider"), i + 1), &mut self.divider_thickness[i], "mm");
                    });
                }
            }
        });
        ui_kit::section(ui, "wood_distribution", tr("wood.distribution"), false, |ui| {
            ui_kit::checkbox(ui, tr("wood.shelf_manual"), &mut self.shelf_manual);
            if self.shelf_manual {
                ui_kit::text(ui, tr("wood.shelf_position_hint"), ui_kit::Text::Note("wood_shelf_position_hint"));
                for bay in 0..=nd {
                    if nd > 0 {
                        ui.label(format!("{} {}", tr("wood.bay"), bay + 1));
                    }
                    for i in 0..ns {
                        ui.push_id(("shelf_position", bay, i), |ui| {
                            ui_kit::text_row(ui, &format!("{} {}", tr("wood.shelf"), i + 1), &mut self.shelf_positions[bay * 12 + i], "mm");
                        });
                    }
                }
            }
            ui_kit::checkbox(ui, tr("wood.divider_manual"), &mut self.divider_manual);
            if self.divider_manual {
                ui_kit::text(ui, tr("wood.divider_position_hint"), ui_kit::Text::Note("wood_divider_position_hint"));
                for i in 0..nd {
                    ui.push_id(("divider_position", i), |ui| {
                        ui_kit::text_row(ui, &format!("{} {}", tr("wood.divider"), i + 1), &mut self.divider_positions[i], "mm");
                    });
                }
            }
        });
        ui_kit::section(ui, "wood_plinth", tr("wood.plinth"), false, |ui| {
            ui_kit::choice_row(ui, tr("wood.plinth"), "wood_plinth_mode", &mut self.plinth, &[tr("wood.none"), tr("wood.auto"), tr("wood.custom")]);
            if self.plinth == 1 {
                ui_kit::text(ui, tr("wood.plinth_auto_hint"), ui_kit::Text::Note("wood_plinth_auto_hint"));
            }
            if self.plinth == 2 {
                ui_kit::text_row(ui, tr("wood.plinth_height"), &mut self.plinth_height, "mm");
                ui_kit::text_row(ui, tr("wood.plinth_recess"), &mut self.plinth_recess, "mm");
            }
        });
        ui_kit::section(ui, "wood_system32", tr("wood.drill_grid"), false, |ui| {
            ui_kit::checkbox(ui, tr("wood.drill_grid_enable"), &mut self.system32);
            if self.system32 {
                let g = &mut self.grid;
                ui_kit::choice_row(
                    ui, tr("wood.grid_pitch"), "wood_grid_pitch", &mut g.pitch_mode,
                    &[tr("wood.system32"), tr("wood.system25"), tr("wood.custom")],
                );
                if g.pitch_mode == 2 {
                    ui_kit::text_row(ui, tr("wood.grid_pitch"), &mut g.custom_pitch, "mm");
                }
                ui_kit::text_row(ui, tr("wood.hole_depth"), &mut self.hole_depth, "mm");
                ui_kit::text_row(ui, tr("wood.grid_front"), &mut g.front, "mm");
                ui_kit::text_row(ui, tr("wood.grid_rear"), &mut g.rear, "mm");
                ui_kit::checkbox(ui, tr("wood.grid_align_rear"), &mut g.align_rear);
                ui_kit::checkbox(ui, tr("wood.grid_double_front"), &mut g.double_front);
                ui_kit::checkbox(ui, tr("wood.grid_double_rear"), &mut g.double_rear);
                ui_kit::choice_row(
                    ui, tr("wood.grid_start_reference"), "wood_grid_start_ref", &mut g.start_reference,
                    &[tr("wood.grid_outer_bottom"), tr("wood.grid_inner_bottom")],
                );
                ui_kit::text_row(ui, tr("wood.grid_start"), &mut g.start, "mm");
                ui_kit::text_row(ui, tr("wood.grid_top_clearance"), &mut g.top_clearance, "mm");
                let back_thickness = if self.individual && !self.thickness[4].trim().is_empty() {
                    self.thickness[4].as_str()
                } else {
                    common_thickness.as_str()
                };
                if let (Ok(d), Ok(b)) = (number(cabinet_depth, 0.1, 20000.0), number(back_thickness, 1.0, 200.0))
                    && let Ok(rows) = g.rows(&Dim::constant(d - b))
                    && let Some(rear) = rows.last()
                {
                    ui_kit::text(
                        ui, &format!("{}: {:.1} mm", tr("wood.grid_actual_rear"), d - b - rear.v),
                        ui_kit::Text::Note("wood_grid_actual_rear"),
                    );
                }
                ui_kit::text(ui, tr("wood.grid_hint"), ui_kit::Text::Note("wood_grid_hint"));
            }
        });
    }
}

struct CabinetJob {
    commands: Batch,
    next: usize,
    transaction: solidcraft_engine::ComputedCommands,
}

impl CabinetJob {
    fn new(app: &SolveApp, form: &Form) -> Result<Self, String> {
        let commands = cabinet_commands(app, form)?;
        if !solidcraft_engine::ComputedCommands::fits_undo_group(commands.len()) {
            return Err(tr("wood.cabinet_complex").into());
        }
        let transaction = app.session.scratch().compute_commands(&[], None).map_err(|e| e.to_string())?;
        Ok(Self { commands, next: 0, transaction })
    }

    fn advance(mut self, app: &mut SolveApp) -> Result<Option<Self>, String> {
        if !self.transaction.is_current(&app.session) {
            return Err(tr("wood.cabinet_changed").into());
        }
        let step = self.commands.get(self.next).ok_or_else(|| tr("wood.invalid").to_owned())?;
        self.transaction = self.transaction.extend_commands(std::slice::from_ref(step)).map_err(|e| e.to_string())?;
        self.next += 1;
        if self.next < self.commands.len() {
            return Ok(Some(self));
        }
        self.transaction.group_undo().map_err(|e| e.to_string())?;
        crate::dialogs::adopt_dialog(app, self.transaction)?;
        app.fit_view();
        Ok(None)
    }
}

/// A UI snapshot copies the settings, never the active scratch transaction.
#[derive(Default)]
struct Pending(Option<Box<CabinetJob>>);

impl Clone for Pending {
    fn clone(&self) -> Self {
        Self::default()
    }
}

impl std::fmt::Debug for Pending {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("Pending").field(&self.0.is_some()).finish()
    }
}

#[derive(Clone, Debug)]
pub(crate) struct Form {
    pending: Pending,
    pub(crate) tool: Tool,
    title: &'static str,
    icon: &'static str,
    pub(crate) name: String,
    size: [String; 3],
    pub(crate) xyz: [String; 3],
    thick: String,
    shelves: String,
    door: bool,
    orientation: usize,
    error: String,
    cabinet: CabinetOptions,
}

impl Form {
    pub(crate) fn new(app: &SolveApp, tool: Tool, title: &'static str, icon: &'static str) -> Self {
        let (size, n) = match tool {
            Bookcase => (["800", "320", "1800"], "4"),
            Cabinet => (["600", "400", "720"], "1"),
            Dowel => (["8", "12", "0"], "2"),
            Tenon => (["6", "12", "28"], "2"),
            Knob | Handle => (["128", "0", "0"], "0"),
            _ => (["600", "400", "18"], "0"),
        };
        let idx = app.session.doc.next_id;
        Self {
            tool,
            title,
            icon,
            name: format!("{} {idx}", app.tr(title)),
            size: size.map(String::from),
            xyz: ["0", "0", "0"].map(String::from),
            thick: "18".into(),
            shelves: n.into(),
            door: false,
            orientation: 0,
            error: String::new(),
            cabinet: CabinetOptions::default(),
            pending: Pending::default(),
        }
    }
    fn fields(&mut self, ui: &mut egui::Ui) {
        let input = |ui: &mut egui::Ui, label: &str, v: &mut String| {
            ui_kit::text_row(ui, tr(label), v, "mm");
        };
        match self.tool {
            Panel | Cabinet | Bookcase => {
                ui_kit::text_row(ui, tr("wood.name"), &mut self.name, "");
                for (v, key) in self.size.iter_mut().zip(["wood.width", "wood.depth", if self.tool == Panel { "wood.thick" } else { "wood.height" }])
                {
                    input(ui, key, v);
                }
                if self.tool == Panel {
                    ui_kit::choice_row(ui, tr("wood.plane"), "wood_plane", &mut self.orientation, &["XY", "XZ", "YZ"]);
                } else {
                    if self.tool != Cabinet {
                        input(ui, "wood.thick", &mut self.thick);
                    }
                    ui_kit::text_row(ui, tr("wood.shelves"), &mut self.shelves, "0 – 12");
                    if self.tool == Cabinet {
                        self.cabinet.fields(ui, &self.shelves, &mut self.thick, &self.size[1]);
                        let mut doors = if !self.door { 0 } else if self.cabinet.doors.pair { 2 } else { 1 };
                        ui_kit::choice_row(ui, tr("wood.door_count"), "wood_door_count", &mut doors,
                            &[tr("wood.none"), tr("wood.door_single"), tr("wood.door_pair")]);
                        self.door = doors != 0;
                        self.cabinet.doors.pair = doors == 2;
                        if self.door {
                            self.cabinet.doors.fields(ui);
                            self.cabinet.hinges.fields(ui, self.cabinet.doors.pair);
                        }
                    } else {
                        ui_kit::checkbox(ui, tr("wood.door"), &mut self.door);
                    }
                }
                for (v, key) in self.xyz.iter_mut().zip(["wood.x", "wood.y", "wood.z"]) {
                    input(ui, key, v);
                }
            }
            Dowel | Tenon => {
                ui.label(tr("wood.contact"));
                input(ui, if self.tool == Dowel { "wood.diameter" } else { "wood.thick" }, &mut self.size[0]);
                input(ui, "wood.penetration", &mut self.size[1]);
                if self.tool == Tenon {
                    input(ui, "wood.width", &mut self.size[2]);
                }
                ui_kit::text_row(ui, tr("wood.count"), &mut self.shelves, "1 – 4");
            }
            Knob | Handle => {
                ui.label(tr("wood.front"));
                if self.tool == Handle {
                    input(ui, "wood.pitch", &mut self.size[0]);
                }
                input(ui, "wood.dx", &mut self.xyz[0]);
                input(ui, "wood.dz", &mut self.xyz[2]);
            }
            _ => {}
        }
    }
}

/// The cabinet's specialised two-column workspace is active only while its form is open.
pub(crate) fn cabinet_active(app: &SolveApp) -> bool {
    app.ui.wood_form.as_ref().is_some_and(|f| f.tool == Cabinet)
        && ready(app)
        && app.ui.woodworking
        && app.ui.tab == "wood.furniture"
}

/// Shared placement for the parameter window and the right-hand space reserved by the camera.
fn cabinet_window_rect(app: &SolveApp, ctx: &egui::Context) -> Rect {
    let t = Tokens::get();
    let screen = ctx.content_rect();
    let viewport = app.viewport.rect.unwrap_or(screen);
    let top = app
        .shell
        .cards
        .iter()
        .filter(|r| r.is_finite() && r.is_positive())
        .fold(viewport.top(), |top, r| top.max(r.bottom()))
        .max(screen.top());
    let gap = t.space_8;
    let width = (t.form_card_width * 1.5).min((screen.width() * 0.45 - gap).max(0.0));
    Rect::from_min_max(pos2(screen.right() - gap - width, top + gap), pos2(screen.right() - gap, screen.bottom() - gap))
}

pub(crate) fn cabinet_panel_rect(app: &SolveApp, ctx: &egui::Context) -> Option<Rect> {
    if !cabinet_active(app) {
        return None;
    }
    let rect = cabinet_window_rect(app, ctx);
    (rect.is_finite() && rect.is_positive()).then_some(rect)
}

/// Fit once for each completed preview or changed drawable area, not on every frame.
/// This keeps manual orbit and zoom usable until another dimension is changed.
fn refit_cabinet_preview(app: &mut SolveApp, ctx: &egui::Context, form: &mut Form) {
    if !app.preview.active || app.preview.busy || app.preview.rolled_back || app.preview.error.is_some() || app.preview.bounds.is_empty() {
        return;
    }
    let Some(drawable) = app.viewport.layout.as_ref().map(|layout| layout.drawable).filter(|r| r.is_finite() && r.is_positive()) else {
        return;
    };
    let signature = (app.preview.key, drawable);
    if form.cabinet.framed != Some(signature) {
        // Unlike the document's ordinary Fit, the preview already includes every generated panel.
        app.fit_bounds(app.preview.bounds);
        form.cabinet.framed = Some(signature);
        ctx.request_repaint();
    }
}

pub(crate) fn show(app: &mut SolveApp, ctx: &egui::Context) {
    let cabinet_panel = cabinet_panel_rect(app, ctx);
    let Some(mut f) = app.ui.wood_form.take() else { return };
    if !ready(app)
        || !app.ui.woodworking
        || !TABS.contains(&app.ui.tab.as_str())
        || (f.tool != Parts && !tools(&app.ui.tab).iter().any(|e| e.0 == f.tool))
    {
        return;
    }
    let picks = selected(app);
    let list = matches!(f.tool, Parts | CutList);
    let mut check = picks.clone();
    let mut win = ui_kit::Window::new(egui::Id::new(f.title), f.icon, tr(f.title)).fields();
    if list {
        win = win.actions("", tr("wood.close"), None);
    } else if let Some(panel) = cabinet_panel {
        let t = Tokens::get();
        let screen = ctx.content_rect();
        let offset = vec2(panel.right() - screen.right(), panel.top() - screen.top());
        let body_height = (panel.height() - t.form_header_height - t.form_footer_height - t.space_24 * 2.0).max(0.0);
        win = win.cards(panel.width() / t.form_card_width).anchor(egui::Align2::RIGHT_TOP, offset).body_height(body_height);
    }
    let mut marks = Vec::new();
    let valid = f.pending.0.is_none() && (f.tool != Cabinet || cabinet_recipe(app, &f, Some(&mut marks)).is_ok());
    if valid {
        paint_marks(app, ctx, &marks);
    }
    let (closed, action) = win.show(ctx, valid, |ui| {
        if let Some(job) = &f.pending.0 {
            ui_kit::text(ui, &format!("{}  {}/{}", tr("wood.cabinet_building"), job.next, job.commands.len()), ui_kit::Text::Note("wood_job_progress"));
            ui.add(egui::ProgressBar::new(job.next as f32 / job.commands.len().max(1) as f32));
            return;
        }
        if f.tool == Cabinet {
            f.fields(ui);
            if f.cabinet.system32 || (f.door && f.cabinet.hinges.enabled) {
                ui_kit::text(ui, tr("wood.drill_preview"), ui_kit::Text::Note("wood_drill_preview"));
            }
            if let Err(e) = cabinet_recipe(app, &f, Some(&mut Vec::new())) {
                ui_kit::text(ui, &e, ui_kit::Text::Report("cabinet_invalid", true));
            } else if let Some(e) = &app.preview.error {
                ui_kit::text(ui, e, ui_kit::Text::Report("cabinet_preview_error", true));
            }
        } else {
            f.fields(ui);
        }
        if matches!(f.tool, Parts | Dowel | Tenon | Knob | Handle) {
            ui.label(tr("wood.select"));
            let state = app.session.world_state();
            if state.bodies.is_empty() {
                ui.label(tr("wood.empty"));
            }
            egui::ScrollArea::vertical().max_height(ui_kit::row_height() * 7.).show(ui, |ui| {
                for b in &state.bodies {
                    let mut on = check.contains(&b.name);
                    if ui_kit::checkbox(ui, &b.name, &mut on).changed() {
                        if on {
                            check.push(b.name.clone());
                        } else {
                            check.retain(|n| *n != b.name);
                        }
                        f.error.clear();
                    }
                }
            });
        }
        if f.tool == CutList {
            ui.label(tr("wood.list_note"));
            let report = cut_list(app, &picks);
            if ui_kit::button(ui, tr("wood.copy"), ui_kit::Button::Normal).clicked() {
                ctx.copy_text(report.clone());
            }
            egui::ScrollArea::both().max_height(ui_kit::row_height() * 12.).show(ui, |ui| {
                ui.monospace(report);
            });
        }
        if !f.error.is_empty() {
            ui_kit::text(ui, &f.error, ui_kit::Text::Report("wood_error", true));
        }
    });
    if check != picks {
        let items: Vec<_> = check.into_iter().map(|name| Sel::Body { name }).collect();
        if let Err(e) = app.run("select.set", json!({"items":items})) {
            f.error = e;
        }
    }
    if closed || action == ui_kit::Action::Cancel {
        if f.tool == Cabinet {
            app.preview.reset();
        }
        return;
    }
    if f.tool == Cabinet {
        refit_cabinet_preview(app, ctx, &mut f);
    }
    if let Some(job) = f.pending.0.take() {
        match (*job).advance(app) {
            Ok(Some(job)) => f.pending.0 = Some(Box::new(job)),
            Ok(None) => {
                app.preview.reset();
                return;
            }
            Err(e) => f.error = e,
        }
        ctx.request_repaint();
    } else if action == ui_kit::Action::Ok && f.tool == Cabinet && (f.cabinet.system32 || (f.door && f.cabinet.hinges.enabled)) {
        match CabinetJob::new(app, &f) {
            Ok(job) => {
                f.error.clear();
                f.pending.0 = Some(Box::new(job));
                ctx.request_repaint();
            }
            Err(e) => f.error = e,
        }
    } else if action == ui_kit::Action::Ok && !list {
        match apply(app, &f) {
            Ok(()) => {
                if f.tool == Cabinet {
                    app.preview.reset();
                }
                return;
            }
            Err(e) => f.error = e,
        }
    }
    app.ui.wood_form = Some(f);
}

pub(crate) fn cut_list(app: &SolveApp, picks: &[String]) -> String {
    let mut rows = vec![tr("wood.heading").to_owned()];
    for b in &app.session.world_state().bodies {
        if !picks.is_empty() && !picks.contains(&b.name) {
            continue;
        }
        let s = b.mesh_bounds().size();
        rows.push(format!("{}\t{:.2}\t{:.2}\t{:.2}", b.name.replace(['\n', '\t', '\r'], " "), s.x, s.y, s.z));
    }
    rows.join("\n")
}

type Batch = Vec<(String, Value)>;

fn number(raw: &str, min: f64, max: f64) -> Result<f64, String> {
    raw.trim().replace(',', ".").parse::<f64>().ok().filter(|x| (min..=max).contains(x)).ok_or_else(|| tr("wood.invalid").into())
}
fn mm(n: f64) -> String {
    format!("{n} mm")
}
fn point(p: [f64; 3]) -> [String; 3] {
    p.map(mm)
}
fn block(corner: [String; 3], s: [String; 3]) -> Value {
    json!({"corner":corner,"length":s[0],"width":s[1],"height":s[2]})
}
fn add(batch: &mut Batch, id: &str, mut params: Value, name: &str) {
    params["operation"] = json!("new");
    params["body_name"] = json!(name);
    params["name"] = json!(name);
    batch.push((id.into(), params));
}
fn board(batch: &mut Batch, name: &str, corner: [String; 3], s: [String; 3]) {
    add(batch, "solid.box", block(corner, s), name);
}
fn cut(batch: &mut Batch, id: &str, mut params: Value, names: &[&str], label: &str) {
    params["operation"] = json!("cut");
    params["targets"] = json!(names);
    params["name"] = json!(format!("{} {}", label, batch.len() + 1));
    batch.push((id.into(), params));
}

fn furniture(app: &SolveApp, f: &Form, batch: &mut Batch) -> Result<(), String> {
    let name = f.name.trim();
    if name.is_empty() || name.len() > 96 || name.chars().any(char::is_control) {
        return Err(tr("wood.invalid").into());
    }
    let [x, y, z] = f.xyz.each_ref().map(|n| number(n, -100_000., 100_000.));
    let (x, y, z) = (x?, y?, z?);
    let [w, d, h] = f.size.each_ref().map(|n| number(n, 0.1, 20000.));
    let (w, d, h) = (w?, d?, h?);
    if f.tool == Panel {
        let dims = match f.orientation {
            1 => [w, h, d],
            2 => [h, w, d],
            _ => [w, d, h],
        };
        board(batch, name, point([x, y, z]), point(dims));
        return Ok(());
    }
    let t = number(&f.thick, 1., 200.)?;
    let n = f.shelves.trim().parse::<usize>().ok().filter(|&n| n <= 12).ok_or_else(|| tr("wood.invalid").to_owned())?;
    if w <= 2. * t || d <= t || h <= (n + 2) as f64 * t {
        return Err(tr("wood.space").into());
    }
    // Separate parameter namespaces allow several pieces of furniture in one design.
    let prefix = format!("M{}_", app.session.doc.next_id);
    if app.session.doc.params.iter().any(|p| p.name.starts_with(&prefix)) {
        return Err(tr("wood.duplicate").into());
    }
    let [width, depth, height, e] = ["L", "P", "H", "E"].map(|suffix| format!("{prefix}{suffix}"));
    for (key, value) in [(&width, w), (&depth, d), (&height, h), (&e, t)] {
        batch.push(("parameters.change".into(), json!({"name":key,"expression":mm(value),"unit":"mm","comment":name})));
    }
    let inside = format!("{width} - 2 * {e}");
    let inner_depth = format!("{depth} - {e}");
    let left = format!("{} + {e}", mm(x));
    let bottom = format!("{} + {e}", mm(z));
    let label = |key: &str| format!("{name} · {}", tr(key));
    for (key, at) in [("wood.left", mm(x)), ("wood.right", format!("{} + {width} - {e}", mm(x)))] {
        board(batch, &label(key), [at, mm(y), mm(z)], [e.clone(), depth.clone(), height.clone()]);
    }
    for (key, at) in [("wood.bottom", mm(z)), ("wood.top", format!("{} + {height} - {e}", mm(z)))] {
        board(batch, &label(key), [left.clone(), mm(y), at], [inside.clone(), depth.clone(), e.clone()]);
    }
    board(
        batch,
        &label("wood.back"),
        [left.clone(), format!("{} + {inner_depth}", mm(y)), bottom],
        [inside.clone(), e.clone(), format!("{height} - 2 * {e}")],
    );
    for i in 1..=n {
        let level = format!("{} + ({height} - {e}) * {i} / {}", mm(z), n + 1);
        board(batch, &format!("{} {i}", label("wood.shelf")), [left.clone(), mm(y), level], [inside.clone(), inner_depth.clone(), e.clone()]);
    }
    if f.door {
        board(batch, &label("wood.facade"), [mm(x), format!("{} - {e}", mm(y)), mm(z)], [width, e, height]);
    }
    Ok(())
}

#[derive(Clone, Debug)]
struct Dim {
    v: f64,
    e: String,
}
impl Dim {
    fn constant(v: f64) -> Self {
        Self { v, e: mm(v) }
    }
    fn plus(&self, b: &Self) -> Self {
        Self { v: self.v + b.v, e: format!("({}) + ({})", self.e, b.e) }
    }
    fn minus(&self, b: &Self) -> Self {
        Self { v: self.v - b.v, e: format!("({}) - ({})", self.e, b.e) }
    }
    fn div(&self, n: usize) -> Self {
        Self { v: self.v / n as f64, e: format!("({}) / {n}", self.e) }
    }
    fn times(&self, n: usize) -> Self {
        Self { v: self.v * n as f64, e: format!("({}) * {n}", self.e) }
    }
}
fn dimension(batch: &mut Batch, prefix: &str, suffix: &str, v: f64, name: &str) -> Dim {
    let key = format!("{prefix}{suffix}");
    batch.push(("parameters.change".into(), json!({"name":key,"expression":mm(v),"unit":"mm","comment":name})));
    Dim { v, e: key }
}
fn cabinet_board(batch: &mut Batch, name: &str, corner: [&Dim; 3], size: [&Dim; 3]) -> Result<(), String> {
    if size.iter().any(|d| d.v < 0.1 || !d.v.is_finite()) {
        return Err(tr("wood.space").into());
    }
    board(batch, name, corner.map(|d| d.e.clone()), size.map(|d| d.e.clone()));
    Ok(())
}
/// Compute clear-space distribution, with custom coordinates from the inside face.
/// A blank custom field remains automatic; all gaps must be positive.
fn distribute(span: &Dim, thickness: &[Dim], custom: bool, positions: &[String]) -> Result<Vec<Dim>, String> {
    if positions.len() < thickness.len() {
        return Err(tr("wood.invalid").into());
    }
    let total = thickness.iter().fold(Dim::constant(0.), |sum, t| sum.plus(t));
    let gap = span.minus(&total).div(thickness.len() + 1);
    if gap.v <= 0. {
        return Err(tr("wood.space").into());
    }
    let mut used = Dim::constant(0.);
    let mut previous = 0.;
    let mut out = Vec::new();
    for (i, t) in thickness.iter().enumerate() {
        let start =
            if custom && !positions[i].trim().is_empty() { Dim::constant(number(&positions[i], 0., span.v)?) } else { used.plus(&gap.times(i + 1)) };
        if start.v - previous < 0.1 - 0.00001 || span.v - start.v - t.v < 0.1 - 0.00001 {
            return Err(tr("wood.space").into());
        }
        previous = start.v + t.v;
        out.push(start);
        used = used.plus(t);
    }
    Ok(out)
}

/// The drilling rows are offsets from the front edge of the usable panel depth.
impl GridOptions {
    fn pitch(&self) -> Result<f64, String> {
        match self.pitch_mode {
            0 => Ok(32.0),
            1 => Ok(25.0),
            2 => number(&self.custom_pitch, 6.0, 200.0),
            _ => Err(tr("wood.invalid").into()),
        }
    }

    fn rows(&self, clear_depth: &Dim) -> Result<Vec<Dim>, String> {
        let pitch = self.pitch()?;
        // A 5 mm hole must retain material at the edge and between neighboring rows.
        let min_edge = 3.0;
        let min_gap = 5.1;
        let front = number(&self.front, min_edge, clear_depth.v - min_edge)?;
        let requested_rear = number(&self.rear, min_edge, clear_depth.v - min_edge)?;
        let extra_front = if self.double_front { pitch } else { 0.0 };
        let extra_rear = if self.double_rear { pitch } else { 0.0 };
        let front_primary = Dim::constant(front);
        let rear_primary = if self.align_rear {
            // Choose the closest admissible multiple of the selected pitch between the
            // primary rows, measured from the front row, while leaving all rows distinct.
            let min_n = ((extra_front + extra_rear + min_gap) / pitch).ceil().max(1.0);
            let max_n = ((clear_depth.v - min_edge - front) / pitch).floor();
            if min_n > max_n {
                return Err(tr("wood.grid_geometry_error").into());
            }
            let n = ((clear_depth.v - requested_rear - front) / pitch).round().clamp(min_n, max_n);
            front_primary.plus(&Dim::constant(n * pitch))
        } else {
            clear_depth.minus(&Dim::constant(requested_rear))
        };
        let mut rows = vec![front_primary.clone()];
        if self.double_front {
            rows.push(front_primary.plus(&Dim::constant(pitch)));
        }
        if self.double_rear {
            rows.push(rear_primary.minus(&Dim::constant(pitch)));
        }
        rows.push(rear_primary);
        if rows.iter().any(|r| r.v < min_edge - 1e-8 || r.v > clear_depth.v - min_edge + 1e-8)
            || rows.windows(2).any(|p| p[1].v - p[0].v < min_gap - 1e-8)
        {
            return Err(tr("wood.grid_geometry_error").into());
        }
        Ok(rows)
    }

    /// The first hole is referenced either to the outside bottom or to the usable bottom.
    fn levels(&self, outer_bottom: &Dim, inner_bottom: &Dim, clear_height: &Dim) -> Result<(Dim, usize), String> {
        let pitch = self.pitch()?;
        let start = number(&self.start, 0.0, 20000.0)?;
        let top_margin = number(&self.top_clearance, 3.0, 20000.0)?;
        let base = match self.start_reference {
            0 => outer_bottom,
            1 => inner_bottom,
            _ => return Err(tr("wood.invalid").into()),
        };
        let first = base.plus(&Dim::constant(start));
        let last = inner_bottom.v + clear_height.v - top_margin;
        if first.v < inner_bottom.v + 3.0 - 1e-8 || first.v > last + 1e-8 {
            return Err(tr("wood.grid_height_error").into());
        }
        let count = (((last - first.v) / pitch + 1e-8).floor().max(0.0) as usize) + 1;
        Ok((first, count))
    }
}

/// Group primary front/rear rows when there are no secondary rows. Otherwise keep
/// the front and rear groups independent, even when their numerical pitches coincide.
fn grid_row_groups(rows: &[Dim], pitch: f64, double_front: bool, double_rear: bool) -> Result<Vec<(Dim, usize, Dim)>, String> {
    let front = rows.first().ok_or_else(|| tr("wood.grid_geometry_error").to_owned())?;
    if !double_front && !double_rear {
        let rear = rows.get(1).ok_or_else(|| tr("wood.grid_geometry_error").to_owned())?;
        return Ok(vec![(front.clone(), 2, rear.minus(front))]);
    }
    let front_count = if double_front { 2 } else { 1 };
    let rear_count = if double_rear { 2 } else { 1 };
    let rear = rows.get(front_count).ok_or_else(|| tr("wood.grid_geometry_error").to_owned())?;
    Ok(vec![(front.clone(), front_count, Dim::constant(pitch)), (rear.clone(), rear_count, Dim::constant(pitch))])
}

/// Consecutive regular grid levels not reserved for a mounting plate.
fn grid_runs(first: &Dim, count: usize, pitch: f64, reserved: &[Dim]) -> Vec<(Dim, usize)> {
    let mut runs = Vec::new();
    let mut start = None;
    for i in 0..=count {
        let allowed = i < count && reserved.iter().all(|z| (first.v + i as f64 * pitch - z.v).abs() >= 5.1 - 1e-8);
        if allowed {
            start.get_or_insert(i);
        } else if let Some(j) = start.take() {
            runs.push((first.plus(&Dim::constant(j as f64 * pitch)), i - j));
        }
    }
    runs
}

#[allow(clippy::too_many_arguments)]
fn drill_grid_group(batch: &mut Batch, body: &str, base: &Dim, dir: [f64; 3], yy: &Dim, first: &Dim, count: usize, pitch: f64,
    row_count: usize, row_spacing: &Dim, depth: f64, seed: &str) {
    // A pattern is a single, synchronous kernel operation. Bound the number of cuts
    // per pattern so even a tall cabinet yields between short runs on WebAssembly.
    let chunk = (8 / row_count.max(1)).max(1);
    for start in (0..count).step_by(chunk) {
        let first = first.plus(&Dim::constant(start as f64 * pitch));
        let count = (count - start).min(chunk);
        let seed = format!("{seed} · {}", start / chunk + 1);
        batch.push((
            "solid.cylinder".into(),
            json!({
                "base":[base.e, yy.e, first.e], "axis":dir, "diameter":"5 mm",
                "height":mm(depth + 0.01), "operation":"cut", "targets":[body], "name":seed
            }),
        ));
        if count > 1 || row_count > 1 {
            let pattern_name = format!("{seed} · {}", tr("wood.grid"));
            let mut params = if count > 1 {
                json!({"features":[seed], "dir1":[0, 0, 1], "count1":count, "spacing1":mm(pitch), "name":pattern_name})
            } else {
                json!({"features":[seed], "dir1":[0, 1, 0], "count1":row_count, "spacing1":row_spacing.e, "name":pattern_name})
            };
            if count > 1 && row_count > 1 {
                params["dir2"] = json!([0, 1, 0]);
                params["count2"] = json!(row_count);
                params["spacing2"] = json!(row_spacing.e);
            }
            batch.push(("solid.pattern.rectangular".into(), params));
        }
    }
}

#[derive(Clone, Debug)]
struct HingeBore {
    x: Dim,
    z: Dim,
    diameter: f64,
    depth: f64,
    label: String,
}

impl HingeOptions {
    /// Hinge axes are halfway between two 32 mm-spaced mounting holes.
    /// The end hinges use their respective useful cabinet edges, not the door edges.
    fn centres(&self, clear_height: &Dim) -> Result<Vec<Dim>, String> {
        let count = self.count.trim().parse::<usize>().ok().filter(|n| (2..=8).contains(n)).ok_or_else(|| tr("wood.invalid").to_owned())?;
        let bottom = number(&self.bottom, 0.0, clear_height.v)?;
        let top = number(&self.top, 0.0, clear_height.v)?;
        if [bottom, top].iter().any(|m| *m < 19.0 || (((*m - 16.0) / 32.0) - ((*m - 16.0) / 32.0).round()).abs() > 1e-8) {
            return Err(tr("wood.hinge_mount_alignment").into());
        }
        let upper = clear_height.minus(&Dim::constant(top));
        if upper.v <= bottom {
            return Err(tr("wood.hinge_geometry_error").into());
        }
        let mut centres = vec![Dim::constant(bottom)];
        for i in 1..count - 1 {
            let ideal = bottom + (upper.v - bottom) * (i as f64) / ((count - 1) as f64);
            // Intermediate hinges are snapped to the 32 mm grid measured from the useful bottom.
            let snap = ((ideal - 16.0) / 32.0).round() * 32.0 + 16.0;
            centres.push(Dim::constant(snap));
        }
        centres.push(upper);
        if centres.windows(2).any(|p| p[1].v - p[0].v < 37.1) {
            return Err(tr("wood.hinge_geometry_error").into());
        }
        Ok(centres)
    }

    /// All centres are computed in the door's X/Z plane. The cup and its mounting
    /// plate share an axis; the door extends below the useful bottom by bottom_thickness.
    fn bores(&self, width: &Dim, height: &Dim, thickness: &Dim, centres: &[Dim], bottom_thickness: &Dim) -> Result<Vec<HingeBore>, String> {
        let cup_d = number(&self.cup_diameter, 1.0, 200.0)?;
        let cup_depth = number(&self.cup_depth, 0.1, 200.0)?;
        let cup_edge = number(&self.cup_edge, 0.0, width.v)?;
        let screw_d = number(&self.screw_diameter, 0.1, 50.0)?;
        let screw_depth = number(&self.screw_depth, 0.1, 200.0)?;
        let (spacing, offset) = self.screw_pattern()?;
        let door_centres: Vec<Dim> = centres.iter().map(|centre| bottom_thickness.plus(centre)).collect();
        let lower = door_centres.first().ok_or_else(|| tr("wood.hinge_geometry_error").to_owned())?;
        let upper = door_centres.last().ok_or_else(|| tr("wood.hinge_geometry_error").to_owned())?;
        let screw_edge = cup_edge - offset;
        let cup_r = cup_d * 0.5;
        let screw_r = screw_d * 0.5;
        let half_span = cup_r.max(spacing * 0.5 + screw_r);
        let min_gap = 0.1;
        if cup_depth > thickness.v - 1.0 || screw_depth > thickness.v - 1.0 {
            return Err(tr("wood.hinge_depth_error").into());
        }
        if cup_edge < cup_r + min_gap || width.v - cup_edge < cup_r + min_gap
            || screw_edge < screw_r + min_gap || width.v - screw_edge < screw_r + min_gap
            || lower.v < half_span + min_gap || height.v - upper.v < half_span + min_gap
            || door_centres.windows(2).any(|p| p[1].v - p[0].v < 2.0 * half_span + min_gap)
            || offset.hypot(spacing * 0.5) < cup_r + screw_r + min_gap
            || spacing < screw_d + min_gap
        {
            return Err(tr("wood.hinge_geometry_error").into());
        }
        let from_edge = |distance: f64| match self.side {
            0 => Ok(Dim::constant(distance)),
            1 => Ok(width.minus(&Dim::constant(distance))),
            _ => Err(tr("wood.invalid").to_owned()),
        };
        let cup_x = from_edge(cup_edge)?;
        let screw_x = from_edge(screw_edge)?;
        let mut bores = Vec::with_capacity(door_centres.len() * 3);
        for (i, centre) in door_centres.iter().enumerate() {
            bores.push(HingeBore {
                x: cup_x.clone(), z: centre.clone(), diameter: cup_d, depth: cup_depth,
                label: format!("{} {}", tr("wood.hinge_cup"), i + 1),
            });
            for (j, dz) in [-spacing / 2.0, spacing / 2.0].into_iter().enumerate() {
                bores.push(HingeBore {
                    x: screw_x.clone(), z: centre.plus(&Dim::constant(dz)), diameter: screw_d, depth: screw_depth,
                    label: format!("{} {} · {}", tr("wood.hinge_fixing"), i + 1, j + 1),
                });
            }
        }
        Ok(bores)
    }
}

struct DrillMark {
    point: Vec3,
    diameter: f64,
    door: bool,
}

fn cabinet_commands(app: &SolveApp, f: &Form) -> Result<Batch, String> {
    cabinet_recipe(app, f, None)
}

/// With a marker sink, produce just the boards and exact bore positions. On WebAssembly
/// preview runs synchronously, so it must never replay a grid of boolean cuts.
fn cabinet_recipe(app: &SolveApp, f: &Form, mut marks: Option<&mut Vec<DrillMark>>) -> Result<Batch, String> {
    let mut batch = Vec::new();
    let opt = &f.cabinet;
    let name = f.name.trim();
    if name.is_empty() || name.len() > 96 || name.chars().any(char::is_control) {
        return Err(tr("wood.invalid").into());
    }
    let label = |key: &str| format!("{name} · {}", tr(key));
    let [x, y, z] = f.xyz.each_ref().map(|n| number(n, -100_000., 100_000.));
    let [x, y, z] = [Dim::constant(x?), Dim::constant(y?), Dim::constant(z?)];
    let [w, d, h] = f.size.each_ref().map(|n| number(n, 0.1, 20000.));
    let t = number(&f.thick, 1., 200.)?;
    let ns = quantity(&f.shelves)?;
    let nd = quantity(&opt.dividers)?;
    let prefix = format!("M{}_", app.session.doc.next_id);
    if app.session.doc.params.iter().any(|p| p.name.starts_with(&prefix)) {
        return Err(tr("wood.duplicate").into());
    }
    let w = dimension(&mut batch, &prefix, "L", w?, name);
    let d = dimension(&mut batch, &prefix, "P", d?, name);
    let h = dimension(&mut batch, &prefix, "H", h?, name);
    let common = dimension(&mut batch, &prefix, "E", t, name);
    let mut thick = |key: &str, raw: &str| -> Result<Dim, String> {
        if opt.individual && !raw.trim().is_empty() {
            let value = number(raw, 1., 200.)?;
            if (value - t).abs() > 1e-8 {
                return Ok(dimension(&mut batch, &prefix, key, value, name));
            }
        }
        Ok(common.clone())
    };
    let l = thick("EG", &opt.thickness[0])?;
    let r = thick("ED", &opt.thickness[1])?;
    let top = thick("EH", &opt.thickness[2])?;
    let bottom = thick("EB", &opt.thickness[3])?;
    let back = thick("EF", &opt.thickness[4])?;
    let pl = if opt.plinth != 0 { thick("ES", &opt.thickness[5])? } else { common.clone() };
    let door = if f.door { thick("EP", &opt.thickness[6])? } else { common.clone() };
    let mut shelves = Vec::new();
    for bay in 0..=nd {
        shelves.push((0..ns).map(|i| thick(&format!("ET{}_{}", bay + 1, i + 1), &opt.shelf_thickness[bay * 12 + i])).collect::<Result<Vec<_>, _>>()?);
    }
    let dividers = (0..nd).map(|i| thick(&format!("EV{}", i + 1), &opt.divider_thickness[i])).collect::<Result<Vec<_>, _>>()?;
    let (ph, pr) = match opt.plinth {
        1 => (80., 50.),
        2 => (number(&opt.plinth_height, 1., h.v)?, number(&opt.plinth_recess, 0., d.v)?),
        _ => (0., 0.),
    };
    let ph = Dim::constant(ph);
    let pr = Dim::constant(pr);
    let clear_w = w.minus(&l).minus(&r);
    let clear_d = d.minus(&back);
    let clear_h = h.minus(&ph).minus(&top).minus(&bottom);
    if clear_w.v <= 0. || clear_d.v <= 0. || clear_h.v <= 0. {
        return Err(tr("wood.space").into());
    }
    let side_d = if opt.back == 0 { clear_d.clone() } else { d.clone() };
    let side_base = if opt.bottom == 0 { ph.plus(&bottom) } else { Dim::constant(0.) };
    let side_h = if opt.top == 0 { h.minus(&top).minus(&side_base) } else { h.minus(&side_base) };
    let inner_x = x.plus(&l);
    let inner_z = z.plus(&ph).plus(&bottom);
    let right_x = x.plus(&w).minus(&r);
    let top_z = z.plus(&h).minus(&top);
    let base_z = z.plus(&ph);
    cabinet_board(&mut batch, &label("wood.left"), [&x, &y, &z.plus(&side_base)], [&l, &side_d, &side_h])?;
    cabinet_board(&mut batch, &label("wood.right"), [&right_x, &y, &z.plus(&side_base)], [&r, &side_d, &side_h])?;
    for (key, z_at, t, mode) in [("wood.top", &top_z, &top, opt.top), ("wood.bottom", &base_z, &bottom, opt.bottom)] {
        let (xx, ww) = if mode == 0 { (&x, &w) } else { (&inner_x, &clear_w) };
        cabinet_board(&mut batch, &label(key), [xx, &y, z_at], [ww, &side_d, t])?;
    }
    // A recouvrant back closes the entire case; an inset back sits within all four panels.
    let rear_y = y.plus(&clear_d);
    if opt.back == 0 {
        cabinet_board(&mut batch, &label("wood.back"), [&x, &rear_y, &base_z], [&w, &back, &h.minus(&ph)])?;
    } else {
        cabinet_board(&mut batch, &label("wood.back"), [&inner_x, &rear_y, &inner_z], [&clear_w, &back, &clear_h])?;
    }
    if opt.plinth != 0 {
        let py = y.plus(&pr);
        let rear = y.plus(&clear_d).minus(&pl);
        if rear.v <= py.v + pl.v {
            return Err(tr("wood.space").into());
        }
        let (px, pw) = if opt.bottom == 0 { (&x, &w) } else { (&inner_x, &clear_w) };
        cabinet_board(&mut batch, &label("wood.plinth"), [px, &py, &z], [pw, &pl, &ph])?;
        cabinet_board(&mut batch, &format!("{} · {}", label("wood.plinth"), tr("wood.back")), [px, &rear, &z], [pw, &pl, &ph])?;
        if opt.bottom == 0 {
            if w.v <= 2. * pl.v {
                return Err(tr("wood.space").into());
            }
            let length = rear.minus(&py).minus(&pl);
            cabinet_board(&mut batch, &format!("{} · {}", label("wood.plinth"), tr("wood.left")), [&x, &py.plus(&pl), &z], [&pl, &length, &ph])?;
            cabinet_board(
                &mut batch,
                &format!("{} · {}", label("wood.plinth"), tr("wood.right")),
                [&x.plus(&w).minus(&pl), &py.plus(&pl), &z],
                [&pl, &length, &ph],
            )?;
        }
    }
    let divider_at = distribute(&clear_w, &dividers, opt.divider_manual, &opt.divider_positions)?;
    let mut bays: Vec<(Dim, Dim)> = Vec::new();
    let mut panels = vec![(label("wood.left"), x.clone(), l.clone(), false, true), (label("wood.right"), right_x.clone(), r.clone(), true, false)];
    let mut last = Dim::constant(0.);
    for (i, (at, t)) in divider_at.iter().zip(&dividers).enumerate() {
        let n = format!("{} {}", label("wood.divider"), i + 1);
        let xx = inner_x.plus(at);
        cabinet_board(&mut batch, &n, [&xx, &y, &inner_z], [t, &clear_d, &clear_h])?;
        panels.push((n, xx, t.clone(), true, true));
        bays.push((inner_x.plus(&last), at.minus(&last)));
        last = at.plus(t);
    }
    bays.push((inner_x.plus(&last), clear_w.minus(&last)));
    if bays.iter().any(|(_, span)| span.v < 0.1) {
        return Err(tr("wood.space").into());
    }
    // Separate boards in each bay, with independent thickness and position.
    for (j, ((xx, ww), bay_shelves)) in bays.iter().zip(&shelves).enumerate() {
        let shelf_at = distribute(&clear_h, bay_shelves, opt.shelf_manual, &opt.shelf_positions[j * 12..j * 12 + ns])?;
        for (i, (at, t)) in shelf_at.iter().zip(bay_shelves).enumerate() {
            let n = if bays.len() == 1 {
                format!("{} {}", label("wood.shelf"), i + 1)
            } else {
                format!("{} {} · {}", label("wood.shelf"), i + 1, j + 1)
            };
            cabinet_board(&mut batch, &n, [xx, &y, &inner_z.plus(at)], [ww, &clear_d, t])?;
        }
    }
    let hinge_centres = if f.door && opt.hinges.enabled {
        opt.hinges.centres(&clear_h)?
    } else {
        Vec::new()
    };
    let mount_levels: Vec<Dim> = hinge_centres.iter().flat_map(|c| {
        [-16.0, 16.0].map(|dz| inner_z.plus(c).plus(&Dim::constant(dz)))
    }).collect();
    let pair = f.door && opt.doors.pair;
    let hinge_sides = [pair || opt.hinges.side == 0, pair || opt.hinges.side == 1];
    if f.door {
        let layout = opt.doors.layout(&x, &base_z, &w, &h.minus(&ph))?;
        let relative_bottom = bottom.minus(&layout.lower_trim);
        for leaf in 0..if pair { 2 } else { 1 } {
            let mut hinges = opt.hinges.clone();
            let mut facade = label("wood.facade");
            if pair {
                hinges.side = leaf;
                facade = format!("{facade} · {}", tr(if leaf == 0 { "wood.left" } else { "wood.right" }));
            }
            let at = if leaf == 0 { layout.x.clone() } else { layout.x.plus(&layout.width).plus(&layout.gap) };
            cabinet_board(&mut batch, &facade, [&at, &y.minus(&door), &layout.z], [&layout.width, &door, &layout.height])?;
            if !hinges.enabled {
                continue;
            }
            for bore in hinges.bores(&layout.width, &layout.height, &door, &hinge_centres, &relative_bottom)? {
                let xx = at.plus(&bore.x);
                let zz = layout.z.plus(&bore.z);
                if let Some(out) = marks.as_deref_mut() {
                    out.push(DrillMark { point: Vec3::new(xx.v, y.v, zz.v), diameter: bore.diameter, door: true });
                    continue;
                }
                let yy = y.plus(&Dim::constant(0.01));
                batch.push((
                    "solid.cylinder".into(),
                    json!({
                        "base":[xx.e, yy.e, zz.e], "axis":[0, -1, 0],
                        "diameter":mm(bore.diameter), "height":mm(bore.depth + 0.01),
                        "operation":"cut", "targets":[facade], "name":format!("{facade} · {}", bore.label)
                    }),
                ));
            }
        }
    }
    let hinge_panels = [label("wood.left"), label("wood.right")];
    for (side, hinge_panel) in hinge_panels.iter().enumerate() {
        if mount_levels.is_empty() || !hinge_sides[side] {
            continue;
        }
        let setback = number(&opt.grid.front, 3.0, clear_d.v - 3.0)?;
        let drilling = number(&opt.hole_depth, 1.0, 200.0)?;
        let (base, dir, t) = if side == 0 {
            (inner_x.plus(&Dim::constant(0.01)), [-1., 0., 0.], &l)
        } else {
            (right_x.minus(&Dim::constant(0.01)), [1., 0., 0.], &r)
        };
        let depth = drilling.min(t.v - 1.0);
        if depth < 1.0 {
            return Err(tr("wood.space").into());
        }
        let yy = y.plus(&Dim::constant(setback));
        for (i, zz) in mount_levels.iter().enumerate() {
            if let Some(out) = marks.as_deref_mut() {
                let px = if side == 0 { inner_x.v } else { right_x.v };
                out.push(DrillMark { point: Vec3::new(px, yy.v, zz.v), diameter: 5.0, door: false });
                continue;
            }
            batch.push((
                "solid.cylinder".into(),
                json!({
                    "base":[base.e, yy.e, zz.e], "axis":dir, "diameter":"5 mm",
                    "height":mm(depth + 0.01), "operation":"cut", "targets":[hinge_panel],
                    "name":format!("{hinge_panel} · {} {}", tr("wood.hinge_plate"), i + 1)
                }),
            ));
        }
    }
    if opt.system32 {
        let drilling = number(&opt.hole_depth, 1.0, 200.0)?;
        let pitch = opt.grid.pitch()?;
        let rows = opt.grid.rows(&clear_d)?;
        let (first_z, count) = opt.grid.levels(&z, &inner_z, &clear_h)?;
        let groups = grid_row_groups(&rows, pitch, opt.grid.double_front, opt.grid.double_rear)?;
        let faces = 2 + 2 * nd;
        if count * rows.len() * faces + mount_levels.len() * if pair { 2 } else { 1 } > 384 {
            return Err(tr("wood.hole_limit").into());
        }
        for (n, xx, t, left_face, right_face) in panels {
            // Preserve a web in double-sided dividers, and never drill through the external face.
            let depth = drilling.min(if left_face && right_face { (t.v - 1.0) / 2.0 } else { t.v - 1.0 });
            if depth < 1.0 {
                return Err(tr("wood.space").into());
            }
            for (face, enabled) in [(0, left_face), (1, right_face)] {
                if !enabled {
                    continue;
                }
                let (base, dir) =
                    if face == 0 { (xx.minus(&Dim::constant(0.01)), [1., 0., 0.]) } else { (xx.plus(&t).plus(&Dim::constant(0.01)), [-1., 0., 0.]) };
                // The front row of the hinged side gives priority to the exact mounting
                // plate holes. Split it into regular runs so duplicate/overlapping bores
                // are never generated, even when the useful height is not a multiple of 32.
                let has_plate = !mount_levels.is_empty() && hinge_panels.iter().zip(hinge_sides).any(|(name, on)| on && name == &n);
                if let Some(out) = marks.as_deref_mut() {
                    let px = if face == 0 { xx.v } else { xx.v + t.v };
                    for (i, row) in rows.iter().enumerate() {
                        let excluded: &[Dim] = if has_plate && i == 0 { &mount_levels } else { &[] };
                        for (start, length) in grid_runs(&first_z, count, pitch, excluded) {
                            for index in 0..length {
                                let point = Vec3::new(px, y.v + row.v, start.v + index as f64 * pitch);
                                out.push(DrillMark { point, diameter: 5.0, door: false });
                            }
                        }
                    }
                    continue;
                }
                if has_plate {
                    let front = rows.first().ok_or_else(|| tr("wood.grid_geometry_error").to_owned())?;
                    for (i, row) in rows.iter().enumerate() {
                        let excluded: &[Dim] = if (row.v - front.v).abs() < 1e-8 { &mount_levels } else { &[] };
                        for (j, (first, length)) in grid_runs(&first_z, count, pitch, excluded).into_iter().enumerate() {
                            drill_grid_group(&mut batch, &n, &base, dir, &y.plus(row), &first, length, pitch, 1, &Dim::constant(pitch), depth,
                                &format!("{n} · {} · {} · {} · {}", tr("wood.drill_grid"), face + 1, i + 1, j + 1));
                        }
                    }
                } else {
                    for (i, (row, row_count, row_spacing)) in groups.iter().enumerate() {
                        drill_grid_group(&mut batch, &n, &base, dir, &y.plus(row), &first_z, count, pitch, *row_count, row_spacing, depth,
                            &format!("{n} · {} · {} · {}", tr("wood.drill_grid"), face + 1, i + 1));
                    }
                }
            }
        }
    }
    let state = app.session.model.state();
    if batch.iter().filter_map(|(_, p)| p["body_name"].as_str()).any(|n| state.body(n).is_some()) {
        return Err(tr("wood.duplicate").into());
    }
    Ok(batch)
}

/// Only the boards go through the live modelling engine. Bore markers follow the camera.
fn paint_marks(app: &SolveApp, ctx: &egui::Context, marks: &[DrillMark]) {
    if marks.is_empty() || !app.preview.active || app.preview.busy || app.preview.rolled_back || app.preview.error.is_some() {
        return;
    }
    let (Some(rect), Some(layout)) = (app.viewport.rect, app.viewport.layout.as_ref()) else { return };
    let proj = crate::viewport::projection(app, rect);
    let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Middle, egui::Id::new("wood_bore_overlay"))).with_clip_rect(layout.drawable);
    let t = Tokens::get();
    for mark in marks {
        let Some(_) = proj.to_screen(mark.point).filter(|p| p.is_finite() && layout.drawable.contains(*p)) else { continue };
        let r = mark.diameter / 2.0;
        let dx = if mark.door { Vec3::new(r, 0.0, 0.0) } else { Vec3::new(0.0, r, 0.0) };
        let dz = Vec3::new(0.0, 0.0, r);
        let mut points = Vec::with_capacity(16);
        for i in 0..16 {
            let angle = std::f64::consts::TAU * f64::from(i) / 16.0;
            let q = mark.point + dx * angle.cos() + dz * angle.sin();
            if let Some(v) = proj.to_screen(q).filter(|v| v.is_finite()) {
                points.push(v);
            }
        }
        if points.len() == 16 {
            painter.add(egui::Shape::closed_line(points, egui::Stroke::new(1.25, t.accent)));
        }
    }
}

pub(crate) fn preview_commands(app: &SolveApp) -> Option<Result<Batch, String>> {
    let f = app.ui.wood_form.as_ref()?;
    (f.tool == Cabinet && ready(app) && app.ui.woodworking && app.ui.tab == "wood.furniture").then(|| cabinet_recipe(app, f, Some(&mut Vec::new())))
}

#[derive(Clone)]
struct Piece {
    pub(crate) name: String,
    bounds: Aabb3,
}

fn pieces(app: &SolveApp) -> Result<Vec<Piece>, String> {
    let state = app.session.world_state();
    let names = selected(app);
    if names.is_empty() || names.len() > 20 {
        return Err(tr("wood.pick").into());
    }
    names
        .into_iter()
        .map(|name| {
            let b = state.body(&name).ok_or_else(|| tr("wood.pick").to_string())?;
            let bounds = b.mesh_bounds();
            let size = bounds.size();
            if b.is_surface()
                || b.component != app.session.active_component
                || bounds.is_empty()
                || ![size.x, size.y, size.z].iter().all(|n| n.is_finite() && *n > 0.)
                || b.definition_name() != name
                || name == "*"
            {
                return Err(tr("wood.pick").into());
            }
            Ok(Piece { name, bounds })
        })
        .collect()
}

// The narrow dimension of the common rectangle sets the joint thickness.
// A shared edge, a gap or overlapping volumes must not produce drillings.
fn join(app: &SolveApp, f: &Form, batch: &mut Batch) -> Result<(), String> {
    let parts = pieces(app)?;
    let dia = number(&f.size[0], 1., 100.)?;
    let depth = number(&f.size[1], 1., 200.)?;
    let span = if f.tool == Dowel { dia } else { number(&f.size[2], 1., 300.)? };
    let count = f.shelves.trim().parse::<usize>().ok().filter(|n| (1..=4).contains(n)).ok_or_else(|| tr("wood.invalid").to_string())?;
    let mut used = vec![false; parts.len()];
    let mut contacts = 0;
    for (i, a) in parts.iter().enumerate() {
        for (j, b) in parts.iter().enumerate().skip(i + 1) {
            let lo: [f64; 3] = a.bounds.min.into();
            let hi: [f64; 3] = a.bounds.max.into();
            let bl: [f64; 3] = b.bounds.min.into();
            let bh: [f64; 3] = b.bounds.max.into();
            let start: [f64; 3] = std::array::from_fn(|k| lo[k].max(bl[k]));
            let overlap: [f64; 3] = std::array::from_fn(|k| hi[k].min(bh[k]) - start[k]);
            let Some(axis) = (0..3).find(|&k| overlap[k].abs() < 0.0001) else { continue };
            let mut short = (axis + 1) % 3;
            let mut long = (axis + 2) % 3;
            if overlap[short] > overlap[long] {
                std::mem::swap(&mut short, &mut long);
            }
            if overlap[short] <= 0.0001 {
                continue;
            }
            if overlap[short] <= dia || overlap[long] / (count + 1) as f64 <= span || depth >= (hi[axis] - lo[axis]).min(bh[axis] - bl[axis]) {
                return Err(format!("{} — {} / {}", tr("wood.space"), a.name, b.name));
            }
            used[i] = true;
            used[j] = true;
            contacts += 1;
            if contacts * count > 32 {
                return Err(tr("wood.limit").into());
            }
            for p in 1..=count {
                let mut at = start;
                at[axis] -= depth;
                at[short] += overlap[short] / 2.;
                at[long] += overlap[long] * p as f64 / (count + 1) as f64;
                let (id, shape) = if f.tool == Dowel {
                    let mut dir = [0., 0., 0.];
                    dir[axis] = 1.;
                    ("solid.cylinder", json!({"base":point(at),"axis":dir,"diameter":mm(dia),"height":mm(2.*depth)}))
                } else {
                    let mut size = [0.; 3];
                    size[axis] = 2. * depth;
                    size[long] = span;
                    size[short] = dia;
                    at[long] -= span / 2.;
                    at[short] -= dia / 2.;
                    ("solid.box", block(point(at), point(size)))
                };
                let name = format!("{} · {contacts}-{p}", f.name);
                cut(batch, id, shape.clone(), &[&a.name, &b.name], &name);
                add(batch, id, shape, &name);
            }
        }
    }
    if used.contains(&false) {
        return Err(tr("wood.no_contact").into());
    }
    Ok(())
}

fn hardware(app: &SolveApp, f: &Form, batch: &mut Batch) -> Result<(), String> {
    let dx = number(&f.xyz[0], -20000., 20000.)?;
    let dz = number(&f.xyz[2], -20000., 20000.)?;
    let half = if f.tool == Handle { number(&f.size[0], 20., 2000.)? / 2. } else { 0. };
    for (i, b) in pieces(app)?.iter().enumerate() {
        let c = b.bounds.center();
        let s = b.bounds.size();
        let (x, y, z) = (c.x + dx, b.bounds.min.y, c.z + dz);
        let radius = if half > 0. { 6. } else { 13. };
        if dx.abs() + half + radius >= s.x / 2. || dz.abs() + radius >= s.z / 2. {
            return Err(tr("wood.space").into());
        }
        let name = format!("{} · {}", f.name, i + 1);
        let cylinder = |px: f64, py: f64, d: f64, h: f64| json!({"axis":"Y","base":point([px,py,z]),"diameter":mm(d),"height":mm(h)});
        for (j, at) in [x - half, x + half].into_iter().take(if half > 0. { 2 } else { 1 }).enumerate() {
            cut(batch, "solid.cylinder", cylinder(at, y - 1., 4., s.y + 2.), &[&b.name], &name);
            add(batch, "solid.cylinder", cylinder(at, y - 22., 12., 22.), &format!("{name} · {}", j + 1));
        }
        if half > 0. {
            board(batch, &name, point([x - half - 6., y - 32., z - 6.]), point([2. * half + 12., 10., 12.]));
        } else {
            add(batch, "solid.cylinder", cylinder(x, y - 30., 26., 8.), &name);
        }
    }
    Ok(())
}

/// Evaluate the entire recipe before accepting it. Failed cuts never leave half a joint behind.
pub(crate) fn apply(app: &mut SolveApp, f: &Form) -> Result<(), String> {
    if !ready(app) {
        return Err(tr("render.error_finish_operation").into());
    }
    let mut batch = Vec::new();
    let create = matches!(f.tool, Panel | Cabinet | Bookcase);
    match f.tool {
        Cabinet => batch = cabinet_commands(app, f)?,
        Panel | Bookcase => furniture(app, f, &mut batch)?,
        Dowel | Tenon => join(app, f, &mut batch)?,
        Knob | Handle => hardware(app, f, &mut batch)?,
        _ => return Err(tr("wood.invalid").into()),
    }
    let state = app.session.model.state();
    if batch.iter().filter_map(|(_, p)| p["body_name"].as_str()).any(|n| state.body(n).is_some()) {
        return Err(tr("wood.duplicate").into());
    }
    let picks = selected(app);
    let mut result = app.session.scratch().compute_commands(&batch, None).map_err(|e| e.to_string())?;
    result.group_undo().map_err(|e| e.to_string())?;
    crate::dialogs::adopt_dialog(app, result)?;
    if !create {
        let items: Vec<_> = picks.into_iter().map(|name| Sel::Body { name }).collect();
        app.run("select.set", json!({"items":items}))?;
    } else {
        app.fit_view();
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cabinet_automatic_distribution_accounts_for_unequal_thickness() {
        let thickness = [Dim::constant(18.), Dim::constant(22.)];
        let positions = [String::new(), String::new()];
        let at = distribute(&Dim::constant(340.), &thickness, false, &positions).expect("valid space");
        assert!((at[0].v - 100.).abs() < 1e-8);
        assert!((at[1].v - 218.).abs() < 1e-8);
    }
    #[test]
    fn cabinet_custom_positions_reject_overlap() {
        let thickness = [Dim::constant(18.), Dim::constant(18.)];
        let positions = ["50".into(), "55".into()];
        assert!(distribute(&Dim::constant(200.), &thickness, true, &positions).is_err());
    }
    #[test]
    fn cabinet_custom_blank_falls_back_to_auto() {
        let thickness = [Dim::constant(18.)];
        let positions = [String::new()];
        let at = distribute(&Dim::constant(182.), &thickness, true, &positions).expect("valid space");
        assert!((at[0].v - 82.).abs() < 1e-8);
    }

    fn cabinet_form() -> (SolveApp, Form) {
        let app = SolveApp::new(solidcraft_engine::Session::default(), Default::default());
        let form = Form::new(&app, Cabinet, "wood.cabinet", "shell");
        (app, form)
    }

    #[test]
    fn cabinet_mounts_keep_envelope_and_do_not_overlap() {
        let (app, mut form) = cabinet_form();
        let before = app.session.doc.clone();
        for top in 0..=1 {
            for bottom in 0..=1 {
                for back in 0..=1 {
                    form.cabinet.top = top;
                    form.cabinet.bottom = bottom;
                    form.cabinet.back = back;
                    let commands = cabinet_commands(&app, &form).expect("valid cabinet");
                    let preview = app.session.preview(&commands).expect("cabinet evaluates");
                    assert_eq!(preview.after.bodies.len(), 6);
                    let bounds: Vec<_> = preview.after.bodies.iter().map(|b| b.mesh_bounds()).collect();
                    let extent = bounds.iter().fold(Aabb3::EMPTY, |sum, b| sum.union(b));
                    assert!((extent.size().x - 600.).abs() < 1e-6);
                    assert!((extent.size().y - 400.).abs() < 1e-6);
                    assert!((extent.size().z - 720.).abs() < 1e-6);
                    // Body iteration order is not the board creation order.
                    for (key, mode) in [("wood.bottom", bottom), ("wood.top", top), ("wood.back", back)] {
                        let name = format!("{} · {}", form.name, tr(key));
                        let body = preview.after.body(&name).unwrap();
                        let width = body.mesh_bounds().size().x;
                        let expected = if mode == 0 { 600.0 } else { 564.0 };
                        assert!((width - expected).abs() < 1e-6, "{key}: {width} vs {expected}, mounts {top}/{bottom}/{back}");
                    }
                    for (i, a) in bounds.iter().enumerate() {
                        for b in bounds.iter().skip(i + 1) {
                            let ov = a.max.min(b.max) - a.min.max(b.min);
                            assert!(ov.x <= 1e-6 || ov.y <= 1e-6 || ov.z <= 1e-6, "{top} {bottom} {back}: {a:?} {b:?}");
                        }
                    }
                }
            }
        }
        assert!(std::sync::Arc::ptr_eq(&before, &app.session.doc));
        assert!(app.session.model.state().bodies.is_empty());
    }

    #[test]
    fn cabinet_common_thickness_applies_to_every_board() {
        let (app, mut form) = cabinet_form();
        form.thick = "22".into();
        form.door = true;
        form.cabinet.dividers = "1".into();
        form.cabinet.plinth = 1;
        // An inactive individual override must not change the common thickness.
        form.cabinet.thickness[0] = "16".into();
        let preview = app.session.preview(&cabinet_commands(&app, &form).unwrap()).unwrap();
        assert_eq!(preview.after.bodies.len(), 11);
        for body in &preview.after.bodies {
            let size = body.mesh_bounds().size();
            assert!((size.x.min(size.y).min(size.z) - 22.0).abs() < 1e-6);
        }
    }

    #[test]
    fn cabinet_preview_fit_uses_all_bounds_and_refits_on_change() {
        use solidcraft_engine::geom::Vec3;
        let (mut app, mut form) = cabinet_form();
        let ctx = egui::Context::default();
        let viewport = Rect::from_min_max(pos2(0.0, 0.0), pos2(1200.0, 800.0));
        let left = Rect::from_min_max(viewport.min, pos2(800.0, viewport.bottom()));
        let right = Rect::from_min_max(pos2(left.right(), viewport.top()), viewport.max);
        app.viewport.layout = Some(crate::viewport_layout::Layout::with_content(
            viewport,
            left,
            &[right],
            1.0,
            app.preferences.navigator_style,
            egui::Vec2::ZERO,
            Rect::NOTHING,
        ));
        app.preview.active = true;
        for (key, max) in [(1, Vec3::new(600.0, 400.0, 720.0)), (2, Vec3::new(1200.0, 500.0, 1800.0))] {
            app.preview.key = key;
            app.preview.bounds = Aabb3 { min: Vec3::ZERO, max };
            refit_cabinet_preview(&mut app, &ctx, &mut form);
            let layout = app.viewport.layout.as_ref().unwrap();
            let projection = crate::viewport::projection(&app, viewport);
            for x in [0.0, max.x] {
                for y in [0.0, max.y] {
                    for z in [0.0, max.z] {
                        let corner = projection.to_screen(Vec3::new(x, y, z)).unwrap();
                        assert!(layout.drawable.contains(corner));
                        assert!(!right.contains(corner));
                    }
                }
            }
            // An unchanged result must not undo the user's manual camera movement.
            app.cam.pan(13.0, -19.0, 500.0);
            let manual = app.cam;
            refit_cabinet_preview(&mut app, &ctx, &mut form);
            assert_eq!(app.cam, manual);
        }
    }

    #[test]
    fn cabinet_individual_panels_manual_positions_and_plinth() {
        let (app, mut form) = cabinet_form();
        let opt = &mut form.cabinet;
        opt.dividers = "1".into();
        opt.individual = true;
        opt.thickness[0] = "20".into();
        opt.thickness[1] = "16".into();
        opt.thickness[4] = "8".into();
        opt.thickness[3] = "16".into();
        opt.shelf_thickness[0] = "16".into();
        opt.shelf_thickness[12] = "20".into();
        opt.back = 0;
        opt.plinth = 2;
        opt.plinth_height = "100".into();
        opt.plinth_recess = "45".into();
        opt.divider_manual = true;
        opt.divider_positions[0] = "200".into();
        opt.shelf_manual = true;
        opt.shelf_positions[0] = "150".into();
        opt.shelf_positions[12] = "180".into();
        let preview = app.session.preview(&cabinet_commands(&app, &form).unwrap()).unwrap();
        let state = &preview.after;
        assert_eq!(state.bodies.len(), 10);
        let bounds = |suffix: &str| state.body(&format!("{} · {suffix}", form.name)).unwrap().mesh_bounds();
        let divider = bounds(&format!("{} 1", tr("wood.divider")));
        assert!((divider.min.x - 220.).abs() < 1e-6);
        let left = bounds(&format!("{} 1 · 1", tr("wood.shelf")));
        let right = bounds(&format!("{} 1 · 2", tr("wood.shelf")));
        assert!((left.min.z - 266.).abs() < 1e-6 && (left.size().x - 200.).abs() < 1e-6 && (left.size().z - 16.).abs() < 1e-6);
        assert!((right.min.z - 296.).abs() < 1e-6 && (right.min.x - 238.).abs() < 1e-6 && (right.size().z - 20.).abs() < 1e-6);
        let plinth = bounds(tr("wood.plinth"));
        assert!((plinth.min.y - 45.).abs() < 1e-6 && (plinth.size().z - 100.).abs() < 1e-6);
    }

    #[test]
    fn cabinet_prefills_thickness_and_preserves_exceptions() {
        let mut opt = CabinetOptions::default();
        opt.sync_thickness("22", false);
        assert!(opt.thickness.iter().chain(&opt.shelf_thickness).chain(&opt.divider_thickness).all(|s| s == "22"));
        opt.thickness[4] = "8".into();
        opt.shelf_thickness[0] = "19".into();
        opt.sync_thickness("25", false);
        assert_eq!(opt.thickness[0], "25");
        assert_eq!(opt.thickness[4], "8");
        assert_eq!(opt.shelf_thickness[0], "19");
        assert_eq!(opt.shelf_thickness[1], "25");
        assert_eq!(opt.divider_thickness[11], "25");
    }

    #[test]
    fn cabinet_grid_aligns_rear_and_separates_double_rows() {
        let mut grid = GridOptions::default();
        let depth = Dim::constant(382.0);
        let positions = |grid: &GridOptions| grid.rows(&depth).unwrap().iter().map(|r| r.v).collect::<Vec<_>>();
        assert_eq!(positions(&grid), vec![37.0, 345.0]);
        grid.align_rear = true;
        assert_eq!(positions(&grid), vec![37.0, 357.0]); // 10 × 32, rear setback 25 mm.
        grid.double_front = true;
        grid.double_rear = true;
        let rows = grid.rows(&depth).unwrap();
        assert_eq!(positions(&grid), vec![37.0, 69.0, 325.0, 357.0]);
        let groups = grid_row_groups(&rows, 32.0, true, true).unwrap();
        assert_eq!(groups.iter().map(|(r, n, s)| (r.v, *n, s.v)).collect::<Vec<_>>(), vec![(37.0, 2, 32.0), (325.0, 2, 32.0)]);
        grid.pitch_mode = 1;
        assert_eq!(positions(&grid), vec![37.0, 62.0, 312.0, 337.0]); // 12 × 25.
        grid.align_rear = false;
        grid.rear = "45".into();
        assert_eq!(positions(&grid), vec![37.0, 62.0, 312.0, 337.0]);
        assert!(grid.rows(&Dim::constant(85.0)).is_err());
    }

    #[test]
    fn cabinet_grid_starts_from_selected_bottom_reference() {
        let mut grid = GridOptions::default();
        let outer = Dim::constant(0.0);
        let inner = Dim::constant(18.0);
        let height = Dim::constant(684.0);
        assert_eq!(grid.start_reference, 1);
        grid.start_reference = 0;
        let (first, count) = grid.levels(&outer, &inner, &height).unwrap();
        assert_eq!((first.v, count), (64.0, 20));
        grid.start_reference = 1;
        let (first, count) = grid.levels(&outer, &inner, &height).unwrap();
        assert_eq!((first.v, count), (82.0, 19));
        grid.pitch_mode = 1;
        grid.start = "50".into();
        let (first, count) = grid.levels(&outer, &inner, &height).unwrap();
        assert_eq!((first.v, count), (68.0, 25));
        assert!(grid.levels(&outer, &inner, &Dim::constant(40.0)).is_err());
    }

    #[test]
    fn cabinet_hinges_share_useful_edges_and_reserve_overlapping_grid_holes() {
        let mut hinge = HingeOptions::default();
        let centres = hinge.centres(&Dim::constant(675.0)).unwrap();
        assert_eq!(centres.iter().map(|c| c.v).collect::<Vec<_>>(), vec![112.0, 563.0]);
        let mounts: Vec<Dim> = centres.iter().flat_map(|c| [-16.0, 16.0].map(|dz| c.plus(&Dim::constant(dz)))).collect();
        assert_eq!(mounts.iter().map(|z| z.v).collect::<Vec<_>>(), vec![96.0, 128.0, 547.0, 579.0]);
        let runs = grid_runs(&Dim::constant(64.0), 19, 32.0, &mounts);
        let regular: Vec<f64> = runs.iter().flat_map(|(start, count)| (0..*count).map(|i| start.v + i as f64 * 32.0)).collect();
        assert!(!regular.contains(&96.0) && !regular.contains(&128.0));
        assert!(!regular.contains(&544.0) && !regular.contains(&576.0));
        assert!(regular.contains(&512.0) && regular.contains(&608.0));
        assert!(regular.iter().all(|z| mounts.iter().all(|m| (*z - m.v).abs() >= 5.1 - 1e-8)));
        hinge.count = "3".into();
        let centres = hinge.centres(&Dim::constant(675.0)).unwrap();
        assert_eq!(centres[1].v, 336.0);
        hinge.top = "100".into();
        assert!(hinge.centres(&Dim::constant(675.0)).is_err());
    }

    #[test]
    fn cabinet_hinge_patterns_mirror_and_keep_requested_dimensions() {
        let mut hinge = HingeOptions::default();
        let width = Dim::constant(600.0);
        let height = Dim::constant(720.0);
        let thickness = Dim::constant(18.0);
        let clear_height = Dim::constant(684.0);
        let centres = hinge.centres(&clear_height).unwrap();
        assert_eq!(centres.iter().map(|c| c.v).collect::<Vec<_>>(), vec![112.0, 572.0]);
        for (pattern, spacing, offset) in [(0, 48.0, 6.0), (1, 45.0, 9.5), (2, 52.0, 5.5)] {
            hinge.pattern = pattern;
            hinge.side = 0;
            let holes = hinge.bores(&width, &height, &thickness, &centres, &thickness).unwrap();
            assert_eq!(holes.len(), 6);
            assert_eq!((holes[0].x.v, holes[0].z.v, holes[0].diameter, holes[0].depth), (22.5, 130.0, 35.0, 13.0));
            assert_eq!((holes[1].x.v, holes[1].z.v, holes[1].diameter, holes[1].depth), (22.5 - offset, 130.0 - spacing / 2.0, 3.2, 13.0));
            assert_eq!((holes[2].x.v, holes[2].z.v), (22.5 - offset, 130.0 + spacing / 2.0));
            assert_eq!(holes[3].z.v, 590.0);
            hinge.side = 1;
            let mirror = hinge.bores(&width, &height, &thickness, &centres, &thickness).unwrap();
            for (p, q) in holes.iter().zip(mirror.iter()) {
                assert!((p.x.v + q.x.v - 600.0).abs() < 1e-8);
                assert_eq!(p.z.v, q.z.v);
            }
        }
        assert!(hinge.bores(&width, &height, &Dim::constant(12.0), &centres, &thickness).is_err());
        assert!(hinge.centres(&Dim::constant(190.0)).is_err());
    }

    #[test]
    fn cabinet_hinge_holes_cut_door_and_the_selected_side_only() {
        let (app, mut form) = cabinet_form();
        form.door = true;
        let before = app.session.preview(&cabinet_commands(&app, &form).unwrap()).unwrap().after;
        form.cabinet.hinges.enabled = true;
        let after = app.session.preview(&cabinet_commands(&app, &form).unwrap()).unwrap().after;
        let facade = format!("{} · {}", form.name, tr("wood.facade"));
        let expected = 2.0 * (17.5_f64.powi(2) + 2.0 * 1.6_f64.powi(2)) * std::f64::consts::PI * 13.0;
        for body in &before.bodies {
            let actual = after.body(&body.name).unwrap();
            let loss = body.measure().unwrap().volume - actual.measure().unwrap().volume;
            if body.name == facade {
                assert!((loss - expected).abs() < expected * 0.002, "{loss}");
                let a = body.mesh_bounds();
                let b = actual.mesh_bounds();
                for delta in [a.min - b.min, a.max - b.max] {
                    assert!(delta.x.abs().max(delta.y.abs()).max(delta.z.abs()) < 1e-6);
                }
            } else if body.name == format!("{} · {}", form.name, tr("wood.left")) {
                let mount_volume = 4.0 * 2.5_f64.powi(2) * std::f64::consts::PI * 12.0;
                assert!((loss - mount_volume).abs() < mount_volume * 0.002, "{loss}");
            } else {
                assert!(loss.abs() < 1e-6);
            }
        }
    }


    #[test]
    fn cabinet_mini_hinge_pair_keeps_side_and_door_centres_aligned() {
        let (app, mut f) = cabinet_form();
        f.door = true;
        f.cabinet.doors = DoorOptions {
            pair: true, left: "1".into(), right: "3".into(), top: "4".into(), bottom: "6".into(), gap: "2".into(),
        };
        f.cabinet.hinges.enabled = true;
        f.cabinet.hinges.choose_pattern(3);
        assert_eq!(f.cabinet.hinges.screw_pattern().unwrap(), (38.0, 7.5));
        let mut marks = Vec::new();
        let boards = cabinet_recipe(&app, &f, Some(&mut marks)).unwrap();
        let preview = app.session.preview(&boards).unwrap();
        for (key, left, right) in [("wood.left", 1.0, 298.0), ("wood.right", 300.0, 597.0)] {
            let name = format!("{} · {} · {}", f.name, tr("wood.facade"), tr(key));
            let bounds = preview.after.body(&name).unwrap().mesh_bounds();
            assert!((bounds.min.x - left).abs() < 1e-6 && (bounds.max.x - right).abs() < 1e-6);
            assert!((bounds.min.z - 6.0).abs() < 1e-6 && (bounds.max.z - 716.0).abs() < 1e-6);
        }
        let cups: Vec<_> = marks.iter().filter(|p| p.diameter == 26.0).map(|p| (p.point.x, p.point.z)).collect();
        assert_eq!(cups, vec![(21.0, 130.0), (21.0, 590.0), (577.0, 130.0), (577.0, 590.0)]);
        assert_eq!(marks.iter().filter(|p| !p.door).count(), 8);
        for x in [13.5, 584.5] {
            for z in [111.0, 149.0, 571.0, 609.0] {
                assert!(marks.iter().any(|m| m.diameter == 3.2 && m.point.x == x && m.point.z == z));
            }
        }
        let full = cabinet_commands(&app, &f).unwrap();
        assert_eq!(full.iter().filter(|(id, _)| id == "solid.cylinder").count(), 20);
        f.cabinet.hinges.choose_pattern(0);
        assert_eq!(f.cabinet.hinges.cup_diameter, "35");
        assert_eq!(f.cabinet.hinges.cup_edge, "22.5");
    }

    #[test]
    fn cabinet_preview_never_cuts_grid_or_leaves_partial_work() {
        let (mut app, mut f) = cabinet_form();
        f.cabinet.system32 = true;
        for (front, rear, rows) in [(false, false, 2), (true, false, 3), (false, true, 3), (true, true, 4)] {
            f.cabinet.grid.double_front = front;
            f.cabinet.grid.double_rear = rear;
            let mut marks = Vec::new();
            let preview = cabinet_recipe(&app, &f, Some(&mut marks)).unwrap();
            assert_eq!(marks.len(), 19 * 2 * rows);
            assert!(preview.iter().all(|(id, _)| id == "solid.box" || id == "parameters.change"));
            let full = cabinet_commands(&app, &f).unwrap();
            assert!(full.iter().any(|(id, _)| id == "solid.pattern.rectangular"));
            for (_, params) in full.iter().filter(|(id, _)| id == "solid.pattern.rectangular") {
                assert!(params["count1"].as_u64().unwrap() * params["count2"].as_u64().unwrap_or(1) <= 8);
            }
        }
        let original = app.session.doc.clone();
        let job = CabinetJob::new(&app, &f).unwrap();
        drop(job.advance(&mut app).unwrap());
        assert!(std::sync::Arc::ptr_eq(&original, &app.session.doc));
        assert!(app.session.model.state().bodies.is_empty());
    }

    #[test]
    fn cabinet_double_rows_apply_atomically_and_undo_together() {
        let (mut app, mut f) = cabinet_form();
        f.cabinet.system32 = true;
        f.cabinet.grid.double_front = true;
        f.cabinet.grid.double_rear = true;
        let mut job = CabinetJob::new(&app, &f).unwrap();
        let initial = app.session.doc.clone();
        let steps = job.commands.len();
        for index in 0..steps {
            assert!(std::sync::Arc::ptr_eq(&initial, &app.session.doc));
            match job.advance(&mut app).unwrap() {
                Some(next) => job = next,
                None => {
                    assert_eq!(index + 1, steps);
                    break;
                }
            }
        }
        let state = app.session.model.state();
        assert_eq!(state.bodies.len(), 6);
        for key in ["wood.left", "wood.right"] {
            let side = state.body(&format!("{} · {}", f.name, tr(key))).unwrap();
            let loss = 18.0 * 400.0 * 702.0 - side.measure().unwrap().volume;
            let expected = 76.0 * std::f64::consts::PI * 2.5_f64.powi(2) * 12.0;
            assert!((loss - expected).abs() < expected * 0.002, "{loss}");
        }
        assert_eq!(app.session.undo.len(), 1);
    }

    #[test]
    fn cabinet_rejects_bad_door_clearances_and_excessive_grids() {
        let (app, mut f) = cabinet_form();
        f.door = true;
        f.cabinet.doors.pair = true;
        for raw in ["-0.1", "600", "NaN", "inf", "1e90", ""] {
            f.cabinet.doors.gap = raw.into();
            assert!(cabinet_commands(&app, &f).is_err());
        }
        f.cabinet.doors.gap = "2".into();
        f.cabinet.doors.bottom = "720".into();
        assert!(cabinet_commands(&app, &f).is_err());
        f.cabinet.doors.bottom = "120".into();
        f.cabinet.hinges.enabled = true;
        assert!(cabinet_commands(&app, &f).is_err());
        f.door = false;
        f.cabinet.system32 = true;
        f.size[2] = "20000".into();
        assert!(cabinet_recipe(&app, &f, Some(&mut Vec::new())).is_err());
    }

    #[test]
    fn cabinet_double_rows_cut_each_requested_row() {
        let (app, mut form) = cabinet_form();
        form.size[2] = "164".into();
        form.shelves = "0".into();
        let before = app.session.preview(&cabinet_commands(&app, &form).unwrap()).unwrap().after;
        form.cabinet.system32 = true;
        form.cabinet.grid.start_reference = 1;
        form.cabinet.grid.start = "16".into();
        form.cabinet.grid.double_front = true;
        form.cabinet.grid.double_rear = true;
        let drilled = app.session.preview(&cabinet_commands(&app, &form).unwrap()).unwrap().after;
        let expected = 16.0 * std::f64::consts::PI * 2.5_f64.powi(2) * 12.0;
        for suffix in [tr("wood.left"), tr("wood.right")] {
            let name = format!("{} · {suffix}", form.name);
            let loss = before.body(&name).unwrap().measure().unwrap().volume - drilled.body(&name).unwrap().measure().unwrap().volume;
            assert!((loss - expected).abs() < expected * 0.002, "{name}: {loss}");
        }
    }

    #[test]
    fn cabinet_system32_keeps_blind_holes_on_the_correct_faces() {
        let (app, mut form) = cabinet_form();
        form.size[2] = "164".into();
        form.shelves = "0".into();
        form.cabinet.dividers = "1".into();
        let before = app.session.preview(&cabinet_commands(&app, &form).unwrap()).unwrap().after;
        form.cabinet.system32 = true;
        form.cabinet.grid.start_reference = 1;
        form.cabinet.grid.start = "16".into();
        let drilled = app.session.preview(&cabinet_commands(&app, &form).unwrap()).unwrap().after;
        let area = std::f64::consts::PI * 2.5_f64.powi(2);
        for (suffix, n, depth) in
            [(tr("wood.left").to_owned(), 8., 12.), (tr("wood.right").to_owned(), 8., 12.), (format!("{} 1", tr("wood.divider")), 16., 8.5)]
        {
            let name = format!("{} · {suffix}", form.name);
            let a = before.body(&name).unwrap();
            let b = drilled.body(&name).unwrap();
            let loss = a.measure().unwrap().volume - b.measure().unwrap().volume;
            let expected = area * n * depth;
            // Curved walls are measured with a finite integration tolerance. A 0.2% margin
            // covers that approximation, but is far smaller than the loss of even one hole.
            assert!((loss - expected).abs() < expected * 0.002, "{name}: {loss}");
        }
    }
}
