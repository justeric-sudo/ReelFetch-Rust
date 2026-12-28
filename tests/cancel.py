"""Linux integration tests for Ctrl+C, cleanup and portable relocation."""
import http.server,os,pathlib,shutil,signal,subprocess,tempfile,threading,time
Path=pathlib.Path
app=Path('target/release/ReelFetch-terminal').resolve()
class Handler(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        self.send_response(200)
        self.send_header("Content-Type","video/mp4")
        self.send_header("Content-Length","1048576")
        self.send_header("ETag",'"test"')
        self.end_headers()
        self.wfile.write(b'a'*65536)
        if 'stall' in self.path:time.sleep(8)
srv=http.server.ThreadingHTTPServer(('127.0.0.1',0),Handler)
threading.Thread(target=srv.serve_forever,daemon=True).start()
url=f"http://127.0.0.1:{srv.server_port}"
with tempfile.TemporaryDirectory() as root:
    path=Path(root)
    os.environ['XDG_CONFIG_HOME']=str(path/'user')
    base=path/'usb';base.mkdir()
    exe=base/app.name;shutil.copy2(app,exe)
    def menu(keys):
        return subprocess.run([exe],input=keys,text=True,cwd=path,capture_output=True,timeout=10,check=True).stdout
    assert 'Portable ON' in menu('p\nd\nmy videos\ns\n1\n777\nq\n')
    assert not (path/'user').exists()
    base.rename(path/'moved');base=path/'moved';exe=base/app.name
    info=menu('s\n\nq\n')
    assert str(base/'my videos') in info and '777 KiB/s' in info
    assert 'Default settings restored' in menu('z\ny\nq\n')
    dest=base/'Downloads'
    old=dest/'unrelated.part';old.write_bytes(b'keep')
    result=subprocess.run([exe,'mp3',url+'/short.mp4',dest],capture_output=True)
    assert result.returncode and list(dest.iterdir())==[old]
    mock=path/'test-tool'
    mock.write_text("""#!/usr/bin/env python3
import sys,pathlib,time
temp=pathlib.Path(next(a[5:] for a in sys.argv if a.startswith('temp:')))
(temp/'bad.part').write_bytes(b'data')
print('RRY|downloading|1024|4096|NA|1024|3',flush=True)
time.sleep(30)
""")
    mock.chmod(0o755)
    for keys in ('a\n7\n'+url+'/stall.mp4\n'+url+'/skip.mp4\n\n','1\n'+url+'/video\n'):
        p=subprocess.Popen([exe],cwd=path,env=dict(os.environ,YT_DLP=str(mock)),stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=subprocess.PIPE,text=True)
        p.stdin.write(keys);p.stdin.flush()
        import select
        lines=[]
        for _ in range(5):
            assert select.select([p.stderr],[],[],4)[0]
            lines.append(p.stderr.readline())
            if 'ETA' in lines[-1]:break
        assert 'ETA' in lines[-1],lines
        p.send_signal(signal.SIGINT)
        out,err=p.communicate('q\n',timeout=4)
        assert p.returncode==0 and 'Cancelled' in err and out.count('Choose [1]')>=2,(out,err)
        assert list(dest.iterdir())==[old] and old.read_bytes()==b'keep'
srv.shutdown()
print("Portable profiles, interrupted responses, batch and tool cancellation passed")
