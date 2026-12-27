//! Content-addressed store: each distinct file body is kept once and never rewritten.
use crate::bundle::{BundleFile, hash_bytes, is_safe_relative, link_stays_inside};
use crate::error::{At, Error, Result};
use std::path::{Path, PathBuf};

pub struct Objects {
    dir: PathBuf,
}

impl Objects {
    pub fn open(dir: PathBuf) -> Result<Self> {
        std::fs::create_dir_all(&dir).at(&dir)?;
        Ok(Self { dir })
    }

    fn path(&self, sha: &str) -> Result<PathBuf> {
        if sha.len() != 64 || !sha.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(Error::new("objects.badName", sha));
        }
        Ok(self.dir.join(&sha[..2]).join(&sha[2..]))
    }

    pub fn put(&self, bytes: &[u8]) -> Result<String> {
        let sha = hash_bytes(bytes);
        let dest = self.path(&sha)?;
        if dest.exists() {
            return Ok(sha);
        }
        let parent = dest.parent().expect("object path has a parent");
        std::fs::create_dir_all(parent).at(parent)?;
        let tmp = parent.join(format!(".tmp-{}", uuid::Uuid::now_v7().simple()));
        write_synced(&tmp, bytes)?;
        std::fs::rename(&tmp, &dest).at(&dest)?;
        Ok(sha)
    }

    /// Fails if the stored bytes no longer match their name.
    pub fn get(&self, sha: &str) -> Result<Vec<u8>> {
        let p = self.path(sha)?;
        let bytes = std::fs::read(&p).at(&p)?;
        if hash_bytes(&bytes) != sha {
            return Err(Error::new("objects.corrupt", p.display().to_string()));
        }
        Ok(bytes)
    }

    /// Writes a bundle into `dest`, which must not exist yet.
    pub fn materialize(&self, files: &[BundleFile], dest: &Path) -> Result<()> {
        if let Some(bad) = files.iter().find(|f| !is_safe_relative(&f.path)) {
            return Err(Error::new("bundle.unsafePath", &bad.path));
        }
        if let Some(parent) = dest.parent() {
            std::fs::create_dir_all(parent).at(parent)?;
        }
        std::fs::create_dir(dest).at(dest)?;
        // Links last: a file is never written through a link that this bundle created.
        for f in files.iter().filter(|f| f.link.is_none()) {
            let out = dest.join(&f.path);
            make_parents(dest, &f.path)?;
            write_synced(&out, &self.get(&f.sha256)?)?;
            set_executable(&out, f.executable)?;
        }
        for f in files {
            if let Some(target) = &f.link {
                make_link(dest, &f.path, target)?;
            }
        }
        Ok(())
    }
}

/// Asks the disk rather than comparing names: on macOS and Windows `a/x` also goes through a link named `A`.
fn make_parents(root: &Path, path: &str) -> Result<()> {
    let mut at = root.to_path_buf();
    let folders = path.split('/').count() - 1;
    for part in path.split('/').take(folders) {
        at.push(part);
        match at.symlink_metadata() {
            Ok(m) if m.is_dir() => {}
            Ok(_) => return Err(Error::new("bundle.linkEscapes", path)),
            Err(_) => std::fs::create_dir(&at).at(&at)?,
        }
    }
    Ok(())
}

fn make_link(root: &Path, path: &str, target: &str) -> Result<()> {
    if !link_stays_inside(path, target) {
        return Err(Error::new("bundle.linkEscapes", path));
    }
    let at = root.join(path);
    make_parents(root, path)?;
    #[cfg(unix)]
    std::os::unix::fs::symlink(target, &at).at(&at)?;
    #[cfg(windows)]
    {
        let made = if at.parent().unwrap_or(root).join(target).is_dir() {
            std::os::windows::fs::symlink_dir(target, &at)
        } else {
            std::os::windows::fs::symlink_file(target, &at)
        };
        // Needs Developer Mode or elevation on Windows; the UI explains that for this code.
        made.map_err(|e| Error::new("windows.symlinkDenied", format!("{} ({e})", at.display())))?;
    }
    Ok(())
}

pub fn write_synced(path: &Path, bytes: &[u8]) -> Result<()> {
    use std::io::Write;
    let mut f = std::fs::OpenOptions::new().write(true).create_new(true).open(path).at(path)?;
    f.write_all(bytes).at(path)?;
    f.sync_all().at(path)
}

#[cfg(unix)]
fn set_executable(path: &Path, on: bool) -> Result<()> {
    use std::os::unix::fs::PermissionsExt;
    if on {
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).at(path)?;
    }
    Ok(())
}

#[cfg(not(unix))]
fn set_executable(_: &Path, _: bool) -> Result<()> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bundle::{Limits, read};

    #[test]
    fn round_trip_keeps_the_digest() {
        let t = tempfile::tempdir().unwrap();
        let src = t.path().join("src");
        std::fs::create_dir_all(src.join("scripts")).unwrap();
        std::fs::write(src.join("SKILL.md"), "hello").unwrap();
        std::fs::write(src.join("scripts/run.sh"), "echo hi").unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink("../SKILL.md", src.join("scripts/doc.md")).unwrap();
        let bundle = read(&src, Limits::default(), None).unwrap();
        let store = Objects::open(t.path().join("objects")).unwrap();
        for f in bundle.files.iter().filter(|f| f.link.is_none()) {
            assert_eq!(store.put(&std::fs::read(src.join(&f.path)).unwrap()).unwrap(), f.sha256);
        }
        let dest = t.path().join("out/skill");
        store.materialize(&bundle.files, &dest).unwrap();
        assert_eq!(read(&dest, Limits::default(), None).unwrap().digest, bundle.digest);
        assert_eq!(store.materialize(&bundle.files, &dest).unwrap_err().code, "io.failed");
    }

    #[test]
    fn corrupt_objects_and_unsafe_paths_are_refused() {
        let t = tempfile::tempdir().unwrap();
        let store = Objects::open(t.path().join("objects")).unwrap();
        let sha = store.put(b"good").unwrap();
        std::fs::write(store.path(&sha).unwrap(), b"bad!").unwrap();
        assert_eq!(store.get(&sha).unwrap_err().code, "objects.corrupt");
        let evil = |path: &str, link: Option<&str>| BundleFile {
            path: path.into(),
            sha256: sha.clone(),
            size: 4,
            executable: false,
            link: link.map(Into::into),
        };
        let err = store.materialize(&[evil("../x", None)], &t.path().join("a")).unwrap_err();
        assert_eq!(err.code, "bundle.unsafePath");
        let through = [evil("s", Some(".")), evil("s/planted", Some("x"))];
        let same_name = [evil("S", Some(".")), evil("s/planted", Some("x"))];
        let climbs_again = [evil("x", Some("a/../../etc"))];
        for (n, files) in [&[evil("x", Some("../../etc"))][..], &through, &climbs_again].into_iter().enumerate() {
            let err = store.materialize(files, &t.path().join(format!("b{n}"))).unwrap_err();
            assert_eq!(err.code, "bundle.linkEscapes", "{files:?}");
        }
        // Where upper and lower case are different names, this is simply two entries.
        let _ = store.materialize(&same_name, &t.path().join("c"));
        assert!(!t.path().join("planted").exists() && !t.path().join("c/planted").exists());
    }
}
