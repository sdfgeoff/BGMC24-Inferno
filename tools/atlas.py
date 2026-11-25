from PIL import Image, ImageDraw, ImageFont
from pathlib import Path
root = Path('Game/Data/Textures')
atlas = Image.new('RGBA',(512,512))
for i,name in enumerate(['noise.jpg','lights.jpg','caution.jpg','noisenormal.png']):
    im=Image.open(root/name).convert('RGB').resize((256,256),Image.Resampling.LANCZOS)
    atlas.paste(im,(i%2*256,i//2*256))
Path('assets/walls.rgba').write_bytes(atlas.tobytes())
im=Image.new('RGBA',(512,256));draw=ImageDraw.Draw(im);font=ImageFont.truetype(str(root/'Squares.ttf'),24)
for i in range(95):
    ch=chr(32+i);tile=Image.new('L',(64,40));d=ImageDraw.Draw(tile);d.text((1,0),ch,fill=255,font=font,anchor='lt');box=tile.getbbox()
    if box:
        shape=tile.crop(box);shape.thumbnail((25,25));im.paste((255,255,255,255),((i%16)*32+2,(i//16)*40+7,(i%16)*32+2+shape.width,(i//16)*40+7+shape.height),shape)
im.putpixel((510,254),(255,255,255,255));Path('assets/type.rgba').write_bytes(im.tobytes())
