#version 330 core
layout(location = 0) in vec3 pos;
layout(location = 1) in vec3 normal;
layout(location = 2) in vec3 albedo;
layout(location = 3) in vec2 material;
layout(location = 4) in vec3 local;
out vec3 Q;
uniform mat4 vp, airframe;
uniform bool useFrame;
uniform vec3 flight;
uniform mat4 controls[6];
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
  if (material.x > 4.05 && material.x < 4.3) {
    if (useFrame) {
      float a = material.x < 4.15 ? flight.x : flight.y;
      mat2 rot = mat2(cos(a),-sin(a),sin(a),cos(a));
      vec2 pivot = vec2(albedo.z, -material.y);
      P.yz = pivot + rot * (P.yz - pivot);
      N.yz = rot * N.yz;
    }
    C.z = 0.;
    M = vec2(4.,0.);
  }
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
  gl_Position = vp * vec4(P, 1.);
}
