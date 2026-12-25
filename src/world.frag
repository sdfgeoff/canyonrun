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
const vec3 sun=vec3(-0.52,0.74,-0.424);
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
 if(M.x<-.5){
 float rip=noise(P.xz*vec2(.55,3.)+vec2(time*.6,0.));
 n=normalize(vec3(.13*(rip-.5),1.,.19*(rip-.5)));
 base=mix(C,fog,.42*pow(1.-abs(v.y),3.))+rip*rip*rip*.10;rough=.19;
 }else if(M.x<0.){
 float strata=noise(vec2(P.z*.018,P.y*.64+sin(P.z*.04)+P.x*.035));
 base*=.37+.79*strata+.36*noise(P.xz*.52+P.y);
 base*=smoothstep(-6.,15.,P.y)*.48+.52;
 }
 vec3 rgb=base*(.21+.21*n.y+vec3(.08,.11,.18))+shade(n,v,sun,base,metal,rough)*vec3(4.,3.5,3.);
 rgb+=fog*(.018+metal*.65)*pow(1.-max(dot(n,v),0.),3.);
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
 rgb+=C*max(0.,M.y);
 float haze=1.-exp(-pow(length(eye-P)/445.,2.1));
 rgb=mix(rgb,fog*.78,haze);
 color=vec4(pow(clamp((rgb*(2.51*rgb+.03))/(rgb*(2.43*rgb+.59)+.14),0.,1.),vec3(.4545)),1.);
}
