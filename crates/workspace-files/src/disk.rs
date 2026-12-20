//! Windows confinement. All access starts at a local volume. Keep a chain
//! of non-delete-sharing directory handles alive, open the final component
//! without traversing reparse points, and operate on the verified handles.
use std::{
    fs::{File, OpenOptions},
    io::{Read, Write},
    mem::{offset_of, size_of},
    os::windows::{
        ffi::OsStrExt,
        fs::OpenOptionsExt,
        io::{AsRawHandle, FromRawHandle},
    },
    path::{Path, PathBuf},
};
use uuid::Uuid;
use windows::{
    Wdk::{Foundation::OBJECT_ATTRIBUTES, Storage::FileSystem as nt},
    Win32::{
        Foundation::{
            ERROR_NO_MORE_FILES, GENERIC_READ, GENERIC_WRITE, HANDLE, OBJ_CASE_INSENSITIVE,
            OBJ_DONT_REPARSE, STATUS_OBJECT_NAME_COLLISION, STATUS_OBJECT_NAME_NOT_FOUND,
            STATUS_REPARSE_POINT_ENCOUNTERED, UNICODE_STRING,
        },
        Security::{
            DACL_SECURITY_INFORMATION, GetKernelObjectSecurity, PSECURITY_DESCRIPTOR,
            SetKernelObjectSecurity,
        },
        Storage::FileSystem::*,
        System::{IO::IO_STATUS_BLOCK, WindowsProgramming::DRIVE_FIXED},
    },
    core::{HRESULT, PCWSTR, PWSTR},
};

use crate::{Result, paths};

const UNSAFE: &str = "Access refused. Choose a regular local file or folder without links, aliases or reparse points.";
const IN_USE: &str =
    "The file or folder is locked or inaccessible. Close other editors or check permissions.";
const IO: &str = "File operation failed. Check free space and permissions.";
const CHANGED: &str = "The file changed while being read. Try again.";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Identity {
    volume: u32,
    index: u64,
    created: u64,
}

fn handle(file: &File) -> HANDLE {
    HANDLE(file.as_raw_handle())
}

fn check_drive(root: &Path) -> Result<()> {
    let path: Vec<u16> = root.as_os_str().encode_wide().chain([0]).collect();
    // SAFETY: a NUL-terminated volume root.
    if unsafe { GetDriveTypeW(PCWSTR(path.as_ptr())) } != DRIVE_FIXED {
        return Err(
            "Choose a local fixed drive. Network, removable and device drives are unavailable."
                .into(),
        );
    }
    Ok(())
}

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Access {
    Directory,
    Read,
    Replace,
    MoveOrDelete,
    CheckIdentity,
}

pub(crate) struct Leaf {
    pub file: File,
    pub identity: Identity,
    pub directory: bool,
    pub len: u64,
    pub modified_ms: u64,
    pub private: bool,
}

impl Leaf {
    fn inspect(file: File, path: &Path, access: Access) -> Result<Self> {
        let mut info = BY_HANDLE_FILE_INFORMATION::default();
        // SAFETY: the File owns the open handle and info has the required layout.
        unsafe { GetFileInformationByHandle(handle(&file), &mut info) }.map_err(|_| UNSAFE)?;
        let attrs = FILE_FLAGS_AND_ATTRIBUTES(info.dwFileAttributes);
        let directory = attrs.contains(FILE_ATTRIBUTE_DIRECTORY);
        if attrs.contains(FILE_ATTRIBUTE_REPARSE_POINT) || !directory && info.nNumberOfLinks != 1 {
            return Err(UNSAFE.into());
        }
        let private = attrs.0 & (FILE_ATTRIBUTE_SYSTEM.0 | FILE_ATTRIBUTE_HIDDEN.0) != 0;
        if matches!(access, Access::Replace | Access::MoveOrDelete)
            && (directory
                || private
                || attrs.contains(FILE_ATTRIBUTE_READONLY)
                || attrs.contains(FILE_ATTRIBUTE_ENCRYPTED))
        {
            return Err("Only ordinary writable files can be changed.".into());
        }
        // Reject short names, drive aliases and any normalization that changed
        // the intended path. No unvalidated original path is reopened for data.
        let mut actual = vec![0u16; path.as_os_str().len() + 16];
        // SAFETY: the API receives the slice's true length.
        let n =
            unsafe { GetFinalPathNameByHandleW(handle(&file), &mut actual, FILE_NAME_NORMALIZED) }
                as usize;
        if n == 0 || n >= actual.len() {
            return Err(UNSAFE.into());
        }
        let normalized = String::from_utf16(&actual[..n]).map_err(|_| UNSAFE)?;
        if !normalized
            .strip_prefix(r"\\?\")
            .is_some_and(|p| p.eq_ignore_ascii_case(path.to_str().unwrap_or("")))
        {
            return Err(UNSAFE.into());
        }
        let join = |hi: u32, lo: u32| ((hi as u64) << 32) | lo as u64;
        let created = info.ftCreationTime;
        let modified = info.ftLastWriteTime;
        let identity = Identity {
            volume: info.dwVolumeSerialNumber,
            index: join(info.nFileIndexHigh, info.nFileIndexLow),
            created: join(created.dwHighDateTime, created.dwLowDateTime),
        };
        Ok(Self {
            file,
            identity,
            directory,
            len: join(info.nFileSizeHigh, info.nFileSizeLow),
            modified_ms: (join(modified.dwHighDateTime, modified.dwLowDateTime) / 10_000)
                .saturating_sub(11_644_473_600_000),
            private,
        })
    }

    pub(crate) fn read(&mut self, max: usize) -> Result<Vec<u8>> {
        if self.directory {
            return Err("Choose a file. Use directory listing for folders.".into());
        }
        if self.len > max as u64 {
            return Err(format!(
                "File exceeds the {} KiB limit for this operation.",
                max / 1024
            ));
        }
        let mut bytes = Vec::with_capacity(self.len as usize);
        Read::by_ref(&mut self.file)
            .take(max as u64 + 1)
            .read_to_end(&mut bytes)
            .map_err(|_| IO)?;
        if bytes.len() as u64 != self.len {
            return Err(CHANGED.into());
        }
        Ok(bytes)
    }

    pub(crate) fn delete(&self) -> Result<()> {
        mark_for_deletion(&self.file)
    }

    pub(crate) fn move_to(&self, dir: &Directory, name: &str) -> Result<()> {
        rename(&self.file, dir, name, false)
    }
}

/// A pinned directory and all its ancestors. Descent always uses a single
/// validated name. Handles close together at the end of one operation.
pub(crate) struct Directory {
    pub path: PathBuf,
    pub identity: Identity,
    handles: Vec<File>,
}

impl Directory {
    pub(crate) fn pin(path: &Path, create: bool) -> Result<Self> {
        let path = paths::absolute(path)?;
        let path_str = path.to_str().ok_or(UNSAFE)?;
        let root = Path::new(&path_str[..3]);
        check_drive(root)?;
        let root_file = OpenOptions::new()
            .access_mode(FILE_READ_ATTRIBUTES.0 | FILE_LIST_DIRECTORY.0)
            .share_mode(FILE_SHARE_READ.0 | FILE_SHARE_WRITE.0)
            .custom_flags(FILE_FLAG_BACKUP_SEMANTICS.0 | FILE_FLAG_OPEN_REPARSE_POINT.0)
            .open(root)
            .map_err(|_| IN_USE)?;
        let volume = Leaf::inspect(root_file, root, Access::Directory)?;
        let mut nt = [0u16; 512];
        // SAFETY: query this verified handle's NT path using a bounded slice.
        let n = unsafe { GetFinalPathNameByHandleW(handle(&volume.file), &mut nt, VOLUME_NAME_NT) }
            as usize;
        if n == 0
            || n >= nt.len()
            || !String::from_utf16_lossy(&nt[..n])
                .strip_prefix(r"\Device\HarddiskVolume")
                .and_then(|s| s.strip_suffix('\\'))
                .is_some_and(|id| !id.is_empty() && id.bytes().all(|c| c.is_ascii_digit()))
        {
            return Err("Substituted and device drives cannot be used for agent files.".into());
        }
        let mut this = Self {
            path: root.to_owned(),
            identity: volume.identity,
            handles: vec![volume.file],
        };
        if !path_str[3..].is_empty() {
            for part in path_str[3..].split('\\') {
                this.enter(part, create, false)?;
            }
        }
        Ok(this)
    }

    fn handle(&self) -> HANDLE {
        handle(self.handles.last().expect("volume root pinned"))
    }

    /// The OS resolves exactly one component relative to a pinned object,
    /// never a fresh absolute lookup through an untrusted parent. Even
    /// directory and staging-file creation refuse reparsing.
    fn child(
        &self,
        name: &str,
        rights: u32,
        sharing: FILE_SHARE_MODE,
        disposition: nt::NTCREATEFILE_CREATE_DISPOSITION,
        kind: nt::NTCREATEFILE_CREATE_OPTIONS,
    ) -> Result<Option<File>> {
        paths::component(name)?;
        let mut wide: Vec<u16> = name.encode_utf16().collect();
        let length = (wide.len() * 2) as u16;
        let unicode = UNICODE_STRING {
            Length: length,
            MaximumLength: length,
            Buffer: PWSTR(wide.as_mut_ptr()),
        };
        let attrs = OBJECT_ATTRIBUTES {
            Length: size_of::<OBJECT_ATTRIBUTES>() as u32,
            RootDirectory: self.handle(),
            ObjectName: &unicode,
            Attributes: OBJ_CASE_INSENSITIVE | OBJ_DONT_REPARSE,
            ..Default::default()
        };
        let mut raw = HANDLE::default();
        let mut iosb = IO_STATUS_BLOCK::default();
        // SAFETY: all buffers and the parent directory outlive this synchronous call.
        // On success the new handle is owned exclusively by the returned File.
        let status = unsafe {
            nt::NtCreateFile(
                &mut raw,
                FILE_ACCESS_RIGHTS(rights) | SYNCHRONIZE,
                &attrs,
                &mut iosb,
                None,
                FILE_ATTRIBUTE_NORMAL,
                sharing,
                disposition,
                kind | nt::FILE_OPEN_REPARSE_POINT | nt::FILE_SYNCHRONOUS_IO_NONALERT,
                None,
                0,
            )
        };
        match status {
            STATUS_OBJECT_NAME_NOT_FOUND => Ok(None),
            STATUS_REPARSE_POINT_ENCOUNTERED => Err(UNSAFE.into()),
            STATUS_OBJECT_NAME_COLLISION => {
                Err("A file or folder with that name already exists.".into())
            }
            _ if status.is_ok() && !raw.is_invalid() => {
                Ok(Some(unsafe { File::from_raw_handle(raw.0) }))
            }
            _ => Err(IN_USE.into()),
        }
    }

    fn folder(
        &self,
        name: &str,
        disposition: nt::NTCREATEFILE_CREATE_DISPOSITION,
    ) -> Result<Option<Leaf>> {
        let file = self.child(
            name,
            FILE_READ_ATTRIBUTES.0 | FILE_LIST_DIRECTORY.0,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            disposition,
            nt::FILE_DIRECTORY_FILE,
        )?;
        file.map(|file| Leaf::inspect(file, &self.path.join(name), Access::Directory))
            .transpose()
    }

    fn enter(&mut self, part: &str, create: bool, agent: bool) -> Result<()> {
        let leaf = match self.folder(part, nt::FILE_OPEN)? {
            Some(leaf) => leaf,
            None if create => self.folder(part, nt::FILE_OPEN_IF)?.ok_or(IO)?,
            None => return Err("Folder not found. Create the parent folder first.".into()),
        };
        if !leaf.directory || agent && leaf.private {
            return Err(UNSAFE.into());
        }
        self.path.push(part);
        self.identity = leaf.identity;
        self.handles.push(leaf.file);
        Ok(())
    }

    pub(crate) fn descend(mut self, validated: &str) -> Result<Self> {
        if !validated.is_empty() {
            for part in validated.split('/') {
                self.enter(part, false, true)?;
            }
        }
        Ok(self)
    }

    pub(crate) fn leaf(&self, name: &str, access: Access) -> Result<Option<Leaf>> {
        let (rights, sharing) = match access {
            Access::Read => (
                FILE_READ_ATTRIBUTES.0 | FILE_LIST_DIRECTORY.0,
                FILE_SHARE_READ,
            ),
            Access::Replace => (
                GENERIC_READ.0 | GENERIC_WRITE.0,
                FILE_SHARE_READ | FILE_SHARE_DELETE,
            ),
            Access::MoveOrDelete => (GENERIC_READ.0 | DELETE.0, FILE_SHARE_READ),
            Access::CheckIdentity => (
                FILE_READ_ATTRIBUTES.0,
                FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
            ),
            Access::Directory => unreachable!("use folder for directories"),
        };
        self.child(name, rights, sharing, nt::FILE_OPEN, Default::default())?
            .map(|file| Leaf::inspect(file, &self.path.join(name), access))
            .transpose()
    }

    pub(crate) fn workspace_leaf(&self, name: &str, access: Access) -> Result<Option<Leaf>> {
        let leaf = self.leaf(name, access)?;
        if leaf.as_ref().is_some_and(|v| v.private) {
            return Err(UNSAFE.into());
        }
        Ok(leaf)
    }

    /// Enumerate the pinned directory, even if its Win32 path is concurrently
    /// retargeted. A listing is informational. Every returned name is checked
    /// again by opening a child before it can enter any model result.
    pub(crate) fn names(&self, mut offset: usize, count: usize) -> Result<Vec<String>> {
        let mut out = vec![];
        let mut buf = vec![0u64; 4096];
        let length = size_of_val(buf.as_slice());
        loop {
            // SAFETY: FileIdBothDirectoryInfo needs an 8-byte aligned buffer
            // and writes at most its specified byte length.
            let result = unsafe {
                GetFileInformationByHandleEx(
                    self.handle(),
                    FileIdBothDirectoryInfo,
                    buf.as_mut_ptr().cast(),
                    length as u32,
                )
            };
            if let Err(e) = result {
                return if e.code() == HRESULT::from_win32(ERROR_NO_MORE_FILES.0) {
                    Ok(out)
                } else {
                    Err(IN_USE.into())
                };
            }
            let mut cursor: usize = 0;
            loop {
                // All records in this list are 8-byte aligned and contained
                // within the supplied buffer. Check offsets before dereference.
                if !cursor.is_multiple_of(8) || cursor + size_of::<FILE_ID_BOTH_DIR_INFO>() > length
                {
                    return Err(IO.into());
                }
                // SAFETY: the checks above cover the fixed header.
                let base = unsafe { buf.as_ptr().cast::<u8>().add(cursor) };
                let record = unsafe { &*base.cast::<FILE_ID_BOTH_DIR_INFO>() };
                let start = offset_of!(FILE_ID_BOTH_DIR_INFO, FileName);
                let bytes = record.FileNameLength as usize;
                if !bytes.is_multiple_of(2) || cursor + start + bytes > length {
                    return Err(IO.into());
                }
                // SAFETY: aligned UTF-16 data within the checked record.
                let words =
                    unsafe { std::slice::from_raw_parts(base.add(start).cast::<u16>(), bytes / 2) };
                if let Ok(name) = String::from_utf16(words)
                    && !matches!(name.as_str(), "." | "..")
                {
                    if offset == 0 {
                        out.push(name);
                        if out.len() >= count {
                            return Ok(out);
                        }
                    } else {
                        offset -= 1;
                    }
                }
                let next = record.NextEntryOffset as usize;
                if next == 0 {
                    break;
                }
                if next < start + bytes {
                    return Err(IO.into());
                }
                cursor += next;
            }
        }
    }

    pub(crate) fn create_dir(&self, name: &str) -> Result<()> {
        self.folder(name, nt::FILE_CREATE)?
            .ok_or(IO.to_owned())
            .map(drop)
    }

    /// The caller holds this directory and the original file until publication.
    pub(crate) fn stage(&self, bytes: &[u8], original: Option<&Leaf>) -> Result<Staged> {
        let temp = format!(".ternlet-{}.tmp", Uuid::new_v4().simple());
        let access = GENERIC_WRITE.0 | DELETE.0 | if original.is_some() { WRITE_DAC.0 } else { 0 };
        let mut staged = Staged {
            file: self
                .child(
                    &temp,
                    access,
                    FILE_SHARE_MODE(0),
                    nt::FILE_CREATE,
                    nt::FILE_NON_DIRECTORY_FILE,
                )?
                .ok_or(IO)?,
            published: false,
        };
        if let Some(old) = original {
            preserve_access(&old.file, &staged.file)?;
        }
        staged
            .file
            .write_all(bytes)
            .and_then(|_| staged.file.sync_all())
            .map_err(|_| IO)?;
        Ok(staged)
    }
}

pub(crate) struct Staged {
    file: File,
    published: bool,
}

impl Staged {
    pub(crate) fn publish(
        mut self,
        dir: &Directory,
        name: &str,
        original: Option<&Leaf>,
    ) -> Result<()> {
        // Windows requires delete sharing for atomic replacement. Recheck
        // the name after staging, immediately before the single rename.
        if let Some(old) = original
            && dir
                .workspace_leaf(name, Access::CheckIdentity)?
                .is_none_or(|now| now.identity != old.identity)
        {
            return Err(crate::CONFLICT.into());
        }
        rename(&self.file, dir, name, original.is_some())?;
        self.published = true;
        Ok(())
    }
}

impl Drop for Staged {
    fn drop(&mut self) {
        if !self.published {
            let _ = mark_for_deletion(&self.file);
        }
    }
}

fn mark_for_deletion(file: &File) -> Result<()> {
    let info = FILE_DISPOSITION_INFO { DeleteFile: true };
    // SAFETY: the handle is valid for this call and info is exactly the
    // structure and length expected by FileDispositionInfo.
    unsafe {
        SetFileInformationByHandle(
            handle(file),
            FileDispositionInfo,
            (&raw const info).cast(),
            size_of::<FILE_DISPOSITION_INFO>() as u32,
        )
    }
    .map_err(|_| "Deletion denied. Check permissions and whether the file is in use.".into())
}

fn rename(file: &File, dir: &Directory, name: &str, replace: bool) -> Result<()> {
    paths::component(name)?;
    let name = name.encode_utf16().collect::<Vec<_>>();
    let offset = offset_of!(nt::FILE_RENAME_INFORMATION, FileName);
    let len = name.len() * 2;
    let size = size_of::<nt::FILE_RENAME_INFORMATION>() + len;
    let mut buf = vec![0u64; size.div_ceil(8)];
    let header = buf.as_mut_ptr().cast::<nt::FILE_RENAME_INFORMATION>();
    let class = if replace {
        nt::FileRenameInformationEx
    } else {
        nt::FileRenameInformation
    };
    let mut iosb = IO_STATUS_BLOCK::default();
    // SAFETY: the zeroed allocation is 8-byte aligned, with room for the
    // entire header and the flexible UTF-16 filename (length in bytes).
    unsafe {
        if replace {
            (*header).Anonymous.Flags = nt::FILE_RENAME_REPLACE_IF_EXISTS | nt::FILE_RENAME_POSIX_SEMANTICS;
        }
        (*header).RootDirectory = dir.handle();
        (*header).FileNameLength = len as u32;
        std::ptr::copy_nonoverlapping(name.as_ptr(), buf.as_mut_ptr().cast::<u8>().add(offset).cast(), name.len());
        nt::NtSetInformationFile(handle(file), &mut iosb, header.cast(), size as u32, class)
    }.ok().map_err(|_| "Could not publish the file safely. Check name conflicts, locks and volume support for atomic renames.".into())
}

fn preserve_access(original: &File, replacement: &File) -> Result<()> {
    const DENIED: &str =
        "Cannot preserve file permissions or additional streams. Save a new file instead.";
    // The usual unnamed ::$DATA stream is the only one this editor handles.
    // In particular, never strip a download's Zone.Identifier on replacement.
    let mut stream_buf = [0u64; 128];
    // SAFETY: buffers use the documented 8-byte alignment and true byte length.
    unsafe {
        GetFileInformationByHandleEx(
            handle(original),
            FileStreamInfo,
            stream_buf.as_mut_ptr().cast(),
            size_of_val(&stream_buf) as u32,
        )
        .map_err(|_| DENIED)?;
        if (*stream_buf.as_ptr().cast::<FILE_STREAM_INFO>()).NextEntryOffset != 0 {
            return Err(DENIED.into());
        }
    }
    let mut needed = 0;
    let dacl = DACL_SECURITY_INFORMATION;
    // SAFETY: query required size first, then allocate aligned space. The
    // descriptor is passed back to Windows before the buffer goes out of scope.
    unsafe {
        let _ = GetKernelObjectSecurity(handle(original), dacl.0, None, 0, &mut needed);
        if needed == 0 || needed > 131_072 {
            return Err(DENIED.into());
        }
        let mut buf = vec![0u64; (needed as usize).div_ceil(8)];
        let sd = PSECURITY_DESCRIPTOR(buf.as_mut_ptr().cast());
        GetKernelObjectSecurity(handle(original), dacl.0, Some(sd), needed, &mut needed)
            .map_err(|_| DENIED)?;
        SetKernelObjectSecurity(handle(replacement), dacl, sd).map_err(|_| DENIED)?;
    }
    Ok(())
}
