varying vec2 q;uniform vec4 P[33];uniform mat3 R;uniform float E,T,esc,cam,C,px;
 vec3 cielo(vec3 d){float a=smoothstep(.55,.95,dot(d,normalize(vec3(-.45,.75,.5)))),b=smoothstep(.72,.97,dot(d,normalize(vec3(.8,.15,.55)))),c=smoothstep(.6,.98,dot(d,normalize(vec3(.1,-.8,.45)))),e=smoothstep(.8,.97,dot(d,normalize(vec3(-.85,-.1,.4))));
  float f=.5+.5*sin(d.x*9.+T*.4)*sin(d.y*7.-T*.3);return vec3(.16,.13,.12)+vec3(.12)*max(d.y,0.)+vec3(1.9,1.8,1.65)*a+vec3(1.,1.25,1.7)*b+vec3(1.2,.75,.4)*c+vec3(.9,1.1,1.5)*e+vec3(.34,.28,.22)*f*f;}
 void main(){vec2 s=q*esc*cam;vec3 o=R*vec3(0.,0.,5.),d=R*normalize(vec3(s,-5.));float t0=-1e3,t1=1e3;vec3 n=vec3(0.);
  for(int i=0;i<33;i++){vec4 p=P[i];float k=dot(d,p.xyz),h=(p.w-dot(o,p.xyz))/k;if(k<0.){if(h>t0){t0=h;n=p.xyz;}}else t1=min(t1,h);}
  float g=t1-t0;if(g<=0.){discard;}vec3 p=o+d*t0;float bor=1e3;
  for(int i=0;i<33;i++){vec4 c=P[i];float r=c.w-dot(p,c.xyz),k=dot(c.xyz,n);if(k<.999)bor=min(bor,r/sqrt(1.-k*k));}
  vec3 inv=vec3(0.);float F=.06+.94*pow(1.-max(dot(-d,n),0.),5.);mat3 W=R;vec3 luz=cielo(reflect(d,n)*W)*F*1.3;
  vec3 r=refract(d,n,1./1.72),x=p,tr=vec3(1.,.9,.58)*(1.-F),ab=vec3(.08,.56,1.75);float nuc=0.;
  for(int j=0;j<6;j++){float te=1e3;vec3 m=vec3(0.);for(int i=0;i<33;i++){vec4 c=P[i];float k=dot(r,c.xyz);if(k>1e-4){float h=(c.w-dot(x,c.xyz))/k;if(h>1e-4&&h<te){te=h;m=c.xyz;}}}
   if(te>99.)break;float tc=clamp(dot(-x,r),0.,te);vec3 cc=x+r*tc;nuc+=exp(-dot(cc,cc)*11.)*dot(tr,vec3(.4));x+=r*te;tr*=exp(-ab*te);vec3 f=refract(r,-m,1.72);
   if(dot(f,f)>.01){float G=.07+.93*pow(1.-max(dot(f,m),0.),5.);luz+=tr*(1.-G)*cielo(f*W)*1.45;tr*=G;}r=reflect(r,-m);}
  luz+=tr*vec3(.5,.3,.12);luz+=vec3(1.,.68,.26)*(.14+nuc*(.12+E*.95));
  float ed=1.-smoothstep(0.,.011+px,bor);luz+=vec3(1.,.86,.58)*ed*(.42+E*.45);luz+=vec3(.55,.75,1.)*C*ed*.7;
  luz=luz/(1.+luz*.32);luz=pow(luz,vec3(.86));float al=smoothstep(0.,.05+px*3.,g);gl_FragColor=vec4(luz*al,al);}