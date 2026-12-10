//! Session history contains settings and original atom memberships, never trajectory-frame arrays.
use crate::{
    app::App,
    materials::Library,
    scene_selection,
    trajectory::{Frame, Trajectory},
    visualization_state::{SavedState, Source},
};
use anyhow::{Context, Result, ensure};
use ratatui::layout::Rect;
use serde_json::{Value, json};
use std::{
    collections::{HashSet, VecDeque},
    sync::Arc,
};

const LIMIT: usize = 50;
const BUDGET: usize = 128 * 1024 * 1024;
#[derive(Clone, Default, PartialEq, Eq)]
pub struct Environment {
    pub mouse: bool,
    pub layout: crate::keybindings::KeyboardLayout,
    pub keys: std::collections::BTreeMap<String, String>,
    pub wildcards: bool,
    pub backups: crate::backup::Settings,
    pub record_pixels: bool,
    pub quality: crate::render::quality::Quality,
    pub directory: Option<std::path::PathBuf>,
}
impl Environment {
    pub fn capture(
        mouse: bool,
        keys: &crate::keybindings::KeyBindings,
        layout: crate::keybindings::KeyboardLayout,
        backups: crate::backup::Settings,
        style: crate::exports::Style,
        quality: crate::render::quality::Quality,
        directory: Option<std::path::PathBuf>,
    ) -> Self {
        Self {
            mouse,
            layout,
            keys: keys.overrides(layout),
            wildcards: crate::fuzzy::wildcards(),
            backups,
            record_pixels: style == crate::exports::Style::Pixels,
            quality,
            directory,
        }
    }
}
#[derive(Clone)]
struct Snapshot {
    saved: SavedState,
    metadata_bytes: usize,
    reader_bytes: usize,
    environment: Environment,
    hide_text: bool,
    playing: bool,
    seek: u64,
    revision: u64,
}
#[derive(Clone)]
struct Entry {
    before: Snapshot,
    after: Snapshot,
    label: String,
    frame_change: bool,
    camera_change: bool,
}
struct Pending {
    before: Snapshot,
    label: String,
    camera: bool,
    gesture: bool,
    after_membership: Option<Arc<Value>>,
}
struct Restore {
    entry: Entry,
    redo: bool,
    target: Snapshot,
    membership: bool,
}
#[derive(Default)]
pub struct History {
    pub environment: Environment,
    restored_environment: Option<Environment>,
    past: VecDeque<Entry>,
    future: Vec<Entry>,
    pending: Option<Pending>,
    restore: Option<Restore>,
    source: Option<(
        std::path::PathBuf,
        Option<std::path::PathBuf>,
        Vec<std::path::PathBuf>,
    )>,
    revision: u64,
    next_revision: u64,
    pub message: String,
    notice_until: Option<std::time::Instant>,
    pub error: Option<String>,
}
impl History {
    pub fn take_environment(&mut self) -> Option<Environment> {
        self.restored_environment.take()
    }
    pub fn busy(&self) -> bool {
        self.restore.is_some()
    }
    pub fn poll_notice(&mut self) -> bool {
        if self
            .notice_until
            .is_some_and(|at| std::time::Instant::now() >= at)
        {
            self.notice_until = None;
            return true;
        }
        false
    }
    pub fn render_notice(&self, frame: &mut ratatui::Frame, area: Rect, hide: bool) {
        if hide || self.notice_until.is_none() || area.height == 0 {
            return;
        }
        frame.render_widget(
            ratatui::widgets::Paragraph::new(self.message.clone()).style(
                ratatui::style::Style::default()
                    .fg(ratatui::style::Color::White)
                    .bg(ratatui::style::Color::Rgb(18, 18, 18)),
            ),
            Rect::new(area.x, area.y, area.width, 1),
        );
    }
    fn notice(&mut self, message: String) {
        self.message = message;
        self.notice_until = Some(std::time::Instant::now() + std::time::Duration::from_secs(3));
    }
    pub fn status(&self) -> Value {
        json!({"undo":self.past.len(),"redo":self.future.len(),"limit":LIMIT,"memory_budget_bytes":BUDGET,"undo_actions":self.past.iter().rev().map(|e|&e.label).collect::<Vec<_>>(),"redo_actions":self.future.iter().rev().map(|e|&e.label).collect::<Vec<_>>()})
    }
    fn capture(
        &mut self,
        app: &App,
        library: &Library,
        reader: Option<&Trajectory>,
        source: &Source,
        viewport: Rect,
    ) -> Snapshot {
        let key = (
            source.topology.clone(),
            source.trajectory.clone(),
            source.additional_trajectories.clone(),
        );
        if self.source.as_ref() != Some(&key) {
            self.clear();
            self.source = Some(key);
        }
        let mut saved = SavedState::capture_history(app, library, reader, source, viewport);
        // A view-only snapshot never uses this placeholder for a worker restore.
        if reader.is_some() {
            saved.reader = Some(Arc::new(Value::Null));
        }
        let metadata_bytes = json_size(&saved.history_key(true, true));
        Snapshot {
            saved,
            metadata_bytes,
            reader_bytes: 0,
            environment: self.environment.clone(),
            hide_text: app.hide_text,
            playing: reader.is_some_and(|r| r.playing),
            seek: reader.map_or(0, |r| r.manual_seek_revision),
            revision: self.revision,
        }
    }
    pub fn clear(&mut self) {
        self.past.clear();
        self.future.clear();
        self.pending = None;
        self.restore = None;
        self.error = None;
        self.restored_environment = None;
        self.message.clear();
        self.notice_until = None;
        self.revision = 0;
    }
    #[allow(clippy::too_many_arguments)]
    pub fn begin(
        &mut self,
        app: &App,
        library: &Library,
        reader: Option<&Trajectory>,
        source: &Source,
        viewport: Rect,
        label: &str,
        camera: bool,
        gesture: bool,
    ) {
        if self.busy() {
            return;
        }
        if let Some(p) = &mut self.pending {
            p.camera |= camera;
            p.gesture |= gesture;
            return;
        }
        let before = self.capture(app, library, reader, source, viewport);
        self.pending = Some(Pending {
            before,
            label: label.into(),
            camera,
            gesture,
            after_membership: None,
        });
    }
    pub fn release_gesture(&mut self) {
        if let Some(p) = &mut self.pending {
            p.gesture = false;
        }
    }
    pub fn finish(
        &mut self,
        app: &App,
        library: &Library,
        reader: Option<&Trajectory>,
        source: &Source,
        viewport: Rect,
        blocked: bool,
    ) {
        if self.busy() || self.pending.is_none() {
            return;
        }
        if self.pending.as_ref().is_some_and(|p| p.gesture) {
            return;
        }
        let mut after = self.capture(app, library, reader, source, viewport);
        let Some(mut p) = self.pending.take() else {
            return;
        };
        let frame_change = (p.before.seek != after.seek
            && p.before.saved.playback.as_ref().map(|s| s.frame)
                != after.saved.playback.as_ref().map(|s| s.frame))
            || p.before.saved.playback.as_ref().map(|s| s.aligned)
                != after.saved.playback.as_ref().map(|s| s.aligned);
        let angles = p.camera
            || !p.before.saved.camera.is_auto_rotating()
            || !after.saved.camera.is_auto_rotating();
        let changed = p.before.environment != after.environment
            || p.before.revision != after.revision
            || p.before.hide_text != after.hide_text
            || p.before.playing != after.playing
            || p.before.saved.history_key(angles, frame_change)
                != after.saved.history_key(angles, frame_change);
        if p.gesture
            || (p.before.seek != after.seek
                && reader.is_some_and(|r| r.frame != r.target || r.is_busy()))
            || blocked
            || (changed && reader.is_some_and(Trajectory::is_busy))
        {
            self.pending = Some(p);
            return;
        }
        if !changed {
            return;
        }
        if let Some(state) = p.after_membership.take() {
            after.reader_bytes = json_size(&state);
            after.saved.reader = Some(state);
        }
        self.future.clear();
        self.past.push_back(Entry {
            before: p.before,
            after,
            label: p.label,
            frame_change,
            camera_change: p.camera,
        });
        while self.past.len() > LIMIT || self.memory() > BUDGET {
            if self.past.pop_front().is_none() {
                break;
            }
        }
    }
    fn memory(&self) -> usize {
        let mut seen = HashSet::new();
        let mut bytes = 0;
        for entry in self.past.iter().chain(self.future.iter()) {
            for s in [&entry.before, &entry.after] {
                bytes += s.metadata_bytes;
                for field in s.saved.calculated_memory() {
                    if seen.insert(Arc::as_ptr(field) as usize) {
                        bytes += field.bytes();
                    }
                }
                if let Some(state) = &s.saved.reader
                    && seen.insert(Arc::as_ptr(state) as usize)
                {
                    bytes += s.reader_bytes;
                }
            }
        }
        bytes
    }
    pub fn observe_membership(
        &mut self,
        app: &App,
        library: &Library,
        reader: &Trajectory,
        source: &Source,
        viewport: Rect,
        frame: &Frame,
    ) {
        if self.busy() {
            return;
        }
        if let Some(error) = &frame.history_error {
            self.clear();
            self.notice(format!("Undo history reset: {error}"));
            return;
        }
        if let (Some(before), Some(after)) = (&frame.history_before, &frame.history_after) {
            self.begin(
                app,
                library,
                Some(reader),
                source,
                viewport,
                "selection or layers",
                false,
                false,
            );
            if let Some(p) = &mut self.pending {
                // A grouped action can contain several selection transactions.
                // Retain the first membership, then update only its final state.
                if p.before.reader_bytes == 0 {
                    p.before
                        .saved
                        .attach_history_reader(reader, Arc::clone(before));
                    p.before.reader_bytes = json_size(before);
                }
                p.after_membership = Some(Arc::clone(after));
                self.next_revision = self.next_revision.saturating_add(1);
                self.revision = self.next_revision;
            }
        }
    }
    pub fn request(
        &mut self,
        redo: bool,
        app: &mut App,
        library: &mut Library,
        reader: &mut Option<Trajectory>,
    ) -> Result<()> {
        ensure!(!self.busy(), "An undo/redo is already loading");
        ensure!(
            reader.as_ref().is_none_or(|r| !r.is_busy()),
            "Wait for the current selection/frame to finish"
        );
        self.pending = None;
        self.error = None;
        let entry = if redo {
            self.future.last()
        } else {
            self.past.back()
        }
        .cloned()
        .with_context(|| {
            if redo {
                "Nothing to redo"
            } else {
                "Nothing to undo"
            }
        })?;
        let mut target = if redo {
            entry.after.clone()
        } else {
            entry.before.clone()
        };
        let membership = target.revision != self.revision;
        if !entry.camera_change && !entry.frame_change && !membership {
            target.saved.keep_continuous_camera(app);
        }

        if membership {
            let r = reader.as_mut().context("Selection reader is unavailable")?;
            let state = target
                .saved
                .reader
                .clone()
                .filter(|v| !v.is_null())
                .context("Exact atom membership was not recorded")?;
            let playback = target
                .saved
                .playback
                .as_ref()
                .context("Saved frame is unavailable")?;
            r.restore_state(state, false, playback.frame, playback.aligned)?;
            self.restore = Some(Restore {
                entry,
                redo,
                target,
                membership: true,
            });
        } else if entry.frame_change && reader.is_some() {
            let r = reader.as_mut().unwrap();
            let playback = target
                .saved
                .playback
                .as_ref()
                .context("Saved frame is unavailable")?;
            r.aligned = playback.aligned;
            r.seek(playback.frame);
            self.restore = Some(Restore {
                entry,
                redo,
                target,
                membership: false,
            });
        } else {
            target
                .saved
                .apply_history_visual(app, library, reader.as_mut())?;
            app.hide_text = target.hide_text;
            if let Some(r) = reader {
                r.playing = target.playing;
            }
            self.commit_restore(entry, redo, target.revision, target.environment);
        }
        Ok(())
    }
    fn commit_restore(
        &mut self,
        entry: Entry,
        redo: bool,
        revision: u64,
        environment: Environment,
    ) {
        if environment != self.environment {
            self.restored_environment = Some(environment.clone());
            self.environment = environment;
        }

        self.revision = revision;
        self.notice(format!(
            "{} {}",
            if redo { "Redid" } else { "Undid" },
            entry.label
        ));
        if redo {
            self.future.pop();
            self.past.push_back(entry);
        } else {
            self.past.pop_back();
            self.future.push(entry);
        }
    }
    pub fn on_frame(
        &mut self,
        app: &mut App,
        library: &mut Library,
        reader: &mut Trajectory,
        selections: &mut scene_selection::Controller,
        frame: &mut Frame,
    ) -> Result<bool> {
        let Some(restore) = self.restore.take() else {
            return Ok(false);
        };
        let expected = restore.target.saved.playback.as_ref().map(|p| p.frame);
        if expected != Some(frame.frame) || (restore.membership && !frame.restored_state) {
            self.restore = Some(restore);
            return Ok(false);
        }
        let result = if restore.membership {
            restore
                .target
                .saved
                .apply_history_frame(app, library, reader, frame)
        } else {
            selections.apply(app, reader, frame).and_then(|()| {
                restore
                    .target
                    .saved
                    .apply_history_visual(app, library, Some(reader))
            })
        };
        if let Err(error) = result {
            self.error = Some(format!("Undo/redo failed: {error:#}"));
            return Err(error);
        }
        app.hide_text = restore.target.hide_text;
        reader.playing = restore.target.playing;
        self.commit_restore(
            restore.entry,
            restore.redo,
            restore.target.revision,
            restore.target.environment,
        );
        Ok(true)
    }
    pub fn poll_error(&mut self, reader: Option<&Trajectory>) {
        if self.restore.is_some()
            && let Some(error) = reader.and_then(|r| r.error.as_ref())
        {
            self.restore = None;
            self.error = Some(format!("Undo/redo failed: {error}"));
        }
    }
}
fn json_size(value: &Value) -> usize {
    match value {
        Value::Array(v) => 48 + v.iter().map(json_size).sum::<usize>(),
        Value::Object(v) => {
            64 + v
                .iter()
                .map(|(k, v)| 64 + k.len() + json_size(v))
                .sum::<usize>()
        }
        Value::String(s) => 48 + s.len(),
        _ => 48,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn scene() -> (App, Library, Source) {
        let source = Source::new("examples/1UBQ.pdb", None).unwrap();
        let app = App::new(
            crate::parser::pdb::load_structure("examples/1UBQ.pdb").unwrap(),
            crate::app::AppConfig {
                analysis_box: None,
                render_mode: crate::app::RenderMode::Braille,
                viz_mode: crate::app::VizMode::Cartoon,
                user_explicit_mode: true,
                color_override: None,
                residue_colors: Default::default(),
            },
            100,
            40,
            ratatui_image::picker::Picker::halfblocks(),
            false,
        );
        (app, Library::default(), source)
    }
    fn begin(h: &mut History, a: &App, l: &Library, s: &Source, camera: bool, gesture: bool) {
        h.begin(
            a,
            l,
            None,
            s,
            Rect::new(0, 0, 100, 35),
            "test change",
            camera,
            gesture,
        );
    }
    fn finish(h: &mut History, a: &App, l: &Library, s: &Source) {
        h.finish(a, l, None, s, Rect::new(0, 0, 100, 35), false);
    }
    #[test]
    fn asynchronous_changes_keep_their_checkpoint_until_completion() {
        let (mut app, lib, source) = scene();
        let mut h = History::default();
        begin(&mut h, &app, &lib, &source, false, false);
        h.finish(&app, &lib, None, &source, Rect::new(0, 0, 100, 35), true);
        assert!(h.pending.is_some());
        assert!(h.past.is_empty());
        app.hide_text = true;
        finish(&mut h, &app, &lib, &source);
        assert_eq!(h.past.len(), 1);
    }
    #[test]
    fn drag_coalesces_and_new_action_invalidates_redo() {
        let (mut app, mut lib, source) = scene();
        let mut h = History::default();
        let start = app.camera.zoom;
        begin(&mut h, &app, &lib, &source, true, true);
        for _ in 0..4 {
            app.camera.zoom *= 1.1;
            finish(&mut h, &app, &lib, &source);
            assert!(h.past.is_empty());
        }
        h.release_gesture();
        finish(&mut h, &app, &lib, &source);
        assert_eq!(h.past.len(), 1);
        h.request(false, &mut app, &mut lib, &mut None).unwrap();
        assert_eq!(app.camera.zoom, start);
        assert_eq!(h.future.len(), 1);
        h.request(true, &mut app, &mut lib, &mut None).unwrap();
        assert!((app.camera.zoom - start * 1.1_f64.powi(4)).abs() < 1e-8);
        h.request(false, &mut app, &mut lib, &mut None).unwrap();
        begin(&mut h, &app, &lib, &source, false, false);
        app.hide_text = true;
        finish(&mut h, &app, &lib, &source);
        assert!(h.future.is_empty());
    }
    #[test]
    fn automatic_spin_is_not_an_action_or_rewound_by_style_undo() {
        let (mut app, mut lib, source) = scene();
        let mut h = History::default();
        app.camera.auto_rotate = true;
        begin(&mut h, &app, &lib, &source, false, false);
        app.camera.rot_y += 0.3;
        finish(&mut h, &app, &lib, &source);
        assert!(h.past.is_empty());
        let mode = app.viz_mode;
        begin(&mut h, &app, &lib, &source, false, false);
        app.viz_mode = crate::app::VizMode::Surface;
        app.camera.rot_y += 0.3;
        finish(&mut h, &app, &lib, &source);
        assert_eq!(h.past.len(), 1);
        h.request(false, &mut app, &mut lib, &mut None).unwrap();
        assert_eq!(app.viz_mode, mode);
        assert_eq!(app.camera.rot_y, 0.6);
    }
    #[test]
    fn history_is_bounded_and_empty_undo_preserves_the_scene() {
        let (mut app, mut lib, source) = scene();
        let mut h = History::default();
        let start = app.camera.zoom;
        assert!(h.request(false, &mut app, &mut lib, &mut None).is_err());
        assert_eq!(app.camera.zoom, start);
        for _ in 0..55 {
            begin(&mut h, &app, &lib, &source, true, false);
            app.camera.zoom *= 1.01;
            finish(&mut h, &app, &lib, &source);
        }
        assert_eq!(h.past.len(), LIMIT);
        for _ in 0..LIMIT {
            h.request(false, &mut app, &mut lib, &mut None).unwrap();
        }
        assert!((app.camera.zoom - start * 1.01_f64.powi(5)).abs() < 1e-8);
        assert!(h.past.is_empty());
        assert_eq!(h.future.len(), LIMIT);
    }
}
