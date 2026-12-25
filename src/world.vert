#version 330 core
layout(location = 0) in vec3 pos;
layout(location = 1) in vec3 normal;
layout(location = 2) in vec3 albedo;
layout(location = 3) in vec2 material;
layout(location = 4) in vec3 local;
out vec3 Q;
uniform mat4 vp;
uniform float time, station;
out vec3 P, N, C;
out vec2 M;
void main() {
  Q = local;
  P = pos;
  if (abs(material.x + .18) < .001) {
    P.xz += vec2(sin(time * .4), cos(time * .31)) * .68;
    P.y += sin(time * 1.7 + P.x * .084 + P.z * .05) * .045;
  }
  // Let low shoreline detail settle below the surface before its strip
  // changes level of detail. The depth and reflection passes use this too.
  if (material.x < -.15 && material.x > -.19) {
    float far = smoothstep(204., 279., abs(pos.z + station));
    P.y = mix(P.y, -1., far);
  }
  N = normal;
  C = albedo;
  M = material;
  gl_Position = vp * vec4(P, 1.);
}
