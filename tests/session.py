"""Legacy queue cleanup, cancellation, errors and restart."""
import json,os,pathlib,subprocess,tempfile
binary=pathlib.Path('target/release/ReelFetch-terminal').resolve()
with tempfile.TemporaryDirectory() as base:
    import shutil, pathlib
    binary = pathlib.Path(shutil.copy2(binary, base))
    home=pathlib.Path(base)/'data'
    home.mkdir()
    f=home/'jobs.json'
    saved={'rate':50,'history':['completed'],'subs':'en','native':True,'auto_update':False}
    f.write_text(json.dumps(dict(saved,queue=[['direct','https://example.com/old']],errors=['old failure'])))
    def run(data):
        result=subprocess.run([binary],input=data,text=True,cwd=base,env=dict(os.environ,XDG_CONFIG_HOME=base),capture_output=True,check=True,timeout=10)
        assert json.loads(f.read_text())==saved
        return result.stdout+result.stderr
    first=run('a\n1\nhttps://example.org/never.mp4\nq\nq\n')
    assert '1 queued' in first and 'QUEUE  1/' not in first
    assert '1 queued' in run('a\n1\nhttps://example.org/never.mp4\n')
    assert 'ERROR' in run('x\ninvalid\nq\n')
    failure=run('a\n1\nnot-a-url\n\nq\n')
    assert 'QUEUE  1/' not in failure
    assert 'ERROR' in run('a\nx\nq\n')
    assert 'ERROR' in run('x\nq\n')
    clean=run('h\nq\n')
    assert 'completed' in clean and all(x not in clean for x in ('FAILED','ERROR','Review / run','old failure','[R]'))
    print('Session cleanup and migration passed')
