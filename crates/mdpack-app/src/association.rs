//! Advertise supported files to Windows. Only the user chooses a default app.
use mdpack_core::i18n::tr;
use std::{ffi::OsString, io, path::Path};
use windows_sys::Win32::UI::Shell::{SHCNE_ASSOCCHANGED, SHCNF_IDLIST, SHChangeNotify};
use winreg::{
    RegKey,
    enums::{HKEY_CURRENT_USER, KEY_QUERY_VALUE, KEY_SET_VALUE},
};

const CAPABILITIES: &str = r"Software\MDZEdit\Capabilities";
const REGISTERED: &str = r"Software\RegisteredApplications";
const ASSOCIATIONS: &str = r"Software\MDZEdit\Capabilities\FileAssociations";

// Keep the existing .mdz ProgID. Each type can belong to a different copy of MDZ Edit.
fn types() -> [(&'static str, &'static str, &'static str); 3] {
    [
        (".mdz", "MDZEdit.Document", tr("MDZ Edit 文档", "MDZ Edit Document")),
        (".md", "MDZEdit.Markdown", tr("Markdown 文档", "Markdown Document")),
        (".txt", "MDZEdit.Text", tr("纯文本文档", "Plain Text Document")),
    ]
}

// Negative shell indices refer to stable ICON resource IDs in build.rs.
fn default_icon(exe: &str, ext: &str) -> String {
    let resource = match ext {
        ".mdz" => 2,
        ".md" => 3,
        ".txt" => 4,
        _ => 1,
    };
    format!(r#""{exe}",-{resource}"#)
}

fn value(root: &RegKey, key: &str, name: &str) -> io::Result<Option<String>> {
    match root.open_subkey(key).and_then(|k| k.get_value(name)) {
        Ok(v) => Ok(Some(v)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

fn owned(root: &RegKey, prog: &str, exe: &Path) -> io::Result<bool> {
    let command = format!(r"Software\Classes\{prog}\shell\open\command");
    Ok(value(root, &command, "")?.is_some_and(|s| s.eq_ignore_ascii_case(&format!(r#""{}" "%1""#, exe.display()))))
}

pub fn selection() -> io::Result<[bool; 3]> {
    let root = RegKey::predef(HKEY_CURRENT_USER);
    let exe = std::env::current_exe()?;
    let mut selected = [false; 3];
    for (i, (_, prog, _)) in types().iter().enumerate() {
        selected[i] = owned(&root, prog, &exe)?;
    }
    if !selected.contains(&true) {
        selected[0] = true;
    }
    Ok(selected)
}

// None leaves a type alone, for example when the portable CLI registers just .md.
fn apply(root: &RegKey, exe: &Path, changes: [Option<bool>; 3]) -> io::Result<()> {
    let path = exe.to_str().ok_or_else(|| {
        io::Error::other(tr(
            "程序路径无法转换为 Unicode",
            "The application path is not valid Unicode.",
        ))
    })?;
    let write = |key: &str, name: &str, v: &str| root.create_subkey(key)?.0.set_value(name, &v);
    let remove = |key: &str, name: &str, expected: &str| -> io::Result<()> {
        if value(root, key, name)?.as_deref() == Some(expected) {
            root.open_subkey_with_flags(key, KEY_QUERY_VALUE | KEY_SET_VALUE)?
                .delete_value(name)?;
        }
        Ok(())
    };
    let mut removed = false;
    for ((ext, prog, description), change) in types().into_iter().zip(changes) {
        let class = format!(r"Software\Classes\{prog}");
        let open_with = format!(r"Software\Classes\{ext}\OpenWithProgids");
        match change {
            Some(true) => {
                write(&class, "", description)?;
                write(&format!(r"{class}\DefaultIcon"), "", &default_icon(path, ext))?;
                write(
                    &format!(r"{class}\shell\open\command"),
                    "",
                    &format!(r#""{path}" "%1""#),
                )?;
                write(&open_with, prog, "")?;
                write(ASSOCIATIONS, ext, prog)?;
            }
            Some(false) if owned(root, prog, exe)? => {
                remove(&open_with, prog, "")?;
                // Only legacy MDZ installers wrote the extension's default value.
                if ext == ".mdz" {
                    remove(r"Software\Classes\.mdz", "", prog)?;
                }
                remove(ASSOCIATIONS, ext, prog)?;
                root.delete_subkey_all(&class)?;
                removed = true;
            }
            _ => {}
        }
    }
    if changes.contains(&Some(true)) {
        write(CAPABILITIES, "ApplicationName", "MDZ Edit")?;
        write(
            CAPABILITIES,
            "ApplicationDescription",
            tr(
                "编辑 MDZ、Markdown 和纯文本文档",
                "Edit MDZ, Markdown and plain text documents",
            ),
        )?;
        write(REGISTERED, "MDZ Edit", CAPABILITIES)?;
    } else if removed {
        // Keep shared metadata while any format is still registered.
        for (ext, _, _) in types() {
            if value(root, ASSOCIATIONS, ext)?.is_some() {
                return Ok(());
            }
        }
        remove(REGISTERED, "MDZ Edit", CAPABILITIES)?;
        if root.open_subkey(CAPABILITIES).is_ok() {
            root.delete_subkey_all(CAPABILITIES)?;
        }
    }
    Ok(())
}

pub fn configure(changes: [Option<bool>; 3]) -> io::Result<()> {
    apply(&RegKey::predef(HKEY_CURRENT_USER), &std::env::current_exe()?, changes)?;
    // SHCNE_ASSOCCHANGED takes no item pointers.
    unsafe {
        SHChangeNotify(
            SHCNE_ASSOCCHANGED as i32,
            SHCNF_IDLIST,
            std::ptr::null(),
            std::ptr::null(),
        );
    }
    Ok(())
}

pub fn command(args: impl Iterator<Item = OsString>) -> io::Result<bool> {
    let mut changes = [None; 3];
    for arg in args {
        let flag = arg.to_string_lossy();
        let (enable, suffix) = if let Some(ext) = flag.strip_prefix("--register-") {
            (true, ext)
        } else if let Some(ext) = flag.strip_prefix("--unregister-") {
            (false, ext)
        } else if changes == [None; 3] {
            return Ok(false);
        } else {
            return Err(io::Error::other(tr(
                "不能混用文件路径与注册命令",
                "File paths cannot be combined with registration options.",
            )));
        };
        let i = types()
            .iter()
            .position(|(ext, _, _)| &ext[1..] == suffix)
            .ok_or_else(|| io::Error::other(tr("不支持的文件关联", "Unsupported file association.")))?;
        changes[i] = Some(enable);
    }
    if changes == [None; 3] {
        return Ok(false);
    }
    let paths = mdpack_core::storage::AppPaths::discover();
    crate::activate_language(mdpack_core::storage::AppSettings::load(&paths).language);
    configure(changes)?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn isolated_registration_preserves_defaults_and_quotes_paths() -> io::Result<()> {
        let user = RegKey::predef(HKEY_CURRENT_USER);
        let scratch = format!(r"Software\MDZEdit-Test-{}", std::process::id());
        let (root, _) = user.create_subkey(&scratch)?;
        let result = (|| -> io::Result<()> {
            let exe = Path::new(r"D:\测试 目录\mdzedit.exe");
            let other = Path::new(r"D:\portable\mdzedit.exe");
            for (ext, _, _) in types() {
                root.create_subkey(format!(r"Software\Classes\{ext}"))?
                    .0
                    .set_value("", &"Other.Editor")?;
            }
            for _ in 0..2 {
                apply(&root, exe, [Some(true), None, None])?;
            }
            assert_eq!(value(&root, ASSOCIATIONS, ".mdz")?.as_deref(), Some("MDZEdit.Document"));
            assert_eq!(value(&root, ASSOCIATIONS, ".md")?, None);
            assert_eq!(value(&root, ASSOCIATIONS, ".txt")?, None);
            apply(&root, exe, [None, Some(true), Some(true)])?;
            for (ext, prog, _) in types() {
                assert!(owned(&root, prog, exe)?);
                let icon = value(&root, &format!(r"Software\Classes\{prog}\DefaultIcon"), "")?.unwrap();
                let id = match ext { ".mdz" => 2, ".md" => 3, ".txt" => 4, _ => unreachable!() };
                assert_eq!(icon, format!(r#""D:\测试 目录\mdzedit.exe",-{id}"#));
                assert_eq!(value(&root, ASSOCIATIONS, ext)?.as_deref(), Some(prog));
                assert_eq!(
                    value(&root, &format!(r"Software\Classes\{ext}\OpenWithProgids"), prog)?.as_deref(),
                    Some("")
                );
                assert_eq!(
                    value(&root, &format!(r"Software\Classes\{prog}\shell\open\command"), "")?.as_deref(),
                    Some(r#""D:\测试 目录\mdzedit.exe" "%1""#)
                );
            }
            apply(&root, other, [None, Some(true), None])?;
            apply(&root, exe, [Some(false); 3])?;
            assert_eq!(value(&root, REGISTERED, "MDZ Edit")?.as_deref(), Some(CAPABILITIES));
            assert!(owned(&root, "MDZEdit.Markdown", other)?);
            assert_eq!(value(&root, ASSOCIATIONS, ".mdz")?, None);
            assert_eq!(value(&root, ASSOCIATIONS, ".txt")?, None);
            apply(&root, other, [Some(false); 3])?;
            apply(&root, other, [Some(false); 3])?;
            assert_eq!(value(&root, REGISTERED, "MDZ Edit")?, None);
            for (ext, prog, _) in types() {
                let key = format!(r"Software\Classes\{ext}");
                assert_eq!(value(&root, &key, "")?.as_deref(), Some("Other.Editor"));
                assert_eq!(value(&root, &format!(r"{key}\OpenWithProgids"), prog)?, None);
                assert!(root.open_subkey(format!(r"Software\Classes\{prog}")).is_err());
            }
            Ok(())
        })();
        drop(root);
        user.delete_subkey_all(&scratch)?;
        result
    }
}
