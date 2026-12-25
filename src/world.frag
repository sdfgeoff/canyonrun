#version 330 core
in vec3 P,N,C;
in vec2 M;
out vec4 color;
uniform vec3 eye,fog;
uniform vec4 rect;
uniform uvec4 bins[120];
uniform vec4 lights[32];
uniform vec3 power[32];
uniform float time;
uniform sampler2D rock,river;
uniform sampler2DShadow depthMap;
uniform mat4 shadowVP;
uniform bool reflection;
const vec3 sun=normalize(vec3(-.58,.82,-.37));
float lightVisibility(vec3 p){
 vec3 uv=(shadowVP*vec4(p,1.)).xyz*.5+.5;
 float fade=smoothstep(.42,.493,max(abs(uv.x-.5),abs(uv.y-.5)));
 if(fade>=1.)return 1.;
 float lit=0.;
 for(int x=-1;x<=1;x++)for(int y=-1;y<=1;y++)
 lit+=texture(depthMap,uv+vec3(vec2(x,y)/1536.,-.00012));
 return mix(lit/9.,1.,fade);
}
vec3 stone(vec3 p,vec3 n){
 vec3 w=pow(abs(n),vec3(5.));w/=max(dot(w,vec3(1.)),.001);
 p.y+=.45*sin(.087*p.z+.06*p.x)+.03*p.z;
 p/=24.;
 return w.x*texture(rock,vec2(p.z,-p.y)).rgb+w.z*texture(rock,vec2(p.x,-p.y)).rgb+w.y*texture(rock,p.xz).rgb;
}
float hash(vec2 p){return fract(sin(dot(p,vec2(127.1,311.7)))*43758.545);}
float noise(vec2 p){
 vec2 i=floor(p),u=fract(p);u=u*u*(3.-2.*u);
 return mix(mix(hash(i),hash(i+vec2(1,0)),u.x),mix(hash(i+vec2(0,1)),hash(i+1.),u.x),u.y);
}
vec3 shade(vec3 n,vec3 v,vec3 l,vec3 base,float metal,float rough){
 vec3 h=normalize(l+v);
 float nv=max(dot(n,v),0.001),nl=max(dot(n,l),0.),nh=max(dot(n,h),0.);
 float a=rough*rough;float a2=a*a;
 float d=nh*nh*(a2-1.)+1.;
 float k=(rough+1.)*(rough+1.)/8.;
 vec3 f0=mix(vec3(.04),base,metal);
 vec3 f=f0+(1.-f0)*pow(1.-max(dot(h,v),0.),5.);
 return nl*((1.-f)*(1.-metal)*base+f*a2/(4.*d*d*mix(nv,1.,k)*mix(nl,1.,k)+.00001))/3.14159;
}
void main(){
 vec3 v=normalize(eye-P),n=normalize(N),base=C;
 if(dot(n,v)<0.) n=-n;
 float metal=max(M.x,0.),rough=mix(.78,.22,sqrt(metal));
 if(reflection && (P.y<.05||M.x<-.5))discard;
 float vis=lightVisibility(P);
 vec3 reflected=vec3(0.);float fresnel=0.;
 if(M.x<-.5){
 vec2 uv=(gl_FragCoord.xy-rect.xy)/rect.zw;
 vec2 flow=P.xz*vec2(.75,2.6)-time*vec2(.12,1.25);
 float r=noise(flow)+.45*noise(flow*2.4+time)+.23*noise(flow*4.6);
 vec2 waves=vec2(noise(flow*.57+41.)-.5,r-.85);
 n=normalize(vec3(.18*waves.x,1.,.17*waves.y));
 reflected=texture(river,clamp(uv+waves*vec2(.026,.065),.001,.999)).rgb;
 fresnel=.11+.71*pow(1.-abs(v.y),3.);
 base=C*(.52+r*.5);
 if(M.y>0.){
 float crust=smoothstep(.65,.86,noise(P.xz*.42+time*.05)+r*.26);
 base*=mix(1.,.018,crust);fresnel*=.1;
 }
 rough=.16;
 }else if(M.x<0.){
 vec3 albedo=stone(P,n);
 vec3 grain=stone(P*2.41+15.,n);
 float h=dot(albedo,vec3(.4,.5,.1))+.25*grain.r;
 vec3 dx=dFdx(P),dy=dFdy(P);
 vec3 a=cross(dy,n),b=cross(n,dx);
 float det=dot(dx,a);
 n=normalize(n-sign(det)*.14*(dFdx(h)*a+dFdy(h)*b)/max(abs(det),.00001));
 if(C.r>C.g*1.8)base=albedo*(.64+grain.r)*C.r;
 else base*=.22+2.15*h;
 base*=.58+.42*smoothstep(0.,8.,P.y);
 rough=.89;
 }
 vec3 skyLight=mix(vec3(.075,.063,.065),vec3(.23,.31,.48),.5+.5*n.y);
 vec3 rgb=base*skyLight+shade(n,v,sun,base,metal,rough)*vec3(5.,4.25,3.35)*vis;
 if(M.x>=0.){
 vec3 refl=reflect(-v,n);
 rgb+=metal*mix(vec3(.085,.044,.03),fog*.7,smoothstep(-.15,.35,refl.y))*(.25+pow(1.-abs(dot(n,v)),3.));
 }
 if(!reflection){
 ivec2 tile=clamp(ivec2((gl_FragCoord.xy-rect.xy)/rect.zw*vec2(8,5)),ivec2(0),ivec2(7,4));
 int z=clamp(int(log2(1./gl_FragCoord.w)+2.),0,11);
 int b=tile.x+8*tile.y+40*z;
 uint mask=bins[b/4][b%4];
 for(int j=0;j<32 && mask!=0u;++j,mask>>=1u){
 if((mask&1u)==0u) continue;
 vec3 delta=lights[j].xyz-P;
 float att=max(0.,1.-length(delta)/lights[j].w);
 rgb+=shade(n,v,normalize(delta),base,metal,rough)*power[j]*att*att;
 }
 }
 rgb+=base*max(0.,M.y);
 if(reflection){color=vec4(rgb,1.);return;}
 rgb=mix(rgb,reflected,fresnel);
 float haze=1.-exp(-pow(length(eye-P)/515.,1.72));
 rgb=mix(rgb,mix(fog,vec3(.88,.79,.69),.48),haze);
 color=vec4(pow(clamp((rgb*(2.51*rgb+.03))/(rgb*(2.43*rgb+.59)+.14),0.,1.),vec3(.4545)),1.);
}
