#ifdef FIELD_PASS
in vec3 restU, restV;
uniform sampler2D flowMap;
uniform vec4 flowRect;
vec3 currentAt(vec2 pos) {
  vec3 f=textureLod(flowMap,(pos-flowRect.xy)*flowRect.zw,0.).rgb;
  return vec3((f.rg*255.-128.)/64.,f.b);
}
#endif
// Decode palette entries before interpolating. A 0/4 boundary never paints 1,2,3.
uniform sampler2DArray fieldTiles, fieldDetail, fieldOrm;
uniform sampler2D fieldMap, fieldParams;
vec2 fieldBump, gridUV, gridDx, gridDy, viewSlope;
float weightSum, hitHeight;

// Trace from the top (+0.5) to the bottom (-0.5) of the relief slab.
// Use the original gradients throughout, including across occlusion edges.
vec4 reliefHit(inout vec3 uv, vec2 dx, vec2 dy, vec2 span, float pixels) {
  int steps = int(clamp(ceil(pixels * .5), 5., 20.));
  float stride = 1. / float(steps);
  float above = .5;
  float gap = 1. - textureGrad(fieldTiles, uv + vec3(span * above,0.), dx,dy).a;
  float below = above;
  float depth = 0.;
  for (int i=1; i<=steps; ++i) {
    below = .5 - float(i)*stride;
    depth = textureGrad(fieldTiles,uv + vec3(span * below,0.),dx,dy).a - (.5 + below);
    if (depth >= 0.) break;
    above = below;
    gap = -depth;
  }
  for (int i=0; i<3; ++i) {
    float mid = (above + below) * .5;
    float d = textureGrad(fieldTiles,uv + vec3(span * mid,0.),dx,dy).a - (.5 + mid);
    if (d >= 0.) { below = mid; depth = d; }
    else { above = mid; gap = -d; }
  }
  uv.xy += span * mix(above,below,gap / max(gap+depth,1.e-6));
  return textureGrad(fieldTiles,uv,dx,dy);
}

void fieldLayer(int id, float weight) {
  if (weight <= 0.) return;
  vec4 setting = texelFetch(fieldParams,ivec2(0,id),0);
  int flags=int(setting.z);
  vec3 uv = vec3(gridUV/setting.x,id);
  vec2 dx=gridDx/setting.x, dy=gridDy/setting.x;
  vec4 tile;
  bool height = (flags&2)!=0;
  vec2 span = viewSlope * (setting.y / setting.x);
  // Limit excursion where sculpting has collapsed the grid or at grazing angles.
  float limit = min(1., .45/max(length(span),1.e-6));
  span *= limit;
  float pixels = length(span) / max(1.e-7,max(length(dx),length(dy)));
  if (height && pixels > .5) {
    span *= smoothstep(.5,2.,pixels);
    tile = reliefHit(uv,dx,dy,span,pixels);
  } else {
    tile = textureGrad(fieldTiles,uv,dx,dy);
  }
  if (height) weight *= exp2(10.*(tile.a-.5));
  // Keep the same slab bounds as the texture search. Even head-on
  // views need height for the terrain/liquid depth test.
  hitHeight+=weight*(tile.a-.5)*setting.y*limit;
  weightSum+=weight;
  base+=weight*tile.rgb;
  if ((flags&1)!=0) fieldBump+=weight*(textureGrad(fieldDetail,uv,dx,dy).rg*2.-1.);
  // R8 stores AO below 128 and albedo-coloured emission above 128.
  vec3 orm=textureGrad(fieldOrm,uv,dx,dy).rgb;
  float level=orm.r*255.;
  fieldEmission+=weight*tile.rgb*max((level-128.)/127.,0.);
  surfaceAO+=weight*min(level/128.,1.);
  rough+=weight*orm.g;
  metal+=weight*orm.b;
}
void fieldMix(float id,float w) {
  fieldLayer(int(id),w*(1.-fract(id)));
  if (fract(id)>0.) fieldLayer(int(id)+1,w*fract(id));
}
void fieldMaterial() {
  // Swatch coordinates are already in metres. Terrain uses the rest grid.
  gridUV=Q.xy;
#ifdef FIELD_PASS
  gridUV*=texelFetch(fieldParams,ivec2(0,0),0).w;
#endif
  gridDx=dFdx(gridUV);
  gridDy=dFdy(gridUV);
#ifdef FIELD_PASS
  vec3 gradU=restU, gradV=restV;
#else
  vec3 fieldDx=dFdx(C), fieldDy=dFdy(C);
  vec3 a=cross(fieldDy,n), b=cross(n,fieldDx);
  float det=dot(fieldDx,a);
  float inv=sign(det)/max(abs(det),1e-10);
  vec3 gradU=(gridDx.x*a+gridDy.x*b)*inv;
  vec3 gradV=(gridDx.y*a+gridDy.y*b)*inv;
#endif
  viewSlope=vec2(dot(gradU,v),dot(gradV,v))/max(dot(n,v),.25);
  base=fieldEmission=vec3(0.);
  surfaceAO=rough=metal=weightSum=hitHeight=0.;
  fieldBump=vec2(0.);
#ifndef FIELD_PASS
  fieldLayer(int(Q.z+.5),1.);
#else
  vec2 coord=clamp(Q.xy,vec2(0.),vec2(textureSize(fieldMap,0)-1));
  ivec2 lo=ivec2(coord), hi=min(lo+1,textureSize(fieldMap,0)-1);
  vec4 ids=vec4(texelFetch(fieldMap,lo,0).a,texelFetch(fieldMap,ivec2(hi.x,lo.y),0).a,
                texelFetch(fieldMap,ivec2(lo.x,hi.y),0).a,texelFetch(fieldMap,hi,0).a);
    vec2 f=fract(coord);
    float loID=floor(min(min(ids.x,ids.y),min(ids.z,ids.w)));
    if(all(lessThanEqual(ids,vec4(loID+1.)))) {
      // Same pair across this cell. Combine coverage before sampling either texture.
      fieldMix(mix(mix(ids.x,ids.y,f.x),mix(ids.z,ids.w,f.x),f.y),1.);
    } else {
      fieldMix(ids.x,(1.-f.x)*(1.-f.y));
      fieldMix(ids.y,f.x*(1.-f.y));
      fieldMix(ids.z,(1.-f.x)*f.y);
      fieldMix(ids.w,f.x*f.y);
    }
#endif
  float norm=1./max(weightSum,1e-7);
  hitHeight*=norm;
  base*=norm; surfaceAO*=norm; rough*=norm; metal*=norm;
  fieldBump*=norm; fieldEmission*=norm;
  if(dot(fieldBump,fieldBump)>0.) {
    vec3 t=cross(gradV,n)*sign(dot(cross(gradU,gradV),n));
    t/=max(length(t),1e-8);
    vec3 bitangent=cross(n,t)*sign(dot(cross(n,t),gradV));
    float z=sqrt(max(.0001,1.-dot(fieldBump,fieldBump)));
    n=normalize(n*z+t*fieldBump.x+bitangent*fieldBump.y);
  }
}
