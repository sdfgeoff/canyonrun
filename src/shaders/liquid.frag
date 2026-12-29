uniform sampler2D bankHeightMap;
uniform ivec2 liquidLayers;
uniform float edgeDepth, waterY;

void main(){
  bool mapped=flowRect.z>0.;
  vec3 flow=mapped ? currentAt(P.xz) : vec3(flowDirection,1.);
  vec2 rest=vec2(P.x,-P.z);
  gridUV=rest;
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
  vec2 source=P.xz-flowDirection*time*waterParams.x*1.4;
  vec2 drift=(flow.xy-flowDirection)*7.;
  vec2 first=source-drift*(phase-.5);
  vec2 second=source-drift*(fract(phase+.5)-.5);
  if(mapped && edgeDepth>0.){
    float grain=noise(P.xz*.51)+.45*noise(P.xz*1.37);
    float shoal=flow.z+.25*(grain-.73);
    float shelf=1.-smoothstep(.65,.96,shoal);
    edge=max(edge,shelf);
  }
  vis=lightVisibility(P);
  n=vec3(0.,1.,0.);

  // Optional slots share the terrain palette and its height search.
  viewSlope=vec2(v.x,-v.z)/max(abs(v.y),.25);
  base=fieldEmission=vec3(0.);
  fieldBump=vec2(0.);
  rough=metal=surfaceAO=weightSum=hitHeight=0.;
  for(int i=0;i<2;i++){
    float w=i==0 ? 1.-edge : edge;
    if(w<=0.) continue;
    // Only the surface travels. The edge stays attached to the bank.
    vec2 a=i==0 ? first : P.xz;
    vec2 b=i==0 ? second : P.xz;
    int id=liquidLayers[i];
    if(id>=0){
      gridUV=a*vec2(1.,-1.);
      if(mapped && i==0){
        fieldLayer(id,w*(1.-blend));
        gridUV=b*vec2(1.,-1.);
        fieldLayer(id,w*blend);
      } else fieldLayer(id,w);
    } else {
      vec3 pigment;
      vec2 ripple;
      float finish;
      waterMaterial(edgeDepth>0. ? gap*3.86/edgeDepth : 100.,a,b,blend,pigment,ripple,finish);
      base+=w*pigment;
      fieldBump+=w*ripple;
      surfaceAO+=w;
      rough+=w*finish;
      weightSum+=w;
    }
  }
  float k=1./max(weightSum,1.e-7);
  base*=k; fieldEmission*=k; surfaceAO*=k;
  rough=max(.04,rough*k); metal*=k;
  vec2 bump=fieldBump*k;
  n=normalize(vec3(bump.x,sqrt(max(.0001,1.-dot(bump,bump))),-bump.y));
  color=vec4(tonemap(applyFog(illuminate())),1.);
}
