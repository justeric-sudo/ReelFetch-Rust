"""Run against the release binary with isolated tool overrides on Linux."""
import os, pathlib, subprocess, tempfile

app = pathlib.Path("target/release/ReelFetch-terminal").resolve()
with tempfile.TemporaryDirectory() as root:
    directory = pathlib.Path(root)
    tools = {key: directory / key for key in ("YT_DLP", "FFMPEG", "FFPROBE", "DENO")}
    env = dict(os.environ, XDG_CONFIG_HOME=root, NO_COLOR="1", **tools)
    versions = {"YT_DLP":"2026.12.12", "FFMPEG":"ffmpeg version 9.1", "FFPROBE":"ffprobe version 9.1", "DENO":"deno 2.9.9"}
    def install(path, body=None):
        body = body or "echo " + versions[path.name]
        path.write_text("#!/bin/sh\n" + body + "\n")
        path.chmod(0o755)
    def run(keys=None):
        args = [app, "doctor"] if keys is None else [app]
        proc = subprocess.run(args, cwd=root, env=env, input=keys or "", text=True,
                              capture_output=True, timeout=16)
        return proc.returncode, proc.stdout + proc.stderr
    for path in tools.values():
        install(path)
    code, text = run()
    assert code == 0 and text.count("READY") == 4, text
    yt = tools["YT_DLP"]
    install(yt, "echo wrong program 2")
    code, text = run()
    assert code == 1 and "Unexpected version output" in text, text
    install(yt, "echo 'launcher refused directory' >&2; exit 7")
    tools["FFMPEG"].unlink()
    tools["FFPROBE"].chmod(0o644)
    install(tools["DENO"], "exit 0")
    code, text = run()
    assert code == 1 and "MISSING" in text and text.count("FAILED") == 3, text
    for expected in (str(yt), "launcher refused directory", "exit status: 7",
                     "Cannot start", "No version returned"):
        assert expected in text, text
    for path in tools.values():
        install(path)
    install(yt, 'if [ ! -f repaired ]; then touch repaired; exit 2; fi; echo 2026.01.01')
    code, text = run("t\nq\n")
    assert not code and "Tools found" not in text, text
    assert text.index("yt-dlp unavailable") < text.index("4/4 tools verified"), text
    install(yt,"sleep 30")
    code, text = run()
    assert code == 1 and "TIMEOUT" in text and text.count("READY") == 3, text
print("Tool checks, errors, exit codes, retry and timeout passed")
