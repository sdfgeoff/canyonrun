#version 330 core
in vec2 M;
in vec3 Q;
uniform sampler2D leaves;

void main() {
  if (M.y > 0. || M.x < -.5) discard;
  if (M.x == -.42 && texture(leaves, Q.xy).a < .4) discard;
}
