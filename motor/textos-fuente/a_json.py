import json,sys,os
for f in sorted(os.listdir(sys.argv[1])):
    if f.endswith('.txt'):
        d={}
        for l in open(os.path.join(sys.argv[1],f),encoding='utf-8'):
            l=l.rstrip('\n')
            if l.strip():
                k,v=l.split('=',1); assert k not in d,(f,k); d[k]=v
        json.dump(d,open(os.path.join(sys.argv[2],f[:-3]+'json'),'w',encoding='utf-8'),ensure_ascii=False,indent=1)
        print(f,len(d))
