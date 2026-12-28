uniform sampler2D bankHeightMap;
uniform ivec2 liquidLayers;
uniform float edgeDepth, waterY;

void main(){
  bool mapped=flowRect.z>0.;
  vec3 flow=mapped ? currentAt(P.xz) : vec3(0.,1.,1.);
  vec2 rest=vec2(P.x,-P.z);
  gridUV=rest+vec2(0.,time*waterParams.x*.48);
  gridDx=dFdx(gridUV);
  gridDy=dFdy(gridUV);
  v=normalize(eye-P);
  // A horizontal plane splits the view ray exactly at its own elevation.
  // The sentinel denotes sky. Handle a submerged editor camera as well.
  float rock=texelFetch(bankHeightMap,ivec2(gl_FragCoord.xy),0).r;
  float gap=rock>=65504. ? 1.e5 : (P.y-waterY-rock)*sign(v.y);
  if(gap<0.) discard;
  float edge=edgeDepth>0. ? 1.-smoothstep(0.,edgeDepth,gap) : 0.;
  // Offset each region in time to avoid pulsing across the whole river.
  float phase=fract(time*waterParams.x*.20+noise(P.xz*.065));
  float blend=smoothstep(0.,1.,abs(phase*2.-1.));
  // Keep travelling downstream between resets. Only the difference from
  // the open-channel current needs bounded distortion near obstacles.
  vec2 source=P.xz-vec2(0.,time*waterParams.x*1.4);
  vec2 drift=(flow.xy-vec2(0.,1.))*7.;
  vec2 first=source-drift*(phase-.5);
  vec2 second=source-drift*(fract(phase+.5)-.5);
  if(mapped && edgeDepth>0.){
    float grain=noise(P.xz*.51)+.45*noise(P.xz*1.37);
    float shoal=flow.z+.25*(grain-.73);
    float shelf=1.-smoothstep(.65,.96,shoal);
    edge=max(edge,shelf);
  }
  bool molten=liquidKind==2 || (liquidKind==0 && M.y>0.);
  vis=lightVisibility(P);
  n=vec3(0.,1.,0.);
  vec3 rgb=vec3(0.);
  // Optional slots share the terrain palette and its height search.
  viewSlope=vec2(v.x,-v.z)/max(abs(v.y),.25);
  float custom=0.;
  base=fieldEmission=vec3(0.);
  fieldBump=vec2(0.);
  rough=metal=surfaceAO=weightSum=hitHeight=0.;
  for(int i=0;i<2;i++){
    int id=liquidLayers[i];
    float w=i==0 ? 1.-edge : edge;
    if(id>=0 && w>0.) {
      if(mapped) {
        // Two half-cycle offsets. Reset each deformation only while invisible.
        // Hold the edge material fixed to the terrain.
        gridUV=rest;
        if(i==0){
          gridUV=first*vec2(1.,-1.);
          fieldLayer(id,w*(1.-blend));
          gridUV=second*vec2(1.,-1.);
          fieldLayer(id,w*blend);
        } else fieldLayer(id,w);
      } else fieldLayer(id,w);
      custom+=w;
    }
  }
  if(liquidLayers.x>=0 && liquidLayers.y>=0) custom=1.;
  if(custom>0.){
    float k=1./max(weightSum,1.e-7);
    base*=k; fieldEmission*=k; surfaceAO*=k;
    rough=max(.04,rough*k); metal*=k;
    vec2 bump=fieldBump*k;
    n=normalize(vec3(bump.x,sqrt(max(.0001,1.-dot(bump,bump))),-bump.y));
    if(molten) fieldEmission*=liquidGlow;
    rgb=illuminate();
    if(!molten && reflectWater){
      vec2 uv=gl_FragCoord.xy/rect.zw+n.xz*.025;
      vec2 px=clamp(uv*waterSize,vec2(.5),waterSize-.5);
      float f=.04+.96*pow(1.-clamp(dot(n,v),0.,1.),5.);
      rgb=mix(rgb,texture(river,px/vec2(textureSize(river,0))).rgb,f*(1.-rough));
    }
  }
  if(custom<1.){
    vec3 fallback;
    float shore=edgeDepth>0. ? gap*3.86/edgeDepth : 100.;
    if(molten){
      float scale=12./waterPeriod;
      vec3 hot=mapped ? mix(lava(first*scale,shore,0.),lava(second*scale,shore,0.),blend)
                      : lava(P.xz*scale,shore,time*waterParams.x);
      fallback=liquidGlow*mix(hot,vec3(.093,.017,.011),edge);
    } else {
      base=C; surfaceAO=1.; metal=0.; fieldEmission=vec3(0.);
      waterMaterial(shore,mapped,first,second,blend);
      fallback=illuminate();
      fallback=mix(fallback,vec3(.61,.87,.91)*(.46+.7*vis),clamp(foam,0.,1.));
      fallback=mix(fallback,reflected,fresnel);
      waterLight(fallback);
    }
    rgb=mix(fallback,rgb,custom);
  }
  color=vec4(tonemap(applyFog(rgb)),1.);
}
