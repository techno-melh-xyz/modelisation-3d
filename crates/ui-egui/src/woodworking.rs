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
                    input(ui, "wood.thick", &mut self.thick);
                    ui_kit::text_row(ui, tr("wood.shelves"), &mut self.shelves, "0 – 12");
                    ui.checkbox(&mut self.door, tr("wood.door"));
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

pub(crate) fn show(app: &mut SolveApp, ctx: &egui::Context) {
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
    }
    let (closed, action) = win.show(ctx, true, |ui| {
        f.fields(ui);
        if matches!(f.tool, Parts | Dowel | Tenon | Knob | Handle) {
            ui.label(tr("wood.select"));
            let state = app.session.world_state();
            if state.bodies.is_empty() {
                ui.label(tr("wood.empty"));
            }
            egui::ScrollArea::vertical().max_height(ui_kit::row_height() * 7.).show(ui, |ui| {
                for b in &state.bodies {
                    let mut on = check.contains(&b.name);
                    if ui.checkbox(&mut on, &b.name).changed() {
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
            if ui.button(tr("wood.copy")).clicked() {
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
        return;
    }
    if action == ui_kit::Action::Ok && !list {
        match apply(app, &f) {
            Ok(()) => return,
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
        Panel | Cabinet | Bookcase => furniture(app, f, &mut batch)?,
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
