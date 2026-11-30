"""Integration witness using disposable Git origins and the unchanged producer."""
import concurrent.futures
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import time

producer, client, hook, git, noop = map(Path, sys.argv[1:6])
SURFACES = ("psyche", "mind", "field")
BRANCHES = ("seat/approved", "mind-reviewed", "field-release")
VARS = ("CURRICULUM_PSYCHES_REPOSITORY_DIR", "CURRICULUM_MIND_CONTEXT_DIR",
        "CURRICULUM_FIELD_CONTEXT_DIR")
SELECTION = ("ComposeStartup.{ { Psyche witness Fable } Claude "
             "[ { Spirit core Single.0 } { Intent witness Single.0 } ] "
             "[ { Vision witness Single.0 } { Knowledge witness Single.0 } { State witness Single.0 } ] [] }")
CLOSURE = ("ResolveSkills.[ { Spirit core Single.0 } { Intent witness Single.0 } "
           "{ Vision witness Single.0 } { Knowledge witness Single.0 } { State witness Single.0 } ]")


def expect(condition, detail):
    if not condition:
        raise AssertionError(detail)


def run(cwd, *args):
    return subprocess.check_output([git, *args], cwd=cwd, stderr=subprocess.STDOUT,
                                   text=True, timeout=10).strip()


def commit(work, filename=None, text=None):
    if filename is not None:
        path = work / filename
        if text is None:
            path.unlink()
        else:
            path.write_text(text + "\n")
    run(work, "add", "-A")
    run(work, "-c", "user.name=Fixture", "-c", "user.email=fixture@example.invalid",
        "commit", "-qm", "scratch authored change")
    return run(work, "rev-parse", "HEAD")


def module(kind, name):
    return f"{{ {{ {kind.title()} {name} Single.0 }} {kind}/{name}/0.md }}"


def initialize(root):
    bootstrap = root / "bootstrap"
    bootstrap.mkdir()
    seeds = root / "seeds"
    seeds.mkdir()
    config = {}
    works, origins, revisions = [], [], []
    for surface, branch, entries in zip(SURFACES, BRANCHES, (
            (("spirit", "core", "P-SPIRIT"), ("intent", "witness", "P-INTENT"),
             ("vision", "witness", "P-BOOT"), ("vision", "optional", "P-OPTIONAL")),
            (("knowledge", "witness", "M-BOOT"),),
            (("state", "witness", "F-BOOT"),))):
        work, origin = root / (surface + "-work"), root / (surface + ".git")
        run(root, "init", "-q", "-b", branch, work)
        run(root, "init", "--bare", "-q", origin)
        for kind, name, prose in entries:
            dest = work / kind / name / "0.md"
            dest.parent.mkdir(parents=True)
            dest.write_text(f"---\ndescription: {name}\ndependencies: []\n---\n{prose}\n")
        (work / "modules.datom").write_text("[ " + " ".join(module(k, n) for k, n, _ in entries) + " ]\n")
        rev = commit(work)
        run(work, "push", "-q", origin.as_uri(), "HEAD:refs/heads/" + branch)
        run(work, "push", "-q", origin.as_uri(), "HEAD:refs/heads/main")
        source = bootstrap / surface
        shutil.copytree(work, source, ignore=shutil.ignore_patterns(".git"))
        (source / ".git").mkdir()
        (source / ".git/HEAD").write_text(rev + "\n")
        run(work, "update-ref", "refs/heads/observed", rev)
        seed = seeds / f"{surface}.bundle"
        run(work, "bundle", "create", "--version=2", seed, "refs/heads/observed")
        config[surface] = {"url": origin.as_uri(), "branch": branch, "bootstrap_revision": rev,
                           "bootstrap_bundle_sha256": hashlib.sha256(seed.read_bytes()).hexdigest()}
        works.append(work)
        origins.append(origin)
        revisions.append(rev)
    (bootstrap / "roles.datom").write_text("Roles.{ [] }\n")
    bootstrap.chmod(0o500)
    return bootstrap, seeds, config, works, origins, revisions


def wait_due(state, cadence):
    then = json.loads((state / "clock.json").read_text())["monotonic_ns"]
    before = then / 1e9 + cadence + .05 - time.monotonic()
    if before > 0:
        time.sleep(before)


def change(work, filename, value):
    return commit(work, filename, f"---\ndescription: fixture\ndependencies: []\n---\n{value}")


def deadline_tool(path, real, root, name):
    # Test-only child process with a grandchild that would otherwise outlive
    # its parent and leave a late-write witness after the timeout.
    active, pid, late = (root / (name + suffix) for suffix in (".delay", ".pid", ".late"))
    operation = {"fetch": "fetch", "validator": "ModulesVerbose"}[name]
    path.write_text(f"""#!{sys.executable}
import os, sys, time
from pathlib import Path
if {operation!r} in sys.argv[1:] and Path({str(active)!r}).is_file():
    print("CREDENTIAL-CANARY CONTENT-CANARY", file=sys.stderr, flush=True)
    child = os.fork()
    if child == 0:
        time.sleep(30)
        Path({str(late)!r}).write_text("late")
        os._exit(0)
    Path({str(pid)!r}).write_text({operation!r} + " " + str(os.getpid()) + " " + str(child) + "\\n")
    os.waitpid(child, 0)
os.execv({str(real)!r}, [{str(real)!r}, *sys.argv[1:]])
""")
    path.chmod(0o500)
    return active, pid, late


def test(root):
    bootstrap, seeds, repos, works, origins, initial = initialize(root)
    runtime, state, records = root / "run", root / "state", root / "records"
    (runtime / "curriculum").mkdir(parents=True)
    state.mkdir(mode=0o700)
    records.mkdir()
    (records / "sentinel").write_text("unchanged")
    cadence = 5
    policy_bin = root / "bin"
    policy_bin.mkdir()
    (policy_bin / "curriculum-nexus").symlink_to(producer)
    validator_client = deadline_tool(policy_bin / "curriculum", client, root, "validator")
    fetch_git = deadline_tool(policy_bin / "git", git, root, "fetch")
    cfg = {"version": 2, "seed_bundles": str(seeds), "state": str(state), "runtime": str(runtime), "records": str(records),
           "bootstrap": str(bootstrap), "producer": str(policy_bin / "curriculum-nexus"), "client": str(policy_bin / "curriculum"),
           "git": str(policy_bin / "git"), "noop": str(noop), "repositories": repos, "cadence_seconds": cadence,
           "command_timeout_seconds": 8, "refresh_deadline_seconds": 5, "startup_checks": [SELECTION], "closure_checks": [CLOSURE]}
    policy = root / "policy.json"
    policy.write_text(json.dumps(cfg))
    policy.chmod(0o400)
    policy_hash = hashlib.sha256(policy.read_bytes()).hexdigest()
    env = {"XDG_RUNTIME_DIR": str(runtime), "CURRICULUM_CONTEXT_LAYOUT": "2",
           "CURRICULUM_CONTEXT_REFRESH_PROGRAM": str(hook), "CURRICULUM_TRACKING_CONFIG": str(policy),
           "CURRICULUM_ROLES_FILE": str(bootstrap / "roles.datom"),
           "CURRICULUM_RECORDS_DIR": str(records)}
    env.update(dict(zip(VARS, (str(state / "current" / k) for k in SURFACES))))
    log = root / "provider.log"
    with log.open("wb") as output:
        live = subprocess.Popen([producer], env=env, stdout=output, stderr=output)
        socket = runtime / "curriculum/curriculum.sock"
        try:
            end = time.monotonic() + 15
            while not socket.is_socket():
                expect(live.poll() is None, log.read_text())
                expect(time.monotonic() < end, "no startup socket: " + log.read_text())
                time.sleep(.02)
            identity = (live.pid, Path(f"/proc/{live.pid}/stat").read_text().rsplit(")",1)[1].split()[19],
                        socket.stat().st_ino, (Path(f"/proc/{live.pid}/exe")).resolve(),
                        hashlib.sha256(policy.read_bytes()).hexdigest())
            def query():
                answer = subprocess.run([client, SELECTION], env=env, capture_output=True, timeout=18,
                                        text=True)
                expect(answer.returncode == 0 and answer.stdout.startswith("StartupComposed."),
                       answer.stderr + log.read_text())
                return answer.stdout
            def observe(answer, values, pins):
                expect(all(v in answer for v in values), f"wrong body: {values}")
                expect(all(pin in answer for pin in pins), f"mixed/missing pins: {pins}")
            def push(i, branch=None):
                run(works[i], "push", "-q", origins[i].as_uri(),
                    "HEAD:refs/heads/" + (branch or BRANCHES[i]))

            observe(query(), ("P-BOOT", "M-BOOT", "F-BOOT"), initial)
            first_pointer = os.readlink(state / "current")
            first_clock = (state / "clock.json").read_bytes()
            p = change(works[0], "vision/witness/0.md", "P-NEXT")
            m = change(works[1], "knowledge/witness/0.md", "M-NEXT")
            f = change(works[2], "state/witness/0.md", "F-NEXT")
            push(0, "main")
            push(1)
            push(2)
            observe(query(), ("P-BOOT", "M-BOOT", "F-BOOT"), initial)
            expect((state / "clock.json").read_bytes() == first_clock, "not-due request attempted network")
            wait_due(state, cadence)
            observe(query(), ("P-BOOT", "M-NEXT", "F-NEXT"), (initial[0], m, f))
            expect(p not in query(), "read unconfigured branch")
            push(0)
            good_pointer = os.readlink(state / "current")
            good_manifest = (state / "current/cohort.json").read_bytes()
            seed = seeds / "psyche.bundle"
            seed_bytes = seed.read_bytes()
            for damage in ("missing", "digest-mismatch"):
                if damage == "missing":
                    seed.unlink()
                else:
                    seed.write_bytes(seed_bytes + b" CONTENT-CANARY")
                wait_due(state, cadence)
                observe(query(), ("P-BOOT", "M-NEXT", "F-NEXT"), (initial[0], m, f))
                expect(os.readlink(state / "current") == good_pointer
                       and (state / "current/cohort.json").read_bytes() == good_manifest
                       and "repository=psyche phase=seed elapsed_ms=" in log.read_text()
                       and f"result={damage}" in log.read_text(), f"seed {damage} was not isolated")
            seed.write_bytes(seed_bytes)
            wait_due(state, cadence)
            with concurrent.futures.ThreadPoolExecutor(8) as pool:
                answers = list(pool.map(lambda _: query(), range(8)))
            for answer in answers:
                observe(answer, ("P-NEXT", "M-NEXT", "F-NEXT"), (p, m, f))
            second_pointer = os.readlink(state / "current")
            seed.unlink()
            expect((state / "current/bundles/psyche.bundle").is_file(),
                   "accepted bundle not bound to new cohort")
            expect((state / first_pointer).is_dir() and first_pointer != second_pointer,
                   "previous cohort missing")

            # This branch commit is structurally readable but omits a declared
            # file. Exact bca reports it rather than failing registry admission.
            malformed = commit(works[0], "vision/optional/0.md")
            push(0)
            wait_due(state, cadence)
            observe(query(), ("P-NEXT", "M-NEXT", "F-NEXT"), (p, m, f))
            expect(os.readlink(state / "current") == second_pointer and
                   "result=new-declaration-reports" in log.read_text(), log.read_text())
            throttle = (state / "clock.json").read_bytes()
            observe(query(), ("P-NEXT", "M-NEXT", "F-NEXT"), (p, m, f))
            expect((state / "clock.json").read_bytes() == throttle, "retry after failure was not throttled")

            repaired = change(works[0], "vision/optional/0.md", "P-RESTORED")
            repaired = change(works[0], "vision/witness/0.md", "P-RECOVERED")
            push(0)
            hidden = origins[2].with_suffix(".outage")
            origins[2].rename(hidden)
            wait_due(state, cadence)
            observe(query(), ("P-NEXT", "M-NEXT", "F-NEXT"), (p, m, f))
            expect(os.readlink(state / "current") == second_pointer and
                   "repository=field phase=discover elapsed_ms=" in log.read_text(), log.read_text())
            hidden.rename(origins[2])
            wait_due(state, cadence)
            observe(query(), ("P-RECOVERED", "M-NEXT", "F-NEXT"), (repaired, m, f))

            third_pointer = os.readlink(state / "current")
            next_p = change(works[0], "vision/witness/0.md", "P-AFTER-DEADLINE")
            push(0)
            for name, (active, pid_path, late) in (("fetch", fetch_git), ("validator", validator_client)):
                active.touch()
                wait_due(state, cadence)
                then = time.monotonic()
                observe(query(), ("P-RECOVERED", "M-NEXT", "F-NEXT"), (repaired, m, f))
                elapsed = time.monotonic() - then
                active.unlink()
                expect(3.0 < elapsed < 7, f"{name} total deadline was not enforced: {elapsed}")
                expect(os.readlink(state / "current") == third_pointer and not late.exists()
                       and not list(state.glob(".stage-*")),
                       f"{name} wrote after failure or left staging")
                op, pgid, grandchild = pid_path.read_text().split()
                expect(op == {"fetch": "fetch", "validator": "ModulesVerbose"}[name],
                       f"timeout did not exercise {name} proper")
                for pid in (pgid, grandchild):
                    procstat = Path(f"/proc/{pid}/stat")
                    try:
                        running = procstat.read_text().rsplit(")", 1)[1].split()[0] != "Z"
                    except FileNotFoundError:
                        running = False
                    expect(not running, f"surviving {name} child {pid}")
                for procstat in Path("/proc").glob("[0-9]*/stat"):
                    try:
                        fields = procstat.read_text().rsplit(")", 1)[1].split()
                        expect(fields[2] != pgid or fields[0] == "Z",
                               f"running descendant in {name} process group {pgid}: {procstat}")
                    except (FileNotFoundError, ProcessLookupError, PermissionError):
                        continue
                print(f"{op} total deadline {elapsed:.3f}s; child process group cleared; no publication")
            wait_due(state, cadence)
            observe(query(), ("P-AFTER-DEADLINE", "M-NEXT", "F-NEXT"), (next_p, m, f))

            final_pointer = os.readlink(state / "current")
            run(works[0], "push", "--force", "-q", origins[0].as_uri(),
                initial[0] + ":refs/heads/" + BRANCHES[0])
            wait_due(state, cadence)
            observe(query(), ("P-AFTER-DEADLINE", "M-NEXT", "F-NEXT"), (next_p, m, f))
            expect(os.readlink(state / "current") == final_pointer and
                   "repository=psyche phase=ancestry result=not-descendant" in log.read_text(),
                   "non-fast-forward moved trusted refs")
            diagnostics = log.read_text()
            expect("CREDENTIAL-CANARY" not in diagnostics and "CONTENT-CANARY" not in diagnostics
                   and "file://" not in diagnostics and "vision:optional" not in diagnostics,
                   "diagnostic leaked command stderr, URL or source content")
            print("missing/corrupt seed refused with last good; multiple accepted updates used cohort bundles; "
                  "non-fast-forward refused; diagnostics do not print injected secrets or source")
            later = (live.pid, Path(f"/proc/{live.pid}/stat").read_text().rsplit(")",1)[1].split()[19],
                     socket.stat().st_ino, (Path(f"/proc/{live.pid}/exe")).resolve(),
                     hashlib.sha256(policy.read_bytes()).hexdigest())
            expect(later == identity and policy_hash == later[-1], "producer identity/config changed")
            expect((records / "sentinel").read_text() == "unchanged"
                   and len(list(records.iterdir())) == 1, "records changed")
            direct = subprocess.run([hook], env=env, capture_output=True, timeout=5, text=True)
            expect(direct.returncode != 0 and "parent is not" in direct.stderr,
                   "nonproducer publication authority")
            # Replacing a supposedly immutable declaration must fail closed.
            other = root / "other.json"
            other.write_text(json.dumps(dict(cfg, cadence_seconds=6)))
            other.chmod(0o400)
            other.replace(policy)
            declined = subprocess.run([client, SELECTION], env=env, capture_output=True, timeout=8,
                                      text=True)
            expect(declined.returncode != 0 and "configuration drift" in log.read_text(),
                   "state rebound under different config")
            print(f"same PID/birth/socket inode and executable: {identity[:4]}")
            print(f"configured branches, cadence, fenced writer, atomic three-origin replies; "
                  f"bootstrap {initial}; malformed {malformed} refused; recovered {repaired}; "
                  "outage retained last good; config drift refused; records untouched")
        finally:
            if live.poll() is None:
                live.terminate()
                live.wait(timeout=8)
            print(log.read_text())


with tempfile.TemporaryDirectory(prefix="ct-", dir="/tmp") as fixture:
    test(Path(fixture))
