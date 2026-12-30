//! Where a Mac runs Mystify from. A new download can be opened right in its disk image, and macOS
//! starts it from a temporary place then. Neither can be updated, and both are gone later.
use super::*;
use std::path::Path;

const TEXT: &str = "Drag Mystify into your Applications folder and open it there. Until then it can’t update itself or open at login.";

/// Whether this copy has not been installed.
pub fn uninstalled() -> bool {
    std::env::current_exe().is_ok_and(|exe| temporary(&exe))
}

pub fn temporary(exe: &Path) -> bool {
    let in_app = exe.ancestors().any(|dir| dir.extension().is_some_and(|e| e == "app"));
    in_app && (exe.components().any(|part| part.as_os_str() == "AppTranslocation") || read_only(exe))
}

/// Whether the disk takes no changes, like the image of a download. Folders of the system lie on
/// such a disk too, but nobody can put an app there.
fn read_only(path: &Path) -> bool {
    use std::os::unix::ffi::OsStrExt;
    let Ok(path) = std::ffi::CString::new(path.as_os_str().as_bytes()) else { return false };
    let mut disk = std::mem::MaybeUninit::<libc::statfs>::uninit();
    // SAFETY: the path ends with a zero, and `disk` is only read once the call has filled it.
    unsafe { libc::statfs(path.as_ptr(), disk.as_mut_ptr()) == 0 && disk.assume_init().f_flags & libc::MNT_RDONLY as u32 != 0 }
}

/// Asks once to install the app, in a window of the system beside the one of Mystify.
pub fn ask_to_install() {
    let asked = mystify_core::user_data::data_dir().join("asked-to-install");
    if !uninstalled() || asked.exists() {
        return;
    }
    let _ = std::fs::write(asked, b"");
    std::thread::spawn(|| {
        let open = tr("Open Applications");
        let answer = native::ask(tr("Move Mystify to Applications"), tr(TEXT), tr("Not Now"), open).output();
        if answer.is_ok_and(|a| String::from_utf8_lossy(&a.stdout).trim() == open) {
            let _ = std::process::Command::new("/usr/bin/open").arg("/Applications").spawn();
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_download_is_told_from_an_installed_app() {
        let inside = "Mystify.app/Contents/MacOS/Mystify";
        assert!(temporary(&Path::new("/private/var/folders/x/T/AppTranslocation/1-2/d").join(inside)));
        for dir in ["/Applications", "/Users/me/Applications", "/Volumes/Music"] {
            assert!(!temporary(&Path::new(dir).join(inside)), "{dir}");
        }
        assert!(!temporary(Path::new("/Users/me/Mystify/target/release/Mystify")));
    }

    #[test]
    fn a_disk_that_takes_no_changes_is_recognized() {
        assert!(read_only(Path::new("/System/Library")));
        assert!(!read_only(&std::env::temp_dir()));
        assert!(!read_only(Path::new("/there/is/no/such/file")));
    }
}
