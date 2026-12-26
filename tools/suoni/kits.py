from dsp import *
# materia -> (attacco, corpo, briciole): registrazioni vere, rallentate o accelerate
PLK=['im:plank-medium-%d'%i for i in range(1,6)]; WL=['im:wood-light-%d'%i for i in range(1,6)]; WH=['im:wood-heavy-%d'%i for i in range(1,6)]
MIN=['im:mining-%d'%i for i in range(1,6)]; STO=['fo:stone-hit-%d'%i for i in range(1,6)]; ROK=['fo:rock-hit-1','fo:rock-hit-2','fo:stones-hit-1','fo:stones-hit-2']
SNO=['ft:snow-%d'%i for i in range(1,6)]; PH=['im:punch-heavy-%d'%i for i in range(1,6)]; PM=['im:punch-medium-%d'%i for i in range(1,6)]; SOF=['im:soft-heavy-%d'%i for i in range(1,6)]
GL=['im:glass-light-%d'%i for i in range(1,6)]; GM=['im:glass-medium-%d'%i for i in range(1,6)]; GH=['im:glass-heavy-%d'%i for i in range(1,6)]
SW=['fo:sword-%d'%i for i in range(1,10)]; SST=['fo:sword-stone-%d'%i for i in range(1,5)]; PLT=['fo:plates-hit-%d'%i for i in range(1,11)]
MH=['im:metal-heavy-%d'%i for i in range(1,6)]; PLH=['im:plate-heavy-%d'%i for i in range(1,6)]; TIN=['im:tin-medium-%d'%i for i in range(1,6)]
LEA=['fo:handle-small-leather','fo:handle-small-leather-2','fo:drop-leather','fo:cloth-2']; DRI=['fo:drip-%d'%i for i in range(1,5)]; WAT=['fo:sink-water-1','fo:sink-water-2']
GRA=['ft:grass-%d'%i for i in range(1,6)]; CON=['ft:concrete-%d'%i for i in range(1,6)]; LAT=['do:metal-latch','ui:switch-4','ui:switch-5','ui:switch-8','ui:switch-12']; GEN=['im:generic-light-%d'%i for i in range(1,6)]
c=lambda l,i: l[i%len(l)]
S={
 # secco: tutto attacco, coda tagliata, molto dettaglio in alto
 'A':dict(att=9,sus=-14,drv=1.5,sub=.55,top=1.25,mid=1.0,mech=.35,room=(.12,5000,.10),len=.75,crush=None,gap=0),
 # inchiostro: un bordo netto, corpo nero e pesante, grana, coda scura del cantiere
 'B':dict(att=6,sus=-4,drv=3.2,sub=1.15,top=.75,mid=1.15,mech=.25,room=(.55,1500,.30),len=1.15,crush=(17000,9),gap=.018),
 # ferraglia: gli scatti della macchina davanti a tutto
 'C':dict(att=8,sus=-9,drv=2.0,sub=.75,top=1.0,mid=.9,mech=1.15,room=(.22,3200,.16),len=.9,crush=None,gap=0),
}
def fin(x,s,p=.95,room=True,drv=1.0,wet=1.0):
    # meno scatola a 350, piu' presenza dove l'orecchio sente il croccante
    x=peq(peq(peq(x,330,-6),1700,4),4200,4.5*s['top'],.7)
    x=snap(x,s['att'],s['sus']); x=drive(x/(abs(x).max()+1e-9),s['drv']*drv)
    if s['crush']: h=s['crush']; x=.55*x+.45*crush(x,*h)
    hi=bp(np.tanh(bp(x,2500)*5),5500)*.10*s['top']; x=x+hi
    if room: t,f,w=s['room']; x=room_(x,t*(.5+.5*wet),f,w*wet)
    return norm(bp(x,28),p)
room_=room
def shot(s,i,q):
    k=1-.035*(i%3)-.05*q; L=s['len']
    l=[(tick(),1.0*s['top'],0),
       (dec(bp(get(c(['pc:38','ac:36','sp:bd_tek','pc:36'],i),1.55*k),70),.030*L),1.0,0),
       (dec(get(c(['sp:sn_dub','sp:drum_snare_hard'],i),1.15*k),.026*L*(1+q)),.85*s['mid'],.0005),
       (dec(get(c(PLH,i),1.5*k),.028*L),.7,.001),
       (dec(bp(get(c(PLT,i),1.0*k),2500),.018),.55*s['top'],.0),
       (sub(170*k,58,42,.034*L*(1+.5*q),.25),.9*s['sub'],0),
       (steam(.030+.05*q,5200,1800,30),(.22+.35*q),.012),
       (get(c(LAT,i),.95),.55*s['mech'],.030),(dec(get(c(SW,i),.8),.012),.35*s['mech'],.046)]
    return fin(mix(*l),s,.9,wet=.4)
def punch(s,i):
    k=1-.03*i; L=s['len']; g=s['gap']
    l=[(get(c(LAT,i),.7),.35,0),(tick(8000,.002),1.3,g),(get('sp:drum_bass_hard',1.25*k),1.0,g),(dec(get('sp:sn_dolf',.75*k),.07*L),.9*s['mid'],g),
       (dec(get(c(['sc:explosion-crunch-1','sc:explosion-crunch-4'],i),1.3*k),.12*L),.8,g+.002),(dec(get(c(PLH,i),.72*k),.06*L),.8,g+.001),
       (dec(bp(get(c(PLT,i),.6*k),1800),.03),.6*s['top'],g),(sub(150*k,36,17,.13*L,.7),1.35*s['sub'],g),
       (steam(.10,3000,700,14),.35,g+.03),(get(c(MH,i),.8),.9*s['mech'],g+.105),(get('do:metal-latch',.75),.7*s['mech'],g+.125),(get(c(SW,i),.6),.5*s['mech'],g+.18)]
    return fin(mix(*l),s,.97,drv=1.3)
def flesh(s,i):
    k=1.0+.05*((i*3)%5-2)
    l=[(tick(6000,.0015),.5*s['top'],0),(dec(get(c(PM,i),1.5*k,at=.2),.04),1.0,0),(dec(get(c(SNO,i),1.5*k,at=.12),.045),.75,.001),(dec(bp(get(c(LEA,i),1.3*k,at=.2),900),.03),.55*s['top'],.002),
       (get(c(DRI,i),.8*k,dur=.04),.30,.014),(sub(190,70,50,.022,.12),.5*s['sub'],0)]
    return fin(mix(*l),s,.9,wet=.4)
def meat(s,i):
    k=1-.04*i; g=s['gap']*.6
    l=[(tick(),.8,g),(get(c(PH,i),.95*k),1.1,g),(dec(get(c(SNO,i),.85*k,at=.12),.10),1.0,g),(dec(get(c(PLK,i),1.2*k),.04),.8,g+.002),(dec(bp(get('fo:chop',.8*k),500),.05),.8*s['top'],g),
       (dec(get(c(LEA,i),.6*k,at=.2),.09),.5,g+.01),(grains(DRI,7,.18,(.5,1.0),.12,.05,i),.35,g+.03),(sub(130,42,26,.07*s['len'],.4),1.0*s['sub'],g)]
    return fin(mix(*l),s,.95,drv=1.2)
def bone(s,i):
    k=1+.06*(i%4-1.5)
    l=[(tick(),1.0*s['top'],0),(dec(get(c(WL,i),1.6*k),.03),1,0),(dec(get(c(PLK,i),1.8*k),.03),.8,.001),(dec(get('fo:chop',1.3*k),.02),.8,.004),(grains(ROK+['fo:chop'],5,.07,(1.3,2.2),.04,.02,i),.6,.012)]
    return fin(mix(*l),s,.85,wet=.4)
def snapb(s,i):
    k=1-.05*i
    l=[(tick(),1.2,0),(get(c(PLK,i),.95*k),1,0),(dec(get('fo:chop',.7*k),.05),1.0,.001),(dec(get(c(SNO,i),1.1*k,at=.12),.07),.9,.004),(get(c(WL,i),1.3*k),.7,.022),(grains(ROK+WL,9,.14,(1.1,2.0),.09,.03,i),.6,.02),(sub(140,60,30,.04,.2),.7*s['sub'],0)]
    return fin(mix(*l),s,.92)
def stone(s,i,big=0):
    k=(1-.25*big)*(1+.05*(i%5-2))
    l=[(tick(),.9*s['top'],0),(dec(get(c(STO,i),1.25*k),.05),1,0),(dec(get(c(ROK,i),1.1*k),.03),1.0,.0005),(dec(bp(get(c(SST,i),.9*k),2500),.016),.35*s['top'],0),
       (grains(ROK,8+8*big,.12+.15*big,(1.4,2.6),.07+.1*big,.025,i),.55,.018),(sub(150,60,40,.03,.2),.6*s['sub'],0),(dec(bp(noise(.2),500,5000),.03),.25,.002)]
    return fin(mix(*l),s,.9,wet=.4)
def wood(s,i,big=0):
    k=(1-.25*big)*(1+.05*(i%5-2))
    l=[(tick(),.8*s['top'],0),(get(c(PLK,i),1.15*k),1,0),(dec(get(c(WL,i),1.25*k),.05),.8,.0005),(dec(get('fo:chop',1.0*k),.03),.7,.001),(grains(['fo:chop']+WL+['ui:switch-10'],6+10*big,.09+.2*big,(1.3,2.4),.06+.1*big,.03,i),.55,.014),(sub(130,65,40,.03,.2),.5*s['sub'],0)]
    return fin(mix(*l),s,.88,wet=.4)
def glass(s,i,big=0):
    k=1+.05*(i%5-2)
    l=[(tick(),1,0),(dec(get(c(GH,i),1.5*k),.03),.9,0),(dec(get(c(PLT,i),1.35*k),.03),.7*s['top'],0),(grains(GL+GM+PLT,10+26*big,.13+.4*big,(1.3,2.6),.07+.18*big,.035,i),.8,.006)]
    if big: l+=[(sub(120,50,30,.05,.3),.7*s['sub'],0),(dec(bp(noise(.4),4000,None),.06),.4,0)]
    return fin(mix(*l),s,.85,wet=.4)
def metal(s,i):
    k=1+.05*(i%5-2)
    l=[(tick(),1,0),(get(c(MH,i),1.1*k),1,0),(dec(get(c(PLH,i),1.3*k),.05),.8,0),(dec(get(c(SW,i),.7*k),.02),.6*s['top'],0),(sub(170,80,40,.025,.15),.6*s['sub'],0)]
    return fin(mix(*l),s,.88,wet=.4)
def goo(s,i):
    k=1-.06*(i%3); l=[(dec(get(c(PM,i),1.1*k,at=.2),.06),1,0),(dec(get(c(LEA,i),.8*k,at=.2),.06),.7,.003),(grains(DRI,6,.12,(.5,1.1),.08,.05,i),.5,.01),(dec(get(c(SNO,i),1.2,at=.12),.05),.5,0)]
    return fin(mix(*l),s,.8,wet=.4)
def dirt(s,i): return fin(mix((get(c(GRA,i),1),1,0),(dec(get(c(SNO,i),1.2,at=.12),.05),.8,0),(sub(110,55,30,.03,.15),.5*s['sub'],0)),s,.75,wet=.4)
def gore(s,i):
    "uccisione: vuoto, schianto croccante, massa, pezzi che ricadono"
    k=1-.05*i; g=s['gap']*1.4; L=s['len']
    l=[(tick(8000,.002),1.4,g),(get(c(PH,i),.75*k),1.2,g),(dec(get('sp:bd_fat',.9*k),.12),.8,g),(get(c(PLK,i),.75*k),.9,g+.002),(dec(get('fo:chop',.6*k),.07),1.0*s['top'],g+.001),
       (dec(get(c(SNO,i),.65*k,at=.12),.16*L),1.2,g+.004),(dec(get(c(SNO,i+1),1.3*k,at=.12),.06),.8,g+.03),(dec(bp(get(c(WAT,i),1.3*k),700),.07),.55,g+.012),
       (grains(ROK+WL+['fo:chop'],10,.22,(.8,1.7),.12,.04,i),.55,g+.03),(grains(DRI+LEA[:2],8,.40,(.5,1.0),.25,.06,i+9),.35,g+.10),(sub(125*k,36,18,.11*L,.6),1.35*s['sub'],g)]
    return fin(mix(*l),s,.98,drv=1.25)
def thud(s,i): return fin(mix((get(c(SOF,i),1.1),1,0),(get(c(CON,i),.9),.6,0),(sub(110,42,28,.06,.3),.9*s['sub'],0)),s,.9)
def swish(s,i,k=1.0):
    a=bp(get(c(['fo:draw-knife-1','fo:draw-knife-3','fo:sword-slide-3','fo:draw-knife-2'],i),1.5*k,at=.1,dur=.22),900); b=get(c(['fo:woosh-1','fo:woosh-3','fo:woosh-5','fo:woosh-8'],i),.42*k)
    return fin(mix((b,1,0),(a,.30*s['top'],.03),(get('sp:perc_swash',.8*k),.7,0)),dict(s,att=2,sus=0,drv=1.2),.7,wet=.4)
def boom(s,i):
    k=1-.05*i; g=s['gap']*1.8; L=s['len']
    l=[(tick(7000,.003),1.4,g),(dec(get('sc:explosion-crunch-5',1.1*k),.40*L),1.1,g),(dec(get(c(['sc:explosion-crunch-1','sc:explosion-crunch-2'],i),.95*k),.35*L),1.1,g),(dec(get('sp:sn_dub',.6*k),.10),.9,g),
       (get('sp:drum_bass_hard',.8*k),1,g),(dec(get(c(MIN,i),.8*k),.2),.8,g+.01),(grains(ROK+STO+PLK,24,.9,(.7,1.5),.4,.06,i),.6,g+.09),(sub(110*k,27,9,.28*L,1.4),1.5*s['sub'],g),(dec(bp(noise(1.2),200,2500),.25*L),.35,g)]
    return fin(mix(*l),s,1.0,drv=1.4)
def latch(s,i): return fin(mix((get(c(LAT,i),.8),1,0),(get(c(MH,i),1.3),.7,.004)),s,.6,room=False)
def crumble(s,i): return fin(mix((grains(ROK+STO+GRA,40,.6,(.7,1.6),.25,.06,i),1,0),(dec(bp(noise(.8),150,1800),.18),.3,0)),s,.8)
def collapse(s,i): return fin(mix((get(c(MIN,i),.6),1,0),(grains(ROK+STO+PLK+WH,70,1.2,(.5,1.3),.5,.09,i),1,0),(sub(80,30,8,.3,1.2),1*s['sub'],0)),s,.95)
def vent(s,i): return fin(mix((tick(),.8,0),(steam(.22,6500,1400,5),1,0),(sub(120,45,20,.07,.4),.7,0),(get(c(LAT,i),.7),.5,0)),s,.85)
def pop(s,i):
    "la crosta che si stacca: strappo, vuoto, schiocco; nessuna nota"
    k=1+.07*(i%4-1.5)
    l=[(dec(bp(get(c(LEA,i),1.2*k,at=.2,dur=.06),600),.03),.5,0),(tick(),1.1,.045),(dec(get(c(SNO,i),1.4*k,at=.12),.06),.8,.045),(dec(get(c(PM,i),1.7*k,at=.2),.04),.8,.045),(dec(get('fo:chop',1.2*k),.03),.8,.046),(sub(210,70,45,.03,.2),.9*s['sub'],.045)]
    return fin(mix(*l),s,.92,wet=.4)
def burst(s,i):
    k=1+.08*(i%5-2)
    l=[(tick(),1.0,0),(dec(get(c(PM,i),1.35*k,at=.2),.05),1.0,0),(dec(get(c(SNO,i),1.2*k,at=.12),.05),.9,.001),(steam(.035,5200*k,2200,24),.45,.004),(sub(180*k,60,40,.035,.2),.8*s['sub'],0),(grains(DRI,4,.10,(.6,1.2),.07,.04,i),.3,.03)]
    return fin(mix(*l),s,.9,wet=.4)
def splash(s,i):
    k=1-.06*i
    l=[(tick(),1.1,0),(get(c(PH,i),.8*k),1.1,0),(dec(get(c(SNO,i),.7*k,at=.12),.13),1.1,.002),(dec(bp(get(c(WAT,i),1.1*k),500),.12),.7,.008),(grains(DRI+GRA,16,.5,(.5,1.1),.25,.06,i),.5,.06),(sub(130*k,40,22,.09,.5),1.2*s['sub'],0)]
    return fin(mix(*l),s,.96,drv=1.2)
def kit(n):
    s=S[n]; V=lambda f,m,*a:[f(s,i,*a) for i in range(m)]
    return {'Boiler(0)':V(shot,6,0),'Boiler(1)':V(shot,6,.5),'Boiler(2)':V(shot,6,1.0),'Punch':V(punch,3),'Flesh':V(flesh,6),'Meat':V(meat,4),'Bone':V(bone,5),'Snap':V(snapb,4),
     'Stone':V(stone,6),'Concrete':V(stone,6,.5),'Salt':V(glass,5),'Wood':V(wood,6),'Splinter':V(wood,4,1),'Glass':V(glass,6),'Shatter':V(glass,4,1),'Metal':V(metal,5),'Goo':V(goo,5),'Dirt':V(dirt,5),
     'Gore':V(gore,4),'Thud':V(thud,4),'Swish':V(swish,4),'Heave':V(swish,3,.7),'Slam':V(stone,3,1),'Boom':V(boom,3),'Latch':V(latch,3),'Drum':V(latch,3),'Crumble':V(crumble,3),'Collapse':V(collapse,2),'Vent':V(vent,2),
     'Pop':V(pop,8),'Burst':V(burst,7),'Splash':V(splash,3)}
