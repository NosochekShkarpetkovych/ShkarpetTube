//! Picture-in-picture: the player in a small always-on-top window that stays
//! visible over other apps.
use crate::player::controller::{KeyboardFeedback, Player, player};
use crate::player::view::PlayerView;
use crate::ui::*;

#[derive(Default)]
pub struct PipWindow(Option<(AnyWindowHandle, Entity<Player>)>);
impl Global for PipWindow {}

/// The PiP window was opened because the main window was minimized (Settings >
/// Player > Automatic picture-in-picture), so the main window coming back closes
/// it again, as in Chrome. One opened by hand stays.
#[derive(Default)]
struct AutoOpened(bool);
impl Global for AutoOpened {}

fn auto_opened(cx: &App) -> bool {
    cx.try_global::<AutoOpened>().is_some_and(|a| a.0)
}

pub struct PipView {
    view: Entity<PlayerView>,
    player: Entity<Player>,
    focus: FocusHandle,
    _bounds: Subscription,
    save_bounds: Option<Task<()>>,
    /// Ratio last fitted to the native window; unchanged during interactive resizing.
    resize_aspect_ratio: Option<f32>,
}

/// Where the window was last: its bounds as GPUI gives them and its display, kept
/// across openings and restarts.
const BOUNDS_KEY: &str = "pip_window";
const DEFAULT_SIZE: Size<Pixels> = Size { width: px(480.), height: px(270.) };
const MIN_SIZE: Size<Pixels> = Size { width: px(256.), height: px(144.) };

/// Return a valid video display ratio, falling back to widescreen before mpv reports dimensions.
fn pip_video_aspect_ratio(video_size: (f64, f64)) -> f32 {
    let (width, height) = video_size;
    if width.is_finite() && height.is_finite() && width > 0.0 && height > 0.0 {
        (width / height).clamp(0.1, 10.0) as f32
    } else {
        16.0 / 9.0
    }
}

/// Fit the window once when PiP opens or the video aspect changes. Dragging is
/// constrained synchronously by Windows WM_SIZING and never corrected after render.
fn locked_pip_size(width: f32, ratio: f32, max_width: f32, max_height: f32) -> (f32, f32) {
    let min_width = f32::from(MIN_SIZE.width).max(f32::from(MIN_SIZE.height) * ratio);
    let min_height = f32::from(MIN_SIZE.height).max(f32::from(MIN_SIZE.width) / ratio);
    let max_width = max_width.max(min_width);
    let max_height = max_height.max(min_height);
    let mut width = width.clamp(min_width, max_width);
    let mut height = width / ratio;
    if height > max_height {
        height = max_height;
        width = height * ratio;
    }
    (width.min(max_width), height.min(max_height))
}

fn save_bounds(window: &Window, cx: &App) {
    let b = window.bounds();
    if b.size.width < MIN_SIZE.width || b.size.height < MIN_SIZE.height {
        return;
    }
    let display = window.display(cx).and_then(|d| d.uuid().ok()).map(|id| id.to_string());
    let v = serde_json::json!({
        "x": f32::from(b.origin.x), "y": f32::from(b.origin.y),
        "w": f32::from(b.size.width), "h": f32::from(b.size.height),
        "display": display,
    });
    crate::store::kv_set(BOUNDS_KEY, &v.to_string());
}

/// The saved place, if its display is still connected and the window's middle
/// is on it.
fn saved_bounds(cx: &App) -> Option<(Bounds<Pixels>, DisplayId)> {
    let v: serde_json::Value = serde_json::from_str(&crate::store::kv_get(BOUNDS_KEY)?).ok()?;
    let f = |k: &str| v.get(k).and_then(|x| x.as_f64()).map(|x| px(x as f32));
    let b = Bounds::new(point(f("x")?, f("y")?), size(f("w")?, f("h")?));
    if b.size.width < MIN_SIZE.width || b.size.height < MIN_SIZE.height {
        return None;
    }
    let display = match v.get("display").and_then(|d| d.as_str()) {
        Some(id) => cx.displays().into_iter().find(|d| d.uuid().is_ok_and(|u| u.to_string() == id))?,
        None => cx.primary_display()?,
    };
    display.bounds().contains(&b.center()).then(|| (b, display.id()))
}

/// The bottom right corner of the primary display.
fn default_bounds(cx: &App) -> Bounds<Pixels> {
    let size = DEFAULT_SIZE;
    let origin = cx
        .primary_display()
        .map(|d| {
            let b = d.bounds();
            point(
                b.origin.x + b.size.width - size.width - px(24.),
                b.origin.y + b.size.height - size.height - px(72.),
            )
        })
        .unwrap_or(point(px(80.), px(80.)));
    Bounds::new(origin, size)
}

pub fn handle(cx: &App) -> Option<AnyWindowHandle> {
    cx.try_global::<PipWindow>().and_then(|p| p.0.as_ref().map(|(handle, _)| *handle))
}

/// The main app window: any open window that isn't the picture-in-picture one.
/// Works while the app is minimized, hidden to the tray or behind another app,
/// when `cx.active_window()` is `None`.
pub fn main_window(cx: &App) -> Option<AnyWindowHandle> {
    let pip = handle(cx);
    cx.windows().into_iter().find(|w| Some(*w) != pip)
}

pub(crate) fn owner(cx: &App) -> Option<Entity<Player>> {
    cx.try_global::<PipWindow>().and_then(|p| p.0.as_ref().map(|(_, player)| player.clone()))
}

pub fn open(cx: &mut App) {
    open_pip(cx, true);
}

/// Automatic picture-in-picture: the player that moves to a PiP window when the
/// main window is minimized now (a video with a picture plays, no PiP window yet),
/// which the caller must leave playing.
pub(crate) fn auto_pip_player(cx: &App) -> Option<Entity<Player>> {
    if !crate::store::settings_snapshot().auto_pip || handle(cx).is_some() {
        return None;
    }
    let active = player(cx);
    let p = active.read(cx);
    (p.video.is_some() && !p.paused && !p.audio_only).then(|| active.clone())
}

/// The main window was minimized (`minimized`) or shown again. Minimizing opens
/// PiP when [`auto_pip_player`] has one, without taking the focus; showing the
/// window again closes a PiP window opened this way. Only minimizing counts, not
/// switching to another app, as in Chrome.
pub(crate) fn main_window_minimized(minimized: bool, cx: &mut App) {
    if !minimized {
        if auto_opened(cx) {
            if let Some(h) = handle(cx) {
                let _ = h.update(cx, |_, window, cx| close(window, cx));
            }
        }
        return;
    }
    if auto_pip_player(cx).is_none() {
        return;
    }
    open_pip(cx, false);
    if handle(cx).is_some() {
        cx.set_global(AutoOpened(true));
    }
}

fn open_pip(cx: &mut App, take_focus: bool) {
    cx.set_global(AutoOpened(false));
    let active = player(cx);
    if let Some(h) = handle(cx) {
        if owner(cx).as_ref() == Some(&active) {
            if !take_focus || h.update(cx, |_, window, _| window.activate_window()).is_ok() { return; }
        } else {
            let _ = h.update(cx, |_, window, cx| close(window, cx));
        }
    }
    let (bounds, display_id) = match saved_bounds(cx) {
        Some((b, display)) => (b, Some(display)),
        None => (default_bounds(cx), None),
    };
    let opts = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        display_id,
        titlebar: None,
        kind: WindowKind::PopUp,
        is_resizable: true,
        is_minimizable: false,
        // opened automatically, the app the user switched to keeps the focus
        focus: take_focus,
        window_min_size: Some(MIN_SIZE),
        // never the active window on macOS (see focus), which GPUI otherwise limits to ~30 fps
        inactive_frame_interval: None,
        // no 30 fps cap in the "power-saver" profile either (see main.rs)
        low_power_frame_interval: None,
        ..Default::default()
    };
    let res = gpui_kit::open_window(opts, cx, |window, cx| {
        let pl = active.clone();
        let view = cx.new(|cx| {
            let mut v = PlayerView::new(pl.clone(), false, cx);
            v.pip = true;
            v
        });
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        cx.new(|cx| {
            // saved a moment after the user stops moving or resizing it (not on every
            // step of a drag), and on close
            let _bounds = cx.observe_window_bounds(window, |this: &mut PipView, window, cx| {
                this.save_bounds = Some(cx.spawn_in(window, async move |_, cx| {
                    cx.background_executor().timer(std::time::Duration::from_millis(300)).await;
                    let _ = cx.update(|window, cx| save_bounds(window, cx));
                }));
            });
            PipView { view, player: pl, focus, _bounds, save_bounds: None, resize_aspect_ratio: None }
        })
    });
    match res {
        Ok((h, _)) => {
            cx.set_global(PipWindow(Some((h, active.clone()))));
            let _ = h.update(cx, |_, window, cx| {
                crate::idle_inhibit::set_pip_window(cx, Some(window));
            });
            active.update(cx, |p, cx| p.set_in_pip(true, cx));
        }
        Err(e) => toast(cx, crate::ui::friendly_error(&e.to_string())),
    }
    cx.refresh_windows();
}

pub fn close(window: &mut Window, cx: &mut App) {
    save_bounds(window, cx);
    clear(cx);
    window.remove_window();
    cx.refresh_windows();
}

fn clear(cx: &mut App) {
    let previous = owner(cx);
    cx.set_global(PipWindow(None));
    cx.set_global(AutoOpened(false));
    if let Some(previous) = previous {
        previous.update(cx, |p, cx| p.set_in_pip(false, cx));
    }
    crate::idle_inhibit::set_pip_window(cx, None);
    player(cx).update(cx, |p, cx| p.refresh_idle_guard(cx));
}

/// Starts moving the window under the pointer, as if its title bar was pressed.
/// GPUI's Windows backend has no `start_window_move`, so Windows asks the
/// system directly. The request is posted, not sent: the system's move loop
/// must start from the message loop, not inside this event handler (it calls
/// back into GPUI, which is busy handling the event).
pub(crate) fn begin_window_move(window: &Window) {
    #[cfg(windows)]
    {
        use raw_window_handle::{HasWindowHandle, RawWindowHandle};
        #[repr(C)]
        struct Pt {
            x: i32,
            y: i32,
        }
        #[link(name = "user32")]
        unsafe extern "system" {
            fn ReleaseCapture() -> i32;
            fn GetCursorPos(p: *mut Pt) -> i32;
            fn PostMessageW(hwnd: isize, msg: u32, wparam: usize, lparam: isize) -> i32;
        }
        const WM_NCLBUTTONDOWN: u32 = 0x00A1;
        const HTCAPTION: usize = 2;
        if let Ok(h) = HasWindowHandle::window_handle(window) {
            if let RawWindowHandle::Win32(w) = h.as_raw() {
                // SAFETY: plain Win32 calls on a live window owned by this process
                unsafe {
                    let mut p = Pt { x: 0, y: 0 };
                    GetCursorPos(&mut p);
                    let lparam = ((p.y as u16 as isize) << 16) | (p.x as u16 as isize);
                    ReleaseCapture();
                    PostMessageW(w.hwnd.get(), WM_NCLBUTTONDOWN, HTCAPTION, lparam);
                }
            }
        }
    }
    #[cfg(not(windows))]
    window.start_window_move();
}

/// The PiP window was closed some other way (e.g. Alt+F4): forget it so the
/// main window shows the video again.
pub fn window_closed(id: WindowId, cx: &mut App) {
    if handle(cx).is_some_and(|h| h.window_id() == id) {
        clear(cx);
        cx.refresh_windows();
    }
}

/// What the main window shows where the player sits: the video, or while
/// the PiP window plays it, a placeholder (like YouTube) so the picture
/// isn't drawn twice.
pub(super) fn main_surface(view: &Entity<PlayerView>, cx: &App) -> super::slot::SlotFollower {
    let content = if handle(cx).is_some() {
        placeholder().into_any_element()
    } else {
        view.clone().into_any_element()
    };
    super::slot::SlotFollower::new(cx, content)
}

fn placeholder() -> impl IntoElement {
    div()
        .size_full()
        .bg(black())
        .text_color(white())
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap_3()
        .child(icon("picture-in-picture").size_8().text_color(white()))
        .child(crate::i18n::t("Playing in picture-in-picture").to_string())
        .child(
            div()
                .id("return-from-pip")
                .px_4()
                .py_2()
                .rounded_full()
                .bg(hsla(0., 0., 1., 0.15))
                .hover(|s| s.bg(hsla(0., 0., 1., 0.25)))
                .cursor_pointer()
                .text_sm()
                .child(crate::i18n::t("Return to player").to_string())
                .on_click(|_, _, cx| {
                    if let Some(h) = handle(cx) {
                        let _ = h.update(cx, |_, window, cx| close(window, cx));
                    }
                }),
        )
}

impl PipView {
    /// The main window's playback keys, for when the PiP window has the focus.
    fn on_key(&mut self, ev: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let m = &ev.keystroke.modifiers;
        if m.control || m.platform || m.alt {
            return;
        }
        let k = super::app::shortcut_key(&ev.keystroke.key);
        if k == "escape" {
            close(window, cx);
            return;
        }
        let key = match ev.keystroke.key_char.as_deref() {
            Some(c @ ("-" | "+" | "<" | ">")) => c,
            _ => k,
        };
        let step = crate::store::settings_snapshot().seek_step;
        let handled = self.player.update(cx, |pl, cx| {
            if pl.video.is_none() {
                return false;
            }
            match (key, m.shift) {
                ("space", _) | ("k", false) => {
                    if !ev.is_held {
                        pl.toggle_pause_with_feedback(cx);
                    }
                }
                ("j", false) => pl.seek_by_with_feedback(-10.0, cx),
                ("l", false) => pl.seek_by_with_feedback(10.0, cx),
                ("left" | "right", _) => pl.seek_by_with_feedback(if key == "left" { -step } else { step }, cx),
                ("up" | "down", _) => {
                    pl.set_volume(pl.volume + if key == "up" { 5.0 } else { -5.0 });
                    pl.show_keyboard_feedback(KeyboardFeedback::Volume(pl.volume), cx);
                }
                ("m", false) => pl.toggle_mute_with_feedback(cx),
                ("," | "." | "=", true) | ("<" | ">" | "-" | "+", _) => {
                    pl.step_speed_with_feedback(matches!(key, "." | "=" | ">" | "+"), cx);
                }
                _ => return false,
            }
            cx.notify();
            true
        });
        if handled {
            cx.stop_propagation();
        }
    }
}

impl Render for PipView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let locked = crate::store::settings_snapshot().pip_lock_aspect_ratio;
        let desired_ratio = locked.then(|| pip_video_aspect_ratio(self.player.read(cx).video_size));
        // Windows enforces this ratio before each native resize frame is accepted.
        window.set_resize_aspect_ratio(desired_ratio);
        let ratio_changed = match (self.resize_aspect_ratio, desired_ratio) {
            (None, None) => false,
            (Some(old), Some(new)) => (old - new).abs() > 0.001,
            _ => true,
        };
        if ratio_changed {
            if let Some(ratio) = desired_ratio {
                let bounds = window.bounds();
                let display_size = window.display(cx).map(|display| display.bounds().size).unwrap_or(bounds.size);
                let max_width = (f32::from(display_size.width) - 32.0).max(f32::from(MIN_SIZE.width));
                let max_height = (f32::from(display_size.height) - 64.0).max(f32::from(MIN_SIZE.height));
                let (width, height) = locked_pip_size(
                    f32::from(bounds.size.width),
                    ratio,
                    max_width,
                    max_height,
                );
                if (f32::from(bounds.size.width) - width).abs() > 1.0
                    || (f32::from(bounds.size.height) - height).abs() > 1.0
                {
                    // A single deliberate fit for a new stream or setting change, never
                    // a correction loop while the pointer is moving.
                    window.resize(size(px(width.round()), px(height.round())));
                }
            }
            self.resize_aspect_ratio = desired_ratio;
        }

        // the player's right-click menu opens here, at the pointer (#280)
        let menu = crate::ui::app::menu_element(window, cx);
        div()
            .id("pip")
            .group("pip")
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::on_key))
            .on_mouse_down(MouseButton::Left, cx.listener(|this, _, window, cx| window.focus(&this.focus, cx)))
            .relative()
            .size_full()
            .bg(black())
            .child(self.view.clone())
            // top strip: the mini player's expand button, drag to move, close button
            .child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .right_0()
                    .h(px(32.))
                    .flex()
                    .items_center()
                    .justify_end()
                    .invisible()
                    .group_hover("pip", |s| s.visible())
                    .bg(linear_gradient(
                        180.,
                        linear_color_stop(hsla(0., 0., 0., 0.6), 0.),
                        linear_color_stop(hsla(0., 0., 0., 0.), 1.),
                    ))
                    .child(div().pl_1().child(crate::player::view::expand_button(self.player.clone())))
                    .child(
                        div()
                            .id("pip-drag")
                            .flex_1()
                            .h_full()
                            .window_control_area(WindowControlArea::Drag),
                    )
                    .child(
                        div()
                            .id("pip-close")
                            .flex()
                            .items_center()
                            .justify_center()
                            .size(px(32.))
                            .cursor_pointer()
                            .hover(|s| s.bg(hsla(0., 0., 1., 0.15)))
                            .child(icon("x").size_4().text_color(white()))
                            .on_click(|_, window, cx| {
                                cx.stop_propagation();
                                close(window, cx);
                            }),
                    ),
            )
            .children(menu)
    }
}

#[cfg(test)]
mod aspect_ratio_tests {
    use super::{locked_pip_size, pip_video_aspect_ratio};

    fn close(a: f32, b: f32) -> bool { (a - b).abs() < 0.1 }

    #[test]
    fn video_ratio_uses_actual_display_dimensions() {
        assert!(close(pip_video_aspect_ratio((1920.0,1080.0)),16.0/9.0));
        assert!(close(pip_video_aspect_ratio((1440.0,1080.0)),4.0/3.0));
        assert!(close(pip_video_aspect_ratio((1080.0,1920.0)),9.0/16.0));
    }

    #[test]
    fn invalid_dimensions_fall_back_to_widescreen() {
        assert!(close(pip_video_aspect_ratio((0.0,0.0)),16.0/9.0));
        assert!(close(pip_video_aspect_ratio((f64::NAN,1080.0)),16.0/9.0));
    }

    #[test]
    fn one_time_fit_matches_wide_portrait_and_ultrawide_video() {
        for ratio in [16.0/9.0, 9.0/16.0, 21.0/9.0, 4.0/3.0] {
            let (width,height)=locked_pip_size(600.0,ratio,1600.0,900.0);
            assert!(close(width/height,ratio));
            assert!(width<=1600.0 && height<=900.0);
        }
    }
}
