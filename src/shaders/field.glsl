// Alpha is a palette coordinate. Interpolate decoded neighbours so a seam
// between layers 0 and 4 never visits layers 1, 2, 3.
uniform sampler2DArray fieldTiles,fieldDetail;
vec3 fieldBump;
uniform sampler2D fieldIDs, fieldParams;
vec3 fieldDx, fieldDy, fieldAxis;

void fieldLayer(int id, float weight, inout vec4 surface, inout float gloss) {
  if (weight < .0001) return;
  vec4 setting = texelFetch(fieldParams,ivec2(0,id),0);
  vec3 p = C / setting.a, dx = fieldDx / setting.a, dy = fieldDy / setting.a;
  vec4 albedo =
      textureGrad(fieldTiles,vec3(p.zy,id),dx.zy,dy.zy)*fieldAxis.x +
      textureGrad(fieldTiles,vec3(p.xz,id),dx.xz,dy.xz)*fieldAxis.y +
      textureGrad(fieldTiles,vec3(p.xy,id),dx.xy,dy.xy)*fieldAxis.z;
  vec2 props = texelFetch(fieldParams,ivec2(1,id),0).xy;
  surface += weight * albedo * vec4(setting.rgb,props.y);
  if(texelFetch(fieldParams,ivec2(1,id),0).z>0.) {
    vec4 x=textureGrad(fieldDetail,vec3(p.zy,id),dx.zy,dy.zy)*fieldAxis.x;
    vec4 y=textureGrad(fieldDetail,vec3(p.xz,id),dx.xz,dy.xz)*fieldAxis.y;
    vec4 z=textureGrad(fieldDetail,vec3(p.xy,id),dx.xy,dy.xy)*fieldAxis.z;
    props.x*=(x.b+y.b+z.b);
    metal+=weight*(x.a+y.a+z.a);
    fieldBump+=weight*(2.*vec3(y.r+z.r,x.g+z.g,x.r+y.g)-1.+fieldAxis);
  }
  gloss += props.x*weight;
}
void fieldMix(float id,float w,inout vec4 surface,inout float r) {
  fieldLayer(int(id),w*(1.-fract(id)),surface,r);
  if (fract(id)>0.) fieldLayer(int(id)+1,w*fract(id),surface,r);
}
void fieldMaterial() {
  fieldDx=dFdx(C);
  fieldDy=dFdy(C);
  fieldAxis=pow(abs(n),vec3(4.));
  fieldAxis/=max(dot(fieldAxis,vec3(1.)),.0001);
  vec2 coord=clamp(Q.xy,vec2(0.),vec2(textureSize(fieldIDs,0)-1));
  ivec2 lo=ivec2(coord), hi=min(lo+1,textureSize(fieldIDs,0)-1);
  vec4 ids=vec4(texelFetch(fieldIDs,lo,0).r,texelFetch(fieldIDs,ivec2(hi.x,lo.y),0).r,
                texelFetch(fieldIDs,ivec2(lo.x,hi.y),0).r,texelFetch(fieldIDs,hi,0).r);
  vec4 s=vec4(0.);
  rough=0.; fieldBump=vec3(0.);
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
  n=normalize(n+fieldBump-n*dot(n,fieldBump)-sign(det)*(dFdx(s.a)*a+dFdy(s.a)*b)/max(abs(det),.00001));
}
