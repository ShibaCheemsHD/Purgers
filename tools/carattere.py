"""Disegna il carattere "Purgers": blocchi di ghisa con le aperture a sesto acuto dello sportello.

Servono shapely e fonttools. Scrive assets/Purgers.ttf.
"""
import math
from shapely.geometry import Polygon, box, LineString
from shapely.ops import unary_union as U
from shapely import affinity
H=700; L=132; R=164; T=118; B=128   # altezza, montanti, traverse
def P(*p): return Polygon(p)
def arc(cx,cy,r,a0,a1,n=14):
    return [(cx+r*math.cos(math.radians(a0+(a1-a0)*i/n)),cy+r*math.sin(math.radians(a0+(a1-a0)*i/n))) for i in range(n+1)]
def lan(x0,x1,y0,tip,rise=2.1,off=0.0):
    """finestra a sesto acuto: base y0, punta in alto; off sposta la punta"""
    w=(x1-x0)/2; m=(x0+x1)/2+off*w; h=min(w*rise,tip-y0); s=tip-h
    def side(xa):
        # arco con tangente verticale in (xa,s) che arriva a (m,tip)
        d=m-xa; a=abs(d); r=(a*a+h*h)/(2*a); sg=1 if d>0 else -1; cx=xa+sg*r
        t=math.atan2(h,r-a)
        return [(cx-sg*r*math.cos(t*i/14), s+r*math.sin(t*i/14)) for i in range(15)]
    return Polygon([(x0,y0)]+side(x0)+side(x1)[::-1][1:]+[(x1,y0)])
def dn(g,h=H): return affinity.scale(g,1,-1,origin=(0,h/2))
def flip(g,w): return affinity.scale(g,-1,1,origin=(w/2,0))
def slab(w,h=H,y=0): return box(0,y,w,y+h)
G={}
W=440
def cut(a,*b): return a.difference(U(list(b)))
# sagome: spalle a sesto ribassato
def dome(w,h=H,rise=0.80,off=0.08): return lan(0,w,0,h,rise,off)
def boat(w,h=H,rise=0.80,off=0.08): return dn(dome(w,h,rise,off),h)
def both(w,rise=0.66): return dome(w,rise=rise).intersection(boat(w,rise=rise))
o=both(W)
G['O']=(cut(o,lan(L,W-R,B,H-T+10)),W)
G['Q']=(U([G['O'][0],P((230,170),(330,170),(W+34,-70),(W-90,-70))]),W+10)
G['0']=(cut(o,lan(L,W-R,B,H-T+10)),W)
D=dome(W).intersection(U([box(W/2,0,W,H),box(0,0,W/2,H)]))
d=U([box(0,0,L+60,H),both(W,0.55)])
G['D']=(cut(d,lan(L,W-R,B,H-T+4,off=-0.1)),W)
G['C']=(cut(o,lan(L,W-R,B,H-T+10),box(W-R-4,250,W,455)),W-6)
G['G']=(cut(o,lan(L,W-R,B,H-T+10),box(W-R-4,392,W,480)).union(box(W/2+18,270,W,392)),W)
G['A']=(cut(dome(W+10,rise=1.15),lan(L,W+10-R,290,H-T-14,1.9),box(L,-9,W+10-R,172)),W+10)
G['N']=(cut(dome(W+6,rise=0.8,off=0.1).union(box(0,0,60,H)).convex_hull,lan(L,W+6-R,-9,H-T-10)),W+6)
G['U']=(cut(boat(W,rise=0.8,off=-.1).union(box(W-60,0,W,H)).convex_hull,dn(lan(L,W-R,-9,H-B+4))),W)
wm=640; a=L; b=(wm-L-R-128)/2
m=dome(L+b+128,rise=.8).union(box(0,0,60,H)).convex_hull.union(affinity.translate(dome(wm-L-b,rise=.8),L+b,0))
G['M']=(cut(m,lan(L,L+b,-9,H-T-10),lan(L+b+128,wm-R,-9,H-T-10)),wm)
G['W']=(cut(dn(m),dn(lan(L,L+b,-9,H-T-10)),dn(lan(L+b+128,wm-R,-9,H-T-10))),wm)
G['H']=(cut(slab(W+4),lan(L,W+4-R,-9,304,1.9),box(L,418,W+4-R,H+9)),W+4)
G['I']=(slab(156),156)
G['E']=(cut(slab(380),box(L+14,418,400,H-T),box(L+14,B,400,302),P((352,298),(400,298),(400,422),(330,422))),380)
G['F']=(cut(slab(372),box(L+14,412,400,H-T),box(L+14,-9,400,294),P((340,290),(400,290),(400,420),(318,420))),366)
G['L']=(cut(slab(362),box(L+14,B+8,400,H+9)),358)
G['T']=(cut(slab(412),box(-9,-9,132,H-T-6),box(288,-9,430,H-T-6)),412)
G['J']=(cut(boat(350,rise=.7).union(box(175,300,350,H)),box(-9,232,350-R,H+9),dn(lan(L-6,350-R,-9,H-B+4))),350)
def bowl(w,y0,y1,rise=.62):
    h=y1-y0; g=dome(w,h,rise,-.2).intersection(boat(w,h,rise,-.2)).union(box(0,0,w*.45,h)); return affinity.translate(g,0,y0)
G['P']=(cut(U([box(0,0,L+14,H),bowl(420,262,H)]),lan(L+10,420-R+8,262+T-8,H-T+12,1.7)),416)
G['R']=(cut(U([box(0,0,L+10,H),bowl(430,282,H),P((150,300),(330,330),(452,0),(268,0))]),lan(L+8,430-R+8,282+T-14,H-T+14,1.7)),446)
G['B']=(cut(U([bowl(418,330,H),bowl(442,0,392)]),lan(L+6,418-R+8,330+88,H-T+16,1.5),lan(L+6,442-R,B-8,302,1.5)),440)
G['V']=(P((0,H),(158,H),(236,232),(300,H),(452,H),(306,0),(146,0)),446)
G['Y']=(U([P((0,H),(156,H),(228,430),(292,H),(444,H),(310,262),(136,262)),box(144,0,304,300)]),440)
G['X']=(U([P((0,H),(174,H),(456,0),(276,0)),P((286,H),(444,H),(166,0),(0,0))]),454)
G['K']=(U([box(0,0,L+14,H),P((262,H),(432,H),(262,356),(110,300),(120,392)),P((150,424),(268,452),(458,0),(276,0))]),452)
G['Z']=(U([box(0,H-T-4,400,H),box(0,0,408,B),P((228,H-60),(400,H-60),(400,H-T-10),(180,60),(0,60),(0,B+10))]),406)
# S: due finestre orizzontali tagliate nel blocco
s=both(420,rise=.42)
G['S']=(cut(s,box(L+4,414,430,H-T+2).difference(box(420-R+4,H-T-52,430,H)),box(-9,B,420-R,296).difference(box(-9,0,L-4,B+58)),P((420-R+4,400),(440,372),(440,H-T-52),(420-R+4,H-T-52))),420)
# numeri
G['1']=(U([box(110,0,276,H),P((0,H-206),(0,H-88),(124,H),(150,H),(150,H-170))]),284)
q=dome(410,rise=.7).intersection(box(0,300,410,H))
hook=cut(q,lan(L,410-R+4,250,H-T+8,1.6),box(-9,250,L+60,H-226),box(L-1,250,410-R+4,440))
G['2']=(U([hook,box(0,0,414,B),P((410-R+4,470),(410,470),(410,372),(200,B-9),(0,B-9),(0,150))]),412)
G['3']=(cut(U([bowl(406,330,H),bowl(422,0,392)]),lan(L,406-R+4,418,H-T+14,1.5),lan(L,422-R,B-8,296,1.5),box(-9,196,L+30,H-196).difference(box(L-12,304,400,410))),420)
G['4']=(cut(U([P((196,H),(396,H),(396,0),(236,0),(236,B+4),(0,B+4),(0,262),(196,H)),box(230,B+4,452,B+4+118)]),P((126,252),(240,252),(240,540))),448)
G['5']=(cut(U([box(0,360,392,H),bowl(416,0,470,.42)]),box(L,486,430,H-T),box(L-4,B-6,416-R,356).intersection(U([lan(L-4,416-R,B-6,356,.8)])),box(-9,206,L+20,360)),414)
G['6']=(cut(o,lan(L,W-R,B,352,1.5),box(L,452,W+9,H-T+4).difference(box(W-R,H-T-58,W+9,H)),P((W-R-1,440),(W+9,408),(W+9,H-T-58),(W-R-1,H-T-58))),W)
G['9']=(affinity.rotate(G['6'][0],180,origin=(W/2,H/2)),W)
G['9']=(cut(o,lan(L,W-R,348,H-T+8,1.5),box(-9,B,W-R,246).difference(box(-9,0,L-4,B+54))),W)
G['7']=(cut(slab(396),P((-9,-9),(78,-9),(232,H-T-6),(-9,H-T-6)),P((252,-9),(420,-9),(420,H-T-20),(396,H-T-20))),386)
G['8']=(cut(U([affinity.translate(dome(416,370,.42).intersection(boat(416,370,.3)),12,330),boat(W,392,.42).intersection(dome(W,392,.3))]),lan(L+8,416-R+16,420,H-T+14,1.5),lan(L,W-R,B-8,300,1.5)),W)
# segni
G['.']=(box(0,0,150,150),150)
G[',']=(P((0,150),(150,150),(150,20),(70,-110),(10,-110),(50,0),(0,0)),150)
G[':']=(U([box(0,60,150,210),box(0,390,150,540)]),150)
G["'"]=(P((0,H),(140,H),(104,H-230),(36,H-230)),140)
G['-']=(box(0,282,250,404),250)
G['/']=(P((0,-60),(140,-60),(330,H+40),(190,H+40)),330)
G['!']=(U([P((0,H),(164,H),(130,230),(34,230)),box(8,0,156,146)]),164)
G['?']=(U([hook,P((410-R+4,470),(410,470),(410,390),(290,300),(290,206),(130,206),(130,340)),box(128,0,284,146)]),410)
G['+']=(U([box(0,290,380,410),box(130,160,250,540)]),380)
G['%']=(U([G['/'][0].buffer(0)]),330)
z=affinity.scale(cut(both(300,.5),lan(92,300-108,110,H-104)),1,.5,origin=(0,0))
G['%']=(U([affinity.translate(z,0,350),affinity.translate(z,380,0),P((150,-10),(270,-10),(530,H+10),(410,H+10))]),680)
G['x']=(U([P((0,470),(130,470),(330,140),(196,140)),P((200,470),(326,470),(134,140),(0,140))]),330)
G['(']=(P((190,H+40),(60,H-120),(0,H/2),(60,120),(190,-40),(240,0),(150,150),(118,H/2),(150,H-150),(240,H)),236)
G[')']=(flip(G['('][0],236),236)
G['·']=(box(0,280,140,420),140)
G['°']=(affinity.translate(z,0,350),270)
ACC={'À':('A','`'),'È':('E','`'),'É':('E','´'),'Ì':('I','`'),'Ò':('O','`'),'Ù':('U','`')}
def acc(b,k):
    g,w=G[b]; m=w/2
    t=P((m-120,H+190),(m+30,H+190),(m+70,H+50),(m-20,H+50))
    if k=='´': t=flip(t,w)
    return (U([g,t]),w)
for c,(b,k) in ACC.items(): G[c]=acc(b,k)
NAMES={}
def finish(g,r=9):
    g=g.buffer(0)
    g=g.buffer(-r,join_style=1,quad_segs=3).buffer(r,join_style=1,quad_segs=3)      # spigoli appena consumati
    return g
if __name__=='__main__':
    from fontTools.fontBuilder import FontBuilder
    from fontTools.pens.ttGlyphPen import TTGlyphPen
    fb=FontBuilder(1000,isTTF=True)
    order=['.notdef','space']; cmap={32:'space'}; gl={}; hm={}
    def draw(g):
        pen=TTGlyphPen(None)
        for p in (g.geoms if hasattr(g,'geoms') else [g]):
            if p.is_empty: continue
            for ring,cw in [(p.exterior,True)]+[(i,False) for i in p.interiors]:
                c=list(ring.coords)[:-1]
                if ring.is_ccw==cw: c=c[::-1]
                c=[(round(x),round(y)) for x,y in c]
                pen.moveTo(c[0]); [pen.lineTo(q) for q in c[1:]]; pen.closePath()
        return pen.glyph()
    e=TTGlyphPen(None).glyph(); gl['.notdef']=e; gl['space']=e; hm['.notdef']=(300,0); hm["space"]=(230,0)
    S=22
    for c,(g,w) in G.items():
        n='u%04X'%ord(c); order.append(n); cmap[ord(c)]=n
        g=affinity.translate(finish(g),S,0); gl[n]=draw(g); hm[n]=(round(w)+2*S,0)
    for c in list(G):
        lo=c.lower()
        if len(lo)==1 and ord(lo) not in cmap: cmap[ord(lo)]='u%04X'%ord(c)
    for a,b in [('’',"'"),('–','-'),('×','x')]: cmap[ord(a)]='u%04X'%ord(b)
    fb.setupGlyphOrder(order); fb.setupCharacterMap(cmap); fb.setupGlyf(gl)
    hm={n:(w,getattr(gl[n],'xMin',0) or 0) for n,(w,_) in hm.items()}
    fb.setupHorizontalMetrics(hm); fb.setupHorizontalHeader(ascent=900,descent=-140)
    fb.setupNameTable({'familyName':'Purgers','styleName':'Regular'})
    fb.setupOS2(sTypoAscender=900,sTypoDescender=-140,usWinAscent=920,usWinDescent=150,sCapHeight=700); fb.setupPost()
    fb.save('assets/Purgers.ttf')
