from pathlib import Path
import os,shutil,subprocess,tempfile,threading,http.server,time
from playwright.sync_api import sync_playwright
with tempfile.TemporaryDirectory() as tmp, sync_playwright() as pw:
 app=shutil.copy('target/release/ReelFetch-gui',tmp)
 os.chdir(tmp)
 subprocess.run(['ffmpeg','-v','error','-f','lavfi','-i','anullsrc=r=44100:cl=stereo','-t','2','sample.wav'],check=True)
 started=threading.Event()
 go=threading.Event()
 class Slow(http.server.SimpleHTTPRequestHandler):
  def do_GET(self):
   started.set();go.wait(10);super().do_GET()
 srv=http.server.ThreadingHTTPServer(('127.0.0.1',0),Slow)
 threading.Thread(target=srv.serve_forever,daemon=True).start()
 process=subprocess.Popen([app],stdout=subprocess.PIPE,text=True)
 try:
  url=process.stdout.readline().strip()
  b=pw.chromium.launch(executable_path=os.environ.get('CHROME'),args=['--no-sandbox'])
  p=b.new_page()
  p.set_default_timeout(10000)
  p.goto(url)
  p.wait_for_selector('#format option',state='attached')
  p.click('#themeBtn');p.select_option('#theme','win');p.click('dialog button:text("Save")')
  p.get_by_text("Appearance saved",exact=True).wait_for()
  p.click('[data-tab=Audio]');p.select_option('#quality','mp3-96')
  p.fill('#links',f'http://127.0.0.1:{srv.server_port}/sample.wav')
  p.click('#go')
  assert started.wait(7)
  p.close()
  p=b.new_page()
  p.goto(url)
  p.wait_for_selector('body.win #stop:enabled')
  assert p.is_visible('nav') and p.is_visible('#panel') and p.is_disabled('#go')
  go.set()
  p.get_by_text("Download complete",exact=True).wait_for()
  assert Path('Downloads/sample - Mono 96kbps.mp3').exists()
  p.click('nav button:text("File")');p.click('.menu button:text("Quit")')
  assert process.wait(timeout=4)==0
  print('Reconnected during active transfer • passed')
 finally:
  go.set();process.kill()
