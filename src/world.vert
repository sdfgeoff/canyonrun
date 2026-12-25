#version 330 core
layout(location=0) in vec3 pos;
layout(location=1) in vec3 normal;
layout(location=2) in vec3 albedo;
layout(location=3) in vec2 material;
uniform mat4 vp;
out vec3 P,N,C;
out vec2 M;
void main(){ P=pos; N=normal; C=albedo; M=material; gl_Position=vp*vec4(pos,1.); }
