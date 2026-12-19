"""Prepare, validate and push a signed RustBuddy release."""

import os
from pathlib import Path
import re
import subprocess
import sys
import tomllib


MANIFEST = Path("Cargo.toml")
LOCK = Path("Cargo.lock")
NUMBER = r"(?:0|[1-9][0-9]*)"


def git(*args):
    return subprocess.check_output(["git", *args], text=True).strip()


def checkout():
    branch = git("branch", "--show-current")
    if not branch:
        raise ValueError("Check out a branch before releasing.")
    destinations = git("remote", "get-url", "--push", "--all", "origin").splitlines()
    if not destinations:
        raise ValueError("Configure a push destination for origin.")
    return branch, git("rev-parse", "HEAD"), destinations


def version_parts(version):
    if not re.fullmatch(rf"{NUMBER}\.{NUMBER}\.{NUMBER}", version):
        raise ValueError("Enter a stable version such as v1.2.3 or 1.2.3.")
    major, minor, patch = map(int, version.split("."))
    if major > 255 or minor > 255 or patch > 65535:
        raise ValueError("MSI versions are limited to 255.255.65535.")
    return major, minor, patch


def updated_files(original, current, version):
    # Preserve comments, line endings and all locked dependency versions.
    # Cargo's locked checks below validate the result before the commit.
    updated = {}
    for path, section in [
        (MANIFEST, r"^\[package\]\r?\n"),
        (LOCK, r'^\[\[package\]\]\r?\nname = "rustbuddy"\r?\n'),
    ]:
        source = original[path].decode("utf-8")
        pattern = rf'({section}(?:(?!\[)[^\n]*\n)*?version[ \t]*=[ \t]*"){re.escape(current)}"'
        text, count = re.subn(pattern, rf'\g<1>{version}"', source, flags=re.MULTILINE)
        if count != 1:
            raise ValueError(f"Expected one RustBuddy version {current} in {path}.")
        updated[path] = text.encode("utf-8")
    return updated


def check_tag(tag, destinations):
    if git("tag", "--list", tag):
        raise ValueError(f"Tag {tag} already exists locally.")
    for url in destinations:
        result = subprocess.run(
            ["git", "ls-remote", "--exit-code", "--refs", "--tags", "--", url, f"refs/tags/{tag}"],
            stdout=subprocess.DEVNULL,
        )
        if result.returncode == 0:
            raise ValueError(f"Tag {tag} already exists on origin.")
        if result.returncode != 2:
            raise ValueError("Could not check tags on origin.")


def release():
    if git("status", "--porcelain", "--untracked-files=all"):
        raise ValueError("Commit or stash all changes before releasing.")
    branch, head, destinations = checkout()
    original = {path: path.read_bytes() for path in (MANIFEST, LOCK)}
    current = tomllib.loads(original[MANIFEST].decode("utf-8"))["package"]["version"]
    value = input(f"New release tag to push to origin/{branch} (current v{current}): ").strip()
    if not value:
        raise EOFError
    version = value.removeprefix("v")
    if version_parts(version) <= version_parts(current):
        raise ValueError(f"The release must be newer than v{current}.")
    tag = f"v{version}"
    updated = updated_files(original, current, version)
    check_tag(tag, destinations)
    if checkout() != (branch, head, destinations) or git("status", "--porcelain"):
        raise ValueError("The checkout or origin changed while choosing the tag.")

    subject = f"chore: Release RustBuddy {tag}"
    try:
        for path, data in updated.items():
            path.write_bytes(data)
        subprocess.run(["task", "check"], check=True)
        subprocess.run(["cargo", "xtask", "check-tag", tag], check=True)
        subprocess.run(["task", "bundle"], check=True)
        check_tag(tag, destinations)
        if (
            checkout() != (branch, head, destinations)
            or git("diff", "--cached", "--name-only")
            or git("ls-files", "--others", "--exclude-standard")
            or set(git("diff", "--name-only").splitlines()) != {str(p) for p in updated}
            or any(path.read_bytes() != data for path, data in updated.items())
        ):
            raise ValueError("The checkout or origin changed during validation.")
        subprocess.run(
            ["git", "commit", "-S", "--only", "-m", subject, "--", MANIFEST, LOCK], check=True
        )
    except (OSError, ValueError, subprocess.CalledProcessError, KeyboardInterrupt):
        if git("rev-parse", "HEAD") == head:
            for path, data in updated.items():
                if path.is_file() and path.read_bytes() == data:
                    path.write_bytes(original[path])
        raise

    commit = git("rev-parse", "HEAD")
    tag_ref = f"refs/tags/{tag}"
    try:
        subprocess.run(["git", "tag", "-s", tag, "-m", subject, commit], check=True)
        subprocess.run(
            ["git", "push", "--atomic", "--no-follow-tags", "origin",
             f"{commit}:refs/heads/{branch}", f"{tag_ref}:{tag_ref}"],
            check=True,
        )
    except (OSError, subprocess.CalledProcessError, KeyboardInterrupt):
        print(f"Release commit {commit} is saved locally. Check {tag} and origin before retrying.", file=sys.stderr)
        raise
    print(f"Pushed {branch} and {tag} to origin.")


if __name__ == "__main__":
    os.chdir(Path(__file__).resolve().parents[1])
    try:
        release()
    except (EOFError, KeyboardInterrupt):
        sys.exit("Release cancelled.")
    except (OSError, ValueError, subprocess.CalledProcessError) as error:
        sys.exit(f"Release stopped. {error}")
