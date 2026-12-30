use std::path::Path;

pub(crate) use recite_protocol::MachinePathProjection;

#[cfg(unix)]
use std::os::unix::ffi::OsStrExt;
#[cfg(windows)]
use std::os::windows::ffi::OsStrExt;

#[cfg(test)]
mod tests;

pub(crate) fn machine_path(path: &Path) -> MachinePathProjection {
    #[cfg(unix)]
    {
        let bytes = path.as_os_str().as_bytes();
        match std::str::from_utf8(bytes) {
            Ok(value) => MachinePathProjection::Utf8(value.to_owned()),
            Err(_) => MachinePathProjection::UnixBytes(hex::encode(bytes)),
        }
    }

    #[cfg(windows)]
    {
        let units = path.as_os_str().encode_wide().collect::<Vec<_>>();
        match String::from_utf16(&units) {
            Ok(value) => MachinePathProjection::Utf8(value),
            Err(_) => MachinePathProjection::WindowsWtf16(units),
        }
    }

    #[cfg(not(any(unix, windows)))]
    {
        MachinePathProjection::Utf8(path.to_string_lossy().into_owned())
    }
}
