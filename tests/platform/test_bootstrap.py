"""Exercise the bootstrap with no Python/Cargo commands on PATH or network."""
import hashlib
import importlib.util
import os
from pathlib import Path
import shlex
import shutil
import subprocess
import sys
import tempfile
import tomllib
import unittest

ROOT=Path(__file__).resolve().parents[2]

class BootstrapTests(unittest.TestCase):
    def run_bootstrap(self, corrupt=False, bundled=False, corrupt_native=False):
        with tempfile.TemporaryDirectory(prefix='trajcli bootstrap ') as folder:
            root=Path(folder);checkout=root/'checkout';checkout.mkdir();(checkout/'scripts').mkdir()
            shutil.copyfile(ROOT/'install.sh',checkout/'install.sh')
            (checkout/'Cargo.toml').write_text('[package]\nversion="0.8.16"\n')
            (checkout/'scripts/install.py').write_text('import json, pathlib, sys; pathlib.Path(sys.argv[sys.argv.index("--prefix")+1],"arguments.json").write_text(json.dumps(sys.argv[1:]))')
            prefix=root/'prefix with spaces';uv=prefix/'lib/trajcli-runtime/uv';uv.mkdir(parents=True)
            interpreter=shlex.quote(sys.executable)
            fake=uv/'uv';fake.write_text('#!/bin/sh\nif [ "$2" = find ]; then printf "%s\\n" '+interpreter+'; fi\n');fake.chmod(0o755)
            tools=root/'tools';tools.mkdir()
            for name in ('sh','mktemp','rm','mkdir','dirname','cp'):
                (tools/name).symlink_to(shutil.which(name))
            uname=tools/'uname';uname.write_text('#!/bin/sh\ncase "$1" in -s) echo Linux ;; -m) echo x86_64 ;; esac\n');uname.chmod(0o755)
            digest='0'*64 if corrupt else hashlib.sha256(b'fixture binary').hexdigest()
            native_digest='0'*64 if corrupt_native else hashlib.sha256(b'fixture native library').hexdigest()
            if bundled:
                (checkout/'bin').mkdir()
                (checkout/'bin/trajcli-x86_64-unknown-linux-gnu').write_bytes(b'fixture binary')
                (checkout/'bin/SHA256SUMS').write_text(digest+'  trajcli-x86_64-unknown-linux-gnu\n'+native_digest+'  libtrajcli_native.so\n')
                (checkout/'bin/libtrajcli_native.so').write_bytes(b'fixture native library')
            version=tomllib.loads((ROOT/'Cargo.toml').read_text())['package']['version']
            release=f'https://github.com/cyril-schroeder-ox/TrajCLI/releases/download/v{version}'
            native_asset='libtrajcli_native-x86_64-unknown-linux-gnu.so'
            curl=tools/'curl';curl.write_text('#!/bin/sh\nurl=\nwhile [ "$1" != -o ]; do case "$1" in https://*) url=$1 ;; esac; shift; done\ncase "$url" in '+shlex.quote(release+'/SHA256SUMS')+') printf "%s  %s\\n%s  %s\\n" '+shlex.quote(digest)+' trajcli-x86_64-unknown-linux-gnu '+shlex.quote(native_digest)+' '+native_asset+' > "$2" ;; '+shlex.quote(release+'/'+native_asset)+') printf "fixture native library" > "$2" ;; '+shlex.quote(release+'/trajcli-x86_64-unknown-linux-gnu')+') printf "fixture binary" > "$2" ;; *) echo Unexpected release request >&2; exit 97 ;; esac\n');curl.chmod(0o755)
            if bundled:curl.write_text('#!/bin/sh\necho Unexpected GitHub request >&2\nexit 97\n')
            env=dict(os.environ,PATH=str(tools),HOME=str(root))
            self.assertIsNone(shutil.which('python3',path=str(tools)))
            self.assertIsNone(shutil.which('cargo',path=str(tools)))
            result=subprocess.run(['/bin/sh',str(checkout/'install.sh'),'--prefix',str(prefix),'--minimal','--no-path-update','--no-short-name'],env=env,capture_output=True,text=True,errors="replace")
            if corrupt or corrupt_native:
                self.assertNotEqual(result.returncode,0)
                self.assertIn('checksum verification failed',result.stderr)
                self.assertFalse((prefix/'arguments.json').exists())
            else:
                self.assertEqual(result.returncode,0,result.stderr)
                import json
                args=json.loads((prefix/'arguments.json').read_text())
                self.assertIn('--binary',args)
                self.assertIn('--no-path-update',args)
                self.assertIn('--no-short-name',args)
                self.assertNotIn('--with-trajectories',args)
                self.assertEqual(args[args.index('--python')+1],sys.executable)

    def test_private_python_and_prebuilt_without_system_python_or_rust(self):
        self.run_bootstrap()

    def test_private_repository_bundle_needs_no_github_credentials_or_download(self):
        self.run_bootstrap(bundled=True)

    def test_corrupt_release_is_rejected_before_installation(self):
        self.run_bootstrap(corrupt=True)

    def test_corrupt_native_release_is_rejected_before_installation(self):
        self.run_bootstrap(corrupt_native=True)

    def test_installed_launcher_keeps_interpreter_and_quotes_spaces(self):
        sys.path.insert(0,str(ROOT/'scripts'))
        spec=importlib.util.spec_from_file_location('bootstrap_installer',ROOT/'scripts/install.py')
        install=importlib.util.module_from_spec(spec);spec.loader.exec_module(install)
        with tempfile.TemporaryDirectory(prefix='trajcli launcher ') as folder:
            root=Path(folder);source=root/'source.py';source.write_text('import sys; print(sys.argv[1])')
            command=root/'command with spaces';install.copy_python_command(source,command,sys.executable)
            value='literal $() and `quotes` ; / path'
            result=subprocess.run([str(command),value],env=dict(os.environ,PATH='/nonexistent'),capture_output=True,text=True,check=True)
            self.assertEqual(result.stdout.strip(),value)

if __name__=='__main__':unittest.main()
