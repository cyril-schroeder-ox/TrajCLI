#!/usr/bin/env python3
"""Bundle a committed source tree and prebuilt executable for account-local setup."""
import argparse
import hashlib
import io
import json
from pathlib import Path
import subprocess
import tarfile

ROOT=Path(__file__).resolve().parents[1]

def package(binary,target,output):
    revision=subprocess.check_output(['git','rev-parse','HEAD'],cwd=ROOT,text=True).strip()
    # Keep package metadata and its bootstrap at one committed revision.
    if subprocess.check_output(['git','status','--porcelain','--untracked-files=no'],cwd=ROOT,text=True).strip():
        raise SystemExit('Commit source changes before packaging an installer.')
    import tomllib
    version=tomllib.loads((ROOT/'Cargo.toml').read_text())['package']['version']
    prefix=f'TrajCLI-{version}-{target}'
    output=Path(output);output.mkdir(parents=True,exist_ok=True)
    path=output/(prefix+'.tar.gz')
    binary=Path(binary);digest=hashlib.sha256(binary.read_bytes()).hexdigest()
    native_name='libtrajcli_native.dylib' if 'apple' in target else 'libtrajcli_native.so'
    native=binary.parent/native_name
    if not native.is_file(): raise SystemExit('Build the native library beside the release binary before packaging.')
    native_digest=hashlib.sha256(native.read_bytes()).hexdigest()
    asset='trajcli-'+target
    source=subprocess.check_output(['git','archive','--format=tar','HEAD'],cwd=ROOT)
    with tarfile.open(fileobj=io.BytesIO(source)) as repo,tarfile.open(path,'w:gz') as archive:
        for member in repo:
            # Runtime/source assets stay bundled; gallery media remain online.
            if member.name.startswith('assets/') and not member.name.startswith(('assets/fonts/','assets/colours/')) and member.name not in ('assets/header.txt','assets/trajcli-wordmark.svg','assets/guide-reference.json','assets/molecule-names.json'):
                continue
            member.name=prefix+'/'+member.name
            archive.addfile(member,repo.extractfile(member) if member.isfile() else None)
        archive.add(binary,arcname=prefix+'/bin/'+asset,recursive=False)
        if native_digest:
            archive.add(native,arcname=prefix+'/bin/'+native_name,recursive=False)
        for name,data in {
            'bin/SHA256SUMS':(digest+'  '+asset+'\n'+(native_digest+'  '+native_name+'\n' if native_digest else '')).encode(),
            'INSTALLER.json':(json.dumps(dict(version=version,source_revision=revision,target=target,binary_sha256=digest,native_library_sha256=native_digest),indent=2)+'\n').encode(),
        }.items():
            member=tarfile.TarInfo(prefix+'/'+name);member.size=len(data);member.mode=0o644
            archive.addfile(member,io.BytesIO(data))
    return dict(file=str(path),sha256=hashlib.sha256(path.read_bytes()).hexdigest(),bytes=path.stat().st_size,source_revision=revision)

def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--binary',type=Path,required=True)
    parser.add_argument('--target',choices=('aarch64-apple-darwin','x86_64-unknown-linux-gnu'),required=True)
    parser.add_argument('--output',type=Path,required=True)
    args=parser.parse_args()
    print(json.dumps(package(args.binary,args.target,args.output)))

if __name__=='__main__':main()
