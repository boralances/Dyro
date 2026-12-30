"""Render the README artwork from scratch on Windows with Pillow and a built Dyro CLI."""
from pathlib import Path
from PIL import Image, ImageDraw, ImageFont
from functools import lru_cache
from tempfile import TemporaryDirectory
import math
import re
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / 'docs/assets'
OUT.mkdir(exist_ok=True)
DYRO = Path(sys.argv[1]).resolve() if len(sys.argv) > 1 else ROOT / 'release/dyro.exe'
BG, PANEL, LINE = '#0c121e', '#111b2b', '#2a394e'
WHITE, MUTED, GREEN, BLUE, PURPLE = '#eef5ff', '#a4b5cd', '#64edc1', '#84c8ff', '#c1a4ff'


@lru_cache(None)
def font(name, size):
    return ImageFont.truetype('C:/Windows/Fonts/' + name + '.ttf', size)


def label(d, xy, text, color=WHITE, size=24, family='consola', anchor='lm'):
    d.text(xy, text, fill=color, font=font(family, size), anchor=anchor)


def banner():
    im = Image.new('RGB', (1440, 340), BG)
    d = ImageDraw.Draw(im)
    for x in range(570, 1440, 24):
        for y in range(14, 340, 24):
            d.ellipse((x, y, x+2, y+2), fill='#253349')
    # Periodic paths cross at a single node and fan out into two bands.
    for strand in range(38):
        t = strand / 37
        points = []
        for x in range(590, 1441, 2):
            u = (x-590) / 850
            phase = 2 * math.pi * (u + .19*t)
            y = 171 + (111+67*t)*math.sin(phase) * math.sin(math.pi*u*1.1) + (t-.5)*92
            points.append((x, y))
        for i in range(0, len(points)-1, 5):
            f = i / (len(points)-1)
            a = min(1, f*4) * (.47 + .53*math.cos(t*math.pi)**2)
            rgb = tuple(int(b+a*((p+(q-p)*f)-b)) for b,p,q in
                        zip((12,18,30),(69,255,182),(176,139,255)))
            d.line(points[i:i+6],fill=rgb,width=2)
    label(d,(70,56),'L A N G U A G E    /    0 . 8',GREEN,21,'consolab')
    label(d,(61,145),'Dyro',WHITE,134,'segoeuib')
    label(d,(71,272),'Two views. One typed program.',WHITE,34,'segoeui')
    im.save(OUT/'dyro.png', optimize=True)


def cli(*args):
    return subprocess.check_output([DYRO, *args], cwd=ROOT, encoding='utf-8').rstrip()


def base(height):
    im = Image.new('RGB', (1120, height), BG)
    return im, ImageDraw.Draw(im)


def code(d, x, y, line):
    for word in re.findall(r'\w+|[^\w]',line):
        color = WHITE
        if word in ('fn','let','mut','ref','io','!'):
            color = PURPLE
        elif word in ('main','print'):
            color = GREEN
        elif word in ('int','void'):
            color = BLUE
        elif word.isdigit():
            color = '#ffd39a'
        label(d,(round(x),y),word,color,26)
        x += font('consola',26).getlength(word)


def projection(human, ai, output, caption, row):
    im,d = base(394)
    d.rectangle((0,0,1120,65), fill=PANEL)
    d.line((549,0,549,316), fill=LINE,width=2)
    for x, title, ext, lines, accent in [
        (0,'Human View','.dyh',human,GREEN),(550,'AI View','.dya',ai,PURPLE)
    ]:
        label(d,(x+30,31),title,WHITE,24,'segoeuib')
        label(d,(x+508,33),ext,accent,23,'consolab','rm')
        for idx,line in enumerate(lines.splitlines()):
            y = 101+43*idx
            if idx == row:
                d.rectangle((x+1,y-20,x+548 if not x else 1119,y+20),fill='#132d31' if x==0 else '#24213e')
                d.rectangle((x+1,y-20,x+4,y+20),fill=accent)
            label(d,(x+29,y),str(idx+1),'#8295b1',20)
            code(d,x+68,y,line)
    d.line((0,316,1120,316),fill=LINE,width=2)
    label(d,(30,354),caption,MUTED,24,'segoeui')
    label(d,(1080,355),'Output   '+output,GREEN,25,'consolab','rm')
    return im


def terminal(commands, shown):
    im,d = base(330)
    d.rectangle((0,0,1120,61),fill=PANEL)
    label(d,(32,29),'>_',GREEN,26,'consolab')
    label(d,(87,29),'Dyro CLI',WHITE,22,'segoeuib')
    label(d,(1088,30),'PowerShell',MUTED,21,'consola','rm')
    y = 99
    for i,(cmd,result) in enumerate(commands):
        if shown < i*2: break
        label(d,(34,y),'>',GREEN,25,'consolab')
        label(d,(69,y),cmd,WHITE,25)
        if shown==i*2:
            x=75+round(font('consola',25).getlength(cmd))
            d.rectangle((x,y-13,x+3,y+13),fill=GREEN)
        y+=40
        if shown > i*2 and result:
            label(d,(69,y),result,GREEN,25,'consolab')
            y+=40
        y+=14
    return im


def animate(name, frames, times):
    images=[im.quantize(colors=192, dither=Image.Dither.NONE) for im in frames]
    images[0].save(OUT/(name+'.gif'),save_all=True,append_images=images[1:],
                   duration=times,loop=0,disposal=1,optimize=True)
    frames[-1].save(OUT/(name+'.png'),optimize=True)


def main():
    (ROOT/"target").mkdir(exist_ok=True)
    banner()
    frames=[]
    with TemporaryDirectory(dir=ROOT/'target') as tmp:
        path=Path(tmp)/'score.dyh'
        for extra, caption, row in [
            ('','Dyro infers an immutable integer.',1),
            ('    score += 2\n','Updating score changes let to mut.',1),
            ('    score += 2\n','Both views now print the updated value.',2)
        ]:
            src='fn main():\n    score = 40\n'+extra+'    print(score)\n'
            path.write_text(src,encoding='utf-8')
            ai=cli('convert',path)
            projected=path.with_suffix('.dya')
            projected.write_text(ai,encoding='utf-8')
            output=cli('run',projected)
            assert output==('42' if extra else '40')
            frames.append(projection(src,ai,output,caption,row))
        animate('views',frames,[2700,2700,2700])
        example='examples/sum_even.dyh'
        out=Path(tmp)/'sum_even.dya'
        check=cli('check',example)
        cli('convert',example,'-o',out)
        result=cli('run',out)
        assert result=='12'
        commands=[('dyro check '+example,check),
                  ('dyro convert '+example+' -o sum_even.dya',''),
                  ('dyro run sum_even.dya',result)]
        animate('cli',[terminal(commands,k) for k in (0,1,2,4,5)],
                [900,1400,1800,1100,3400])


if __name__=='__main__':
    main()
