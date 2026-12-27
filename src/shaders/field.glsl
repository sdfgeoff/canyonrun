// Alpha is a palette coordinate. Interpolate decoded neighbours so a seam
// between layers 0 and 4 never visits layers 1, 2, 3.
uniform sampler2DArray fieldTiles,fieldDetail;
vec2 fieldBump;
uniform sampler2D fieldMap, fieldParams;
vec2 gridUV, gridDx, gridDy, viewSlope;
float meshHeight;

void fieldLayer(int id, float weight, inout vec3 surface, inout float gloss) {
  if (weight < .0001) return;
  vec4 setting = texelFetch(fieldParams,ivec2(0,id),0);
  vec3 uv=vec3(gridUV/setting.a,id);
  vec2 dx=gridDx/setting.a, dy=gridDy/setting.a;
  vec3 props=texelFetch(fieldParams,ivec2(1,id),0).xyz;
  // Offset only the relief that isn't already present in the triangles.
  // Limit grazing angles and fade when the footprint covers much of a tile.
  float fade=1.-smoothstep(.05,.2,max(length(dx),length(dy)));
  if(props.y!=0. && fade>0.) {
    float height=(textureGrad(fieldTiles,uv,dx,dy).a-.5)*props.y;
    vec2 offset=viewSlope*((height-meshHeight)/setting.a);
    uv.xy+=offset*(fade/max(1.,length(offset)*8.));
  }
  surface+=weight*textureGrad(fieldTiles,uv,dx,dy).rgb*setting.rgb;
  int flags=int(props.z);
  if(flags!=0) {
    vec4 detail=textureGrad(fieldDetail,uv,dx,dy);
    if((flags&2)!=0) {
      props.x*=detail.b;
      metal+=weight*detail.a;
    }
    if((flags&1)!=0) fieldBump+=weight*(detail.rg*2.-1.);
  }
  gloss += props.x*weight;
}
void fieldMix(float id,float w,inout vec3 surface,inout float r) {
  fieldLayer(int(id),w*(1.-fract(id)),surface,r);
  if (fract(id)>0.) fieldLayer(int(id)+1,w*fract(id),surface,r);
}
void fieldMaterial() {
  // Swatch coordinates are already in metres. Terrain uses the rest grid.
  gridUV=Q.xy*(abs(M.x+.29)<.001 ? 1. : texelFetch(fieldParams,ivec2(1,0),0).w);
  gridDx=dFdx(gridUV);
  gridDy=dFdy(gridUV);
  vec3 fieldDx=dFdx(C), fieldDy=dFdy(C);
  vec3 a=cross(fieldDy,n), b=cross(n,fieldDx);
  float det=dot(fieldDx,a);
  float inv=sign(det)/max(abs(det),1e-10);
  vec3 gradU=(gridDx.x*a+gridDy.x*b)*inv;
  vec3 gradV=(gridDx.y*a+gridDy.y*b)*inv;
  viewSlope=vec2(dot(gradU,v),dot(gradV,v))/max(dot(n,v),.25);
  meshHeight=dot(P-C,n);
  vec2 coord=clamp(Q.xy,vec2(0.),vec2(textureSize(fieldMap,0)-1));
  ivec2 lo=ivec2(coord), hi=min(lo+1,textureSize(fieldMap,0)-1);
  vec4 ids=vec4(texelFetch(fieldMap,lo,0).a,texelFetch(fieldMap,ivec2(hi.x,lo.y),0).a,
                texelFetch(fieldMap,ivec2(lo.x,hi.y),0).a,texelFetch(fieldMap,hi,0).a);
  vec3 s=vec3(0.);
  rough=0.; fieldBump=vec2(0.);
  if(abs(M.x+.29)<.001) fieldLayer(int(Q.z+.5),1.,s,rough);
  else if(all(equal(ids,ids.xxxx))) {
    fieldMix(ids.x,1.,s,rough);
  } else {
    vec2 f=fract(coord);
    fieldMix(ids.x,(1.-f.x)*(1.-f.y),s,rough);
    fieldMix(ids.y,f.x*(1.-f.y),s,rough);
    fieldMix(ids.z,(1.-f.x)*f.y,s,rough);
    fieldMix(ids.w,f.x*f.y,s,rough);
  }
  base=s;
  if(dot(fieldBump,fieldBump)>0.) {
    vec3 t=cross(gradV,n)*sign(dot(cross(gradU,gradV),n));
    t/=max(length(t),1e-8);
    vec3 bitangent=cross(n,t)*sign(dot(cross(n,t),gradV));
    float z=sqrt(max(.0001,1.-dot(fieldBump,fieldBump)));
    n=normalize(n*z+t*fieldBump.x+bitangent*fieldBump.y);
  }
}
