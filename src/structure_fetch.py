"""Bounded public structure downloads using only Python's standard library."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import ssl
import sys
import tempfile
import urllib.error
import urllib.parse
import urllib.request

MAX_MODEL = 64 * 1024 * 1024
MAX_META = 1024 * 1024
BASE_ACCESSION = r"(?:[OPQ][0-9][A-Z0-9]{3}[0-9]|[A-NR-Z][0-9](?:[A-Z][A-Z0-9]{2}[0-9]){1,2})"

ACCESSION = BASE_ACCESSION + r"(?:-[1-9][0-9]*)?"

def identifier(raw):
    value = raw.strip().upper()
    if re.fullmatch(r"[1-9][A-Z0-9]{3}", value):
        return "rcsb", value, None
    if re.fullmatch(ACCESSION, value):
        return "alphafold", value, None
    match = re.fullmatch(r"AF-(" + ACCESSION + r")-F([1-9][0-9]{0,4})", value)
    if match:
        return "alphafold", match[1], value
    raise ValueError("Use an RCSB ID (1UBQ), UniProt accession (P69905), or exact AlphaFold entry (AF-P69905-F1)")


def trusted_url(url):
    parsed = urllib.parse.urlsplit(url)
    if (parsed.scheme != "https" or parsed.hostname not in ("files.rcsb.org", "alphafold.ebi.ac.uk")
        or parsed.username or parsed.password or parsed.port not in (None, 443)):
        raise ValueError("Structure service returned an unexpected download URL")
    return url


class Redirects(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, request, fp, code, message, headers, url):
        return super().redirect_request(request, fp, code, message, headers, trusted_url(url))


def opener():
    context = ssl.create_default_context()
    # Framework Python on macOS can lack its optional certificate symlink.
    # Add Apple's maintained system bundle; certificate verification stays on.
    if sys.platform == "darwin" and not os.environ.get("SSL_CERT_FILE") and Path("/etc/ssl/cert.pem").is_file():
        context.load_verify_locations(cafile="/etc/ssl/cert.pem")
    return urllib.request.build_opener(Redirects(), urllib.request.HTTPSHandler(context=context))


def response(url, open_url):
    request = urllib.request.Request(trusted_url(url), headers={"User-Agent": "ProteinView/0.8.15"})
    return open_url(request, timeout=30)


def read_bounded(stream, limit):
    length = stream.headers.get("Content-Length")
    if length and int(length) > limit:
        raise ValueError("Structure service response exceeds the size limit")
    data = stream.read(limit + 1)
    if len(data) > limit:
        raise ValueError("Structure service response exceeds the size limit")
    return data


def model_metadata(accession, entry, open_url):
    with response("https://alphafold.ebi.ac.uk/api/prediction/" + accession, open_url) as stream:
        data = json.loads(read_bounded(stream, MAX_META))
    if not isinstance(data, list) or not data or not all(isinstance(m, dict) for m in data):
        raise ValueError("No AlphaFold DB prediction was found")
    if entry:
        data = [m for m in data if (m.get("entryId") or m.get("modelEntityId")) == entry]
        if not data:
            raise ValueError("No AlphaFold DB prediction was found for " + entry)
    else:
        # The API includes alternative isoforms: a bare accession selects its
        # own canonical sequence, while genuine multi-fragment entries remain explicit.
        matching = [m for m in data if m.get("uniprotAccession") == accession]
        if matching:
            data = matching
    if len(data) != 1:
        names = ", ".join(str(m.get("entryId") or m.get("modelEntityId")) for m in data[:8])
        raise ValueError("Select an exact AlphaFold entry with --fetch; available entries: " + names)
    model = data[0]
    url = model.get("cifUrl")
    if not isinstance(url, str) or not url.endswith(".cif"):
        raise ValueError("AlphaFold DB did not supply an mmCIF download")
    trusted_url(url)
    return url, {k: model.get(k) for k in ("entryId", "modelEntityId", "latestVersion", "uniprotAccession", "uniprotStart", "uniprotEnd")}


def valid_cif(data):
    try:
        text = data.decode("utf-8-sig")
    except UnicodeError:
        return False
    first = next((line.strip() for line in text.splitlines() if line.strip() and not line.lstrip().startswith("#")), "")
    return first.lower().startswith("data_") and "_atom_site." in text


def fetch(raw, cache, open_url=None):
    provider, accession, entry = identifier(raw)
    open_url = open_url or opener().open
    if provider == "rcsb":
        url = "https://files.rcsb.org/download/" + accession + ".cif"
        meta = {"entryId": accession}
    else:
        url, meta = model_metadata(accession, entry, open_url)
    cache = Path(cache)
    cache.mkdir(parents=True, exist_ok=True)
    key = provider + "-" + accession + "-" + hashlib.sha256(url.encode()).hexdigest()[:16]
    path = cache / (key + ".cif")
    # An explicit fetch checks the source and refreshes this cached snapshot.
    # Saved views keep a stable, persistent source path, never a deleted temp file.
    temporary = None
    try:
        with response(url, open_url) as stream, tempfile.NamedTemporaryFile(dir=cache, prefix=".fetch-", delete=False) as file:
            temporary = Path(file.name)
            length = stream.headers.get("Content-Length")
            if length and int(length) > MAX_MODEL:
                raise ValueError("Structure exceeds the 64 MiB download limit")
            if "text/html" in stream.headers.get("Content-Type", "").lower():
                raise ValueError("Structure service returned HTML")
            count = 0
            digest = hashlib.sha256()
            while True:
                chunk = stream.read(min(65536, MAX_MODEL + 1 - count))
                if not chunk:
                    break
                count += len(chunk)
                if count > MAX_MODEL:
                    raise ValueError("Structure exceeds the 64 MiB download limit")
                file.write(chunk)
                digest.update(chunk)
            file.flush()
            os.fsync(file.fileno())
        first = None
        atoms = False
        try:
            with temporary.open(encoding="utf-8-sig") as file:
                for line in file:
                    line = line.strip()
                    if first is None and line and not line.startswith("#"):
                        first = line
                    atoms |= line.startswith("_atom_site.")
        except UnicodeError as error:
            raise ValueError("Structure service returned invalid mmCIF text") from error
        if not first or not first.lower().startswith("data_") or not atoms:
            raise ValueError("Structure service returned invalid mmCIF data")
        sha = digest.hexdigest()
        # A content hash keeps previously saved visualizations reproducible even
        # if the archive corrects an entry without changing its public URL.
        path = cache / (key + "-" + sha[:16] + ".cif")
        if path.exists():
            previous = hashlib.sha256()
            with path.open("rb") as old:
                for chunk in iter(lambda:old.read(65536),b""):
                    previous.update(chunk)
            if previous.hexdigest() != sha:
                raise ValueError("Cached structure hash collision")
        temporary.replace(path)
        temporary = None
        return dict(path=str(path.resolve()), provider=provider, accession=accession, url=url, sha256=sha, metadata=meta)
    finally:
        if temporary is not None:
            temporary.unlink(missing_ok=True)


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("identifier")
    parser.add_argument("--cache", required=True, type=Path)
    args = parser.parse_args(argv)
    try:
        print(json.dumps(fetch(args.identifier, args.cache)))
    except (ValueError, OSError, urllib.error.URLError) as error:
        print("Structure download failed: " + str(error), file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
