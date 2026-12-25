//! The Fire button (issue 102, slice B): hold it for a low-power beam to focus or aim. The device layer
//! (`Link::fire_on`) keeps the hard limits (laser mode, idle only, 5 % cap, 10 s); this file decides when the button is held.
//!
//! The button only reports that it is held this frame. [`end_frame`] sends the off when it stops being reported, so a
//! collapsed section, a closed panel, a lost focus or a dialog all count as letting go.
//!
//! Not offered where the link has no worker thread (the browser): a hidden tab stops drawing frames, and there the
//! frames are what would switch the laser off.

use crate::i18n::tr;
use crate::{LaserFoundryApp, trf};
use laserfoundry_device::{FIRE_DEFAULT_PERCENT, FIRE_MAX_PERCENT, Link, MachineState};

const KEY_PREFIX: &str = "fire:";
/// The smallest power the setting offers.
const MIN_PERCENT: f64 = 0.1;

/// What is remembered about Fire for one machine.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Saved {
    pub enabled: bool,
    /// The one-time safety confirmation has been accepted.
    pub confirmed: bool,
    pub percent: f64,
}

#[derive(Default)]
pub(crate) struct Fire {
    pub saved: Saved,
    /// The machine `saved` belongs to.
    loaded_for: Option<String>,
    /// A press started Fire and it has not been let go since.
    pub held: bool,
    /// The button was held during the frame being drawn.
    pressed: bool,
    /// Where the button was drawn, so tests can press it.
    #[cfg(test)]
    button: Option<egui::Rect>,
}

impl Default for Saved {
    fn default() -> Self {
        Saved { enabled: false, confirmed: false, percent: FIRE_DEFAULT_PERCENT }
    }
}

impl Saved {
    fn to_text(self) -> String {
        format!("enabled={} confirmed={} percent={}", u8::from(self.enabled), u8::from(self.confirmed), self.percent)
    }

    /// Reads saved text; anything unreadable or out of range falls back to the safe default for that field.
    pub(crate) fn parse(text: &str) -> Saved {
        let mut saved = Saved::default();
        for part in text.split_whitespace().take(8) {
            match part.split_once('=') {
                Some(("enabled", v)) => saved.enabled = v == "1",
                Some(("confirmed", v)) => saved.confirmed = v == "1",
                Some(("percent", v)) => {
                    if let Some(p) = v.parse().ok().filter(|p| (MIN_PERCENT..=FIRE_MAX_PERCENT).contains(p)) {
                        saved.percent = p;
                    }
                }
                _ => {}
            }
        }
        saved
    }
}

/// Loads what was saved for the current machine when the machine changes.
pub(crate) fn load(app: &mut LaserFoundryApp) {
    let name = &app.session.doc.machine.name;
    if app.fire.loaded_for.as_deref() == Some(name.as_str()) {
        return;
    }
    let name = name.clone();
    app.fire.saved = app.platform.storage_get(&format!("{KEY_PREFIX}{name}")).map(|t| Saved::parse(&t)).unwrap_or_default();
    app.fire.loaded_for = Some(name);
}

fn store(app: &mut LaserFoundryApp) {
    let Some(name) = &app.fire.loaded_for else { return };
    app.platform.storage_set(&format!("{KEY_PREFIX}{name}"), &app.fire.saved.to_text());
}

/// The machine was saved under a name: its Fire settings go with it, unless that name already has its own.
pub(crate) fn renamed(app: &mut LaserFoundryApp) {
    let name = app.session.doc.machine.name.clone();
    if app.platform.storage_get(&format!("{KEY_PREFIX}{name}")).is_some() {
        app.fire.loaded_for = None;
        load(app);
    } else {
        app.fire.loaded_for = Some(name);
        store(app);
    }
}

/// The opt-in and the power, shown in machine setup.
pub(crate) fn settings(app: &mut LaserFoundryApp, ui: &mut egui::Ui) {
    load(app);
    let before = app.fire.saved;
    ui.checkbox(&mut app.fire.saved.enabled, tr("Enable Fire button"))
        .on_hover_text(tr("Adds a hold-to-fire button under Move that turns the laser on at low power, for focusing and aiming"));
    if app.fire.saved.enabled {
        ui.horizontal(|ui| {
            ui.label(tr("Fire power"));
            ui.add(egui::DragValue::new(&mut app.fire.saved.percent).range(MIN_PERCENT..=FIRE_MAX_PERCENT).speed(0.1).suffix(" %"));
        });
    }
    if app.fire.saved != before {
        store(app);
    }
}

/// The Fire button and the Stop beside it; nothing unless the user has enabled Fire.
pub(crate) fn section(app: &mut LaserFoundryApp, ui: &mut egui::Ui) {
    load(app);
    if !app.fire.saved.enabled {
        return;
    }
    ui.separator();
    if app.platform.inline_link() {
        ui.weak(tr("Fire is not available in the browser."));
        return;
    }
    if !app.fire.saved.confirmed {
        ui.colored_label(
            app.tokens.error,
            tr("Before using Fire: wear eye protection made for your laser, close the lid or enclosure, and keep anything flammable out from under the head."),
        );
        if ui.button(tr("I understand")).clicked() {
            app.fire.saved.confirmed = true;
            store(app);
        }
        return;
    }
    let idle = app.snap.as_ref().and_then(|s| s.status.as_ref()).is_some_and(|s| s.state == MachineState::Idle);
    let ready = app.link.is_some() && idle && !app.job_active();
    ui.horizontal(|ui| {
        let button = egui::Button::new(tr("Fire (hold)")).sense(egui::Sense::click_and_drag());
        let resp = ui.add_enabled(ready, button);
        #[cfg(test)]
        {
            app.fire.button = Some(resp.rect);
        }
        let down = resp.is_pointer_button_down_on() && resp.contains_pointer() && ui.input(|i| i.pointer.primary_down());
        // Only a fresh press starts it: a button still down after a lost focus does not fire again.
        if down && !app.fire.held && ui.input(|i| i.focused && i.pointer.primary_pressed()) {
            app.fire.held = true;
            let percent = app.fire.saved.percent;
            app.link_do(|l| l.fire_on(percent));
        }
        app.fire.pressed = down && app.fire.held;
        if ui.button(tr("Stop")).on_hover_text(tr("Soft reset: stops motion and turns the laser off")).clicked() {
            app.link_do(Link::stop);
        }
    });
    ui.weak(trf!("{percent} % power, off after 10 seconds. Not verified on real hardware yet.", percent = app.fire.saved.percent));
}

/// Esc while firing stops the machine. Called before anything else can take the key.
pub(crate) fn begin_frame(app: &mut LaserFoundryApp, ctx: &egui::Context) {
    if app.fire.held && ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        app.link_do(Link::stop);
    }
}

/// Switches the laser off once the button is no longer held. Called after everything has been drawn.
pub(crate) fn end_frame(app: &mut LaserFoundryApp, ctx: &egui::Context) {
    let pressed = std::mem::take(&mut app.fire.pressed) && ctx.input(|i| i.focused) && !app.has_modal();
    if !app.fire.held {
        return;
    }
    if pressed {
        ctx.request_repaint();
        return;
    }
    app.fire.held = false;
    if app.link.is_some() {
        app.link_do(Link::fire_off);
    }
}

#[cfg(test)]
mod tests;
