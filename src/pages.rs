// Shared interface of the settings page modules (DALI, buttons, functions,
// tools). A module shows summary cards on a dashboard tab and, when one is
// opened, its own full page(s). Changes are sent as jobs (flows.rs) with an
// edited copy of the detector data; the dashboard runs them and reports back.

use crate::detector::{Model, Tab};
use crate::flows::Flow;
use crate::graphics::Icon;
use crate::sensor::SensorData;
use eframe::egui;

/// What a page module may see and do for the open detector.
pub struct PageCtx<'a> {
    pub model: &'a Model,
    /// Detector name as stored on the detector.
    pub name: &'a str,
    /// Last confirmed state of the detector (after the last finished job).
    pub data: &'a SensorData,
    /// A job is running: (op tag, text, 0..1). Pages should not start another.
    pub busy: Option<(&'a str, &'a str, f32)>,
    /// Jobs that finished since the last frame: (op tag, Ok or error text).
    pub done: &'a [(String, Result<(), String>)],
    /// Queue a job: (op tag, flow, data the flow starts from / uploads).
    pub jobs: &'a mut Vec<(String, Flow, SensorData)>,
    /// Short message under the header (text, success).
    pub toast: &'a mut Option<(String, bool)>,
    /// Set to close the detector (the "X").
    pub close: &'a mut bool,
    /// Cloud login present (templates are shown only then in the original).
    pub logged_in: bool,
    /// Demo detector (simulated answers).
    pub demo: bool,
    /// Requests to the rest of the app (open a manual, the firmware page …).
    pub app: &'a mut Vec<AppRequest>,
    pub now: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub enum AppRequest {
    /// Open the technical manual of this article number.
    Manual(String),
    /// Open the firmware update page.
    Firmware,
    /// Open the cloud page.
    Cloud,
    /// Show the live walk-test view of the dashboard.
    WalkView,
}

impl PageCtx<'_> {
    pub fn job(&mut self, op: &str, flow: Flow, data: SensorData) {
        self.jobs.push((op.to_string(), flow, data));
    }
    /// The job `op` finished in this frame: Some(Ok) / Some(Err).
    pub fn finished(&self, op: &str) -> Option<Result<(), String>> {
        self.done.iter().find(|(o, _)| o == op).map(|(_, r)| r.clone())
    }
    pub fn is_busy(&self) -> bool {
        self.busy.is_some()
    }
}

/// One summary card on a dashboard tab.
pub struct Card {
    pub icon: Icon,
    pub title: String,
    pub lines: Vec<String>,
    /// Passed back to `Pages::open`.
    pub key: String,
}

pub trait Pages {
    /// Cards this module adds to `tab` for the open detector.
    fn cards(&self, tab: Tab, c: &PageCtx) -> Vec<Card>;
    /// Open the page behind a card.
    fn open(&mut self, key: &str, c: &mut PageCtx);
    /// A page of this module is open (it then owns the whole content area).
    fn is_open(&self) -> bool;
    /// Draw the open page.
    fn ui(&mut self, ui: &mut egui::Ui, c: &mut PageCtx);
    /// Forget everything (another detector was opened).
    fn reset(&mut self);
}
