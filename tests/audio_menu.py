"""Exercise direct MP3 selection and batch shortcuts without network requests."""
import json
import os
from pathlib import Path
import subprocess
import tempfile

app = Path("target/release/ReelFetch-terminal").resolve()
with tempfile.TemporaryDirectory() as tmp:
    import shutil, pathlib
    app = pathlib.Path(shutil.copy2(app, tmp))
    tool = Path(tmp) / "yt-dlp"
    tool.write_text("""#!/usr/bin/env python3
import sys, json
if '--version' in sys.argv:
    print('2026.12.12')
else:
    with open('calls', 'a') as f:
        print(json.dumps(sys.argv), file=f)
""")
    tool.chmod(0o755)
    modes = [('7','0'), ('B','320K'), ('n','192K'), ('M','128K'),
             ('320','320K'), ('192','192K'), ('128','128K')]
    url = 'https://example.org/watch?v=test'
    inputs = '7\n   \n0\n1\n\n0\n6\n0\n8\n0\na\n0\na\n7\n\n0\n'
    inputs += ''.join(f'{k}\n{url}\n' for k, _ in modes)
    inputs += ''.join(f'a\n{k}\n{url}\n\n' for k, _ in modes)
    result = subprocess.run([app], cwd=tmp, text=True, input=inputs+'q\n',
                            capture_output=True, check=True, timeout=25,
                            env=dict(os.environ, YT_DLP=str(tool), XDG_CONFIG_HOME=tmp, NO_COLOR='1'))
    assert result.stdout.count('URL   Right-click or Ctrl+V to paste   [Esc] Back') == len(modes) + 4
    assert result.stderr.count('No URL entered') == 3, result.stderr
    assert 'ERROR' not in result.stderr, result.stderr
    assert 'MP3   [1]' not in result.stdout
    calls = [json.loads(line) for line in (Path(tmp)/'calls').read_text().splitlines()]
    assert len(calls)==2*len(modes), result.stderr
    for args, (_, expected) in zip(calls, modes*2):
        assert args[args.index('--audio-format')+1]=='mp3'
        assert args[args.index('--audio-quality')+1]==expected
        assert args[-1]==url
print("Direct MP3 and batch choices passed")
