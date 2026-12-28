#version 330 core
layout(location = 0) in vec3 pos;
layout(location = 1) in vec3 normal;
layout(location = 2) in vec3 albedo;
layout(location = 3) in vec2 material;
layout(location = 4) in vec3 local;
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
uniform float time, station, originZ;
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
void main() {
  if(terrainPass){
    ivec4 tile=fieldTile[gl_InstanceID];
    ivec2 pixel=tile.xy+ivec2(gl_VertexID%tile.z,gl_VertexID/tile.z);
    vec4 sampleData=texelFetch(fieldMap,pixel,0);
    C=gridPoint(pixel,sampleData.xyz);
    // Always take adjacent full-resolution samples, even at coarse LODs.
    vec3 dx=neighbour(pixel+ivec2(1,0))-neighbour(pixel-ivec2(1,0));
    vec3 dy=neighbour(pixel+ivec2(0,1))-neighbour(pixel-ivec2(0,1));
    // Mirror around the actual displaced edge at this row or column.
    // Keep the source UVs. Reflect the tangent frame with the surface.
    vec3 flip=vec3(1.);
    if(tile.w!=12){
      ivec2 copy=ivec2(tile.w%5,tile.w/5)-2;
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
    M=vec2(-.28,0.);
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
    M=material;
    Q=pos;
    int mode=int(instanceTint.w);
    if(mode!=0) C=instanceTint.rgb;
    if(mode==1) {
      Q=vec3(albedo.xy,0.);
      M=vec2(2.+material.x,0.);
    } else if(mode==2) {
      N=basis*vec3(pos.xy,0.)/max(length(pos.xy),1e-7);
      Q=-basis[2];
      M=vec2(-4.,albedo.x);
    } else if(mode==3) {
      vec3 center=instanceTransform[3].xyz+basis[2]*pos.z;
      N=normalize(eye-center);
      vec3 right=normalize(cross(abs(N.y)<.99 ? vec3(0,1,0) : vec3(1,0,0),N));
      P=center+right*pos.x+cross(N,right)*pos.y;
      M=vec2(-5.,0.);
      Q=vec3(pos.xy/albedo.x,material.y);
    }
    gl_Position=vp*vec4(P.xy,P.z-originZ,1.);
    return;
  }
  Q = local;
  P = placed ? (propModel[gl_InstanceID]*vec4(pos,1.)).xyz : pos;
  if (abs(material.x + .18) < .001) {
    P.xz += vec2(sin(time * .4), cos(time * .31)) * .68;
    P.y += sin(time * 1.7 + P.x * .084 + P.z * .05) * .045;
  }
  // Let low shoreline detail settle below the surface before its strip
  // changes level of detail. The depth and reflection passes use this too.
  if (material.x < -.15 && material.x > -.19) {
    float far = smoothstep(204., 279., abs(P.z + station));
    P.y = mix(P.y, -1., far);
  }
  if (material.x < -9.5 && material.x > -11.5) {
    float life = fract(time * (.13 + .28 * local.z) + local.z * 7.);
    float phase = 5. * life + 23. * local.z;
    P += vec3(life * life * 18. + sin(phase) * 2., life * (17. + local.z * 27.),
              life * 6. + cos(phase) * 2.);
    Q.z = life;
  }
  N = placed ? normalize(mat3(propModel[gl_InstanceID])*normal) : normal;
  C = albedo;
  M = material;
  if (useFrame) {
    if (material.y >= 11. && material.y <= 16.) {
      mat4 hinge = flight.z < 0. ? mat4(1.) : controls[int(material.y)-11];
      P = (hinge * vec4(P,1.)).xyz;
      N = mat3(hinge) * N;
      M.y = 0.;
    }
    P = (airframe*vec4(P,1.)).xyz;
    N = flight.z < 0. ? transpose(inverse(mat3(airframe)))*N : mat3(airframe)*N;
    if (M.x == 4.) {
      if (C.z < 0.) C.z = -C.z;
      else C.z *= flight.z > 1. ? -1.6 : max(flight.z,0.);
    }
    if (flight.z < 0.) {
      M = vec2(M.x > 3.5 ? 4. : M.x,flight.z);
      C.z = 0.;
    }
  }
  gl_Position = vp * vec4(P.xy, P.z-originZ, 1.);
  // The camera-centred sky cube supplies directions only.
  if (material.x == -2.) gl_Position.z = gl_Position.w * .99999988;
}
