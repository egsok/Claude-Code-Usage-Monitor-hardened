use super::*;
use windows::Win32::UI::Input::KeyboardAndMouse::{TME_NONCLIENT, TME_QUERY};

pub(super) fn surface_index_for_window(state: &AppState, hwnd: HWND) -> Option<usize> {
    if let Some(copy) = state
        .managed_windows
        .iter()
        .find(|copy| copy.hwnd.to_hwnd() == hwnd)
    {
        return Some(copy.surface_index);
    }
    unmanaged_surface_index(state, hwnd)
}

pub(super) fn unmanaged_surface_index(state: &AppState, hwnd: HWND) -> Option<usize> {
    if state.surface_hwnd.to_hwnd() == hwnd {
        return Some(0);
    }
    if let Some(index) = state
        .mirror_hwnds
        .iter()
        .position(|window| window.to_hwnd() == hwnd)
    {
        return Some(index + 1);
    }
    state
        .desktop_hwnds
        .iter()
        .position(|window| window.is_some_and(|window| window.to_hwnd() == hwnd))
}

pub(super) fn mouse_client_point(lparam: LPARAM) -> (f64, f64) {
    let packed = lparam.0 as u32;
    let x = (packed as u16 as i16) as f64;
    let y = ((packed >> 16) as u16 as i16) as f64;
    (x, y)
}

pub(super) fn mouse_target_at(hwnd: HWND, lparam: LPARAM) -> Option<(usize, String)> {
    let state = lock_state();
    let state = state.as_ref()?;
    let surface_index = surface_index_for_window(state, hwnd)?;
    let mut theme = effective_theme_from_state(state)?;
    let copy = state
        .managed_windows
        .iter()
        .find(|copy| copy.hwnd.to_hwnd() == hwnd);
    if let Some(copy) = copy {
        theme = managed::copy_theme(&theme, copy);
    }
    let scale = copy
        .filter(|copy| copy.monitor_id.is_some())
        .map_or_else(
            || theme_surface_scale(&theme, surface_index),
            |copy| copy.dpi as f64 / 96.0,
        )
        .max(0.01);
    let runtime = theme_runtime_for_surface(&theme, surface_index, theme_runtime_from_state(state));
    let (x, y) = mouse_client_point(lparam);
    let object_id = theme_engine::hit_test_mouse_event(
        &theme,
        surface_index,
        x / scale,
        y / scale,
        state.data.as_ref(),
        runtime,
    )?;
    Some((surface_index, object_id))
}

pub(super) fn mouse_handler_exists(
    surface_index: usize,
    object_id: &str,
    event: MouseEventKind,
) -> bool {
    let state = lock_state();
    state.as_ref().is_some_and(|state| {
        state.active_theme.as_ref().is_some_and(|theme| {
            theme_engine::mouse_event_script(theme, surface_index, object_id, event).is_some()
        })
    })
}

pub(super) fn dispatch_mouse_event_at(
    menu_source: managed::MenuSource,
    surface_index: usize,
    object_id: &str,
    event: MouseEventKind,
) -> bool {
    let source = {
        let state = lock_state();
        let Some(state) = state.as_ref() else {
            return false;
        };
        let Some(theme) = state.active_theme.as_ref() else {
            return false;
        };
        let Some(source) = theme_engine::mouse_event_script(theme, surface_index, object_id, event)
            .map(str::to_string)
        else {
            return false;
        };
        source
    };
    execute_mouse_action_source(menu_source, surface_index, object_id, &source)
}

pub(super) fn execute_mouse_action_source(
    menu_source: managed::MenuSource,
    surface_index: usize,
    object_id: &str,
    source: &str,
) -> bool {
    let result = {
        let mut state = lock_state();
        let Some(state) = state.as_mut() else {
            return false;
        };
        let Some(theme) = state.active_theme.clone() else {
            return false;
        };
        let data = state.data.clone();
        let runtime =
            theme_runtime_for_surface(&theme, surface_index, theme_runtime_from_state(state));
        theme_engine::execute_mouse_actions(
            &theme,
            surface_index,
            object_id,
            source,
            data.as_ref(),
            runtime,
            &mut state.mouse_action_overrides,
        )
    };
    match result {
        Ok(effects) => {
            render_layered();
            let owner = lock_state()
                .as_ref()
                .map(|state| state.hwnd.to_hwnd())
                .unwrap_or_default();
            sync_tray_icon(owner);
            for effect in effects {
                match effect {
                    MouseActionEffect::ShowDashboard => {
                        crate::dashboard::show(controller_for(owner))
                    }
                    MouseActionEffect::ToggleDashboard => {
                        crate::dashboard::toggle(controller_for(owner))
                    }
                    MouseActionEffect::OpenUrl(url) => {
                        open_web_url(owner, &url, "mouse action URL could not be opened")
                    }
                    MouseActionEffect::ShowContextMenu(menu) => show_context_menu_document(
                        menu_source,
                        menu.as_deref(),
                        Some((surface_index, object_id.to_string())),
                    ),
                }
            }
            true
        }
        Err(error) => {
            diagnose::log(format!(
                "mouse action failed surface={surface_index} layer={object_id}: {error}"
            ));
            false
        }
    }
}

impl MouseTarget {
    pub(super) fn at(menu_source: managed::MenuSource, lparam: LPARAM) -> Option<Self> {
        let (surface_index, object_id) = mouse_target_at(menu_source.hwnd.to_hwnd(), lparam)?;
        Some(Self {
            menu_source,
            surface_index,
            object_id,
        })
    }

    pub(super) fn tray(hwnd: HWND, surface_index: usize, object_id: String) -> Self {
        // Tray messages can be forwarded through a managed surface.
        Self {
            menu_source: managed::MenuSource::global(hwnd),
            surface_index,
            object_id,
        }
    }

    pub(super) fn handles(&self, event: MouseEventKind) -> bool {
        mouse_handler_exists(self.surface_index, &self.object_id, event)
    }

    pub(super) fn dispatch(&self, event: MouseEventKind) -> bool {
        dispatch_mouse_event_at(self.menu_source, self.surface_index, &self.object_id, event)
    }
}

pub(super) fn schedule_or_dispatch_click(target: MouseTarget) {
    if !target.handles(MouseEventKind::Click) {
        return;
    }
    if target.handles(MouseEventKind::DoubleClick) {
        let owner = {
            let mut state = lock_state();
            let Some(state) = state.as_mut() else {
                return;
            };
            state.pending_mouse_click = Some(target);
            state.hwnd.to_hwnd()
        };
        unsafe {
            let _ = kill_controller_timer(Some(owner), TIMER_MOUSE_CLICK);
            set_controller_timer(
                Some(owner),
                TIMER_MOUSE_CLICK,
                GetDoubleClickTime().max(1),
                None,
            );
        }
    } else {
        let _ = target.dispatch(MouseEventKind::Click);
    }
}

pub(super) fn dispatch_double_click(target: MouseTarget) {
    if !target.handles(MouseEventKind::DoubleClick) {
        return;
    }
    let owner = {
        let mut state = lock_state();
        let Some(state) = state.as_mut() else {
            return;
        };
        state.pending_mouse_click = None;
        state.suppress_next_left_up = true;
        state.hwnd.to_hwnd()
    };
    unsafe {
        let _ = kill_controller_timer(Some(owner), TIMER_MOUSE_CLICK);
    }
    let _ = target.dispatch(MouseEventKind::DoubleClick);
}

pub(super) fn update_mouse_hover(hwnd: HWND, lparam: LPARAM) {
    let Some(source) = managed::MenuSource::for_window(hwnd) else {
        return;
    };
    track_mouse_hover_with(hwnd, widget_tooltip::visible_for(hwnd), |tracking| unsafe {
        TrackMouseEvent(tracking)
    });
    for _ in 0..4 {
        let target = MouseTarget::at(source, lparam);
        let previous = {
            let mut state = lock_state();
            let Some(state) = state.as_mut() else {
                return;
            };
            if state.hovered_mouse_layer == target {
                return;
            }
            std::mem::replace(&mut state.hovered_mouse_layer, target.clone())
        };
        if let Some(previous) = previous {
            let _ = previous.dispatch(MouseEventKind::MouseLeave);
        }
        if let Some(target) = target {
            let _ = target.dispatch(MouseEventKind::MouseEnter);
        }
    }
    diagnose::log("mouse enter/leave actions did not stabilize after four transitions");
    if let Some(state) = lock_state().as_mut() {
        state.hovered_mouse_layer = None;
    }
}

fn track_mouse_hover_with(
    hwnd: HWND,
    tooltip_visible: bool,
    mut track: impl FnMut(&mut TRACKMOUSEEVENT) -> windows::core::Result<()>,
) {
    let mut tracking = TRACKMOUSEEVENT {
        cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
        dwFlags: TME_QUERY,
        ..Default::default()
    };
    let active = if track(&mut tracking).is_ok()
        && tracking.hwndTrack == hwnd
        && !tracking.dwFlags.contains(TME_NONCLIENT)
    {
        tracking.dwFlags
    } else {
        Default::default()
    };
    let desired = if tooltip_visible {
        TME_LEAVE
    } else {
        TME_LEAVE | TME_HOVER
    };
    let missing = desired & !active;
    if missing.0 != 0 {
        // Re-requesting TME_HOVER resets its timer, even for synthetic mouse
        // moves caused by repainting/repositioning a stationary widget. Let
        // Windows keep the hover rectangle and deadline until hover or leave.
        tracking.dwFlags = missing;
        tracking.hwndTrack = hwnd;
        tracking.dwHoverTime = HOVER_DEFAULT;
        let _ = track(&mut tracking);
    }
}

pub(super) fn clear_mouse_hover(hwnd: HWND) {
    let source = managed::MenuSource::for_window(hwnd);
    widget_tooltip::hide_for(hwnd);
    let previous = {
        let mut state = lock_state();
        let Some(state) = state.as_mut() else {
            return;
        };
        let surface = surface_index_for_window(state, hwnd);
        if state.hovered_mouse_layer.as_ref().is_none_or(|hovered| {
            Some(hovered.menu_source) != source || Some(hovered.surface_index) != surface
        }) {
            return;
        }
        state.hovered_mouse_layer.take()
    };
    if let Some(previous) = previous {
        let _ = previous.dispatch(MouseEventKind::MouseLeave);
    }
}

pub(super) fn update_tray_mouse_hover(target: MouseTarget) {
    let hwnd = target.menu_source.hwnd.to_hwnd();
    let previous = {
        let mut guard = lock_state();
        let Some(state) = guard.as_mut() else {
            return;
        };
        if state.hovered_mouse_layer.as_ref() == Some(&target) {
            drop(guard);
            unsafe {
                set_controller_timer(Some(hwnd), TIMER_TRAY_HOVER, 100, None);
            }
            return;
        }
        state.hovered_mouse_layer.replace(target.clone())
    };
    if let Some(previous) = previous {
        let _ = previous.dispatch(MouseEventKind::MouseLeave);
    }
    let _ = target.dispatch(MouseEventKind::MouseEnter);
    unsafe {
        set_controller_timer(Some(hwnd), TIMER_TRAY_HOVER, 100, None);
    }
}

pub(super) fn clear_tray_mouse_hover_if_left(hwnd: HWND) {
    let hovered = {
        let state = lock_state();
        let Some(state) = state.as_ref() else {
            return;
        };
        state.hovered_mouse_layer.clone().map(|target| {
            let is_tray = state.active_theme.as_ref().is_some_and(|theme| {
                theme
                    .surfaces
                    .get(target.surface_index)
                    .is_some_and(|surface| {
                        surface
                            .placement
                            .nest
                            .resolve(surface.placement.reference.region)
                            == SurfaceNest::TrayIcon
                    })
            });
            (target, is_tray)
        })
    };
    let Some((target, true)) = hovered else {
        unsafe {
            let _ = kill_controller_timer(Some(hwnd), TIMER_TRAY_HOVER);
        }
        return;
    };
    if tray_icon::cursor_over_themed_icon(controller_for(hwnd), target.surface_index) {
        return;
    }
    let previous = lock_state().as_mut().and_then(|state| {
        (state.hovered_mouse_layer.as_ref() == Some(&target))
            .then(|| state.hovered_mouse_layer.take())
            .flatten()
    });
    unsafe {
        let _ = kill_controller_timer(Some(hwnd), TIMER_TRAY_HOVER);
    }
    if let Some(previous) = previous {
        let _ = previous.dispatch(MouseEventKind::MouseLeave);
    }
}

/// Answer WM_SETCURSOR without DefWindowProc. For a child surface it first
/// sends WM_SETCURSOR to the parent, which for a taskbar-hosted surface is a
/// synchronous call into Explorer on every mouse move.
pub(super) unsafe fn set_surface_cursor(hwnd: HWND) {
    let cursor = if surface_cursor_is_clickable(hwnd) {
        IDC_HAND
    } else {
        IDC_ARROW
    };
    SetCursor(Some(LoadCursorW(None, cursor).unwrap_or_default()));
}

unsafe fn surface_cursor_is_clickable(hwnd: HWND) -> bool {
    let mut point = POINT::default();
    if GetCursorPos(&mut point).is_err() {
        return false;
    }
    let mut client = [point];
    MapWindowPoints(None, Some(hwnd), &mut client);
    let packed = ((client[0].y as u32 & 0xffff) << 16) | (client[0].x as u32 & 0xffff);
    let Some((surface, object)) = mouse_target_at(hwnd, LPARAM(packed as isize)) else {
        return false;
    };
    [
        MouseEventKind::Click,
        MouseEventKind::DoubleClick,
        MouseEventKind::RightClick,
    ]
    .into_iter()
    .any(|event| mouse_handler_exists(surface, &object, event))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repeated_mouse_moves_preserve_the_pending_hover_deadline() {
        let hwnd = HWND(std::ptr::dangling_mut());
        let mut active = TRACKMOUSEEVENT::default();
        let mut deadline = None;
        // Model Win32's documented timer reset on each TME_HOVER request.
        // Repaints can generate mouse moves even with a stationary cursor.
        for elapsed in (0..=500).step_by(50) {
            track_mouse_hover_with(hwnd, false, |tracking| {
                if tracking.dwFlags == TME_QUERY {
                    tracking.hwndTrack = active.hwndTrack;
                    tracking.dwFlags = active.dwFlags;
                } else {
                    assert_eq!(tracking.dwHoverTime, HOVER_DEFAULT);
                    if tracking.dwFlags.contains(TME_HOVER) {
                        deadline = Some(elapsed + 400);
                    }
                    active.hwndTrack = tracking.hwndTrack;
                    active.dwFlags |= tracking.dwFlags;
                }
                Ok(())
            });
        }
        assert_eq!(deadline, Some(400), "mouse moves postponed the hover");
        assert_eq!(active.dwFlags, TME_HOVER | TME_LEAVE);
    }

    #[test]
    fn hover_tracking_rearms_after_hover_leave_and_window_changes() {
        let hwnd = HWND(std::ptr::dangling_mut());
        let mirror = HWND(2 as *mut _);
        for (tracked, active, visible, expected) in [
            // A visible tooltip needs leave notifications, without rearming hover.
            (hwnd, TME_LEAVE, true, None),
            (hwnd, TME_HOVER | TME_LEAVE, true, None),
            // Windows cancels hover after delivering WM_MOUSEHOVER. A dismissed
            // popup can be shown again on a later mouse move.
            (hwnd, TME_LEAVE, false, Some(TME_HOVER)),
            // Adding leave tracking must not reset an existing hover timer.
            (hwnd, TME_HOVER, false, Some(TME_LEAVE)),
            // WM_MOUSELEAVE cancels all tracking; re-entry needs both flags.
            (hwnd, Default::default(), false, Some(TME_HOVER | TME_LEAVE)),
            // Tracking another surface or its nonclient area is not reusable.
            (
                mirror,
                TME_HOVER | TME_LEAVE,
                false,
                Some(TME_HOVER | TME_LEAVE),
            ),
            (
                hwnd,
                TME_NONCLIENT | TME_HOVER | TME_LEAVE,
                false,
                Some(TME_HOVER | TME_LEAVE),
            ),
        ] {
            let mut requests = Vec::new();
            track_mouse_hover_with(hwnd, visible, |tracking| {
                if tracking.dwFlags == TME_QUERY {
                    tracking.hwndTrack = tracked;
                    tracking.dwFlags = active;
                } else {
                    assert_eq!(tracking.hwndTrack, hwnd);
                    requests.push(tracking.dwFlags);
                }
                Ok(())
            });
            assert_eq!(requests, expected.into_iter().collect::<Vec<_>>());
        }
    }

    #[test]
    fn failed_tracking_query_still_arms_hover() {
        let hwnd = HWND(std::ptr::dangling_mut());
        let mut requested = false;
        track_mouse_hover_with(hwnd, false, |tracking| {
            if tracking.dwFlags == TME_QUERY {
                return Err(windows::core::Error::from_hresult(E_FAIL));
            }
            assert_eq!(tracking.hwndTrack, hwnd);
            assert_eq!(tracking.dwFlags, TME_HOVER | TME_LEAVE);
            requested = true;
            Ok(())
        });
        assert!(requested);
    }
}
