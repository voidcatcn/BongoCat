#![allow(unsafe_code)]

use std::sync::Arc;

use crate::shared::Shared;

#[cfg(target_os = "windows")]
mod windows_impl {
    use std::collections::HashMap;
    use std::ffi::c_void;
    use std::mem::size_of;
    use std::sync::{Arc, Mutex, OnceLock};
    use std::thread;

    use anyhow::{Context, Result, anyhow};
    use windows::Win32::Devices::HumanInterfaceDevice::{
        HIDP_CAPS, HIDP_STATUS_IS_VALUE_ARRAY, HIDP_STATUS_SUCCESS, HIDP_VALUE_CAPS, HidP_GetCaps,
        HidP_GetUsageValue, HidP_GetUsageValueArray, HidP_GetValueCaps, HidP_Input,
        PHIDP_PREPARSED_DATA,
    };
    use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, WPARAM};
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::Input::{
        GetRawInputData, GetRawInputDeviceInfoW, RAWINPUTDEVICE, RAWINPUTHEADER, RID_INPUT,
        RIDEV_INPUTSINK, RIDI_PREPARSEDDATA, RIM_TYPEHID, RegisterRawInputDevices,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageW, GetSystemMetrics, MSG,
        RegisterClassW, SM_CXSCREEN, SM_CYSCREEN, TranslateMessage, WINDOW_EX_STYLE, WINDOW_STYLE,
        WM_INPUT, WNDCLASSW,
    };
    use windows::core::w;

    use super::Shared;
    use crate::shared::InputKind;

    const TOUCH_USAGE_PAGE: u16 = 0x0D;
    const TOUCH_SCREEN_USAGE: u16 = 0x04;
    const CONTACT_IDENTIFIER_USAGE: u16 = 0x51;
    const CONTACT_COUNT_USAGE: u16 = 0x54;
    const TIP_SWITCH_USAGE: u16 = 0x42;
    const GENERIC_DESKTOP_PAGE: u16 = 0x01;
    const AXIS_X_USAGE: u16 = 0x30;
    const AXIS_Y_USAGE: u16 = 0x31;

    static TOUCH_SHARED: OnceLock<Arc<Shared>> = OnceLock::new();
    static TOUCH_DEVICES: OnceLock<Mutex<HashMap<isize, Option<TouchDevice>>>> = OnceLock::new();
    static RAW_TOUCH_SEEN: std::sync::atomic::AtomicBool =
        std::sync::atomic::AtomicBool::new(false);
    static TOUCH_SEEN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    static TOUCH_LOG_COUNT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

    pub fn spawn(shared: Arc<Shared>) {
        if TOUCH_SHARED.set(shared).is_err() {
            return;
        }
        let spawn = thread::Builder::new()
            .name("bongo-touch-input".to_owned())
            .spawn(|| {
                if let Err(error) = run_touch_listener() {
                    eprintln!("启动全局触摸监听失败: {error:#}");
                }
            });
        if let Err(error) = spawn {
            eprintln!("启动全局触摸监听线程失败: {error}");
        }
    }

    fn run_touch_listener() -> Result<()> {
        let class_name = w!("BongoCatGlobalTouchInput");
        let module = unsafe { GetModuleHandleW(None) }.context("获取触摸监听模块句柄失败")?;
        let instance = HINSTANCE(module.0);
        let window_class = WNDCLASSW {
            lpfnWndProc: Some(touch_window_proc),
            hInstance: instance,
            lpszClassName: class_name,
            ..Default::default()
        };
        if unsafe { RegisterClassW(&window_class) } == 0 {
            return Err(anyhow!("注册触摸监听窗口类失败"));
        }
        let window = unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE(0),
                class_name,
                class_name,
                WINDOW_STYLE(0),
                0,
                0,
                0,
                0,
                None,
                None,
                Some(instance),
                None,
            )
        }
        .context("创建触摸监听窗口失败")?;
        let devices = [RAWINPUTDEVICE {
            usUsagePage: TOUCH_USAGE_PAGE,
            usUsage: TOUCH_SCREEN_USAGE,
            dwFlags: RIDEV_INPUTSINK,
            hwndTarget: window,
        }];
        unsafe { RegisterRawInputDevices(&devices, size_of::<RAWINPUTDEVICE>() as u32) }
            .context("注册全局触摸 Raw Input 失败")?;
        eprintln!("全局触摸监听已启动");

        let mut message = MSG::default();
        loop {
            let result = unsafe { GetMessageW(&mut message, None, 0, 0) };
            if result.0 <= 0 {
                break;
            }
            unsafe {
                let _ = TranslateMessage(&message);
                DispatchMessageW(&message);
            }
        }
        Ok(())
    }

    unsafe extern "system" fn touch_window_proc(
        window: HWND,
        message: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        if message == WM_INPUT
            && let Some(shared) = TOUCH_SHARED.get()
        {
            unsafe { handle_raw_input(shared, lparam) };
            return LRESULT(0);
        }
        unsafe { DefWindowProcW(window, message, wparam, lparam) }
    }

    unsafe fn handle_raw_input(shared: &Shared, lparam: LPARAM) {
        let raw_handle = windows::Win32::UI::Input::HRAWINPUT(lparam.0 as *mut c_void);
        let mut size = 0u32;
        let header_size = size_of::<RAWINPUTHEADER>() as u32;
        let probe = unsafe { GetRawInputData(raw_handle, RID_INPUT, None, &mut size, header_size) };
        if probe == u32::MAX || size < header_size {
            return;
        }
        let mut buffer = vec![0u8; size as usize];
        let copied = unsafe {
            GetRawInputData(
                raw_handle,
                RID_INPUT,
                Some(buffer.as_mut_ptr().cast()),
                &mut size,
                header_size,
            )
        };
        if copied == u32::MAX {
            return;
        }
        let header = unsafe { std::ptr::read_unaligned(buffer.as_ptr().cast::<RAWINPUTHEADER>()) };
        if header.dwType != RIM_TYPEHID.0 || header.hDevice.0.is_null() {
            return;
        }
        let hid_offset = size_of::<RAWINPUTHEADER>();
        if buffer.len() < hid_offset + 8 {
            return;
        }
        let size_hid =
            u32::from_ne_bytes(buffer[hid_offset..hid_offset + 4].try_into().unwrap()) as usize;
        let count =
            u32::from_ne_bytes(buffer[hid_offset + 4..hid_offset + 8].try_into().unwrap()) as usize;
        if size_hid == 0 || count == 0 {
            return;
        }
        if !RAW_TOUCH_SEEN.swap(true, std::sync::atomic::Ordering::Relaxed) {
            eprintln!("收到全局触摸 HID 报告: {count} 个报告，每报告 {size_hid} 字节");
        }
        let data_start = hid_offset + 8;
        if buffer.len() < data_start.saturating_add(size_hid.saturating_mul(count)) {
            return;
        }

        let devices = TOUCH_DEVICES.get_or_init(|| Mutex::new(HashMap::new()));
        let mut devices = devices
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let profile = devices
            .entry(header.hDevice.0 as isize)
            .or_insert_with(|| load_touch_device(header.hDevice));
        let Some(profile) = profile.as_ref() else {
            return;
        };
        let mut touch = None;
        for index in 0..count {
            let start = data_start + index * size_hid;
            let report = &buffer[start..start + size_hid];
            if let Some(point) = profile.decode(report) {
                touch = Some(point);
            }
        }
        let Some((x, y)) = touch else {
            return;
        };
        if !shared.input_allowed(InputKind::Pointer) {
            return;
        }
        let width = unsafe { GetSystemMetrics(SM_CXSCREEN) }.max(1);
        let height = unsafe { GetSystemMetrics(SM_CYSCREEN) }.max(1);
        let screen_x = map_axis(x, profile.x_range, width);
        let screen_y = map_axis(y, profile.y_range, height);
        let log_index = TOUCH_LOG_COUNT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        if log_index < 8 {
            eprintln!(
                "触摸坐标 raw={x},{y} screen={screen_x},{screen_y} range={:?},{:?}",
                profile.x_range, profile.y_range
            );
        }
        let normalized_x = normalize_axis(x, profile.x_range);
        let normalized_y = normalize_axis(y, profile.y_range);
        shared.set_touch_pointer(normalized_x * 2.0 - 1.0, 1.0 - normalized_y * 2.0);
        if !TOUCH_SEEN.swap(true, std::sync::atomic::Ordering::Relaxed) {
            eprintln!("全局触摸输入已连接");
        }
    }

    struct TouchDevice {
        preparsed: Vec<u8>,
        caps: HIDP_CAPS,
        value_caps: Vec<HIDP_VALUE_CAPS>,
        x_range: (i32, i32),
        y_range: (i32, i32),
        has_contact_identifier: bool,
    }

    impl TouchDevice {
        fn decode(&self, report: &[u8]) -> Option<(u32, u32)> {
            let count = self
                .usage_value(report, TOUCH_USAGE_PAGE, CONTACT_COUNT_USAGE, 0)
                .unwrap_or(1);
            if count == 0 {
                return None;
            }
            for link in 1..self.caps.NumberLinkCollectionNodes {
                let contact =
                    self.usage_value(report, TOUCH_USAGE_PAGE, CONTACT_IDENTIFIER_USAGE, link);
                let tip = self.usage_value(report, TOUCH_USAGE_PAGE, TIP_SWITCH_USAGE, link);
                let active = contact
                    .map(|value| value != 0)
                    .or_else(|| tip.map(|value| value != 0))
                    .unwrap_or(!self.has_contact_identifier);
                if !active {
                    continue;
                }
                let Some(x) = self.usage_value(report, GENERIC_DESKTOP_PAGE, AXIS_X_USAGE, link)
                else {
                    continue;
                };
                let Some(y) = self.usage_value(report, GENERIC_DESKTOP_PAGE, AXIS_Y_USAGE, link)
                else {
                    continue;
                };
                return Some((x, y));
            }
            None
        }

        fn usage_value(&self, report: &[u8], page: u16, usage: u16, link: u16) -> Option<u32> {
            let cap = self.value_cap(page, usage, link)?;
            let preparsed = PHIDP_PREPARSED_DATA(self.preparsed.as_ptr() as isize);
            let mut value = 0u32;
            let status = unsafe {
                HidP_GetUsageValue(
                    HidP_Input,
                    page,
                    Some(link),
                    usage,
                    &mut value,
                    preparsed,
                    report,
                )
            };
            if status == HIDP_STATUS_SUCCESS {
                return Some(value);
            }
            if status != HIDP_STATUS_IS_VALUE_ARRAY {
                return None;
            }
            let byte_length = (cap.BitSize as usize * cap.ReportCount as usize).div_ceil(8);
            let mut bytes = vec![0u8; byte_length];
            let status = unsafe {
                HidP_GetUsageValueArray(
                    HidP_Input,
                    page,
                    Some(link),
                    usage,
                    &mut bytes,
                    preparsed,
                    report,
                )
            };
            (status == HIDP_STATUS_SUCCESS)
                .then(|| parse_hid_value(&bytes, cap.BitSize))
                .flatten()
        }

        fn value_cap(&self, page: u16, usage: u16, link: u16) -> Option<&HIDP_VALUE_CAPS> {
            self.value_caps.iter().find(|cap| {
                if cap.UsagePage != page || cap.IsRange || cap.LinkCollection != link {
                    return false;
                }
                unsafe { cap.Anonymous.NotRange.Usage == usage }
            })
        }
    }

    fn load_touch_device(device: windows::Win32::Foundation::HANDLE) -> Option<TouchDevice> {
        let mut size = 0u32;
        let probe =
            unsafe { GetRawInputDeviceInfoW(Some(device), RIDI_PREPARSEDDATA, None, &mut size) };
        if probe == u32::MAX || size == 0 {
            return None;
        }
        let mut preparsed = vec![0u8; size as usize];
        let copied = unsafe {
            GetRawInputDeviceInfoW(
                Some(device),
                RIDI_PREPARSEDDATA,
                Some(preparsed.as_mut_ptr().cast()),
                &mut size,
            )
        };
        if copied == u32::MAX {
            return None;
        }
        let preparsed_handle = PHIDP_PREPARSED_DATA(preparsed.as_ptr() as isize);
        let mut caps = HIDP_CAPS::default();
        if unsafe { HidP_GetCaps(preparsed_handle, &mut caps) } != HIDP_STATUS_SUCCESS
            || caps.UsagePage != TOUCH_USAGE_PAGE
            || caps.Usage != TOUCH_SCREEN_USAGE
            || caps.NumberInputValueCaps == 0
        {
            return None;
        }
        let mut value_caps = vec![HIDP_VALUE_CAPS::default(); caps.NumberInputValueCaps as usize];
        let mut value_count = caps.NumberInputValueCaps;
        if unsafe {
            HidP_GetValueCaps(
                HidP_Input,
                value_caps.as_mut_ptr(),
                &mut value_count,
                preparsed_handle,
            )
        } != HIDP_STATUS_SUCCESS
        {
            return None;
        }
        value_caps.truncate(value_count as usize);
        let x_range = value_range(&value_caps, AXIS_X_USAGE)?;
        let y_range = value_range(&value_caps, AXIS_Y_USAGE)?;
        let has_contact_identifier = value_caps.iter().any(|cap| {
            cap.UsagePage == TOUCH_USAGE_PAGE
                && !cap.IsRange
                && unsafe { cap.Anonymous.NotRange.Usage == CONTACT_IDENTIFIER_USAGE }
        });
        Some(TouchDevice {
            preparsed,
            caps,
            value_caps,
            x_range,
            y_range,
            has_contact_identifier,
        })
    }

    fn value_range(value_caps: &[HIDP_VALUE_CAPS], usage: u16) -> Option<(i32, i32)> {
        value_caps.iter().find_map(|cap| {
            (cap.UsagePage == GENERIC_DESKTOP_PAGE
                && !cap.IsRange
                && unsafe { cap.Anonymous.NotRange.Usage == usage }
                && cap.LogicalMax > cap.LogicalMin)
                .then_some((cap.LogicalMin, cap.LogicalMax))
        })
    }

    fn parse_hid_value(bytes: &[u8], bit_size: u16) -> Option<u32> {
        match bit_size {
            1..=8 => bytes.first().copied().map(u32::from),
            9..=16 if bytes.len() >= 2 => Some(u32::from(u16::from_le_bytes([bytes[0], bytes[1]]))),
            17..=32 if bytes.len() >= 4 => {
                Some(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
            }
            _ => None,
        }
    }

    fn normalize_axis(value: u32, range: (i32, i32)) -> f32 {
        let (minimum, maximum) = range;
        if maximum <= minimum {
            return 0.5;
        }
        ((f64::from(value) - f64::from(minimum)) / (f64::from(maximum) - f64::from(minimum)))
            .clamp(0.0, 1.0) as f32
    }

    fn map_axis(value: u32, range: (i32, i32), extent: i32) -> i32 {
        (normalize_axis(value, range) * (extent.max(1) - 1) as f32).round() as i32
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn touch_axis_maps_to_the_primary_screen() {
            assert_eq!(map_axis(0, (0, 2520), 1920), 0);
            assert_eq!(map_axis(1260, (0, 2520), 1920), 960);
            assert_eq!(map_axis(2520, (0, 2520), 1920), 1919);
        }

        #[test]
        fn hid_values_parse_little_endian_arrays() {
            assert_eq!(parse_hid_value(&[0x12], 8), Some(0x12));
            assert_eq!(parse_hid_value(&[0x34, 0x12], 16), Some(0x1234));
            assert_eq!(
                parse_hid_value(&[0x78, 0x56, 0x34, 0x12], 32),
                Some(0x12345678)
            );
        }
    }
}

#[cfg(target_os = "windows")]
pub fn spawn(shared: Arc<Shared>) {
    windows_impl::spawn(shared);
}

#[cfg(not(target_os = "windows"))]
pub fn spawn(_shared: Arc<Shared>) {}

#[cfg(not(target_os = "windows"))]
#[allow(dead_code)]
fn keep_imports_for_non_windows(_: InputKind, _: Shared) {}
