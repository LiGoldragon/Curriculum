"""Publish one validated cohort, exclusively as a child of the Curriculum actor."""

import hashlib
import io
import json
import os
import re
import shutil
import signal
import stat
import subprocess
import sys
import tarfile
import tempfile
import time
from pathlib import Path, PurePosixPath

import fcntl

SURFACES = ("psyche", "mind", "field")
ROOT_VARS = (
    "CURRICULUM_PSYCHES_REPOSITORY_DIR",
    "CURRICULUM_MIND_CONTEXT_DIR",
    "CURRICULUM_FIELD_CONTEXT_DIR",
)
REV = re.compile(r"[0-9a-f]{40}")
HASH = re.compile(r"[0-9a-f]{64}")


class Refused(Exception):
    pass


def require(condition, reason):
    if not condition:
        raise Refused(reason)


def canonical_json(value):
    return json.dumps(value, sort_keys=True, separators=(",", ":")).encode()


def sha(data):
    return hashlib.sha256(data).hexdigest()


def unique_object(pairs):
    result = {}
    for key, value in pairs:
        require(key not in result, f"duplicate JSON key {key}")
        result[key] = value
    return result


def decode(data):
    return json.loads(data, object_pairs_hook=unique_object)


def exact_keys(value, keys):
    require(isinstance(value, dict) and set(value) == set(keys.split()),
            f"required JSON keys: {keys}")


def absolute(value):
    require(isinstance(value, str) and value.startswith("/") and "\x00" not in value,
            "expected absolute path")
    path = Path(value)
    require(str(path) == value and ".." not in path.parts, "noncanonical path")
    return path


def config(path):
    require(path.is_file() and path.resolve(strict=True) == path
            and not path.stat().st_mode & 0o222, "configuration must be an immutable plain file")
    raw = path.read_bytes()
    c = decode(raw)
    exact_keys(c, "version state runtime records bootstrap producer client git noop repositories "
                  "cadence_seconds command_timeout_seconds refresh_deadline_seconds startup_checks closure_checks seed_bundles")
    require(c["version"] == 2, "unsupported configuration version")
    for name in ("state", "runtime", "records", "bootstrap", "producer", "client", "git", "noop", "seed_bundles"):
        c[name] = absolute(c[name])
    for name in ("producer", "client", "git", "noop"):
        require(c[name].is_file() and not c[name].stat().st_mode & 0o222
                and os.access(c[name], os.X_OK), f"{name} is not an immutable executable")
    require(c["client"].parent == c["producer"].parent, "producer/CLI package mismatch")
    require(c["bootstrap"].is_dir() and c["bootstrap"].resolve() == c["bootstrap"]
            and not c["bootstrap"].stat().st_mode & 0o222, "unsealed bootstrap")
    require(c["records"].is_dir(), "records root unavailable")
    for a in ("state", "runtime", "records", "bootstrap", "seed_bundles"):
        for b in ("state", "runtime", "records", "bootstrap", "seed_bundles"):
            require(a == b or not c[a].is_relative_to(c[b]), f"{a} overlaps {b}")
    for field, minimum, maximum in (("cadence_seconds", 1, 86400),
                                    ("command_timeout_seconds", 1, 22),
                                    ("refresh_deadline_seconds", 1, 22)):
        require(type(c[field]) is int and minimum <= c[field] <= maximum, f"invalid {field}")
    require(isinstance(c["repositories"], dict) and set(c["repositories"]) == set(SURFACES),
            "expected exactly three named repository/branch pairs")
    for pair in c["repositories"].values():
        exact_keys(pair, "url branch bootstrap_revision bootstrap_bundle_sha256")
        require(isinstance(pair["bootstrap_bundle_sha256"], str)
                and HASH.fullmatch(pair["bootstrap_bundle_sha256"]), "invalid bootstrap bundle digest")
        url, branch = pair["url"], pair["branch"]
        require(isinstance(url, str) and (
            re.fullmatch(r"https://[A-Za-z0-9.-]+(?::[0-9]+)?/[A-Za-z0-9._/-]+", url)
            or re.fullmatch(r"file:///[A-Za-z0-9._/-]+", url)),
            "expected a declared https or local file fixture URL")
        require(isinstance(branch, str) and re.fullmatch(r"[A-Za-z0-9][A-Za-z0-9._/-]*", branch)
                and ".." not in branch and "//" not in branch, "invalid branch spelling")
        require(isinstance(pair["bootstrap_revision"], str)
                and REV.fullmatch(pair["bootstrap_revision"]), "invalid bootstrap revision")
    for field, prefix in (("startup_checks", "ComposeStartup."),
                          ("closure_checks", "ResolveSkills.")):
        rows = c[field]
        require(isinstance(rows, list) and rows
                and all(isinstance(r, str) and r.startswith(prefix) for r in rows)
                and len(set(rows)) == len(rows), f"invalid or empty {field}")
    return c, sha(raw)


def directory(path):
    m = path.lstat()
    require(stat.S_ISDIR(m.st_mode) and m.st_uid == os.geteuid()
            and not m.st_mode & 0o077 and path.resolve() == path,
            f"not an owned private directory: {path}")


def disk_json(path):
    if not path.exists() and not path.is_symlink():
        return None
    m = path.lstat()
    require(stat.S_ISREG(m.st_mode) and m.st_uid == os.geteuid() and not m.st_mode & 0o077,
            f"unexpected state file {path}")
    return decode(path.read_bytes())


def syncdir(path):
    fd = os.open(path, os.O_RDONLY | os.O_DIRECTORY)
    try:
        os.fsync(fd)
    finally:
        os.close(fd)


def write_state(path, obj):
    fd, name = tempfile.mkstemp(prefix=".write-", dir=path.parent)
    try:
        with os.fdopen(fd, "wb") as out:
            out.write(canonical_json(obj) + b"\n")
            out.flush()
            os.fsync(out.fileno())
        os.replace(name, path)
        syncdir(path.parent)
    finally:
        Path(name).unlink(missing_ok=True)


def boot():
    return Path("/proc/sys/kernel/random/boot_id").read_text().strip()


def birth(pid):
    try:
        return Path(f"/proc/{pid}/stat").read_text().rsplit(")", 1)[1].split()[19]
    except FileNotFoundError:
        return None


def owner(state, producer):
    pid = os.getppid()
    actual = Path(f"/proc/{pid}/exe").resolve(strict=True)
    require(actual == producer.resolve(strict=True), "refresh parent is not the declared producer")
    current = {"pid": pid, "birth": birth(pid), "boot": boot()}
    require(current["birth"] is not None and os.getppid() == pid, "producer birth unavailable")
    path = state / "owner.json"
    old = disk_json(path)
    if old != current:
        if old is not None:
            exact_keys(old, "pid birth boot")
            require(type(old["pid"]) is int and old["pid"] > 0 and isinstance(old["birth"], str),
                    "invalid producer identity")
            require(old["boot"] != current["boot"] or birth(old["pid"]) != old["birth"],
                    "another producer owns the read window")
        write_state(path, current)


def inherited(c):
    require(os.environ.get("XDG_RUNTIME_DIR") == str(c["runtime"])
            and os.environ.get("CURRICULUM_CONTEXT_LAYOUT") == "2"
            and os.environ.get("CURRICULUM_RECORDS_DIR") == str(c["records"])
            and os.environ.get("CURRICULUM_ROLES_FILE") == str(c["bootstrap"] / "roles.datom"),
            "producer runtime, layout, records, or roles differ from declaration")
    expected = [str(c["state"] / "current" / k) for k in SURFACES]
    require([os.environ.get(k) for k in ROOT_VARS] == expected,
            "producer source roots differ from declaration")


def tree_hash(path, frozen=False):
    """Hash names, kinds, and bytes; refuse links and foreign writable entries."""
    root_mode = path.lstat().st_mode
    require(stat.S_ISDIR(root_mode) and (not frozen or not root_mode & 0o222),
            f"not an expected tree root: {path}")
    h = hashlib.sha256()
    for root, dirs, files in os.walk(path, topdown=True, followlinks=False):
        root = Path(root)
        dirs.sort()
        files.sort()
        for name in dirs + files:
            item = root / name
            mode = item.lstat().st_mode
            is_dir = name in dirs
            require(stat.S_ISDIR(mode) if is_dir else stat.S_ISREG(mode), f"not a plain tree: {item}")
            forbidden = 0o222 if frozen else 0o022
            require(not mode & forbidden, f"unexpected writable content: {item}")
            relative = os.fsencode(item.relative_to(path))
            h.update((b"d" if is_dir else b"f") + len(relative).to_bytes(8, "big") + relative)
            if not is_dir:
                digest = hashlib.sha256()
                with item.open("rb") as stream:
                    for block in iter(lambda: stream.read(262144), b""):
                        digest.update(block)
                h.update(digest.digest())
    return h.hexdigest()


def stamp(root):
    revision = (root / ".git/HEAD").read_text().strip()
    require(REV.fullmatch(revision), "invalid detached source stamp")
    return revision


def read_current(c, binding):
    current = c["state"] / "current"
    if not current.is_symlink():
        require(not current.exists(), "current pointer is not a link")
        return None
    link = PurePosixPath(os.readlink(current))
    require(len(link.parts) == 2 and link.parts[0] == "cohorts" and HASH.fullmatch(link.name),
            "unexpected current pointer")
    target = c["state"] / link
    require(target.is_dir() and target.resolve() == target
            and not target.stat().st_mode & 0o222, "cohort is not an owned frozen directory")
    require(target.stat().st_uid == os.geteuid(), "foreign cohort owner")
    manifest_path = target / "cohort.json"
    require(stat.S_ISREG(manifest_path.lstat().st_mode), "unexpected cohort manifest")
    data = manifest_path.read_bytes()
    require(sha(data) == link.name, "cohort manifest has changed")
    metadata = decode(data)
    exact_keys(metadata, "binding revisions tree policy bundles")
    require(metadata["binding"] == binding, "cohort belongs to another configuration")
    exact_keys(metadata["revisions"], "psyche mind field")
    exact_keys(metadata["tree"], "psyche mind field")
    for key in SURFACES:
        root = target / key
        require(tree_hash(root, frozen=True) == metadata["tree"][key] and root.resolve() == root
                and stamp(root) == metadata["revisions"][key], f"unapproved {key} drift")
    exact_keys(metadata["bundles"], "psyche mind field")
    for key, digest in metadata["bundles"].items():
        require((digest is None and metadata["revisions"][key] == c["repositories"][key]["bootstrap_revision"])
                or (isinstance(digest, str) and HASH.fullmatch(digest)),
                "invalid cohort bundle binding")
    return target, metadata["revisions"], metadata["policy"], metadata["bundles"]


def freeze(root):
    """Make the staged cohort read-only and durable before pointer replacement."""
    for directory, dirs, files in os.walk(root, topdown=False):
        directory = Path(directory)
        for name in files:
            path = directory / name
            path.chmod(0o400)
            with path.open("rb") as stream:
                os.fsync(stream.fileno())
        for name in dirs:
            (directory / name).chmod(0o500)
        syncdir(directory)
    syncdir(root)


def publish(c, binding, staged, policy_digest, bundles):
    revision = {key: stamp(staged / key) for key in SURFACES}
    hashes = {key: tree_hash(staged / key) for key in SURFACES}
    data = canonical_json({"binding": binding, "revisions": revision, "tree": hashes,
                           "policy": policy_digest, "bundles": bundles})
    (staged / "cohort.json").write_bytes(data)
    name = sha(data)
    state = c["state"]
    final = state / "cohorts" / name
    if not final.exists():
        freeze(staged)
        os.rename(staged, final)
    else:
        require(final.lstat().st_uid == os.geteuid() and final.resolve() == final
                and (final / "cohort.json").read_bytes() == data
                and all(tree_hash(final / key) == hashes[key] for key in SURFACES)
                and all(digest is None or bundle_digest(final / "bundles" / f"{key}.bundle", c, key) == digest
                        for key, digest in bundles.items()),
                "previously materialized cohort failed its preimage")
        # A crash may have stopped between the directory rename and freeze.
        freeze(final)
    # Moving a directory between parents changes its '..' entry and needs
    # directory write permission. Make it immutable before publishing it.
    final.chmod(0o500)
    syncdir(final)
    syncdir(final.parent)
    remaining(c)
    temporary = staged.parent / "next-pointer"
    temporary.symlink_to(Path("cohorts") / name)
    os.replace(temporary, state / "current")
    # The replace is the commit point; after it the complete validated cohort
    # is visible even if syncing the pointer fails. Never undo it in this hook.
    try:
        syncdir(state)
    except OSError as error:
        log(f"cohort published but pointer durability could not be confirmed: {error}")
    log("published " + " ".join(f"{k}={revision[k]}" for k in SURFACES))


def remaining(c):
    seconds = c["_deadline"] - time.monotonic()
    require(seconds > 0, "cohort refresh deadline elapsed")
    return min(c["command_timeout_seconds"], seconds)


def time_message(repository, phase, start, result, timeout=None):
    elapsed = int((time.monotonic() - start) * 1000)
    budget = "" if timeout is None else f" budget_ms={int(timeout * 1000)}"
    return f"repository={repository} phase={phase} elapsed_ms={elapsed}{budget} result={result}"


def phase_refusal(repository, phase, start, result):
    return Refused(time_message(repository, phase, start, result))


def command(args, c, env=None, check=True, repository="cohort", phase="command"):
    start = time.monotonic()
    try:
        timeout = remaining(c)
    except Refused:
        raise phase_refusal(repository, phase, start, "deadline") from None
    try:
        p = subprocess.Popen(args, cwd="/", env=env, stdin=subprocess.DEVNULL,
                             stdout=subprocess.PIPE, stderr=subprocess.PIPE, start_new_session=True)
    except OSError:
        raise phase_refusal(repository, phase, start, "unstarted") from None
    try:
        stdout, stderr = p.communicate(timeout=timeout)
    except subprocess.TimeoutExpired:
        try:
            os.killpg(p.pid, signal.SIGKILL)
        except ProcessLookupError:
            pass
        p.communicate()
        raise Refused(time_message(repository, phase, start, "timeout", timeout)) from None
    if check and p.returncode:
        raise Refused(time_message(repository, phase, start, f"exit-{p.returncode}", timeout))
    if phase == "fetch":
        log(time_message(repository, phase, start, "ok", timeout))
    return p.returncode, stdout, stderr


def git_env(c, stage, key):
    pair = c["repositories"][key]
    env = {"HOME": str(stage), "LANG": "C", "GIT_CONFIG_NOSYSTEM": "1",
           "GIT_CONFIG_GLOBAL": "/dev/null", "GIT_TERMINAL_PROMPT": "0",
           "GIT_ALLOW_PROTOCOL": "file" if pair["url"].startswith("file:") else "https"}
    if "SSL_CERT_FILE" in os.environ:
        env["SSL_CERT_FILE"] = os.environ["SSL_CERT_FILE"]
    return env


def git(c, key, env, phase, *args, check=True):
    return command([c["git"], "-c", "http.followRedirects=false", *args], c,
                   env=env, check=check, repository=key, phase=phase)


def bundle_digest(path, c, key):
    start = time.monotonic()
    h = hashlib.sha256()
    try:
        require(stat.S_ISREG(path.lstat().st_mode), "not a plain bundle")
        with path.open("rb") as stream:
            for block in iter(lambda: stream.read(262144), b""):
                remaining(c)
                h.update(block)
    except FileNotFoundError:
        raise phase_refusal(key, "seed", start, "missing") from None
    except (OSError, Refused):
        raise phase_refusal(key, "seed", start, "unreadable") from None
    return h.hexdigest()


def verified_bundle(c, current, key):
    root, revisions, _, bundles = current
    stored = bundles[key]
    start = time.monotonic()
    if stored is None:
        path = c["seed_bundles"] / f"{key}.bundle"
        expected = c["repositories"][key]["bootstrap_bundle_sha256"]
        require(revisions[key] == c["repositories"][key]["bootstrap_revision"],
                "seed revision does not match last good")
    else:
        path = root / "bundles" / f"{key}.bundle"
        expected = stored
    if bundle_digest(path, c, key) != expected:
        raise phase_refusal(key, "seed", start, "digest-mismatch")
    return path


def source(c, stage, key, current):
    pair = c["repositories"][key]
    previous = current[1][key]
    env = git_env(c, stage, key)
    branch = "refs/heads/" + pair["branch"]
    git(c, key, env, "ref-policy", "check-ref-format", branch)
    _, discovery, _ = git(c, key, env, "discover", "ls-remote", "--exit-code", "--refs",
                           "--", pair["url"], branch)
    fields = discovery.decode("ascii").strip().split("\t")
    require(len(fields) == 2 and REV.fullmatch(fields[0]) and fields[1] == branch,
            f"repository={key} phase=discover result=unexpected-ref")
    expected = fields[0]
    if expected == previous:
        return None, previous, None
    seed = verified_bundle(c, current, key)
    repo = stage / f"{key}.bare"
    git(c, key, env, "seed-init", "init", "--bare", "--template=", repo)
    prefix = ("--git-dir", repo)
    _, heads, _ = git(c, key, env, "seed-ref", *prefix, "bundle", "list-heads", seed)
    require(heads.decode("ascii").split() == [previous, "refs/heads/observed"],
            f"repository={key} phase=seed-ref result=wrong-revision")
    git(c, key, env, "seed-import", *prefix, "bundle", "unbundle", seed)
    # This ref is private to the disposable bare repository; trusted refs
    # are represented only by the unchanged current cohort until publication.
    git(c, key, env, "seed-tip", *prefix, "update-ref", "refs/heads/last-good", previous)
    git(c, key, env, "fetch", *prefix, "fetch", "--no-tags", "--no-recurse-submodules",
        "--negotiation-tip=refs/heads/last-good", "--", pair["url"],
        f"{branch}:refs/heads/observed")
    _, out, _ = git(c, key, env, "expected-sha", *prefix, "rev-parse", "refs/heads/observed^{commit}")
    revision = out.decode("ascii").strip()
    require(revision == expected, f"repository={key} phase=expected-sha result=ref-moved")
    code, _, _ = git(c, key, env, "ancestry", *prefix, "merge-base", "--is-ancestor",
                    previous, revision, check=False)
    require(code == 0, f"repository={key} phase=ancestry result=not-descendant")
    return prefix, revision, env


def export(c, key, prefix, revision, env, destination):
    _, entries, _ = git(c, key, env, "tree", *prefix, "ls-tree", "-r", "-z", revision)
    for entry in entries.split(b"\0"):
        if not entry:
            continue
        meta, _ = entry.split(b"\t", 1)
        require(meta.split(b" ")[0] in (b"100644", b"100755"),
                f"repository={key} phase=tree result=non-plain-entry")
    _, archive, _ = git(c, key, env, "archive", *prefix, "archive", "--format=tar", revision)
    destination.mkdir(mode=0o700)
    with tarfile.open(fileobj=io.BytesIO(archive), mode="r:") as tar:
        for entry in tar:
            name = PurePosixPath(entry.name)
            require(not name.is_absolute() and name.parts
                    and not {".git", ".."}.intersection(name.parts)
                    and (entry.isdir() or entry.isfile()), "unsafe Git archive entry")
            target = destination / name
            remaining(c)
            if entry.isdir():
                target.mkdir(mode=0o700, parents=True, exist_ok=True)
            else:
                target.parent.mkdir(mode=0o700, parents=True, exist_ok=True)
                with target.open("xb") as out, tar.extractfile(entry) as contents:
                    shutil.copyfileobj(contents, out)
    (destination / ".git").mkdir(mode=0o700)
    (destination / ".git/HEAD").write_text(revision + "\n")


def stage_bundles(c, candidate, refs, current):
    bundle_dir = candidate / "bundles"
    bundle_dir.mkdir(mode=0o700)
    hashes = {}
    for key, (prefix, _, env) in refs.items():
        path = bundle_dir / f"{key}.bundle"
        if prefix is not None:
            git(c, key, env, "bundle-write", *prefix, "bundle", "create", "--version=2",
                path, "refs/heads/observed")
            hashes[key] = bundle_digest(path, c, key)
        elif current[3][key] is not None:
            original = verified_bundle(c, current, key)
            # A hardlink would allow a corrupt old cohort to alter a new one.
            shutil.copyfile(original, path)
            hashes[key] = bundle_digest(path, c, key)
            require(hashes[key] == current[3][key], "cache copy changed")
        else:
            hashes[key] = None
    return hashes


def validate(c, root):
    """Use the *same* immutable producer and companion ABI as the caller."""
    # A mode-0700 short scratch root also keeps AF_UNIX's path below 108 bytes.
    with tempfile.TemporaryDirectory(prefix="cv-", dir="/tmp") as path:
        path = Path(path)
        runtime = path / "r"
        (runtime / "curriculum").mkdir(parents=True)
        records = path / "records"
        records.mkdir()
        env = {"XDG_RUNTIME_DIR": str(runtime), "CURRICULUM_CONTEXT_LAYOUT": "2",
               "CURRICULUM_CONTEXT_REFRESH_PROGRAM": str(c["noop"]),
               "CURRICULUM_ROLES_FILE": str(c["bootstrap"] / "roles.datom"),
               "CURRICULUM_RECORDS_DIR": str(records)}
        env.update({k: str(root / name) for k, name in zip(ROOT_VARS, SURFACES)})
        witness = path / "diagnostics"
        with witness.open("wb") as log_file:
            child = subprocess.Popen([c["producer"]], cwd=path, env=env, stdin=subprocess.DEVNULL,
                                     stdout=log_file, stderr=log_file, start_new_session=True)
            try:
                socket = runtime / "curriculum/curriculum.sock"
                deadline = time.monotonic() + remaining(c)
                while not socket.is_socket():
                    require(child.poll() is None, "repository=cohort phase=validator-start result=refused")
                    require(time.monotonic() < deadline, "candidate producer socket readiness timed out")
                    time.sleep(.02)
                closures = []
                for request, expected in [
                    ("ModulesVerbose", "ModulesVerbose."),
                    *[(q, "SkillsResolved.") for q in c["closure_checks"]],
                    *[(q, "StartupComposed.") for q in c["startup_checks"]],
                ]:
                    _, out, _ = command([c["client"], request], c, env=env,
                                        phase="validator-" + expected.removesuffix("."))
                    require(out.startswith(expected.encode()), f"unexpected answer to {expected}")
                    if expected == "SkillsResolved.":
                        closures.append(sha(out))
                reports = witness.read_text(errors="replace")
                for key in SURFACES:
                    # Registry reports spell canonical source paths. Normalize
                    # paths only, not identity, problem, or relative filename.
                    reports = reports.replace(str((root / key).resolve()), "$" + key)
                return {"reports": sorted(reports.splitlines()), "closures": closures}
            finally:
                if child.poll() is None:
                    try:
                        os.killpg(child.pid, signal.SIGTERM)
                        child.wait(timeout=0.5)
                    except subprocess.TimeoutExpired:
                        os.killpg(child.pid, signal.SIGKILL)
                        child.wait()
                    except ProcessLookupError:
                        child.wait()


def tracking(c, binding):
    state = c["state"]
    directory(state)
    inherited(c)
    # Lock the private state directory itself (no pathname/truncation race).
    fd = os.open(state, os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW)
    try:
        fcntl.flock(fd, fcntl.LOCK_EX | fcntl.LOCK_NB)
        owner(state, c["producer"])
        run_tracking(c, binding)
    finally:
        os.close(fd)


def log(text):
    print("curriculum-cohort: " + str(text), file=sys.stderr, flush=True)


def run_tracking(c, binding):
    state = c["state"]
    contract = state / "binding.json"
    saved = disk_json(contract)
    if saved is None:
        # This is the only policy admission. Do not rebind an existing root,
        # even if its current pointer was deleted.
        require({p.name for p in state.iterdir()} <= {"owner.json"},
                "unbound state contains existing files")
        write_state(contract, {"binding": binding})
    else:
        require(saved == {"binding": binding}, "configuration drift; new private state is required")
    cohorts = state / "cohorts"
    cohorts.mkdir(mode=0o700, exist_ok=True)
    directory(cohorts)
    now = time.monotonic_ns()
    current_boot = boot()
    clock = state / "clock.json"
    policy = state / "validation.json"
    current = read_current(c, binding)
    if current is None:
        require(disk_json(clock) is None, "missing current pointer in initialized state")
        revisions = [stamp(c["bootstrap"] / k) for k in SURFACES]
        require(revisions == [c["repositories"][k]["bootstrap_revision"] for k in SURFACES],
                "trusted bootstrap does not match declared origin pins")
        with tempfile.TemporaryDirectory(prefix=".stage-", dir=state) as tmp:
            stage = Path(tmp)
            evidence = validate(c, c["bootstrap"])
            candidate = stage / "cohort"
            candidate.mkdir(mode=0o700)
            for k in SURFACES:
                # Preserve source bytes, not writable or linked paths.
                tree_hash(c["bootstrap"] / k)
                shutil.copytree(c["bootstrap"] / k, candidate / k)
            write_state(policy, evidence)
            publish(c, binding, candidate, sha(canonical_json(evidence)),
                    dict.fromkeys(SURFACES))
        write_state(clock, {"boot": current_boot, "monotonic_ns": time.monotonic_ns()})
        return
    evidence = disk_json(policy)
    exact_keys(evidence, "reports closures")
    policy_digest = sha(canonical_json(evidence))
    require(policy_digest == current[2], "bootstrap validation state drift")
    last = disk_json(clock)
    if last is not None:
        exact_keys(last, "boot monotonic_ns")
        require(type(last["monotonic_ns"]) is int, "invalid cadence state")
        if last["boot"] == current_boot:
            elapsed = now - last["monotonic_ns"]
            require(elapsed >= 0, "cadence clock moved backwards")
            if elapsed < c["cadence_seconds"] * 1_000_000_000:
                return
    # Throttle failed attempts too. It is written before I/O so even an
    # interrupted/wedged attempt cannot cause an immediate retry loop.
    write_state(clock, {"boot": current_boot, "monotonic_ns": now})
    previous = current[1]
    try:
        with tempfile.TemporaryDirectory(prefix=".stage-", dir=state) as tmp:
            stage = Path(tmp)
            refs = {k: source(c, stage, k, current) for k in SURFACES}
            if all(refs[k][1] == previous[k] for k in SURFACES):
                return
            candidate = stage / "cohort"
            candidate.mkdir(mode=0o700)
            for k, (prefix, revision, env) in refs.items():
                if prefix is None:
                    # Never fetch the full repository when its declared head
                    # still names the same verified local bytes.
                    shutil.copytree(current[0] / k, candidate / k)
                else:
                    export(c, k, prefix, revision, env, candidate / k)
            observed = validate(c, candidate)
            require(set(observed["reports"]) <= set(evidence["reports"]),
                    "repository=cohort phase=validator-reports result=new-declaration-reports")
            require(observed["closures"] == evidence["closures"], "required startup closure changed")
            bundles = stage_bundles(c, candidate, refs, current)
            publish(c, binding, candidate, policy_digest, bundles)
    except (OSError, Refused, ValueError, tarfile.TarError) as error:
        detail = str(error) if isinstance(error, Refused) else type(error).__name__
        log(f"refresh refused; keeping verified last good: {detail}")
    finally:
        # Space retries from completion, even when a fetch took longer than
        # its configured cadence. The at-entry write covers interruption.
        try:
            write_state(clock, {"boot": current_boot, "monotonic_ns": time.monotonic_ns()})
        except OSError as error:
            log(f"could not record refresh completion: {error}")


def main():
    os.umask(0o077)
    try:
        require(len(sys.argv) == 2, "expected one immutable deployment config")
        c, binding = config(absolute(sys.argv[1]))
        c["_deadline"] = time.monotonic() + c["refresh_deadline_seconds"]
        tracking(c, binding)
    except (OSError, Refused, ValueError, KeyError, TypeError) as error:
        log(str(error) if isinstance(error, Refused) else type(error).__name__)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
