"""Run from the project root with Linux release binaries and Playwright."""
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
from playwright.sync_api import sync_playwright

with tempfile.TemporaryDirectory() as tmp:
    root = Path(tmp)
    terminal = shutil.copy('target/release/ReelFetch-terminal', tmp)
    gui = shutil.copy('target/release/ReelFetch-gui', tmp)
    def run(*args, keys=''):
        return subprocess.run([terminal, *args], input=keys, capture_output=True,
                              check=True, text=True, timeout=15).stdout

    assert 'Settings parse: SKIP (no file)' in run('--dev-test')
    data = root/'data'
    fixtures = {'jobs.json': b'{bad-secret', 'queue.json': b'[]',
                'download-folder.json': b'"/private/secret"'}
    for name, value in fixtures.items():
        (data/name).write_bytes(value)
    stub = root/'tools'/'deno'
    stub.write_text('#!/bin/sh\ntouch "' + tmp + '/unexpected"\n')
    stub.chmod(0o755)
    report = run('--dev-test')
    assert 'Settings parse: FAIL' in report and 'Queue parse: PASS' in report
    assert 'deno: FOUND' in report and not (root/'unexpected').exists()
    assert 'secret' not in report and tmp not in report
    assert 'SKIP (private)' in run('--private','--dev-test')
    assert {p.name:p.read_bytes() for p in data.iterdir() if p.is_file()} == fixtures
    (data/'jobs.json').write_bytes(b'{}')
    stub.unlink()
    assert 'Portable data write/read/delete: PASS' in run('--private',keys='dev\n\nq\n')
    with sync_playwright() as pw:
        backend = subprocess.Popen([gui],stdout=subprocess.PIPE,text=True)
        try:
            browser = pw.chromium.launch(executable_path=os.getenv('CHROME'))
            page = browser.new_page()
            page.set_default_timeout(6000)
            page.goto(backend.stdout.readline().strip())
            page.wait_for_selector('#format option',state='attached')
            assert 'Developer tests' not in page.inner_text('body')
            page.fill('#links','https://example.org/secret')
            page.keyboard.press('Control+Shift+F8')
            page.wait_for_selector('dialog[open] pre')
            text = page.inner_text('dialog pre')
            assert 'Menu bar in view: PASS' in text and 'Settings parse: PASS' in text
            assert tmp not in text and 'secret' not in text
            page.click('dialog button:text("Run again")')
            page.wait_for_selector('dialog[open] pre')
            page.context.grant_permissions(['clipboard-read','clipboard-write'])
            page.click('dialog button:text("Copy report")')
            page.wait_for_function("document.querySelector('#note').textContent==='Report copied'")
            assert page.evaluate('navigator.clipboard.readText()') == text
            page.keyboard.press('Control+Shift+F8')
            page.wait_for_selector('dialog[open]')
            page.keyboard.press('Escape')
            assert page.input_value('#links') == 'https://example.org/secret'
            assert not page.is_visible('dialog')
            browser.close()
        finally:
            backend.terminate()
            backend.wait(timeout=5)
print('Developer diagnostics passed')
