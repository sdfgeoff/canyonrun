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
  if (material.x < -9.5) {
    float life = fract(time * (.13 + .28 * local.z) + local.z * 7.);
    float phase = 5. * life + 23. * local.z;
    P += vec3(life * life * 18. + sin(phase) * 2., life * (17. + local.z * 27.),
              life * 6. + cos(phase) * 2.);
    Q.z = life;
  }
  N = normal;
  C = albedo;
  M = material;
  gl_Position = vp * vec4(P, 1.);
}
