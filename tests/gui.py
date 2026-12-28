import os,shutil,subprocess,tempfile,sys,threading,http.server,pathlib
from playwright.sync_api import sync_playwright
with tempfile.TemporaryDirectory() as tmp, sync_playwright() as pw:
 app=shutil.copy('target/release/ReelFetch-gui',tmp)
 srv=http.server.ThreadingHTTPServer(('127.0.0.1',0),http.server.SimpleHTTPRequestHandler)
 os.chdir(tmp)
 threading.Thread(target=srv.serve_forever,daemon=True).start()
 subprocess.run(['ffmpeg','-v','error','-f','lavfi','-i','anullsrc=r=44100:cl=stereo','-t','2','sample.wav'],check=True)
 process=subprocess.Popen([app],stdout=subprocess.PIPE,text=True)
 try:
  url=process.stdout.readline().strip()
  b=pw.chromium.launch(executable_path=os.environ.get('CHROME'),args=['--no-sandbox'])
  p=b.new_page(viewport={'width':1100,'height':770})
  p.set_default_timeout(10000)
  p.on('pageerror',lambda e:print('JS',e,flush=True))
  p.goto(url)
  assert p.title()=='ReelFetch-gui' and 'ReelFetch-gui' in p.locator('.window > .title').inner_text()
  p.locator('#format option').first.wait_for(state='attached')
  assert not p.locator('#brand,[data-icon="speaker"],[data-icon="disk"]').count()
  assert p.locator('.desktop button').all_text_contents()==['Downloads','History']
  assert p.locator('nav button').all_text_contents()==['File','Edit','Transfer','Tools','Help','Theme']
  assert p.locator('#clock').is_visible()
  for label,item in [('File','Open Downloads'),('Edit','Paste'),('Transfer','Download'),('Tools','Check Tools…'),('Help','ReelFetch Help')]:
   p.get_by_role('button',name=label,exact=True).click()
   assert p.locator('.menu button').first.inner_text()==item
   p.keyboard.press('Escape')
  p.locator('#links').focus()
  if os.environ.get('PREVIEW'): p.screenshot(path=os.environ['PREVIEW'])
  print(p.locator('#note').inner_text(),p.locator('#folder').inner_text(),flush=True)
  p.click('[data-tab=Audio]')
  p.select_option('#quality','mp3-96')
  p.fill('#links',f'http://127.0.0.1:{srv.server_port}/sample.wav')
  p.click('#go')
  p.get_by_text("Download complete",exact=True).wait_for()
  assert os.path.isfile('Downloads/sample - Mono 96kbps.mp3')
  assert p.input_value('#quality')=='mp3-96'
  p.click('.bottom [data-action=history]')
  p.locator("dialog[open]").wait_for()
  assert 'mp3-96' in p.inner_text('#inside')
  p.keyboard.press('Escape')
  p.click('nav button:text("Edit")');p.click('text=Preferences…')
  p.check('#orig');p.click('dialog button:text("Save")');p.wait_for_timeout(350)
  p.click('[data-tab=Video]'); assert p.input_value('#format')=='original'
  import json
  def until(expr):
   for _ in range(250):
    if p.evaluate(expr):return
    p.wait_for_timeout(80)
   raise AssertionError((expr,p.evaluate("last")))
  def wait():
   until("!busy && !working")
  def shot(theme):
   p.mouse.move(10,600)
   if os.getenv('SHOTS'):p.screenshot(path=os.environ['SHOTS']+'/'+theme+'.png')
  p.click('#themeBtn')
  assert p.locator('#theme option').all_text_contents()==['Classic retro','Platinum-inspired (Mac OS 8 era)']
  assert p.input_value('#theme')=='mac'
  assert p.locator('#themeBtn').get_attribute('title')=='Platinum-inspired (Mac OS 8 era)'
  assert p.locator('.title img').evaluate('(i)=>i.complete && i.naturalWidth>0')
  p.select_option('#theme','win')
  assert p.is_visible('.title img')
  assert p.locator('#themeBtn').get_attribute('title')=='Classic retro'
  if os.getenv('SHOTS'):p.screenshot(path=os.environ['SHOTS']+'/theme.png')
  p.click('dialog button:text("Save")')
  p.wait_for_timeout(300)
  p.reload();p.wait_for_selector('body.win');shot('windows')
  assert p.locator('body > nav').is_visible()
  assert p.locator('nav').bounding_box()['y']==0
  for control in ['#leftControl','.fold']:
   p.click(control)
   p.get_by_text('Use the minimize button on the outer Windows title bar.').wait_for()
   assert p.is_visible('#panel') and p.is_visible('nav')
  p.dblclick('.window .title .stripe >> nth=0')
  assert p.is_visible('#panel') and p.is_visible('nav')
  p.reload();p.wait_for_selector('body.win')
  assert p.locator('nav').bounding_box()['y']==0 and p.is_visible('#panel')
  p.set_viewport_size({'width':700,'height':420})
  p.evaluate('window.scrollTo(0,document.body.scrollHeight)')
  assert p.locator('nav').bounding_box()['y']==0
  p.click('nav button:text("Tools")')
  assert p.locator('.menu').is_visible()
  p.keyboard.press('Escape')
  p.set_viewport_size({'width':1100,'height':770})
  p.click('#themeBtn');p.click('[aria-label="Plum"]');p.click('dialog button:text("Save")')
  p.wait_for_timeout(300);p.click('#themeBtn');p.select_option('#theme','mac')
  p.click('[aria-label="Sky"]');p.click('dialog button:text("Save")')
  p.wait_for_timeout(300);p.reload();until("cfg && look.mac && look.win")
  assert p.evaluate('look.win[0]')=='#674864' and p.evaluate('look.mac[0]')=='#6f92ba'
  shot('mac')
  p.click('#themeBtn');p.select_option('#theme','win');p.click('dialog button:text("Cancel")')
  until("!document.body.classList.contains('win')")
  p.keyboard.press('Control+,');p.check('#tags');p.check('#normal');p.check('#quiet');assert p.is_checked('#weekly');p.uncheck('#weekly');p.click('dialog button:text("Save")')
  until('cfg.settings.no_checks === true')
  p.click('[data-tab=Audio]');p.select_option('#quality','mp3-64')
  base=f'http://127.0.0.1:{srv.server_port}/'
  p.fill('#links',base+'sample.wav')
  p.click('[data-action=preview]');p.wait_for_selector('#preview b');wait()
  assert 'sample' in p.inner_text('#preview b')
  p.fill('#links',base+'sample.wav\n'+base+'sample.wav\n'+base+'missing.wav')
  p.click('#qbutton');p.click('[data-action=add]');p.wait_for_selector('.entry:nth-child(2)')
  assert p.locator('.entry').count()==2
  p.click('[aria-label="Move up 2"]');until("cfg.queue[0].url.endsWith('missing.wav')")
  p.reload();until("cfg && cfg.queue.length===2")
  p.click('#qbutton');p.click('[data-action=runqueue]');wait()
  print(p.evaluate('last'),flush=True)
  assert p.locator('.entry.failed').count()==1 and not p.locator('dialog').is_visible()
  f='Downloads/sample - Mono 64kbps.mp3'
  meta=json.loads(subprocess.check_output(['ffprobe','-v','error','-show_format','-show_streams','-of','json',f]))
  assert meta['streams'][0]['channels']==1 and meta['streams'][0]['bit_rate']=='64000' and meta['format']['tags']['title']=='sample'
  shutil.copy('sample.wav','missing.wav')
  p.click('[data-action=retry]');wait()
  assert p.evaluate('cfg.queue.length')==0 and os.path.exists('Downloads/missing - Mono 64kbps.mp3')
  p.click('[data-tab=Audio]');p.select_option('#quality','mp3-64')
  p.fill('#links',base+'sample.wav');p.click('#go');wait()
  assert 'Already saved' in p.inner_text('#note')
  print('Theme, preview, queue, retry, duplicate, metadata and speech passed')
  p.click('nav button:text("File")');p.click('.menu button:text("Quit")');process.wait(timeout=4)
  print('GUI passed')
 finally:
  process.kill()
