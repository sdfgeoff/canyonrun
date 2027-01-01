#ifdef FIELD_PASS
in vec3 restU, restV;
uniform vec4 gridRest;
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
#if defined(FIELD_PASS) && !defined(LIQUID_PASS)
vec2 lightSlope;
float obstruction;
// Compare the local relief with the line from the parallax hit towards
// the sun. Fade subpixel rays out before their shadows begin to crawl.
float reliefShadow(vec3 uv,float lod,float height,float scale,float footprint){
  vec2 slope=lightSlope*scale;
  float pixels=length(slope)/footprint;
  if(reflection || pixels<3.) return 0.;
  float block=0.;
  for(int i=1;i<=3;++i){
    float rise=.042*float(i*i);
    float sampleHeight=textureLod(fieldTiles,uv+vec3(slope*rise,0.),lod).a;
    block=max(block,(sampleHeight-height-.022)/rise);
  }
  return smoothstep(.86,2.1,block)*smoothstep(3.,10.,pixels);
}
#endif

// Trace from the top (+0.5) to the bottom (-0.5) of the relief slab.
// Use the original gradients throughout, including across occlusion edges.
vec4 reliefHit(inout vec3 uv, float lod, vec2 span, float pixels) {
  int steps = int(clamp(ceil(pixels * .5), 5., 20.));
  float stride = 1. / float(steps);
  float above = .5;
  float gap = 0.;
  float below = above;
  float depth = 0.;
  for (int i=1; i<=steps; ++i) {
    below = .5 - float(i)*stride;
    depth = textureLod(fieldTiles,uv + vec3(span * below,0.),lod).a - (.5 + below);
    if (depth >= 0.) break;
    above = below;
    gap = -depth;
  }
  for (int i=0; i<(pixels>14.?3:1); ++i) {
    float mid = (above + below) * .5;
    float d = textureLod(fieldTiles,uv + vec3(span * mid,0.),lod).a - (.5 + mid);
    if (d >= 0.) { below = mid; depth = d; }
    else { above = mid; gap = -d; }
  }
  // Only a surviving top endpoint needs its original height.
  if (above == .5) gap = 1. - textureLod(fieldTiles, uv + vec3(span * above,0.), lod).a;
  uv.xy += span * mix(above,below,gap / max(gap+depth,1.e-6));
  return textureLod(fieldTiles,uv,lod);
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
  // The footprint is constant over the entire height search. Compute
  // it once instead of asking the sampler to derive it on every step.
  float footprint=max(1.e-7,max(length(dx),length(dy)));
  float lod=log2(footprint*float(textureSize(fieldTiles,0).x));
  float pixels = length(span) / footprint;
  if (reflection && height) {
    // Perturb the reflected UV once. The reflection target is filtered
    // again by the liquid and resolves only broad height changes.
    uv.xy += span*(textureLod(fieldTiles,uv,lod).a-.5);
    tile = textureLod(fieldTiles,uv,lod);
  } else if (height && pixels > 1.) {
    span *= smoothstep(1.,3.,pixels);
    tile = reliefHit(uv,lod,span,pixels);
  } else {
    tile = textureLod(fieldTiles,uv,lod);
  }
  if (height) weight *= exp2(10.*(tile.a-.5));
#if defined(FIELD_PASS) && !defined(LIQUID_PASS)
  if(height && vis>0.) obstruction+=weight*reliefShadow(uv,lod,tile.a,setting.y/setting.x,footprint);
#endif
  // Keep the same slab bounds as the texture search. Even head-on
  // views need height for the terrain/liquid depth test.
  hitHeight+=weight*(tile.a-.5)*setting.y*limit;
  weightSum+=weight;
  base+=weight*tile.rgb;
  if ((flags&1)!=0) {
    vec2 bump=textureLod(fieldDetail,uv,lod).rg*2.-1.;
    // A finer copy of the same normal map, anchored to the hit.
    // Combine slopes in the tangent plane. Leave all other channels alone.
    float strength=setting.w*(1.-smoothstep(1.,3.,lod));
    if(strength>0. && !reflection) {
      vec2 fine=textureLod(fieldDetail,vec3(uv.xy*8.,uv.z),lod+3.).rg*2.-1.;
      float z=sqrt(max(.0001,1.-dot(bump,bump)));
      bump=normalize(vec3(bump+fine*z*strength,z)).xy;
    }
    fieldBump+=weight*bump;
  }
  // R8 stores AO below 128 and albedo-coloured emission above 128.
  vec3 orm=textureLod(fieldOrm,uv,lod).rgb;
  float level=orm.r*255.;
  fieldEmission+=weight*tile.rgb*max((level-128.)/127.,0.);
  surfaceAO+=weight*min(level/128.,1.);
  rough+=weight*orm.g;
  metal+=weight*orm.b;
}
void fieldMaterial() {
  // Swatch coordinates are already in metres. Terrain uses the rest grid.
  gridUV=Q.xy;
#ifdef FIELD_PASS
  gridUV*=gridRest.w;
#endif
  gridDx=dFdx(gridUV);
  gridDy=dFdy(gridUV);
#ifdef FIELD_PASS
  vec3 gradU=restU, gradV=restV;
#ifndef LIQUID_PASS
  obstruction=0.;
  lightSlope=vec2(dot(gradU,sun),dot(gradV,sun))/max(dot(n,sun),.25);
#endif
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
  vec4 w=vec4(1.-f.x,f.x,1.-f.x,f.x)*vec4(1.-f.y,1.-f.y,f.y,f.y);
  // Merge all four corners by layer before shading. A fractional ID
  // contributes to two neighbours. Skip gaps in a sparse palette.
  vec4 remaining=floor(ids);
  for(int i=0;i<8;i++){
    float id=min(min(remaining.x,remaining.y),min(remaining.z,remaining.w));
    if(id>=65536.) break;
    float weight=dot(w,max(1.-abs(ids-id),vec4(0.)));
    fieldLayer(int(id),weight);
    vec4 next=mix(vec4(65536.),vec4(id+1.),greaterThan(ids,vec4(id)));
    remaining=mix(remaining,next,equal(remaining,vec4(id)));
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
