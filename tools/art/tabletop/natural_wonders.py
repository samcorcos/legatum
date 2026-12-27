"""Builds some of the tabletop's natural wonders anew inside the finished pack `assets/tabletop/wonders`.
usage: python3 tools/art/tabletop/natural_wonders.py [wonder ...]      with NumPy 2.4.6 and Pillow 13.0.0

The board samples its ground a unit apart, too coarse for a cliff. So the cliffs and the water of these wonders are a
model, and the ground lies hidden behind and under it. Every surface is drawn from numbers here, over the 2D map's own
ground textures. The 2D map's paintings (app/public/wonders) were looked at, never copied. The trees are the map's own
(`assets/tabletop/trees`)."""
import sys
from bay import halong
from canyon import canyon
from causeway import causeway
from falls import victoria
from iguazu import iguazu
from mountains import fuji, uluru
from reef import reef
from wonder_kit import Pack

BUILT = {'VictoriaFalls': victoria, 'GrandCanyon': canyon, 'IguazuFalls': iguazu, 'Uluru': uluru, 'MountFuji': fuji, 'HaLongBay': halong, 'GiantsCauseway': causeway, 'GreatBarrierReef': reef}
if __name__ == '__main__':
    pack = Pack()
    for name in sys.argv[1:] or BUILT:
        BUILT[name](pack)
    pack.save()
