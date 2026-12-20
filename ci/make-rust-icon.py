"""Rebuild original WSM Rust icon and Windows .res (design-time only)."""
import io, struct
from pathlib import Path
from PIL import Image, ImageDraw, ImageFilter

out=Path(__file__).resolve().parents[1]/"Rust"/"src"
S=768
scale=S/256
def xy(points): return [(round(x*scale),round(y*scale)) for x,y in points]
def rect(coords): return tuple(round(x*scale) for x in coords)
def solid(color): return Image.new("RGBA",(S,S),color)
def poly(im,points,color): ImageDraw.Draw(im).polygon(xy(points),fill=color)
def line(im,points,color,width): ImageDraw.Draw(im).line(xy(points),fill=color,width=round(width*scale),joint="curve")

# Midnight enamel tile, mint/blue glass facets and a negative-space VM door.
canvas=Image.new("RGBA",(S,S))
shadow=Image.new("RGBA",(S,S)); d=ImageDraw.Draw(shadow)
d.rounded_rectangle(rect((10,12,246,249)),radius=round(56*scale),fill=(0,7,19,145))
canvas.alpha_composite(shadow.filter(ImageFilter.GaussianBlur(5*scale)))
mask=Image.new("L",(S,S)); ImageDraw.Draw(mask).rounded_rectangle(rect((8,7,248,247)),radius=round(54*scale),fill=255)
bg=Image.new("RGBA",(S,S)); pix=bg.load()
for y in range(S):
 for x in range(S):
  t=(x+y)/(2*S); g=max(0,1-((x/S-.23)**2+(y/S-.2)**2)*2.8)
  pix[x,y]=(int(13+7*g),int(22+27*g+6*t),int(43+49*g+12*t),255)
bg.putalpha(mask);canvas.alpha_composite(bg)
d=ImageDraw.Draw(canvas)
d.rounded_rectangle(rect((9,8,247,246)),radius=round(53*scale),outline=(99,163,211,185),width=round(1.75*scale))
# Large luminous hexagonal enclosure, distinct from a generic Windows logo.
rim=[(128,28),(214,77),(214,179),(128,228),(42,179),(42,77)]
glow=Image.new("RGBA",(S,S));line(glow,rim+[rim[0]],(25,216,241,135),10);canvas.alpha_composite(glow.filter(ImageFilter.GaussianBlur(10*scale)))
poly(canvas,rim,(11,33,60,255))
line(canvas,rim+[rim[0]],(65,179,219,255),4)
line(canvas,[(42,77),(128,28),(214,77)],(143,234,248,255),4)
# Inner floating cube, a virtual machine contained in the outer frame.
t=[(128,52),(188,86),(128,121),(68,86)]
l=[(68,86),(128,121),(128,190),(68,156)]
r=[(128,121),(188,86),(188,156),(128,190)]
poly(canvas,t,(130,242,243,255));poly(canvas,l,(27,154,210,255));poly(canvas,r,(66,83,210,255))
line(canvas,[(68,86),(128,52),(188,86),(128,121),(68,86)],(192,255,251,255),3)
line(canvas,[(128,121),(128,190)],(110,224,246,255),3)
line(canvas,[(68,86),(68,156),(128,190),(188,156),(188,86)],(90,169,234,255),2.4)
# The dark open face reads as a VM window even at 24 pixels.
poly(canvas,[(83,110),(114,128),(114,161),(83,143)],(12,53,88,255))
line(canvas,[(85,111),(113,127)],(105,241,239,255),2.3)
poly(canvas,[(144,137),(173,120),(173,143),(144,160)],(162,205,255,245))
# Convert directly to standard PNG/DIB icon entries. No external resource compiler.
sizes=[256,128,64,48,32,24,16]
entries=[]
for n in sizes:
 im=canvas.resize((n,n),Image.Resampling.LANCZOS)
 if n==256:
  f=io.BytesIO();im.save(f,format="PNG",optimize=True);data=f.getvalue()
 else:
  raw=im.tobytes("raw","BGRA")
  xor=b"".join(raw[y*n*4:(y+1)*n*4] for y in reversed(range(n)))
  stride=((n+31)//32)*4
  andmask=bytearray(stride*n)
  pixels=im.load()
  for y in range(n):
   for x in range(n):
    if pixels[x,n-1-y][3]==0:andmask[y*stride+x//8]|=1<<(7-x%8)
  data=struct.pack("<IiiHHIIiiII",40,n,n*2,1,32,0,len(xor),0,0,0,0)+xor+andmask
 entries.append((n,data))
ico=struct.pack("<HHH",0,1,len(entries));offset=6+16*len(entries)
for n,data in entries:
 ico+=struct.pack("<BBBBHHII",n%256,n%256,0,0,1,32,len(data),offset);offset+=len(data)
ico+=b"".join(data for n,data in entries)
(out/"app.ico").write_bytes(ico)
def resource(typ,name,data,flags=0x1030,lang=0x409):
 header=struct.pack("<IIHHHHIHHII",len(data),32,0xffff,typ,0xffff,name,0,flags,lang,0,0)
 return header+data+b"\0"*((-len(data))%4)
group=struct.pack("<HHH",0,1,len(entries))
res=resource(0,0,b"",0,0)
for i,(n,data) in enumerate(entries,101):
 res+=resource(3,i,data)
 group+=struct.pack("<BBBBHHIH",n%256,n%256,0,0,1,32,len(data),i)
res+=resource(14,1,group)
(out/"app.res").write_bytes(res)
print("Original WSM icon and resource",len(ico),len(res))
