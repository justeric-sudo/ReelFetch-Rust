"""Exercise standalone Esc, ordinary paste, bracketed paste and Ctrl+V in a PTY."""
import os, pathlib, pty, select, subprocess, tempfile, termios, time
app=pathlib.Path("target/release/ReelFetch-terminal").resolve()
with tempfile.TemporaryDirectory() as tmp:
    clip=pathlib.Path(tmp)/"wl-paste"
    clip.write_text("#!/bin/sh\necho https://example.org/clipboard\n")
    clip.chmod(0o755)
    env=dict(os.environ,TERM="xterm-256color",XDG_CONFIG_HOME=tmp,PATH=tmp+":"+os.environ["PATH"],NO_COLOR="1")
    master,slave=pty.openpty()
    initial=termios.tcgetattr(slave)
    p=subprocess.Popen([app],stdin=slave,stdout=slave,stderr=slave,env=env,cwd=tmp)
    def expect(mark):
        buf=b""
        end=time.monotonic()+6
        while mark not in buf:
            if time.monotonic()>end or p.poll() is not None:
                raise AssertionError((mark,buf[-400:]))
            if select.select([master],[],[],.1)[0]:
                buf+=os.read(master,8192)
        return buf
    def send(data):
        os.write(master,data)
    menu=b"Choose [1]"
    back=b"[Esc] Back"
    try:
        expect(menu)
        for key in [b'7',b'1',b'6',b'8',b'a',b'B']:
            send(key+b'\n')
            expect(back)
            send(b'\x1b')
            expect(menu)
            assert termios.tcgetattr(slave)==initial
        send(b'7\n')
        expect(back)
        send(b'\r')
        assert b'No URL entered' in expect(back)
        send(b'\x16')
        expect(b'https://example.org/clipboard')
        send(b'\x1b')
        expect(menu)
        send(b'a\n')
        expect(back)
        send(b'7\r')
        expect(back)
        send(b'\x1b[200~https://example.org/x\nhttps://example.org/y\x1b[201~')
        expect(b'https://example.org/y')
        send(b'\r')
        expect(b'2 queued')
        send(b'\x1b')
        expect(menu)
        send(b'q\n')
        assert p.wait(timeout=4)==0
        print("Esc, terminal restore, empty alert, Ctrl+V and batch paste passed")
    finally:
        if p.poll() is None:p.kill()
        os.close(master)
        os.close(slave)
