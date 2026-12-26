#version 330 core
layout(location=0) in vec3 pos;
layout(location=1) in vec3 local;
layout(location=2) in vec4 phase;
layout(location=3) in vec2 density;
uniform mat4 vp;
out vec3 q;
flat out vec4 state;
flat out vec2 optical;
void main() {
    q=local;
    state=phase;
    optical=density;
    gl_Position=vp*vec4(pos,1.);
}
