#version 330 core
// SURFACE_TYPES
flat in int kind;
in vec2 M;
in vec3 Q;
uniform sampler2D leaves;

void main() {
  if (M.y > 0. || kind==K_Sky || kind==K_Liquid) discard;
  if (kind==K_Foliage && texture(leaves, Q.xy).a < .4) discard;
}
