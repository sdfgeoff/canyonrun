#version 330 core
layout(location=0) in vec3 normal;
layout(location=1) in vec2 uv;
uniform mat4 vp;
uniform vec2 screen;
uniform vec4 tiles[9];
uniform float phase;
out vec3 P,N,C,Q;
out vec2 M;
flat out vec3 tile;
void main(){
  vec4 entry=tiles[gl_InstanceID];
  tile=entry.xyz;
  Q=vec3(uv+vec2(phase,0.),entry.w);
  M=vec2(-.29,0.);
  N=normal;
  C=P=3.*N;
  vec4 clip=vp*vec4(P,1.);
  clip.xy=(2.*tile.xy/screen+tile.z/screen-1.)*clip.w+clip.xy*tile.z/screen;
  gl_Position=clip;
}
