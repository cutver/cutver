#!/bin/sh
# S2 — the lock/manifest agreement gate (`odd/tasks/ecosystem-gates.md` T2, spec S2).
#
# Why this is a shell script and not a test in `tests/`: an outdated `Cargo.lock` kills every
# `cargo ... --locked` invocation *while resolving the graph*, so the gate has to run before the
# first one of them, and a gate that runs through cargo cannot do that. This file owns the only copy
# of the comparison; `tests/lock_agreement_gate.rs` proves it goes red on a moved version, on a
# missing member and on a header carrying a trailing comment, and pins where it runs.
#
# What it checks: every workspace member (the root package included) whose manifest declares a
# `[package]` must have a matching, source-less `[[package]]` entry in `Cargo.lock` at the same
# version. A member that inherits `version.workspace = true` is compared against the root's
# `[workspace.package] version`. That is the incident the spec was written for — `chore(engine): move
# cutver-core to 0.4.0` moved both manifests and not the lock, and the pipeline answered with `cannot
# update the lock file … because --locked was passed` instead of naming the package.
#
# What it does not check, stated so it is not mistaken for coverage:
#   - a dependency requirement tightened within what the lock already satisfies (`semver = "1"` →
#     `"1.2"` against a locked 1.1);
#   - a lock entry left behind for a package no manifest here declares: telling that apart from a path
#     dependency outside the workspace needs the resolved graph, and this gate reads files;
#   - a `members` entry written as a glob (`crates/*`): it is not expanded, and the gate fails closed
#     naming the manifest it could not find rather than expanding against the caller's directory;
#   - checksums.
# Those still surface at the first `--locked` command, which is where they belong; this gate exists
# for the drift that would otherwise arrive there without a name.
#
# Usage: sh scripts/lock-agreement.sh [repository-root]
# Exit 0 means agreement; exit 1 names every package that disagrees.

set -u
# No globbing: a `members` entry may legally be written as `crates/*`, and an unquoted expansion of
# the member list would expand it against the caller's working directory and name a package from
# somewhere else entirely. With this set, such an entry fails closed at the check below.
set -f

ROOT=${1:-}
if [ -z "$ROOT" ]; then
	ROOT=$(cd "$(dirname "$0")/.." && pwd) || {
		printf 'lock-agreement: cannot locate the repository root\n' >&2
		exit 1
	}
else
	# Normalized through `cd`/`pwd` because a caller may hand in `D:\repo` or `D:/repo`: both work for
	# `[ -f ]`, and neither survives being compared with the `FILENAME` awk reports.
	REQUESTED=$ROOT
	if ! ROOT=$(cd "$REQUESTED" && pwd); then
		printf 'lock-agreement: cannot enter %s\n' "$REQUESTED" >&2
		exit 1
	fi
fi

MANIFEST="$ROOT/Cargo.toml"
LOCK="$ROOT/Cargo.lock"

if [ ! -f "$MANIFEST" ]; then
	printf 'lock-agreement: no %s\n' "$MANIFEST" >&2
	exit 1
fi
if [ ! -f "$LOCK" ]; then
	printf 'lock-agreement: no %s\n' "$LOCK" >&2
	exit 1
fi

# Workspace members, one directory per line. `members = [...]` may wrap across lines, so the list is
# read by scanning quoted strings until the closing bracket instead of by matching the key's line. A
# trailing comment after a table header is legal TOML and is stripped first: leaving it in makes the
# header compare unequal, which silently empties this list and turns the whole gate green.
MEMBERS=$(awk '
	BEGIN { in_workspace = 0; in_list = 0 }
	{
		line = $0
		sub(/\r$/, "", line)
		if (line ~ /^[ \t]*\[/) {
			h = line
			sub(/[ \t]*#.*$/, "", h)
			gsub(/[ \t]/, "", h)
			# `[workspace.dependencies]` is a different table and must not restart the member list.
			in_workspace = (h == "[workspace]")
			if (!in_workspace) in_list = 0
			next
		}
		if (in_workspace && !in_list && line ~ /^[ \t]*members[ \t]*=/) in_list = 1
		if (!in_list) next
		rest = line
		while (match(rest, /"[^"]*"/)) {
			print substr(rest, RSTART + 1, RLENGTH - 2)
			rest = substr(rest, RSTART + RLENGTH)
		}
		if (line ~ /\]/) in_list = 0
	}
' "$MANIFEST") || {
	printf 'lock-agreement: cannot read the workspace member list from %s\n' "$MANIFEST" >&2
	exit 1
}

# The manifests are collected with `set --` rather than into a string, so a repository path
# containing a space reaches `awk` as one argument instead of two.
set -- "$MANIFEST"
for member in $MEMBERS; do
	if [ ! -f "$ROOT/$member/Cargo.toml" ]; then
		printf 'lock-agreement: %s lists `%s`, whose manifest is missing (a glob member is not expanded here)\n' \
			"$MANIFEST" "$member" >&2
		exit 1
	fi
	set -- "$@" "$ROOT/$member/Cargo.toml"
done

# One pass over the manifests and then one over the lock: `want_*` are the declarations, `lock_*` are
# what the lock records. Diagnostics go to stdout because `/dev/stderr` is not portable to every awk
# this gate runs on, and both streams reach the same log.
#
# The lock is identified by *position* — last argument — and never through `-v`, because `-v` expands
# backslash escapes: a caller passing `D:\repo` would arrive as `D:repo`, the comparison against
# `FILENAME` would never match, and the lock would be parsed as one more manifest. That produced
# "every package is missing from the lock" on a Windows path while passing on a POSIX one.
awk '
	function header(text,   out) {
		out = text
		sub(/[ \t]*#.*$/, "", out)
		gsub(/[ \t\r]/, "", out)
		return out
	}
	function value(text,   out) {
		out = text
		sub(/^[^=]*=[ \t]*/, "", out)
		sub(/[ \t]+#.*$/, "", out)
		gsub(/^"|"$/, "", out)
		gsub(/\r$/, "", out)
		return out
	}
	function note(message) {
		if (!problems) print "lock-agreement: Cargo.lock disagrees with the manifests:"
		printf "  - %s\n", message
		problems++
	}
	function flush_locked() {
		if (locked_name != "") {
			lock_version[locked_name] = locked_version
			lock_source[locked_name] = locked_source
		}
		locked_name = ""
		locked_version = ""
		locked_source = 0
	}
	function flush_package() {
		if (pkg_name != "") {
			want_version[pkg_name] = pkg_ver
			want_inherits[pkg_name] = pkg_inherits
			want_manifest[pkg_name] = pkg_file
		}
		pkg_name = ""
		pkg_ver = ""
		pkg_inherits = 0
	}
	BEGIN {
		lock_path = ARGV[ARGC - 1]
		in_package = 0
		in_workspace_package = 0
		ws_version = ""
		problems = 0
	}
	FNR == 1 {
		flush_package()
		is_lock = (FILENAME == lock_path)
		in_package = 0
		in_workspace_package = 0
		pkg_file = FILENAME
	}
	is_lock {
		line = $0
		sub(/\r$/, "", line)
		if (header(line) == "[[package]]") {
			flush_locked()
			next
		}
		if (locked_name == "" && line ~ /^[ \t]*name[ \t]*=/) {
			locked_name = value(line)
			next
		}
		if (locked_version == "" && line ~ /^[ \t]*version[ \t]*=/) {
			locked_version = value(line)
			next
		}
		if (line ~ /^[ \t]*source[ \t]*=/) {
			locked_source = 1
			next
		}
		next
	}
	{
		line = $0
		sub(/\r$/, "", line)
		if (line ~ /^[ \t]*\[/) {
			kind = header(line)
			in_package = (kind == "[package]")
			in_workspace_package = (kind == "[workspace.package]")
			next
		}
		if (in_workspace_package && ws_version == "" && line ~ /^[ \t]*version[ \t]*=/) {
			ws_version = value(line)
			next
		}
		if (!in_package) next
		if (pkg_name == "" && line ~ /^[ \t]*name[ \t]*=/) {
			pkg_name = value(line)
			next
		}
		if (pkg_ver == "" && line ~ /^[ \t]*version\.workspace[ \t]*=[ \t]*true/) {
			pkg_inherits = 1
			next
		}
		if (pkg_ver == "" && line ~ /^[ \t]*version[ \t]*=/) {
			pkg_ver = value(line)
			next
		}
	}
	END {
		flush_package()
		flush_locked()
		for (name in want_version) {
			expected = want_inherits[name] ? ws_version : want_version[name]
			if (expected == "") {
				note(name ": " want_manifest[name] " declares no version this gate can compare (it reads `version` and `version.workspace` with `[workspace.package] version`)")
				continue
			}
			if (!(name in lock_version)) {
				note(name ": " want_manifest[name] " declares it, Cargo.lock has no such package")
				continue
			}
			if (lock_version[name] != expected) {
				note(name ": " want_manifest[name] " declares " expected ", Cargo.lock records " lock_version[name])
				continue
			}
			if (lock_source[name]) {
				note(name ": Cargo.lock resolves it from a source, but " want_manifest[name] " declares it in the workspace")
			}
		}
		if (problems) {
			printf "  -> run `cargo update --workspace` and commit Cargo.lock\n"
			exit 1
		}
		exit 0
	}
' "$@" "$LOCK"
