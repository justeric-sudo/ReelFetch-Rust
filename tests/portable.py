"""Use only an isolated copy. Verify reset, relocation, defaults and history."""
from pathlib import Path
import json, os, shutil, subprocess, tempfile
with tempfile.TemporaryDirectory() as tmp:
    root = Path(tmp)
    app = root / "first"
    app.mkdir()
    shutil.copy2("target/release/ReelFetch-terminal",app)
    env = dict(os.environ, XDG_CONFIG_HOME=str(root/"profile"))
    def run(keys):
        return subprocess.run([app/"ReelFetch-terminal"],input=keys+"q\n",text=True,
            check=True,capture_output=True,env=env,cwd=root,timeout=12).stdout
    main = run("d\nmovie files\ns\n6\n2\ns\n1\n555\n")
    assert "VIDEO DEFAULT" in main and "MP3  /  Best available (VBR)" in main
    assert "Original quality" in main
    assert not (root/"profile").exists()
    app=app.rename(root/"second")
    dest=app/"movie files"
    sample=dest/"keep.mp4"
    sample.write_bytes(b"keep")
    cfg=app/"data/jobs.json"
    previous=dict(json.loads(cfg.read_text()),history=["saved job"],native=True,subs="en")
    cfg.write_text(json.dumps(previous))
    assert str(dest) in run("z\nn\nc\nn\n")
    assert json.loads(cfg.read_text())==previous
    assert "Default settings restored" in run("z\ny\n")
    assert str(app/"Downloads") in run("")
    assert json.loads(cfg.read_text())==dict(rate=0,subs="",native=False,history=["saved job"],auto_update=False)
    assert "History cleared" in run("s\n1\n543\nc\ny\n")
    cfgdata=json.loads(cfg.read_text())
    assert cfgdata["rate"]==543 and not cfgdata["history"]
    assert "History cleared" in run("s\n4\ny\n")
    assert "Default settings restored" in run("s\n7\ny\n")
    assert sample.read_bytes()==b"keep"
print("Portable settings and history passed")
