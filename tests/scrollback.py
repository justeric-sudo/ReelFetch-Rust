"""Exercise the interactive Formats screen with a listing larger than the viewport."""
import os, pathlib, pty, select, subprocess, tempfile, time
app=pathlib.Path("target/release/ReelFetch-terminal").resolve()
with tempfile.TemporaryDirectory() as tmp:
    fake=pathlib.Path(tmp)/'yt-dlp'
    fake.write_text('#!/bin/sh\ni=1\nwhile [ "$i" -le 150 ]; do echo "Format row $i."; i=$((i+1)); done\n')
    fake.chmod(0o755)
    env=dict(os.environ,TERM='xterm-256color',YT_DLP=str(fake),XDG_CONFIG_HOME=tmp)
    master,slave=pty.openpty()
    p=subprocess.Popen([app],stdin=slave,stdout=slave,stderr=slave,env=env,cwd=tmp)
    os.close(slave)
    def read_until(mark):
        data=b''
        end=time.monotonic()+8
        while mark not in data:
            if time.monotonic()>end:raise TimeoutError(data[-400:])
            if select.select([master],[],[],.2)[0]:data+=os.read(master,8192)
        for seq in [b'\x1b[?1049',b'\x1b[2J',b'\x1b[3J',b'\x1b[?47h']:
            assert seq not in data
        return data
    try:
        read_until(b'Choose [1]')
        os.write(master,b'f\nhttps://example.org/video\n')
        lines=read_until(b'Press Enter to return')
        assert all(f'Format row {n}.'.encode() in lines for n in range(1,151))
        assert b'Choose [1]' not in lines
        os.write(master,b'\n')
        read_until(b'Choose [1]')
        os.write(master,b'q\n')
        assert p.wait(timeout=4)==0
    finally:
        if p.poll() is None:p.kill()
        os.close(master)
    r=subprocess.run([app,'formats','https://example.org/video'],env=env,cwd=tmp,capture_output=True,timeout=5,check=True)
    assert b'Press Enter' not in r.stdout+r.stderr and b'Format row 150.' in r.stdout+r.stderr
    print('150 rows, format pause, menu return and CLI checks passed')
