# Shot list for render.sh: one line per frame (shot, index, explode t, temp, lit, colour, finish, wall, camera).
def sm(x): x=max(0,min(1,x)); return x*x*(3-2*x)
J=[]
def add(shot,i,cam,t=1,temp=72,lit=1,col="chalk",fin="print",wall="light"): J.append(f"{shot} {i} {t} {temp} {lit:.3f} {col} {fin} {wall} {cam}")
for i in range(75):
    u=i/74; add("a",i,f"0,0,12,{30-6*sm(u)},0,{18+6*sm(u)},{330-50*sm(u)}",lit=sm((u-0.35)/0.4),wall="dark")
for i in range(120):
    u=i/119; add("b",i,f"0,0,{35-20*sm(u)},{52-14*sm(u)},0,{-25+45*sm(u)},{470-160*sm(u)}",t=sm((u-0.08)/0.8),lit=1)
for i in range(90):
    u=i/89; add("c",i,f"0,0,12,32,0,{-40+80*sm(u)},300")
cols=["chalk","sage","clay","fog","ink"]
for i in range(120):
    u=i/119; add("d",i,f"0,0,12,26,0,{14+10*u},{285-20*u}",col=cols[min(4,i//24)])
for k,c in enumerate(["silver","walnut"]):
    for i in range(45):
        u=i/44; add("e",k*45+i,f"0,0,14,{34-8*u},0,{-20+12*u},{300-40*u}",col=c,fin="cnc",wall="dark")
for i in range(60):
    u=i/59; add("f",i,f"0,{3*sm(u)},26,{12-12*sm(u)},0,0,{150-55*sm(u)}",temp=68+round(4*sm(i/45)))
print("\n".join(J))
