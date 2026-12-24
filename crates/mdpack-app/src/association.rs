//! Registration is opt-in. Windows owns the user's default-app selection.
use std::{io, path::Path};
use windows_sys::Win32::UI::Shell::{SHCNE_ASSOCCHANGED, SHCNF_IDLIST, SHChangeNotify};
use winreg::{RegKey, enums::HKEY_CURRENT_USER};

const PROG_ID: &str = "MDZEdit.Document";
const CAPABILITIES: &str = r"Software\MDZEdit\Capabilities";

fn register_in(root: &RegKey, exe: &Path) -> io::Result<()> {
    let path = exe
        .to_str()
        .ok_or_else(|| io::Error::other("程序路径无法转换为 Unicode"))?;
    let class = format!(r"Software\Classes\{PROG_ID}");
    let write =
        |key: &str, name: &str, value: &str| -> io::Result<()> { root.create_subkey(key)?.0.set_value(name, &value) };
    write(&class, "", "MDZ Edit 文档")?;
    write(&format!(r"{class}\DefaultIcon"), "", &format!(r#""{path}",0"#))?;
    write(
        &format!(r"{class}\shell\open\command"),
        "",
        &format!(r#""{path}" "%1""#),
    )?;
    write(r"Software\Classes\.mdz\OpenWithProgids", PROG_ID, "")?;
    write(CAPABILITIES, "ApplicationName", "MDZ Edit")?;
    write(
        CAPABILITIES,
        "ApplicationDescription",
        "编辑含图片与附件的 Markdown 文档",
    )?;
    write(&format!(r"{CAPABILITIES}\FileAssociations"), ".mdz", PROG_ID)?;
    write(r"Software\RegisteredApplications", "MDZ Edit", CAPABILITIES)
}

fn unregister_in(root: &RegKey, exe: &Path) -> io::Result<()> {
    use winreg::enums::{KEY_QUERY_VALUE, KEY_SET_VALUE};
    let class = format!(r"Software\Classes\{PROG_ID}");
    let command = format!(r"{class}\shell\open\command");
    let optional = |e: io::Error| {
        if e.kind() == io::ErrorKind::NotFound {
            Ok(())
        } else {
            Err(e)
        }
    };
    let current: String = match root.open_subkey(command).and_then(|k| k.get_value("")) {
        Ok(command) => command,
        Err(e) => return optional(e),
    };
    // A different portable or installed copy may now own the ProgID.
    if !current.eq_ignore_ascii_case(&format!(r#""{}" "%1""#, exe.display())) {
        return Ok(());
    }
    let remove = |key: &str, name: &str, expected: &str| -> io::Result<()> {
        let result = root
            .open_subkey_with_flags(key, KEY_QUERY_VALUE | KEY_SET_VALUE)
            .and_then(|k| {
                if k.get_value::<String, _>(name)? == expected {
                    k.delete_value(name)?;
                }
                Ok(())
            });
        result.or_else(optional)
    };
    remove(r"Software\Classes\.mdz\OpenWithProgids", PROG_ID, "")?;
    // Older installers wrote this value. Never delete the extension key.
    remove(r"Software\Classes\.mdz", "", PROG_ID)?;
    remove(r"Software\RegisteredApplications", "MDZ Edit", CAPABILITIES)?;
    root.delete_subkey_all(CAPABILITIES).or_else(optional)?;
    root.delete_subkey_all(class).or_else(optional)
}

pub fn configure(enable: bool) -> io::Result<()> {
    let change = if enable { register_in } else { unregister_in };
    change(&RegKey::predef(HKEY_CURRENT_USER), &std::env::current_exe()?)?;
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn isolated_registration_preserves_defaults_and_quotes_paths() -> io::Result<()> {
        let user = RegKey::predef(HKEY_CURRENT_USER);
        let scratch = format!(r"Software\MDZEdit-Test-{}", std::process::id());
        let (root, _) = user.create_subkey(&scratch)?;
        let result = (|| -> io::Result<()> {
            let (ext, _) = root.create_subkey(r"Software\Classes\.mdz")?;
            ext.set_value("", &"Other.Editor")?;
            for _ in 0..2 {
                register_in(&root, Path::new(r"D:\测试 目录\mdzedit.exe"))?;
            }
            let value = |path: &str, name: &str| root.open_subkey(path)?.get_value::<String, _>(name);
            assert_eq!(value(r"Software\Classes\.mdz", "")?, "Other.Editor");
            assert_eq!(
                value(r"Software\Classes\MDZEdit.Document\shell\open\command", "")?,
                r#""D:\测试 目录\mdzedit.exe" "%1""#
            );
            assert_eq!(value(r"Software\RegisteredApplications", "MDZ Edit")?, CAPABILITIES);
            assert_eq!(
                value(r"Software\MDZEdit\Capabilities\FileAssociations", ".mdz")?,
                PROG_ID
            );
            assert_eq!(value(r"Software\Classes\.mdz\OpenWithProgids", PROG_ID)?, "");
            assert!(root.open_subkey(r"Software\Classes\.md").is_err());
            unregister_in(&root, Path::new(r"D:\older copy\mdzedit.exe"))?;
            assert!(root.open_subkey(r"Software\Classes\MDZEdit.Document").is_ok());
            unregister_in(&root, Path::new(r"D:\测试 目录\mdzedit.exe"))?;
            assert_eq!(value(r"Software\Classes\.mdz", "")?, "Other.Editor");
            assert!(root.open_subkey(r"Software\Classes\MDZEdit.Document").is_err());
            assert!(value(r"Software\RegisteredApplications", "MDZ Edit").is_err());
            Ok(())
        })();
        drop(root);
        user.delete_subkey_all(&scratch)?;
        result
    }
}
