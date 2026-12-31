#version 330 core
layout(location = 0) in vec3 pos;
layout(location = 1) in vec3 normal;
layout(location = 2) in vec3 albedo;
layout(location = 3) in vec2 material;
layout(location = 4) in vec4 local;
// SURFACE_TYPES
flat out int kind;
layout(location = 5) in mat4 instanceTransform;
layout(location = 9) in vec4 instanceTint;
uniform bool hardware;
uniform vec3 eye;
out vec3 Q;
uniform mat4 vp, airframe;
uniform bool useFrame, placed;
uniform mat4 propModel[16];
uniform vec3 flight;
uniform mat4 controls[6];
uniform float time, originZ;
out vec3 P, N, C;
out vec3 restU, restV;
out vec2 M;
uniform sampler2D fieldMap;
uniform float waterY;
uniform bool terrainPass;
uniform vec4 gridRest;
uniform ivec4 fieldTile[128];

vec3 gridPoint(ivec2 pixel, vec3 displacement) {
  return gridRest.xyz+vec3(float(pixel.x),0.,-float(pixel.y))*gridRest.w+displacement;
}
vec3 neighbour(ivec2 pixel) {
  pixel=clamp(pixel,ivec2(0),textureSize(fieldMap,0)-1);
  return gridPoint(pixel,texelFetch(fieldMap,pixel,0).xyz);
}
void terrainSample(ivec2 pixel,int repeatId) {
    vec4 sampleData=texelFetch(fieldMap,pixel,0);
    C=gridPoint(pixel,sampleData.xyz);
    // Always take adjacent full-resolution samples, even at coarse LODs.
    vec3 dx=neighbour(pixel+ivec2(1,0))-neighbour(pixel-ivec2(1,0));
    vec3 dy=neighbour(pixel+ivec2(0,1))-neighbour(pixel-ivec2(0,1));
    // Mirror around the actual displaced edge at this row or column.
    // Keep the source UVs. Reflect the tangent frame with the surface.
    vec3 flip=vec3(1.);
    if(repeatId!=12){
      ivec2 copy=ivec2(repeatId%5,repeatId/5)-2;
      ivec2 last=textureSize(fieldMap,0)-1;
      if(abs(copy.x)==2){
        C.x+=float(copy.x)*(neighbour(ivec2(last.x,pixel.y)).x-neighbour(ivec2(0,pixel.y)).x);
      }else if(copy.x!=0){
        float edge=neighbour(ivec2(copy.x<0?0:last.x,pixel.y)).x;
        C.x=2.*edge-C.x;
        flip.x=-1.;
      }
      if(abs(copy.y)==2){
        C.z+=float(copy.y)*(neighbour(ivec2(pixel.x,last.y)).z-neighbour(ivec2(pixel.x,0)).z);
      }else if(copy.y!=0){
        float edge=neighbour(ivec2(pixel.x,copy.y<0?0:last.y)).z;
        C.z=2.*edge-C.z;
        flip.z=-1.;
      }
    }
    vec3 face=cross(dx,dy);
    N=dot(face,face)>1.e-20 ? normalize(face) : vec3(0.,1.,0.);
    // Dual basis converts a metre of travel on the cliff into rest-grid metres.
    // Interpolate it across triangles to keep deep parallax continuous.
    vec2 width=2.-vec2(equal(pixel,ivec2(0)))-vec2(equal(pixel,textureSize(fieldMap,0)-1));
    float scale=gridRest.w/max(length(face),1.e-8);
    restU=cross(dy,N)*(width.x*scale);
    restV=cross(N,dx)*(width.y*scale);
    N*=flip; restU*=flip; restV*=flip;
    Q=vec3(pixel,sampleData.a);
}
void main() {
  if(terrainPass){
    ivec4 tile=fieldTile[gl_InstanceID];
    int width=tile.z&63, height=(tile.z>>6)&63;
    int repeatId=(tile.z>>12)&31, stepSize=(tile.z>>17)&31;
    ivec2 localId=ivec2(gl_VertexID%width,gl_VertexID/width);
    ivec2 pixel=tile.xy+localId;
    // Sides run clockwise from the top. Adjacent tiles share the
    // coarser phase. The final row/column stays on the sheet boundary.
    bvec2 last=equal(localId,ivec2(width-1,height));
    int phase=tile.z>>22;
    if(localId.y==0) phase=tile.w&255;
    else if(last.x) phase=(tile.w>>8)&255;
    else if(last.y) phase=(tile.w>>16)&255;
    else if(localId.x==0) phase=(tile.w>>24)&255;
    ivec2 parent=pixel-(localId&ivec2(stepSize));
    if(last.x) parent.x=pixel.x;
    if(last.y) parent.y=pixel.y;
    if(phase==0 || all(equal(parent,pixel))) {
      terrainSample(pixel,repeatId);
    } else {
      terrainSample(parent,repeatId);
      if(phase<128){
        vec3 coarse=C, coarseN=N, u=restU, v=restV, uv=Q;
        terrainSample(pixel,repeatId);
        float t=smoothstep(0.,128.,float(phase));
        C=mix(C,coarse,t);
        N=mix(N,coarseN,t);
        restU=mix(restU,u,t);
        restV=mix(restV,v,t);
        Q=mix(Q,uv,t);
      }
    }
    kind=K_Solid; M=vec2(0.);
    P=C;
    gl_ClipDistance[0] = P.y - waterY - .05; // Enabled only in the reflection pass.
    gl_Position=vp*vec4(P.xy,P.z-originZ,1.);
    return;
  }
  if (hardware) {
    mat3 basis=mat3(instanceTransform);
    P=(instanceTransform*vec4(pos,1.)).xyz;
    N=normalize(transpose(inverse(basis))*normal);
    C=albedo;
    kind=K_Solid; M=material;
    Q=pos;
    int mode=int(instanceTint.w);
    if(mode!=0) C=instanceTint.rgb;
    if(mode==K_Missile) {
      Q=vec3(albedo.xy,0.);
      kind=K_Missile; M=vec2(material.x,0.);
    } else if(mode==K_Motor) {
      N=basis*vec3(pos.xy,0.)/max(length(pos.xy),1e-7);
      Q=-basis[2];
      kind=K_Motor; M=vec2(0.,albedo.x);
    } else if(mode==K_Glow) {
      vec3 center=instanceTransform[3].xyz+basis[2]*pos.z;
      N=normalize(eye-center);
      vec3 right=normalize(cross(abs(N.y)<.99 ? vec3(0,1,0) : vec3(1,0,0),N));
      P=center+right*pos.x+cross(N,right)*pos.y;
      kind=K_Glow; M=vec2(0.);
      Q=vec3(pos.xy/albedo.x,material.y);
    }
    gl_Position=vp*vec4(P.xy,P.z-originZ,1.);
    return;
  }
  Q = local.xyz;
  kind=int(local.w);
  P = placed ? (propModel[gl_InstanceID]*vec4(pos,1.)).xyz : pos;
  N = placed ? normalize(mat3(propModel[gl_InstanceID])*normal) : normal;
  C = albedo;
  M = material;
  if (useFrame) {
    kind=int(material.x); M.x=0.;
    if (material.y >= 11. && material.y <= 16.) {
      mat4 hinge = flight.z < 0. ? mat4(1.) : controls[int(material.y)-11];
      P = (hinge * vec4(P,1.)).xyz;
      N = mat3(hinge) * N;
      M.y = 0.;
    }
    P = (airframe*vec4(P,1.)).xyz;
    N = flight.z < 0. ? transpose(inverse(mat3(airframe)))*N : mat3(airframe)*N;
    if (kind==K_Airframe) {
      if (C.z < 0.) C.z = -C.z;
      else C.z *= flight.z > 1. ? -1.6 : max(flight.z,0.);
    }
    if (flight.z < 0.) {
      kind=K_Airframe; M.y=flight.z;
      C.z = 0.;
    }
  }
  gl_Position = vp * vec4(P.xy, P.z-originZ, 1.);
  // The camera-centred sky cube supplies directions only.
  if (kind==K_Sky) gl_Position.z = gl_Position.w * .99999988;
}
