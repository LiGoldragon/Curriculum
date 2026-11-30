# A private tracking Curriculum

This package adds a refresh program, not a daemon or wire variant. Pair it
with the unchanged bca2fe9 executable and its own companion CLI. The pinned
Nexus's single OperationActor awaits an entire call, including refresh,
registry reads and response construction. No timer, second provider or
other process may write this endpoint's private state. The hook additionally
checks the exact parent executable and the single live parent PID/birth.

An immutable JSON declaration supplies the three named Git repository/branch
pairs and their trusted bootstrap commits, records scope, executables, cadence
and both per-command and total refresh deadlines (the latter is below
Flow's 30-second wire wait). It also supplies the startup requests and exact
ordered closure checks that protect site declarations. A positive closure
change requires new approval/configuration and separate state, not a manual
edit to a running state directory. Roles come from the trusted bootstrap and
are not automatically changed by content refresh.

Bootstrap is validated without network. The version-2 declaration pins
a SHA-256 for each immutable Git bundle containing the approved bootstrap
history and the one matching refs/heads/observed ref. Build these inputs
off the request path. Check full Git object integrity, and check that an
archive of each bundled ref equals the corresponding sealed source tree.
Never preseed a revision the cohort has not already accepted.

On a due request, read only the explicitly declared refs, without ambient
Git configuration. For a changed ref, import the checksum-pinned bundle
into a fresh, disposable bare repository and negotiate from the last good
revision. The fetched SHA must equal the observed ref and descend from
last good. The same producer and CLI validate the staged registry and
all protected startup requests on an independent scratch socket. New
declaration reports or changed protected closures refuse admission. A
missing/corrupt bundle cannot trigger an online cold fetch or invalidate
readable last-good module text. Neither path writes a workspace or records.

Only after acceptance, create replacement bundles bound to the accepted
cohort manifest; a fetch never modifies a trusted ref or prior cache.
One rename publishes all three complete read-only roots and their bundle
bindings. The previous complete cohort is not removed. The pointer and content manifest
are checked before each operation; unexpected state/config drift is a refusal,
not an invitation to fetch or repair. Fetch/validation failure returns success
to the caller only after verifying old state; its previous content is served.
Both successes and failures are rate limited, using the monotonic clock scoped
to the current boot. A due request waits for bounded child commands; a not-due
request does no network I/O. Previous cohorts are retained for operator
forensics; monitor disk usage before enabling a long-running seat. Compare the
warm-up and rollback endpoints in the deployment packet before changing any
selector. A same-UID adversary with arbitrary writes or privilege is outside
this integrity model.

Deploy this only under its own service, runtime directory and state directory.
Its records should be read-only. The existing sealed service is the rollback
target. Never operate this helper against a live workspace or a shared producer
root, or call the helper as a standalone publication command.


Timeouts and Git exit reports carry repository, phase, elapsed time and
the effective budget, not argv, network credentials, tool stderr or source
text. New deployments need a fresh state root because version 2 binds the
bundle layout and the bootstrap's digests; use the old endpoint for rollback.
