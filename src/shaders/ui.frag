#version 330 core
in vec4 col;
in vec2 uv;
uniform sampler2D atlas;
uniform bool maskTile;
out vec4 pixel;

void main() {
  if(maskTile){pixel=vec4(vec3(texture(atlas,uv).r),1.);return;}
  pixel = vec4(col.rgb, col.a * (uv.x < 0. ? 1. : texture(atlas, uv).r));
}
