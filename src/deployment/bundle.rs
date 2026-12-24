//! Complete kit trees in an owner-controlled cache. The owner keeps a publication
//! sealed during preparation. A cache entry proves its bytes, never its use.

use crate::checkpoint::{sha256, staging};
use crate::update::{sync, Durable};
use rustix::fs::{open, renameat_with, Mode, OFlags, RenameFlags, CWD};
use std::fs::{self, File, Permissions};
use std::io::{self, ErrorKind};
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt, PermissionsExt};
use std::path::{absolute, Component, Path, PathBuf};

fn invalid(problem: &str) -> io::Error {
    io::Error::new(ErrorKind::InvalidData, problem)
}

fn synced(dir: &Path) -> io::Result<()> {
    sync(Durable::Directories {
        from: dir,
        upto: dir,
    })
    .map_err(io::Error::other)
}

// Inspect each component before looking below it. Only the cache may be missing.
fn directory(path: &Path, create: bool) -> io::Result<()> {
    let mut at = PathBuf::new();
    for part in absolute(path)?.components() {
        if part == Component::ParentDir {
            return Err(invalid("parent traversal in bundle path"));
        }
        at.push(part);
        let meta = match at.symlink_metadata() {
            Err(e) if create && e.kind() == ErrorKind::NotFound => {
                match fs::DirBuilder::new().mode(0o700).create(&at) {
                    Ok(()) => synced(at.parent().unwrap())?,
                    Err(e) if e.kind() == ErrorKind::AlreadyExists => {}
                    Err(e) => return Err(e),
                }
                at.symlink_metadata()?
            }
            result => result?,
        };
        if !meta.is_dir() {
            return Err(invalid("expected a real directory in bundle path"));
        }
    }
    Ok(())
}

fn mode(kind: char) -> Permissions {
    Permissions::from_mode(if kind == 'f' { 0o400 } else { 0o500 })
}

// A directory precedes its children, so the reverse order seals children first.
fn inventory(root: &Path, sealed: bool) -> io::Result<Vec<(String, char)>> {
    directory(root, false)?;
    let mut entries = Vec::new();
    let mut todo = vec![String::new()];
    while let Some(name) = todo.pop() {
        let path = root.join(&name);
        let meta = path.symlink_metadata()?;
        let kind = if meta.is_dir() {
            let mut names = Vec::new();
            for entry in fs::read_dir(&path)? {
                let child = entry?
                    .file_name()
                    .into_string()
                    .map_err(|_| invalid("non-UTF-8 bundle path"))?;
                if child.contains('\\') || child.chars().any(char::is_control) {
                    return Err(invalid("unsafe bundle path"));
                }
                names.push(if name.is_empty() {
                    child
                } else {
                    format!("{name}/{child}")
                });
            }
            names.sort_unstable();
            todo.extend(names.into_iter().rev());
            'd'
        } else if meta.is_file() && meta.nlink() == 1 {
            if meta.mode() & 0o111 == 0 {
                'f'
            } else {
                'x'
            }
        } else {
            return Err(invalid("link or special entry in bundle"));
        };
        if sealed && meta.mode() & 0o7777 != mode(kind).mode() {
            return Err(invalid("unsealed cache entry"));
        }
        entries.push((name, kind));
    }
    if entries.iter().all(|(_, kind)| *kind == 'd') {
        return Err(invalid("bundle contains no files"));
    }
    Ok(entries)
}

fn read(path: &Path) -> io::Result<File> {
    let flags = OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC;
    Ok(open(path, flags, Mode::empty())?.into())
}

/// Hash a depth-first walk in UTF-8 name order. Each line is a kind (d, f or x),
/// a tab and the relative path. Files add a tab and their lowercase SHA-256.
/// Each line ends in LF. The root itself has no name in the manifest.
pub fn digest(root: &Path) -> io::Result<String> {
    tree_hash(root, false)
}

fn tree_hash(root: &Path, sealed: bool) -> io::Result<String> {
    let mut manifest = String::new();
    for (name, kind) in inventory(root, sealed)?.into_iter().skip(1) {
        manifest.push(kind);
        manifest.push('\t');
        manifest.push_str(&name);
        if kind != 'd' {
            manifest.push('\t');
            manifest.push_str(&sha256(read(&root.join(name))?)?.1);
        }
        manifest.push('\n');
    }
    Ok(sha256(manifest.as_bytes())?.1)
}

/// Recheck both the bytes and the read-only modes before using a cached tree.
pub(super) fn verify(root: &Path, expected: &str) -> io::Result<()> {
    if tree_hash(root, true)? != expected {
        return Err(invalid("bundle digest mismatch"));
    }
    Ok(())
}

fn copy(source: &Path, stage: &Path, entries: &[(String, char)]) -> io::Result<()> {
    for (name, kind) in &entries[1..] {
        let path = stage.join(name);
        if *kind == 'd' {
            fs::DirBuilder::new().mode(0o700).create(path)?;
        } else {
            let mut file = File::options()
                .write(true)
                .create_new(true)
                .mode(0o600)
                .open(&path)?;
            io::copy(&mut read(&source.join(name))?, &mut file)?;
            file.set_permissions(mode(*kind))?;
            sync(Durable::File {
                path: &path,
                handle: Some(&file),
            })
            .map_err(io::Error::other)?;
        }
    }
    for (name, kind) in entries.iter().rev() {
        if *kind == 'd' {
            let dir = stage.join(name);
            fs::set_permissions(&dir, mode('d'))?;
            synced(&dir)?;
        }
    }
    Ok(())
}

/// Publish a verified, read-only copy once. Concurrent installers verify the
/// winner. An interrupted install leaves only a uniquely named staging tree.
pub fn prepare(source: &Path, cache: &Path, expected: &str) -> io::Result<PathBuf> {
    if expected.len() != 64
        || !expected
            .bytes()
            .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
    {
        return Err(invalid("expected a lowercase SHA-256"));
    }
    if absolute(cache)?.starts_with(absolute(source)?) {
        return Err(invalid("cache must be outside the source"));
    }
    directory(cache, true)?;
    let target = cache.join(expected);
    match target.symlink_metadata() {
        Ok(_) => verify(&target, expected)?,
        Err(e) if e.kind() == ErrorKind::NotFound => {
            let entries = inventory(source, false)?;
            let stage = staging(&target).map_err(io::Error::other)?;
            fs::DirBuilder::new().mode(0o700).create(&stage)?;
            let published = copy(source, &stage, &entries)
                .and_then(|()| verify(&stage, expected))
                .and_then(|()| {
                    renameat_with(CWD, &stage, CWD, &target, RenameFlags::NOREPLACE)
                        .map_err(io::Error::from)
                });
            if let Err(e) = published {
                for (name, kind) in entries {
                    if kind == 'd' {
                        let _ =
                            fs::set_permissions(stage.join(name), Permissions::from_mode(0o700));
                    }
                }
                let _ = fs::remove_dir_all(&stage);
                if e.kind() != ErrorKind::AlreadyExists {
                    return Err(e);
                }
                verify(&target, expected)?;
            }
        }
        Err(e) => return Err(e),
    }
    synced(cache)?;
    Ok(target)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::update::recorder;
    use std::os::unix::fs::symlink;

    // Worked from the empty and "abc" SHA-256 vectors and four lines in this
    // order: file .env, directory bin, executable bin/run, directory empty.
    const RELEASE: &str = "903dabf8a729ba44d1b494f8e28fac7567a8c4294fecfac09f7466bae14dd034";

    fn example(test: impl FnOnce(&Path, &Path)) {
        let root = staging(&std::env::temp_dir().canonicalize().unwrap().join("kit")).unwrap();
        let source = root.join("kit");
        let cache = root.join("cache");
        fs::create_dir_all(source.join("empty")).unwrap();
        fs::create_dir(source.join("bin")).unwrap();
        let run = source.join("bin/run");
        fs::write(&run, "abc").unwrap();
        fs::set_permissions(run, Permissions::from_mode(0o755)).unwrap();
        fs::write(source.join(".env"), []).unwrap();
        test(&source, &cache);
        for name in ["", "bin", "empty"] {
            let dir = cache.join(RELEASE).join(name);
            if dir.symlink_metadata().is_ok_and(|meta| meta.is_dir()) {
                fs::set_permissions(dir, Permissions::from_mode(0o700)).unwrap();
            }
        }
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn complete_content_and_modes() {
        example(|source, cache| {
            assert_eq!(digest(source).unwrap(), RELEASE);
            let target = prepare(source, cache, RELEASE).unwrap();
            assert_eq!(target, cache.join(RELEASE));
            assert!(target.join("empty").is_dir());
            assert_eq!(fs::read(target.join("bin/run")).unwrap(), b"abc");
            for (name, mode) in [
                ("", 0o500),
                ("bin", 0o500),
                ("bin/run", 0o500),
                (".env", 0o400),
            ] {
                assert_eq!(target.join(name).metadata().unwrap().mode() & 0o7777, mode);
            }
            fs::remove_file(source.join(".env")).unwrap();
            assert_ne!(digest(source).unwrap(), RELEASE);
            assert!(prepare(source, &cache.with_file_name("second"), RELEASE).is_err());
            assert!(!cache.with_file_name("second").join(RELEASE).exists());
            // An exact cache hit needs no second read of the publisher.
            assert_eq!(prepare(source, cache, RELEASE).unwrap(), target);
            let file = target.join("bin/run");
            fs::set_permissions(&file, Permissions::from_mode(0o700)).unwrap();
            assert_eq!(digest(&target).unwrap(), RELEASE);
            assert!(verify(&target, RELEASE).is_err());
            assert!(prepare(source, cache, RELEASE).is_err());
            fs::write(&file, "xyz").unwrap();
            fs::set_permissions(&file, Permissions::from_mode(0o500)).unwrap();
            assert!(prepare(source, cache, RELEASE).is_err());
            assert_eq!(fs::read(file).unwrap(), b"xyz");
        });
    }

    #[test]
    fn interruption_leaves_no_selection_and_retry_ignores_debris() {
        example(|source, cache| {
            let target = cache.join(RELEASE);
            let abandoned = staging(&target).unwrap();
            fs::create_dir_all(&abandoned).unwrap();
            fs::write(abandoned.join("part"), "old").unwrap();
            recorder::start(Some(1), Some(&target));
            let attempt = prepare(source, cache, RELEASE);
            let calls = recorder::take();
            assert!(attempt.is_err());
            assert_eq!(calls.len(), 2);
            assert!(calls.iter().all(|c| c.held && !c.stands));
            assert!(!target.exists());
            assert_eq!(prepare(source, cache, RELEASE).unwrap(), target);
            assert_eq!(digest(&target).unwrap(), RELEASE);
            assert_eq!(fs::read(abandoned.join("part")).unwrap(), b"old");
        });
    }

    #[test]
    fn even_an_empty_directory_created_during_copy_is_never_replaced() {
        example(|source, cache| {
            fs::create_dir(cache).unwrap();
            let target = cache.join(RELEASE);
            recorder::at_next_call(move || fs::create_dir(target).unwrap());
            assert!(prepare(source, cache, RELEASE).is_err());
            assert_eq!(fs::read_dir(cache.join(RELEASE)).unwrap().count(), 0);
        });
    }

    #[test]
    fn competing_copies_reuse_the_winner() {
        example(|source, cache| {
            fs::create_dir(cache).unwrap();
            let together = std::sync::Barrier::new(4);
            std::thread::scope(|scope| {
                let jobs = (0..4)
                    .map(|_| {
                        scope.spawn(|| {
                            together.wait();
                            let dir = prepare(source, cache, RELEASE).unwrap();
                            assert_eq!(digest(&dir).unwrap(), RELEASE);
                            dir.metadata().unwrap().ino()
                        })
                    })
                    .collect::<Vec<_>>();
                let mut winners = jobs.into_iter().map(|j| j.join().unwrap());
                let first = winners.next().unwrap();
                assert!(winners.all(|id| id == first));
            });
            assert_eq!(fs::read_dir(cache).unwrap().count(), 1);
        });
    }

    #[test]
    fn refuses_links_special_entries_and_unsafe_names() {
        example(|source, cache| {
            for bad in ["../bad", &RELEASE.to_uppercase(), &"g".repeat(64)] {
                assert!(prepare(source, cache, bad).is_err());
            }
            assert!(!cache.exists());
            symlink(source, cache).unwrap();
            assert!(prepare(source, cache, RELEASE).is_err());
            assert!(digest(&cache.join("bin")).is_err());
            fs::remove_file(cache).unwrap();
            fs::create_dir(cache).unwrap();
            assert!(digest(cache).is_err());
            symlink(source, cache.join(RELEASE)).unwrap();
            assert!(prepare(source, cache, RELEASE).is_err());
            fs::remove_file(cache.join(RELEASE)).unwrap();
            let link = source.join("link");
            symlink("bin/run", &link).unwrap();
            assert!(digest(source).is_err());
            fs::remove_file(&link).unwrap();
            fs::hard_link(source.join("bin/run"), &link).unwrap();
            assert!(digest(source).is_err());
            fs::remove_file(&link).unwrap();
            let bad = source.join("a\nb");
            fs::write(&bad, []).unwrap();
            assert!(digest(source).is_err());
            fs::remove_file(bad).unwrap();
            let made = std::process::Command::new("mkfifo").arg(&link).status();
            assert!(made.expect("run mkfifo").success());
            assert!(digest(source).is_err());
        });
    }
}
