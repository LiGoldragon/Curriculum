//! Git discovers the ref files; the committed tree is read as objects.
use std::{
    ffi::OsStr,
    fs,
    io::{self, BufRead, BufReader, Read, Write},
    os::unix::{ffi::OsStrExt, fs::symlink},
    path::{Component, Path, PathBuf},
    process::{Command, Stdio},
};

use signal_curriculum_nexus::SourceRevision;

use super::diagnostic;
use crate::{
    projection_types::{BeliefCheckout, GitExecutable, WatchSourceFailure},
    registry::valid_revision,
};

pub(super) struct BeliefRef(BeliefCheckout);

impl BeliefRef {
    pub(super) fn open(mut checkout: BeliefCheckout, git: &Git) -> Result<Self, String> {
        let root = fs::canonicalize(&checkout.checkout_root.0)
            .map_err(|error| format!("checkout {}: {error}", checkout.checkout_root.0))?;
        checkout.checkout_root.0 = root
            .into_os_string()
            .into_string()
            .map_err(|_| "the checkout path is not UTF-8")?;
        let source = Self(checkout);
        let reference = source.reference();
        // `refs/heads/` is Git's branch namespace, not the path to a ref file.
        if !reference.starts_with("refs/heads/") {
            return Err(format!("not a local branch ref: {reference}"));
        }
        git.read(&source, &["check-ref-format", reference])?;
        Ok(source)
    }

    pub(super) fn root(&self) -> &Path {
        Path::new(&self.0.checkout_root.0)
    }

    fn reference(&self) -> &str {
        &self.0.local_branch_ref.0
    }

    pub(super) fn failure(&self, problem: impl std::fmt::Display) -> WatchSourceFailure {
        WatchSourceFailure {
            checkout_root: self.0.checkout_root.clone(),
            local_branch_ref: self.0.local_branch_ref.clone(),
            diagnostic: diagnostic(problem),
        }
    }
}

/// File-format ref paths reported by Git, including the worktree's own
/// metadata directory and the directory it shares with other worktrees.
#[derive(Clone, Debug)]
pub(super) struct RefFiles {
    pub(super) git_directory: PathBuf,
    pub(super) common_directory: PathBuf,
    pub(super) refs_directory: PathBuf,
    pub(super) loose: PathBuf,
    pub(super) packed: PathBuf,
}

pub(super) struct Git(pub(super) GitExecutable);

impl Git {
    fn command(&self, source: &BeliefRef) -> Command {
        let mut command = Command::new(&self.0.0);
        command
            .arg("--no-replace-objects")
            .arg("-C")
            .arg(source.root());
        command
    }

    fn read(&self, source: &BeliefRef, arguments: &[&str]) -> Result<Vec<u8>, String> {
        let output = self
            .command(source)
            .args(arguments)
            .output()
            .map_err(|error| error.to_string())?;
        if output.status.success() {
            Ok(output.stdout)
        } else {
            Err(String::from_utf8_lossy(&output.stderr).trim().into())
        }
    }

    pub(super) fn ref_files(&self, source: &BeliefRef) -> Result<RefFiles, String> {
        let identity = self.read(
            source,
            &["rev-parse", "--show-toplevel", "--show-ref-format"],
        )?;
        let identity = std::str::from_utf8(&identity).map_err(|error| error.to_string())?;
        let mut entries = identity.lines();
        let (Some(root), Some(format), None) = (entries.next(), entries.next(), entries.next())
        else {
            return Err("Git did not report its checkout and ref format".into());
        };
        if Path::new(root) != source.root() {
            return Err("the configured path is not the root of this checkout".into());
        }
        if format != "files" {
            return Err(format!("Git ref storage {format} has no file-ref watch"));
        }
        let paths = self.read(
            source,
            &[
                "rev-parse",
                "--path-format=absolute",
                "--absolute-git-dir",
                "--git-common-dir",
                "--git-path",
                "refs",
                "--git-path",
                source.reference(),
                "--git-path",
                "packed-refs",
            ],
        )?;
        let paths = std::str::from_utf8(&paths).map_err(|error| error.to_string())?;
        let parts: Vec<_> = paths.lines().collect();
        let [metadata, common, refs, loose, packed] = parts.as_slice() else {
            return Err("Git did not report the checkout's complete ref layout".into());
        };
        Ok(RefFiles {
            git_directory: (*metadata).into(),
            common_directory: (*common).into(),
            refs_directory: (*refs).into(),
            loose: (*loose).into(),
            packed: (*packed).into(),
        })
    }

    pub(super) fn revision(&self, source: &BeliefRef) -> Result<SourceRevision, String> {
        let reference = format!("{}^{{commit}}", source.reference());
        let bytes = self.read(source, &["rev-parse", "--verify", &reference])?;
        let revision = std::str::from_utf8(&bytes)
            .map_err(|error| error.to_string())?
            .trim();
        // Curriculum identifies source revisions by a complete SHA-1 Git object id.
        if !valid_revision(revision) {
            return Err("Git did not return a Curriculum source revision".into());
        }
        Ok(SourceRevision(revision.to_owned()))
    }

    pub(super) fn materialize(
        &self,
        source: &BeliefRef,
        revision: &SourceRevision,
        destination: &Path,
    ) -> Result<(), String> {
        let tree = self.read(source, &["ls-tree", "-rz", "--full-tree", &revision.0])?;
        let mut child = self
            .command(source)
            .args(["cat-file", "--batch"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .map_err(|error| error.to_string())?;
        let mut request = child.stdin.take().expect("piped Git input");
        let mut reply = BufReader::new(child.stdout.take().expect("piped Git output"));
        let result = entries(
            &tree,
            destination,
            &mut ObjectReader {
                request: &mut request,
                reply: &mut reply,
            },
        );
        drop(request);
        drop(reply);
        if result.is_err() {
            let _ = child.kill();
        }
        let status = child.wait().map_err(|error| error.to_string())?;
        result.map_err(|error| error.to_string())?;
        if !status.success() {
            return Err(format!("Git object reader ended with {status}"));
        }
        Ok(())
    }
}

fn unexpected(description: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, description)
}

struct ObjectReader<'git, Request, Reply> {
    request: &'git mut Request,
    reply: &'git mut Reply,
}

impl<Request: Write, Reply: BufRead> ObjectReader<'_, Request, Reply> {
    fn blob(&mut self, object: &str, into: &mut impl Write) -> io::Result<()> {
        writeln!(self.request, "{object}")?;
        self.request.flush()?;
        let mut header = String::new();
        self.reply.read_line(&mut header)?;
        let mut parts = header.split_ascii_whitespace();
        let length = match (parts.next(), parts.next(), parts.next(), parts.next()) {
            (Some(returned), Some("blob"), Some(length), None) if returned == object => length
                .parse::<u64>()
                .map_err(|_| unexpected("Git did not report a blob size"))?,
            _ => return Err(unexpected("Git did not return the requested blob")),
        };
        let bytes = io::copy(&mut (&mut *self.reply).take(length), into)?;
        let mut terminator = [0];
        self.reply.read_exact(&mut terminator)?;
        if bytes != length || terminator != *b"\n" {
            return Err(unexpected("Git returned an incomplete blob"));
        }
        Ok(())
    }
}

fn entries(
    tree: &[u8],
    destination: &Path,
    objects: &mut ObjectReader<'_, impl Write, impl BufRead>,
) -> io::Result<()> {
    if tree.is_empty() {
        return Ok(());
    }
    let tree = tree
        .strip_suffix(&[0])
        .ok_or_else(|| unexpected("Git returned an incomplete tree"))?;
    for entry in tree.split(|byte| *byte == 0) {
        let tab = entry
            .iter()
            .position(|byte| *byte == b'\t')
            .ok_or_else(|| unexpected("Git tree entry has no path"))?;
        let header = std::str::from_utf8(&entry[..tab])
            .map_err(|_| unexpected("Git tree entry has no object metadata"))?;
        let path = Path::new(OsStr::from_bytes(&entry[tab + 1..]));
        if path.as_os_str().is_empty()
            || path
                .components()
                .any(|component| !matches!(component, Component::Normal(_)))
        {
            return Err(unexpected("Git tree entry has no relative file path"));
        }
        let output = destination.join(path);
        let mut fields = header.split_ascii_whitespace();
        match (fields.next(), fields.next(), fields.next(), fields.next()) {
            (Some("160000"), Some("commit"), Some(_), None) => fs::create_dir_all(&output)?,
            (Some(mode), Some("blob"), Some(object), None) => {
                fs::create_dir_all(output.parent().expect("tree entry has a parent"))?;
                if mode == "120000" {
                    let mut target = Vec::new();
                    objects.blob(object, &mut target)?;
                    symlink(OsStr::from_bytes(&target), &output)?;
                } else {
                    let mut file = fs::File::create_new(&output)?;
                    objects.blob(object, &mut file)?;
                }
            }
            _ => return Err(unexpected("Git tree entry has an unrecognized object type")),
        }
    }
    Ok(())
}
