use rustix::process::geteuid;
use std::{
    fs, io,
    os::unix::fs::{FileTypeExt, MetadataExt},
    path::{Path, PathBuf},
};
use tokio::net::UnixListener;

pub struct EndpointPaths {
    pub protected_runtime_directory: PathBuf,
    pub attachment: PathBuf,
    pub matched: PathBuf,
    pub operator_meta: PathBuf,
}

pub(super) struct Endpoints {
    pub attachment: BoundEndpoint,
    pub matched: BoundEndpoint,
    pub operator_meta: BoundEndpoint,
}

impl Endpoints {
    pub(super) fn bind(paths: EndpointPaths) -> io::Result<Self> {
        let EndpointPaths {
            protected_runtime_directory,
            attachment,
            matched,
            operator_meta,
        } = paths;
        let directory = &protected_runtime_directory;
        if !directory.is_absolute()
            || [&attachment, &matched, &operator_meta]
                .into_iter()
                .any(|path| path.parent() != Some(directory) || path.file_name().is_none())
            || attachment == matched
            || attachment == operator_meta
            || matched == operator_meta
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "the three Curriculum endpoints must be distinct direct children of the placed directory",
            ));
        }

        // Placement is responsible for the trusted manager and ancestors. A
        // writable directory or a symlink is not custody of the endpoint names.
        let metadata = fs::symlink_metadata(directory)?;
        if !metadata.is_dir()
            || metadata.uid() != geteuid().as_raw()
            || metadata.mode() & 0o022 != 0
        {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "Curriculum endpoint custody was not established",
            ));
        }
        Ok(Self {
            attachment: BoundEndpoint::bind(attachment)?,
            matched: BoundEndpoint::bind(matched)?,
            operator_meta: BoundEndpoint::bind(operator_meta)?,
        })
    }
}

pub(super) struct BoundEndpoint {
    // Drop the listening descriptor before withdrawing its pathname.
    listener: Option<UnixListener>,
    path: PathBuf,
    identity: (u64, u64),
}

impl BoundEndpoint {
    fn bind(path: PathBuf) -> io::Result<Self> {
        // No retry by removing an occupied path.
        let listener = UnixListener::bind(&path)?;
        let identity = socket_identity(&path)?;
        Ok(Self {
            listener: Some(listener),
            path,
            identity,
        })
    }

    pub(super) fn listener(&self) -> &UnixListener {
        self.listener.as_ref().expect("bound endpoint is live")
    }
}

impl Drop for BoundEndpoint {
    fn drop(&mut self) {
        drop(self.listener.take());
        if socket_identity(&self.path).is_ok_and(|identity| identity == self.identity) {
            // This path is in the placed protected directory and is still ours.
            // If removal fails, the manager owns final directory cleanup.
            let _ = fs::remove_file(&self.path);
        }
    }
}

fn socket_identity(path: &Path) -> io::Result<(u64, u64)> {
    let metadata = fs::symlink_metadata(path)?;
    if !metadata.file_type().is_socket() {
        return Err(io::Error::other(
            "Curriculum endpoint is not a pathname socket",
        ));
    }
    Ok((metadata.dev(), metadata.ino()))
}
