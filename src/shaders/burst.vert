#version 330 core
layout(location=0) in vec3 corner;
layout(location=1) in vec4 sphere;
layout(location=2) in vec4 phase;
layout(location=3) in vec4 density;
uniform mat4 vp;
uniform mat3 basis;
out vec3 q;
flat out vec4 state;
flat out vec2 optical;
void main() {
    float slices = density.z;
    if (corner.z >= slices) {
        gl_Position = vec4(2., 2., 2., 1.);
        return;
    }
    float z = 1. - (2.*corner.z + 1.) / slices;
    q = basis * vec3(corner.xy * sqrt(1. - z*z), z);
    state = phase;
    optical = density.xy;
    gl_Position = vp * vec4(sphere.xyz + q * sphere.w, 1.);
}
