"""Run from the repository root after reviewing git ls-files and building both EXEs."""
import argparse
import hashlib
import subprocess
import tomllib
from pathlib import Path
from zipfile import ZipFile, ZIP_DEFLATED

args = argparse.ArgumentParser()
args.add_argument('--bin-dir', type=Path, default=Path('target/release'))
args.add_argument('--notice', type=Path, action='append', default=[])
opts = args.parse_args()
version = tomllib.loads(Path('Cargo.toml').read_text())['package']['version']
out = Path('dist')
out.mkdir(exist_ok=True)
files = subprocess.check_output(['git', 'ls-files', '-z']).decode().split('\0')[:-1]
blocked = {'data', 'Downloads', 'tools', 'dist', 'target', '.env'}
for name in files:
    path = Path(name)
    if (path.parts[0] in blocked or path.is_symlink() or path.name.startswith('.env')
            or path.suffix.lower() in {'.exe','.dll','.pfx','.pem','.key','.p12','.zip'}):
        raise ValueError(name)
source = out / f'ReelFetch-{version}-Source.zip'
portable = out / f'ReelFetch-{version}-Windows-x64-Portable.zip'
root = 'ReelFetch/'
with ZipFile(source, 'w', ZIP_DEFLATED, compresslevel=9) as z:
    for name in files:
        z.write(name, root + name)
sysroot = Path(subprocess.check_output(['rustc','--print','sysroot'],text=True).strip())
with ZipFile(portable, 'w', ZIP_DEFLATED, compresslevel=9) as z:
    for folder in ('tools/', 'Downloads/', 'data/'):
        z.writestr(root + folder, b'')
    for name in files:
        if name in ('LICENSE','README.md','THIRD_PARTY_NOTICES.txt') or name.startswith('docs/'):
            z.write(name, root + name)
    for notice in [sysroot/'share/doc/rust/COPYRIGHT-library.html', *opts.notice]:
        z.write(notice, root + 'notices/' + notice.name)
    hashes = []
    for app in ('ReelFetch-terminal.exe','ReelFetch-gui.exe'):
        data = (opts.bin_dir/app).read_bytes()
        if data[:2] != b'MZ':
            raise ValueError(app)
        z.writestr(root + app, data)
        hashes.append(f'{hashlib.sha256(data).hexdigest()}  {app}\n')
    z.writestr(root + 'SHA256SUMS', ''.join(hashes))
for archive in (source, portable):
    with ZipFile(archive) as z:
        if z.testzip() or len(z.namelist()) != len(set(z.namelist())):
            raise ValueError(archive)
    print(hashlib.sha256(archive.read_bytes()).hexdigest(), archive.name)
