// Alpha is a palette coordinate. Interpolate decoded neighbours so a seam
// between layers 0 and 4 never visits layers 1, 2, 3.
uniform sampler2DArray fieldTiles,fieldDetail;
vec2 fieldBump;
uniform sampler2D fieldIDs, fieldParams;
vec2 gridUV, gridDx, gridDy;

void fieldLayer(int id, float weight, inout vec4 surface, inout float gloss) {
  if (weight < .0001) return;
  vec4 setting = texelFetch(fieldParams,ivec2(0,id),0);
  vec3 uv=vec3(gridUV/setting.a,id);
  vec2 dx=gridDx/setting.a, dy=gridDy/setting.a;
  vec4 albedo=textureGrad(fieldTiles,uv,dx,dy);
  vec2 props = texelFetch(fieldParams,ivec2(1,id),0).xy;
  surface += weight * albedo * vec4(setting.rgb,props.y);
  if(texelFetch(fieldParams,ivec2(1,id),0).z>0.) {
    vec4 detail=textureGrad(fieldDetail,uv,dx,dy);
    props.x*=detail.b;
    metal+=weight*detail.a;
    fieldBump+=weight*(detail.rg*2.-1.);
  }
  gloss += props.x*weight;
}
void fieldMix(float id,float w,inout vec4 surface,inout float r) {
  fieldLayer(int(id),w*(1.-fract(id)),surface,r);
  if (fract(id)>0.) fieldLayer(int(id)+1,w*fract(id),surface,r);
}
void fieldMaterial() {
  // Swatch coordinates are already in metres. Terrain uses the rest grid.
  gridUV=Q.xy*(abs(M.x+.29)<.001 ? 1. : texelFetch(fieldParams,ivec2(1,0),0).w);
  gridDx=dFdx(gridUV);
  gridDy=dFdy(gridUV);
  vec3 fieldDx=dFdx(C), fieldDy=dFdy(C);
  vec2 coord=clamp(Q.xy,vec2(0.),vec2(textureSize(fieldIDs,0)-1));
  ivec2 lo=ivec2(coord), hi=min(lo+1,textureSize(fieldIDs,0)-1);
  vec4 ids=vec4(texelFetch(fieldIDs,lo,0).r,texelFetch(fieldIDs,ivec2(hi.x,lo.y),0).r,
                texelFetch(fieldIDs,ivec2(lo.x,hi.y),0).r,texelFetch(fieldIDs,hi,0).r);
  vec4 s=vec4(0.);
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
  base=s.rgb;
  vec3 a=cross(fieldDy,n), b=cross(n,fieldDx);
  float det=dot(fieldDx,a);
  // Reconstruct tangent directions on the displaced grid, including overhangs.
  vec3 u=gridDx.x*a+gridDy.x*b, v=gridDx.y*a+gridDy.y*b;
  vec3 bump=u/max(length(u),1e-8)*fieldBump.x+v/max(length(v),1e-8)*fieldBump.y;
  n=normalize(n+sign(det)*(bump-(dFdx(s.a)*a+dFdy(s.a)*b)/max(abs(det),.00001)));
}
