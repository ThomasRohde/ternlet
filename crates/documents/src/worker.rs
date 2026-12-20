//! Windows production hosts decode compressed or complex input in a copy of
//! themselves. Restrict its resources before writing to stdin. No filename,
//! path, command interpreter, temporary files or application bootstrapping.

use crate::{Document, binary::Format};

/// Call at the very start of main. A worker exits immediately after this call.
/// Other consumers (e.g. unit tests) use the bounded in-process decoders.
pub fn run_worker() -> bool {
    #[cfg(windows)]
    {
        if std::env::args_os().nth(1).is_some_and(|s| s == win::FLAG) {
            win::serve();
            return true;
        }
        let _ = win::APP.set(std::env::current_exe());
    }
    false
}

pub(super) fn extract(format: Format, bytes: &[u8]) -> Result<Document, String> {
    #[cfg(windows)]
    if let Some(exe) = win::APP.get() {
        let path = exe.as_ref().map_err(|_| win::UNAVAILABLE)?;
        return win::call(path, format, bytes);
    }
    format.extract(bytes)
}

#[cfg(windows)]
mod win {
    use super::*;
    use crate::{Image, MAX_BYTES, MAX_EXTRACTED, Section};
    use std::{
        io::{self, Read, Write},
        os::windows::{io::AsRawHandle, process::CommandExt},
        path::{Path, PathBuf},
        process::{Child, Command, Stdio},
        sync::{Mutex, OnceLock},
        thread,
        time::{Duration, Instant},
    };
    use windows::Win32::{
        Foundation::{CloseHandle, HANDLE},
        System::{JobObjects::*, Threading::CREATE_NO_WINDOW},
    };

    pub(super) const FLAG: &str = "--ternlet-document-worker";
    pub(super) static APP: OnceLock<io::Result<PathBuf>> = OnceLock::new();
    pub(super) const UNAVAILABLE: &str =
        "The protected document reader is unavailable. Try a text export.";
    const FAILED: &str = "The reader stopped. Try a smaller document or a text export.";
    const TIMEOUT: Duration = Duration::from_secs(12);
    // JSON can escape a single control character to six bytes.
    const MAX_REPLY: usize = 6 * MAX_EXTRACTED + 128 * 1024 + MAX_BYTES;
    const FORMATS: &[Format] = &[
        Format::Pdf,
        Format::Docx,
        Format::Xlsx,
        Format::Pptx,
        Format::Png,
        Format::Jpeg,
        Format::Webp,
        Format::Bmp,
        Format::Gif,
        Format::Ico,
    ];

    pub(super) fn serve() {
        let mut input = io::stdin().lock();
        let mut code = [0];
        if input.read_exact(&mut code).is_err() {
            return;
        }
        let Some(format) = FORMATS.get(usize::from(code[0])) else {
            return;
        };
        let limit = if *format == Format::Bmp {
            crate::MAX_CLIPBOARD_BMP
        } else {
            MAX_BYTES
        };
        let mut bytes = vec![];
        if input
            .take((limit + 1) as u64)
            .read_to_end(&mut bytes)
            .is_err()
            || bytes.len() > limit
        {
            return;
        }
        let mut output = io::BufWriter::new(io::stdout().lock());
        // Frame the binary payload separately. Avoid decimal JSON arrays or
        // base64 copies of the image in both processes.
        let mut pixels = vec![];
        let reply = format.extract(&bytes).map(|doc| {
            let mime = doc.image.map(|img| {
                pixels = img.bytes;
                img.mime
            });
            (doc.sections, mime)
        });
        if output
            .write_all(&(pixels.len() as u32).to_le_bytes())
            .is_ok()
            && output.write_all(&pixels).is_ok()
        {
            let _ = serde_json::to_writer(&mut output, &reply);
            let _ = output.flush();
        }
    }

    struct Job(HANDLE);
    impl Drop for Job {
        fn drop(&mut self) {
            // SAFETY: sole owner of the handle returned by CreateJobObjectW.
            unsafe {
                let _ = CloseHandle(self.0);
            }
        }
    }

    impl Job {
        fn restrict(child: &Child) -> windows::core::Result<Self> {
            let limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION {
                BasicLimitInformation: JOBOBJECT_BASIC_LIMIT_INFORMATION {
                    LimitFlags: JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE
                        | JOB_OBJECT_LIMIT_ACTIVE_PROCESS
                        | JOB_OBJECT_LIMIT_PROCESS_MEMORY,
                    ActiveProcessLimit: 1,
                    ..Default::default()
                },
                ProcessMemoryLimit: 384 * 1024 * 1024,
                ..Default::default()
            };
            // SAFETY: the C layout matches the requested information class.
            // Both the child handle and limits outlive the Win32 calls.
            unsafe {
                let job = Self(CreateJobObjectW(None, None)?);
                SetInformationJobObject(
                    job.0,
                    JobObjectExtendedLimitInformation,
                    std::ptr::from_ref(&limits).cast(),
                    size_of_val(&limits) as u32,
                )?;
                AssignProcessToJobObject(job.0, HANDLE(child.as_raw_handle()))?;
                Ok(job)
            }
        }
    }

    pub(super) fn call(exe: &Path, format: Format, bytes: &[u8]) -> Result<Document, String> {
        // Keep parallel agent calls and multi-selects within one memory budget.
        static SLOT: Mutex<()> = Mutex::new(());
        let _guard = SLOT.lock().map_err(|_| UNAVAILABLE)?;
        let code = FORMATS
            .iter()
            .position(|f| *f == format)
            .ok_or(UNAVAILABLE)? as u8;
        let mut child = Command::new(exe)
            .arg(FLAG)
            .creation_flags(CREATE_NO_WINDOW.0)
            .env_clear()
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|_| UNAVAILABLE)?;
        let Ok(_job) = Job::restrict(&child) else {
            let _ = child.kill();
            let _ = child.wait();
            return Err(UNAVAILABLE.into());
        };
        let mut input = child.stdin.take().ok_or(FAILED)?;
        let output = child.stdout.take().ok_or(FAILED)?;
        thread::scope(|scope| {
            let transfer = thread::Builder::new()
                .spawn_scoped(scope, move || -> io::Result<Vec<u8>> {
                    input.write_all(&[code])?;
                    input.write_all(bytes)?;
                    drop(input);
                    let mut reply = vec![];
                    output
                        .take((MAX_REPLY + 1) as u64)
                        .read_to_end(&mut reply)?;
                    Ok(reply)
                })
                .map_err(|_| UNAVAILABLE)?;
            let started = Instant::now();
            loop {
                match child.try_wait() {
                    Ok(Some(status)) if status.success() => break,
                    Ok(Some(_)) => return Err(FAILED.into()),
                    Ok(None) if started.elapsed() < TIMEOUT => {
                        thread::sleep(Duration::from_millis(10))
                    }
                    _ => {
                        let _ = child.kill();
                        let _ = child.wait();
                        return Err(
                            "The document took too long to read. Try a smaller selection.".into(),
                        );
                    }
                }
            }
            let reply = transfer.join().map_err(|_| FAILED)?.map_err(|_| FAILED)?;
            if reply.len() > MAX_REPLY {
                return Err(FAILED.into());
            }
            let (header, rest) = reply.split_first_chunk::<4>().ok_or(FAILED)?;
            let n = u32::from_le_bytes(*header) as usize;
            if n > MAX_BYTES {
                return Err(FAILED.into());
            }
            let (bytes, metadata) = rest.split_at_checked(n).ok_or(FAILED)?;
            type Metadata = Result<(Vec<Section>, Option<String>), String>;
            let (sections, mime) =
                serde_json::from_slice::<Metadata>(metadata).map_err(|_| FAILED)??;
            let image = mime.map(|mime| Image {
                mime,
                bytes: bytes.to_vec(),
            });
            Ok(Document { sections, image })
        })
    }
}
