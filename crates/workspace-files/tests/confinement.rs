#![cfg(windows)]

use serde_json::{Value, json};
use std::{
    cell::Cell,
    fs,
    os::windows::{
        ffi::OsStrExt,
        fs::{symlink_dir, symlink_file},
        process::CommandExt,
    },
    path::Path,
    process::Command,
};
use tempfile::tempdir;
use windows::{Win32::Storage::FileSystem::GetShortPathNameW, core::PCWSTR};
use workspace_files::{Permission, Prepared, Workspace, prepare, read_snapshot, save_copy};

type Test = Result<(), Box<dyn std::error::Error>>;

fn call(w: &Workspace, name: &str, mut args: Value) -> Result<Prepared, String> {
    args["workspace"] = json!(w.id());
    prepare(std::slice::from_ref(w), name, &args)
}
fn write(w: &Workspace, path: &str) -> Result<Prepared, String> {
    call(
        w,
        "files_change",
        json!({"action":"write","path":path,"content":"revised"}),
    )
}

#[test]
fn no_relative_escape_no_executable_or_ambient_access() -> Test {
    let dir = tempdir()?;
    let inside = dir.path().join("inside");
    fs::create_dir(&inside)?;
    fs::write(dir.path().join("outside.txt"), "canary")?;
    let w = Workspace::grant(&inside, Permission::Allow)?;
    assert!(Workspace::grant(Path::new(r"C:\"), Permission::ReadOnly).is_err());
    for name in [
        "../outside.txt",
        r"..\outside.txt",
        r"\\server\outside.txt",
        r"\\.\C:\x.html",
        r"\\?\C:\x.html",
        r"C:outside.txt",
        r"C:\outside.txt",
        "file:///C:/outside.txt",
        "AUX.txt",
        "CONOUT$.html",
        "COM².md",
        "LPT４.txt",
        "aux:evil",
        "test.html:evil.txt",
        "test.html.",
        "trailing. /file.md",
        "out\u{202e}exe.txt",
        "a\nb.md",
        "test\n.exe",
        "test.log::$DATA",
        "x\\.\\y.md",
        "../",
        "a//x.json",
        ".git/hooks/prepare-commit-msg",
        ".vscode/settings.json",
        ".ssh/config.txt",
        ".env",
        "credentials.json",
    ] {
        assert!(write(&w, name).is_err(), "{name:?}");
        assert!(
            call(&w, "files_read", json!({"path":name})).is_err(),
            "{name:?}"
        );
    }
    for name in [
        "a.ps1", "a.cmd", "a.exe", "a.hta", "a.url", "a.dll", "a.sys", "a.bat", "a.lnk", "a.scf",
        "a.vbs", "a.js.exe", "a.docm", "a.zip",
    ] {
        assert!(write(&w, name).is_err(), "{name}");
    }
    assert!(
        call(
            &w,
            "files_change",
            json!({"action":"create","path":"n.md","content":"x\0y"})
        )
        .is_err()
    );
    assert_eq!(
        fs::read_to_string(dir.path().join("outside.txt"))?,
        "canary"
    );
    assert_eq!(fs::read_dir(&inside)?.count(), 0);
    Ok(())
}

#[test]
fn hard_links_cannot_be_read_changed_or_imported() -> Test {
    let dir = tempdir()?;
    let inside = dir.path().join("inside");
    fs::create_dir(&inside)?;
    let outside = dir.path().join("outside.md");
    fs::write(&outside, "foreign")?;
    let alias = inside.join("public.md");
    fs::hard_link(&outside, &alias)?;
    let w = Workspace::grant(&inside, Permission::Allow)?;
    assert!(read_snapshot(&alias).is_err());
    assert!(write(&w, "public.md").is_err());
    assert!(call(&w, "files_read", json!({"path":"public.md"})).is_err());
    assert!(
        call(
            &w,
            "files_change",
            json!({"action":"delete","path":"public.md"})
        )
        .is_err()
    );
    let Prepared::Done(scan) = call(&w, "files_search", json!({"query":"foreign"}))? else {
        panic!()
    };
    assert!(!scan.text.contains("public.md"));
    assert_eq!(fs::read_to_string(&outside)?, "foreign");
    Ok(())
}

#[test]
fn junction_redirect_never_receives_snapshots_changes_or_approval() -> Test {
    let dir = tempdir()?;
    fs::create_dir(dir.path().join("outside"))?;
    let outer = dir.path().join("outside/file.md");
    fs::write(&outer, "secret")?;
    let inside = dir.path().join("inside");
    fs::create_dir(&inside)?;
    fs::create_dir(inside.join("entry"))?;
    fs::write(inside.join("entry/file.md"), "existing")?;
    let w = Workspace::grant(&inside, Permission::Allow)?;
    let Prepared::Change(pending) = write(&w, "entry/file.md")? else {
        panic!()
    };
    fs::rename(inside.join("entry"), inside.join("old"))?;
    // Test fixture only. No shell is ever used in the production library.
    // The command is a literal, operating only in this disposable directory.
    let link = Command::new("cmd.exe")
        .current_dir(dir.path())
        .creation_flags(0x08000000)
        .args(["/d", "/c", "mklink", "/J", r"inside\entry", "outside"])
        .output()?;
    assert!(
        link.status.success(),
        "Could not create junction fixture: {}",
        String::from_utf8_lossy(&link.stderr)
    );
    let entry = inside.join("entry");
    assert_eq!(fs::read_to_string(entry.join("file.md"))?, "secret");
    assert!(Workspace::grant(&entry, Permission::ReadOnly).is_err());
    assert!(Workspace::managed(&entry.join("cache")).is_err());
    assert!(read_snapshot(&entry.join("file.md")).is_err());
    assert!(save_copy(&entry.join("new.md"), b"attack").is_err());
    assert!(pending.commit(|| true).is_err());
    assert!(write(&w, "entry/file.md").is_err());
    assert!(call(&w, "files_read", json!({"path":"entry/file.md"})).is_err());
    assert!(
        call(
            &w,
            "files_change",
            json!({"action":"move","path":"old/file.md","to":"entry/new.md"})
        )
        .is_err()
    );
    let Prepared::Done(scan) = call(&w, "files_search", json!({"query":"secret"}))? else {
        panic!()
    };
    assert!(!scan.text.contains("secret"));
    assert_eq!(fs::read_to_string(&outer)?, "secret");
    assert_eq!(fs::read_dir(dir.path().join("outside"))?.count(), 1);
    fs::remove_dir(&entry)?;
    Ok(())
}

#[test]
fn symbolic_links_are_rejected_when_windows_allows_creating_the_fixture() -> Test {
    let dir = tempdir()?;
    let inside = dir.path().join("inside");
    let outside = dir.path().join("outside");
    fs::create_dir(&inside)?;
    fs::create_dir(&outside)?;
    let secret = outside.join("report.md");
    fs::write(&secret, "unshared")?;
    match symlink_file(&secret, inside.join("via.md")) {
        Err(err) if err.raw_os_error() == Some(1314) => {
            eprintln!(
                "Windows denied symlink fixture creation (privilege 1314). Junction and hard-link cases run independently."
            );
            return Ok(());
        }
        result => result?,
    }
    symlink_dir(&outside, inside.join("elsewhere"))?;
    let w = Workspace::grant(&inside, Permission::Allow)?;
    for name in ["via.md", "elsewhere/report.md"] {
        assert!(read_snapshot(&inside.join(name)).is_err());
        assert!(call(&w, "files_read", json!({"path":name})).is_err());
        assert!(write(&w, name).is_err());
    }
    assert_eq!(fs::read_to_string(&secret)?, "unshared");
    Ok(())
}

#[test]
fn short_file_aliases_do_not_bypass_the_name_policy() -> Test {
    let dir = tempdir()?;
    let path = dir.path().join("Long Name Report.md");
    fs::write(&path, "sensitive")?;
    let wide: Vec<_> = path.as_os_str().encode_wide().chain([0]).collect();
    let mut buffer = [0u16; 2048];
    // SAFETY: NUL-terminated input and bounded mutable output.
    let n = unsafe { GetShortPathNameW(PCWSTR(wide.as_ptr()), Some(&mut buffer)) } as usize;
    assert!(n > 0 && n < buffer.len());
    let short = String::from_utf16(&buffer[..n])?;
    let name = Path::new(&short).file_name().unwrap().to_str().unwrap();
    if name.contains('~') {
        let w = Workspace::grant(dir.path(), Permission::Allow)?;
        assert!(read_snapshot(&dir.path().join(name)).is_err());
        assert!(write(&w, name).is_err());
        assert!(call(&w, "files_read", json!({"path":name})).is_err());
    } else {
        eprintln!("Short-name creation disabled on this volume.");
    }
    Ok(())
}

#[test]
fn staging_keeps_the_original_and_its_download_zone_intact() -> Test {
    let dir = tempdir()?;
    let path = dir.path().join("index.html");
    let stream = dir.path().join("index.html:Zone.Identifier");
    fs::write(&path, "original")?;
    fs::write(&stream, "[ZoneTransfer]\r\nZoneId=3")?;
    let w = Workspace::grant(dir.path(), Permission::Ask)?;
    let Prepared::Change(proposal) = write(&w, "index.html")? else {
        panic!()
    };
    assert!(proposal.commit(|| true).is_err());
    assert_eq!(fs::read_to_string(&path)?, "original");
    assert_eq!(fs::read_to_string(&stream)?, "[ZoneTransfer]\r\nZoneId=3");
    assert_eq!(fs::read_dir(dir.path())?.count(), 1);
    Ok(())
}

#[test]
fn final_validation_detects_replacement_during_staging() -> Test {
    let dir = tempdir()?;
    let file = dir.path().join("report.md");
    fs::write(&file, "before")?;
    let w = Workspace::grant(dir.path(), Permission::Ask)?;
    let Prepared::Change(proposal) = write(&w, "report.md")? else {
        panic!()
    };
    let hit = Cell::new(0);
    let response = proposal.commit(|| {
        hit.set(hit.get() + 1);
        if hit.get() == 3 {
            fs::rename(&file, dir.path().join("old.md")).unwrap();
            fs::write(&file, "replacement").unwrap();
        }
        true
    });
    assert!(response.is_err());
    assert_eq!(fs::read_to_string(&file)?, "replacement");
    assert_eq!(fs::read_to_string(dir.path().join("old.md"))?, "before");
    assert_eq!(fs::read_dir(dir.path())?.count(), 2);
    Ok(())
}

#[test]
fn an_image_returns_pixels_only_for_content_mode_and_rejects_bad_media() -> Test {
    const PIXEL: &[u8] = &[
        137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 1, 0, 0, 0, 1, 8, 4,
        0, 0, 0, 181, 28, 12, 2, 0, 0, 0, 11, 73, 68, 65, 84, 120, 218, 99, 100, 248, 15, 0, 1, 5,
        1, 1, 39, 24, 227, 102, 0, 0, 0, 0, 73, 69, 78, 68, 174, 66, 96, 130,
    ];
    let dir = tempdir()?;
    let w = Workspace::grant(dir.path(), Permission::ReadOnly)?;
    let pixel = dir.path().join("pixel.png");
    fs::write(&pixel, PIXEL)?;
    let Prepared::Done(structure) = call(
        &w,
        "files_read",
        json!({"path":"pixel.png","mode":"structure"}),
    )?
    else {
        panic!()
    };
    assert!(structure.image.is_none());
    let Prepared::Done(content) = call(&w, "files_read", json!({"path":"pixel.png"}))? else {
        panic!()
    };
    let (mime, bytes) = content.image.unwrap();
    assert_eq!(mime, "image/png");
    assert_eq!(bytes[..8], PIXEL[..8]);
    assert!(!content.text.contains("iVBOR"));
    fs::write(&pixel, b"not a PNG")?;
    assert!(call(&w, "files_read", json!({"path":"pixel.png"})).is_err());
    Ok(())
}
