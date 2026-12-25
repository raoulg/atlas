# A page of Atlas with a grouping put into its data: a group is a node of the tree the page cuts its outline by, so names,
# numbers and lines are the page's own. The marks of a group are drawn on it afterwards (mark.js).
import json,sys
def load(p):
    s=open(p).read(); i=s.index('window.DATA = ')+14
    d,e=json.JSONDecoder().raw_decode(s,i)
    return s[:i],d,s[e:]
def put(d,proj,place,groups):
    o=d['projects'][proj]['outline']; inside=o['inside']
    took={}
    for name,holds in groups.items():
        gid=f'{place}.{name}'; inside[gid]=list(holds)
        for h in holds: took[h]=gid
    def out(ids):
        got=[]
        for i in ids:
            g=took.get(i)
            if g is None: got.append(i)
        return got
    for k in list(inside):
        if k in {f'{place}.{n}' for n in groups}: continue
        inside[k]=out(inside[k])
    gids=[f'{place}.{n}' for n in groups]
    if place in inside: inside[place]=inside[place]+gids
    tops=set(o['top']); o['top']=out(o['top'])+(gids if place not in tops else [])
    for p in o['pieces']:
        f=p['frames']
        for j,x in enumerate(f):
            if x in took:
                up=f[j+1:]; p['frames']=f[:j+1]+[took[x]]+[u for u in up if place.startswith(u) or u==place]; break
    without={}
    for h,g in took.items():
        up=h
        while '.' in up:
            up=up.rsplit('.',1)[0]
            if up==place: break
            without.setdefault(up,[]).append([h,g])
    return {'groups':{f'{place}.{n}':h for n,h in groups.items()},'without':without}
if __name__=='__main__':
    src,dst,proj,place,groups=sys.argv[1:6]
    a,d,z=load(src); m=put(d,proj,place,json.loads(groups))
    open(dst,'w').write(a+json.dumps(d,ensure_ascii=False).replace('</','<\\/')+';window.MOCK='+json.dumps(m)+(z if z.lstrip().startswith(';') else ';'+z))
