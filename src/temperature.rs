//! Read-only fallback for a single Windows battery when WMI has no reading.
use std::{
    ffi::OsString,
    fs::File,
    os::windows::{ffi::OsStringExt, io::AsRawHandle},
    ptr,
};
use windows_sys::Win32::{
    Devices::DeviceAndDriverInstallation::*,
    System::{Power::*, IO::DeviceIoControl},
};

fn query(file: &File, input: &BATTERY_QUERY_INFORMATION, tag_only: bool) -> std::io::Result<u32> {
    let mut value = 0u32;
    let mut bytes = 0;
    let timeout = 0u32;
    let (code, data, size) = if tag_only {
        (
            IOCTL_BATTERY_QUERY_TAG,
            ptr::from_ref(&timeout).cast(),
            size_of_val(&timeout),
        )
    } else {
        (
            IOCTL_BATTERY_QUERY_INFORMATION,
            ptr::from_ref(input).cast(),
            size_of_val(input),
        )
    };
    // Both query codes return one ULONG. The synchronous call borrows live buffers.
    let ok = unsafe {
        DeviceIoControl(
            file.as_raw_handle(),
            code,
            data,
            size as u32,
            ptr::from_mut(&mut value).cast(),
            4,
            &mut bytes,
            ptr::null_mut(),
        )
    };
    if ok == 0 {
        return Err(std::io::Error::last_os_error());
    }
    if bytes != 4 {
        return Err(std::io::ErrorKind::InvalidData.into());
    }
    Ok(value)
}

pub(super) fn read() -> std::io::Result<u32> {
    let mut len = 0;
    let flags = CM_GET_DEVICE_INTERFACE_LIST_PRESENT;
    // The size is measured in UTF-16 code units including the final double NUL.
    let status = unsafe {
        CM_Get_Device_Interface_List_SizeW(&mut len, &GUID_DEVICE_BATTERY, ptr::null(), flags)
    };
    if status != CR_SUCCESS || len < 2 {
        return Err(std::io::ErrorKind::NotFound.into());
    }
    let mut names = vec![0u16; len as usize];
    let status = unsafe {
        CM_Get_Device_Interface_ListW(
            &GUID_DEVICE_BATTERY,
            ptr::null(),
            names.as_mut_ptr(),
            len,
            flags,
        )
    };
    if status != CR_SUCCESS {
        return Err(std::io::ErrorKind::NotFound.into());
    }
    let mut paths = names.split(|&v| v == 0).filter(|s| !s.is_empty());
    let path = paths.next().ok_or(std::io::ErrorKind::NotFound)?;
    if paths.next().is_some() {
        return Err(std::io::ErrorKind::Unsupported.into());
    }
    let file = File::open(OsString::from_wide(path))?;
    let mut info = BATTERY_QUERY_INFORMATION {
        InformationLevel: BatteryTemperature,
        ..Default::default()
    };
    info.BatteryTag = query(&file, &info, true)?;
    if info.BatteryTag == 0 {
        return Err(std::io::ErrorKind::NotFound.into());
    }
    query(&file, &info, false)
}
