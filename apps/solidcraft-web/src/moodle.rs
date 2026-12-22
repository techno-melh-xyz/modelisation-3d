//! Read only public ribbon choices. Login, permissions and all writes stay on Moodle.
use solidcraft_ui_egui::SolveApp;
use std::{cell::RefCell, rc::Rc, time::Duration};
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::{JsFuture, spawn_local};

use solidcraft_ui_egui::pedagogy::TEST_BUILD;

const PROFILES: &str = if TEST_BUILD {
    "https://enseignement.techno-melh.xyz/local/appaccess/solidcraft_test_profiles.php"
} else {
    "https://enseignement.techno-melh.xyz/local/appaccess/solidcraft_profiles.php"
};
const ORIGIN: &str = if TEST_BUILD { "https://techno-melh-xyz.github.io" } else { "https://modelisation-3d.techno-melh.fr" };
const TIMEOUT: f64 = 12.0;

#[derive(Default)]
pub(super) struct Reader {
    started: bool,
    focused: bool,
    pending: Option<Pending>,
}

struct Pending {
    result: Rc<RefCell<Option<Option<String>>>>,
    deadline: f64,
}

async fn read() -> Option<String> {
    let window = web_sys::window()?;
    let value = JsFuture::from(window.fetch_with_str(PROFILES)).await.ok()?;
    let response: web_sys::Response = value.dyn_into().ok()?;
    if !response.ok() || response.redirected() {
        return None;
    }
    JsFuture::from(response.text().ok()?).await.ok()?.as_string()
}

impl Reader {
    pub(super) fn tick(&mut self, app: &mut SolveApp, ctx: &egui::Context) {
        let (now, focused) = ctx.input(|i| (i.time, i.focused));
        let refresh = app.teaching.take_refresh();
        let returned = !self.focused && focused;
        self.focused = focused;
        if let Some(request) = &self.pending {
            let result = request.result.borrow_mut().take();
            if result.is_some() || now >= request.deadline {
                self.pending = None;
                app.teaching.receive(result.flatten().as_deref());
                solidcraft_ui_egui::workspace::sync_context(app);
            }
        }
        if self.pending.is_some() || (self.started && !refresh && !returned) {
            return;
        }
        self.started = true;
        // Don't contact the school from another installation or from automated offline tests.
        let allowed = web_sys::window().is_some_and(|window| {
            let location = window.location();
            location.origin().ok().as_deref() == Some(ORIGIN)
                && (!TEST_BUILD || location.pathname().is_ok_and(|path| path.starts_with("/modelisation-3d-test/app/")))
        });
        if !allowed {
            if refresh {
                app.teaching.receive(None);
            }
            return;
        }
        app.teaching.loading();
        let result = Rc::new(RefCell::new(None));
        self.pending = Some(Pending { result: result.clone(), deadline: now + TIMEOUT });
        ctx.request_repaint_after(Duration::from_secs_f64(TIMEOUT));
        let ctx = ctx.clone();
        spawn_local(async move {
            let data = read().await;
            *result.borrow_mut() = Some(data);
            ctx.request_repaint();
        });
    }
}
