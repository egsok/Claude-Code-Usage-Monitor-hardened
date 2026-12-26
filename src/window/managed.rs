//! Selected-monitor copies of one authored taskbar root. The controller never becomes a shell child.
use super::*;

#[derive(Clone)]
pub(super) struct ManagedWindow {
    pub hwnd: SendHwnd,
    instance: u64,
    pub surface_index: usize,
    pub monitor_id: Option<String>,
    pub temporary: bool,
    pub dpi: u32,
    pub display_index: usize,
    pub offset_dip: i32,
    left_offset_dip: Option<i32>,
    parent: Option<SendHwnd>,
    auto_ejected: bool,
    drag: Option<Drag>,
}

// The controller can outlive a popup's originating copy. A recycled HWND must
// never turn a per-copy reset into a reset of a different copy or all displays.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct MenuSource {
    pub hwnd: SendHwnd,
    instance: Option<u64>,
}

impl ManagedWindow {
    fn reuse_window(&mut self, previous: Self) {
        self.hwnd = previous.hwnd;
        self.instance = previous.instance;
        self.drag = previous.drag;
        self.auto_ejected = previous.auto_ejected;
    }

    fn menu_source(&self) -> MenuSource {
        MenuSource {
            hwnd: self.hwnd,
            instance: Some(self.instance),
        }
    }
}

impl MenuSource {
    pub(super) fn global(hwnd: HWND) -> Self {
        Self {
            hwnd: SendHwnd::from_hwnd(hwnd),
            instance: None,
        }
    }

    pub(super) fn for_window(hwnd: HWND) -> Option<Self> {
        Self::from_state(lock_state().as_ref()?, hwnd)
    }

    fn from_state(state: &AppState, hwnd: HWND) -> Option<Self> {
        state
            .managed_windows
            .iter()
            .find(|c| c.hwnd.to_hwnd() == hwnd)
            .map(ManagedWindow::menu_source)
            .or_else(|| unmanaged_surface_index(state, hwnd).map(|_| Self::global(hwnd)))
    }

    // Only an explicitly global command can resolve to Ok(None).
    fn resolve(self, copies: &[ManagedWindow]) -> Result<Option<&ManagedWindow>, ()> {
        if self.instance.is_none() {
            return Ok(None);
        }
        copies
            .iter()
            .find(|c| c.menu_source() == self)
            .map(Some)
            .ok_or(())
    }

    fn alive(self) -> bool {
        self.instance.is_none() || lifecycle::surface_alive(self.hwnd.to_hwnd())
    }

    pub(super) fn active(self) -> bool {
        self.alive()
            && lock_state()
                .as_ref()
                .is_some_and(|s| self.resolve(&s.managed_windows).is_ok())
    }
}

#[derive(Clone)]
struct Drag {
    cursor: POINT,
    origin: RECT,
    dock: Option<(RECT, Option<RECT>)>,
    moved: bool,
}

pub(super) fn primary_surface(theme: &ThemeDocument) -> Option<usize> {
    theme.surfaces.iter().position(|surface| {
        surface
            .placement
            .nest
            .resolve(surface.placement.reference.region)
            == SurfaceNest::Taskbar
    })
}

pub(super) fn primary_index(state: &AppState) -> Option<usize> {
    state.active_theme.as_ref().and_then(primary_surface)
}

pub(super) fn is_managed_index(index: usize) -> bool {
    lock_state().as_ref().and_then(primary_index) == Some(index)
}

pub(super) unsafe fn create_primary_surface() -> HWND {
    let instance = GetModuleHandleW(PCWSTR::null()).unwrap();
    let class = windows::core::w!("CCUMHardenedUpstream2PrimarySurface");
    let wc = WNDCLASSEXW {
        cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
        style: CS_DBLCLKS,
        lpfnWndProc: Some(primary_proc),
        hInstance: HINSTANCE(instance.0),
        hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
        lpszClassName: class,
        ..Default::default()
    };
    RegisterClassExW(&wc);
    CreateWindowExW(
        WS_EX_TOOLWINDOW | WS_EX_LAYERED | WS_EX_NOACTIVATE,
        class,
        windows::core::w!("Limitik"),
        WS_POPUP,
        0,
        0,
        1,
        1,
        None,
        None,
        Some(HINSTANCE(instance.0)),
        None,
    )
    .unwrap_or_default()
}

unsafe extern "system" fn primary_proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match msg {
        WM_DESTROY => {
            lifecycle::surface_destroyed(hwnd);
            LRESULT(0)
        }
        WM_CLOSE => {
            let _ = ShowWindow(hwnd, SW_HIDE);
            LRESULT(0)
        }
        WM_COMMAND => {
            let owner = lock_state().as_ref().map(|s| s.hwnd.to_hwnd());
            if let Some(owner) = owner {
                let _ = PostMessageW(Some(owner), msg, w, l);
            }
            LRESULT(0)
        }
        WM_MOUSEACTIVATE | WM_MOUSEWHEEL | WM_MOUSEHWHEEL | WM_APPCOMMAND | WM_CONTEXTMENU
        | WM_MOUSEHOVER | WM_NCHITTEST | WM_PAINT | WM_ERASEBKGND | WM_SETCURSOR
        | WM_LBUTTONDOWN | WM_MOUSEMOVE | WM_MOUSELEAVE | WM_LBUTTONUP | WM_LBUTTONDBLCLK
        | WM_RBUTTONUP | WM_CAPTURECHANGED => wnd_proc(hwnd, msg, w, l),
        WM_DISPLAYCHANGE | WM_DPICHANGED_MSG | WM_SETTINGCHANGE => {
            let owner = lock_state().as_ref().map(|s| s.hwnd.to_hwnd());
            if let Some(owner) = owner {
                let _ = PostMessageW(
                    Some(owner),
                    native_interop::WM_APP_TRAY_REPOSITION,
                    WPARAM(0),
                    LPARAM(0),
                );
            }
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, w, l),
    }
}

pub(super) fn refresh_topology() {
    let discovered = match monitors::enumerate() {
        Ok(monitors) => monitors,
        Err(error) => {
            diagnose::log(format!("keeping previous monitor topology: {error}"));
            return;
        }
    };
    let changed = {
        let mut state = lock_state();
        let Some(s) = state.as_mut() else {
            return;
        };
        s.monitors = discovered;
        let old = s.monitor_settings.clone();
        monitors::migrate_primary(&mut s.monitor_settings, &s.monitors, s.tray_offset);
        for monitor in &s.monitors {
            if let Some(saved) = s.monitor_settings.iter_mut().find(|m| m.id == monitor.id) {
                saved.name = monitor.name.clone();
            } else {
                s.monitor_settings.push(MonitorSetting {
                    id: monitor.id.clone(),
                    name: monitor.name.clone(),
                    enabled: false,
                    offset_dip: 0,
                    left_offset_dip: None,
                });
            }
        }
        old != s.monitor_settings
    };
    if changed {
        save_state_settings();
    }
}

fn window_alive(hwnd: HWND, parent: Option<SendHwnd>) -> bool {
    unsafe {
        IsWindow(Some(hwnd)).as_bool()
            && parent.is_none_or(|parent| {
                IsWindow(Some(parent.to_hwnd())).as_bool()
                    && GetParent(hwnd).ok() == Some(parent.to_hwnd())
            })
    }
}

pub(super) fn recover_theme_windows() {
    let (primary, mirrors) = {
        let state = lock_state();
        let Some(s) = state.as_ref() else {
            return;
        };
        (s.surface_hwnd, s.mirror_hwnds.clone())
    };
    if !window_alive(primary.to_hwnd(), None) {
        let replacement = unsafe { create_primary_surface() };
        if let Some(s) = lock_state().as_mut() {
            s.surface_hwnd = SendHwnd::from_hwnd(replacement);
        }
        diagnose::log(format!(
            "primary themed surface recovered hwnd={replacement:?}; controller retained"
        ));
    }
    for (index, window) in mirrors.iter().enumerate() {
        if !window_alive(window.to_hwnd(), None) {
            let replacement = unsafe { create_mirror_window() };
            if let Some(slot) = lock_state()
                .as_mut()
                .and_then(|s| s.mirror_hwnds.get_mut(index))
            {
                *slot = SendHwnd::from_hwnd(replacement);
            }
        }
    }
}

fn taskbar_offsets(settings: &[MonitorSetting], id: &str, temporary: bool) -> (i32, Option<i32>) {
    settings
        .iter()
        .find(|saved| !temporary && saved.id == id)
        .map_or((0, None), |saved| (saved.offset_dip, saved.left_offset_dip))
}

pub(super) fn reconcile() {
    let displays = native_interop::find_monitors();
    let scales = displays
        .iter()
        .copied()
        .map(monitor_scale)
        .collect::<Vec<_>>();
    let (desired, old) = {
        let mut state = lock_state();
        let Some(s) = state.as_mut() else {
            return;
        };
        let desired = if let Some(surface_index) = primary_index(s) {
            if s.managed_placement
                .as_ref()
                .is_some_and(|p| p.nest == "floating")
            {
                let display_index = s
                    .managed_placement
                    .as_ref()
                    .and_then(|p| {
                        displays.iter().position(|d| {
                            p.screen_x >= d.rect.left
                                && p.screen_x < d.rect.right
                                && p.screen_y >= d.rect.top
                                && p.screen_y < d.rect.bottom
                        })
                    })
                    .unwrap_or(0);
                let dpi = (scales.get(display_index).copied().unwrap_or(1.0) * 96.0).round() as u32;
                vec![ManagedWindow {
                    hwnd: SendHwnd(0),
                    instance: 0,
                    surface_index,
                    monitor_id: None,
                    temporary: false,
                    dpi,
                    display_index,
                    offset_dip: 0,
                    left_offset_dip: None,
                    parent: None,
                    auto_ejected: false,
                    drag: None,
                }]
            } else {
                monitors::selected_taskbars(&s.monitor_settings, &s.monitors)
                    .into_iter()
                    .filter_map(|(index, temporary)| {
                        let m = &s.monitors[index];
                        let (offset, left_offset_dip) =
                            taskbar_offsets(&s.monitor_settings, &m.id, temporary);
                        // Both discovery functions use primary, left, top ordering, but match geometry
                        // instead of assuming an enumeration index is stable between the two snapshots.
                        let display_index = displays.iter().position(|d| d.rect == m.rect)?;
                        Some(ManagedWindow {
                            hwnd: SendHwnd(0),
                            instance: 0,
                            surface_index,
                            monitor_id: Some(m.id.clone()),
                            temporary,
                            dpi: m.dpi,
                            display_index,
                            offset_dip: offset,
                            left_offset_dip,
                            parent: m.taskbar.map(|bar| SendHwnd::from_hwnd(bar.hwnd)),
                            auto_ejected: false,
                            drag: None,
                        })
                    })
                    .collect()
            }
        } else {
            Vec::new()
        };
        (desired, std::mem::take(&mut s.managed_windows))
    };
    let mut old = old;
    let mut result = Vec::new();
    for mut copy in desired {
        if copy
            .parent
            .is_some_and(|parent| unsafe { !IsWindow(Some(parent.to_hwnd())).as_bool() })
        {
            continue;
        }
        if let Some(index) = old.iter().position(|window| {
            window.monitor_id == copy.monitor_id
                && window.surface_index == copy.surface_index
                && window.temporary == copy.temporary
                && window.parent == copy.parent
                && window_alive(
                    window.hwnd.to_hwnd(),
                    if window.auto_ejected {
                        None
                    } else {
                        window.parent
                    },
                )
        }) {
            copy.reuse_window(old.remove(index));
        } else {
            let window = unsafe { create_mirror_window() };
            if window.is_invalid() {
                continue;
            }
            static NEXT_INSTANCE: std::sync::atomic::AtomicU64 =
                std::sync::atomic::AtomicU64::new(1);
            copy.instance = NEXT_INSTANCE.fetch_add(1, Ordering::Relaxed);
            copy.hwnd = SendHwnd::from_hwnd(window);
            diagnose::log(format!(
                "managed copy created hwnd={window:?} monitor={:?} dpi={} temporary={} surface={}",
                copy.monitor_id, copy.dpi, copy.temporary, copy.surface_index
            ));
        }
        result.push(copy);
    }
    if let Some(s) = lock_state().as_mut() {
        s.managed_windows = result;
    }
    for copy in old {
        diagnose::log(format!(
            "managed copy retired hwnd={:?} monitor={:?}",
            copy.hwnd.to_hwnd(),
            copy.monitor_id
        ));
        unsafe {
            let _ = DestroyWindow(copy.hwnd.to_hwnd());
        }
    }
}

fn taskbar_placement(copy: &ManagedWindow, horizontal: bool) -> theme_engine::Placement {
    if let Some(left) = copy.left_offset_dip.filter(|_| horizontal) {
        return positioning::taskbar_dock_placement(copy.display_index, left, 1.0, true);
    }
    let mut placement =
        positioning::dock_placement(copy.display_index, copy.offset_dip, 1.0, horizontal);
    placement.clamp_taskbar_drag = true;
    placement
}

pub(super) fn copy_theme(theme: &ThemeDocument, copy: &ManagedWindow) -> ThemeDocument {
    let mut view = theme.clone();
    let surface = &mut view.surfaces[copy.surface_index];
    if copy.monitor_id.is_some() {
        surface.placement = taskbar_placement(copy, taskbar_is_horizontal(copy.display_index));
    }
    if copy.surface_index == 0 {
        view.placement = surface.placement.clone();
    }
    view
}

pub(super) fn render(theme: &ThemeDocument, data: Option<&AppUsageData>, runtime: ThemeRuntime) {
    let (copies, visible, auto_eject) = {
        let state = lock_state();
        let Some(s) = state.as_ref() else {
            return;
        };
        (
            s.managed_windows.clone(),
            s.managed_visible,
            s.taskbar_auto_eject && !s.lock_taskbar,
        )
    };
    for copy in copies {
        let hwnd = copy.hwnd.to_hwnd();
        if copy.drag.as_ref().is_some_and(|d| d.moved) {
            continue;
        }
        let view = copy_theme(theme, &copy);
        let index = copy.surface_index;
        let runtime = theme_runtime_for_surface(&view, index, runtime);
        let scale = if copy.monitor_id.is_some() {
            copy.dpi as f64 / 96.0
        } else {
            theme_surface_scale(&view, index)
        };
        if !visible || !theme_engine::surface_should_render(&view, index, data, runtime) {
            unsafe {
                let _ = ShowWindow(hwnd, SW_HIDE);
            }
            continue;
        }
        let rendered = theme_engine::render_theme_surface_with_runtime_at_scale(
            &view, index, data, runtime, scale,
        );
        let mut positioned = theme_for_surface(&view, index);
        let (width, height) = theme_engine::resolve_surface_size(&view, index, data, runtime);
        positioned.canvas.width = width;
        positioned.canvas.height = height;
        let offsets = theme_engine::resolve_surface_placement(&view, index, data, runtime);
        positioned.placement.offset_x = offsets.offset_x;
        positioned.placement.offset_y = offsets.offset_y;
        let ejected = position_around_collisions(&copy, &positioned, scale, auto_eject);
        if !ejected {
            position_custom_theme(hwnd, &positioned, scale);
        }
        render_custom_window(hwnd, &rendered, false);
        let show = (copy.monitor_id.is_some() && !ejected)
            || !foreground_is_fullscreen_on_display(positioned.placement.reference.display);
        unsafe {
            let _ = ShowWindow(hwnd, if show { SW_SHOWNOACTIVATE } else { SW_HIDE });
        }
    }
}

/// Shell occupancy changes affect only runtime placement, never the saved DIP offset.
fn position_around_collisions(
    copy: &ManagedWindow,
    positioned: &ThemeDocument,
    scale: f64,
    auto_eject: bool,
) -> bool {
    let Some(parent) = copy.parent else {
        return false;
    };
    let Some(bar) = native_interop::get_taskbar_rect(parent.to_hwnd()) else {
        return false;
    };
    let displays = native_interop::find_monitors();
    let Some(display) = displays.get(copy.display_index) else {
        return false;
    };
    let width = scaled_theme_dimension(positioned.canvas.width, scale);
    let height = scaled_theme_dimension(positioned.canvas.height, scale);
    let dock = positioning::hosted_surface_rect(
        &positioned.placement,
        width,
        height,
        scale,
        display.rect,
        Some((parent.to_hwnd(), bar)),
    );
    let ejected = taskbar_collision::should_eject(
        auto_eject,
        copy.auto_ejected,
        taskbar_collision::cached(parent.to_hwnd(), bar).as_ref(),
        dock,
        monitors::scale(20, copy.dpi),
    );
    if ejected != copy.auto_ejected {
        if let Some(s) = lock_state().as_mut() {
            if let Some(current) = s
                .managed_windows
                .iter_mut()
                .find(|current| current.hwnd == copy.hwnd)
            {
                current.auto_ejected = ejected;
            }
        }
        diagnose::log(format!(
            "managed copy collision hwnd={:?} floating={ejected}",
            copy.hwnd.to_hwnd()
        ));
    }
    if !ejected {
        return false;
    }
    let mut point = positioning::auto_eject_origin(dock, bar, display.rect);
    point.x = point.x.clamp(
        display.rect.left,
        (display.rect.right - width).max(display.rect.left),
    );
    point.y = point.y.clamp(
        display.rect.top,
        (display.rect.bottom - height).max(display.rect.top),
    );
    native_interop::make_popup(copy.hwnd.to_hwnd(), true);
    unsafe {
        let _ = SetWindowPos(
            copy.hwnd.to_hwnd(),
            Some(HWND_TOPMOST),
            point.x,
            point.y,
            width,
            height,
            SWP_NOACTIVATE,
        );
    }
    true
}

pub(super) fn sync_visibility() {
    let snapshot = {
        let state = lock_state();
        state.as_ref().and_then(|s| {
            effective_theme_from_state(s).map(|theme| {
                (
                    theme,
                    s.data.clone(),
                    theme_runtime_from_state(s),
                    s.managed_windows.clone(),
                    s.managed_visible,
                )
            })
        })
    };
    let Some((theme, data, runtime, copies, visible)) = snapshot else {
        return;
    };
    for copy in copies {
        let view = copy_theme(&theme, &copy);
        let runtime = theme_runtime_for_surface(&view, copy.surface_index, runtime);
        let show = visible
            && theme_engine::surface_should_render(
                &view,
                copy.surface_index,
                data.as_ref(),
                runtime,
            )
            && ((copy.monitor_id.is_some() && !copy.auto_ejected)
                || !foreground_is_fullscreen_on_display(
                    view.surfaces[copy.surface_index]
                        .placement
                        .reference
                        .display,
                ));
        unsafe {
            let _ = ShowWindow(
                copy.hwnd.to_hwnd(),
                if show { SW_SHOWNOACTIVATE } else { SW_HIDE },
            );
        }
    }
}

pub(super) fn destroy_surfaces() {
    let windows = {
        let mut state = lock_state();
        let Some(s) = state.as_mut() else {
            return;
        };
        let mut windows = std::mem::take(&mut s.managed_windows)
            .into_iter()
            .map(|copy| copy.hwnd)
            .collect::<Vec<_>>();
        windows.push(s.surface_hwnd);
        windows.extend(std::mem::take(&mut s.mirror_hwnds));
        windows
    };
    for window in windows {
        unsafe {
            let _ = DestroyWindow(window.to_hwnd());
        }
    }
}

fn drag_dock(copy: &ManagedWindow) -> Option<(RECT, Option<RECT>)> {
    let parent = copy.parent?.to_hwnd();
    let bar = native_interop::get_taskbar_rect(parent)?;
    // An auto-hidden reveal strip is not a usable taskbar.
    if monitors::unscale((bar.right - bar.left).min(bar.bottom - bar.top), copy.dpi) <= 2 {
        return None;
    }
    let tray = match native_interop::find_child_window(parent, "TrayNotifyWnd") {
        Some(hwnd) => Some(native_interop::get_window_rect_safe(hwnd)?),
        None => None,
    };
    Some((bar, tray))
}

fn dropped_offsets(
    copy: &ManagedWindow,
    drag: &Drag,
    cursor: POINT,
    dock: Option<(RECT, Option<RECT>)>,
    width: i32,
    threshold: i32,
) -> Option<(i32, Option<i32>)> {
    let (start, start_tray) = drag.dock?;
    let (bar, tray) = dock?;
    let horizontal = native_interop::is_taskbar_horizontal(bar);
    if copy.temporary || horizontal != native_interop::is_taskbar_horizontal(start) {
        return None;
    }
    if !horizontal {
        let offset = if copy.auto_ejected {
            copy.offset_dip
        } else {
            visible_offset(drag.origin, start, start_tray, copy.dpi)
        };
        let dy = monitors::unscale(cursor.y - drag.cursor.y, copy.dpi);
        return Some(((offset - dy).max(0), copy.left_offset_dip));
    }

    // Use the visible window even when ejected or temporarily clamped.
    // Compare physical gaps before rounding either of them to DIP.
    let dx = cursor.x - drag.cursor.x;
    let end = positioning::system_tray_reference(bar, tray).left;
    if dx.abs() < threshold || width <= 0 || end <= bar.left || end > bar.right {
        return None;
    }
    // The window can resize between mouse-down and crossing the drag threshold.
    let x = drag.origin.left + dx;
    let left = (x - bar.left).max(0);
    let right = (end - (x + width)).max(0);
    Some((
        monitors::unscale(right, copy.dpi),
        (left < right).then(|| monitors::unscale(left, copy.dpi)),
    ))
}

fn visible_offset(rect: RECT, bar: RECT, tray: Option<RECT>, dpi: u32) -> i32 {
    let anchor = positioning::system_tray_reference(bar, tray);
    let offset = if native_interop::is_taskbar_horizontal(bar) {
        anchor.left - rect.right
    } else {
        anchor.top - rect.bottom
    };
    monitors::unscale(offset, dpi)
}

/// Handle drag locally. No copy can overwrite another device's persisted position.
pub(super) unsafe fn window_message(
    hwnd: HWND,
    msg: u32,
    _w: WPARAM,
    l: LPARAM,
) -> Option<LRESULT> {
    let copy = lock_state()
        .as_ref()?
        .managed_windows
        .iter()
        .find(|copy| copy.hwnd.to_hwnd() == hwnd)
        .cloned()?;
    match msg {
        WM_LBUTTONDOWN => {
            widget_tooltip::hide();
            let mut cursor = POINT::default();
            if GetCursorPos(&mut cursor).is_err() {
                return Some(LRESULT(0));
            }
            let rect = native_interop::get_window_rect_safe(hwnd)?;
            let dock = drag_dock(&copy);
            if let Some(s) = lock_state().as_mut() {
                if let Some(copy) = s
                    .managed_windows
                    .iter_mut()
                    .find(|copy| copy.hwnd.to_hwnd() == hwnd)
                {
                    copy.drag = Some(Drag {
                        cursor,
                        origin: rect,
                        dock,
                        moved: false,
                    });
                }
            }
            SetCapture(hwnd);
        }
        WM_MOUSEMOVE if copy.drag.is_some() => {
            let mut cursor = POINT::default();
            let _ = GetCursorPos(&mut cursor);
            let drag = copy.drag.as_ref().unwrap();
            let dx = cursor.x - drag.cursor.x;
            let dy = cursor.y - drag.cursor.y;
            if drag.moved
                || dx.abs() >= GetSystemMetrics(SM_CXDRAG)
                || dy.abs() >= GetSystemMetrics(SM_CYDRAG)
            {
                let mut point = [POINT {
                    x: drag.origin.left + dx,
                    y: drag.origin.top + dy,
                }];
                if let Some(parent) = copy.parent.filter(|_| !copy.auto_ejected) {
                    MapWindowPoints(None, Some(parent.to_hwnd()), &mut point);
                    if taskbar_is_horizontal(copy.display_index) {
                        point[0].y -= dy;
                    } else {
                        point[0].x -= dx;
                    }
                }
                if let Some(s) = lock_state().as_mut() {
                    if let Some(copy) = s
                        .managed_windows
                        .iter_mut()
                        .find(|copy| copy.hwnd.to_hwnd() == hwnd)
                    {
                        if let Some(drag) = copy.drag.as_mut() {
                            drag.moved = true;
                        }
                    }
                }
                let _ = SetWindowPos(
                    hwnd,
                    None,
                    point[0].x,
                    point[0].y,
                    0,
                    0,
                    SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
                );
            }
        }
        WM_LBUTTONUP if copy.drag.is_some() => {
            let drag = copy.drag.as_ref().unwrap();
            let mut cursor = POINT::default();
            let rect = native_interop::get_window_rect_safe(hwnd).unwrap_or_default();
            let offsets = if drag.moved && GetCursorPos(&mut cursor).is_ok() {
                dropped_offsets(
                    &copy,
                    drag,
                    cursor,
                    drag_dock(&copy),
                    rect.right - rect.left,
                    GetSystemMetrics(SM_CXDRAG),
                )
            } else {
                None
            };
            {
                let mut state = lock_state();
                if let Some(s) = state.as_mut() {
                    if let Some(current) = s
                        .managed_windows
                        .iter_mut()
                        .find(|copy| copy.hwnd.to_hwnd() == hwnd)
                    {
                        current.drag = None;
                    }
                    if drag.moved {
                        if let Some(id) = &copy.monitor_id {
                            if let Some((right, left)) = offsets {
                                if let Some(saved) =
                                    s.monitor_settings.iter_mut().find(|saved| &saved.id == id)
                                {
                                    saved.offset_dip = right;
                                    saved.left_offset_dip = left;
                                }
                            }
                        } else if let Some(placement) = s.managed_placement.as_mut() {
                            placement.screen_x = rect.left;
                            placement.screen_y = rect.top;
                        }
                    }
                }
            }
            let _ = ReleaseCapture();
            if drag.moved {
                save_state_settings();
                render_layered();
            } else if let Some(target) = MouseTarget::at(copy.menu_source(), l) {
                schedule_or_dispatch_click(target);
            }
        }
        WM_CAPTURECHANGED => {
            if let Some(s) = lock_state().as_mut() {
                if let Some(copy) = s
                    .managed_windows
                    .iter_mut()
                    .find(|copy| copy.hwnd.to_hwnd() == hwnd)
                {
                    copy.drag = None;
                }
            }
        }
        WM_RBUTTONUP => {
            if let Some((surface, object)) = mouse_target_at(hwnd, l) {
                if dispatch_mouse_event_at(
                    copy.menu_source(),
                    surface,
                    &object,
                    MouseEventKind::RightClick,
                ) {
                    return Some(LRESULT(0));
                }
            }
            let id = lock_state()
                .as_ref()
                .and_then(|s| s.active_theme.as_ref())
                .and_then(|t| t.surfaces.get(copy.surface_index))
                .map(|s| s.id.clone());
            if let Some(id) = id {
                show_context_menu_document(
                    copy.menu_source(),
                    None,
                    Some((copy.surface_index, id)),
                );
            }
        }
        WM_DPICHANGED_MSG => {
            let owner = lock_state().as_ref().map(|s| s.hwnd.to_hwnd());
            if let Some(owner) = owner {
                let _ = PostMessageW(
                    Some(owner),
                    native_interop::WM_APP_TRAY_REPOSITION,
                    WPARAM(0),
                    LPARAM(0),
                );
            }
        }
        _ => return None,
    }
    Some(LRESULT(0))
}

const MENU_MONITOR_FIRST: usize = 40_000;
const MENU_RESET: usize = 39_990;
const MENU_FLOATING: usize = 39_991;
const MENU_VISIBLE: usize = 39_992;

pub(super) unsafe fn append_menu(menu: HMENU) -> Vec<String> {
    let (settings, enabled, floating, visible, language) = {
        let state = lock_state();
        let Some(s) = state.as_ref() else {
            return Vec::new();
        };
        (
            s.monitor_settings.clone(),
            primary_index(s).is_some(),
            s.managed_placement
                .as_ref()
                .is_some_and(|p| p.nest == "floating"),
            s.managed_visible,
            s.language,
        )
    };
    let Ok(submenu) = CreatePopupMenu() else {
        return Vec::new();
    };
    let mut ids = Vec::new();
    for setting in settings {
        let label = native_interop::wide_str(&setting.name);
        let flags = if setting.enabled {
            MF_CHECKED
        } else {
            MF_STRING
        };
        let _ = AppendMenuW(
            submenu,
            flags,
            MENU_MONITOR_FIRST + ids.len(),
            PCWSTR::from_raw(label.as_ptr()),
        );
        ids.push(setting.id);
    }
    let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
    let label = native_interop::wide_str(language.text(if enabled {
        "Monitors"
    } else {
        "Monitors: theme has no taskbar surface"
    }));
    let _ = AppendMenuW(
        menu,
        MF_POPUP | if enabled { MF_STRING } else { MF_GRAYED },
        submenu.0 as usize,
        PCWSTR(label.as_ptr()),
    );
    if enabled {
        let label = native_interop::wide_str(language.text("Floating"));
        let _ = AppendMenuW(
            menu,
            if floating { MF_CHECKED } else { MF_STRING },
            MENU_FLOATING,
            PCWSTR(label.as_ptr()),
        );
        let label = native_interop::wide_str(language.text("Show widget"));
        let _ = AppendMenuW(
            menu,
            if visible { MF_CHECKED } else { MF_STRING },
            MENU_VISIBLE,
            PCWSTR(label.as_ptr()),
        );
        let label = native_interop::wide_str(language.text("Reset position"));
        let _ = AppendMenuW(menu, MF_STRING, MENU_RESET, PCWSTR(label.as_ptr()));
    }
    ids
}

fn reset_offsets(settings: &mut [MonitorSetting], copy: Option<&ManagedWindow>) {
    for saved in settings {
        if copy.is_none_or(|c| !c.temporary && c.monitor_id.as_ref() == Some(&saved.id)) {
            saved.offset_dip = 0;
            saved.left_offset_dip = None;
        }
    }
}

pub(super) fn menu_command(source: MenuSource, id: usize, ids: &[String]) -> bool {
    if !matches!(id, MENU_RESET | MENU_FLOATING | MENU_VISIBLE)
        && !(MENU_MONITOR_FIRST..MENU_MONITOR_FIRST + ids.len()).contains(&id)
    {
        return false;
    }
    let first_window = lock_state()
        .as_ref()
        .and_then(|s| s.managed_windows.first().map(|c| c.hwnd.to_hwnd()));
    let first_rect = first_window
        .and_then(native_interop::get_window_rect_safe)
        .unwrap_or_default();
    let reset_origin = native_interop::find_monitors()
        .first()
        .map(|display| POINT {
            x: display.rect.left + 64,
            y: display.rect.top + 64,
        })
        .unwrap_or_default();
    // A native query above may have dispatched a destruction notification.
    if !source.alive() {
        return true;
    }
    {
        let mut state = lock_state();
        let Some(s) = state.as_mut() else {
            return true;
        };
        let Ok(copy) = source.resolve(&s.managed_windows) else {
            return true;
        };
        match id {
            MENU_RESET => {
                reset_offsets(&mut s.monitor_settings, copy);
                if copy.is_none_or(|c| c.monitor_id.is_none()) {
                    if let Some(placement) = s.managed_placement.as_mut() {
                        placement.screen_x = reset_origin.x;
                        placement.screen_y = reset_origin.y;
                    }
                }
            }
            MENU_VISIBLE => s.managed_visible = !s.managed_visible,
            MENU_FLOATING => {
                if let Some(placement) = s.managed_placement.as_mut() {
                    placement.nest = if placement.nest == "floating" {
                        "taskbar"
                    } else {
                        "floating"
                    }
                    .into();
                } else {
                    let floating_host = primary_index(s)
                        .and_then(|index| s.active_theme.as_ref().map(|t| (index, t)))
                        .and_then(|(index, t)| {
                            let mut view = theme_for_surface(t, index);
                            view.surfaces = vec![t.surfaces[index].clone()];
                            floating_host_for_theme(&view, None)
                        });
                    s.managed_placement = Some(PlacementOverride {
                        nest: "floating".into(),
                        monitor_index: 0,
                        monitor_device: None,
                        screen_x: first_rect.left,
                        screen_y: first_rect.top.saturating_sub(80),
                        tray_offset: 0,
                        floating_host,
                    });
                }
            }
            _ => {
                if let Some(id) = ids.get(id - MENU_MONITOR_FIRST) {
                    monitors::toggle(&mut s.monitor_settings, id);
                }
            }
        }
    }
    save_state_settings();
    render_layered();
    true
}

pub(super) fn toggle_visible() -> bool {
    if lock_state().as_ref().and_then(primary_index).is_none() {
        return false;
    }
    menu_command(MenuSource::global(HWND::default()), MENU_VISIBLE, &[])
}

pub(super) fn reset_position(source: MenuSource) {
    menu_command(source, MENU_RESET, &[]);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn taskbar_copy(dpi: u32, right: i32, left: Option<i32>) -> ManagedWindow {
        ManagedWindow {
            hwnd: SendHwnd(0),
            instance: 1,
            surface_index: 0,
            monitor_id: Some("A".into()),
            temporary: false,
            dpi,
            display_index: 0,
            offset_dip: right,
            left_offset_dip: left,
            parent: None,
            auto_ejected: false,
            drag: None,
        }
    }

    fn bar_at(left: i32, width: i32) -> RECT {
        RECT {
            left,
            right: left + width,
            top: 1000,
            bottom: 1060,
        }
    }

    fn positioned(copy: &ManagedWindow, bar: RECT, tray: Option<RECT>, width: i32) -> RECT {
        positioning::surface_screen_rect(
            &taskbar_placement(copy, true),
            width,
            40,
            copy.dpi as f64 / 96.0,
            bar,
            Some(bar),
            tray,
        )
    }

    fn drag_from(bar: RECT, tray: Option<RECT>, x: i32, width: i32) -> Drag {
        Drag {
            cursor: POINT::default(),
            origin: bar_at(bar.left + x, width),
            dock: Some((bar, tray)),
            moved: true,
        }
    }

    #[test]
    fn measured_legacy_positions_and_both_anchors_survive_column_changes() {
        for (bar, tray, dpi, old, x, wide, narrow) in [
            (bar_at(-2560, 2560), None, 96, 2279, 0, 454, 304),
            (
                bar_at(0, 3840),
                Some(bar_at(3178, 662)),
                144,
                1610,
                307,
                681,
                456,
            ),
            (bar_at(3840, 2560), None, 96, 2092, 164, 454, 304),
        ] {
            let mut copy = taskbar_copy(dpi, old, None);
            let legacy = positioned(&copy, bar, tray, narrow);
            assert_eq!(legacy.left - bar.left, x);
            let end = tray.map_or(bar.right, |t| t.left);
            for gap in [0, 1, 4, 8, 307] {
                let px = monitors::scale(gap, dpi);
                for left in [true, false] {
                    let drag = drag_from(bar, tray, 900, wide);
                    let target = if left { bar.left + px } else { end - wide - px };
                    let cursor = POINT {
                        x: target - drag.origin.left,
                        y: 0,
                    };
                    (copy.offset_dip, copy.left_offset_dip) =
                        dropped_offsets(&copy, &drag, cursor, drag.dock, wide, 4).unwrap();
                    assert_eq!(copy.left_offset_dip, left.then_some(gap));
                    for width in [wide, narrow, wide] {
                        let rect = positioned(&copy, bar, tray, width);
                        if left {
                            assert_eq!(rect.left, bar.left + px);
                        } else {
                            assert_eq!(rect.right, end - px);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn nearest_edge_uses_tray_and_breaks_ties_to_the_right_before_dip_rounding() {
        let bar = bar_at(-1000, 1000);
        let copy = taskbar_copy(144, 9000, None);
        let drop_at = |end: i32, x: i32| {
            let tray = (end < 1000).then(|| bar_at(bar.left + end, 1000 - end));
            let drag = drag_from(bar, tray, 100, 200);
            let cursor = POINT { x: x - 100, y: 0 };
            dropped_offsets(&copy, &drag, cursor, drag.dock, 200, 4).unwrap()
        };
        assert_eq!(drop_at(800, 299), (201, Some(199)));
        assert_eq!(drop_at(800, 300), (200, None));
        assert_eq!(drop_at(800, 301), (199, None));
        assert_eq!(drop_at(1000, 300), (333, Some(200)));
        assert_eq!(drop_at(803, 301), (201, Some(201)));
        assert_eq!(drop_at(800, -30), (420, Some(0)));
        assert_eq!(drop_at(800, 620), (0, None));
    }

    #[test]
    fn overlapping_both_edges_keeps_zero_right_gap_when_the_widget_shrinks() {
        let bar = bar_at(0, 400);
        let drag = drag_from(bar, None, 0, 454);
        for x in [-40, -54] {
            let mut copy = taskbar_copy(96, 100, Some(0));
            let cursor = POINT { x, y: 0 };
            let offsets = dropped_offsets(&copy, &drag, cursor, drag.dock, 454, 4).unwrap();
            assert_eq!(offsets, (0, None));
            (copy.offset_dip, copy.left_offset_dip) = offsets;
            assert_eq!(positioned(&copy, bar, None, 304).left, 96);
        }
    }

    #[test]
    fn resize_before_drag_threshold_uses_release_width_and_original_left() {
        let bar = bar_at(-1000, 1000);
        let copy = taskbar_copy(96, 496, Some(200));
        let drag = drag_from(bar, None, 200, 304);
        let cursor = POINT { x: 100, y: 0 };
        let drop_at_width = |width| dropped_offsets(&copy, &drag, cursor, drag.dock, width, 4);
        assert_eq!(drop_at_width(304), Some((396, Some(300))));
        assert_eq!(drop_at_width(454), Some((246, None)));
        assert_eq!(drop_at_width(0), None);
    }

    #[test]
    fn ejected_drag_uses_visible_origin_and_rounds_final_right_gap_once() {
        let mut copy = taskbar_copy(144, 9000, Some(4));
        copy.auto_ejected = true;
        let bar = bar_at(0, 3840);
        let tray = Some(bar_at(3178, 662));
        let drag = drag_from(bar, tray, 6, 456);
        let cursor = POINT { x: 1997, y: 80 };
        let offsets = dropped_offsets(&copy, &drag, cursor, drag.dock, 456, 4).unwrap();
        assert_eq!(offsets, (479, None));
        (copy.offset_dip, copy.left_offset_dip) = offsets;
        assert_eq!(positioned(&copy, bar, tray, 456).left, 2003);
    }

    #[test]
    fn returning_to_the_start_keeps_the_old_anchor_until_a_deliberate_drop() {
        let bar = bar_at(-2560, 2560);
        let mut copy = taskbar_copy(96, 2248, None);
        let drag = drag_from(bar, None, 8, 304);
        let drop_at = |dx| {
            let cursor = POINT { x: dx, y: 90 };
            dropped_offsets(&copy, &drag, cursor, drag.dock, 304, 4)
        };
        for dx in [-3, 0, 3] {
            assert_eq!(drop_at(dx), None);
        }
        assert_eq!(positioned(&copy, bar, None, 154).left - bar.left, 158);
        let offsets = drop_at(4).unwrap();
        (copy.offset_dip, copy.left_offset_dip) = offsets;
        for width in [304, 154, 304] {
            assert_eq!(positioned(&copy, bar, None, width).left - bar.left, 12);
        }
    }

    #[test]
    fn returning_to_a_clamped_start_does_not_replace_the_saved_gap() {
        let bar = bar_at(0, 2560);
        let copy = taskbar_copy(96, 2248, None);
        let narrow = bar_at(0, 1920);
        let x = positioned(&copy, narrow, None, 304).left;
        assert_eq!(x, 0);
        let drag = drag_from(narrow, None, x, 304);
        let cursor = drag.cursor;
        assert_eq!(
            dropped_offsets(&copy, &drag, cursor, drag.dock, 304, 4),
            None
        );
        assert_eq!(positioned(&copy, bar, None, 304).left, 8);
    }

    #[test]
    fn no_position_write_for_ambiguous_drag_or_fallback() {
        let mut copy = taskbar_copy(96, 9000, None);
        let mut drag = drag_from(bar_at(-1920, 1920), None, 0, 304);
        let cursor = POINT { x: -4, y: 90 };
        let jitter = POINT { x: 3, ..cursor };
        assert_eq!(
            dropped_offsets(&copy, &drag, jitter, drag.dock, 304, 4),
            None
        );
        let moved = dropped_offsets(&copy, &drag, cursor, drag.dock, 304, 4);
        assert_eq!(moved, Some((1620, Some(0))));
        assert_eq!(dropped_offsets(&copy, &drag, cursor, None, 304, 4), None);
        copy.temporary = true;
        assert_eq!(
            dropped_offsets(&copy, &drag, cursor, drag.dock, 304, 4),
            None
        );
        copy.temporary = false;
        let dock = drag.dock.take();
        assert_eq!(dropped_offsets(&copy, &drag, cursor, dock, 304, 4), None);
    }

    #[test]
    fn left_gap_recovers_after_clock_clamp_and_scales_without_reselecting_side() {
        let mut copy = taskbar_copy(96, 500, Some(400));
        let bar = bar_at(-800, 800);
        let clock = bar_at(-150, 150);
        let rect = positioned(&copy, bar, None, 304);
        assert_eq!(
            positioning::clamp_to_tray(rect, bar, Some(clock)).left,
            -454
        );
        assert_eq!(positioned(&copy, bar, Some(clock), 304).left, -454);
        assert_eq!(positioned(&copy, bar, None, 304).left, -400);
        copy.dpi = 144;
        let larger = bar_at(500, 1200);
        assert_eq!(positioned(&copy, larger, None, 456).left, 1100);
    }

    #[test]
    fn vertical_drag_preserves_inactive_left_gap_and_legacy_ejection_rule() {
        let mut copy = taskbar_copy(96, 500, Some(4));
        let bar = RECT {
            top: 0,
            bottom: 1000,
            ..bar_at(0, 60)
        };
        let mut drag = drag_from(bar, None, 0, 60);
        drag.origin.top = 400;
        drag.origin.bottom = 600;
        let cursor = POINT { x: 0, y: 10 };
        assert_eq!(taskbar_placement(&copy, false).offset_y, -500);
        for (ejected, expected) in [(false, 390), (true, 490)] {
            copy.auto_ejected = ejected;
            let offsets = dropped_offsets(&copy, &drag, cursor, drag.dock, 60, 4);
            assert_eq!(offsets, Some((expected, Some(4))));
        }
    }

    #[test]
    fn copy_menu_rejects_a_retired_window_even_if_its_handle_is_reused() {
        let mut original = taskbar_copy(96, 42, Some(4));
        original.hwnd = SendHwnd(17);
        let source = original.menu_source();
        let mut current = taskbar_copy(144, 42, Some(4));
        current.instance = 0;
        current.reuse_window(original);
        assert_eq!(current.dpi, 144);
        let same = source.resolve(std::slice::from_ref(&current));
        assert!(matches!(same, Ok(Some(_))));
        assert!(source.resolve(&[]).is_err());
        current.instance += 1;
        assert!(source.resolve(std::slice::from_ref(&current)).is_err());
        current.monitor_id = Some("B".into());
        assert!(source.resolve(&[current]).is_err());
    }

    #[test]
    fn tray_and_copy_keep_distinct_targets_even_with_the_same_hwnd() {
        let mut state = placement_regression_tests::state_for(
            ThemeDocument::starter(),
            PlacementOverride {
                nest: "taskbar".into(),
                monitor_index: 0,
                monitor_device: None,
                screen_x: 0,
                screen_y: 0,
                tray_offset: 0,
                floating_host: None,
            },
        );
        let mut copy = taskbar_copy(96, 42, Some(4));
        copy.hwnd = SendHwnd(17);
        let hwnd = copy.hwnd.to_hwnd();
        state.managed_windows.push(copy);
        let tray = MouseTarget::tray(hwnd, 0, "root".into());
        let hovered = MouseTarget {
            menu_source: MenuSource::from_state(&state, hwnd).unwrap(),
            ..tray.clone()
        };
        assert_ne!(hovered, tray);
        let tray_reset = tray.menu_source.resolve(&state.managed_windows);
        assert!(matches!(tray_reset, Ok(None)));
        state.managed_windows.clear();
        assert!(hovered.menu_source.resolve(&state.managed_windows).is_err());
        assert_eq!(MenuSource::from_state(&state, hwnd), None);
        state.mirror_hwnds.push(SendHwnd(17));
        assert_eq!(MenuSource::from_state(&state, hwnd), Some(tray.menu_source));
    }

    #[test]
    fn fallback_and_reset_respect_per_device_anchors() {
        let mut settings = ["A", "B"].map(|id| MonitorSetting {
            id: id.into(),
            name: id.into(),
            enabled: true,
            offset_dip: 42,
            left_offset_dip: Some(4),
        });
        let mut copy = taskbar_copy(96, 42, Some(4));
        let tray = MenuSource::global(HWND::default());
        copy.temporary = true;
        assert_eq!(taskbar_offsets(&settings, "A", true), (0, None));
        let copies = std::slice::from_ref(&copy);
        reset_offsets(&mut settings, copy.menu_source().resolve(copies).unwrap());
        assert_eq!(taskbar_offsets(&settings, "A", false), (42, Some(4)));
        copy.temporary = false;
        let copies = std::slice::from_ref(&copy);
        reset_offsets(&mut settings, copy.menu_source().resolve(copies).unwrap());
        assert_eq!(taskbar_offsets(&settings, "A", false), (0, None));
        assert_eq!(taskbar_offsets(&settings, "B", false), (42, Some(4)));
        reset_offsets(&mut settings, tray.resolve(copies).unwrap());
        assert_eq!(taskbar_offsets(&settings, "B", false), (0, None));
    }

    #[test]
    fn primary_selection_ignores_extra_floating_and_tray_roots() {
        let mut theme = ThemeDocument::starter();
        let taskbar = theme.surfaces[0].clone();
        theme.surfaces[0].placement.nest = SurfaceNest::Floating;
        theme.surfaces.insert(1, taskbar);
        assert_eq!(primary_surface(&theme), Some(1));
        theme.surfaces[1].placement.nest = SurfaceNest::TrayIcon;
        assert_eq!(primary_surface(&theme), None);
    }

    #[test]
    fn copies_keep_independent_dip_offsets_and_leave_extra_theme_roots_unchanged() {
        let mut theme = ThemeDocument::starter();
        let extra = theme.surfaces[0].clone();
        theme.surfaces.push(extra);
        theme.surfaces.last_mut().unwrap().placement.nest = SurfaceNest::Floating;
        let authored = serde_json::to_value(&theme).unwrap();
        for (display_index, dpi, offset, left) in [(0, 144, 37, Some(8)), (1, 96, 91, None)] {
            let copy = ManagedWindow {
                hwnd: SendHwnd(0),
                instance: 1,
                surface_index: 0,
                monitor_id: Some(format!("device-{display_index}")),
                temporary: false,
                dpi,
                display_index,
                offset_dip: offset,
                left_offset_dip: left,
                parent: None,
                auto_ejected: false,
                drag: None,
            };
            let runtime = copy_theme(&theme, &copy);
            assert_eq!(
                runtime.surfaces[0].placement.reference.display,
                display_index
            );
            let expected = left.unwrap_or(-offset);
            assert_eq!(runtime.surfaces[0].placement.offset_x, expected);
            assert_eq!(runtime.placement.offset_x, expected);
            assert_eq!(copy.left_offset_dip, left);
            assert_eq!(
                copy.offset_dip, offset,
                "runtime position never overwrites persisted DIP units"
            );
            assert_eq!(
                serde_json::to_value(runtime.surfaces.last().unwrap()).unwrap(),
                serde_json::to_value(theme.surfaces.last().unwrap()).unwrap()
            );
        }
        assert_eq!(serde_json::to_value(&theme).unwrap(), authored);
    }

    #[test]
    fn secondary_clock_clamps_only_overlapping_copies_and_preserves_the_anchor() {
        let bar = RECT {
            left: -1920,
            top: 1032,
            right: 0,
            bottom: 1080,
        };
        let clock = RECT { left: -78, ..bar };
        for (offset, scale, expected) in [(0, 1.0, -78), (52, 1.5, -78), (120, 1.5, -180)] {
            let mut placement = positioning::dock_placement(1, offset, 1.0, true);
            placement.clamp_taskbar_drag = true;
            for width in [310, 502] {
                let raw = positioning::surface_screen_rect(
                    &placement,
                    width,
                    46,
                    scale,
                    bar,
                    Some(bar),
                    None,
                );
                let dock = positioning::clamp_to_tray(raw, bar, Some(clock));
                assert_eq!((dock.left, dock.right), (expected - width, expected));
                let dpi = (96.0 * scale) as u32;
                assert_eq!(
                    visible_offset(dock, bar, None, dpi),
                    monitors::unscale(-expected, dpi)
                );
                assert_eq!(placement.offset_x, -offset);
            }
        }
    }

    #[test]
    fn huge_saved_position_is_only_clamped_at_runtime_for_current_dpi() {
        let mut placement = positioning::dock_placement(0, 9000, 1.0, true);
        placement.clamp_taskbar_drag = true;
        let bar = RECT {
            left: -1920,
            top: 1040,
            right: 0,
            bottom: 1080,
        };
        for scale in [1.0, 1.5] {
            let rectangle =
                positioning::surface_screen_rect(&placement, 300, 40, scale, bar, Some(bar), None);
            assert_eq!(rectangle.left, -1920);
            assert_eq!(
                placement.offset_x, -9000,
                "reconnecting a larger monitor must recover its original offset"
            );
        }
    }

    #[test]
    fn a_position_save_preserves_settings_changed_by_studio_before_reload() {
        let observed = SettingsFile::default();
        let mut on_disk = observed.clone();
        on_disk.poll_interval_ms = POLL_1_MIN;
        on_disk.language = Some("ru".into());
        on_disk.taskbar_auto_eject = false;
        on_disk.active_theme_path = Some("new-theme.json".into());
        let mut desired = observed.clone();
        desired.monitors = vec![MonitorSetting {
            id: "device-A".into(),
            name: "A".into(),
            enabled: true,
            offset_dip: 42,
            left_offset_dip: Some(4),
        }];
        merge_settings_edits(&mut on_disk, &observed, &desired);
        assert_eq!(on_disk.poll_interval_ms, POLL_1_MIN);
        assert_eq!(on_disk.language.as_deref(), Some("ru"));
        assert!(!on_disk.taskbar_auto_eject);
        assert_eq!(on_disk.active_theme_path.as_deref(), Some("new-theme.json"));
        assert_eq!(on_disk.monitors, desired.monitors);
    }

    #[test]
    fn shell_child_loss_does_not_destroy_controller() {
        unsafe {
            let controller = CreateWindowExW(
                Default::default(),
                windows::core::w!("STATIC"),
                PCWSTR::null(),
                WS_POPUP,
                0,
                0,
                0,
                0,
                None,
                None,
                None,
                None,
            )
            .unwrap();
            let parent = CreateWindowExW(
                Default::default(),
                windows::core::w!("STATIC"),
                PCWSTR::null(),
                WS_POPUP,
                0,
                0,
                0,
                0,
                None,
                None,
                None,
                None,
            )
            .unwrap();
            // Exercise the production procedure: its destruction must not quit
            // the controller's message loop when Explorer destroys the host.
            let child = create_primary_surface();
            native_interop::embed_as_child(child, parent);
            let mirror = create_mirror_window();
            native_interop::embed_as_child(mirror, parent);
            DestroyWindow(parent).unwrap();
            assert!(!window_alive(child, Some(SendHwnd::from_hwnd(parent))));
            assert!(!window_alive(mirror, Some(SendHwnd::from_hwnd(parent))));
            assert!(window_alive(controller, None));
            let mut message = MSG::default();
            assert!(!PeekMessageW(&mut message, None, WM_QUIT, WM_QUIT, PM_REMOVE).as_bool());
            let replacement = create_primary_surface();
            assert!(window_alive(replacement, None));
            DestroyWindow(replacement).unwrap();
            DestroyWindow(controller).unwrap();
        }
    }
}
