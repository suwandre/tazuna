"""Cuts the site's fonts down to what it writes: `uv run --with fonttools --with brotli python cut.py FONT OUT UNICODES axis=value ...`

From desktop/node_modules, with T = U+20-7E,U+A0,U+A9,U+D7,U+2013,U+2014,U+2018,U+2019,U+201C,U+201D,U+2026,U+2190-2193,U+2212,U+2318,U+21E7:
  @fontsource-variable/source-serif-4 (latin-opsz-normal)  serif-display T opsz=60 wght=400, serif-text T opsz=20 wght=400
  geist (Geist-Variable.ttf)                               sans T wght=400:600
  geist (GeistMono-Variable.ttf)                           mono T,U+2500-257F,U+2580-259F,U+2301,U+25B8,U+203A,U+2713 wght=400
kanji.woff2 is Shippori Mincho's two characters of the name, from Google Fonts. All of them are under the SIL Open Font License."""
import sys
from fontTools.ttLib import TTFont
from fontTools.varLib import instancer
from fontTools import subset
src,out,uni,*ax=sys.argv[1:]
f=TTFont(src); print(src.split('/')[-1],[(a.axisTag,a.minValue,a.maxValue) for a in f['fvar'].axes])
lim={}
for a in ax:
    k,v=a.split('='); lim[k]=tuple(map(float,v.split(':'))) if ':' in v else float(v)
o=subset.Options(); o.flavor='woff2'; o.layout_features=['kern','liga','tnum','lnum','ccmp','locl','mark','calt']; o.notdef_outline=True
s=subset.Subsetter(o); s.populate(unicodes=subset.parse_unicodes(uni.replace('U+',''))); s.subset(f)
import io; b=io.BytesIO(); f.flavor=None; f.save(b); b.seek(0); f=TTFont(b)
f=instancer.instantiateVariableFont(f,lim); f.flavor='woff2'; f.save(out)
