"""Portable-folder locking, targeted crash recovery and private session behavior."""
from pathlib import Path
from playwright.sync_api import sync_playwright
import subprocess as sp, os, shutil, time, json, tempfile
with tempfile.TemporaryDirectory() as tmp, sync_playwright() as pw:
    root=Path(tmp)
    gui=shutil.copy('target/release/ReelFetch-gui',tmp)
    terminal=shutil.copy('target/release/ReelFetch-terminal',tmp)
    def cli(*args,keys="q\n"):
        return sp.run([terminal,*args],input=keys,text=True,capture_output=True,timeout=15)
    assert cli('--help').returncode==0
    data=root/'data'
    d=root/'Downloads'
    token=(data/'scratch-id').read_text()
    temp=d/f'.reel-{token}-987-0.part'
    keep=d/'unfinished.part'
    keep.write_bytes(b'keep')
    temp.write_bytes(b'partial')
    stale=d/f'.rry-{token}-987-111'
    stale.mkdir()
    (stale/'.reelfetch-work').write_text(token)
    (stale/'old.part').write_bytes(b'old')
    other=d/f'.rry-{token}-987-222'
    other.mkdir()
    file=data/'jobs.json'
    file.write_text(json.dumps({'history':['normal record'],'rate':80}))
    q=data/'queue.json'
    q.write_text(json.dumps([dict(url='https://example.org/saved',original=False,mode='best')]))
    before=(file.read_bytes(),q.read_bytes())
    result=cli('--private',keys='h\ns\n1\n63\nj\na\n7\nhttps://example.org/secret\n\nq\n')
    assert result.returncode==0 and 'normal record' not in result.stdout
    assert not stale.exists() and not temp.exists() and keep.exists() and other.exists()
    assert before==(file.read_bytes(),q.read_bytes())
    process=sp.Popen([gui],stdout=sp.PIPE,text=True)
    try:
        url=process.stdout.readline().strip()
        assert cli('--help').returncode!=0
        b=pw.chromium.launch(executable_path=os.getenv('CHROME'),args=['--no-sandbox'])
        p=b.new_page()
        p.set_default_timeout(6000)
        p.goto(url)
        p.wait_for_selector('#format option',state='attached')
        p.click('nav button:text("File")')
        p.click('.menu button:text("Private mode")')
        p.click('dialog button:text("Start private")')
        p.wait_for_selector('#privateBadge')
        assert p.evaluate('cfg.settings.history.length===0 && cfg.queue.length===0')
        p.fill('#links','https://example.org/secret')
        p.keyboard.press('Control+k')
        p.wait_for_selector('.entry')
        assert 'secret' in p.inner_text('.entry')
        assert before==(file.read_bytes(),q.read_bytes())
        p.click('#privateBadge')
        p.click('dialog button:text("Leave")')
        p.wait_for_selector('#privateBadge',state='hidden')
        assert p.evaluate("cfg.queue[0].url.endsWith('saved') && cfg.settings.history[0]==='normal record'")
        assert before==(file.read_bytes(),q.read_bytes())
        # Exercise the release reminder independently of the live feeds.
        p.evaluate("""async()=>{cfg.win=true; const orig=api;api=async(a,x)=>a==='releases'?{notice:'Updates available • deno 2.11.0',details:'deno   2.10.0 • available 2.11.0',running:false}:orig(a,x);await watchUpdates()}""")
        assert p.is_visible('#reminder') and not p.is_visible('dialog')
        p.click('#reminder button')
        assert '2.11.0' in p.inner_text('#inside') and not list((root/'tools').iterdir())
        p.keyboard.press('Escape')
        time.sleep(12)
        assert process.poll() is None
        t=time.monotonic()
        p.close()
        assert process.wait(timeout=17)==0
        elapsed=time.monotonic()-t
        assert 9<=elapsed<=16,elapsed
        print('Idle shutdown after closing',round(elapsed,1),'seconds')
        assert cli('--help').returncode==0
        print('Privacy, queue isolation, cleanup, locking, reminder and idle tests passed')
    finally:
        process.kill()
