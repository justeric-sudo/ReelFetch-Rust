"""Keep single and batch selections across URLs and leave with bare Esc."""
import json, os, pathlib, pty, select, shutil, subprocess, tempfile, time
from pathlib import Path
with tempfile.TemporaryDirectory() as d:
    root = Path(d)
    app = shutil.copy2("target/release/ReelFetch-terminal", root)
    tool = root / "fake"
    tool.write_text("""#!/usr/bin/env python3
import sys,json
if '--version' in sys.argv:
    print('2026.12.12')
else:
    with open('args','a') as f:
        print(json.dumps(sys.argv),file=f)
""")
    tool.chmod(0o755)
    master,slave=pty.openpty()
    p=subprocess.Popen([app],cwd=root,stdin=slave,stdout=slave,stderr=slave,
        env=dict(os.environ,YT_DLP=str(tool),TERM='xterm-256color',NO_COLOR='1'))
    def expect(mark):
        buf=b''
        end=time.monotonic()+10
        while mark not in buf:
            assert time.monotonic()<end and p.poll() is None, (mark,buf[-500:])
            if select.select([master],[],[],.1)[0]:
                buf+=os.read(master,8192)
        return buf
    def send(s):
        os.write(master,s.encode())
    menu=b'Choose [1]'
    back=b'[Esc] Back'
    try:
        expect(menu)
        for key,extra,label in [('L',None,b'MP3 Mono / 96 kbps'),('a','96',b'MP3 Mono / 96 kbps'),('b',None,b'MP3 / 320 kbps'),('6','540',b'Video / 540p'),('8','4',b'OPUS'),('9',None,b'Playlist'),('a','7',b'MP3 / Best available')]:
            send(key+'\n')
            expect(back)
            if extra:
                send(extra+'\r')
                expect(back)
            for i in (1,2):
                send(f'https://example.org/{key}{i}\r')
                if key=='a':
                    assert b'1 queued' in expect(back)
                    send('\r')
                out=expect(back)
                assert menu not in out and label in out and b'NEXT' in out,out
                if key=='a':assert b'0 queued' in out
            send('\x1b')
            expect(menu)
        send('q\n')
        assert p.wait(timeout=4)==0
        args=[json.loads(s) for s in (root/'args').read_text().splitlines()]
        assert len(args)==14
        for a,b in zip(args[::2],args[1::2]):
            assert a[-1][:-1]==b[-1][:-1] and a[-1]!=b[-1]
            for flag in ('-f','--audio-format','--audio-quality','-S'):
                if flag in a: assert a[a.index(flag)+1]==b[b.index(flag)+1]
        assert len(json.loads((root/'data/jobs.json').read_text())['history'])==14
        print('14 requests, 7 selections, batch reset and Esc passed')
    finally:
        if p.poll() is None: p.kill()
        os.close(master)
        os.close(slave)
