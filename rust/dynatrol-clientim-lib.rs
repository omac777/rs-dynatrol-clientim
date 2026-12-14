#[cfg(target_arch = "wasm32")]
use wasm_bindgen::prelude::*;

slint::include_modules!();

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

/// Build version: the git commit this binary came from, injected by `build.rs`. Every log line
/// carries it. Uncommitted work gets a source-hash suffix, and a tree with no commits at all falls
/// back to a source hash, so the tag always names the code rather than merely changing.
///
/// Two identities are used for different reasons. This one names the *source*, so a line printed
/// with an old version proves the browser is running a stale module instance rather than the
/// build on disk. The page separately hashes the bytes it actually fetched, which catches the
/// other failure: a server or cache handing back an outdated file. A line from Rust therefore
/// shows the commit it was compiled from, and every page-side line shows the module hash, so
/// "old instance" and "old bytes" cannot be confused with each other or with a real result.
const DMA_BUILD: &str = env!("DMA_BUILD");

/// Length of one blink cycle, matching the original `animation-tick() / 3s * 1turn`.
const BLINK_PERIOD_MS: f64 = 3000.0;

/// How often the phase is recomputed. ~60Hz, which is also the browser's frame rate.
const BLINK_STEP: Duration = Duration::from_millis(16);
const BLINK_STEP_MS: f64 = 16.0;

/// Log to the terminal, and to the browser console when running as WebAssembly.
///
/// The version prefix lives here rather than at each call site so no line can be emitted
/// without it.
fn note(args: std::fmt::Arguments<'_>) {
    let line = format!("[b{DMA_BUILD}] {args}");
    println!("{line}");
    #[cfg(target_arch = "wasm32")]
    web_sys::console::log_1(&line.into());
}

macro_rules! note {
    ($($arg:tt)*) => { note(format_args!($($arg)*)) };
}

/// Monotonic millisecond reading, or `None` when no clock is reachable.
///
/// `std::time::Instant` is deliberately not used on WebAssembly: on the bare
/// `wasm32-unknown-unknown` target it traps with an `unreachable` instruction, so calling it
/// takes the page down instead of returning a time. `performance.now()` is both available and
/// monotonic, and is what Slint's own web backend uses.
#[cfg(target_arch = "wasm32")]
fn now_ms() -> Option<f64> {
    web_sys::window()
        .and_then(|w| w.performance())
        .map(|p| p.now())
}

#[cfg(not(target_arch = "wasm32"))]
fn now_ms() -> Option<f64> {
    use std::sync::OnceLock;
    static T0: OnceLock<std::time::Instant> = OnceLock::new();
    let t0 = T0.get_or_init(std::time::Instant::now);
    Some(t0.elapsed().as_secs_f64() * 1000.0)
}

/// The blink animation, owned by Rust.
///
/// The original form was a single .slint binding,
///
/// ```slint
/// background: blinking_toggled ? red.mix(green, 0.5 + 0.5 * Math.sin(animation-tick() / 3s * 1turn)) : blue;
/// ```
///
/// which delegates two separate things to Slint's animation subsystem: deriving a colour from
/// time, and asking the platform to keep painting so that derivation is seen. Only the first is
/// actually interesting here, and the second is what breaks on WebAssembly, where the winit
/// event loop continues requesting redraws only while `has_active_animations()` holds, a flag
/// refreshed from the animation cache during a paint. That is a closed loop with no handle on
/// it from .slint, so both halves live here instead, driven by a clock this struct owns.
///
/// Nothing about the visual result changes: the phase still traces the same sine over the same
/// three seconds, and `BlinkingButton::background` still reads one property, so the door
/// buttons and the footer toggle animate from the same source as before.
struct BlinkDriver {
    weak: slint::Weak<ClientIMMainWindow>,
    timer: slint::Timer,
    /// Elapsed time within the cycle, accumulated from clock deltas rather than read as an
    /// absolute offset, so a clock that stops or jumps (a backgrounded tab, a suspended page)
    /// cannot make the phase lurch.
    acc_ms: Cell<f64>,
    last_ms: Cell<Option<f64>>,
    /// TEMPORARY DIAGNOSTIC - remove once the wasm freeze is closed.
    ticks: Cell<u64>,
    /// Render passes counted by the rendering notifier, shared with it so the driver can report
    /// "I asked for a paint" next to "a paint actually happened".
    renders: Rc<Cell<u64>>,
}

impl BlinkDriver {
    fn new(weak: slint::Weak<ClientIMMainWindow>, renders: Rc<Cell<u64>>) -> Self {
        Self {
            weak,
            timer: slint::Timer::default(),
            acc_ms: Cell::new(0.0),
            last_ms: Cell::new(None),
            ticks: Cell::new(0),
            renders,
        }
    }

    /// Start or stop the cycle. The timer runs only while blinking is on, so there is no
    /// background cost and no state that can decay between toggles.
    fn set_enabled(self: &Rc<Self>, on: bool) {
        if !on {
            self.timer.stop();
            self.last_ms.set(None);
            self.acc_ms.set(0.0);
            // TEMPORARY DIAGNOSTIC
            note!("DRIVER stop ticks={}", self.ticks.get());
            return;
        }

        // Restarting a running timer is allowed and simply resets its interval, so a double
        // call cannot spawn two cycles.
        let driver = Rc::clone(self);
        self.timer.start(
            slint::TimerMode::Repeated,
            BLINK_STEP,
            move || driver.on_tick(),
        );
        // TEMPORARY DIAGNOSTIC
        note!("DRIVER start from ticks={}", self.ticks.get());
    }

    fn on_tick(&self) {
        let Some(ui) = self.weak.upgrade() else {
            self.timer.stop();
            return;
        };
        let globals = ui.global::<DmaGlobals>();

        // The timer is stopped on the way out of the toggled state, but the property can also be
        // set from .slint, so re-check rather than assume the two are in step.
        if !globals.get_blinking_toggled() {
            self.timer.stop();
            self.last_ms.set(None);
            return;
        }

        let now = now_ms();
        // Raw spacing between ticks, before the clamp used for the phase. This is the number that
        // matters for the freeze: a large gap means the event loop stopped coming back to the
        // timer, which is a different failure from the timer running and the paint not following.
        let gap = match (now, self.last_ms.get()) {
            (Some(t), Some(prev)) => t - prev,
            _ => 0.0,
        };

        let phase = self.advance_phase();
        // The original waveform: 0.5 + 0.5 * sin(phase * 1turn).
        let progress = 0.5 + 0.5 * (phase * std::f64::consts::TAU).sin();
        globals.set_blink_progress(progress as f32);

        // Ask for the paint directly instead of relying on the backend deciding one is owed.
        ui.window().request_redraw();

        // TEMPORARY DIAGNOSTIC - remove once the wasm freeze is closed.
        let n = self.ticks.get() + 1;
        self.ticks.set(n);
        let renders_before = self.renders.get();
        if gap > 250.0 {
            note!(
                "GAP n={n} since_last={gap:.0}ms renders={renders_before} anims={}",
                ui.window().has_active_animations()
            );
        }
        if n % 60 == 1 {
            note!(
                "BLINK n={n} progress={progress:.4} renders={} anims={}",
                self.renders.get(),
                ui.window().has_active_animations()
            );
        }
    }

    /// Advance the cycle position and return it in `0.0..1.0`.
    fn advance_phase(&self) -> f64 {
        match now_ms() {
            Some(t) => {
                if let Some(prev) = self.last_ms.get() {
                    // Ignore non-positive deltas: a clock that goes backwards, or stalls while
                    // the tab is hidden, should pause the animation, not rewind or skip it.
                    let dt = t - prev;
                    if dt > 0.0 {
                        self.acc_ms.set(self.acc_ms.get() + dt.min(250.0));
                    }
                }
                self.last_ms.set(Some(t));
            }
            // No clock available: fall back to assuming the timer fired on schedule, which keeps
            // the animation moving rather than freezing it.
            None => self.acc_ms.set(self.acc_ms.get() + BLINK_STEP_MS),
        }
        (self.acc_ms.get() % BLINK_PERIOD_MS) / BLINK_PERIOD_MS
    }
}

// Render passes are counted by the notifier below and shared with the driver, so that "the
// driver ticked but nothing painted" is distinguishable from "a paint happened and the binding
// is what fails". TEMPORARY DIAGNOSTIC.
#[cfg_attr(target_arch = "wasm32", wasm_bindgen(start))]
pub fn main() -> Result<(), slint::PlatformError> {
    let app = ClientIMMainWindow::new()?;
    let weak_app = app.as_weak();

    let renders = Rc::new(Cell::new(0u64));
    let driver = Rc::new(BlinkDriver::new(weak_app.clone(), renders.clone()));
    let renders_for_notifier = renders.clone();
    match app.window().set_rendering_notifier(move |state, _api| {
        if matches!(state, slint::RenderingState::BeforeRendering) {
            renders_for_notifier.set(renders_for_notifier.get() + 1);
        }
    }) {
        Ok(()) => note!("DIAG notifier installed"),
        Err(e) => note!("DIAG notifier failed: {e:?}"),
    }

    let weak_app_rbt = weak_app.clone();
    let driver_for_toggle = driver.clone();
    app.on_rs_request_blink_toggle(move || {
        let Some(ui) = weak_app_rbt.upgrade() else {
            return;
        };
        let globals = ui.global::<DmaGlobals>();
        let blinking = !globals.get_blinking_toggled();
        globals.set_blinking_toggled(blinking);
        driver_for_toggle.set_enabled(blinking);
        note!("app.on_rs_request_blink_toggle: blinking:<<{blinking:?}>>");
    }); //end on_rs_request_blink_toggle

    app.on_rs_blinkingbutton_clicked(move || {
        note!("app.on_rs_blinkingbutton_clicked...");
    }); // end on_rs_blinkingbutton_clicked

    app.on_rs_fullscreenbutton_clicked(move || {
        note!("app.on_rs_fullscreenbutton_clicked...");
    }); // end on_rs_fullscreenbutton_clicked

    // TEMPORARY DIAGNOSTIC - remove once the wasm blink is confirmed.
    //
    // The press and release positions, printed by Rust rather than by the page. `mouse-x`/`mouse-y`
    // are local to the widget and `absolute-position` is the widget's window-space origin, so one
    // line carries enough to tell a click that missed its button from a log line the browser dropped.
    app.on_rs_pointer_press(move |p| {
        note!(
            "PRESS {} local=({:.1},{:.1}) box=({:.1},{:.1} {:.1}x{:.1}) hover={}",
            p.name, p.mx, p.my, p.bx, p.by, p.bw, p.bh, p.hover
        );
    });
    app.on_rs_pointer_release(move |p| {
        note!(
            "RELEASE {} local=({:.1},{:.1}) box=({:.1},{:.1} {:.1}x{:.1}) hover={}",
            p.name, p.mx, p.my, p.bx, p.by, p.bw, p.bh, p.hover
        );
    });

    // The fullscreen state is read back from the window rather than tracked locally, so
    // leaving fullscreen with the platform gesture (Esc on web, for example) does not
    // desynchronise the button from what is actually on screen.
    let weak_app_rfst = weak_app.clone();
    app.on_rs_request_fullscreen_toggle(move || {
        let Some(ui) = weak_app_rfst.upgrade() else {
            return;
        };
        let fullscreen = !ui.window().is_fullscreen();
        ui.global::<DmaGlobals>().set_fullscreen_toggled(fullscreen);
        note!("app.on_rs_request_fullscreen_toggle: fullscreen:<<{fullscreen:?}>>");
    }); // end on_rs_request_fullscreen_toggle

    // On WebAssembly `run()` hands control back to the browser by throwing, so nothing owned by
    // this function reaches normal cleanup. Leak a reference deliberately: a dropped `Timer`
    // stops ticking, which is the difference between an animation that runs and one that does
    // not. The `Rc` is also captured by the timer callback itself, so it survives regardless.
    std::mem::forget(Rc::clone(&driver));
    std::mem::forget(renders);

    app.run()
}
