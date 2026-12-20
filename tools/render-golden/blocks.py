"""Fixture lines for crates/render/tests/fixtures/terrain-web-blocks.txt: the mean colour of every 32x32 block of
each chunk web-chunks.cjs dumped (web_<level>_<cx>_<cy>.rgba in each dump folder). Edit the list below, then:
python3 tools/render-golden/blocks.py OUT.txt"""
import sys
B=32; N=512
out=[]
for save,src,chunks in [("p892-sea-rect-t141","full-p892",["0_0_0","4_4_1","6_4_4","6_6_2","9_0_0"]),("p893-zoom-scout-t34","full-p893",["5_4_0","8_16_2"]),("rivers-towns","full-towns",["2_1_1","4_4_2","5_6_2","6_5_1","6_7_4","7_7_2","7_13_5","8_8_8","8_14_13"])]:
    for ch in chunks:
        d=open(f"{src}/web_{ch}.rgba","rb").read()
        amin=min(d[3::4])
        vals=[]
        for by in range(N//B):
            for bx in range(N//B):
                s=[0,0,0]
                for y in range(by*B,by*B+B):
                    r=(y*N+bx*B)*4
                    for x in range(B):
                        i=r+4*x
                        for c in range(3): s[c]+=d[i+c]
                vals+= [round(v/(B*B)) for v in s]
        lv,cx,cy=ch.split("_")
        out.append(f"{save} {lv} {cx} {cy} {bytes(vals).hex()}")
        print(save,ch,"alpha min",amin,file=sys.stderr)
open(sys.argv[1],"w").write("\n".join(out)+"\n")
