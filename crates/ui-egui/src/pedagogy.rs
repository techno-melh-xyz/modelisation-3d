//! Session-wide teaching profiles. They change ribbon visibility, never engine permissions.
use crate::workspace::{PedagogicalLevel, SECTIONS, SPECIALTY_TABS, TABS};
use serde::Deserialize;

const BUILTIN: &str = include_str!("solidcraft_defaults.json");
/// Only the dedicated preview workflow sets this build-time option.
pub const TEST_BUILD: bool = option_env!("SOLIDCRAFT_TEST_BUILD").is_some();
pub(crate) const ADMIN: &str = if TEST_BUILD {
    "https://enseignement.techno-melh.xyz/local/appaccess/solidcraft_test_manage.php"
} else {
    "https://enseignement.techno-melh.xyz/local/appaccess/solidcraft_manage.php"
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Profile {
    pub full: bool,
    pub xy: bool,
    model: Vec<String>,
    sketch: Vec<String>,
    pub tabs: Vec<String>,
}

impl Profile {
    pub fn allows(&self, tab: &str, id: &str) -> bool {
        if self.full || matches!(id, "sketch.create" | "sketch.finish" | "sketch.cancel" | "component.finish_edit") {
            return true;
        }
        match tab {
            "MODEL" => self.model.iter().any(|c| c == id),
            "SKETCH" => self.sketch.iter().any(|c| c == id),
            _ => self.tabs.iter().any(|t| t == tab),
        }
    }

    fn valid(&self) -> bool {
        let known = |tab: &str, ids: &[String]| {
            ids.iter().enumerate().all(|(i, id)| {
                !ids[..i].contains(id) && SECTIONS.iter().any(|s| s.tab == tab && s.ids.contains(&id.as_str()))
            })
        };
        (self.full || !self.sketch.is_empty())
            && known("MODEL", &self.model)
            && known("SKETCH", &self.sketch)
            && self.tabs.iter().enumerate().all(|(i, tab)| {
                tab != "MODEL"
                    && !self.tabs[..i].contains(tab)
                    && (TABS.contains(&tab.as_str()) || SPECIALTY_TABS.iter().any(|s| s.tab == tab.as_str()))
            })
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Profiles {
    revision: u64,
    levels: [Profile; 4],
}

impl Profiles {
    fn parse(text: &str) -> Option<Self> {
        if text.len() > 32768 {
            return None;
        }
        let data: Self = serde_json::from_str(text).ok()?;
        data.levels.iter().all(Profile::valid).then_some(data)
    }
}

#[derive(Default, PartialEq, Eq)]
enum Status {
    #[default]
    Local,
    Loading,
    Loaded,
    Failed,
}

pub struct Teaching {
    profiles: Profiles,
    pub(crate) level: PedagogicalLevel,
    pub(crate) refresh: bool,
    status: Status,
}

impl Default for Teaching {
    fn default() -> Self {
        // Keep the normal ribbon usable even if an embedded profile is accidentally malformed.
        let profiles = Profiles::parse(BUILTIN).unwrap_or_else(|| Profiles {
            revision: 0,
            levels: std::array::from_fn(|_| Profile { full: true, xy: false, model: vec![], sketch: vec![], tabs: vec![] }),
        });
        Self { profiles, level: PedagogicalLevel::default(), refresh: false, status: Status::Local }
    }
}

impl Teaching {
    pub(crate) fn profile(&self) -> &Profile {
        &self.profiles.levels[self.level as usize]
    }

    pub(crate) fn status(&self) -> &'static str {
        match self.status {
            Status::Local => "teaching.local",
            Status::Loading => "teaching.loading",
            Status::Loaded => "teaching.loaded",
            Status::Failed => "teaching.failed",
        }
    }

    pub fn take_refresh(&mut self) -> bool {
        std::mem::take(&mut self.refresh)
    }

    pub fn loading(&mut self) {
        self.status = Status::Loading;
    }

    /// Reject a malformed, partial or stale response as a unit. Retain the last good ribbon.
    pub fn receive(&mut self, data: Option<&str>) {
        if let Some(profiles) = data.and_then(Profiles::parse).filter(|p| p.revision >= self.profiles.revision) {
            self.profiles = profiles;
            self.status = Status::Loaded;
        } else {
            self.status = Status::Failed;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn teaching_profiles_validate_and_keep_last_good_revision() {
        let mut teaching = Teaching::default();
        assert!(teaching.profile().full);
        teaching.level = PedagogicalLevel::Beginner;
        let mut data: serde_json::Value = serde_json::from_str(BUILTIN).unwrap();
        data["revision"] = 1.into();
        data["levels"][0]["model"] = serde_json::json!(["solid.hole"]);
        data["levels"][0]["xy"] = false.into();
        teaching.receive(Some(&data.to_string()));
        assert!(teaching.status == Status::Loaded);
        assert!(teaching.profile().allows("MODEL", "solid.hole"));
        assert!(!teaching.profile().allows("MODEL", "solid.extrude"));
        assert!(!teaching.profile().xy);
        assert!(teaching.profile().allows("SKETCH", "sketch.finish"));
        assert!(teaching.profile().allows("SKETCH", "sketch.cancel"));
        data["levels"][0]["model"] = serde_json::json!(["unknown"]);
        let unknown = data.to_string();
        for invalid in [Some(unknown.as_str()), Some(BUILTIN), None, Some("{}")] {
            teaching.receive(invalid);
            assert!(teaching.status == Status::Failed);
            assert!(teaching.profile().allows("MODEL", "solid.hole"));
        }
    }
}
