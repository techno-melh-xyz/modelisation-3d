//! Furniture tools author ordinary, editable features in the current document.
//! The ribbon owns no model and takes the selection from the session at use time.
use crate::{SolveApp, i18n::tr, theme::Tokens, ui_kit};
use egui::{Rect, pos2, vec2};
use serde_json::{Value, json};
use solidcraft_engine::{Sel, geom::Aabb3};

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
struct CabinetOptions {
    top: usize,
    bottom: usize,
    back: usize,
    individual: bool,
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
    framed: Option<(u64, Rect)>,
}
impl Default for CabinetOptions {
    fn default() -> Self {
        Self {
            top: 0,
            bottom: 1,
            back: 1,
            individual: false,
            thickness: std::array::from_fn(|_| String::new()),
            shelf_thickness: vec![String::new(); 12 * 13],
            divider_thickness: vec![String::new(); 12],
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
            framed: None,
        }
    }
}
fn quantity(raw: &str) -> Result<usize, String> {
    raw.trim().parse::<usize>().ok().filter(|n| *n <= 12).ok_or_else(|| tr("wood.invalid").into())
}
impl CabinetOptions {
    fn fields(&mut self, ui: &mut egui::Ui, shelves: &str, common_thickness: &mut String) {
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
            ui_kit::checkbox(ui, tr("wood.individual"), &mut self.individual);
            if self.individual {
                ui_kit::text(ui, tr("wood.thickness_hint"), ui_kit::Text::Note("wood_thickness_hint"));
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
        ui_kit::section(ui, "wood_system32", tr("wood.system32"), false, |ui| {
            ui_kit::checkbox(ui, tr("wood.system32_enable"), &mut self.system32);
            if self.system32 {
                ui_kit::text(ui, tr("wood.system32_hint"), ui_kit::Text::Note("wood_system32_hint"));
                ui_kit::text_row(ui, tr("wood.hole_depth"), &mut self.hole_depth, "mm");
            }
        });
    }
}

#[derive(Clone, Debug)]
pub(crate) struct Form {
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
                        self.cabinet.fields(ui, &self.shelves, &mut self.thick);
                    }
                    ui_kit::checkbox(ui, tr("wood.door"), &mut self.door);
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
    let valid = f.tool != Cabinet || cabinet_commands(app, &f).is_ok();
    let (closed, action) = win.show(ctx, valid, |ui| {
        if f.tool == Cabinet {
            f.fields(ui);
            if let Err(e) = cabinet_commands(app, &f) {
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
    if action == ui_kit::Action::Ok && !list {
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

fn cabinet_commands(app: &SolveApp, f: &Form) -> Result<Batch, String> {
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
            Ok(dimension(&mut batch, &prefix, key, number(raw, 1., 200.)?, name))
        } else {
            Ok(common.clone())
        }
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
    if f.door {
        cabinet_board(&mut batch, &label("wood.facade"), [&x, &y.minus(&door), &base_z], [&w, &door, &h.minus(&ph)])?;
    }
    if opt.system32 {
        let drilling = number(&opt.hole_depth, 1., 200.)?;
        // System 32: 5 mm diameter, 32 mm pitch, 37 mm from front/rear panel edges.
        // Centre the hole grid within the usable height; leave at least 16 mm at each end.
        if clear_h.v < 32. || clear_d.v <= 79. {
            return Err(tr("wood.space").into());
        }
        let steps = ((clear_h.v - 32.) / 32.).floor() as usize;
        let faces = 2 + 2 * nd;
        if (steps + 1) * 2 * faces > 384 {
            return Err(tr("wood.hole_limit").into());
        }
        for (n, xx, t, left_face, right_face) in panels {
            // Preserve a web in double-sided dividers, and never drill through the external face.
            let depth = drilling.min(if left_face && right_face { (t.v - 1.) / 2. } else { t.v - 1. });
            if depth < 1. {
                return Err(tr("wood.space").into());
            }
            for (face, enabled) in [(0, left_face), (1, right_face)] {
                if !enabled {
                    continue;
                }
                let (base, dir) =
                    if face == 0 { (xx.minus(&Dim::constant(0.01)), [1., 0., 0.]) } else { (xx.plus(&t).plus(&Dim::constant(0.01)), [-1., 0., 0.]) };
                // Align both rows across all bays, even with an inset back. The rear row
                // uses the usable depth of the shelves rather than the outer cabinet depth.
                let front_offset = Dim::constant(37.);
                let row_spacing = clear_d.minus(&Dim::constant(74.));
                let yy = y.plus(&front_offset);
                // Keep the grid centred if the cabinet height is subsequently edited.
                let zz = inner_z.plus(&clear_h.minus(&Dim::constant(32. * steps as f64)).div(2));
                // One seed and a rectangular feature pattern per face: the engine applies
                // the copied cutters as a batch, instead of rebuilding after every hole.
                let seed = format!("{n} · {} · {}", tr("wood.system32"), face + 1);
                batch.push((
                    "solid.cylinder".into(),
                    json!({
                        "base":[base.e,yy.e,zz.e], "axis":dir, "diameter":"5 mm",
                        "height":mm(depth+0.01), "operation":"cut", "targets":[n], "name":seed
                    }),
                ));
                batch.push((
                    "solid.pattern.rectangular".into(),
                    json!({
                        "features":[seed], "dir1":[0,0,1], "count1":steps+1, "spacing1":"32 mm",
                        "dir2":[0,1,0], "count2":2, "spacing2":row_spacing.e,
                        "name":format!("{seed} · {}", tr("wood.grid"))
                    }),
                ));
            }
        }
    }
    let state = app.session.model.state();
    if batch.iter().filter_map(|(_, p)| p["body_name"].as_str()).any(|n| state.body(n).is_some()) {
        return Err(tr("wood.duplicate").into());
    }
    Ok(batch)
}

/// The same recipe is evaluated on a scratch session by the ordinary preview engine.
pub(crate) fn preview_commands(app: &SolveApp) -> Option<Result<Batch, String>> {
    let f = app.ui.wood_form.as_ref()?;
    (f.tool == Cabinet && ready(app) && app.ui.woodworking && app.ui.tab == "wood.furniture").then(|| cabinet_commands(app, f))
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
                    assert!((bounds[2].size().x - if bottom == 0 { 600. } else { 564. }).abs() < 1e-6);
                    assert!((bounds[3].size().x - if top == 0 { 600. } else { 564. }).abs() < 1e-6);
                    assert!((bounds[4].size().x - if back == 0 { 600. } else { 564. }).abs() < 1e-6);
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
    fn cabinet_system32_keeps_blind_holes_on_the_correct_faces() {
        let (app, mut form) = cabinet_form();
        form.size[2] = "164".into();
        form.shelves = "0".into();
        form.cabinet.dividers = "1".into();
        let before = app.session.preview(&cabinet_commands(&app, &form).unwrap()).unwrap().after;
        form.cabinet.system32 = true;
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
