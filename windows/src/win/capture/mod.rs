//! Windows.Graphics.Capture. Full screen (the default): one capture item for
//! the chosen monitor. Private mode (opt-in): one item per top-level window of
//! the bound app instance, put together on black; no window means no frame,
//! and a failed window capture means no frame (never a fallback to the
//! monitor).
//!
//! Capture sessions stay open between frames, so Windows keeps its yellow
//! capture border around what is being shared for as long as something goes
//! on: the system's own live indicator.

mod monitors;
mod stream;

use std::collections::HashMap;

use dardo_console::backend::{Capture, Frame};
use dardo_console::canvas::Canvas;
use dardo_console::privacy::{CapturePlan, TargetBinding, WindowInfo};
use dardo_picture::Picture;
use windows::Graphics::Capture::{GraphicsCaptureItem, GraphicsCaptureSession};
use windows::Win32::System::RemoteDesktop::ProcessIdToSessionId;
use windows::Win32::System::Threading::GetCurrentProcessId;
use windows::Win32::System::WinRT::Graphics::Capture::IGraphicsCaptureItemInterop;

use self::monitors::{Monitor, monitors};
use self::stream::{D3d, Stream};
use super::probe;
use crate::frame;
use crate::winlist;

fn err(what: &'static str) -> impl Fn(windows::core::Error) -> String {
    move |e| format!("capture: {what}: {e}")
}

/// The app a window belongs to: of a Store app frame the app, not the frame
/// host.
fn belongs_to(hwnd: isize, target: TargetBinding) -> bool {
    let (pid, _) = probe::owner_of(probe::hwnd(hwnd));
    pid == target.pid && probe::start_time(pid) == Some(target.start_time)
}

pub struct WinCapture {
    d3d: D3d,
    monitors: Vec<Monitor>,
    /// Open streams: monitors keyed by -(display id), windows by HWND.
    streams: HashMap<isize, Stream>,
    /// Private mode: the bound app instance. None: full screen only.
    target: Option<TargetBinding>,
}

impl WinCapture {
    pub fn new(target: Option<TargetBinding>) -> Result<WinCapture, String> {
        let mut session = 0u32;
        // SAFETY: a plain out-parameter call on this process's own id.
        let session = unsafe { ProcessIdToSessionId(GetCurrentProcessId(), &mut session) }
            .ok()
            .map(|_| session);
        let supported =
            GraphicsCaptureSession::IsSupported().map_err(|e| format!("{} ({:#010x})", e.message(), e.code().0));
        if let Some(why) = frame::capture_unavailable(session, supported) {
            return Err(why);
        }
        let monitors = monitors();
        if monitors.is_empty() {
            return Err("capture: no monitor".into());
        }
        Ok(WinCapture {
            d3d: D3d::new()?,
            monitors,
            streams: HashMap::new(),
            target,
        })
    }

    fn interop() -> Result<IGraphicsCaptureItemInterop, String> {
        windows::core::factory::<GraphicsCaptureItem, IGraphicsCaptureItemInterop>().map_err(err("interop"))
    }

    /// Re-enumerate monitors and drop streams whose layout moved.
    /// The session calls this at the top of every capture cycle, so
    /// bounds, the display list and the frame crop can never disagree
    /// with live window/input coordinates. Cheap (EnumDisplayMonitors
    /// only); a failed enumeration keeps the last known layout.
    fn refresh_layout(&mut self) {
        let fresh = monitors();
        if fresh.is_empty() {
            return;
        }
        let old_pairs: Vec<(isize, [i32; 4])> = self.monitors.iter().map(|m| (m.handle.0 as isize, m.rect)).collect();
        let new_pairs: Vec<(isize, [i32; 4])> = fresh.iter().map(|m| (m.handle.0 as isize, m.rect)).collect();
        for key in frame::stale_monitor_keys(&old_pairs, &new_pairs) {
            self.streams.remove(&key);
        }
        self.monitors = fresh;
    }

    fn monitor_picture(&mut self, display: u32) -> Result<(&Picture, [f64; 4]), String> {
        self.refresh_layout();
        let m = *self
            .monitors
            .get(display.wrapping_sub(1) as usize)
            .ok_or("capture: unknown display")?;
        let key = -(display as isize);
        if !self.streams.contains_key(&key) {
            // SAFETY: a monitor handle from EnumDisplayMonitors.
            let item: GraphicsCaptureItem =
                unsafe { Self::interop()?.CreateForMonitor(m.handle) }.map_err(err("monitor item"))?;
            self.streams.insert(key, Stream::open(&self.d3d, item)?);
        }
        let d3d = &self.d3d;
        let img = self.streams.get_mut(&key).unwrap().latest(d3d)?;
        Ok((img, m.bounds()))
    }

    fn window_picture(&mut self, hwnd: isize) -> Result<&Picture, String> {
        if !self.streams.contains_key(&hwnd) {
            // SAFETY: a top-level window handle of the bound target, checked by the caller.
            let item: GraphicsCaptureItem =
                unsafe { Self::interop()?.CreateForWindow(probe::hwnd(hwnd)) }.map_err(err("window item"))?;
            self.streams.insert(hwnd, Stream::open(&self.d3d, item)?);
        }
        let d3d = &self.d3d;
        self.streams.get_mut(&hwnd).unwrap().latest(d3d)
    }

    fn look(&mut self, display: u32, plan: &CapturePlan) -> Result<Option<Frame>, String> {
        // A point is a pixel here.
        let mut canvas = Canvas::new(plan, [1.0; 2]);
        if plan.keep.is_none() {
            let (picture, bounds) = self.monitor_picture(display)?;
            canvas.show(picture, bounds);
            return Ok(canvas.frame(None));
        }
        // Private mode: only the bound instance's own windows, each from its
        // own capture item.
        let target = self.target.ok_or("capture: Private mode without a bound target")?;
        let mut order = winlist::paint_order(&probe::windows(), target);
        order.retain(|(_, rect)| plan.shows(*rect));
        // Close the streams of windows that are gone; those of monitors stay.
        self.streams
            .retain(|key, _| *key < 0 || order.iter().any(|(hwnd, _)| hwnd == key));
        for (hwnd, rect) in order {
            let picture = self.window_picture(hwnd);
            // Asked only now: until then a window may be closed, and a Store
            // frame be handed to another app. Its pixels are never shown.
            if belongs_to(hwnd, target) {
                canvas.show(picture?, rect);
            } else {
                self.streams.remove(&hwnd);
            }
        }
        Ok(canvas.frame(Some(target)))
    }
}

impl Capture for WinCapture {
    fn refresh(&mut self) {
        self.refresh_layout();
    }

    fn displays(&self) -> Vec<[f64; 4]> {
        // Per-monitor DPI aware: points are physical pixels on Windows.
        self.monitors.iter().map(Monitor::bounds).collect()
    }

    fn windows(&self) -> Vec<WindowInfo> {
        probe::windows().into_iter().map(|(_, w)| w).collect()
    }

    /// Whoever talks to Dardo has it there all day, and it looks again after a look that failed.
    /// So what may never work again is made anew.
    fn grab(&mut self, display: u32, plan: &CapturePlan) -> Result<Option<Frame>, String> {
        if self.d3d.is_lost() {
            // What was made with it shows nothing new.
            self.streams.clear();
            self.d3d = D3d::new()?;
        }
        let frame = self.look(display, plan);
        if frame.is_err() {
            // It may have been opened while the screen was locked.
            self.streams.clear();
        }
        frame
    }

    fn rest(&mut self) {
        self.streams.clear();
    }
}

#[cfg(test)]
mod tests {
    use dardo_console::privacy::{CaptureScope, plan_capture};

    use super::stream::tests::a_lost_one;
    use super::*;

    /// It looks at the screen of this computer, so it runs only where the tests of the whole
    /// program do: `screen-windows.sh`.
    #[test]
    fn a_new_graphics_driver_takes_no_picture_away() {
        if std::env::var("DARDO_WINDOWS_E2E").as_deref() != Ok("1") {
            return eprintln!("skipped: set DARDO_WINDOWS_E2E=1 on a Windows desktop you can give to the test");
        }
        crate::win::init().unwrap();
        let mut capture = WinCapture::new(None).unwrap();
        let scope = CaptureScope::FullScreen { display: 1 };
        let plan = plan_capture(&scope, capture.displays()[0], &capture.windows()).unwrap();
        let sees = |capture: &mut WinCapture| capture.grab(1, &plan).map(|frame| frame.is_some());
        assert_eq!(sees(&mut capture), Ok(true));
        capture.d3d = a_lost_one();
        assert!(capture.d3d.is_lost());
        assert_eq!(sees(&mut capture), Ok(true));
        assert!(!capture.d3d.is_lost());
    }
}
