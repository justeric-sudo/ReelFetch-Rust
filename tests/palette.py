"""Verify actual terminal output, shortcut colors and contrast on Campbell black."""
import os,re,subprocess,tempfile
def luminance(rgb):
    v=[n/255 for n in rgb]
    return sum(k*(c/12.92 if c<=0.04045 else ((c+0.055)/1.055)**2.4) for k,c in zip((.2126,.7152,.0722),v))
with tempfile.TemporaryDirectory() as d:
    os.environ.update(XDG_CONFIG_HOME=d,TERM='xterm-256color')
    os.environ.pop('NO_COLOR',None)
    def menu():
        return subprocess.check_output(['script','-qec','target/release/ReelFetch-terminal','/dev/null'],input=b'q\n').decode()
    data=menu()
    assert 'ReelFetch-terminal Media Downloader' in data and '[R]' not in data and 'Review / run' not in data
    assert '\x1b[?1049' not in data
    assert "[X]" not in data and "Direct file" not in data and data.index("SYSTEM") < data.index("[P]")
    parts=re.findall(r'\x1b\[38;2;(\d+;\d+;\d+)m(.*?)\x1b\[0m',data)
    labels={t.strip():c for c,t in parts}
    colors=set()
    for name,keys in [('VIDEO','123456'),('AUDIO','78BNML'),('SOURCE','9FIA'),('MANAGE','HOD'),('SYSTEM','UTSPQ')]:
        c=labels[name]
        colors.add(c)
        for key in keys: assert labels[f'[{key}]']==c
    assert len(colors)==5
    bg=luminance([12]*3)
    ratios=[(luminance(map(int,c.split(';')))+.05)/(bg+.05) for c,_ in parts]
    print('Lowest contrast',min(ratios))
    assert min(ratios)>=4.5
    os.environ['NO_COLOR']='1'
    plain=menu()
    assert not re.search(r'\x1b\[[0-9;]+m',plain) and plain==re.sub(r'\x1b\[[0-9;]+m','',data)
    print('All shortcuts and plain text verified')
