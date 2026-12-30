//! Safe, high-performance in-process Windows Registry helper using native Win32 APIs.
//! Eliminates spawning `reg.exe` and `conhost.exe` subprocesses on startup.

#[cfg(windows)]
#[allow(dead_code)]
pub mod native {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Foundation::ERROR_SUCCESS;
    use windows_sys::Win32::System::Registry::{
        RegCloseKey, RegCreateKeyExW, RegDeleteKeyW, RegDeleteValueW, RegOpenKeyExW,
        RegQueryValueExW, RegSetValueExW, HKEY_CURRENT_USER, KEY_READ, KEY_WRITE, REG_DWORD, REG_SZ,
    };

    fn to_wide(s: &str) -> Vec<u16> {
        OsStr::new(s).encode_wide().chain(std::iter::once(0)).collect()
    }

    /// Read a 32-bit unsigned integer (REG_DWORD) from HKCU.
    pub fn get_hkcu_dword(subkey: &str, value_name: &str) -> Option<u32> {
        unsafe {
            let subkey_w = to_wide(subkey);
            let mut hkey = std::mem::zeroed();
            if RegOpenKeyExW(HKEY_CURRENT_USER, subkey_w.as_ptr(), 0, KEY_READ, &mut hkey)
                != ERROR_SUCCESS
            {
                return None;
            }
            let value_w = to_wide(value_name);
            let mut val_type = 0u32;
            let mut data = 0u32;
            let mut data_len = std::mem::size_of::<u32>() as u32;
            let res = RegQueryValueExW(
                hkey,
                value_w.as_ptr(),
                std::ptr::null_mut(),
                &mut val_type,
                &mut data as *mut u32 as *mut u8,
                &mut data_len,
            );
            RegCloseKey(hkey);
            if res == ERROR_SUCCESS && val_type == REG_DWORD && data_len == 4 {
                Some(data)
            } else {
                None
            }
        }
    }

    /// Read a string (REG_SZ / REG_EXPAND_SZ) from HKCU.
    /// Pass `value_name = ""` for the `(Default)` value.
    pub fn get_hkcu_string(subkey: &str, value_name: &str) -> Option<String> {
        unsafe {
            let subkey_w = to_wide(subkey);
            let mut hkey = std::mem::zeroed();
            if RegOpenKeyExW(HKEY_CURRENT_USER, subkey_w.as_ptr(), 0, KEY_READ, &mut hkey)
                != ERROR_SUCCESS
            {
                return None;
            }

            let value_w = to_wide(value_name);
            let val_ptr = if value_name.is_empty() {
                std::ptr::null()
            } else {
                value_w.as_ptr()
            };

            let mut val_type = 0u32;
            let mut data_len = 0u32;
            if RegQueryValueExW(
                hkey,
                val_ptr,
                std::ptr::null_mut(),
                &mut val_type,
                std::ptr::null_mut(),
                &mut data_len,
            ) != ERROR_SUCCESS
                || data_len == 0
            {
                RegCloseKey(hkey);
                return None;
            }

            let mut buf = vec![0u8; data_len as usize];
            let res = RegQueryValueExW(
                hkey,
                val_ptr,
                std::ptr::null_mut(),
                &mut val_type,
                buf.as_mut_ptr(),
                &mut data_len,
            );
            RegCloseKey(hkey);

            if res != ERROR_SUCCESS {
                return None;
            }

            // Convert wide characters to Rust String
            let u16_slice =
                std::slice::from_raw_parts(buf.as_ptr() as *const u16, (data_len as usize) / 2);
            let end = u16_slice
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(u16_slice.len());
            String::from_utf16(&u16_slice[..end]).ok()
        }
    }

    /// Write a string (REG_SZ) to HKCU.
    /// Creates the subkey path if it does not already exist.
    /// Pass `value_name = ""` for the `(Default)` value.
    pub fn set_hkcu_string(subkey: &str, value_name: &str, data: &str) -> Result<(), String> {
        unsafe {
            let subkey_w = to_wide(subkey);
            let mut hkey = std::mem::zeroed();
            let mut disp = 0u32;
            if RegCreateKeyExW(
                HKEY_CURRENT_USER,
                subkey_w.as_ptr(),
                0,
                std::ptr::null(),
                0,
                KEY_WRITE,
                std::ptr::null(),
                &mut hkey,
                &mut disp,
            ) != ERROR_SUCCESS
            {
                return Err(format!("Failed to create/open HKCU\\{subkey}"));
            }

            let value_w = to_wide(value_name);
            let val_ptr = if value_name.is_empty() {
                std::ptr::null()
            } else {
                value_w.as_ptr()
            };

            let data_w = to_wide(data);
            let data_bytes =
                std::slice::from_raw_parts(data_w.as_ptr() as *const u8, data_w.len() * 2);

            let res = RegSetValueExW(
                hkey,
                val_ptr,
                0,
                REG_SZ,
                data_bytes.as_ptr(),
                data_bytes.len() as u32,
            );
            RegCloseKey(hkey);

            if res == ERROR_SUCCESS {
                Ok(())
            } else {
                Err(format!("RegSetValueExW failed with code {res}"))
            }
        }
    }

    /// Delete a specific value from an HKCU subkey.
    pub fn delete_hkcu_value(subkey: &str, value_name: &str) -> bool {
        unsafe {
            let subkey_w = to_wide(subkey);
            let mut hkey = std::mem::zeroed();
            if RegOpenKeyExW(HKEY_CURRENT_USER, subkey_w.as_ptr(), 0, KEY_WRITE, &mut hkey)
                != ERROR_SUCCESS
            {
                return false;
            }
            let value_w = to_wide(value_name);
            let res = RegDeleteValueW(hkey, value_w.as_ptr());
            RegCloseKey(hkey);
            res == ERROR_SUCCESS
        }
    }

    /// Delete an entire subkey from HKCU.
    pub fn delete_hkcu_key(subkey: &str) -> bool {
        unsafe {
            let subkey_w = to_wide(subkey);
            RegDeleteKeyW(HKEY_CURRENT_USER, subkey_w.as_ptr()) == ERROR_SUCCESS
        }
    }
}
