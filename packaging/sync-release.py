"""Mirror a published GitHub release to GitCode without rebuilding it (Python 3.11+)."""
import io
import tempfile
import zipfile
from pathlib import Path
import argparse
import hashlib
import json
import os
import re
import subprocess
import time

import requests

GITHUB = "vorvyn/MDZ-Edit"
GITCODE = "gcw_kaRMzLd9/MDZ-Edit"
GH = f"https://api.github.com/repos/{GITHUB}/releases"
GC = f"https://api.gitcode.com/api/v5/repos/{GITCODE}/releases"


def credential(host):
    result = subprocess.run(
        ["git", "credential", "fill"], input=f"protocol=https\nhost={host}\n\n",
        capture_output=True, text=True, check=True,
        env=dict(os.environ, GIT_TERMINAL_PROMPT="0", GCM_INTERACTIVE="never"),
    )
    for line in result.stdout.splitlines():
        if line.startswith("password="):
            return line.partition("=")[2]
    raise RuntimeError(f"No saved Git credential for {host}")


def request(url, headers=None, data=None, method="GET", optional=False):
    # Authentication is only sent to the API, never to a redirected download.
    response = requests.request(method, url, headers=headers, data=data,
                                allow_redirects=headers is None, timeout=(10, 90))
    if optional and response.status_code == 404:
        return None
    if response.status_code not in (200, 201, 204):
        raise RuntimeError(f"{method} failed with HTTP {response.status_code}")
    return response.content


def digest(data):
    return "sha256:" + hashlib.sha256(data).hexdigest()


def tag_commit(host, repo, tag):
    ref = f"refs/tags/{tag}"
    lines = subprocess.check_output(
        ["git", "ls-remote", "--exit-code", f"https://{host}/{repo}.git", ref, ref + "^{}"],
        text=True, env=dict(os.environ, GIT_TERMINAL_PROMPT="0", GCM_INTERACTIVE="never"),
    )
    refs = dict(line.split()[::-1] for line in lines.splitlines())
    return refs.get(ref + "^{}", refs[ref])


def attachments(release, name):
    return [a for a in release["assets"] if a.get("type") == "attach" and a["name"] == name]


def sync_local(root, packages, verify_only):
    portable = next(data for name, data in packages.items() if name.endswith(".zip"))
    with zipfile.ZipFile(io.BytesIO(portable)) as archive:
        exe = archive.read("mdzedit.exe")
    files = {root / "mdzedit.exe": exe}
    files.update({root / "dist" / name: data for name, data in packages.items()})
    if not verify_only:
        (root / "dist").mkdir(exist_ok=True)
        for path, data in files.items():
            if path.is_file() and path.read_bytes() == data:
                continue
            # Replace the EXE first so a running editor blocks us before changing dist.
            with tempfile.NamedTemporaryFile(dir=path.parent, delete=False) as tmp:
                staged = Path(tmp.name)
                tmp.write(data)
            try:
                staged.replace(path)
            except PermissionError:
                raise RuntimeError(f"Close programs using {path.name} and retry") from None
            finally:
                staged.unlink(missing_ok=True)
    for path, data in files.items():
        if not path.is_file() or path.read_bytes() != data:
            raise RuntimeError(f"Local file differs from GitHub: {path.name}")
        print("Local", path.name, digest(data), "identical")


def sync_latest(tag, gh, gc, verify_only):
    if json.loads(request(f"{GH}/latest", gh))["tag_name"] != tag:
        return False
    endpoint = f"{GC}/tags/{tag}"
    release = json.loads(request(endpoint, gc))
    if release.get("release_status") != "latest" and not verify_only:
        body = dict(name=release["name"], body=release["body"], release_status="latest")
        request(f"{GC}/{tag}", {**gc, "Content-Type": "application/json"},
                json.dumps(body).encode(), "PATCH")
    latest = json.loads(request(f"{GC}/latest", gc))
    if latest["tag_name"] != tag or latest.get("release_status") != "latest":
        raise RuntimeError("GitCode latest release or page badge differs from GitHub")
    print("Latest stable release on both platforms:", tag)
    return True


def mirror(tag, verify_only):
    if tag_commit("github.com", GITHUB, tag) != tag_commit("gitcode.com", GITCODE, tag):
        raise RuntimeError("Push the same tag to both repositories first")
    gh = {"Authorization": "Bearer " + credential("github.com")}
    gc = {"PRIVATE-TOKEN": credential("gitcode.com")}
    print("Checking GitHub release", tag, flush=True)
    release = json.loads(request(f"{GH}/tags/{tag}", gh))
    if release["tag_name"] != tag or release["draft"]:
        raise RuntimeError("Expected a published GitHub release")

    packages = {}
    for suffix in ("portable.zip", "setup.exe"):
        name = f"MDZ-Edit-{tag[1:]}-win-x64-{suffix}"
        asset = next((a for a in release["assets"] if a["name"] == name), None)
        if not asset or asset["state"] != "uploaded":
            raise RuntimeError(f"Missing GitHub asset: {name}")
        print("Checking GitHub", name, flush=True)
        data = request(f"https://github.com/{GITHUB}/releases/download/{tag}/{name}")
        if len(data) != asset["size"] or digest(data) != asset.get("digest"):
            raise RuntimeError(f"GitHub SHA-256 check failed for {name}")
        packages[name] = data

    endpoint = f"{GC}/tags/{tag}"
    print("Checking GitCode release", tag, flush=True)
    existing = request(endpoint, gc, optional=True)
    if existing is None:
        if verify_only:
            raise RuntimeError("GitCode release is missing")
        body = {key: release[key] for key in ("tag_name", "name", "body", "prerelease")}
        if release["prerelease"]:
            body["release_status"] = "pre"
        request(GC, {**gc, "Content-Type": "application/json"}, json.dumps(body).encode(), "POST")
        existing = request(endpoint, gc)
    target = json.loads(existing)
    missing = []
    for name, data in packages.items():
        matches = attachments(target, name)
        if not matches and not verify_only:
            missing.append(name)
        elif len(matches) != 1 or matches[0].get("digest") != digest(data):
            raise RuntimeError(f"Missing, duplicate or conflicting GitCode asset: {name}")

    for name in missing:
        upload = json.loads(request(f"{GC}/{tag}/upload_url?file_name={name}", gc))
        if not upload["url"].startswith("https://"):
            raise RuntimeError("Expected an HTTPS upload URL")
        request(upload["url"], upload["headers"], packages[name], "PUT")

    for attempt in range(12):
        target = json.loads(request(endpoint, gc))
        if all(len(attachments(target, name)) == 1 for name in packages):
            break
        time.sleep(5)
    else:
        raise RuntimeError("GitCode attachments did not become available")
    for name, data in packages.items():
        asset = attachments(target, name)[0]
        if asset.get("digest") != digest(data) or asset.get("size") != len(data):
            raise RuntimeError(f"GitCode metadata mismatch: {name}")
        print("Checking GitCode", name, flush=True)
        public = request(f"https://gitcode.com/{GITCODE}/releases/download/{tag}/{name}")
        if public != data:
            raise RuntimeError(f"GitCode download differs from GitHub: {name}")
        print(name, digest(public), "identical")

    # Historical releases and previews must not replace the current stable build.
    if not release["prerelease"] and sync_latest(tag, gh, gc, verify_only):
        sync_local(Path(__file__).resolve().parents[1], packages, verify_only)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("tag")
    parser.add_argument("--verify-only", action="store_true")
    args = parser.parse_args()
    if not re.fullmatch(r"v\d+\.\d+\.\d+(?:-[A-Za-z0-9.-]+)?", args.tag):
        parser.error("Expected a release tag such as v0.1.1")
    try:
        mirror(args.tag, args.verify_only)
    except RuntimeError as exc:
        raise SystemExit(str(exc)) from None
    except Exception as exc:
        # Do not print signed upload URLs or API response bodies.
        raise SystemExit(f"Release sync failed ({type(exc).__name__})") from None
