//! Bounded, asynchronous viewport recording. Native GIF; optional FFmpeg MP4.
use anyhow::{Context, Result, bail, ensure};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use gif::{Encoder, Frame as GifFrame, Repeat};
use image::RgbImage;
use ratatui::{
    Frame,
    buffer::Buffer,
    layout::Rect,
    style::{Color, Style},
    widgets::{Block, Borders, Clear, Paragraph},
};
use std::{
    borrow::Cow,
    collections::HashMap,
    io::{BufWriter, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
        mpsc::{self, Receiver, SyncSender, TryRecvError, TrySendError},
    },
    time::{Duration, Instant},
};
use tempfile::NamedTempFile;

const CAPTURE_INTERVAL: Duration = Duration::from_millis(33);
const MAX_PIXELS: u64 = 8_388_608;
#[derive(Clone, Copy, PartialEq, Eq)]
struct Cell {
    glyph: char,
    foreground: u8,
    background: u8,
}
enum Source {
    Text {
        cells: Vec<Cell>,
        cols: usize,
        rows: usize,
    },
    Pixels(RgbImage),
}
struct Sample {
    source: Source,
    elapsed: u64,
}
pub struct Clip {
    file: NamedTempFile,
    frames: u64,
}
struct Active {
    tx: SyncSender<Sample>,
    rx: Receiver<Result<Clip>>,
    started: Instant,
    last_capture: Option<Instant>,
    end: Arc<AtomicU64>,
    queued: Arc<AtomicU64>,
    width: u16,
    height: u16,
    dropped: u64,
}
enum State {
    Idle,
    Setup,
    Active(Active),
    Finishing(Receiver<Result<Clip>>),
    // Keep polling the bounded encoder after cancellation so temporary files
    // are reclaimed and shutdown can wait without trapping keyboard input.
    Discarding(Receiver<Result<Clip>>),
    Naming {
        clip: Clip,
        text: String,
        error: String,
        confirm: Option<crate::exports::ReplacePrompt>,
    },
    Saving(Receiver<(Clip, PathBuf, Result<()>)>),
}
pub struct Recorder {
    setup_row: usize,
    completed: bool,
    save_dismissed: bool,
    pub style: crate::exports::Style,
    pub quality: crate::render::quality::Quality,
    directory: Option<PathBuf>,
    state: State,
    pub notice: String,
    last_notice: Instant,
}
impl Default for Recorder {
    fn default() -> Self {
        Self {
            setup_row: 0,
            completed: false,
            save_dismissed: false,
            style: crate::exports::Style::Viewport,
            quality: Default::default(),
            directory: None,
            state: State::Idle,
            notice: String::new(),
            last_notice: Instant::now(),
        }
    }
}
impl Recorder {
    pub fn new(directory: Option<PathBuf>, style: crate::exports::Style) -> Self {
        Self {
            directory,
            style,
            ..Self::default()
        }
    }
    pub fn toggle_style(&mut self) {
        if self.busy() {
            self.notice = "Stop/save the recording before changing its appearance".into();
        } else {
            self.style = self.style.other();
            self.notice = format!("Recording appearance: {}", self.style.label());
        }
    }

    pub fn configuring(&self) -> bool {
        matches!(self.state, State::Setup)
    }
    pub fn finish_for_quit(&mut self) {
        if self.active() {
            self.stop();
        }
        if matches!(self.state, State::Setup | State::Naming { .. }) {
            self.state = State::Idle;
        }
    }
    pub fn modal(&self) -> bool {
        match self.state {
            State::Idle | State::Active(_) | State::Discarding(_) => false,
            State::Saving(_) => !self.save_dismissed,
            _ => true,
        }
    }
    pub fn active(&self) -> bool {
        matches!(self.state, State::Active(_))
    }
    pub fn busy(&self) -> bool {
        !matches!(self.state, State::Idle | State::Setup)
    }
    pub fn due(&self) -> bool {
        match &self.state {
            State::Active(a) => {
                a.queued.load(Ordering::Relaxed) < 2
                    && a.last_capture
                        .is_none_or(|t| t.elapsed() >= CAPTURE_INTERVAL)
            }
            _ => false,
        }
    }
    pub fn toggle(&mut self) {
        if self.active() {
            self.stop();
            return;
        }
        if self.busy() {
            self.save_dismissed = false;
            return;
        }
        self.state = State::Setup;
        self.setup_row = 0;
        self.notice.clear();
    }
    fn start(&mut self, area: Rect) -> Result<()> {
        let width = u32::from(area.width) * 8;
        let height = u32::from(area.height) * 16;
        ensure!(
            width > 0
                && height > 0
                && u64::from(width) * u64::from(height) <= MAX_PIXELS
                && width <= u16::MAX.into()
                && height <= u16::MAX.into(),
            "viewport is too large or empty for recording"
        );
        let file = NamedTempFile::new().context("Create recording temporary file")?;
        let (tx, frames) = mpsc::sync_channel(2);
        let (done, rx) = mpsc::channel();
        let end = Arc::new(AtomicU64::new(0));
        let worker_end = end.clone();
        let queued = Arc::new(AtomicU64::new(0));
        let worker_queued = queued.clone();
        std::thread::spawn(move || {
            let _ = done.send(encode(
                file,
                frames,
                worker_end,
                Some(worker_queued),
                width as u16,
                height as u16,
            ));
        });
        self.state = State::Active(Active {
            tx,
            rx,
            started: Instant::now(),
            last_capture: None,
            end,
            queued,
            width: width as u16,
            height: height as u16,
            dropped: 0,
        });
        Ok(())
    }
    pub fn capture(
        &mut self,
        cells: Option<&Buffer>,
        pixels: Option<&RgbImage>,
        background: Option<[u8; 3]>,
    ) {
        if !self.due() {
            return;
        }
        let State::Active(a) = &mut self.state else {
            return;
        };
        let now = Instant::now();
        let source = if let Some(image) = pixels {
            Source::Pixels(image.clone())
        } else if let Some(buffer) = cells {
            let bg = background
                .map(|[r, g, b]| index(Color::Rgb(r, g, b), 0))
                .unwrap_or(index(Color::Rgb(16, 24, 32), 0));
            Source::Text {
                cols: usize::from(buffer.area.width),
                rows: usize::from(buffer.area.height),
                cells: buffer
                    .content
                    .iter()
                    .map(|c| Cell {
                        glyph: c.symbol().chars().next().unwrap_or(' '),
                        foreground: index(c.fg, 15),
                        background: index(c.bg, bg),
                    })
                    .collect(),
            }
        } else {
            return;
        };
        let sample = Sample {
            source,
            elapsed: nanos(a.started.elapsed()),
        };
        a.queued.fetch_add(1, Ordering::Relaxed);
        match a.tx.try_send(sample) {
            Ok(()) => {}
            Err(TrySendError::Full(_)) => {
                a.queued.fetch_sub(1, Ordering::Relaxed);
                a.dropped += 1;
            }
            Err(TrySendError::Disconnected(_)) => {
                a.queued.fetch_sub(1, Ordering::Relaxed);
                self.stop();
                return;
            }
        }
        a.last_capture = Some(now);
    }
    pub fn stop(&mut self) {
        if !self.active() {
            return;
        }
        if let State::Active(a) = std::mem::replace(&mut self.state, State::Idle) {
            a.end.store(nanos(a.started.elapsed()), Ordering::Release);
            self.state = State::Finishing(a.rx);
            self.notice = "Finishing recording... Esc: discard".into();
        }
    }
    pub fn cancel(&mut self) {
        if self.active() {
            self.stop();
        }
        self.state = match std::mem::replace(&mut self.state, State::Idle) {
            State::Finishing(rx) | State::Discarding(rx) => {
                self.notice = "Recording discarded; cleaning up in background".into();
                State::Discarding(rx)
            }
            State::Saving(rx) => {
                self.save_dismissed = true;
                self.notice = "Saving recording in background".into();
                State::Saving(rx)
            }
            _ => {
                self.notice = "Recording cancelled".into();
                State::Idle
            }
        };
    }
    pub fn poll(&mut self) -> bool {
        let mut changed = false;
        match &self.state {
            State::Active(a) => {
                // A failed encoder may leave the queue full, so capture() would
                // never discover its disconnected sender. Observe it here too.
                match a.rx.try_recv() {
                    Err(TryRecvError::Empty) => {}
                    result => {
                        self.notice = match result {
                            Ok(Err(error)) => format!("Recording failed: {error:#}"),
                            _ => "Recording encoder stopped unexpectedly".into(),
                        };
                        self.state = State::Idle;
                        return true;
                    }
                }
                if self.last_notice.elapsed() < Duration::from_secs(1) {
                    return false;
                }
                self.notice = format!(
                    "REC {}s {}x{} | {} skipped captures",
                    a.started.elapsed().as_secs(),
                    a.width,
                    a.height,
                    a.dropped
                );
                self.last_notice = Instant::now();
                changed = true;
            }
            State::Finishing(rx) => {
                if let Some(result) = recording_result(rx) {
                    match result {
                        Ok(clip) => {
                            self.notice =
                                format!("Recording ready ({} encoded frames)", clip.frames);
                            self.state = State::Naming {
                                clip,
                                text: String::new(),
                                error: String::new(),
                                confirm: None,
                            };
                        }
                        Err(e) => {
                            self.notice = format!("Recording failed: {e:#}");
                            self.state = State::Idle;
                        }
                    }
                    changed = true;
                }
            }
            State::Saving(rx) => {
                let result = match rx.try_recv() {
                    Ok(result) => result,
                    Err(TryRecvError::Empty) => return false,
                    Err(TryRecvError::Disconnected) => {
                        self.notice = "Recording save worker stopped unexpectedly".into();
                        self.state = State::Idle;
                        return true;
                    }
                };
                let (clip, path, result) = result;
                match result {
                    Ok(()) => {
                        self.completed = true;
                        self.notice = format!("Saved {}", path.display());
                        self.state = State::Idle;
                    }
                    Err(error) => {
                        self.save_dismissed = false;
                        self.notice = "Recording kept; choose another path".into();
                        self.state = State::Naming {
                            clip,
                            text: path.to_string_lossy().into_owned(),
                            error: format!("{error:#}"),
                            confirm: None,
                        };
                    }
                }
                changed = true;
            }
            State::Discarding(rx) if recording_result(rx).is_some() => {
                self.state = State::Idle;
                self.notice = "Recording discarded".into();
                changed = true;
            }
            _ => {}
        }
        changed
    }
    pub fn take_completed(&mut self) -> bool {
        std::mem::take(&mut self.completed)
    }
    pub fn handle(&mut self, key: KeyEvent, area: Rect) -> bool {
        let key = crate::shortcuts::form_key(key);
        if matches!(self.state, State::Finishing(_) | State::Saving(_)) && self.modal() {
            if key.code == KeyCode::Esc {
                self.cancel();
            }
            return true;
        }
        if matches!(self.state, State::Setup) {
            match key.code {
                KeyCode::Esc => self.state = State::Idle,
                KeyCode::Up | KeyCode::Down => self.setup_row = 1 - self.setup_row,
                KeyCode::Left | KeyCode::Right => {
                    if self.setup_row == 0 {
                        self.toggle_style();
                    } else {
                        self.quality = if key.code == KeyCode::Left {
                            self.quality.next().next()
                        } else {
                            self.quality.next()
                        };
                    }
                }
                KeyCode::Char('q') if crate::shortcuts::ctrl(key, 'q') => {
                    self.quality = self.quality.next()
                }
                KeyCode::Char('r') if crate::shortcuts::ctrl(key, 'r') => {
                    if self.setup_row == 0 {
                        self.style = crate::exports::Style::Viewport;
                    } else {
                        self.quality = Default::default();
                    }
                }
                KeyCode::Enter => match self.start(area) {
                    Ok(()) => self.notice = "REC".into(),
                    Err(e) => self.notice = format!("Recording: {e}"),
                },
                _ => {}
            }
            return true;
        }

        let State::Naming {
            clip: _,
            text,
            error,
            confirm,
        } = &mut self.state
        else {
            return false;
        };
        let mut key = key;
        let mut approved = None;
        if let Some(prompt) = confirm.as_mut() {
            match prompt.handle(key) {
                None => return true,
                Some(false) => {
                    *confirm = None;
                    *error = "Existing file kept; recording is still ready to save.".into();
                    return true;
                }
                Some(true) => {
                    approved = Some(prompt.path.clone());
                    *confirm = None;
                    key.code = KeyCode::Enter;
                }
            }
        }
        match key.code {
            KeyCode::Esc => {
                self.state = State::Idle;
                self.notice = "Recording discarded".into();
            }
            KeyCode::Char('u') if crate::shortcuts::ctrl(key, 'u') => text.clear(),
            KeyCode::Backspace => {
                text.pop();
            }
            KeyCode::Enter => {
                let path = match output_path(text, self.directory.as_deref()) {
                    Ok(path) => path,
                    Err(e) => {
                        *error = e.to_string();
                        return true;
                    }
                };
                let replace = approved.as_ref() == Some(&path);
                if path.exists() && !replace {
                    *confirm = Some(crate::exports::ReplacePrompt::new(path));
                    return true;
                }
                if path
                    .extension()
                    .is_some_and(|e| e.eq_ignore_ascii_case("mp4"))
                    && ffmpeg().is_none()
                {
                    *error =
                        "MP4 needs FFmpeg on this machine. Use .gif or set PROTEINVIEW_FFMPEG."
                            .into();
                    return true;
                }
                let State::Naming { clip, .. } = std::mem::replace(&mut self.state, State::Idle)
                else {
                    unreachable!()
                };
                let (tx, rx) = mpsc::channel();
                std::thread::spawn(move || {
                    let result = save(&clip, &path, replace);
                    let _ = tx.send((clip, path, result));
                });
                self.state = State::Saving(rx);
                self.save_dismissed = false;
                self.notice = "Saving recording... Esc: close (save continues)".into();
            }
            KeyCode::Char(c)
                if !c.is_control()
                    && !key.modifiers.intersects(
                        KeyModifiers::CONTROL | KeyModifiers::ALT | KeyModifiers::SUPER,
                    )
                    && text.len() < 4096 =>
            {
                text.push(c)
            }
            _ => {}
        }
        true
    }
    pub fn render(&self, frame: &mut Frame) {
        if matches!(self.state, State::Setup) {
            let whole = frame.area();
            let width = whole.width.min(82);
            let height = whole.height.min(14);
            if width < 20 || height < 8 {
                return;
            }
            let area = Rect::new(
                whole.x + (whole.width - width) / 2,
                whole.y + (whole.height - height) / 2,
                width,
                height,
            );
            frame.render_widget(Clear, area);
            let lines = format!(
                "Terminal view: current Braille, blocks, ASCII or graphics\nSmooth render: shaded molecular rendering\n\n{} Appearance: {}\n{} Mesh quality: {} (Ctrl+Q; smooth render)\n\nUp/Down: field   Left/Right: change\nEnter: start   Ctrl+R: reset field   Esc: cancel\nThe appearance is fixed for this recording.\n{}",
                if self.setup_row == 0 { ">" } else { " " },
                self.style.label(),
                if self.setup_row == 1 { ">" } else { " " },
                self.quality.label(),
                self.notice
            );
            frame.render_widget(
                Paragraph::new(lines)
                    .style(Style::default().fg(Color::White).bg(Color::Rgb(20, 24, 32)))
                    .block(
                        Block::default()
                            .borders(Borders::ALL)
                            .title(" Recording options "),
                    ),
                area,
            );
            return;
        }
        if let State::Naming {
            text,
            error,
            confirm,
            ..
        } = &self.state
        {
            let error = confirm.as_ref().map(|c| c.text()).unwrap_or(error);
            let whole = frame.area();
            let width = 100.min(whole.width);
            let height = 9.min(whole.height);
            if width < 15 || height < 5 {
                return;
            }
            let area = Rect::new(
                whole.x + (whole.width - width) / 2,
                whole.y + (whole.height - height) / 2,
                width,
                height,
            );
            frame.render_widget(Clear, area);
            let lines = format!(
                "Save recording on this machine\nAppearance: {}\nPath (.gif or .mp4): {text}_\n\nEnter: save   Esc: discard\n{error}",
                self.style.label()
            );
            frame.render_widget(
                Paragraph::new(lines)
                    .block(
                        Block::default()
                            .borders(Borders::ALL)
                            .title(" Save recording "),
                    )
                    .style(Style::default().fg(Color::White).bg(Color::Rgb(20, 24, 32))),
                area,
            );
        }
    }
}
fn recording_result(rx: &Receiver<Result<Clip>>) -> Option<Result<Clip>> {
    match rx.try_recv() {
        Ok(result) => Some(result),
        Err(TryRecvError::Empty) => None,
        Err(TryRecvError::Disconnected) => Some(Err(anyhow::anyhow!(
            "Recording encoder stopped unexpectedly"
        ))),
    }
}
fn nanos(duration: Duration) -> u64 {
    duration.as_nanos().min(u128::from(u64::MAX)) as u64
}
fn index(color: Color, default: u8) -> u8 {
    match crate::ui::palette::ansi256(color) {
        Color::Indexed(i) => i,
        Color::Black => 0,
        Color::Red => 1,
        Color::Green => 2,
        Color::Yellow => 3,
        Color::Blue => 4,
        Color::Magenta => 5,
        Color::Cyan => 6,
        Color::Gray => 7,
        Color::DarkGray => 8,
        Color::LightRed => 9,
        Color::LightGreen => 10,
        Color::LightYellow => 11,
        Color::LightBlue => 12,
        Color::LightMagenta => 13,
        Color::LightCyan => 14,
        Color::White => 15,
        _ => default,
    }
}
fn palette() -> Vec<u8> {
    let mut p = Vec::with_capacity(768);
    for rgb in [
        [0, 0, 0],
        [128, 0, 0],
        [0, 128, 0],
        [128, 128, 0],
        [0, 0, 128],
        [128, 0, 128],
        [0, 128, 128],
        [192, 192, 192],
        [128, 128, 128],
        [255, 0, 0],
        [0, 255, 0],
        [255, 255, 0],
        [0, 0, 255],
        [255, 0, 255],
        [0, 255, 255],
        [255, 255, 255],
    ] {
        p.extend(rgb);
    }
    for r in [0, 95, 135, 175, 215, 255] {
        for g in [0, 95, 135, 175, 215, 255] {
            for b in [0, 95, 135, 175, 215, 255] {
                p.extend([r, g, b]);
            }
        }
    }
    for i in 0..24 {
        p.extend([8 + 10 * i; 3]);
    }
    p
}
/// Rasterize terminal cells using the bundled geometric glyphs. This preserves
/// the text viewport's subcells and colours without re-projecting any geometry.
pub fn text_image(
    buffer: &Buffer,
    background: Option<[u8; 3]>,
    transparent: bool,
) -> image::RgbaImage {
    let atlas = glyphs();
    let palette = palette();
    let resolve = |color: Color, default: [u8; 3]| -> [u8; 3] {
        match color {
            Color::Reset => default,
            Color::Rgb(r, g, b) => [r, g, b],
            other => {
                let i = usize::from(index(other, 15)) * 3;
                [palette[i], palette[i + 1], palette[i + 2]]
            }
        }
    };
    let mut image = image::RgbaImage::new(
        u32::from(buffer.area.width) * 8,
        u32::from(buffer.area.height) * 16,
    );
    for y in 0..buffer.area.height {
        for x in 0..buffer.area.width {
            let cell = &buffer[(buffer.area.x + x, buffer.area.y + y)];
            let symbol = cell.symbol().chars().next().unwrap_or(' ');
            let fine = crate::render::fine_dots::bitmap(symbol);
            let bits = fine
                .as_ref()
                .or_else(|| atlas.get(&symbol))
                .unwrap_or(&atlas[&'?']);
            let fg = resolve(cell.fg, [229, 229, 229]);
            let bg = resolve(cell.bg, background.unwrap_or([16, 24, 32]));
            for (dy, row) in bits.iter().enumerate() {
                for dx in 0..8 {
                    let ink = row & (1 << dx) != 0;
                    let mut rgb = if ink { fg } else { bg };
                    if transparent
                        && ink
                        && *rgb.iter().min().unwrap() >= 210
                        && rgb.iter().max().unwrap() - rgb.iter().min().unwrap() <= 16
                    {
                        rgb = [0; 3];
                    }
                    image.put_pixel(
                        u32::from(x) * 8 + dx,
                        u32::from(y) * 16 + dy as u32,
                        image::Rgba([
                            rgb[0],
                            rgb[1],
                            rgb[2],
                            if transparent && !ink { 0 } else { 255 },
                        ]),
                    );
                }
            }
        }
    }
    image
}

fn glyphs() -> HashMap<char, [u8; 16]> {
    let bytes = include_bytes!("../assets/fonts/record-glyphs.bin");
    assert_eq!(&bytes[..8], b"PVGF\x01\x08\x10\x00");
    bytes[8..]
        .as_chunks::<20>()
        .0
        .iter()
        .filter_map(|chunk| {
            Some((
                char::from_u32(u32::from_le_bytes(chunk[..4].try_into().ok()?))?,
                chunk[4..].try_into().ok()?,
            ))
        })
        .collect()
}
fn raster(source: Source, width: u16, height: u16, glyphs: &HashMap<char, [u8; 16]>) -> Vec<u8> {
    let w = usize::from(width);
    let h = usize::from(height);
    let mut output = vec![0; w * h];
    match source {
        Source::Text { cells, cols, rows } => {
            for cy in 0..rows.min(h.div_ceil(16)) {
                for cx in 0..cols.min(w.div_ceil(8)) {
                    let cell = cells[cy * cols + cx];
                    let fine = crate::render::fine_dots::bitmap(cell.glyph);
                    let bits = fine
                        .as_ref()
                        .or_else(|| glyphs.get(&cell.glyph))
                        .or_else(|| glyphs.get(&'?'))
                        .unwrap();
                    for (dy, &row) in bits.iter().enumerate().take((h - cy * 16).min(16)) {
                        let start = (cy * 16 + dy) * w + cx * 8;
                        for dx in 0..8.min(w - cx * 8) {
                            output[start + dx] = if row & (1 << dx) != 0 {
                                cell.foreground
                            } else {
                                cell.background
                            };
                        }
                    }
                }
            }
        }
        Source::Pixels(image) => {
            let scale = (f64::from(width) / f64::from(image.width()))
                .min(f64::from(height) / f64::from(image.height()));
            let rw = (f64::from(image.width()) * scale).round().max(1.0) as u32;
            let rh = (f64::from(image.height()) * scale).round().max(1.0) as u32;
            let image =
                image::imageops::resize(&image, rw, rh, image::imageops::FilterType::Nearest);
            let ox = (w - rw as usize) / 2;
            let oy = (h - rh as usize) / 2;
            for (x, y, pixel) in image.enumerate_pixels() {
                output[(y as usize + oy) * w + x as usize + ox] =
                    index(Color::Rgb(pixel[0], pixel[1], pixel[2]), 0);
            }
        }
    }
    output
}
fn encode(
    file: NamedTempFile,
    rx: Receiver<Sample>,
    end: Arc<AtomicU64>,
    queued: Option<Arc<AtomicU64>>,
    width: u16,
    height: u16,
) -> Result<Clip> {
    let mut writer = BufWriter::new(file.reopen()?);
    let mut encoder = Encoder::new(&mut writer, width, height, &palette())?;
    encoder.set_repeat(Repeat::Infinite)?;
    // Encoder borrows the writer; use a generic helper below for frame writing.
    let glyphs = glyphs();
    let mut previous: Option<Vec<u8>> = None;
    let mut previous_time = 0;
    let mut frames = 0;
    for sample in rx {
        if let Some(queued) = &queued {
            queued.fetch_sub(1, Ordering::Relaxed);
        }
        let pixels = raster(sample.source, width, height, &glyphs);
        let time = sample.elapsed / 10_000_000;
        if previous.as_ref() == Some(&pixels) {
            continue;
        }
        if let Some(previous) = &previous {
            write_gif_frame(
                &mut encoder,
                previous,
                width,
                height,
                time.saturating_sub(previous_time),
            )?;
            frames += 1;
        }
        previous = Some(pixels);
        previous_time = time;
    }
    if let Some(previous) = previous {
        let final_time = end.load(Ordering::Acquire) / 10_000_000;
        write_gif_frame(
            &mut encoder,
            &previous,
            width,
            height,
            final_time.saturating_sub(previous_time),
        )?;
        frames += 1;
    }
    ensure!(frames > 0, "no viewport frames were captured");
    drop(encoder);
    writer.flush()?;
    file.as_file().sync_all()?;
    Ok(Clip { file, frames })
}
fn write_gif_frame<W: Write>(
    encoder: &mut Encoder<W>,
    pixels: &[u8],
    width: u16,
    height: u16,
    mut delay: u64,
) -> Result<()> {
    delay = delay.max(1);
    while delay > 0 {
        let part = delay.min(u64::from(u16::MAX));
        encoder.write_frame(&GifFrame {
            width,
            height,
            delay: part as u16,
            buffer: Cow::Borrowed(pixels),
            ..GifFrame::default()
        })?;
        delay -= part;
    }
    Ok(())
}
fn output_path(text: &str, directory: Option<&Path>) -> Result<PathBuf> {
    ensure!(!text.trim().is_empty(), "Enter a file name.");
    let mut path = crate::exports::path(text.trim(), directory)?;
    if path.extension().is_none() {
        path.set_extension("gif");
    }
    ensure!(
        path.extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("gif") || ext.eq_ignore_ascii_case("mp4")),
        "Choose a .gif or .mp4 file."
    );
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    ensure!(parent.is_dir(), "The output directory does not exist.");
    Ok(path)
}
fn ffmpeg() -> Option<PathBuf> {
    if let Some(path) = std::env::var_os("PROTEINVIEW_FFMPEG")
        .map(PathBuf::from)
        .filter(|p| p.is_file())
    {
        return Some(path);
    }
    std::env::var_os("PATH")
        .into_iter()
        .flat_map(|p| std::env::split_paths(&p).collect::<Vec<_>>())
        .map(|p| {
            p.join(if cfg!(windows) {
                "ffmpeg.exe"
            } else {
                "ffmpeg"
            })
        })
        .find(|p| p.is_file())
}
fn save(clip: &Clip, path: &Path, replace: bool) -> Result<()> {
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let mut output = NamedTempFile::new_in(parent)?;
    if path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("mp4"))
    {
        let result = Command::new(
            ffmpeg().context("MP4 requires FFmpeg; use .gif or set PROTEINVIEW_FFMPEG")?,
        )
        .args(["-hide_banner", "-loglevel", "error", "-nostdin", "-y", "-i"])
        .arg(clip.file.path())
        .args([
            "-vf",
            "pad=ceil(iw/2)*2:ceil(ih/2)*2",
            "-c:v",
            "libx264",
            "-threads",
            "2",
            "-preset",
            "fast",
            "-pix_fmt",
            "yuv420p",
            "-movflags",
            "+faststart",
            "-f",
            "mp4",
        ])
        .arg(output.path())
        .stdin(Stdio::null())
        .output()
        .context("Start FFmpeg")?;
        if !result.status.success() {
            bail!("FFmpeg: {}", String::from_utf8_lossy(&result.stderr));
        }
    } else {
        let mut source = clip.file.reopen()?;
        std::io::copy(&mut source, output.as_file_mut())?;
    }
    output.as_file().sync_all()?;
    crate::exports::commit(output, path, replace)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn escape_discards_active_and_finishing_recordings_without_blocking_input() {
        let mut recorder = Recorder::default();
        recorder.start(Rect::new(0, 0, 2, 2)).unwrap();
        let buffer = Buffer::empty(Rect::new(0, 0, 2, 2));
        recorder.capture(Some(&buffer), None, None);
        recorder.cancel();
        assert!(!recorder.active());
        assert!(!recorder.modal());
        let deadline = Instant::now() + Duration::from_secs(3);
        while recorder.busy() && Instant::now() < deadline {
            recorder.poll();
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(!recorder.busy());
        assert!(!recorder.take_completed());

        let (tx, rx) = mpsc::channel();
        recorder.state = State::Finishing(rx);
        assert!(recorder.handle(
            KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE),
            Rect::default()
        ));
        assert!(!recorder.modal());
        let clip = clip();
        let temporary = clip.file.path().to_owned();
        assert!(tx.send(Ok(clip)).is_ok());
        recorder.poll();
        assert!(!recorder.busy());
        assert!(!temporary.exists());
    }

    #[test]
    fn escape_dismisses_save_and_disconnected_workers_release_busy_state() {
        let mut recorder = Recorder::default();
        let (tx, rx) = mpsc::channel();
        recorder.state = State::Saving(rx);
        recorder.handle(
            KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE),
            Rect::default(),
        );
        assert!(!recorder.modal());
        assert!(recorder.busy());
        assert!(
            tx.send((clip(), PathBuf::from("movie.gif"), Ok(())))
                .is_ok()
        );
        recorder.poll();
        assert!(!recorder.busy());
        assert!(recorder.take_completed());

        let (tx, rx) = mpsc::channel();
        recorder.state = State::Saving(rx);
        drop(tx);
        assert!(recorder.poll());
        assert!(!recorder.busy());
        assert!(recorder.notice.contains("worker stopped"));
        let (tx, rx) = mpsc::channel();
        recorder.state = State::Finishing(rx);
        drop(tx);
        assert!(recorder.poll());
        assert!(!recorder.busy());
        assert!(recorder.notice.contains("encoder stopped"));
    }

    #[test]
    fn failed_active_encoder_is_detected_even_when_capture_queue_is_full() {
        let mut recorder = Recorder::default();
        let (tx, _frames) = mpsc::sync_channel(2);
        let (done, rx) = mpsc::channel();
        drop(done);
        recorder.state = State::Active(Active {
            tx,
            rx,
            started: Instant::now(),
            last_capture: None,
            end: Arc::new(AtomicU64::new(0)),
            queued: Arc::new(AtomicU64::new(2)),
            width: 8,
            height: 16,
            dropped: 0,
        });
        assert!(!recorder.due());
        assert!(recorder.poll());
        assert!(!recorder.active());
        assert!(!recorder.busy());
    }
    fn clip() -> Clip {
        let file = NamedTempFile::new().unwrap();
        let (tx, rx) = mpsc::sync_channel(3);
        let end = Arc::new(AtomicU64::new(300_000_000));
        for (time, fg) in [(0, 196), (50_000_000, 196), (100_000_000, 21)] {
            tx.send(Sample {
                source: Source::Text {
                    cells: vec![Cell {
                        glyph: '█',
                        foreground: fg,
                        background: 0,
                    }],
                    cols: 1,
                    rows: 1,
                },
                elapsed: time,
            })
            .unwrap();
        }
        drop(tx);
        encode(file, rx, end, None, 8, 16).unwrap()
    }
    #[test]
    fn viewport_png_keeps_cell_geometry_and_transparent_background() {
        let mut buffer = Buffer::empty(Rect::new(0, 0, 2, 1));
        buffer[(0, 0)].set_char('█').set_fg(Color::Rgb(255, 0, 0));
        let image = text_image(&buffer, None, true);
        assert_eq!(image.dimensions(), (16, 16));
        assert_eq!(image.get_pixel(3, 5).0, [255, 0, 0, 255]);
        assert_eq!(image.get_pixel(10, 5)[3], 0);
    }

    #[test]
    fn native_gif_preserves_elapsed_time_and_merges_identical_frames() {
        let clip = clip();
        assert_eq!(clip.frames, 2);
        let mut options = gif::DecodeOptions::new();
        options.set_color_output(gif::ColorOutput::Indexed);
        let mut reader = options.read_info(clip.file.reopen().unwrap()).unwrap();
        assert_eq!((reader.width(), reader.height()), (8, 16));
        let mut delay = 0;
        let mut colours = Vec::new();
        while let Some(frame) = reader.read_next_frame().unwrap() {
            delay += frame.delay;
            colours.push(frame.buffer[0]);
        }
        assert_eq!(delay, 30);
        assert_eq!(colours, vec![196, 21]);
    }
    #[test]
    fn saves_literal_paths_and_never_overwrites_existing_files() {
        let directory = tempfile::tempdir().unwrap();
        let clip = clip();
        let path = directory.path().join("clip with spaces $(literal).gif");
        save(&clip, &path, false).unwrap();
        let before = std::fs::read(&path).unwrap();
        assert!(before.starts_with(b"GIF89a"));
        assert!(save(&clip, &path, false).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), before);
    }
    #[test]
    fn recording_replace_prompt_keeps_clip_on_no_and_saves_on_yes() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("movie.gif");
        std::fs::write(&path, b"old recording").unwrap();
        let mut recorder = Recorder::new(
            Some(directory.path().into()),
            crate::exports::Style::Viewport,
        );
        recorder.state = State::Naming {
            clip: clip(),
            text: "movie.gif".into(),
            error: String::new(),
            confirm: None,
        };
        let key = |code| KeyEvent::new(code, KeyModifiers::NONE);
        recorder.handle(key(KeyCode::Enter), Rect::default());
        recorder.handle(key(KeyCode::Enter), Rect::default()); // No is the default, clip is retained.
        assert_eq!(std::fs::read(&path).unwrap(), b"old recording");
        assert!(matches!(recorder.state, State::Naming { .. }));
        assert!(!recorder.take_completed());
        recorder.handle(key(KeyCode::Enter), Rect::default());
        recorder.handle(key(KeyCode::Right), Rect::default());
        recorder.handle(key(KeyCode::Enter), Rect::default());
        let deadline = Instant::now() + Duration::from_secs(3);
        while recorder.busy() && Instant::now() < deadline {
            recorder.poll();
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(!recorder.busy());
        assert!(recorder.take_completed());
        assert!(std::fs::read(&path).unwrap().starts_with(b"GIF89a"));
    }

    #[test]
    fn names_need_a_real_directory_and_supported_extension() {
        assert_eq!(
            output_path("clip", None).unwrap(),
            PathBuf::from("clip.gif")
        );
        for path in [
            "",
            "   ",
            "/definitely/missing/proteinview/clip.gif",
            "clip.txt",
        ] {
            assert!(output_path(path, None).is_err());
        }
    }
    #[test]
    fn glyph_atlas_contains_all_braille_and_octant_symbols() {
        let glyphs = glyphs();
        for code in 0x2800..=0x28ff {
            assert!(glyphs.contains_key(&char::from_u32(code).unwrap()));
        }
        for symbol in crate::render::octant::OCTANTS {
            assert!(glyphs.contains_key(&symbol));
        }
    }
}
