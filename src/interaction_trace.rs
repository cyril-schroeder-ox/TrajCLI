//! Opt-in, buffered timing diagnostics. No molecular coordinates or typed text.
use std::{
    cell::RefCell,
    fs::File,
    io::{BufWriter, Write},
    time::Instant,
};

pub struct Trace {
    start: Instant,
    output: RefCell<BufWriter<File>>,
}

impl Trace {
    pub fn from_env() -> Option<Self> {
        let path = crate::branding::var_os("TRAJCLI_TRACE")?;
        let output = File::create(path).ok()?;
        Some(Self {
            start: Instant::now(),
            output: RefCell::new(BufWriter::new(output)),
        })
    }
    pub fn input(&self, received: Instant, event: &crate::event::AppEvent) {
        use crate::event::AppEvent;
        // Deliberately omit key values, which may be private editor contents.
        let kind = match event {
            AppEvent::Key(_) => "key",
            AppEvent::Mouse(_) => "mouse",
            AppEvent::Resize(_, _) => "resize",
            AppEvent::GraphicsReady(_) => "graphics",
        };
        let navigation = match event {
            AppEvent::Key(key) => match key.code {
                crossterm::event::KeyCode::Left => "left",
                crossterm::event::KeyCode::Right => "right",
                crossterm::event::KeyCode::Up => "up",
                crossterm::event::KeyCode::Down => "down",
                _ => "",
            },
            _ => "",
        };
        let now = Instant::now();
        let _ = writeln!(
            self.output.borrow_mut(),
            "{{\"type\":\"input\",\"at_us\":{},\"queue_us\":{},\"kind\":\"{}\",\"navigation\":\"{}\"}}",
            now.duration_since(self.start).as_micros(),
            now.duration_since(received).as_micros(),
            kind,
            navigation
        );
    }
    pub fn frame(
        &self,
        stages: [u128; 6],
        inputs: usize,
        camera: &crate::render::camera::Camera,
        rasterizations: u64,
        geometry: u64,
        viewport_us: [u128; 3],
    ) {
        let _ = writeln!(
            self.output.borrow_mut(),
            "{{\"type\":\"frame\",\"at_us\":{},\"stages_us\":{:?},\"inputs\":{},\"camera\":{:?},\"rasterizations\":{},\"geometry\":{},\"viewport_us\":{:?}}}",
            self.start.elapsed().as_micros(),
            stages,
            inputs,
            [
                camera.rot_x,
                camera.rot_y,
                camera.rot_z,
                camera.zoom,
                camera.pan_x,
                camera.pan_y
            ],
            rasterizations,
            geometry,
            viewport_us
        );
    }
}
