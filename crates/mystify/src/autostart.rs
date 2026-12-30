//! Starts Mystify with the computer. The entry of the system is the only place that remembers it: a
//! per-user Run command on Windows, a launch agent on macOS.
use std::{io, path::Path};

const NORMAL: &str = "--autostart";
const MINIMIZED: &str = "--autostart-minimized";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    #[default]
    Off,
    Normal,
    Minimized,
}

impl Mode {
    pub fn from_arg(arg: Option<&str>) -> Self {
        match arg {
            Some(NORMAL) => Self::Normal,
            Some(MINIMIZED) => Self::Minimized,
            _ => Self::Off,
        }
    }

    fn arg(self) -> Option<&'static str> {
        match self {
            Self::Off => None,
            Self::Normal => Some(NORMAL),
            Self::Minimized => Some(MINIMIZED),
        }
    }

    pub fn current() -> io::Result<Self> {
        imp::current(&std::env::current_exe()?)
    }

    pub fn apply(self) -> io::Result<()> {
        imp::apply(&std::env::current_exe()?, self)
    }
}

#[cfg(windows)]
pub fn clear_for(exe: &Path) -> io::Result<()> {
    imp::apply(exe, Mode::Off)
}

#[cfg(windows)]
mod imp {
    use super::*;
    use windows_registry::CURRENT_USER;

    const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
    const NAME: &str = "Mystify";

    pub fn current(exe: &Path) -> io::Result<Mode> {
        read(RUN, exe)
    }

    pub fn apply(exe: &Path, mode: Mode) -> io::Result<()> {
        write(RUN, exe, mode)
    }

    fn parse(value: &str) -> Option<(&str, &str)> {
        value.strip_prefix('"')?.split_once("\" ")
    }

    fn command(path: &Path, mode: Mode) -> io::Result<Option<String>> {
        let Some(arg) = mode.arg() else { return Ok(None) };
        let path = path.to_str().ok_or(io::ErrorKind::InvalidInput)?;
        let command = format!("\"{path}\" {arg}");
        if command.encode_utf16().count() > 260 {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        Ok(Some(command))
    }

    fn read(key: &str, exe: &Path) -> io::Result<Mode> {
        let value = match CURRENT_USER.open(key).and_then(|k| k.get_string(NAME)) {
            Ok(value) => value,
            Err(error) => {
                let error = io::Error::from(error);
                return if error.kind() == io::ErrorKind::NotFound {
                    Ok(Mode::Off)
                } else {
                    Err(error)
                };
            }
        };
        let Some((path, arg)) = parse(&value) else {
            return Ok(Mode::Off);
        };
        if crate::setup::same_target(Path::new(path), exe) {
            Ok(Mode::from_arg(Some(arg)))
        } else {
            Ok(Mode::Off)
        }
    }

    fn write(key: &str, exe: &Path, mode: Mode) -> io::Result<()> {
        if let Some(command) = command(exe, mode)? {
            CURRENT_USER.create(key)?.set_string(NAME, command)?;
            return Ok(());
        }
        // An installed copy and a portable copy may coexist.
        if read(key, exe)? != Mode::Off {
            CURRENT_USER
                .options()
                .write()
                .open(key)?
                .remove_value(NAME)?;
        }
        Ok(())
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn parses_and_formats_the_run_command() {
            let value = r#""D:\Музыка и видео\Mystify portable.exe" --autostart-minimized"#;
            let (path, arg) = parse(value).unwrap();
            assert_eq!(
                Path::new(path),
                Path::new(r"D:\Музыка и видео\Mystify portable.exe")
            );
            assert_eq!(Mode::from_arg(Some(arg)), Mode::Minimized);
            assert_eq!(parse(r"C:\Mystify.exe --autostart"), None);
            assert_eq!(parse(r#""C:\Mystify.exe""#), None);
            assert_eq!(
                command(Path::new(r"C:\Mystify.exe"), Mode::Off).unwrap(),
                None
            );
            assert_eq!(
                command(Path::new(r"C:\Mystify\Mystify.exe"), Mode::Normal)
                    .unwrap()
                    .as_deref(),
                Some(r#""C:\Mystify\Mystify.exe" --autostart"#)
            );
            let long = format!(r"C:\{}\Mystify.exe", "a".repeat(260));
            assert!(command(Path::new(&long), Mode::Normal).is_err());
        }

        #[test]
        fn startup_round_trip() -> io::Result<()> {
            let key = format!(r"Software\MystifyTest-{}", uuid::Uuid::new_v4());
            let installed = Path::new(r"C:\Program Files\Mystify\Mystify.exe");
            let portable = Path::new(r"D:\Музыка и видео\Mystify portable.exe");
            assert_eq!(read(&key, installed)?, Mode::Off);
            write(&key, installed, Mode::Normal)?;
            assert_eq!(read(&key, installed)?, Mode::Normal);
            write(&key, portable, Mode::Minimized)?;
            write(&key, installed, Mode::Off)?;
            assert_eq!(read(&key, installed)?, Mode::Off);
            assert_eq!(read(&key, portable)?, Mode::Minimized);
            assert_eq!(
                CURRENT_USER.open(&key)?.get_string(NAME)?,
                r#""D:\Музыка и видео\Mystify portable.exe" --autostart-minimized"#
            );
            write(&key, portable, Mode::Off)?;
            write(&key, portable, Mode::Off)?;
            assert_eq!(read(&key, portable)?, Mode::Off);
            assert!(CURRENT_USER.open(&key)?.get_string(NAME).is_err());
            CURRENT_USER.remove_tree(key)?;
            Ok(())
        }
    }
}

#[cfg(target_os = "macos")]
mod imp {
    use super::*;
    use std::{fs, path::PathBuf};

    const LABEL: &str = "io.github.thanhngochoang.mystify";

    pub fn current(exe: &Path) -> io::Result<Mode> {
        read(&agent()?, exe)
    }

    pub fn apply(exe: &Path, mode: Mode) -> io::Result<()> {
        // macOS runs a new download from a place that is gone after a restart.
        if mode != Mode::Off && exe.components().any(|part| part.as_os_str() == "AppTranslocation") {
            return Err(io::Error::other("Mystify runs from a temporary place"));
        }
        write(&agent()?, exe, mode)
    }

    fn agent() -> io::Result<PathBuf> {
        let home = std::env::var_os("HOME").filter(|h| !h.is_empty()).ok_or(io::ErrorKind::NotFound)?;
        Ok(PathBuf::from(home).join("Library/LaunchAgents").join(format!("{LABEL}.plist")))
    }

    /// The system reads it at the next login. When Mystify ends, launchd would also end what it has
    /// started, and an update is put in place by a script that outlives it.
    fn entry(exe: &str, arg: &str) -> String {
        format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
	<key>Label</key>
	<string>{LABEL}</string>
	<key>AssociatedBundleIdentifiers</key>
	<string>{LABEL}</string>
	<key>ProgramArguments</key>
	<array>
		<string>{}</string>
		<string>{arg}</string>
	</array>
	<key>RunAtLoad</key>
	<true/>
	<key>AbandonProcessGroup</key>
	<true/>
	<key>ProcessType</key>
	<string>Interactive</string>
</dict>
</plist>
"#,
            exe.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
        )
    }

    /// The program and its argument, out of an [`entry`].
    fn parse(text: &str) -> Option<(String, &str)> {
        let list = text.split_once("<key>ProgramArguments</key>")?.1.split_once("</array>")?.0;
        let mut strings = list.split("<string>").skip(1).filter_map(|s| Some(s.split_once("</string>")?.0));
        let exe = strings.next()?.replace("&lt;", "<").replace("&gt;", ">").replace("&amp;", "&");
        Some((exe, strings.next()?))
    }

    fn read(file: &Path, exe: &Path) -> io::Result<Mode> {
        let bytes = match fs::read(file) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Mode::Off),
            bytes => bytes?,
        };
        let text = String::from_utf8_lossy(&bytes);
        let Some((path, arg)) = parse(&text) else { return Ok(Mode::Off) };
        Ok(if same(Path::new(&path), exe) { Mode::from_arg(Some(arg)) } else { Mode::Off })
    }

    fn same(a: &Path, b: &Path) -> bool {
        a == b || a.canonicalize().is_ok_and(|a| b.canonicalize().is_ok_and(|b| a == b))
    }

    fn write(file: &Path, exe: &Path, mode: Mode) -> io::Result<()> {
        let Some(arg) = mode.arg() else {
            // Another copy may have made the entry for itself.
            return if read(file, exe)? == Mode::Off { Ok(()) } else { fs::remove_file(file) };
        };
        let exe = exe.to_str().ok_or(io::ErrorKind::InvalidInput)?;
        if let Some(dir) = file.parent() {
            fs::create_dir_all(dir)?;
        }
        let new = file.with_extension("new");
        fs::write(&new, entry(exe, arg))?;
        fs::rename(&new, file)
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn startup_round_trip() -> io::Result<()> {
            let dir = std::env::temp_dir().join(format!("mystify-agent-{}", uuid::Uuid::new_v4()));
            let file = dir.join("LaunchAgents/test.plist");
            let installed = Path::new("/Applications/Mystify.app/Contents/MacOS/Mystify");
            let other = Path::new("/Users/me/Nhạc & <phim> \"50%\"/Mystify.app/Contents/MacOS/Mystify");
            assert_eq!(read(&file, installed)?, Mode::Off);
            write(&file, installed, Mode::Off)?;
            write(&file, installed, Mode::Normal)?;
            assert_eq!(read(&file, installed)?, Mode::Normal);
            write(&file, other, Mode::Minimized)?;
            let lint = std::process::Command::new("/usr/bin/plutil").arg("-lint").arg(&file).output()?;
            assert!(lint.status.success(), "{}", String::from_utf8_lossy(&lint.stdout));
            write(&file, installed, Mode::Off)?;
            assert_eq!(read(&file, installed)?, Mode::Off);
            assert_eq!(read(&file, other)?, Mode::Minimized, "the entry of another copy stays");
            write(&file, other, Mode::Off)?;
            assert!(!file.exists());
            fs::create_dir_all(&file)?;
            assert!(read(&file, other).is_err());
            fs::remove_dir_all(dir)
        }

        #[test]
        fn strange_entries_are_off() {
            for text in ["", "bplist00", "<key>ProgramArguments</key><array></array>", "<key>ProgramArguments</key><array><string>/a</string></array>"] {
                assert!(parse(text).is_none(), "{text}");
            }
        }

        #[test]
        fn a_temporary_place_is_refused() {
            let exe = Path::new("/private/var/folders/x/T/AppTranslocation/1-2/d/Mystify.app/Contents/MacOS/Mystify");
            assert!(apply(exe, Mode::Normal).is_err());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manual_and_update_launches_are_not_autostart() {
        for arg in [
            None,
            Some("--replace-instance"),
            Some("--install"),
            Some("--uninstall"),
        ] {
            assert_eq!(Mode::from_arg(arg), Mode::Off);
        }
        for mode in [Mode::Off, Mode::Normal, Mode::Minimized] {
            assert_eq!(Mode::from_arg(mode.arg()), mode);
        }
    }
}
