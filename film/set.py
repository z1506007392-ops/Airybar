"""Set decoration for the studio branch, on the disposable runner only."""
from pathlib import Path
import numpy as np
from PIL import Image

here = Path(__file__).parent
y, x = np.mgrid[:1080,:1920].astype('f')
x = (x-960)/940
y = (y-1022)/850
def glow(cx,cy,wx,wy):
    return np.exp(-((x-cx)/wx)**2-((y-cy)/wy)**2)
im = np.zeros(x.shape+(3,), 'f') + (7,13,39)
for mask, color in [(glow(-.44,.16,.46,.53),(4,121,187)),(glow(.54,.08,.5,.45),(95,65,189)),(glow(0,-.06,.63,.72),(17,42,114))]:
    im += mask[...,None]*color
for i in range(30):
    a = i/29
    dy = y+.47+.18*np.sin(x*3+1+a*1.9)-.19*a
    im += (np.exp(-abs(dy)*16)*.047+np.exp(-abs(dy)*600)*.15)[...,None]*(23,100,131)
Image.fromarray(np.clip(im,0,255).astype('uint8')).save(here/'wall.jpg',quality=98,subsampling=0)
for name,title,eng,label,shade in [('plan','本周计划','Weekend','周末计划','#d6ecfe'),('read','读书笔记','Sunset','落日手记','#ffe2c0'),('photos','旅行相册','Islands','海岛相册','#baefe8')]:
    i = ['plan','read','photos'].index(name)
    photo = [6,3,2][i]
    html=f"""<!doctype html><meta charset=utf-8><title>{title}</title>
    <style>*{{box-sizing:border-box}}body{{margin:0;background:{shade};color:#131932;
    font:600 17px 'Segoe UI','Microsoft YaHei';overflow:hidden;padding:30px 34px}}
    main{{background:url(p{photo}.jpg) center 54% /cover;height:202px;border-radius:16px}}
    header{{display:flex;justify-content:space-between;align-items:center;margin-bottom:20px}}
    b{{font: bold 54px 'Segoe UI';letter-spacing:-2px}}
    footer{{display:flex;justify-content:space-between;margin-top:12px;letter-spacing:3px;font-size:13px}}</style>
    <header><b>{eng}</b><span>{label}　 /　0{i+1}</span></header>
    <main></main><footer>FIELD NOTES<span>VOL. 0{i+1}</span></footer>"""
    (here/'demo'/f'{name}.html').write_text(html,encoding='utf-8')
