//! Looking at, moving and copying one skill folder, whatever it holds.
use crate::bundle::{self, BundleFile, Limits};
use crate::deploy::Held;
use crate::error::{At, Error, Result};
use std::fs::File;
use std::path::{Path, PathBuf};

/// Scratch folders of running deployments live here.
const SCRATCH: &str = ".maski-tmp";

#[derive(Default)]
pub(crate) struct Live {
    pub digest: Option<String>,
    pub link: Option<String>,
    pub files: Vec<BundleFile>,
    pub problem: Option<&'static str>,
}

/// A link is compared by its target text, since the files behind it belong to someone else.
pub(crate) fn holds(live: &Live, held: &Held) -> bool {
    live.problem.is_none() && live.link == held.link && (held.link.is_some() || live.digest == held.digest)
}

pub(crate) fn count_changes(old: &[BundleFile], new: &[BundleFile]) -> (u32, u32, u32) {
    let same = |a: &BundleFile, b: &BundleFile| a.sha256 == b.sha256 && a.link == b.link;
    let mut counts = (0, 0, 0);
    for n in new {
        match old.iter().find(|o| o.path == n.path) {
            None => counts.0 += 1,
            Some(o) if !same(o, n) => counts.1 += 1,
            Some(_) => {}
        }
    }
    counts.2 = old.iter().filter(|o| !new.iter().any(|n| n.path == o.path)).count() as u32;
    counts
}

/// Next to the skills folder rather than inside it, so agents never list half-written skills.
pub(crate) fn scratch_dir(target: &Path, id: &str, n: usize) -> Result<PathBuf> {
    let root = target.parent().ok_or_else(|| Error::new("deploy.badPath", target.display().to_string()))?;
    std::fs::create_dir_all(root).at(root)?;
    // The skills folder may itself be a link to another volume; renames must stay on that volume.
    let real = root.canonicalize().at(root)?;
    let beside = real.parent().unwrap_or(&real);
    Ok(beside.join(SCRATCH).join(format!("{id}-{n}")))
}

pub(crate) fn clean_scratch(scratch: &Path) {
    // Links are removed as links: `remove_dir_all` does not follow them.
    let _ = std::fs::remove_dir_all(scratch);
    if let Some(p) = scratch.parent() {
        // Only succeeds when no other deployment left something there.
        let _ = std::fs::remove_dir(p);
    }
}

/// Windows reports a sharing violation while an editor or scanner holds a file for a moment.
pub(crate) fn rename(from: &Path, to: &Path) -> Result<()> {
    let tries = if cfg!(windows) { 10 } else { 1 };
    for n in 1..=tries {
        match std::fs::rename(from, to) {
            Err(e) if n < tries && e.kind() == std::io::ErrorKind::PermissionDenied => {
                std::thread::sleep(std::time::Duration::from_millis(50 * n));
            }
            other => return other.at(to),
        }
    }
    unreachable!("the last try returns")
}

pub(crate) fn sync_dir(dir: Option<&Path>) {
    // Makes the rename itself durable. Windows cannot open folders this way and does not need it.
    if cfg!(unix)
        && let Some(f) = dir.and_then(|d| File::open(d).ok())
    {
        let _ = f.sync_all();
    }
}

/// Reads the folder's bytes now, without any cache.
pub(crate) fn read_live(path: &Path) -> Live {
    let Ok(meta) = path.symlink_metadata() else { return Live::default() };
    let link = meta
        .file_type()
        .is_symlink()
        .then(|| std::fs::read_link(path).ok().map(|p| p.to_string_lossy().to_string()))
        .flatten();
    if link.is_some() && !path.exists() {
        return Live { link, ..Live::default() };
    }
    match bundle::read(path, Limits::default(), None) {
        Ok(b) => Live { digest: Some(b.digest), link, files: b.files, problem: None },
        // The link itself is replaced without reading or moving what it points to.
        Err(_) if link.is_some() => Live { link, ..Live::default() },
        Err(e) => {
            let large = matches!(e.code, "bundle.tooLarge" | "bundle.tooManyFiles");
            Live { problem: Some(if large { "tooLarge" } else { "unreadable" }), ..Live::default() }
        }
    }
}

/// True when writing `files` back would not give the user this exact folder again, for example
/// because it holds its own Git history, installed packages or an empty folder.
pub(crate) fn needs_original(dir: &Path, files: &[BundleFile]) -> bool {
    walkdir::WalkDir::new(dir).min_depth(1).into_iter().any(|e| {
        let Ok(e) = e else { return true };
        if e.file_name().to_str().is_some_and(bundle::is_junk) {
            return false;
        }
        let Some(path) = e.path().strip_prefix(dir).ok().and_then(bundle::portable_path) else { return true };
        if e.file_type().is_dir() {
            let inside = format!("{path}/");
            return is_private(e.path()) || !files.iter().any(|f| f.path.starts_with(&inside));
        }
        let Some(f) = files.iter().find(|f| f.path == path) else { return true };
        match &f.link {
            Some(l) => !bundle::link_stays_inside(&path, l),
            None => is_private(e.path()) || runs_differently(e.path(), f.executable),
        }
    })
}

/// Readable by its owner only, which a release does not record.
fn is_private(path: &Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        path.symlink_metadata().is_ok_and(|m| m.permissions().mode() & 0o077 == 0)
    }
    #[cfg(not(unix))]
    {
        let _ = path;
        false
    }
}

fn runs_differently(path: &Path, recorded: bool) -> bool {
    // Windows has no such mark on a file, so there it cannot differ.
    cfg!(unix) && path.symlink_metadata().is_ok_and(|m| bundle::is_executable(&m)) != recorded
}

/// Where a path really leads, even when its last parts do not exist yet.
pub(crate) fn real_path(p: &Path) -> PathBuf {
    match (p.canonicalize(), p.parent(), p.file_name()) {
        (Ok(real), ..) => real,
        (_, Some(parent), Some(name)) => real_path(parent).join(name),
        _ => p.into(),
    }
}

/// Makes a link at `at`. A relative target is read as seen from `seen_from`, where the link ends up.
pub(crate) fn link(target: &str, seen_from: &Path, at: &Path) -> Result<()> {
    #[cfg(unix)]
    {
        let _ = seen_from;
        std::os::unix::fs::symlink(target, at).at(at)
    }
    #[cfg(windows)]
    {
        windows_link(target, seen_from.join(target).is_file(), at)
    }
}

/// Windows has two kinds of link, one for files and one for folders.
#[cfg(windows)]
fn windows_link(target: &str, to_file: bool, at: &Path) -> Result<()> {
    let made = if to_file {
        std::os::windows::fs::symlink_file(target, at)
    } else {
        // A junction needs no special permission, but only takes the full path of a folder.
        std::os::windows::fs::symlink_dir(target, at)
            .or_else(|e| if Path::new(target).is_absolute() { junction::create(target, at) } else { Err(e) })
    };
    made.map_err(|e| Error::new("windows.symlinkDenied", format!("{} ({e})", at.display())))
}

/// The same link again, of the same kind, even when it leads nowhere from its new place.
fn copy_link(from: &Path, to: &Path) -> Result<()> {
    let target = std::fs::read_link(from).at(from)?;
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(target, to).at(to)
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::FileTypeExt;
        let kind = from.symlink_metadata().at(from)?.file_type();
        windows_link(&target.to_string_lossy(), kind.is_symlink_file(), to)
    }
}

/// Copies a folder as it is and returns once the copy is on the disk, because the original is deleted next.
pub(crate) fn copy_tree(from: &Path, to: &Path) -> Result<()> {
    std::fs::create_dir_all(to).at(to)?;
    let mut folders = vec![(from.to_path_buf(), to.to_path_buf())];
    for e in walkdir::WalkDir::new(from).min_depth(1) {
        let e = e.map_err(|e| Error::new("io.failed", e.to_string()))?;
        let dest = to.join(e.path().strip_prefix(from).expect("child of from"));
        if e.file_type().is_dir() {
            std::fs::create_dir_all(&dest).at(&dest)?;
            folders.push((e.into_path(), dest));
        } else if e.file_type().is_symlink() {
            copy_link(e.path(), &dest)?;
        } else if e.file_type().is_file() {
            std::fs::copy(e.path(), &dest).at(&dest)?;
            flush(&dest);
        }
        // Pipes and sockets hold no content, and reading one could wait forever.
    }
    // Last and deepest first: a folder may not allow writing, and then nothing could be put in it.
    for (old, new) in folders.iter().rev() {
        flush(new);
        std::fs::set_permissions(new, old.metadata().at(old)?.permissions()).at(new)?;
    }
    sync_dir(to.parent());
    Ok(())
}

/// Hands one file to the disk. The full flush of the disk itself is slow, so it is done once, at the end.
fn flush(path: &Path) {
    #[cfg(unix)]
    if let Ok(f) = File::open(path) {
        let _ = rustix::fs::fsync(&f);
    }
    #[cfg(windows)]
    if let Ok(f) = File::options().write(true).open(path) {
        let _ = f.sync_all();
    }
}
