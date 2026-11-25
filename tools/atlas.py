from PIL import Image
from pathlib import Path
root = Path('Game/Data/Textures')
for stem,filename in [('surface','noise.jpg'),('bump','noisenormal.jpg'),('lamps','lights.jpg'),('caution','caution.jpg')]:
    Path('assets/'+stem+'.rgba').write_bytes(Image.open(root/filename).convert('RGBA').tobytes())
for name in ("graph","noise"):
    image=Image.open(root/(name+".jpg")).convert("RGBA").resize((256,256))
    Path("assets/"+name+".rgba").write_bytes(image.tobytes())
